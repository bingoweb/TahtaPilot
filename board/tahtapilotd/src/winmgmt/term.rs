//! Real terminals on a Windows board: a pseudo-console each (`ConPTY`), whose
//! text goes over the dashboard's own connection (ADR 0029, W.5). The shell
//! runs as the service does, as SYSTEM, as root does on Pardus.

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{Read as _, Write as _};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde_json::{Value, json};

use super::{Answer, Failure};
use crate::winroot::system32;

/// More than this on its way and not yet drawn: the program waits, so that
/// Ctrl+C still stops one that writes without an end.
const AHEAD: usize = 256 * 1024;
const MOST: usize = 8;
/// For what the shell still said at its end.
const LAST_WORDS: Duration = Duration::from_millis(400);

struct Terminal {
    keys: Sender<Vec<u8>>,
    /// Gone (closed) once the shell has ended.
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    /// Bytes told and not yet drawn; `None` once it is closed.
    ahead: Mutex<Option<usize>>,
    drawn: Condvar,
}

/// The program that is the shell, and what it is given.
#[derive(Clone)]
pub struct Shell {
    program: OsString,
    args: Vec<String>,
}

impl Shell {
    pub fn powershell() -> Self {
        Self {
            program: system32(r"WindowsPowerShell\v1.0\powershell.exe").into(),
            args: vec!["-NoLogo".into()],
        }
    }

    #[cfg(test)]
    fn command_prompt() -> Self {
        Self {
            program: system32("cmd.exe").into(),
            args: vec!["/Q".into()],
        }
    }
}

pub struct Terminals {
    open: Mutex<HashMap<u64, Arc<Terminal>>>,
    shell: Shell,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Terminals {
    pub fn new(shell: Shell) -> Self {
        Self {
            open: Mutex::new(HashMap::new()),
            shell,
        }
    }

    /// In the order they were asked: nothing here may wait.
    pub fn answer(
        self: &Arc<Self>,
        what: &str,
        with: &Value,
        say: impl Fn(&Value) + Send + Sync + 'static,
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
                if let Some(master) = lock(&one.master).as_ref() {
                    let _ = master.resize(window(with)?);
                }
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

    /// The connection is gone: so are the terminals and what runs in them.
    pub fn close_all(&self) {
        let all: Vec<Arc<Terminal>> = lock(&self.open).values().cloned().collect();
        for one in all {
            one.close();
        }
    }

    fn open(
        self: &Arc<Self>,
        id: u64,
        window: PtySize,
        say: impl Fn(&Value) + Send + Sync + 'static,
    ) -> Answer {
        let failed = |e: &dyn std::fmt::Display| Failure::new("program", e.to_string());
        let mut open = lock(&self.open);
        if open.contains_key(&id) || open.len() >= MOST {
            return Err(Failure::new("terminal-cok", id.to_string()));
        }
        let pair = native_pty_system()
            .openpty(window)
            .map_err(|e| failed(&e))?;
        let mut command = CommandBuilder::new(&self.shell.program);
        command.args(&self.shell.args);
        command.cwd("C:\\");
        let mut child = pair.slave.spawn_command(command).map_err(|e| failed(&e))?;
        drop(pair.slave);
        let mut from = pair.master.try_clone_reader().map_err(|e| failed(&e))?;
        let mut to = pair.master.take_writer().map_err(|e| failed(&e))?;
        let (keys, typed) = mpsc::channel::<Vec<u8>>();
        let one = Arc::new(Terminal {
            keys,
            master: Mutex::new(Some(pair.master)),
            killer: Mutex::new(child.clone_killer()),
            ahead: Mutex::new(Some(0)),
            drawn: Condvar::new(),
        });
        open.insert(id, Arc::clone(&one));
        drop(open);
        // A program that does not read must not hold up the other requests.
        thread::spawn(move || {
            for text in typed {
                if to.write_all(&text).and_then(|()| to.flush()).is_err() {
                    break;
                }
            }
        });
        let say = Arc::new(say);
        // The shell's end closes the pseudo-console; until then the reader
        // would wait for ever for a last word.
        let waiter = Arc::clone(&one);
        thread::spawn(move || {
            let _ = child.wait();
            thread::sleep(LAST_WORDS);
            lock(&waiter.master).take();
        });
        let all = Arc::clone(self);
        thread::spawn(move || {
            let mut text = vec![0; 16 * 1024];
            while let Ok(n @ 1..) = from.read(&mut text) {
                // The console asks where the cursor is, and waits for the
                // answer: it is given here, and the question goes no further.
                let (shown, asked) = without_questions(&text[..n]);
                for _ in 0..asked {
                    let _ = one.keys.send(b"\x1b[1;1R".to_vec());
                }
                if shown.is_empty() {
                    continue;
                }
                if one.wait_for_room(shown.len()) {
                    let part = STANDARD.encode(&shown);
                    say(&json!({ "tell": "term", "data": { "id": id, "text": part } }));
                }
            }
            one.close();
            lock(&all.open).remove(&id);
            say(&json!({ "tell": "term", "data": { "id": id, "end": true } }));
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

    /// As when a terminal's window is closed: its programs are ended.
    fn close(&self) {
        if lock(&self.ahead).take().is_some() {
            let _ = lock(&self.killer).kill();
        }
        self.drawn.notify_all();
    }
}

/// The text without the questions about the cursor (`ESC [ 6 n`), and how
/// many there were.
fn without_questions(text: &[u8]) -> (Vec<u8>, usize) {
    const ASK: &[u8] = b"\x1b[6n";
    let mut shown = Vec::with_capacity(text.len());
    let mut asked = 0;
    let mut at = 0;
    while at < text.len() {
        if text[at..].starts_with(ASK) {
            asked += 1;
            at += ASK.len();
        } else {
            shown.push(text[at]);
            at += 1;
        }
    }
    (shown, asked)
}

fn window(with: &Value) -> Result<PtySize, Failure> {
    let side = |key: &str| {
        let n = with[key].as_u64().and_then(|n| u16::try_from(n).ok());
        n.filter(|n| (2..=1000).contains(n))
            .ok_or_else(|| Failure::wrong(key))
    };
    Ok(PtySize {
        cols: side("cols")?,
        rows: side("rows")?,
        pixel_width: 0,
        pixel_height: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Seen {
        all: Arc<Terminals>,
        told: mpsc::Receiver<Value>,
    }

    impl Seen {
        fn open(shell: Shell) -> Self {
            let all = Arc::new(Terminals::new(shell));
            let (tell, told) = mpsc::channel();
            let tell = Mutex::new(tell);
            let say = move |v: &Value| {
                let _ = lock(&tell).send(v.clone());
            };
            let size = json!({ "id": 1, "cols": 90, "rows": 30 });
            all.answer("open", &size, say).unwrap();
            Self { all, told }
        }

        fn write(&self, text: &str) {
            self.all
                .answer("write", &json!({ "id": 1, "text": text }), |_| ())
                .unwrap();
        }

        /// What has been drawn until `wanted` is in it, or the end.
        fn until(&self, wanted: &str) -> (String, bool) {
            let mut all = String::new();
            while let Ok(told) = self.told.recv_timeout(Duration::from_secs(20)) {
                let data = &told["data"];
                if let Some(part) = data["text"].as_str() {
                    let bytes = STANDARD.decode(part).unwrap();
                    all.push_str(&String::from_utf8_lossy(&bytes));
                    self.all
                        .answer("drawn", &json!({ "id": 1, "bytes": bytes.len() }), |_| ())
                        .unwrap();
                    if all.contains(wanted) {
                        return (all, false);
                    }
                } else if data["end"] == true {
                    return (all, true);
                }
            }
            (all, false)
        }
    }

    #[test]
    fn a_shell_answers_what_is_typed_and_ends_when_it_is_told_to() {
        let seen = Seen::open(Shell::command_prompt());
        seen.write("echo merhaba-dunya\r\n");
        let (text, ended) = seen.until("merhaba-dunya");
        assert!(text.contains("merhaba-dunya"), "{text:?}");
        assert!(!ended);
        // The window changes size and the shell goes on.
        seen.all
            .answer("size", &json!({ "id": 1, "cols": 120, "rows": 40 }), |_| ())
            .unwrap();
        seen.write("exit\r\n");
        let (_, ended) = seen.until("\u{0}never");
        assert!(ended);
        assert!(lock(&seen.all.open).is_empty());
    }

    #[test]
    fn every_terminal_ends_when_the_connection_does() {
        let seen = Seen::open(Shell::command_prompt());
        seen.write("ping -n 300 127.0.0.1\r\n");
        let _ = seen.until("Pinging");
        seen.all.close_all();
        let (_, ended) = seen.until("\u{0}never");
        assert!(ended);
        assert!(lock(&seen.all.open).is_empty());
    }

    #[test]
    fn the_consoles_question_about_the_cursor_is_taken_out() {
        let (shown, asked) = without_questions(b"a\x1b[6nb\x1b[6n\x1b[31mc");
        assert_eq!((shown.as_slice(), asked), (&b"ab\x1b[31mc"[..], 2));
        assert_eq!(without_questions(b"plain").1, 0);
    }

    #[test]
    fn closing_the_window_ends_what_runs_in_it() {
        let seen = Seen::open(Shell::command_prompt());
        seen.write("ping -n 300 127.0.0.1\r\n");
        let _ = seen.until("Pinging");
        seen.all
            .answer("close", &json!({ "id": 1 }), |_| ())
            .unwrap();
        let (_, ended) = seen.until("\u{0}never");
        assert!(ended);
    }

    #[test]
    fn a_window_needs_a_size_and_a_number_and_there_are_never_too_many() {
        let all = Arc::new(Terminals::new(Shell::command_prompt()));
        let say = |_: &Value| ();
        assert_eq!(
            all.answer("open", &json!({ "cols": 80, "rows": 24 }), say)
                .unwrap_err()
                .code,
            "istek"
        );
        assert_eq!(
            all.answer("open", &json!({ "id": 1, "cols": 1, "rows": 24 }), say)
                .unwrap_err()
                .code,
            "istek"
        );
        // What is asked of one that is not there is nothing.
        assert!(
            all.answer("write", &json!({ "id": 9, "text": "x" }), say)
                .is_ok()
        );
    }
}
