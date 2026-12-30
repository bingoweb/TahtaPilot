//! The board itself: its programs, and whose session is on its screen.

use std::{
    process::{Command, Output},
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{panel, run};

/// The code of what was ended by its time.
pub const LATE: &str = "gecikti";

/// Why something was not done: a word the dashboard has a sentence for, and
/// what the board said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub code: &'static str,
    pub detail: String,
}

impl Failure {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        let detail = detail.into();
        Self { code, detail }
    }

    /// Another code for it, except for what was ended by its time: that says
    /// nothing of what it was about.
    pub fn or_late(self, code: &'static str) -> Self {
        let code = if self.late() { LATE } else { code };
        Self { code, ..self }
    }

    /// Ended by its time: nothing is known of what it was to say or do.
    pub fn late(&self) -> bool {
        self.code == LATE
    }

    /// The request itself is wrong.
    pub fn wrong(part: &str) -> Self {
        Self::new("istek", part)
    }

    pub fn io(e: &std::io::Error, at: impl std::fmt::Display) -> Self {
        use std::io::ErrorKind as Kind;
        let code = match e.kind() {
            Kind::NotFound => "yok",
            Kind::PermissionDenied => "izin",
            Kind::StorageFull | Kind::QuotaExceeded => "dolu",
            Kind::ReadOnlyFilesystem => "salt-okunur",
            Kind::AlreadyExists => "var",
            _ => "olmadi",
        };
        Self::new(code, format!("{at}: {e}"))
    }
}

pub type Answer = Result<Value, Failure>;

/// How long a program may take, as a rule. What may lawfully take longer gets
/// its own where it is run.
pub const USUAL: Duration = Duration::from_secs(20);
/// For what grows with what the user chose: a whole disk may be copied, packed
/// or deleted.
pub const HOURS: Duration = Duration::from_hours(12);

/// The board, or a made-up one in the tests.
pub trait Board: Sync {
    /// A program's output without the space around it. One that takes longer
    /// than `limit` is ended, and refused with `gecikti`.
    fn run_for(&self, limit: Duration, program: &str, args: &[&str]) -> Result<String, Failure>;
    fn run(&self, program: &str, args: &[&str]) -> Result<String, Failure> {
        self.run_for(USUAL, program, args)
    }
    /// What a program printed, also when it ends with a failure; nothing when
    /// it took too long.
    fn said_for(&self, limit: Duration, program: &str, args: &[&str]) -> String;
    fn said(&self, program: &str, args: &[&str]) -> String {
        self.said_for(USUAL, program, args)
    }
    /// Gives a program its standard input.
    fn feed(&self, program: &str, args: &[&str], input: &str) -> Result<Value, Failure>;
    fn sleep(&self, time: Duration);
    /// Sends the screen a frame and reads its answer after that time.
    fn panel(
        &self,
        frame: &[u8],
        answers: Option<Duration>,
    ) -> Result<Option<panel::Reply>, Failure>;
}

pub struct Real;

impl Real {
    fn start(
        limit: Duration,
        program: &str,
        args: &[&str],
        input: &str,
    ) -> Result<Output, Failure> {
        let mut command = Command::new(program);
        command.args(args).env("LC_ALL", "C.UTF-8").current_dir("/");
        run::run(&mut command, input, limit)
            .map_err(|e| Failure::new("program", format!("{program}: {e}")))?
            .ok_or_else(|| Failure::new(LATE, program))
    }

    fn ended(
        limit: Duration,
        program: &str,
        args: &[&str],
        input: &str,
    ) -> Result<String, Failure> {
        let out = Self::start(limit, program, args, input)?;
        let text = |raw: &[u8]| String::from_utf8_lossy(raw).trim().to_owned();
        if out.status.success() {
            return Ok(text(&out.stdout));
        }
        // Some, `systemctl is-active` for one, say why on the output.
        let said = format!("{} {}", text(&out.stdout), text(&out.stderr));
        let said: String = said.trim().chars().take(500).collect();
        Err(Failure::new("program", said))
    }
}

impl Board for Real {
    fn run_for(&self, limit: Duration, program: &str, args: &[&str]) -> Result<String, Failure> {
        Self::ended(limit, program, args, "")
    }

    fn said_for(&self, limit: Duration, program: &str, args: &[&str]) -> String {
        let out = Self::start(limit, program, args, "").map(|o| o.stdout);
        String::from_utf8_lossy(&out.unwrap_or_default())
            .trim()
            .to_owned()
    }

    fn feed(&self, program: &str, args: &[&str], input: &str) -> Result<Value, Failure> {
        Self::ended(USUAL, program, args, input).map(|_| Value::Null)
    }

    fn sleep(&self, time: Duration) {
        std::thread::sleep(time);
    }

    fn panel(
        &self,
        frame: &[u8],
        answers: Option<Duration>,
    ) -> Result<Option<panel::Reply>, Failure> {
        panel::talk(frame, answers)
    }
}

/// The same board for something that must be done by a certain time: whatever
/// is run ends then. What is fed keeps its own limit.
pub struct By<'a, B>(pub &'a B, pub Instant);

impl<B: Board> By<'_, B> {
    fn left(&self, limit: Duration) -> Duration {
        limit.min(self.1.saturating_duration_since(Instant::now()))
    }
}

impl<B: Board> Board for By<'_, B> {
    fn run_for(&self, limit: Duration, program: &str, args: &[&str]) -> Result<String, Failure> {
        self.0.run_for(self.left(limit), program, args)
    }

    fn said_for(&self, limit: Duration, program: &str, args: &[&str]) -> String {
        self.0.said_for(self.left(limit), program, args)
    }

    fn feed(&self, program: &str, args: &[&str], input: &str) -> Result<Value, Failure> {
        self.0.feed(program, args, input)
    }

    fn sleep(&self, time: Duration) {
        self.0.sleep(self.left(time));
    }

    fn panel(
        &self,
        frame: &[u8],
        answers: Option<Duration>,
    ) -> Result<Option<panel::Reply>, Failure> {
        self.0.panel(frame, answers)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    /// logind's name for it.
    pub id: String,
    pub user: String,
    pub uid: String,
    /// A locked board shows the login screen over the session.
    pub active: bool,
    /// Its X server; every login has one of its own.
    pub display: String,
    /// Its desktop is XFCE, that of Pardus without ETAP: there is no Cinnamon
    /// to ask, and [`crate::xfce`] is asked instead (D185).
    pub xfce: bool,
}

/// The X server of a board where nobody told us of another one.
pub const FIRST_DISPLAY: &str = ":0";
/// logind answers at once or not at all.
const LOGIND: Duration = Duration::from_secs(5);

/// `:1` as logind writes it, and nothing else: it becomes part of a path.
fn x_server(display: &str) -> Option<&str> {
    let number = display.strip_prefix(':')?;
    let good = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    good.then_some(display)
}

/// The X server whose picture is on the screen now, a login screen's too.
/// Those of the other logins run on behind it and give a black picture.
pub fn display(board: &impl Board) -> Option<String> {
    let ask = |args: &[&str]| board.run_for(LOGIND, "loginctl", args).ok();
    let id = ask(&["show-seat", "seat0", "-p", "ActiveSession", "--value"])?;
    // An empty name would mean the session of whoever asks.
    if id.is_empty() {
        return None;
    }
    let display = ask(&["show-session", &id, "-p", "Display", "--value"])?;
    x_server(&display).map(str::to_owned)
}

/// Every session at the screen, with its class. Without an answer in time
/// nobody knows whether there is one.
fn sessions(board: &impl Board) -> Result<Vec<(String, Session)>, Failure> {
    let args = ["show-seat", "seat0", "-p", "Sessions", "--value"];
    let known = |said: Result<String, Failure>| match said {
        Err(e) if e.late() => Err(e),
        said => Ok(said.unwrap_or_default()),
    };
    let ids = known(board.run("loginctl", &args))?;
    let mut all = Vec::new();
    for id in ids.split_whitespace() {
        let about = known(board.run("loginctl", &["show-session", id]))?;
        let one = || {
            let value = |key: &str| {
                let mut lines = about.lines();
                lines.find_map(|l| l.strip_prefix(key)?.strip_prefix('=').map(str::to_owned))
            };
            let uid = value("User")?;
            let xfce = match value("Desktop").unwrap_or_default().as_str() {
                // The login screen's default is whichever the board has.
                "lightdm-xsession" => {
                    let runs = ["-u", &uid, "-x", "xfce4-session"];
                    !board.said("pgrep", &runs).is_empty()
                }
                desktop => desktop.starts_with("xfce"),
            };
            let session = Session {
                id: id.to_owned(),
                user: value("Name")?,
                uid,
                active: value("Active")? == "yes",
                display: value("Display")
                    .as_deref()
                    .and_then(x_server)
                    .unwrap_or(FIRST_DISPLAY)
                    .to_owned(),
                xfce,
            };
            Some((value("Class")?, session))
        };
        all.extend(one());
    }
    Ok(all)
}

/// Whose session is on the screen, also while it is locked.
pub fn session(board: &impl Board) -> Result<Session, Failure> {
    let mut users: Vec<Session> = sessions(board)?
        .into_iter()
        .filter_map(|(class, session)| (class == "user").then_some(session))
        .collect();
    let at = users.iter().position(|s| s.active).unwrap_or(0);
    if users.is_empty() {
        return Err(Failure::new("oturum", ""));
    }
    Ok(users.swap_remove(at))
}

/// The login screens.
pub fn greeters(board: &impl Board) -> Vec<String> {
    let all = sessions(board).unwrap_or_default().into_iter();
    all.filter_map(|(class, session)| (class == "greeter").then_some(session.id))
        .collect()
}

/// Runs a program as whoever is logged in, with their desktop.
pub fn as_user(board: &impl Board, session: &Session, command: &[&str]) -> Result<String, Failure> {
    let run = format!("XDG_RUNTIME_DIR=/run/user/{}", session.uid);
    let bus = format!(
        "DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/{}/bus",
        session.uid
    );
    let display = format!("DISPLAY={}", session.display);
    let args = ["-u", &session.user, "--", "env", &display, &run, &bus];
    board.run("runuser", &[&args[..], command].concat())
}

/// Asks Cinnamon itself. `ask` is an expression over `all` (its programs),
/// `wins` (the open windows), `win(id)`, `now` and `C`.
pub fn desktop(board: &impl Board, session: &Session, ask: &str) -> Result<Value, Failure> {
    let script = format!(
        "(() => {{ const C = imports.gi.Cinnamon, all = C.AppSystem.get_default(), \
         now = global.get_current_time(), \
         wins = global.get_window_actors().map(a => a.meta_window) \
         .filter(w => !w.is_skip_taskbar() && [0, 3, 4].includes(w.get_window_type())), \
         win = n => wins.filter(w => w.get_stable_sequence() === n); \
         return encodeURIComponent(JSON.stringify({ask})).replace(/'/g, '%27'); }})()"
    );
    // A JSON string is a GVariant string too.
    let script = json!(script).to_string();
    let mut command = vec!["gdbus", "call", "--session"];
    command.extend(["--dest", "org.Cinnamon", "--object-path", "/org/Cinnamon"]);
    command.extend(["--method", "org.Cinnamon.Eval", &script]);
    let out = as_user(board, session, &command)?;
    read(&out).ok_or_else(|| {
        let out: String = out.chars().take(300).collect();
        Failure::new("masaustu", out)
    })
}

/// Reads `(true, '"%5B%5D"')`.
fn read(out: &str) -> Option<Value> {
    let text = out.strip_prefix("(true, '\"")?.strip_suffix("\"')")?;
    serde_json::from_slice(&unescape(text)?).ok()
}

/// `%C5%9F` → `ş`, as raw bytes.
pub fn unescape(text: &str) -> Option<Vec<u8>> {
    let mut raw = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&b, after)) = rest.split_first() {
        rest = after;
        if b == b'%' {
            let hex = std::str::from_utf8(rest.get(..2)?).ok()?;
            raw.push(u8::from_str_radix(hex, 16).ok()?);
            rest = &rest[2..];
        } else {
            raw.push(b);
        }
    }
    Some(raw)
}

#[cfg(test)]
pub mod tests {
    use std::{collections::VecDeque, sync::Mutex};

    use super::*;

    type Answers = VecDeque<Result<String, Failure>>;

    /// Answers what its rules say, in turn, and remembers every command.
    #[derive(Default)]
    pub struct Fake {
        rules: Mutex<Vec<(&'static str, Answers)>>,
        pub calls: Mutex<Vec<String>>,
        /// How long each of them might have taken.
        limits: Mutex<Vec<(String, Duration)>>,
        screen: Mutex<VecDeque<Option<panel::Reply>>>,
        /// How long each of its answers was waited for.
        pub waits: Mutex<Vec<Duration>>,
    }

    impl Fake {
        /// An answer that never comes.
        pub const HANGS: &str = "~";

        /// The last answer stays; one that begins with `!` is a failure.
        pub fn on(self, part: &'static str, answers: &[&str]) -> Self {
            let answers = answers.iter().map(|a| {
                if *a == Self::HANGS {
                    return Err(Failure::new(LATE, part));
                }
                a.strip_prefix('!')
                    .map_or_else(|| Ok((*a).to_owned()), |e| Err(Failure::new("program", e)))
            });
            let rule = (part, answers.collect());
            self.rules.lock().unwrap().push(rule);
            self
        }

        /// Locked, with `etapadmin` behind the login screen.
        pub fn logged_in() -> Self {
            Self::default()
                .on("show-seat", &["c3 7"])
                .on(
                    "show-session c3",
                    &["Name=lightdm\nUser=113\nActive=yes\nClass=greeter"],
                )
                .on(
                    "show-session 7",
                    &["Name=etapadmin\nUser=1000\nActive=no\nClass=user"],
                )
        }

        /// With this account's session on the screen.
        pub fn on_screen(user: &str, id: u32) -> Self {
            let about = format!("Name={user}\nUser={id}\nActive=yes\nClass=user");
            Self::default()
                .on("show-seat", &["7"])
                .on("show-session 7", &[&about])
        }

        /// What the screen answers, in turn; the last one stays.
        pub fn screen(self, answers: &[Option<panel::Reply>]) -> Self {
            self.screen.lock().unwrap().extend(answers);
            self
        }

        /// How long the first program with this in its call might have taken.
        pub fn limit(&self, part: &str) -> Duration {
            let limits = self.limits.lock().unwrap();
            limits
                .iter()
                .find(|(call, _)| call.contains(part))
                .unwrap()
                .1
        }

        pub fn called(&self, part: &str) -> usize {
            let calls = self.calls.lock().unwrap();
            calls.iter().filter(|c| c.contains(part)).count()
        }
    }

    impl Board for Fake {
        fn run_for(
            &self,
            limit: Duration,
            program: &str,
            args: &[&str],
        ) -> Result<String, Failure> {
            let call = format!("{program} {}", args.join(" "));
            self.calls.lock().unwrap().push(call.clone());
            self.limits.lock().unwrap().push((call.clone(), limit));
            let mut rules = self.rules.lock().unwrap();
            let Some((_, answers)) = rules.iter_mut().find(|(part, _)| call.contains(part)) else {
                return Ok(String::new());
            };
            if answers.len() > 1 {
                answers.pop_front().unwrap()
            } else {
                answers[0].clone()
            }
        }

        fn said_for(&self, limit: Duration, program: &str, args: &[&str]) -> String {
            self.run_for(limit, program, args)
                .unwrap_or_else(|e| e.detail)
        }

        fn feed(&self, program: &str, args: &[&str], input: &str) -> Result<Value, Failure> {
            let args = [args, &[input]].concat();
            self.run(program, &args).map(|_| Value::Null)
        }

        fn sleep(&self, _: Duration) {}

        fn panel(
            &self,
            frame: &[u8],
            answers: Option<Duration>,
        ) -> Result<Option<panel::Reply>, Failure> {
            let call = format!("panel {frame:?}");
            self.calls.lock().unwrap().push(call);
            let Some(wait) = answers else {
                return Ok(None);
            };
            self.waits.lock().unwrap().push(wait);
            let mut screen = self.screen.lock().unwrap();
            let last = screen.len() < 2;
            let said = if last {
                screen.front().copied()
            } else {
                screen.pop_front()
            };
            said.flatten()
                .map(Some)
                .ok_or_else(|| Failure::new("ekran-yanitsiz", ""))
        }
    }

    #[test]
    fn the_session_behind_the_login_screen_is_found() {
        let found = session(&Fake::logged_in()).unwrap();
        assert_eq!((found.id.as_str(), found.user.as_str()), ("7", "etapadmin"));
        assert!(!found.active);
        assert_eq!(greeters(&Fake::logged_in()), ["c3"]);
    }

    #[test]
    fn the_x_server_on_the_screen_is_told() {
        let said = |active: &str, its: &str| {
            let board = Fake::default()
                .on("-p ActiveSession", &[active])
                .on("show-session 4 -p Display", &[its]);
            (display(&board), board.called("show-session"))
        };
        assert_eq!(said("4", ":1"), (Some(":1".to_owned()), 1));
        // Between two logins, and on a text console.
        assert_eq!(said("", ":1"), (None, 0));
        assert_eq!(said("4", ""), (None, 1));
        for odd in [":", "1", ":1/../:0", ":0 -auth x", "!no", Fake::HANGS] {
            assert_eq!(said("4", odd).0, None, "{odd}");
        }
    }

    #[test]
    fn the_session_on_the_screen_comes_first() {
        let two = Fake::default()
            .on("show-seat", &["7 9"])
            .on(
                "show-session 7",
                &["Name=a\nUser=1000\nDisplay=:0\nActive=no\nClass=user"],
            )
            .on(
                "show-session 9",
                &["Name=b\nUser=1001\nDisplay=:1\nActive=yes\nClass=user"],
            );
        let shown = session(&two).unwrap();
        assert_eq!(shown.user, "b");
        // Its programs open on its own X server, not on the first one.
        as_user(&two, &shown, &["true"]).unwrap();
        assert_eq!(two.called("runuser -u b -- env DISPLAY=:1 "), 1);
    }

    #[test]
    fn the_desktops_answer_is_read() {
        let said = r#"(true, '"%5B7%2C%22Ders%20%C5%9F%27%22%5D"')"#;
        assert_eq!(read(said), Some(json!([7, "Ders ş'"])));
        for bad in ["(false, 'ReferenceError')", "(true, '\"%5\"')", ""] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_real_programs_failure_is_told() {
        let board = Real;
        assert_eq!(board.run("printf", &[" a "]).unwrap(), "a");
        assert_eq!(board.run("cat", &["/yok"]).unwrap_err().code, "program");
        assert!(board.run("boyle-program-yok", &[]).is_err());
    }
}
