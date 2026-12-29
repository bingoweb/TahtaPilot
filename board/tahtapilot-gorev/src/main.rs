//! Scheduled tasks on the board (ADR 0024): cleaning at night, the board made
//! ready before the first lesson, and switched off in the evening. systemd starts them; the management
//! panel on the owner's computer reads and changes their settings over SSH.
//!
//! - `clean`, `prepare` and `off`: started by the timers; the first two also
//!   by the owner, with `--now`.
//! - `status`: settings and last results, one line of JSON.
//! - `set`: new settings as JSON on the standard input.
//! - `sleep`: puts the board to sleep; `before`, `after` and `boot` are
//!   systemd's, `button` is what the owner chose for the power button (ADR 0061).
//! - `button`: run at each login as the account itself.
//! - `cache <folder>`: run by `clean` as the folder's own user.

mod clean;
mod off;
mod prepare;
mod settings;
mod sleep;

use std::{
    fs::{File, TryLockError},
    io::Read as _,
    path::Path,
    process::{Command, ExitCode, Stdio},
    time::Duration,
};

use jiff::ZonedDateTime;
use serde_json::{Value, json};

use tp_plan::tasks::Settings;

const HOME: &str = "/var/lib/tahtapilot-gorev";
const USAGE: &str = "kullanım: tahtapilot-gorev clean|prepare [--now] | off | status | set | \
    sleep [before|after|boot|button on|off] | button [sleep] | cache <klasör>";

/// The board, or a made-up one in the tests.
trait Board {
    /// A program's output; its errors as text.
    fn run(&self, program: &str, args: &[&str]) -> Result<String, String>;
    fn sleep(&self, time: Duration);
}

struct Real;

impl Board for Real {
    fn run(&self, program: &str, args: &[&str]) -> Result<String, String> {
        let out = Command::new(program)
            .args(args)
            .env("LC_ALL", "C.UTF-8")
            .current_dir("/")
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("{program}: {e}"))?;
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned());
        }
        let said = String::from_utf8_lossy(&out.stderr);
        let said: String = said.trim().chars().take(300).collect();
        Err(format!("{program}: {} {said}", out.status))
    }

    fn sleep(&self, time: Duration) {
        std::thread::sleep(time);
    }
}

/// Of the account that runs it, not of root.
fn own_places() -> sleep::Places {
    let home = std::env::var("HOME").unwrap_or_default();
    sleep::Places::real(Path::new(&home))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let home = Path::new(HOME);
    let done = match args[..] {
        [name @ ("clean" | "prepare" | "off")] => task(home, name, false),
        [name @ ("clean" | "prepare"), "--now"] => task(home, name, true),
        ["status"] => {
            println!("{}", status(home));
            Ok(())
        }
        ["set"] => set(home),
        ["sleep"] => sleep::start(&Real, &sleep::Places::real(home)),
        ["sleep", "before"] => sleep::before(&sleep::Places::real(home)),
        ["sleep", "after"] => sleep::after(&Real, &sleep::Places::real(home)),
        ["sleep", "boot"] => sleep::boot(&Real, &sleep::Places::real(home)),
        ["sleep", "button", does @ ("on" | "off")] => {
            sleep::choose(&Real, &sleep::Places::real(home), does == "on")
        }
        ["button"] => sleep::button(&Real, &own_places()),
        ["button", "sleep"] => sleep::button_sleeps(&Real, &own_places()),
        ["cache", folder] => {
            println!("{}", clean::old_files(Path::new(folder)));
            Ok(())
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Runs a task unless it is not its time, and writes down what came of it.
fn task(home: &Path, name: &str, asked: bool) -> Result<(), String> {
    std::fs::create_dir_all(home).map_err(|e| format!("{}: {e}", home.display()))?;
    let own = home.join(format!("{name}.lock"));
    let lock = File::create(&own).map_err(|e| format!("{}: {e}", own.display()))?;
    // Whoever asks for the status holds it for a moment.
    let free = (0..10).find_map(|_| match lock.try_lock() {
        Err(TryLockError::WouldBlock) => {
            std::thread::sleep(Duration::from_millis(100));
            None
        }
        done => Some(done),
    });
    match free.unwrap_or(Err(TryLockError::WouldBlock)) {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Err(format!("{name} is running")),
        Err(TryLockError::Error(e)) => return Err(format!("{}: {e}", own.display())),
    }
    let settings = settings::read(home);
    let now = ZonedDateTime::now();
    let last = read(home, name)["at"].as_i64().unwrap_or(0);
    let left = settings.prepare_due(&now, last);
    let mut result = if name == "clean" && (asked || settings.clean_due(&now)) {
        clean::run(&Real)
    } else if name == "prepare" && (asked || left.is_some()) {
        // Read again after the wait for a login: the owner may have changed
        // their mind.
        let what = || settings::read(home).prepare;
        prepare::run(&Real, what, left.filter(|_| !asked))
    } else if let Some(left) = settings.off_due(&now, last).filter(|_| name == "off") {
        let still = || {
            off::still(
                &settings::read(home),
                &settings,
                &ZonedDateTime::now(),
                last,
            )
        };
        off::run(&Real, still, left)
    } else {
        println!("{name}: not its time");
        return Ok(());
    };
    result["at"] = json!(now.timestamp().as_second());
    result["when"] = json!(now.strftime("%-d %-m %H.%M").to_string());
    result["asked"] = json!(asked);
    println!("{name}: {result}");
    write(&home.join(format!("{name}.json")), &result)?;
    // Only now: what came of it is written down.
    if name == "off" && result["result"] == "done" {
        Real.run("systemctl", &["poweroff"])?;
    }
    Ok(())
}

fn read(home: &Path, name: &str) -> Value {
    std::fs::read(home.join(format!("{name}.json")))
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or(Value::Null)
}

fn write(path: &Path, value: &impl serde::Serialize) -> Result<(), String> {
    let raw = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    tp_signing::write_file_atomic(path, &raw, 0o600).map_err(|e| format!("{}: {e}", path.display()))
}

fn status(home: &Path) -> Value {
    let running: Vec<&str> = ["clean", "prepare", "off"]
        .into_iter()
        .filter(|name| {
            File::open(home.join(format!("{name}.lock")))
                .is_ok_and(|lock| matches!(lock.try_lock_shared(), Err(TryLockError::WouldBlock)))
        })
        .collect();
    json!({
        "settings": settings::read(home),
        "running": running,
        "clean": read(home, "clean"),
        "prepare": read(home, "prepare"),
        "off": read(home, "off"),
        "sleep": sleep::status(home),
    })
}

fn set(home: &Path) -> Result<(), String> {
    let mut raw = Vec::new();
    std::io::stdin()
        .take(64 << 10)
        .read_to_end(&mut raw)
        .map_err(|e| e.to_string())?;
    let mut new: Settings = settings::given(&raw, home)?;
    new.changed = ZonedDateTime::now().timestamp().as_second();
    settings::apply(&new, &Real, home, Path::new("/etc/systemd/system"))
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, collections::VecDeque};

    use super::*;

    type Answers = VecDeque<Result<String, String>>;

    /// Answers what its rules say, in turn, and remembers every command.
    #[derive(Default)]
    pub struct Fake {
        rules: RefCell<Vec<(&'static str, Answers)>>,
        pub calls: RefCell<Vec<String>>,
        pub slept: RefCell<Duration>,
    }

    impl Fake {
        /// The last answer stays; one that begins with `!` is an error.
        pub fn on(self, part: &'static str, answers: &[&str]) -> Self {
            let answers = answers.iter().map(|a| {
                a.strip_prefix('!')
                    .map_or_else(|| Ok((*a).to_owned()), |e| Err(e.to_owned()))
            });
            self.rules.borrow_mut().push((part, answers.collect()));
            self
        }

        /// The same board, but for one answer.
        pub fn but(self, part: &'static str, answer: &str) -> Self {
            let one = Self::default().on(part, &[answer]);
            one.rules.borrow_mut().append(&mut self.rules.borrow_mut());
            one
        }

        pub fn called(&self, part: &str) -> usize {
            let calls = self.calls.borrow();
            calls.iter().filter(|c| c.contains(part)).count()
        }
    }

    impl Board for Fake {
        fn run(&self, program: &str, args: &[&str]) -> Result<String, String> {
            let call = format!("{program} {}", args.join(" "));
            self.calls.borrow_mut().push(call.clone());
            let mut rules = self.rules.borrow_mut();
            let Some((_, answers)) = rules.iter_mut().find(|(part, _)| call.contains(part)) else {
                return Ok(String::new());
            };
            if answers.len() > 1 {
                answers.pop_front().unwrap()
            } else {
                answers[0].clone()
            }
        }

        fn sleep(&self, time: Duration) {
            *self.slept.borrow_mut() += time;
        }
    }

    #[test]
    fn a_board_never_set_up_says_so() {
        let home = tempfile::tempdir().unwrap();
        let status = status(home.path());
        assert_eq!(status["settings"]["clean"]["on"], false);
        assert_eq!(status["settings"]["prepare"]["at"], "08:15");
        assert_eq!(status["clean"], Value::Null);
        assert_eq!(status["running"], json!([]));
    }

    #[test]
    fn a_running_task_is_seen_and_not_begun_again() {
        let home = tempfile::tempdir().unwrap();
        let lock = File::create(home.path().join("prepare.lock")).unwrap();
        lock.lock().unwrap();
        assert_eq!(status(home.path())["running"], json!(["prepare"]));
        assert!(task(home.path(), "prepare", false).is_err());
        drop(lock);
        // Off, so nothing is done and nothing written down.
        task(home.path(), "prepare", false).unwrap();
        assert_eq!(status(home.path())["prepare"], Value::Null);
    }
}
