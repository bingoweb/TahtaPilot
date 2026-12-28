//! Downloads as the board service's own account. The updater is root, but a
//! firewall on the board may let only that account out (one did on
//! 2026-12-27, and every round failed), and root has no need to speak to the
//! network. The signature and the hash are still checked by root.

use std::io::{self, BufRead as _, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStderr, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::attempt_budget;
use crate::updater::{Body, Http};

/// The argument that makes this program the one that downloads.
pub const FLAG: &str = "--fetch";
/// Its folder belongs to the service's account.
pub const HOME: &str = "/var/lib/tahtapilot";
const MAX_HEAD: u64 = 4096;
const MAX_WHY: u64 = 4096;
/// The child gives up by itself; one that does not is ended this much later.
const GRACE: Duration = Duration::from_secs(5);
const LOOK_EVERY: Duration = Duration::from_millis(20);

#[derive(Serialize, Deserialize)]
struct Request {
    url: String,
    offset: u64,
    want: u64,
    /// What is left of the round.
    millis: u64,
}

#[derive(Serialize, Deserialize)]
struct Head {
    status: u16,
    content_range: Option<String>,
}

/// Who owns `home`, as user and group; `None` where the service has no
/// account of its own (development).
#[cfg(unix)]
pub fn account(home: &Path) -> Option<(u32, u32)> {
    use std::os::unix::fs::MetadataExt as _;
    let meta = std::fs::metadata(home).ok()?;
    (meta.uid() != 0).then(|| (meta.uid(), meta.gid()))
}

#[cfg(not(unix))]
pub fn account(_: &Path) -> Option<(u32, u32)> {
    None
}

/// Starts this program again for every request.
pub struct OtherAccount {
    #[cfg_attr(not(unix), expect(dead_code, reason = "accounts are Unix's"))]
    pub account: (u32, u32),
    pub deadline: Instant,
}

impl Http for OtherAccount {
    fn open(&self, url: &str, offset: u64, want: u64) -> Result<Body, String> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err("round time is up".to_owned());
        }
        // Also right when the file was replaced during the round.
        #[cfg(target_os = "linux")]
        let own = "/proc/self/exe";
        #[cfg(not(target_os = "linux"))]
        let own = std::env::current_exe().map_err(|e| format!("download: {e}"))?;
        let mut command = Command::new(own);
        command.arg(FLAG);
        #[cfg(unix)]
        become_account(&mut command, self.account);
        let request = Request {
            url: url.to_owned(),
            offset,
            want,
            millis: u64::try_from(left.as_millis()).unwrap_or(u64::MAX),
        };
        start(command, &request, attempt_budget(want, left) + GRACE)
    }
}

/// The other groups of root are dropped along with it.
#[cfg(unix)]
fn become_account(command: &mut Command, (user, group): (u32, u32)) {
    use std::os::unix::process::CommandExt as _;
    command.uid(user).gid(group);
}

fn start(mut command: Command, request: &Request, within: Duration) -> Result<Body, String> {
    let mut child = command
        .current_dir("/")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("download: {e}"))?;
    let (stdin, stdout, stderr) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let mut answer = Answer {
        running: Running::new(child, within),
        out: None,
        err: stderr,
    };
    if let Some(mut stdin) = stdin {
        let asked = serde_json::to_vec(request).map_err(|e| e.to_string())?;
        // One that ended early says why itself.
        let _ = stdin.write_all(&asked);
    }
    let mut out = BufReader::new(stdout.ok_or("download: no output")?);
    let mut line = Vec::new();
    let read = (&mut out).take(MAX_HEAD).read_until(b'\n', &mut line);
    let Ok(head) = read
        .map_err(drop)
        .and_then(|_| serde_json::from_slice::<Head>(&line).map_err(drop))
    else {
        // One that still writes must not wait for a reader.
        drop(out);
        return Err(answer.why());
    };
    answer.out = Some(out);
    Ok(Body {
        status: head.status,
        content_range: head.content_range,
        reader: Box::new(answer),
    })
}

/// The child, ended when its time is up: that closes the pipes, so whoever
/// reads them goes on. It does not outlive this.
struct Running {
    child: Arc<Mutex<Child>>,
    /// Closed when it is no longer needed; the watch ends with it.
    _watch: Sender<()>,
}

/// Held only for a moment, never while waiting.
fn held(child: &Mutex<Child>) -> MutexGuard<'_, Child> {
    child.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Running {
    fn new(child: Child, within: Duration) -> Self {
        let child = Arc::new(Mutex::new(child));
        let (watch, over) = mpsc::channel::<()>();
        let watched = Arc::clone(&child);
        thread::spawn(move || {
            if over.recv_timeout(within) == Err(RecvTimeoutError::Timeout) {
                let _ = held(&watched).kill();
            }
        });
        Self {
            child,
            _watch: watch,
        }
    }

    fn wait(&self) -> io::Result<ExitStatus> {
        loop {
            if let Some(status) = held(&self.child).try_wait()? {
                return Ok(status);
            }
            thread::sleep(LOOK_EVERY);
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let mut child = held(&self.child);
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// The rest of its output.
struct Answer {
    running: Running,
    out: Option<BufReader<ChildStdout>>,
    err: Option<ChildStderr>,
}

impl Answer {
    /// Ends it, and what it said about the failure.
    fn why(&mut self) -> String {
        let mut said = Vec::new();
        // It has closed its output: it is ending or has gone wrong.
        if let Some(err) = self.err.take() {
            let _ = err.take(MAX_WHY).read_to_end(&mut said);
        }
        match String::from_utf8_lossy(&said).trim() {
            "" => "download: ended without an answer or out of time".to_owned(),
            said => said.to_owned(),
        }
    }
}

impl Read for Answer {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let Some(out) = &mut self.out else {
            return Ok(0);
        };
        let n = out.read(buf)?;
        if n == 0 && !buf.is_empty() {
            self.out = None;
            // A download cut off half way is not a short file.
            if !self.running.wait()?.success() {
                return Err(io::Error::other(self.why()));
            }
        }
        Ok(n)
    }
}

/// The other side: one request from `input`, its answer to `output`.
pub fn serve<H: Http>(
    input: impl Read,
    mut output: impl Write,
    http: impl FnOnce(u64) -> Result<H, String>,
) -> Result<(), String> {
    let asked: Request = serde_json::from_reader(input.take(MAX_HEAD))
        .map_err(|_| "download: request not understood".to_owned())?;
    let mut body = http(asked.millis)?.open(&asked.url, asked.offset, asked.want)?;
    let head = Head {
        status: body.status,
        content_range: body.content_range.take(),
    };
    let mut line = serde_json::to_vec(&head).map_err(|e| e.to_string())?;
    line.push(b'\n');
    output.write_all(&line).map_err(|e| e.to_string())?;
    io::copy(&mut body.reader, &mut output).map_err(|e| e.to_string())?;
    output.flush().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> Request {
        Request {
            url: "https://board.invalid/x".to_owned(),
            offset: 0,
            want: 9,
            millis: 5000,
        }
    }

    struct Fixed(u16, &'static str);

    impl Http for Fixed {
        fn open(&self, url: &str, offset: u64, want: u64) -> Result<Body, String> {
            assert_eq!((url, offset, want), ("https://board.invalid/x", 0, 9));
            Ok(Body {
                status: self.0,
                content_range: Some("bytes 0-8/9".to_owned()),
                reader: Box::new(self.1.as_bytes()),
            })
        }
    }

    #[test]
    fn answers_one_request() {
        let asked = serde_json::to_vec(&request()).unwrap();
        let mut out = Vec::new();
        serve(&asked[..], &mut out, |millis| {
            assert_eq!(millis, 5000);
            Ok(Fixed(206, "a\nb"))
        })
        .unwrap();
        let out = String::from_utf8(out).unwrap();
        let (head, body) = out.split_once('\n').unwrap();
        let head: Head = serde_json::from_str(head).unwrap();
        assert_eq!((head.status, body), (206, "a\nb"));
        assert_eq!(head.content_range.as_deref(), Some("bytes 0-8/9"));
    }

    #[test]
    fn an_odd_request_is_refused() {
        let http = |_| -> Result<Fixed, String> { panic!("asked") };
        assert!(serve(&b"--help"[..], Vec::new(), http).is_err());
    }

    #[cfg(unix)]
    fn said(script: &str) -> Result<Body, String> {
        said_within(script, Duration::from_secs(30))
    }

    #[cfg(unix)]
    fn said_within(script: &str, within: Duration) -> Result<Body, String> {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        start(command, &request(), within)
    }

    #[cfg(unix)]
    #[test]
    fn the_request_reaches_it() {
        let body = said(r#"read -r a; echo '{"status":200,"content_range":null}'; echo "$a""#);
        let mut text = String::new();
        body.unwrap().reader.read_to_string(&mut text).unwrap();
        let want = r#"{"url":"https://board.invalid/x","offset":0,"want":9,"millis":5000}"#;
        assert_eq!(text.trim(), want);
    }

    #[cfg(unix)]
    #[test]
    fn one_that_hangs_is_ended() {
        let begun = Instant::now();
        let soon = Duration::from_millis(300);
        // Before its answer, stopped by a signal, and in the middle of the file.
        assert!(said_within("exec sleep 60", soon).is_err());
        assert!(said_within("kill -STOP $$", soon).is_err());
        let half = r#"echo '{"status":200,"content_range":null}'; echo half; exec sleep 60"#;
        let mut body = said_within(half, soon).unwrap();
        assert!(body.reader.read_to_end(&mut Vec::new()).is_err());
        // One nobody reads any more.
        drop(said("echo '{\"status\":200,\"content_range\":null}'; exec sleep 60").unwrap());
        assert!(begun.elapsed() < Duration::from_secs(20));
    }

    #[cfg(unix)]
    #[test]
    fn nothing_of_root_is_left() {
        let own = Command::new("id").arg("-u").output().unwrap();
        if own.stdout != b"0\n" {
            // Only root can change accounts; the package's smoke test is root.
            return;
        }
        let mut command = Command::new("sh");
        command.args(["-c", "id -u; id -g; id -G"]);
        become_account(&mut command, (65534, 65533));
        let said = command.output().unwrap();
        assert_eq!(
            String::from_utf8(said.stdout).unwrap(),
            "65534\n65533\n65533\n"
        );
    }

    #[test]
    fn nothing_is_asked_after_the_round() {
        let late = OtherAccount {
            account: (1, 1),
            deadline: Instant::now(),
        };
        let e = late.open("https://board.invalid/x", 0, 9).err().unwrap();
        assert_eq!(e, "round time is up");
    }

    #[cfg(unix)]
    #[test]
    fn the_file_arrives_whole() {
        let whole = r#"cat >/dev/null; echo '{"status":200,"content_range":null}'; echo a; echo b"#;
        let mut body = said(whole).unwrap();
        let mut text = String::new();
        body.reader.read_to_string(&mut text).unwrap();
        assert_eq!((body.status, text.as_str()), (200, "a\nb\n"));
    }

    #[cfg(unix)]
    #[test]
    fn a_download_cut_off_is_a_failure() {
        let cut = r#"echo '{"status":200,"content_range":null}'; echo half; echo 'timed out' >&2; exit 1"#;
        let mut body = said(cut).unwrap();
        let e = body.reader.read_to_end(&mut Vec::new()).unwrap_err();
        assert_eq!(e.to_string(), "timed out");
    }

    #[cfg(unix)]
    #[test]
    fn its_own_words_tell_why_it_failed() {
        assert_eq!(said("echo refused >&2; exit 1").err().unwrap(), "refused");
        assert_eq!(
            said("exit 1").err().unwrap(),
            "download: ended without an answer or out of time"
        );
        // Endless and not an answer: neither waited for nor left behind.
        assert!(said("exec yes").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn the_folders_owner_downloads() {
        use std::os::unix::fs::MetadataExt as _;
        let dir = tempfile::tempdir().unwrap();
        let own = std::fs::metadata(dir.path()).unwrap();
        let want = (own.uid() != 0).then(|| (own.uid(), own.gid()));
        assert_eq!(account(dir.path()), want);
        assert_eq!(account(&dir.path().join("none")), None);
    }
}
