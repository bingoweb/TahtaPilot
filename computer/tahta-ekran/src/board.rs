//! The management panel's own `ssh tahta`: `board.sh` runs at its other end,
//! reports what the board is doing and carries out the panel's commands.

use std::{
    collections::HashMap,
    io::{BufRead as _, BufReader, Read as _, Write as _},
    process::Child,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

use crate::{
    link::{self, Said, lock},
    log,
};

const SCRIPT: &str = include_str!("board.sh");
const AGAIN_AFTER: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq)]
pub enum News {
    Report(Report),
    /// The connection is gone, and why; it is tried again by itself.
    Down(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Report {
    Stats(Stats),
    Desktop(Desktop),
    Programs(Vec<Program>),
    /// Which package each `.desktop` file belongs to.
    Owners(HashMap<String, String>),
    /// What Pardus' software centre offers; `None` when it did not answer.
    Catalogue(Option<Vec<Offer>>),
    /// The offered packages this board can install, and whether it has them.
    Packages(HashMap<String, bool>),
    Updates(Updates),
    /// What removing the first package would remove.
    Plan(String, Vec<String>),
    Job(Job),
    /// The scheduled tasks; `None` from a board whose package has none yet.
    Tasks(Option<Tasks>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    Clean,
    Prepare,
}

impl Task {
    /// Its name on the board.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::Prepare => "prepare",
        }
    }
}

/// When a task runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub on: bool,
    /// Minutes after midnight.
    pub at: u16,
    pub weekdays: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskSettings {
    pub clean: Plan,
    pub prepare: Plan,
    /// Percent; nothing leaves it as it is.
    pub volume: Option<u8>,
    /// Ids of the programs to open.
    pub programs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tasks {
    pub settings: TaskSettings,
    pub running: Vec<String>,
    /// What came of them the last time, as the board wrote it down.
    pub cleaned: Value,
    pub prepared: Value,
}

impl TaskSettings {
    fn read(all: &Value) -> Option<Self> {
        let plan = |of: &Value| {
            let (hour, minute) = of["at"].as_str()?.split_once(':')?;
            Some(Plan {
                on: of["on"].as_bool()?,
                at: hour.parse::<u16>().ok()? * 60 + minute.parse::<u16>().ok()?,
                weekdays: of["days"] == "weekdays",
            })
        };
        let prepare = &all["prepare"];
        Some(Self {
            clean: plan(&all["clean"])?,
            prepare: plan(prepare)?,
            volume: prepare["volume"].as_u64().and_then(|v| v.try_into().ok()),
            programs: prepare["programs"].as_array()?.iter().map(text).collect(),
        })
    }

    /// The command that gives them to the board.
    pub fn command(&self) -> String {
        let plan = |p: Plan| {
            json!({
                "on": p.on,
                "at": format!("{:02}:{:02}", p.at / 60, p.at % 60),
                "days": if p.weekdays { "weekdays" } else { "all" },
            })
        };
        let mut prepare = plan(self.prepare);
        prepare["volume"] = json!(self.volume);
        prepare["programs"] = json!(self.programs);
        let all = json!({ "clean": plan(self.clean), "prepare": prepare });
        format!("gorevayar {}", encode(&all.to_string()))
    }
}

fn tasks(all: &str) -> Option<Tasks> {
    let mut all: Value = serde_json::from_str(all).ok()?;
    Some(Tasks {
        settings: TaskSettings::read(&all["settings"])?,
        running: all["running"].as_array()?.iter().map(text).collect(),
        cleaned: all["clean"].take(),
        prepared: all["prepare"].take(),
    })
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stats {
    /// All and idle processor time since the start.
    pub cpu: (u64, u64),
    /// In degrees.
    pub heat: Option<u64>,
    /// Used and whole, in bytes.
    pub memory: (u64, u64),
    pub disk: (u64, u64),
    pub up: Duration,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Desktop {
    #[default]
    LoggedOut,
    Locked,
    /// With these windows on it.
    Open(Vec<Win>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Win {
    pub id: u64,
    pub program: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub id: String,
    pub name: String,
    pub file: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub package: String,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Updates {
    pub version: String,
    pub waiting: usize,
    /// When Pardus' package lists were last fetched.
    pub checked: String,
    pub reboot: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    Install,
    Remove,
    Upgrade,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub work: Work,
    pub package: String,
    pub at: At,
}

#[derive(Debug, Clone, PartialEq)]
pub enum At {
    Starting,
    /// The done share of each.
    Downloading(f32),
    Unpacking(f32),
    Done,
    Failed(&'static str),
}

/// apt's rule for names, so that one can be part of a command there.
pub fn is_package(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"+.-".contains(&b))
}

/// Everything but letters, digits and `.-_` as `%XX`.
pub fn encode(text: &str) -> String {
    use std::fmt::Write as _;
    text.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || b".-_".contains(&b) {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
        out
    })
}

fn decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((b, after)) = rest.split_first() {
        rest = after;
        if *b == b'%' {
            let hex = std::str::from_utf8(rest.get(..2)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            rest = &rest[2..];
        } else {
            out.push(*b);
        }
    }
    Some(out)
}

/// The list in the desktop's answer, as `gdbus` prints it.
fn answer(text: &str) -> Option<Vec<Value>> {
    let inside = text
        .trim()
        .strip_prefix("(true, '\"")?
        .strip_suffix("\"')")?;
    serde_json::from_slice(&decode(inside)?).ok()
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().trim().to_owned()
}

/// One line of the script; `None` for what cannot be read.
fn read(line: &str) -> Option<Report> {
    let (kind, body) = line.split_once('\t')?;
    let raw = STANDARD.decode(body.trim()).ok()?;
    if kind == "depo" {
        return Some(Report::Catalogue(catalogue(&raw)));
    }
    let all = String::from_utf8_lossy(&raw);
    let pairs = || all.lines().filter_map(|l| l.split_once(' '));
    Some(match kind {
        "durum" => Report::Stats(stats(&all)),
        "acik" if all.trim() == "oturum" => Report::Desktop(Desktop::LoggedOut),
        "acik" if all.trim() == "kilitli" => Report::Desktop(Desktop::Locked),
        "acik" => Report::Desktop(Desktop::Open(
            answer(&all)?
                .iter()
                .filter_map(|w| {
                    Some(Win {
                        id: w[0].as_u64()?,
                        program: text(&w[1]),
                        title: text(&w[2]),
                    })
                })
                .collect(),
        )),
        "kurulu" => Report::Programs(
            answer(&all)?
                .iter()
                .map(|p| Program {
                    id: text(&p[0]),
                    name: text(&p[1]),
                    file: text(&p[2]),
                })
                .collect(),
        ),
        "sahip" => Report::Owners(
            all.lines()
                .filter_map(|l| l.split_once(": "))
                // Several may share a file; "diversion by" is not a package.
                .filter_map(|(p, f)| Some((f.to_owned(), p.split(", ").next()?.to_owned())))
                .filter(|(_, p)| is_package(p))
                .collect(),
        ),
        "paketler" => Report::Packages(pairs().map(|(p, n)| (p.to_owned(), n == "1")).collect()),
        "guncelleme" => {
            let of = |name: &str| pairs().find(|(n, _)| *n == name).map(|(_, v)| v);
            Report::Updates(Updates {
                version: of("tahtapilot").unwrap_or_default().to_owned(),
                waiting: of("bekleyen").and_then(|n| n.parse().ok()).unwrap_or(0),
                checked: of("denetim").map_or_default(date),
                reboot: of("yeniden").is_some(),
            })
        }
        "plan" => {
            let mut lines = all.lines().map(str::to_owned);
            Report::Plan(lines.next()?, lines.collect())
        }
        "is" => Report::Job(job(&all)?),
        "gorev" if all.trim().is_empty() => Report::Tasks(None),
        "gorev" => Report::Tasks(Some(tasks(&all)?)),
        _ => return None,
    })
}

fn stats(all: &str) -> Stats {
    let mut s = Stats::default();
    let mut free = 0;
    for line in all.lines() {
        let mut words = line.split_whitespace();
        let name = words.next().unwrap_or_default();
        let mut n = || {
            words
                .next()
                .and_then(|w| w.parse::<u64>().ok())
                .unwrap_or(0)
        };
        match name {
            "cpu" => s.cpu = (n(), n()),
            "temp" => s.heat = Some(n() / 1000).filter(|t| *t > 0),
            "MemTotal:" => s.memory.1 = n() * 1024,
            "MemAvailable:" => free = n() * 1024,
            "disk" => {
                let (size, left) = (n(), n());
                s.disk = (size.saturating_sub(left), size);
            }
            "up" => s.up = Duration::from_secs(n()),
            _ => {}
        }
    }
    s.memory.0 = s.memory.1.saturating_sub(free);
    s
}

/// `19 12 01.30` in words.
pub fn date(text: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
        "Kasım", "Aralık",
    ];
    let mut words = text.split(' ');
    let (Some(day), Some(month), Some(time)) = (words.next(), words.next(), words.next()) else {
        return String::new();
    };
    let month = month.parse::<usize>().ok().and_then(|m| m.checked_sub(1));
    month
        .and_then(|m| MONTHS.get(m))
        .map_or_else(String::new, |m| format!("{day} {m}, {time}"))
}

fn catalogue(raw: &[u8]) -> Option<Vec<Offer>> {
    let mut plain = Vec::new();
    if raw.starts_with(&[0x1F, 0x8B]) {
        let limit = 32 << 20;
        let mut from = flate2::read::GzDecoder::new(raw).take(limit);
        from.read_to_end(&mut plain).ok()?;
    } else {
        plain.extend_from_slice(raw);
    }
    let all: serde_json::Map<String, Value> = serde_json::from_slice(&plain).ok()?;
    let mut offers: Vec<(f64, Offer)> = all
        .into_iter()
        .filter(|(package, _)| is_package(package))
        .map(|(package, about)| {
            let name = text(&about["prettyname"]["tr"]);
            let of = |list: &str| text(&about[list][0]["tr"]);
            let kind = Some(of("subcategory"))
                .filter(|k| !k.is_empty())
                .unwrap_or_else(|| capital(&of("category")));
            let offer = Offer {
                name: if name.is_empty() {
                    package.clone()
                } else {
                    name
                },
                package,
                kind,
            };
            (about["popularity"].as_f64().unwrap_or(0.0), offer)
        })
        .collect();
    offers.sort_by(|a, b| b.0.total_cmp(&a.0));
    Some(offers.into_iter().map(|(_, offer)| offer).collect())
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    match letters.next() {
        Some('i') => format!("İ{}", letters.as_str()),
        Some(c) => c.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

fn job(all: &str) -> Option<Job> {
    let mut lines = all.lines();
    let (work, package) = lines.next()?.split_once(' ')?;
    let work = match work {
        "kur" => Work::Install,
        "kaldir" => Work::Remove,
        "guncelle" => Work::Upgrade,
        _ => return None,
    };
    let code = lines.next()?;
    let rest: Vec<&str> = lines.collect();
    let at = match code {
        "0" => At::Done,
        "-" => progress(rest.first().unwrap_or(&"")),
        _ => {
            log::write(&format!(
                "{package}: apt ended with {code}:\n{}",
                rest.join("\n")
            ));
            At::Failed(why(&rest.join("\n")))
        }
    };
    Some(Job {
        work,
        package: package.to_owned(),
        at,
    })
}

/// `dlstatus:2:31.5:…` or `pmstatus:vlc:40.0:…`.
fn progress(line: &str) -> At {
    let mut parts = line.split(':');
    let kind = parts.next();
    // A package's name may carry its architecture after a colon.
    let part = parts
        .skip(1)
        .take(2)
        .find_map(|p| p.parse::<f32>().ok())
        .map(|p| (p / 100.0).clamp(0.0, 1.0));
    match (kind, part) {
        // Also said all the while the package lists are fetched.
        (Some("dlstatus"), Some(part)) if part > 0.0 => At::Downloading(part),
        (Some("pmstatus"), Some(part)) => At::Unpacking(part),
        _ => At::Starting,
    }
}

fn why(said: &str) -> &'static str {
    let has = |words: &[&str]| words.iter().any(|w| said.contains(w));
    if has(&["No space left", "enough free space"]) {
        "Tahtada yer kalmadı."
    } else if has(&["Could not get lock", "Unable to acquire"]) {
        "Tahtada başka bir kurulum sürüyor."
    } else if has(&["Unable to locate package", "no installation candidate"]) {
        "Program, tahtanın deposunda yok."
    } else if has(&["Failed to fetch", "Temporary failure", "Could not resolve"]) {
        "Pardus deposuna ulaşılamadı."
    } else if has(&["unmet dependencies", "held broken"]) {
        "Programın gerektirdiği paketler kurulamıyor."
    } else {
        "Ayrıntı, bu bilgisayardaki günlükte."
    }
}

#[derive(Default)]
struct Shared {
    child: Mutex<Option<Child>>,
    closed: AtomicBool,
}

pub type Tell = Arc<dyn Fn(News) + Send + Sync>;

/// Connected until it is dropped.
pub struct Session {
    shared: Arc<Shared>,
    commands: Sender<String>,
}

impl Session {
    /// `shell` runs a command on the board, given as the last argument.
    pub fn open(mut shell: Vec<String>, tell: Tell) -> Self {
        shell.push("exec bash -s".to_owned());
        let shared = Arc::new(Shared::default());
        let (commands, given) = mpsc::channel();
        let own = Arc::clone(&shared);
        thread::spawn(move || {
            while !own.closed.load(Ordering::Relaxed) {
                let why = session(&shell, &own, &given, &tell);
                if own.closed.load(Ordering::Relaxed) {
                    return;
                }
                tell(News::Down(why));
                // What was clicked meanwhile must not happen later.
                let until = Instant::now() + AGAIN_AFTER;
                while Instant::now() < until && !own.closed.load(Ordering::Relaxed) {
                    let left = until.saturating_duration_since(Instant::now());
                    if given.recv_timeout(left) == Err(RecvTimeoutError::Disconnected) {
                        return;
                    }
                }
            }
        });
        Self { shared, commands }
    }

    pub fn send(&self, command: String) {
        let _ = self.commands.send(command);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::Relaxed);
        kill(&self.shared);
    }
}

fn kill(shared: &Shared) {
    if let Some(mut child) = lock(&shared.child).take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// One connection; returns why it ended.
fn session(shell: &[String], shared: &Shared, given: &Receiver<String>, tell: &Tell) -> String {
    let mut child = match link::start(shell) {
        Ok(child) => child,
        Err(e) => return explain(Some(&e), ""),
    };
    let (Some(mut to), Some(from), Some(errors)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        return explain(None, "");
    };
    lock(&shared.child).replace(child);
    if shared.closed.load(Ordering::Relaxed) {
        kill(shared);
    }
    let said = Said::listen(errors);
    let tell = Arc::clone(tell);
    let reader = thread::spawn(move || {
        for line in BufReader::new(from).lines().map_while(Result::ok) {
            match read(&line) {
                Some(report) => tell(News::Report(report)),
                None => log::write(&format!("not understood from the board: {line:.200}")),
            }
        }
    });
    // A carriage return would become part of a command there.
    let mut error = to.write_all(SCRIPT.replace('\r', "").as_bytes()).err();
    while error.is_none() && !reader.is_finished() {
        match given.recv_timeout(Duration::from_millis(100)) {
            Ok(command) => error = to.write_all(format!("{command}\n").as_bytes()).err(),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    drop(to);
    kill(shared);
    let said = said.all();
    if !shared.closed.load(Ordering::Relaxed) {
        log::write(&format!("panel disconnected, {error:?}, said:\n{said}"));
    }
    explain(None, &said)
}

fn explain(error: Option<&std::io::Error>, said: &str) -> String {
    link::reason(error, said)
        .unwrap_or("Tahtayla bağlantı kesildi.")
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(kind: &str, body: &str) -> Option<Report> {
        read(&format!("{kind}\t{}", STANDARD.encode(body)))
    }

    #[test]
    fn the_boards_own_answers_are_read() {
        // As the classroom board sent them, 2026-12-19.
        let stats = "cpu 98258839 97418012 40891 0\ntemp 41000\nMemTotal: 40803352\nMemAvailable: 38186084\ndisk 975173664768 860588228608\nup 61642\n";
        assert_eq!(
            line("durum", stats),
            Some(Report::Stats(Stats {
                cpu: (98_258_839, 97_418_012),
                heat: Some(41),
                memory: (2_617_268 * 1024, 40_803_352 * 1024),
                disk: (114_585_436_160, 975_173_664_768),
                up: Duration::from_secs(61_642),
            }))
        );
        let updates = "tahtapilot 0.364\nbekleyen 3\ndenetim 19 12 01.30\nyeniden 1\n";
        assert_eq!(
            line("guncelleme", updates),
            Some(Report::Updates(Updates {
                version: "0.364".into(),
                waiting: 3,
                checked: "19 Aralık, 01.30".into(),
                reboot: true,
            }))
        );
        let empty = line("acik", "(true, '\"%5B%5D\"')\n");
        assert_eq!(empty, Some(Report::Desktop(Desktop::Open(vec![]))));
        for (word, is) in [
            ("oturum\n", Desktop::LoggedOut),
            ("kilitli\n", Desktop::Locked),
        ] {
            assert_eq!(line("acik", word), Some(Report::Desktop(is)));
        }
        let one = r#"(true, '"%5B%5B7%2Cnull%2C%22Ders%20%C5%9F%27%22%5D%5D"')"#;
        assert_eq!(
            line("acik", one),
            Some(Report::Desktop(Desktop::Open(vec![Win {
                id: 7,
                program: String::new(),
                title: "Ders ş'".into()
            }])))
        );
        let owners =
            "diversion by x from: /a\nvlc: /usr/share/applications/vlc.desktop\na, b: /c\n";
        let Some(Report::Owners(owners)) = line("sahip", owners) else {
            panic!()
        };
        assert_eq!(owners["/usr/share/applications/vlc.desktop"], "vlc");
        assert_eq!((owners["/c"].as_str(), owners.len()), ("a", 2));
        assert_eq!(
            line("plan", "vlc\nvlc\nvlc-l10n\n"),
            Some(Report::Plan(
                "vlc".into(),
                vec!["vlc".into(), "vlc-l10n".into()]
            ))
        );
        for bad in ["acik\t!", "acik", "", "baska\tYQ=="] {
            assert_eq!(read(bad), None, "{bad}");
        }
        assert_eq!(line("acik", "(false, 'ReferenceError')"), None);
    }

    #[test]
    fn the_tasks_go_there_and_back() {
        // As the board's own program said them, 2026-12-19.
        let said = r#"{"clean":null,"prepare":{"asked":false,"at":1797666226,"closed":1,"errors":[],"left":["Yazı"],"missing":[],"opened":1,"result":"done","when":"19 12 10.43"},"running":["clean"],"settings":{"changed":7,"clean":{"at":"02:00","days":"all","on":false},"prepare":{"at":"08:15","days":"weekdays","on":true,"programs":["a b.desktop"],"volume":35}}}"#;
        let Some(Report::Tasks(Some(tasks))) = line("gorev", said) else {
            panic!()
        };
        let s = &tasks.settings;
        assert_eq!((s.prepare.at, s.volume), (8 * 60 + 15, Some(35)));
        assert!(s.prepare.weekdays && !s.clean.weekdays);
        assert_eq!(tasks.running, ["clean"]);
        let command = s.command();
        let sent = command.strip_prefix("gorevayar ").unwrap();
        assert!(!sent.contains(' '));
        let sent: Value = serde_json::from_slice(&decode(sent).unwrap()).unwrap();
        assert_eq!(TaskSettings::read(&sent).as_ref(), Some(s));
        // Nothing the board would not know.
        assert_eq!(
            sent["clean"],
            json!({"at": "02:00", "days": "all", "on": false})
        );
        assert_eq!(sent.as_object().unwrap().len(), 2);
        assert_eq!(line("gorev", ""), Some(Report::Tasks(None)));
    }

    #[test]
    fn the_catalogue_is_sorted_by_use() {
        let all = r#"{"gimp": {"prettyname": {"tr": "GIMP"}, "popularity": 0.1, "category": [{"tr": "internet"}], "subcategory": []},
            "kot;rm": {"popularity": 9},
            "vlc": {"popularity": 0.5, "subcategory": [{"tr": "Oynatıcı"}]}}"#;
        let offers = vec![
            Offer {
                package: "vlc".into(),
                name: "vlc".into(),
                kind: "Oynatıcı".into(),
            },
            Offer {
                package: "gimp".into(),
                name: "GIMP".into(),
                kind: "İnternet".into(),
            },
        ];
        assert_eq!(line("depo", all), Some(Report::Catalogue(Some(offers))));
        assert_eq!(line("depo", "\n"), Some(Report::Catalogue(None)));
    }

    #[test]
    fn an_installation_is_followed_to_its_end() {
        let at = |rest: &str| match line("is", &format!("kur vlc\n{rest}")) {
            Some(Report::Job(job)) => job.at,
            other => panic!("{other:?}"),
        };
        assert_eq!(at("-\n"), At::Starting);
        assert_eq!(
            at("-\ndlstatus:2:25:Retrieving file"),
            At::Downloading(0.25)
        );
        assert_eq!(at("-\ndlstatus:1:0:Retrieving"), At::Starting);
        assert_eq!(at("-\npmstatus:vlc:50.0:Unpacking vlc"), At::Unpacking(0.5));
        assert_eq!(
            at("-\npmstatus:libc6:amd64:50.0:Unpacking"),
            At::Unpacking(0.5)
        );
        assert_eq!(at("0\n"), At::Done);
        assert_eq!(
            at("100\nE: Failed to fetch http://depo"),
            At::Failed("Pardus deposuna ulaşılamadı.")
        );
    }

    #[test]
    fn nothing_from_the_board_becomes_a_command() {
        for good in ["vlc", "libstdc++6", "0ad", "python3.11"] {
            assert!(is_package(good), "{good}");
        }
        for bad in ["", "-y", "a b", "a;b", "A", "a$(b)", "a\nb"] {
            assert!(!is_package(bad), "{bad}");
        }
        let name = "a'); ş.desktop";
        let sent = encode(name);
        assert_eq!(sent, "a%27%29%3B%20%C5%9F.desktop");
        assert_eq!(decode(&sent).unwrap(), name.as_bytes());
    }

    #[cfg(unix)]
    #[test]
    fn commands_reach_the_script_and_old_ones_do_not() {
        // This computer plays the board: no desktop, perhaps no sensors.
        let (told, news) = mpsc::channel();
        let shell = ["sh", "-c"].map(str::to_owned).to_vec();
        let session = Session::open(
            shell,
            Arc::new(move |n| {
                let _ = told.send(n);
            }),
        );
        let wait = |want: fn(&News) -> bool| {
            let until = Instant::now() + Duration::from_secs(30);
            while Instant::now() < until {
                if news
                    .recv_timeout(Duration::from_secs(1))
                    .is_ok_and(|n| want(&n))
                {
                    return;
                }
            }
            panic!("nothing came");
        };
        wait(|n| matches!(n, News::Report(Report::Stats(s)) if s.memory.1 > 0 && s.disk.1 > 0));
        wait(|n| matches!(n, News::Report(Report::Updates(_))));
        session.send("plan yok-boyle-paket".to_owned());
        wait(
            |n| matches!(n, News::Report(Report::Plan(p, all)) if p == "yok-boyle-paket" && all.is_empty()),
        );
    }
}
