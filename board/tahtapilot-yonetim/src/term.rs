//! Real terminals on the board, as root: a pseudo-terminal each, whose text
//! goes over the dashboard's own connection (ADR 0029).

use std::{
    collections::HashMap,
    ffi::OsStr,
    fs::{File, OpenOptions},
    io::{Read as _, Write as _},
    os::unix::{ffi::OsStrExt as _, fs::OpenOptionsExt as _},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        mpsc::{self, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fs::OFlags,
    io::Errno,
    process::{Pid, Signal, kill_process_group},
    pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt},
    termios::{Winsize, tcsetwinsize},
};
use serde_json::{Value, json};

use crate::board::{Answer, Failure};

/// More than this on its way and not yet drawn: the program waits, so that
/// Ctrl+C still stops one that writes without an end.
const AHEAD: usize = 256 * 1024;
const MOST: usize = 8;
/// Where the shell starts; the tests may be run by anybody.
const HOME: &str = if cfg!(test) { "/tmp" } else { "/root" };
/// For what the shell still said at its end.
const LAST_WORDS: Duration = Duration::from_millis(500);
/// For a shell that was told to end.
const FAREWELL: Duration = Duration::from_secs(5);

struct Terminal {
    control: File,
    shell: Pid,
    keys: Sender<Vec<u8>>,
    /// Bytes told and not yet drawn; `None` once it is closed.
    ahead: Mutex<Option<usize>>,
    drawn: Condvar,
}

#[derive(Default)]
pub struct Terminals {
    open: Mutex<HashMap<u64, Arc<Terminal>>>,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Terminals {
    /// In the order they were asked: nothing here may wait.
    pub fn answer(
        self: &Arc<Self>,
        what: &str,
        with: &Value,
        say: impl Fn(&Value) + Send + 'static,
    ) -> Answer {
        let id = with["id"].as_u64().ok_or_else(|| Failure::wrong("id"))?;
        if what == "open" {
            return self.open(id, window(with)?, say);
        }
        // It may have ended a moment ago.
        let Some(one) = lock(&self.open).get(&id).cloned() else {
            return Ok(Value::Null);
        };
        match what {
            "write" => {
                let text = with["text"]
                    .as_str()
                    .ok_or_else(|| Failure::wrong("text"))?;
                let _ = one.keys.send(text.as_bytes().to_vec());
            }
            "size" => {
                let _ = tcsetwinsize(&one.control, window(with)?);
            }
            "drawn" => {
                let bytes = with["bytes"].as_u64().unwrap_or(0);
                if let Some(ahead) = lock(&one.ahead).as_mut() {
                    *ahead = ahead.saturating_sub(usize::try_from(bytes).unwrap_or(usize::MAX));
                }
                one.drawn.notify_all();
            }
            "close" => one.close(),
            _ => return Err(Failure::new("bilinmiyor", what)),
        }
        Ok(Value::Null)
    }

    fn open(
        self: &Arc<Self>,
        id: u64,
        window: Winsize,
        say: impl Fn(&Value) + Send + 'static,
    ) -> Answer {
        let mut open = lock(&self.open);
        if open.contains_key(&id) || open.len() >= MOST {
            return Err(Failure::new("terminal-cok", id.to_string()));
        }
        let failed = |e: std::io::Error| Failure::new("program", e.to_string());
        let (control, mut shell) = start(window).map_err(failed)?;
        let (keys, typed) = mpsc::channel::<Vec<u8>>();
        let mut to = control.try_clone().map_err(failed)?;
        let mut from = control.try_clone().map_err(failed)?;
        let one = Arc::new(Terminal {
            control,
            shell: Pid::from_child(&shell),
            keys,
            ahead: Mutex::new(Some(0)),
            drawn: Condvar::new(),
        });
        open.insert(id, Arc::clone(&one));
        drop(open);
        // A program that does not read must not hold up the other requests.
        thread::spawn(move || {
            for text in typed {
                if to.write_all(&text).is_err() {
                    break;
                }
            }
        });
        let all = Arc::clone(self);
        thread::spawn(move || {
            let mut text = vec![0; 16 * 1024];
            // The shell's end is the terminal's: what it left running may hold
            // the other side open for hours. When it is closed from here, the
            // terminal stays until the shell has told its programs.
            let mut last: Option<Instant> = None;
            let mut over = false;
            while last.is_none_or(|at| Instant::now() < at) {
                if !over && shell.try_wait().is_ok_and(|s| s.is_some()) {
                    over = true;
                    last = Some(Instant::now() + LAST_WORDS);
                }
                let closed = one.closed();
                if closed && last.is_none() {
                    last = Some(Instant::now() + FAREWELL);
                }
                match ready(&from) {
                    Ok(true) => {}
                    Ok(false) if over => break,
                    Ok(false) => continue,
                    Err(_) => break,
                }
                let Ok(n @ 1..) = from.read(&mut text) else {
                    break;
                };
                if one.wait_for_room(n) {
                    let part = STANDARD.encode(&text[..n]);
                    say(&json!({ "tell": "term", "data": { "id": id, "text": part } }));
                }
            }
            if !over {
                one.close();
            }
            lock(&all.open).remove(&id);
            say(&json!({ "tell": "term", "data": { "id": id, "end": true } }));
            // With the last of these the terminal itself is gone.
            drop((one, from));
            let _ = shell.wait();
        });
        Ok(Value::Null)
    }
}

impl Terminal {
    /// Whether the text is still wanted.
    fn wait_for_room(&self, more: usize) -> bool {
        let mut ahead = self
            .drawn
            .wait_while(lock(&self.ahead), |a| a.is_some_and(|a| a > AHEAD))
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(ahead) = ahead.as_mut() {
            *ahead += more;
        }
        ahead.is_some()
    }

    fn closed(&self) -> bool {
        lock(&self.ahead).is_none()
    }

    /// As when a terminal's window is closed: the shell tells its programs.
    fn close(&self) {
        if lock(&self.ahead).take().is_some() {
            let _ = kill_process_group(self.shell, Signal::HUP);
        }
        self.drawn.notify_all();
    }
}

/// Whether there is something to read, after a quarter of a second at most.
fn ready(from: &File) -> Result<bool, Errno> {
    let wait = Timespec {
        tv_sec: 0,
        tv_nsec: 250_000_000,
    };
    match poll(&mut [PollFd::new(from, PollFlags::IN)], Some(&wait)) {
        Ok(n) => Ok(n > 0),
        Err(Errno::INTR) => Ok(false),
        Err(e) => Err(e),
    }
}

fn window(with: &Value) -> Result<Winsize, Failure> {
    let side = |key: &str| {
        let n = with[key].as_u64().and_then(|n| u16::try_from(n).ok());
        n.filter(|n| (2..=1000).contains(n))
            .ok_or_else(|| Failure::wrong(key))
    };
    Ok(Winsize {
        ws_col: side("cols")?,
        ws_row: side("rows")?,
        ws_xpixel: 0,
        ws_ypixel: 0,
    })
}

fn start(window: Winsize) -> std::io::Result<(File, Child)> {
    let control = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC)?;
    grantpt(&control)?;
    unlockpt(&control)?;
    tcsetwinsize(&control, window)?;
    let name = ptsname(&control, Vec::new())?;
    let inside = OpenOptions::new()
        .read(true)
        .write(true)
        // It is the shell's terminal, not this program's.
        .custom_flags(OFlags::NOCTTY.bits().cast_signed())
        .open(OsStr::from_bytes(name.as_bytes()))?;
    // `setsid --ctty` makes it the shell's own, so that Ctrl+C and jobs work.
    let shell = Command::new("setsid")
        .args(["--ctty", "--wait", "bash", "-l"])
        .env("TERM", "xterm-256color")
        .env("LANG", "tr_TR.UTF-8")
        .env("HOME", HOME)
        .current_dir(HOME)
        .stdin(Stdio::from(inside.try_clone()?))
        .stdout(Stdio::from(inside.try_clone()?))
        .stderr(Stdio::from(inside))
        .spawn()?;
    Ok((File::from(control), shell))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Seen {
        all: Arc<Terminals>,
        told: mpsc::Receiver<Value>,
    }

    impl Seen {
        fn open() -> Self {
            let all = Arc::new(Terminals::default());
            let (tell, told) = mpsc::channel();
            let size = json!({"id": 1, "cols": 90, "rows": 30});
            let say = move |v: &Value| tell.send(v.clone()).unwrap_or(());
            all.answer("open", &size, say).unwrap();
            Self { all, told }
        }

        fn ask(&self, what: &str, with: &Value) {
            self.all.answer(what, with, |_| ()).unwrap();
        }

        fn write(&self, text: &str) {
            self.ask("write", &json!({"id": 1, "text": text}));
        }

        /// Reads until the text has come, and says it was drawn.
        fn until(&self, wanted: &str) -> String {
            let mut seen = String::new();
            while !seen.contains(wanted) {
                let one = self
                    .told
                    .recv_timeout(Duration::from_secs(20))
                    .expect(&seen);
                let data = &one["data"];
                if data["end"] == true {
                    return seen + "<end>";
                }
                let raw = STANDARD.decode(data["text"].as_str().unwrap()).unwrap();
                self.ask("drawn", &json!({"id": 1, "bytes": raw.len()}));
                seen += &String::from_utf8_lossy(&raw);
            }
            seen
        }

        /// Whether it came to its end.
        fn ends(&self) -> bool {
            self.until("<never>").ends_with("<end>")
        }
    }

    #[test]
    fn a_shell_with_a_terminal_of_its_own() {
        let seen = Seen::open();
        seen.write("echo $((40+2))=$(stty size)=$(tty | cut -c1-8)\n");
        seen.until("42=30 90=/dev/pts");
        seen.ask("size", &json!({"id": 1, "cols": 120, "rows": 40}));
        seen.write("stty size; echo şğ$((1+1))\n");
        let said = seen.until("şğ2");
        assert!(said.contains("40 120"), "{said}");
        seen.write("exit\n");
        assert!(seen.ends());
        assert!(lock(&seen.all.open).is_empty());
    }

    #[test]
    fn what_writes_without_an_end_waits_and_is_stopped() {
        let seen = Seen::open();
        seen.write("yes\n");
        thread::sleep(Duration::from_secs(1));
        // Nothing was drawn: no more than the limit and the last piece came.
        let size = |v: Value| STANDARD.decode(v["data"]["text"].as_str().unwrap());
        let came: usize = seen.told.try_iter().map(|v| size(v).unwrap().len()).sum();
        assert!((1024..=AHEAD + 32 * 1024).contains(&came), "{came}");
        seen.write("\u{3}");
        seen.ask("drawn", &json!({"id": 1, "bytes": came}));
        seen.write("echo son$((1+1))\n");
        seen.until("son2");
    }

    #[test]
    fn closing_ends_what_runs_in_it() {
        let seen = Seen::open();
        seen.write("sleep 987 & echo pid=$!=\n");
        let mut said = String::new();
        let pid = loop {
            said += &seen.until("=");
            let mut found = said.split("pid=").filter_map(|p| p.split_once('='));
            if let Some(pid) = found.find_map(|(pid, _)| pid.parse::<u32>().ok()) {
                break pid;
            }
        };
        // Until it is the program itself, a signal may still go to the shell's
        // own copy that is about to become it.
        let name = || std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
        while name().trim() != "sleep" {
            thread::sleep(Duration::from_millis(5));
        }
        seen.ask("close", &json!({"id": 1}));
        assert!(seen.ends());
        for _ in 0..50 {
            let stat = std::fs::read_to_string(format!("/proc/{pid}/stat"));
            // In a container nobody takes away what ended.
            if stat.map_or(true, |s| s.contains(") Z")) {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        panic!("{pid} is still there");
    }

    #[test]
    fn the_shells_end_is_the_terminals() {
        let seen = Seen::open();
        // It goes on, and holds the terminal.
        seen.write("nohup sleep 20 & disown; exit\n");
        let from = Instant::now();
        assert!(seen.ends());
        assert!(from.elapsed() < Duration::from_secs(10));
        assert!(lock(&seen.all.open).is_empty());
    }

    #[test]
    fn a_wrong_request_opens_nothing() {
        let all = Arc::new(Terminals::default());
        let ask = |with: &Value| all.answer("open", with, |_| ()).unwrap_err().code;
        assert_eq!(ask(&json!({"id": 1, "cols": 0, "rows": 5})), "istek");
        assert_eq!(ask(&json!({"cols": 80, "rows": 24})), "istek");
        // One that ended already is no mistake.
        let late = json!({"id": 9, "text": "x"});
        assert_eq!(all.answer("write", &late, |_| ()), Ok(Value::Null));
    }
}
