//! The dashboard's own `ssh tahta`: `tahtapilot-yonetim` runs at its other
//! end. Its lines go to the dashboard, and the dashboard's to it, as they
//! are.

use std::{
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

use crate::{
    link::{self, Said, lock},
    log,
};

pub const PROGRAM: &str = "exec /opt/tahtapilot/bin/tahtapilot-yonetim";
const AGAIN_AFTER: Duration = Duration::from_secs(5);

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
    let reader = thread::spawn(move || {
        for line in BufReader::new(from).lines().map_while(Result::ok) {
            // The window runs the line as a value; it has to be one.
            if serde_json::from_str::<serde_json::Value>(&line).is_ok() {
                tell(News::Line(line));
            } else {
                log::write(&format!("not understood from the board: {line:.200}"));
            }
        }
    });
    let mut error = None;
    while error.is_none() && !reader.is_finished() {
        match given.recv_timeout(Duration::from_millis(100)) {
            Ok(Some(request)) => error = to.write_all(format!("{request}\n").as_bytes()).err(),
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
        log::write(&format!("dashboard disconnected, {error:?}, said:\n{said}"));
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

#[cfg(test)]
mod tests {
    use super::*;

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
