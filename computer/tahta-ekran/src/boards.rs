//! The boards this computer manages: their list, which one this window is for,
//! and how a board that has just enrolled is made ready (ADR 0023, point 15).
//!
//! The list is `%USERPROFILE%\.tahtapilot\tahtalar.json`, one
//! `{"id", "name"}` for each board. The entry with a `host` is reached by that
//! name from `~/.ssh/config`, as `ssh tahta` is; every other one by its id
//! through `tp-tunel`, with nothing written into that file.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::Instant,
};

use serde_json::{Value, json};

use crate::{
    files::{LEAVE, WARNED_TIME},
    log, others,
    paint::{Strip, Tone},
    wake::{self, Card},
};

const LONGEST_NAME: usize = 40;
/// What a board needs before this computer can manage it. `@KEY@` is the
/// computer's public key. Each `TP:` line is read by `prepared`.
const PREPARE: &str = include_str!("prepare.sh");
const WHO: &str = include_str!("who.sh");
const SHOW: &str = include_str!("show.sh");
/// The same three for a Windows board, whose lab `root` is PowerShell (ADR 0041).
const PREPARE_WINDOWS: &str = include_str!("prepare.ps1");
const WHO_WINDOWS: &str = include_str!("who.ps1");
const SHOW_WINDOWS: &str = include_str!("show.ps1");
/// The most the board allows.
const PREPARE_SECONDS: &str = "300";
/// How often a board that is still installing is asked.
const PREPARE_TIMES: u8 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    /// 64 hexadecimal digits; empty only for a `host` whose id is not known.
    pub id: String,
    pub name: String,
    /// Its name in `~/.ssh/config`.
    pub host: Option<String>,
    /// What it hears a call with while it is off; empty until it has told.
    pub cards: Vec<Card>,
}

impl Board {
    fn read(from: &Value) -> Option<Self> {
        let text = |key: &str| from[key].as_str().unwrap_or_default().to_owned();
        let host = Some(text("host")).filter(|h| is_host(h));
        let id = text("id");
        if !(is_id(&id) || host.is_some() && id.is_empty()) {
            return None;
        }
        let name = name(&text("name"))?;
        let cards = wake::cards(&from["cards"]);
        Some(Self {
            id,
            name,
            host,
            cards,
        })
    }

    fn written(&self) -> Value {
        let mut out = json!({ "id": self.id, "name": self.name });
        if let Some(host) = &self.host {
            out["host"] = json!(host);
        }
        if !self.cards.is_empty() {
            out["cards"] = self.cards.iter().map(Card::written).collect();
        }
        out
    }

    /// How `ssh` finds it, after its other options.
    pub fn target(&self, home: &Path) -> Vec<String> {
        if let Some(host) = &self.host {
            return vec![host.clone()];
        }
        let at = |inside: &str| slashes(&home.join(inside));
        let (key, known) = (at(".ssh/tahta_ed25519"), slashes(&known_hosts(home)));
        vec![
            "-F".into(),
            "none".into(),
            format!(r#"-oProxyCommand="{}" {}"#, tool(home, "tp-tunel"), self.id),
            format!(r#"-oIdentityFile="{key}""#),
            "-oIdentitiesOnly=yes".into(),
            format!(r#"-oUserKnownHostsFile="{known}""#),
            "-oStrictHostKeyChecking=yes".into(),
            format!("root@{}", alias(&self.id)),
        ]
    }
}

fn known_hosts(home: &Path) -> PathBuf {
    home.join(".ssh/known_hosts_tahtalar")
}

/// The name its host key is kept under.
fn alias(id: &str) -> String {
    format!("tahta-{id}")
}

pub fn is_id(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// It becomes an argument of `ssh`: never an option.
fn is_host(text: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.".contains(&b);
    !text.is_empty() && !text.starts_with('-') && text.bytes().all(plain)
}

/// What a person typed as a board's name, or `None`.
pub fn name(typed: &str) -> Option<String> {
    let words: Vec<&str> = typed.split_whitespace().collect();
    let name = words.join(" ");
    let fits = (1..=LONGEST_NAME).contains(&name.chars().count());
    (fits && !name.chars().any(char::is_control)).then_some(name)
}

/// A backslash would be read as an escape in an option of `ssh`.
fn slashes(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// One of the project's own programs: beside this one, as the installer puts
/// it, or as `cargo install` leaves it.
pub fn tool(home: &Path, name: &str) -> String {
    let beside = std::env::current_exe().ok();
    let beside = beside.as_deref().and_then(Path::parent).map(Path::to_owned);
    beside
        .into_iter()
        .chain([home.join(".cargo/bin")])
        .map(|dir| {
            dir.join(name)
                .with_extension(std::env::consts::EXE_EXTENSION)
        })
        .find(|path| path.is_file())
        .map_or_else(|| name.to_owned(), |path| slashes(&path))
}

/// A list another computer was given, as this one keeps it; `None` without a
/// single board in it.
pub fn list(given: &Value) -> Option<String> {
    let all = given.as_array()?.iter().filter_map(Board::read);
    let all: Vec<Value> = all
        .filter(|b| b.host.is_none())
        .map(|b| b.written())
        .collect();
    (!all.is_empty()).then(|| format!("{:#}\n", Value::from(all)))
}

/// The boards, and where they are kept.
#[derive(Debug, Clone)]
pub struct Boards {
    home: PathBuf,
    pub all: Vec<Board>,
}

impl Boards {
    pub fn load() -> Self {
        let home = std::env::home_dir().unwrap_or_default();
        Self::load_from(home.clone()).unwrap_or_else(|e| {
            log::write(&format!("the list of boards: {e}"));
            Self {
                home,
                all: vec![first()],
            }
        })
    }

    /// Fails on a list that is there and cannot be read: it must not be
    /// written over.
    fn load_from(home: PathBuf) -> io::Result<Self> {
        let mut all: Vec<Board> = match fs::read_to_string(file(&home)) {
            Ok(text) => serde_json::from_str::<Vec<Value>>(&text)?
                .iter()
                .map(|v| {
                    Board::read(v).ok_or_else(|| io::Error::other(format!("not a board: {v}")))
                })
                .collect::<io::Result<_>>()?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e),
        };
        if all.is_empty() {
            all.push(first());
        }
        Ok(Self { home, all })
    }

    /// The board with this id, the first one only when none is asked for:
    /// nobody may manage another board than the one they chose.
    pub fn choose(&self, id: Option<&str>) -> Option<Board> {
        let wanted = |b: &&Board| id.is_none_or(|id| b.id == id);
        self.all.iter().find(wanted).cloned()
    }

    /// `ssh` with its options, and what finds that board.
    pub fn reach(&self, ssh: &[String], board: &Board) -> Vec<String> {
        let mut command = ssh.to_vec();
        command.extend(board.target(self.home()));
        command
    }

    /// As it is written now: another window may have added to it.
    pub fn again(&self) -> Self {
        Self::load_from(self.home.clone()).unwrap_or_else(|_| self.clone())
    }

    #[cfg(test)]
    pub fn of(all: Vec<Board>) -> Self {
        let home = PathBuf::new();
        Self { home, all }
    }

    /// Those that have not been given this computer's key: their host keys
    /// came with that.
    pub fn strangers(&self) -> Vec<String> {
        let known = fs::read_to_string(known_hosts(&self.home)).unwrap_or_default();
        let known: Vec<&str> = known.lines().filter_map(|l| l.split(' ').next()).collect();
        let all = self.all.iter().filter(|b| b.host.is_none());
        all.filter(|b| !known.contains(&alias(&b.id).as_str()))
            .map(|b| b.id.clone())
            .collect()
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    /// As the page is told.
    pub fn told(&self) -> Value {
        self.all
            .iter()
            .map(|b| {
                let mut used = b.cards.iter().filter(|c| c.cable).peekable();
                let usb = used.peek().is_some() && used.all(|c| c.usb);
                json!({ "id": b.id, "name": b.name, "wakes": !b.cards.is_empty(), "usb": usb })
            })
            .collect()
    }

    /// Gives a board its name, a new one after the others.
    pub fn put(&mut self, id: &str, name: &str) -> io::Result<()> {
        // Another window may have changed the list meanwhile.
        let _alone = self.alone()?;
        let mut now = Self::load_from(self.home.clone())?;
        if let Some(known) = now.all.iter_mut().find(|b| b.id == id) {
            name.clone_into(&mut known.name);
        } else {
            now.all.push(Board {
                id: id.to_owned(),
                name: name.to_owned(),
                host: None,
                cards: Vec::new(),
            });
        }
        self.write(now)
    }

    /// Takes a board off the list, and its host key with it; the board itself
    /// is not touched. `own` is the one this window is for.
    pub fn remove(&mut self, id: &str, own: &str) -> Result<(), Refused> {
        if !is_id(id) || id == own {
            return Err(("tahta-kendi", String::new()));
        }
        self.take(id).map_err(|e| {
            log::write(&format!("the list of boards: {e}"));
            ("tahta-yaz", e.to_string())
        })
    }

    fn take(&mut self, id: &str) -> io::Result<()> {
        let _alone = self.alone()?;
        let mut now = Self::load_from(self.home.clone())?;
        now.all.retain(|b| b.id != id);
        self.write(now)?;
        // Only a leftover if it fails: adding the board again replaces it.
        if let Err(e) = forget_host(&self.home, &alias(id)) {
            log::write(&format!("the known hosts: {e}"));
        }
        Ok(())
    }

    /// Puts the named boards first, in this order; the others follow as they
    /// stood, one that another window has just added too.
    pub fn order(&mut self, ids: &[String]) -> io::Result<()> {
        let _alone = self.alone()?;
        let mut now = Self::load_from(self.home.clone())?;
        now.all
            .sort_by_key(|b| ids.iter().position(|id| *id == b.id).unwrap_or(usize::MAX));
        self.write(now)
    }

    /// Writes down what a known board can be called with. An empty answer
    /// takes nothing away: it may only lack a program for the moment.
    pub fn keep_cards(&mut self, id: &str, cards: Vec<Card>) -> io::Result<()> {
        if cards.is_empty() {
            return Ok(());
        }
        let _alone = self.alone()?;
        let mut now = Self::load_from(self.home.clone())?;
        match now.all.iter_mut().find(|b| b.id == id && is_id(id)) {
            Some(known) if known.cards != cards => known.cards = cards,
            _ => {
                *self = now;
                return Ok(());
            }
        }
        self.write(now)
    }

    /// Between reading the list and writing it no other window may write its
    /// own. Held until it is dropped; a window that crashes lets go too.
    fn alone(&self) -> io::Result<fs::File> {
        let path = file(&self.home).with_extension("kilit");
        path.parent().map_or(Ok(()), fs::create_dir_all)?;
        let lock = fs::File::create(path)?;
        lock.lock()?;
        Ok(lock)
    }

    fn write(&mut self, now: Self) -> io::Result<()> {
        let list: Value = now.all.iter().map(Board::written).collect();
        replace(&file(&self.home), &format!("{list:#}\n"))?;
        *self = now;
        Ok(())
    }
}

/// What this program knew before there was a list.
fn first() -> Board {
    Board {
        id: String::new(),
        name: "Tahta".into(),
        host: Some("tahta".into()),
        cards: Vec::new(),
    }
}

pub fn file(home: &Path) -> PathBuf {
    home.join(".tahtapilot").join("tahtalar.json")
}

/// Never leaves half a file.
pub fn replace(path: &Path, text: &str) -> io::Result<()> {
    path.parent().map_or(Ok(()), fs::create_dir_all)?;
    let new = path.with_extension(format!("{}.yeni", std::process::id()));
    fs::write(&new, text)?;
    fs::rename(&new, path).inspect_err(|_| {
        let _ = fs::remove_file(&new);
    })
}

/// Why something with a board could not be done; the page has the sentence.
pub type Refused = (&'static str, String);

pub fn run(program: &str, args: &[&str]) -> Result<Output, Refused> {
    let mut c = Command::new(program);
    c.args(args).stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c.output().map_err(|e| {
        log::write(&format!("{program}: {e}"));
        ("tahta-arac", String::new())
    })
}

/// The boards the server knows, the managed ones too.
pub fn found(boards: &Boards) -> Result<Value, Refused> {
    let out = run(&tool(&boards.home, "tp-lab"), &["--json", "boards"])?;
    if !out.status.success() {
        log::write(&format!("boards: {}", String::from_utf8_lossy(&out.stderr)));
        return Err(("tahta-sunucu", String::new()));
    }
    told(&out.stdout).ok_or(("tahta-sunucu", String::new()))
}

/// The ids of those that are on and connected.
pub fn online(boards: &Boards) -> Result<Vec<String>, Refused> {
    let found = found(boards)?;
    let all = found.as_array().into_iter().flatten();
    let on = all.filter(|b| b["online"] == true);
    Ok(on
        .filter_map(|b| b["id"].as_str().map(str::to_owned))
        .collect())
}

fn told(said: &[u8]) -> Option<Value> {
    let all = serde_json::from_slice::<Vec<Value>>(said).ok()?;
    let ids = all.iter().filter_map(|b| {
        let id = b["board"].as_str().filter(|id| is_id(id))?;
        Some(json!({
            "id": id,
            "online": b["online"].as_bool().unwrap_or(false),
            "version": b["version"].as_str().unwrap_or_default(),
            "seen": b["lastSeenAt"].as_i64(),
        }))
    });
    Some(ids.collect())
}

/// What closing the window would end: a board that is being made ready, or work
/// on several boards. The first time it only warns.
pub struct Held {
    /// The board that is made ready.
    pub id: String,
    what: &'static str,
    warned: Option<Instant>,
}

impl Held {
    pub const fn adding(id: String) -> Self {
        Self {
            id,
            what: "Yeni tahta hazırlanıyor",
            warned: None,
        }
    }

    pub const fn working() -> Self {
        Self {
            id: String::new(),
            what: "Seçilen tahtalarda iş sürüyor",
            warned: None,
        }
    }

    pub fn may_close(&mut self) -> bool {
        let warned = self.warned.is_some();
        self.warned
            .get_or_insert_with(|| Instant::now() + WARNED_TIME);
        warned
    }

    pub const fn until(&self) -> Option<Instant> {
        self.warned
    }

    pub fn expire(&mut self, now: Instant) {
        self.warned = self.warned.filter(|until| *until > now);
    }

    pub fn strip(&self) -> Option<Strip> {
        self.warned.map(|_| Strip {
            text: format!("{}. Yarıda bırakıp {LEAVE}.", self.what),
            tone: Tone::Failed,
            buttons: &[],
        })
    }
}

fn ask_board(boards: &Boards, id: &str, script: &str) -> Result<String, Refused> {
    ask_board_with(boards, id, script, run)
}

fn ask_board_with(
    boards: &Boards,
    id: &str,
    script: &str,
    runner: impl FnOnce(&str, &[&str]) -> Result<Output, Refused>,
) -> Result<String, Refused> {
    let refused = || ("tahta-sorulamadi", String::new());
    if !is_id(id) {
        return Err(refused());
    }
    let script = script.replace('\r', "").replace("@KOD@", &id[..8]);
    if script.len() > 4096 {
        return Err(refused());
    }
    let lab = tool(&boards.home, "tp-lab");
    let out = runner(&lab, &["--board", id, "root", "--timeout", "30", &script])
        .map_err(|_| refused())?;
    if !out.status.success() {
        return Err(refused());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn board_facts(said: &str) -> Value {
    let mut facts = json!({ "model": null, "serial": null, "address": null });
    for line in said.lines() {
        if let Some((key, value)) = line.strip_prefix("TP:").and_then(|s| s.split_once(' ')) {
            let value = value.trim();
            if matches!(key, "model" | "serial" | "address")
                && !value.is_empty()
                && !value.eq_ignore_ascii_case("To be filled by O.E.M.")
                && !value.eq_ignore_ascii_case("Default string")
            {
                facts[key] = json!(value);
            }
        }
    }
    facts
}

fn shown(said: &str, id: u64) -> Result<(), Refused> {
    for line in said.lines() {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if value["id"].as_u64() != Some(id) {
            continue;
        }
        return match value["error"].as_str() {
            None if value.get("ok").is_some() => Ok(()),
            Some("oturum") => Err(("oturum", String::new())),
            Some("ekran-kilitli") => Err(("ekran-kilitli", String::new())),
            _ => Err(("tahta-sorulamadi", String::new())),
        };
    }
    Err(("tahta-sorulamadi", String::new()))
}

/// What the board runs on: its lab `root` is a shell or PowerShell by that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Platform {
    Linux,
    Windows,
}

impl Platform {
    /// From the board's `info`. A board that does not say is a Pardus one,
    /// unless it has no operating system name either: that is a Windows
    /// board of the first release, which `info` could not describe yet.
    fn read(info: &Value) -> Result<Self, Refused> {
        match info["platform"].as_str() {
            Some("windows") => Ok(Self::Windows),
            Some(_) => Ok(Self::Linux),
            None if info["os"].as_str().is_some_and(|os| !os.is_empty()) => Ok(Self::Linux),
            None => Err(("tahta-eski", String::new())),
        }
    }

    const fn who(self) -> &'static str {
        match self {
            Self::Linux => WHO,
            Self::Windows => WHO_WINDOWS,
        }
    }

    const fn show(self) -> &'static str {
        match self {
            Self::Linux => SHOW,
            Self::Windows => SHOW_WINDOWS,
        }
    }

    const fn prepare(self) -> &'static str {
        match self {
            Self::Linux => PREPARE,
            Self::Windows => PREPARE_WINDOWS,
        }
    }
}

/// What each board turned out to be: that never changes, so the lab is
/// asked once for it, not once for every question about the board.
static PLATFORMS: std::sync::Mutex<Vec<(String, Platform)>> = std::sync::Mutex::new(Vec::new());

fn platform(boards: &Boards, id: &str) -> Result<Platform, Refused> {
    let known = |list: &[(String, Platform)]| list.iter().find(|(k, _)| k == id).map(|(_, p)| *p);
    if let Some(found) = PLATFORMS.lock().ok().and_then(|list| known(&list)) {
        return Ok(found);
    }
    let found = platform_with(boards, id, run)?;
    if let Ok(mut list) = PLATFORMS.lock() {
        list.push((id.to_owned(), found));
    }
    Ok(found)
}

fn platform_with(
    boards: &Boards,
    id: &str,
    runner: impl FnOnce(&str, &[&str]) -> Result<Output, Refused>,
) -> Result<Platform, Refused> {
    let refused = || ("tahta-sorulamadi", String::new());
    if !is_id(id) {
        return Err(refused());
    }
    let lab = tool(&boards.home, "tp-lab");
    let out = runner(&lab, &["--board", id, "info"]).map_err(|_| refused())?;
    if !out.status.success() {
        return Err(refused());
    }
    let info = serde_json::from_slice::<Value>(&out.stdout).map_err(|_| refused())?;
    Platform::read(&info)
}

pub fn who(boards: &Boards, id: &str) -> Result<Value, Refused> {
    let script = platform(boards, id)?.who();
    Ok(board_facts(&ask_board(boards, id, script)?))
}

pub fn show(boards: &Boards, id: &str) -> Result<(), Refused> {
    let script = platform(boards, id)?.show();
    shown(&ask_board(boards, id, script)?, 1)
}

/// Makes an enrolled board ready for this computer and tries the way to it.
/// Doing it again changes nothing that is right already.
/// Returns the cards it can be called with while it is off.
pub fn prepare(boards: &Boards, id: &str, ssh: &[String]) -> Result<Vec<Card>, Refused> {
    if !is_id(id) {
        return Err(("tahta-hazir", String::new()));
    }
    let home = &boards.home;
    let key = fs::read_to_string(home.join(".ssh/tahta_ed25519.pub")).unwrap_or_default();
    let key = public_key(&key).ok_or(("tahta-anahtar", String::new()))?;
    // A Windows board takes PowerShell, a Pardus board the shell script.
    let script = platform(boards, id)?
        .prepare()
        .replace('\r', "")
        .replace("@KEY@", &key);
    let lab = tool(home, "tp-lab");
    let args = ["--board", id, "root", "--timeout", PREPARE_SECONDS, &script];
    let mut times = 1;
    let host_key = loop {
        let out = run(&lab, &args)?;
        let said = String::from_utf8_lossy(&out.stdout);
        match prepared(&said) {
            Ok(key) => break key,
            Err((INSTALLING, _)) if times < PREPARE_TIMES => times += 1,
            Err(why) => {
                let errors = String::from_utf8_lossy(&out.stderr);
                log::write(&format!("board {id:.8} not ready: {said}{errors}"));
                return Err(why);
            }
        }
    };
    let unwritten = |e: io::Error| ("tahta-yaz", e.to_string());
    {
        // Another board may be made ready beside this one.
        let _alone = boards.alone().map_err(unwritten)?;
        let known = known_hosts(home);
        let before = match fs::read_to_string(&known) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            read => read.map_err(unwritten)?,
        };
        replace(&known, &with_host(&before, &alias(id), &host_key)).map_err(unwritten)?;
    }
    let board = Board {
        id: id.to_owned(),
        name: String::new(),
        host: None,
        cards: Vec::new(),
    };
    let (program, options) = ssh.split_first().ok_or(("tahta-arac", String::new()))?;
    let target = board.target(home);
    let mut args: Vec<&str> = options.iter().chain(&target).map(String::as_str).collect();
    args.push("true");
    let out = run(program, &args)?;
    if out.status.success() {
        // It is ready without them too: an older board does not know them.
        let cards = others::ask(ssh, &board, boards, "wake.ready", &Value::Null);
        return Ok(wake::cards(&cards.unwrap_or_default()));
    }
    let errors = String::from_utf8_lossy(&out.stderr);
    log::write(&format!("board {id:.8} not reached: {errors}"));
    Err(("tahta-ulasma", String::new()))
}

/// `ssh-ed25519 AAAA…` of a line, without its comment.
fn public_key(line: &str) -> Option<String> {
    let mut words = line.split_whitespace();
    let (kind, key) = (words.next()?, words.next()?);
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"+/=".contains(&b);
    (kind == "ssh-ed25519" && key.starts_with("AAAA") && key.bytes().all(plain))
        .then(|| format!("{kind} {key}"))
}

const INSTALLING: &str = "tahta-kuruluyor";

/// The board's own host key, or why it is not ready.
fn prepared(said: &str) -> Result<String, Refused> {
    for line in said.lines() {
        let why = match line.strip_prefix("TP:").and_then(|l| l.split_once(' ')) {
            Some(("anahtar", key)) => {
                return public_key(key).ok_or(("tahta-hazir", String::new()));
            }
            Some(("eksik", "surum")) => "tahta-eski",
            Some(("eksik", "paket")) => "tahta-paket",
            Some(("eksik", "acik")) => "tahta-acik",
            Some(("eksik", "suruyor")) => INSTALLING,
            _ => continue,
        };
        return Err((why, String::new()));
    }
    Err(("tahta-hazir", String::new()))
}

/// The file of known hosts without this one.
fn without_host(before: &str, alias: &str) -> String {
    before
        .lines()
        .filter(|l| !l.is_empty() && l.split(' ').next() != Some(alias))
        .flat_map(|l| [l, "\n"])
        .collect()
}

/// Takes its line out; a file without one is left as it is.
fn forget_host(home: &Path, alias: &str) -> io::Result<()> {
    let known = known_hosts(home);
    let before = match fs::read_to_string(&known) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        read => read?,
    };
    if before.lines().any(|l| l.split(' ').next() == Some(alias)) {
        replace(&known, &without_host(&before, alias))?;
    }
    Ok(())
}

/// The file of known hosts with this one's key, in place of an older one.
fn with_host(before: &str, alias: &str, key: &str) -> String {
    let mut out = without_host(before, alias);
    out.extend([alias, " ", key, "\n"]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facts_ignore_missing_and_placeholder_values() {
        assert_eq!(
            board_facts("TP:model ETAP\nTP:serial 123\nTP:address 192.0.2.1\n"),
            json!({ "model": "ETAP", "serial": "123", "address": "192.0.2.1" })
        );
        let facts =
            board_facts("noise\nTP:model ETAP\nTP:serial Default string\nTP:address 192.0.2.1\n");
        assert_eq!(
            facts,
            json!({ "model": "ETAP", "serial": null, "address": "192.0.2.1" })
        );
        assert_eq!(
            board_facts("TP:model To be filled by O.E.M.\n"),
            json!({ "model": null, "serial": null, "address": null })
        );
    }

    #[test]
    fn showing_picks_its_answer_and_keeps_refusals() {
        assert!(shown("noise\n{\"id\":1,\"ok\":null}\n", 1).is_ok());
        assert_eq!(
            shown(
                "{\"id\":2,\"ok\":null}\n{\"id\":1,\"error\":\"oturum\"}\n",
                1
            )
            .unwrap_err()
            .0,
            "oturum"
        );
        assert_eq!(
            shown("{\"id\":1,\"error\":\"ekran-kilitli\"}\n", 1)
                .unwrap_err()
                .0,
            "ekran-kilitli"
        );
        assert_eq!(
            shown("{\"id\":1,\"error\":\"other\"}\n", 1).unwrap_err().0,
            "tahta-sorulamadi"
        );
        assert_eq!(shown("", 1).unwrap_err().0, "tahta-sorulamadi");
    }

    #[test]
    fn a_given_list_brings_boards_but_no_ssh_names() {
        assert_eq!(list(&json!([])), None);
        assert_eq!(list(&json!([{ "id": "x", "name": "Bozuk" }])), None);
        let given = json!([{ "id": A, "name": "3-A" }, { "id": B, "name": "3-B", "host": "x" }]);
        let kept: Value = serde_json::from_str(&list(&given).unwrap()).unwrap();
        assert_eq!(kept, json!([{ "id": A, "name": "3-A" }]));
    }

    #[test]
    fn a_board_is_a_stranger_until_its_host_key_is_there() {
        let home = Home::new("yabanci");
        replace(
            &file(&home.0),
            &list(&json!([{ "id": A, "name": "a" }, { "id": B, "name": "b" }])).unwrap(),
        )
        .unwrap();
        assert_eq!(home.boards().strangers(), [A, B]);
        let line = with_host("", &alias(A), "ssh-ed25519 AAAA");
        replace(&known_hosts(&home.0), &line).unwrap();
        assert_eq!(home.boards().strangers(), [B]);
        // The owner's first board is reached by its SSH name.
        assert_eq!(Boards::of(vec![first()]).strangers(), Vec::<String>::new());
    }

    const A: &str = "063a03a2853d8881eecd69e5e8a2f7cc863ba7eb1fd3242ecbdb6e83ee57d9c3";
    const B: &str = "163a03a2853d8881eecd69e5e8a2f7cc863ba7eb1fd3242ecbdb6e83ee57d9c3";

    struct Home(PathBuf);

    impl Home {
        fn new(name: &str) -> Self {
            let name = format!("tp-tahtalar-{name}-{}", std::process::id());
            let at = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&at);
            fs::create_dir_all(&at).unwrap();
            Self(at)
        }

        fn boards(&self) -> Boards {
            Boards::load_from(self.0.clone()).unwrap()
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn without_a_list_there_is_the_one_board() {
        let home = Home::new("yok");
        let boards = home.boards();
        assert_eq!(boards.choose(None).unwrap().target(&home.0), ["tahta"]);
        assert_eq!(boards.choose(Some(A)), None);
    }

    #[test]
    fn the_list_keeps_names_and_order() {
        let home = Home::new("liste");
        let list = json!([{ "id": A, "name": "3-A", "host": "tahta" }]);
        replace(&file(&home.0), &list.to_string()).unwrap();
        let mut boards = home.boards();
        // What another window added in between stays.
        home.boards().put(B, "3-B").unwrap();
        boards.put(A, "Benim sınıfım").unwrap();
        let again = home.boards();
        assert_eq!(again.all, boards.all);
        let names: Vec<_> = again.all.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["Benim sınıfım", "3-B"]);
        assert_eq!(again.choose(None).unwrap().target(&home.0), ["tahta"]);
        assert_eq!(again.choose(Some(&A.replace('0', "f"))), None);
        let target = again.choose(Some(B)).unwrap().target(&home.0);
        let tunnel = |a: &String| a.starts_with("-oProxyCommand=") && a.ends_with(B);
        assert!(target.iter().any(tunnel));
        assert!(target.contains(&"-oStrictHostKeyChecking=yes".to_owned()));
        assert_eq!(target.last().unwrap(), &format!("root@tahta-{B}"));
    }

    #[test]
    fn two_windows_lose_no_board() {
        let home = Home::new("iki");
        std::thread::scope(|all| {
            for n in 0..8 {
                let mut boards = home.boards();
                let id = format!("{n}{}", &A[1..]);
                all.spawn(move || boards.put(&id, "3-A").unwrap());
            }
        });
        // And the one that is there without a list.
        assert_eq!(home.boards().all.len(), 9);
    }

    #[test]
    fn a_board_leaves_the_list_and_the_known_hosts() {
        let home = Home::new("cikar");
        let known = home.0.join(".ssh/known_hosts_tahtalar");
        let other = format!("tahta-{A} ssh-ed25519 AAAAa\n# not\n");
        replace(&known, &format!("tahta-{B} ssh-ed25519 AAAAb\n{other}")).unwrap();
        let mut boards = home.boards();
        boards.put(A, "3-A").unwrap();
        boards.put(B, "3-B").unwrap();
        // Another window adds one meanwhile.
        let c = A.replace('0', "c");
        home.boards().put(&c, "3-C").unwrap();
        boards.remove(B, A).unwrap();
        let ids = |boards: &Boards| boards.all.iter().map(|b| b.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&home.boards()), ["", A, &c]);
        assert_eq!(boards.all, home.boards().all);
        assert_eq!(fs::read_to_string(&known).unwrap(), other);
        // The window's own, and the one without an id, stay.
        for id in [A, ""] {
            assert_eq!(boards.remove(id, A).unwrap_err().0, "tahta-kendi");
        }
        // Without a line of its own the file is not touched.
        let odd = format!("{other}\n\n");
        replace(&known, &odd).unwrap();
        boards.remove(&c, A).unwrap();
        assert_eq!(fs::read_to_string(&known).unwrap(), odd);
        assert_eq!(ids(&home.boards()), ["", A]);
    }

    #[test]
    fn the_order_moves_only_what_it_names() {
        let home = Home::new("sira");
        let mut boards = home.boards();
        let c = A.replace('0', "c");
        boards.put(A, "3-A").unwrap();
        boards.put(B, "3-B").unwrap();
        home.boards().put(&c, "3-C").unwrap();
        let gone = A.replace('0', "f");
        boards.order(&[B.into(), gone, A.into()]).unwrap();
        let ids: Vec<_> = boards.all.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, [B, A, "", &c]);
        assert_eq!(boards.all, home.boards().all);
        assert_eq!(home.boards().choose(None).unwrap().id, B);
    }

    #[test]
    fn a_list_that_cannot_be_read_is_not_written_over() {
        let home = Home::new("bozuk");
        let mut boards = home.boards();
        let odd = json!([{ "id": A, "name": "3-A" }, { "id": B, "name": "" }]).to_string();
        for text in ["[{", &odd] {
            replace(&file(&home.0), text).unwrap();
            assert!(boards.put(A, "3-C").is_err());
            assert_eq!(fs::read_to_string(file(&home.0)).unwrap(), text);
        }
    }

    #[test]
    fn closing_warns_once_while_a_board_is_added() {
        let mut adding = Held::adding(B.into());
        assert!(adding.strip().is_none() && !adding.may_close());
        assert!(adding.strip().unwrap().text.ends_with("yeniden kapatın."));
        assert!(adding.may_close());
        adding.expire(Instant::now() + WARNED_TIME);
        assert!(adding.strip().is_none() && !adding.may_close());
        let mut work = Held::working();
        assert!(!work.may_close());
        let text = work.strip().unwrap().text;
        assert!(
            text.starts_with("Seçilen tahtalarda iş sürüyor. "),
            "{text}"
        );
    }

    #[test]
    fn nothing_odd_comes_out_of_the_list() {
        let read = |v: Value| Board::read(&v);
        assert!(read(json!({ "id": "x; reboot", "name": "3-A" })).is_none());
        assert!(read(json!({ "id": "", "name": "3-A", "host": "-oProxyCommand=x" })).is_none());
        assert!(read(json!({ "id": A, "name": " \n " })).is_none());
        assert!(read(json!({ "id": A, "name": "3-A" })).is_some());
        assert_eq!(name("  3-A \t sınıfı\n").as_deref(), Some("3-A sınıfı"));
        assert_eq!(name(&"ş".repeat(40)).map(|n| n.chars().count()), Some(40));
        assert_eq!(name(&"ş".repeat(41)), None);
    }

    #[test]
    fn the_servers_boards_are_read() {
        let said = json!([
            { "board": A, "online": false, "version": "0.48.7" },
            { "board": B, "online": true, "version": "0.48.7", "lastSeenAt": 5 },
            { "board": "kısa", "online": true },
        ]);
        let all = json!([
            { "id": A, "online": false, "version": "0.48.7", "seen": null },
            { "id": B, "online": true, "version": "0.48.7", "seen": 5 },
        ]);
        assert_eq!(told(said.to_string().as_bytes()), Some(all));
        assert!(told(b"<html>").is_none());
    }

    #[test]
    fn a_boards_cards_stay_with_it() {
        let home = Home::new("kart");
        let mut boards = home.boards();
        let card = |mac: &str, cable, usb| Card {
            mac: mac.into(),
            cable,
            usb,
        };
        boards.put(B, "3-B").unwrap();
        let cards = vec![
            card("a4:17:91:37:d2:ed", false, false),
            card("00:e0:4c:36:01:31", true, true),
        ];
        boards.keep_cards(B, cards.clone()).unwrap();
        boards.keep_cards(B, Vec::new()).unwrap();
        boards.put(B, "3-C").unwrap();
        // One that is not in the list does not get into it.
        boards.keep_cards(A, cards.clone()).unwrap();
        let again = home.boards();
        assert_eq!(again.all.len(), 2);
        assert_eq!(again.choose(Some(B)).unwrap().cards, cards);
        let told = again.told();
        assert_eq!(told[0]["wakes"], false);
        let known = json!({ "id": B, "name": "3-C", "wakes": true, "usb": true });
        assert_eq!(told[1], known);
        boards
            .keep_cards(B, vec![card("a4:17:91:37:d2:ed", true, false)])
            .unwrap();
        assert_eq!(boards.told()[1]["usb"], false);
    }

    #[test]
    fn the_board_says_whether_it_is_ready() {
        let key = "ssh-ed25519 AAAAC3Nza+/=";
        let said = format!("Setting up\nTP:anahtar {key} root@etap\n");
        assert_eq!(prepared(&said).unwrap(), key);
        let why = |said: &str| prepared(said).unwrap_err().0;
        assert_eq!(why("TP:eksik surum\n"), "tahta-eski");
        assert_eq!(why("TP:eksik paket\n"), "tahta-paket");
        assert_eq!(why("TP:eksik acik\n"), "tahta-acik");
        assert_eq!(why("TP:eksik suruyor\n"), INSTALLING);
        assert_eq!(why("TP:anahtar x\n"), "tahta-hazir");
        assert_eq!(why(""), "tahta-hazir");
        assert_eq!(public_key("ssh-ed25519 AAAA'; reboot '"), None);
    }

    #[test]
    fn a_board_says_what_it_runs_on() {
        let read = |info: Value| Platform::read(&info);
        assert_eq!(
            read(json!({"platform": "windows", "os": ""})),
            Ok(Platform::Windows)
        );
        assert_eq!(
            read(json!({"platform": "linux", "os": "Pardus"})),
            Ok(Platform::Linux)
        );
        // An older Pardus board does not say, but has its operating system's name.
        assert_eq!(read(json!({"os": "Pardus 23.4"})), Ok(Platform::Linux));
        // A Windows board of the first release has neither: it must update first.
        assert_eq!(read(json!({"os": ""})).unwrap_err().0, "tahta-eski");
        assert_eq!(read(json!({})).unwrap_err().0, "tahta-eski");
    }

    #[test]
    fn a_windows_board_gets_powershell_and_a_pardus_board_the_shell() {
        assert!(
            Platform::Windows
                .prepare()
                .contains("$ErrorActionPreference")
        );
        assert!(
            Platform::Linux
                .prepare()
                .starts_with("# Runs on a board as root")
        );
        assert!(Platform::Windows.who().contains("Win32_ComputerSystem"));
        assert!(Platform::Linux.who().starts_with("#!/bin/sh"));
        assert!(Platform::Windows.show().contains("msg.exe"));
        for script in [PREPARE_WINDOWS, WHO_WINDOWS, SHOW_WINDOWS] {
            // The lab's `root` takes 4096 bytes of text.
            assert!(
                script.replace('\r', "").len() + 100 < 4096,
                "{}",
                script.len()
            );
        }
        assert_eq!(PREPARE_WINDOWS.matches("@KEY@").count(), 1);
        assert_eq!(SHOW_WINDOWS.matches("@KOD@").count(), 1);
    }

    #[test]
    fn what_a_windows_board_answers_is_read_like_a_pardus_one() {
        let said = "TP:model OptiPlex 3080\nTP:serial ABC123\nTP:address 10.20.30.40\n";
        let facts = board_facts(said);
        assert_eq!(facts["model"], "OptiPlex 3080");
        assert_eq!(facts["serial"], "ABC123");
        assert_eq!(facts["address"], "10.20.30.40");
        let key = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIBaz0D4vqTKwvDrc8GMPS5PHDrr";
        assert_eq!(prepared(&format!("TP:anahtar {key}\n")).unwrap(), key);
        assert_eq!(prepared("TP:eksik surum\n").unwrap_err().0, "tahta-eski");
        assert!(shown("{\"id\":1,\"ok\":true}\n", 1).is_ok());
        assert_eq!(
            shown("{\"id\":1,\"error\":\"yok\"}\n", 1).unwrap_err().0,
            "tahta-sorulamadi"
        );
    }

    #[test]
    fn a_board_has_one_host_key() {
        let one = with_host("", "tahta-a", "k1");
        let two = with_host(&one, "tahta-ab", "k2");
        let three = with_host(&two, "tahta-a", "k3");
        assert_eq!(three, "tahta-ab k2\ntahta-a k3\n");
    }

    #[test]
    fn the_script_fits_what_the_board_takes() {
        // board/tahtapilot-root: MAX_CMD.
        assert!(PREPARE.len() + 100 < 4096);
        assert_eq!(PREPARE.matches("@KEY@").count(), 1);
        assert!(WHO.replace('\r', "").len() <= 4096);
        assert!(SHOW.replace('\r', "").replace("@KOD@", &A[..8]).len() <= 4096);
        assert_eq!(SHOW.matches("@KOD@").count(), 1);
    }

    #[test]
    fn invalid_board_id_is_rejected_before_running_a_tool() {
        let home = Home::new("invalid-who");
        let never = |_: &str, _: &[&str]| -> Result<Output, Refused> {
            panic!("invalid board id must not start a program")
        };
        assert_eq!(
            ask_board_with(&home.boards(), "invalid", WHO, never)
                .unwrap_err()
                .0,
            "tahta-sorulamadi"
        );
        assert_eq!(
            who(&home.boards(), "invalid").unwrap_err().0,
            "tahta-sorulamadi"
        );
        assert_eq!(
            show(&home.boards(), "invalid").unwrap_err().0,
            "tahta-sorulamadi"
        );
    }
}
