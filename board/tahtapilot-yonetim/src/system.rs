//! What the board is, its name, its clock, its language and its keyboard.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure, Session, as_user, session},
    login::write,
};

/// Where the board keeps them; elsewhere in the tests.
pub struct Places {
    hosts: PathBuf,
    locale: PathBuf,
    keyboard: PathBuf,
    lock: PathBuf,
}

impl Places {
    pub fn real() -> Self {
        Self::at(Path::new("/etc"), Path::new("/run"))
    }

    fn at(etc: &Path, run: &Path) -> Self {
        Self {
            hosts: etc.join("hosts"),
            locale: etc.join("default/locale"),
            // Read after `10-keyboard.conf`, the one ETAP brings.
            keyboard: etc.join("X11/xorg.conf.d/90-tahtapilot-klavye.conf"),
            lock: run.join("tahtapilot-sistem.lock"),
        }
    }

    /// One change of these files at a time, over all dashboards.
    fn hold(&self) -> Result<fs::File, Failure> {
        let lock = fs::File::create(&self.lock).and_then(|f| f.lock().map(|()| f));
        lock.map_err(|e| Failure::io(&e, self.lock.display()))
    }
}

const LANGUAGES: [&str; 2] = ["tr_TR.UTF-8", "en_US.UTF-8"];
/// As the page names them, and as X does: layout and variant.
const KEYBOARDS: [(&str, &str, &str); 3] =
    [("tr", "tr", ""), ("tr-f", "tr", "f"), ("us", "us", "")];

pub fn answer(board: &impl Board, at: &Places, what: &str, with: &Value) -> Answer {
    let text = |part: &str| with[part].as_str().ok_or_else(|| Failure::wrong(part));
    match what {
        "get" => get(board, at),
        "name" => rename(board, at, text("name")?),
        "zone" => {
            let zone = text("zone")?;
            let all = board.run("timedatectl", &["list-timezones"])?;
            if !all.lines().any(|z| z == zone) {
                return Err(Failure::wrong("zone"));
            }
            done(board.run("timedatectl", &["set-timezone", zone]))
        }
        "auto" => {
            let on = with["on"].as_bool().ok_or_else(|| Failure::wrong("on"))?;
            done(board.run(
                "timedatectl",
                &["set-ntp", if on { "true" } else { "false" }],
            ))
        }
        "sync" => {
            board.run("timedatectl", &["set-ntp", "true"])?;
            // Asks at once instead of at its next turn.
            done(board.run("systemctl", &["restart", "systemd-timesyncd"]))
        }
        "clock" => {
            let now = with["now"].as_u64().ok_or_else(|| Failure::wrong("now"))?;
            // A clock far from the truth ends every secure connection, the one
            // this came over too: 2026 to 2100, and never over a right one.
            if !(1_780_000_000..4_100_000_000).contains(&now) {
                return Err(Failure::wrong("now"));
            }
            let clock = clock(board)?;
            if clock["auto"] == true && clock["synced"] == true {
                return Err(Failure::new("saat-dogru", ""));
            }
            board.run("date", &["--set", &format!("@{now}")])?;
            done(board.run("hwclock", &["--systohc"]))
        }
        "language" => {
            let language = text("language")?;
            if !languages(board).contains(&language) {
                return Err(Failure::wrong("language"));
            }
            done(board.run("update-locale", &[&format!("LANG={language}")]))
        }
        "keyboard" => keyboard(board, at, text("keyboard")?),
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

fn done(said: Result<String, Failure>) -> Answer {
    said.map(|_| Value::Null)
}

fn get(board: &impl Board, at: &Places) -> Answer {
    let host = board.run("hostnamectl", &["--json=short"])?;
    let host: Value =
        serde_json::from_str(&host).map_err(|e| Failure::new("program", e.to_string()))?;
    let processor = board.said("lscpu", &[]);
    let processor = |key: &str| value(&processor, key, ':');
    let cards = board.said("lspci", &["-mm"]);
    let locale = fs::read_to_string(&at.locale).unwrap_or_default();
    let zones = board.run("timedatectl", &["list-timezones"])?;
    Ok(json!({
        "name": host["Hostname"],
        "maker": host["HardwareVendor"],
        "model": host["HardwareModel"],
        "serial": host["HardwareSerial"],
        "firmware": host["FirmwareVersion"],
        "system": host["OperatingSystemPrettyName"],
        "kernel": host["KernelRelease"],
        "processor": processor("Model name"),
        "cores": processor("CPU(s)").and_then(|n| n.parse::<u32>().ok()),
        "graphics": cards.lines().find_map(graphics),
        "clock": clock(board)?,
        "zones": zones.lines().collect::<Vec<_>>(),
        "language": value(&locale, "LANG", '=').map(|l| l.trim_matches('"')),
        "languages": languages(board),
        "keyboard": match session(board) {
            Ok(session) => in_use(board, &session),
            Err(_) => kept(at),
        },
    }))
}

fn value<'a>(text: &'a str, key: &str, sign: char) -> Option<&'a str> {
    let mut lines = text.lines();
    lines.find_map(|l| Some(l.strip_prefix(key)?.strip_prefix(sign)?.trim()))
}

/// `00:02.0 "VGA compatible controller" "Intel Corporation" "Alder Lake-P …" …`
fn graphics(line: &str) -> Option<&str> {
    let parts: Vec<&str> = line.split('"').collect();
    let kind = *parts.get(1)?;
    let shows = ["VGA", "3D", "Display"].iter().any(|k| kind.starts_with(k));
    shows.then(|| parts.get(5).copied()).flatten()
}

fn clock(board: &impl Board) -> Answer {
    let said = board.run("timedatectl", &["show"])?;
    let is = |key: &str| value(&said, key, '=') == Some("yes");
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    Ok(json!({
        "zone": value(&said, "Timezone", '='),
        "auto": is("NTP"),
        "synced": is("NTPSynchronized"),
        "now": now.map_or(0, |d| d.as_secs()),
    }))
}

/// Those of ours that the board has.
fn languages(board: &impl Board) -> Vec<&'static str> {
    let has = board.said("locale", &["-a"]).to_lowercase();
    let mut all = LANGUAGES.to_vec();
    all.retain(|l| {
        let short = l.to_lowercase().replace("utf-8", "utf8");
        has.lines().any(|h| h == short)
    });
    all
}

/// What was chosen here, for the next start.
fn kept(at: &Places) -> Option<&'static str> {
    let text = fs::read_to_string(&at.keyboard).ok()?;
    let mut all = KEYBOARDS.into_iter();
    all.find_map(|(id, l, v)| (text == section(l, v)).then_some(id))
}

/// What is typed with now, when it is one of ours.
fn in_use(board: &impl Board, session: &Session) -> Option<&'static str> {
    let said = as_user(board, session, &["setxkbmap", "-query"]).ok()?;
    let layout = value(&said, "layout", ':')?;
    let variant = value(&said, "variant", ':').unwrap_or_default();
    let one = KEYBOARDS.iter();
    one.copied()
        .find_map(|(id, l, v)| (l == layout && v == variant).then_some(id))
}

fn section(layout: &str, variant: &str) -> String {
    format!(
        "# TahtaPilot: the keyboard chosen on the dashboard.\n\
         Section \"InputClass\"\n\
         \tIdentifier \"tahtapilot-klavye\"\n\
         \tMatchIsKeyboard \"on\"\n\
         \tOption \"XkbLayout\" \"{layout}\"\n\
         \tOption \"XkbVariant\" \"{variant}\"\n\
         EndSection\n"
    )
}

/// From the next start by the file, on the open desktop at once; whether there
/// was one.
fn keyboard(board: &impl Board, at: &Places, id: &str) -> Answer {
    let one = KEYBOARDS.into_iter().find(|k| k.0 == id);
    let (_, layout, variant) = one.ok_or_else(|| Failure::wrong("keyboard"))?;
    let _held = at.hold()?;
    let old = fs::read_to_string(&at.keyboard).ok();
    write(&at.keyboard, Some(&section(layout, variant)))?;
    let Ok(session) = session(board) else {
        return Ok(json!(false));
    };
    let now = ["setxkbmap", "-layout", layout, "-variant", variant];
    if let Err(e) = as_user(board, &session, &now) {
        write(&at.keyboard, old.as_deref())?;
        return Err(e);
    }
    Ok(json!(true))
}

fn rename(board: &impl Board, at: &Places, name: &str) -> Answer {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    let edge = name.starts_with('-') || name.ends_with('-');
    let number = name.bytes().all(|b| b.is_ascii_digit());
    if name.len() > 30 || edge || number || name == "localhost" || !name.bytes().all(plain) {
        return Err(Failure::new("tahta-adi", ""));
    }
    let _held = at.hold()?;
    let old = board.run("hostnamectl", &["--static"])?;
    let failed = |e: std::io::Error| Failure::io(&e, at.hosts.display());
    let hosts = fs::read_to_string(&at.hosts).map_err(failed)?;
    // First, so that the board finds itself by its name at every moment.
    write(&at.hosts, Some(&named(&hosts, &old, &[name, &old])))?;
    if let Err(e) = board.run("hostnamectl", &["set-hostname", name]) {
        write(&at.hosts, Some(&hosts))?;
        return Err(e);
    }
    write(&at.hosts, Some(&named(&hosts, &old, &[name])))?;
    Ok(Value::Null)
}

/// The names of the board itself are on the line of 127.0.1.1 (Debian).
fn named(hosts: &str, old: &str, names: &[&str]) -> String {
    let own = |l: &&str| l.split_whitespace().next() == Some("127.0.1.1");
    let mut lines: Vec<&str> = hosts.lines().collect();
    // Other names somebody gave it stay.
    let more = lines.iter().filter(|l| own(l));
    let more = more.flat_map(|l| l.split_whitespace().skip(1));
    let more = more.filter(|n| *n != old && !names.contains(n));
    let all: Vec<&str> = names.iter().copied().chain(more).collect();
    let line = format!("127.0.1.1\t{}", all.join(" "));
    let at = lines.iter().position(own);
    lines.retain(|l| !own(l));
    // After `127.0.0.1 localhost`, where Debian has it.
    lines.insert(at.unwrap_or(1).min(lines.len()), &line);
    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    const HOSTS: &str = "127.0.0.1 localhost\n127.0.1.1 etap\n\n::1     localhost ip6-localhost\n";

    fn board() -> Fake {
        Fake::logged_in()
            .on("hostnamectl --json", &[r#"{"Hostname":"etap","HardwareVendor":"Decenta","HardwareModel":"S24","HardwareSerial":"A1","FirmwareVersion":"103","OperatingSystemPrettyName":"Pardus ETAP","KernelRelease":"6.12"}"#])
            .on("hostnamectl --static", &["etap"])
            .on("lscpu", &["CPU(s):                 16\nModel name:             12th Gen Intel\nCPU(s) scaling MHz: 20%"])
            .on("lspci", &["00:00.0 \"Host bridge\" \"Intel Corporation\" \"Device 4621\"\n00:02.0 \"VGA compatible controller\" \"Intel Corporation\" \"Alder Lake-P\" -r0c \"Intel\" \"Iris\""])
            .on("list-timezones", &["Europe/Istanbul\nEurope/London"])
            .on("timedatectl show", &["Timezone=Europe/Istanbul\nNTP=yes\nNTPSynchronized=yes"])
            .on("locale -a", &["C\nC.utf8\nen_US.utf8\ntr_TR.utf8"])
            .on("setxkbmap -query", &["rules:      evdev\nmodel:      pc105\nlayout:     tr"])
    }

    fn places(dir: &tempfile::TempDir) -> Places {
        let at = Places::at(dir.path(), dir.path());
        fs::create_dir(dir.path().join("default")).unwrap();
        fs::write(&at.hosts, HOSTS).unwrap();
        fs::write(&at.locale, "LANG=tr_TR.UTF-8\nLC_CTYPE=en_US.UTF-8\n").unwrap();
        at
    }

    #[test]
    fn what_the_board_is() {
        let dir = tempfile::tempdir().unwrap();
        let mut said = answer(&board(), &places(&dir), "get", &Value::Null).unwrap();
        assert!(said["clock"]["now"].take().as_u64().unwrap() > 1_700_000_000);
        assert_eq!(
            said,
            json!({
                "name": "etap", "maker": "Decenta", "model": "S24", "serial": "A1",
                "firmware": "103", "system": "Pardus ETAP", "kernel": "6.12",
                "processor": "12th Gen Intel", "cores": 16, "graphics": "Alder Lake-P",
                "clock": {"zone": "Europe/Istanbul", "auto": true, "synced": true, "now": null},
                "zones": ["Europe/Istanbul", "Europe/London"],
                "language": "tr_TR.UTF-8", "languages": ["tr_TR.UTF-8", "en_US.UTF-8"],
                "keyboard": "tr",
            })
        );
    }

    #[test]
    fn a_keyboard_of_somebody_elses_is_not_called_ours() {
        let dir = tempfile::tempdir().unwrap();
        let at = places(&dir);
        write(&at.keyboard, Some(&section("us", ""))).unwrap();
        let other = Fake::logged_in()
            .on("hostnamectl --json", &["{}"])
            .on("setxkbmap -query", &["layout:     tr,us"]);
        let keyboard = |b: &Fake| answer(b, &at, "get", &Value::Null).unwrap()["keyboard"].take();
        assert_eq!(keyboard(&other), Value::Null);
        // Nobody is logged in: what the next start will have.
        let nobody = Fake::default().on("hostnamectl --json", &["{}"]);
        assert_eq!(keyboard(&nobody), "us");
    }

    #[test]
    fn the_board_gets_another_name() {
        let dir = tempfile::tempdir().unwrap();
        let at = places(&dir);
        let board = board();
        answer(&board, &at, "name", &json!({"name": "tahta-3a"})).unwrap();
        assert_eq!(board.called("hostnamectl set-hostname tahta-3a"), 1);
        let hosts = || fs::read_to_string(&at.hosts).unwrap();
        assert_eq!(hosts(), HOSTS.replace(" etap", "\ttahta-3a"));
        for bad in [
            "",
            "-a",
            "a-",
            "Tahta",
            "a b",
            "a\nb",
            "a.b",
            "çam",
            "12",
            "localhost",
        ] {
            let no = answer(&board, &at, "name", &json!({"name": bad}));
            assert_eq!(no.unwrap_err().code, "tahta-adi", "{bad}");
        }
        assert_eq!(board.called("set-hostname"), 1);
        // Not taken: the file is as it was.
        fs::write(&at.hosts, HOSTS).unwrap();
        let fails = self::board().on("set-hostname", &["!no"]);
        answer(&fails, &at, "name", &json!({"name": "yeni"})).unwrap_err();
        assert_eq!(hosts(), HOSTS);
        // Without a line of its own it gets one.
        assert_eq!(
            named("127.0.0.1 localhost\n::1 localhost\n", "b", &["a", "b"]),
            "127.0.0.1 localhost\n127.0.1.1\ta b\n::1 localhost\n"
        );
        assert_eq!(named("", "", &["a"]), "127.0.1.1\ta\n");
        assert_eq!(
            named("127.0.1.1 b.okul b yazici # x", "b", &["a"]),
            "127.0.1.1\ta b.okul yazici # x\n"
        );
    }

    /// It looks at the files while the name changes.
    struct Looks<'a>(Fake, &'a Places);

    impl Board for Looks<'_> {
        fn run_for(
            &self,
            limit: std::time::Duration,
            program: &str,
            args: &[&str],
        ) -> Result<String, Failure> {
            if args.first() == Some(&"set-hostname") {
                let hosts = fs::read_to_string(&self.1.hosts).unwrap();
                assert!(hosts.contains("127.0.1.1\tyeni etap\n"), "{hosts}");
                // Nobody else is at it.
                let lock = fs::File::open(&self.1.lock).unwrap();
                assert!(lock.try_lock().is_err());
            }
            self.0.run_for(limit, program, args)
        }

        fn said_for(&self, limit: std::time::Duration, program: &str, args: &[&str]) -> String {
            self.0.said_for(limit, program, args)
        }

        fn feed(&self, program: &str, args: &[&str], input: &str) -> Answer {
            self.0.feed(program, args, input)
        }

        fn sleep(&self, _: std::time::Duration) {}

        fn panel(
            &self,
            _: &[u8],
            _: Option<std::time::Duration>,
        ) -> Result<Option<crate::panel::Reply>, Failure> {
            Ok(None)
        }
    }

    #[test]
    fn the_board_finds_itself_while_its_name_changes() {
        let dir = tempfile::tempdir().unwrap();
        let at = places(&dir);
        let board = Looks(board(), &at);
        answer(&board, &at, "name", &json!({"name": "yeni"})).unwrap();
        assert_eq!(board.0.called("set-hostname yeni"), 1);
        // No half-written file is left beside it.
        assert!(!dir.path().join("hosts.yeni").exists());
    }

    #[test]
    fn a_right_clock_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let at = places(&dir);
        let now = json!({"now": 1_797_700_000_u64});
        let right = board();
        let no = answer(&right, &at, "clock", &now).unwrap_err();
        assert_eq!((no.code, right.called("date --set")), ("saat-dogru", 0));
        let wrong = Fake::default().on("timedatectl show", &["NTP=yes\nNTPSynchronized=no"]);
        answer(&wrong, &at, "clock", &now).unwrap();
        assert_eq!(wrong.called("date --set @1797700000"), 1);
        assert_eq!(wrong.called("hwclock --systohc"), 1);
        for bad in [json!(0), json!(99_999_999_999_u64), json!("x")] {
            let no = answer(&wrong, &at, "clock", &json!({"now": bad}));
            assert_eq!(no.unwrap_err().code, "istek");
        }
        for (zone, fine) in [("Europe/London", true), ("../x", false), ("--help", false)] {
            let said = answer(&right, &at, "zone", &json!({"zone": zone}));
            assert_eq!(said.is_ok(), fine);
        }
        assert_eq!(right.called("set-timezone"), 1);
        answer(&right, &at, "auto", &json!({"on": false})).unwrap();
        assert_eq!(right.called("set-ntp false"), 1);
    }

    #[test]
    fn language_and_keyboard() {
        let dir = tempfile::tempdir().unwrap();
        let at = places(&dir);
        let board = board();
        answer(&board, &at, "language", &json!({"language": "en_US.UTF-8"})).unwrap();
        assert_eq!(board.called("update-locale LANG=en_US.UTF-8"), 1);
        let no = answer(&board, &at, "language", &json!({"language": "de_DE.UTF-8"}));
        assert_eq!(no.unwrap_err().code, "istek");

        answer(&board, &at, "keyboard", &json!({"keyboard": "tr-f"})).unwrap();
        assert_eq!(board.called("setxkbmap -layout tr -variant f"), 1);
        let text = fs::read_to_string(&at.keyboard).unwrap();
        assert!(text.contains("\"XkbLayout\" \"tr\"") && text.contains("\"XkbVariant\" \"f\""));
        let no = answer(&board, &at, "keyboard", &json!({"keyboard": "x"}));
        assert_eq!(no.unwrap_err().code, "istek");
        // The desktop does not take it: the file says what it said.
        let fails = Fake::logged_in().on("-layout", &["!no"]);
        answer(&fails, &at, "keyboard", &json!({"keyboard": "us"})).unwrap_err();
        assert_eq!(kept(&at), Some("tr-f"));
        // At the login screen it is for the next start.
        let nobody = Fake::default();
        let now = answer(&nobody, &at, "keyboard", &json!({"keyboard": "us"}));
        assert_eq!((now.unwrap(), kept(&at)), (json!(false), Some("us")));
    }
}
