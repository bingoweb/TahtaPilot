//! The dashboard's own `ssh tahta`: `tahtapilot-yonetim` runs at its other
//! end. Its lines go to the dashboard, and the dashboard's to it, as they
//! are.

use std::{
    collections::HashMap,
    io::{BufRead as _, BufReader, Write as _},
    path::Path,
    process::Child,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

use crate::{
    link::{self, Said, lock},
    log,
};

pub const PROGRAM: &str = "exec /opt/tahtapilot/bin/tahtapilot-yonetim";
const AGAIN_AFTER: Duration = Duration::from_secs(5);
/// An answer that takes longer stands in the log.
const SLOW: Duration = Duration::from_secs(2);
/// The same refusal is noted once in this time.
const REST: Duration = Duration::from_mins(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    /// A line of JSON.
    Line(String),
    /// The connection is gone, and why; it is tried again by itself.
    Down(String),
}

pub type Tell = Arc<dyn Fn(News) + Send + Sync>;

#[derive(Default)]
struct Shared {
    child: Mutex<Option<Child>>,
    closed: AtomicBool,
}

/// Connected until it is dropped.
pub struct Agent {
    shared: Arc<Shared>,
    /// `None` only ends the wait for the next try.
    requests: Sender<Option<String>>,
}

impl Agent {
    /// `shell` runs a command on the board, given as the last argument.
    pub fn open(mut shell: Vec<String>, tell: Tell) -> Self {
        pack(&mut shell);
        shell.push(PROGRAM.to_owned());
        let shared = Arc::new(Shared::default());
        let (requests, given) = mpsc::channel();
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
                while Instant::now() < until {
                    let left = until.saturating_duration_since(Instant::now());
                    match given.recv_timeout(left) {
                        Ok(None) => break,
                        Err(RecvTimeoutError::Disconnected) => return,
                        _ => {}
                    }
                }
            }
        });
        Self { shared, requests }
    }

    pub fn send(&self, request: String) {
        let _ = self.requests.send(Some(request));
    }

    pub fn retry_now(&self) {
        let _ = self.requests.send(None);
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::Relaxed);
        kill(&self.shared);
    }
}

/// The answers are text, up to 60 KB of it, and pack to a tenth: that saves
/// the tunnel a quarter of a second. Pictures and files go other ways.
fn pack(shell: &mut Vec<String>) {
    let ssh = shell
        .first()
        .and_then(|p| Path::new(p).file_stem())
        .is_some_and(|name| name.eq_ignore_ascii_case("ssh"));
    if ssh {
        shell.insert(1, "-C".to_owned());
    }
}

fn kill(shared: &Shared) {
    if let Some(mut child) = lock(&shared.child).take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// One connection; returns why it ended.
fn session(
    shell: &[String],
    shared: &Shared,
    given: &Receiver<Option<String>>,
    tell: &Tell,
) -> String {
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
    let asked = Arc::new(Mutex::new(Asked::default()));
    let open = Arc::clone(&asked);
    let reader = thread::spawn(move || {
        for line in BufReader::new(from).lines().map_while(Result::ok) {
            // The window runs the line as a value; it has to be one.
            if let Ok(said) = serde_json::from_str(&line) {
                let note = lock(&open).answered(&said, Instant::now());
                tell(News::Line(line));
                if let Some(note) = note {
                    log::write(&note);
                }
            } else {
                log::write(&format!("not understood from the board: {line:.200}"));
            }
        }
    });
    let mut error = None;
    while error.is_none() && !reader.is_finished() {
        match given.recv_timeout(Duration::from_millis(100)) {
            Ok(Some(request)) => {
                lock(&asked).put(&request, Instant::now());
                error = to.write_all(format!("{request}\n").as_bytes()).err();
            }
            Ok(None) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    drop(to);
    kill(shared);
    // What it still said comes before the end of the connection.
    let _ = reader.join();
    let said = said.all();
    if !shared.closed.load(Ordering::Relaxed) {
        let left = lock(&asked).left();
        log::write(&format!(
            "dashboard disconnected, {error:?}, not answered: {left}, said:\n{said}"
        ));
    }
    explain(None, &said)
}

fn explain(error: Option<&std::io::Error>, said: &str) -> String {
    let old = said.contains("tahtapilot-yonetim")
        && ["No such file", "not found", "bulunamadı", "yok"]
            .iter()
            .any(|w| said.contains(w));
    if old {
        return "Tahtadaki TahtaPilot bu ekranı henüz tanımıyor. Tahta kendini güncelleyince bağlantı kurulur."
            .to_owned();
    }
    link::reason(error, said)
        .unwrap_or("Tahtayla bağlantı kesildi.")
        .to_owned()
}

/// What was asked and is not answered yet: the log says which requests were
/// refused or slow. Never what was given with them, it may be a password.
#[derive(Default)]
struct Asked {
    open: HashMap<u64, (String, Instant)>,
    /// When a refusal was noted last: a page asks again every few seconds.
    noted: HashMap<String, Instant>,
}

impl Asked {
    fn put(&mut self, request: &str, now: Instant) {
        let Ok(request) = serde_json::from_str::<Value>(request) else {
            return;
        };
        if let (Some(id), Some(what)) = (request["id"].as_u64(), request["do"].as_str()) {
            self.open.insert(id, (what.to_owned(), now));
        }
    }

    /// What the log says about this answer, if anything.
    fn answered(&mut self, line: &Value, now: Instant) -> Option<String> {
        let (what, since) = self.open.remove(&line["id"].as_u64()?)?;
        let took = now.saturating_duration_since(since);
        // Only a code: other words may name what was given.
        let refused = line["error"].as_str().map(|code| {
            let plain = |b: u8| b.is_ascii_lowercase() || b == b'-';
            if code.len() <= 40 && code.bytes().all(plain) {
                code
            } else {
                "?"
            }
        });
        match refused {
            Some(code) => {
                let refusal = format!("{what} refused: {code}");
                let last = self.noted.get(&refusal);
                if last.is_some_and(|&last| now.saturating_duration_since(last) < REST) {
                    return None;
                }
                self.noted.insert(refusal.clone(), now);
                Some(format!("{refusal}, {} ms", took.as_millis()))
            }
            None if took > SLOW => Some(format!("{what} slow: {} ms", took.as_millis())),
            None => None,
        }
    }

    /// The names that never got an answer.
    fn left(&self) -> String {
        let mut names: Vec<_> = self.open.values().map(|(what, _)| what.as_str()).collect();
        names.sort_unstable();
        names.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_log_names_what_was_refused_or_slow_and_nothing_given() {
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        let mut asked = Asked::default();
        for (id, what) in ["users.password", "net.check", "disks.get", "web.get"]
            .iter()
            .enumerate()
        {
            let request = json!({ "id": id, "do": what, "with": { "password": "gizli" } });
            asked.put(&request.to_string(), start);
        }
        // Without a number nothing comes back.
        asked.put(r#"{"do":"term.keys","with":{"text":"gizli"}}"#, start);
        let refused = json!({ "id": 0, "error": "zayif-parola", "detail": "gizli" });
        assert_eq!(
            asked.answered(&refused, after(40)).as_deref(),
            Some("users.password refused: zayif-parola, 40 ms")
        );
        assert_eq!(asked.answered(&refused, after(50)), None);
        let slow = json!({ "id": 1, "ok": "gizli" });
        assert_eq!(
            asked.answered(&slow, after(2001)).as_deref(),
            Some("net.check slow: 2001 ms")
        );
        let quick = json!({ "id": 2, "ok": 1 });
        assert_eq!(asked.answered(&quick, after(2000)), None);
        assert_eq!(asked.answered(&json!({ "tell": "status" }), after(1)), None);
        assert_eq!(asked.left(), "web.get");
        // The page asks again and is refused again.
        for (id, at, noted) in [(4, 3000, false), (5, 700_000, true)] {
            asked.put(
                &json!({ "id": id, "do": "users.password" }).to_string(),
                after(at),
            );
            let again = json!({ "id": id, "error": "zayif-parola" });
            assert_eq!(asked.answered(&again, after(at + 1)).is_some(), noted);
        }
        let odd = json!({ "id": 3, "error": "gizli parola: 1234" });
        assert_eq!(
            asked.answered(&odd, after(1)).as_deref(),
            Some("web.get refused: ?, 1 ms")
        );
    }

    #[test]
    fn only_ssh_is_told_to_pack() {
        let packed = |words: &str| {
            let mut shell: Vec<String> = words.split(' ').map(str::to_owned).collect();
            pack(&mut shell);
            shell.join(" ")
        };
        assert_eq!(packed("ssh -T tahta"), "ssh -C -T tahta");
        assert_eq!(
            packed("C:/Windows/ssh.exe tahta"),
            "C:/Windows/ssh.exe -C tahta"
        );
        assert_eq!(packed("sh -c"), "sh -c");
    }

    #[test]
    fn an_older_board_is_explained() {
        for said in [
            "bash: line 1: /opt/tahtapilot/bin/tahtapilot-yonetim: No such file or directory",
            "bash: satır 1: /opt/tahtapilot/bin/tahtapilot-yonetim: Böyle bir dosya ya da dizin yok",
        ] {
            assert!(explain(None, said).contains("henüz tanımıyor"));
        }
        assert_eq!(explain(None, ""), "Tahtayla bağlantı kesildi.");
    }

    #[test]
    fn lines_go_both_ways_and_the_end_is_told() {
        // Answers every line with itself, and ends at "son".
        let shell: &[&str] = if cfg!(windows) {
            &[
                "powershell",
                "-NoProfile",
                "-Command",
                "while ($l = [Console]::In.ReadLine()) { if ($l -eq 'son') { exit }; $l }; #",
            ]
        } else {
            &[
                "sh",
                "-c",
                "while read -r l; do [ \"$l\" = son ] && exit; echo \"$l\"; done",
            ]
        };
        let (tell, told) = mpsc::channel();
        let shell = shell.iter().map(|&s| s.to_owned()).collect();
        let agent = Agent::open(
            shell,
            Arc::new(move |news| {
                let _ = tell.send(news);
            }),
        );
        let next = || told.recv_timeout(Duration::from_secs(30)).unwrap();
        agent.send("{\"id\":1}".to_owned());
        agent.send("not json".to_owned());
        agent.send("[2]".to_owned());
        assert_eq!(next(), News::Line("{\"id\":1}".to_owned()));
        assert_eq!(next(), News::Line("[2]".to_owned()));
        agent.send("son".to_owned());
        assert!(matches!(next(), News::Down(_)));
        // What is pressed meanwhile never happens, not even once it is back.
        agent.send("{\"id\":2}".to_owned());
        agent.retry_now();
        agent.send("{\"id\":3}".to_owned());
        assert_eq!(next(), News::Line("{\"id\":3}".to_owned()));
    }
}
