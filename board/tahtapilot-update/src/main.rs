//! `tahtapilot-update`: one signed release round, or with `--system` one
//! Pardus system upgrade round, then exit (systemd timers and the update
//! signal start it). Replaced the Go `cmd/tahtapilot-update` in ROADMAP
//! 5.8; its fallback left in 5.9b. A round takes a lock in `/run/lock`, so
//! two rounds of a kind never run at once.

mod fetch;
mod system;
mod updater;

use std::cell::Cell;
use std::fs::{File, TryLockError};
use std::io::Read as _;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};

use updater::{Body, Clock, Http, Paths, Runner, Updater};

const ROUND: Duration = Duration::from_mins(30);
const SYSTEM_ROUND: Duration = Duration::from_hours(4);
/// Extra time to repair or roll back after the round's time ran out, and
/// again after an install that ended later than the round.
const RESCUE: Duration = Duration::from_mins(15);
/// How long to read output left in the pipes by a command's children.
const PIPE_GRACE: Duration = Duration::from_secs(5);
const MAX_ERROR_OUTPUT: usize = 4096;
const RELEASE_LOCK: &str = "/run/lock/tahtapilot-update.lock";
const SYSTEM_LOCK: &str = "/run/lock/tahtapilot-system-update.lock";

/// Only these commands, never a shell; `dpkg` only to finish a broken install.
fn allowed(name: &str, args: &[&str]) -> bool {
    match name {
        "dpkg" => args == ["--configure", "-a"],
        "dpkg-query" | "apt-get" | "systemctl" => true,
        _ => false,
    }
}

struct ExecRunner {
    deadline: Instant,
    /// The end of the time after the round; the clock goes by it as well.
    rescue: Rc<Cell<Instant>>,
}

impl ExecRunner {
    fn new(deadline: Instant) -> Self {
        let rescue = Rc::new(Cell::new(deadline + RESCUE));
        Self { deadline, rescue }
    }

    fn exec(name: &str, args: &[&str], limit: Instant) -> Result<String, String> {
        if !allowed(name, args) {
            return Err("unsupported update command".to_owned());
        }
        exec(name, args, limit)
    }
}

impl Runner for ExecRunner {
    fn run(&self, name: &str, args: &[&str]) -> Result<String, String> {
        Self::exec(name, args, self.deadline)
    }

    fn repair(&self, name: &str, args: &[&str]) -> Result<String, String> {
        Self::exec(name, args, self.rescue.get())
    }

    fn installed(&self) {
        let own = Instant::now() + RESCUE;
        self.rescue.set(self.rescue.get().max(own));
    }
}

/// Runs `name` with a cleared environment until `limit`, then kills it.
fn exec(name: &str, args: &[&str], limit: Instant) -> Result<String, String> {
    if Instant::now() >= limit {
        return Err("round time is up".to_owned());
    }
    let mut child = Command::new(name)
        .args(args)
        .env_clear()
        .env("DEBIAN_FRONTEND", "noninteractive")
        .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{name}: {e}"))?;
    let (tx, rx) = mpsc::channel();
    let pipes: [(bool, Option<Box<dyn std::io::Read + Send>>); 2] = [
        (false, child.stdout.take().map(|p| Box::new(p) as _)),
        (true, child.stderr.take().map(|p| Box::new(p) as _)),
    ];
    for (is_err, pipe) in pipes {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            let _ = tx.send((is_err, bytes));
        });
    }
    drop(tx);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if Instant::now() >= limit => {
                let _ = child.kill();
                let _ = child.wait();
                break Err("round time is up".to_owned());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => break Err(e.to_string()),
        }
    };
    // A daemon started by a maintainer script may keep the pipes open.
    let (mut out, mut err) = (Vec::new(), Vec::new());
    for _ in 0..2 {
        match rx.recv_timeout(PIPE_GRACE) {
            Ok((true, bytes)) => err = bytes,
            Ok((false, bytes)) => out = bytes,
            Err(_) => break,
        }
    }
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
    match status {
        Ok(s) if s.success() => Ok(text(&out)),
        failed => {
            // apt's `E:` lines are on stderr: keep them when the output is long.
            let mut both = [err, out].concat();
            both.truncate(MAX_ERROR_OUTPUT);
            let why = failed.map_or_else(|e| e, |s| s.to_string());
            Err(format!("{name}: {why} ({})", text(&both)))
        }
    }
}

struct RealClock {
    deadline: Rc<Cell<Instant>>,
}

impl Clock for RealClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn sleep(&self, d: Duration) -> Result<(), String> {
        if Instant::now() + d > self.deadline.get() {
            return Err("round time is up".to_owned());
        }
        std::thread::sleep(d);
        Ok(())
    }
}

/// A stalled request gives up within its own budget, so the next source
/// still has time; every request also ends by the round's deadline.
struct RealHttp {
    client: reqwest::blocking::Client,
    deadline: Instant,
}

impl RealHttp {
    fn new(deadline: Instant) -> Result<Self, String> {
        #[cfg(not(target_os = "linux"))]
        {
            // Development only (see Cargo.toml); Pardus uses aws-lc-rs.
            #[expect(
                deprecated,
                reason = "ring lacks post-quantum key exchange; dev builds only"
            )]
            let provider = rustls::crypto::ring::default_provider();
            let _ = provider.install_default();
        }
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(30))
            .user_agent(format!(
                "tahtapilot-update/{}",
                option_env!("TP_VERSION").unwrap_or("dev")
            ))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self { client, deadline })
    }
}

/// The slowest transfer still worth waiting for (a school network at its
/// worst); anything slower moves on to the next source, resuming there.
const FLOOR_BYTES_PER_SEC: u64 = 16 * 1024;
const ATTEMPT_BASE: Duration = Duration::from_mins(1);

/// How long one request may take for `want` bytes, within `left`.
fn attempt_budget(want: u64, left: Duration) -> Duration {
    let transfer = Duration::from_secs(want / FLOOR_BYTES_PER_SEC);
    ATTEMPT_BASE.saturating_add(transfer).min(left)
}

impl Http for RealHttp {
    fn open(&self, url: &str, offset: u64, want: u64) -> Result<Body, String> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err("round time is up".to_owned());
        }
        let mut request = self.client.get(url).timeout(attempt_budget(want, left));
        if offset > 0 {
            request = request.header(reqwest::header::RANGE, format!("bytes={offset}-"));
        }
        // Never the URL in the message: mirror addresses are configuration.
        let response = request.send().map_err(|e| {
            let e = e.without_url();
            let mut out = e.to_string();
            let mut cause = std::error::Error::source(&e);
            while let Some(c) = cause {
                out.push_str(": ");
                out.push_str(&c.to_string());
                cause = c.source();
            }
            out
        })?;
        Ok(Body {
            status: response.status().as_u16(),
            content_range: response
                .headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned),
            reader: Box::new(response),
        })
    }
}

/// A system round downloads through apt only.
struct NoHttp;

impl Http for NoHttp {
    fn open(&self, _: &str, _: u64, _: u64) -> Result<Body, String> {
        Err("no downloads in a system round".to_owned())
    }
}

#[cfg(unix)]
fn free_bytes(path: &Path) -> std::io::Result<u64> {
    let stat = rustix::fs::statvfs(path)?;
    Ok(stat.f_bavail.saturating_mul(stat.f_frsize))
}

#[cfg(not(unix))]
#[expect(clippy::unnecessary_wraps, reason = "the Unix version can fail")]
fn free_bytes(_: &Path) -> std::io::Result<u64> {
    Ok(u64::MAX)
}

/// The held lock, or `None` while another round holds it.
fn try_lock(path: &Path) -> Result<Option<File>, String> {
    let file = File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(path)
        .map_err(|e| format!("update lock: {e}"))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(format!("update lock: {e}")),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Release,
    System,
    /// One download for a release round, as the service's account.
    Fetch,
}

/// `None` is a usage error.
fn mode(args: &[String]) -> Option<Mode> {
    match args {
        [] => Some(Mode::Release),
        [flag] if flag == "--system" => Some(Mode::System),
        [flag] if flag == fetch::FLAG => Some(Mode::Fetch),
        _ => None,
    }
}

fn fetch_one() -> ExitCode {
    let http = |millis| RealHttp::new(Instant::now() + Duration::from_millis(millis).min(ROUND));
    match fetch::serve(std::io::stdin().lock(), std::io::stdout().lock(), http) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn release_round(started: Instant) -> Result<(), String> {
    let repo = std::env::var("TP_UPDATE_REPO")
        .ok()
        .map(|r| r.trim().to_owned())
        .filter(|r| !r.is_empty())
        .unwrap_or_else(|| tp_update::DEFAULT_REPO.to_owned());
    let servers = std::env::var("TP_SERVER_URLS")
        .ok()
        .map(|r| r.trim().to_owned())
        .filter(|r| !r.is_empty())
        .unwrap_or_else(|| "http://127.0.0.1:8080".to_owned());
    let servers = tp_protocol::servers::parse_server_urls(&servers)
        .map_err(|e| format!("update endpoints: {e}"))?;
    let sources =
        tp_update::sources(&repo, &servers).map_err(|e| format!("update sources: {e}"))?;
    let deadline = started + ROUND;
    let http: Box<dyn Http> = match fetch::account(Path::new(fetch::HOME)) {
        Some(account) => Box::new(fetch::OtherAccount { account, deadline }),
        None => Box::new(RealHttp::new(deadline)?),
    };
    let runner = ExecRunner::new(deadline);
    // An install that ends just in time still gets its health check.
    let clock = RealClock {
        deadline: Rc::clone(&runner.rescue),
    };
    Updater {
        http: &*http,
        runner: &runner,
        clock: &clock,
        sources,
        paths: Paths::board(),
    }
    .round()
}

fn system_round(started: Instant) -> Result<(), String> {
    let deadline = started + SYSTEM_ROUND;
    let runner = ExecRunner::new(deadline);
    let clock = RealClock {
        deadline: Rc::new(Cell::new(deadline)),
    };
    Updater {
        http: &NoHttp,
        runner: &runner,
        clock: &clock,
        sources: Vec::new(),
        paths: Paths::board(),
    }
    .system_round(&free_bytes)
}

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_ansi(false)
        .with_target(false)
        .with_writer(std::io::stderr)
        .init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let system = match mode(&args) {
        Some(Mode::Fetch) => return fetch_one(),
        Some(mode) => mode == Mode::System,
        None => {
            eprintln!("kullanım: tahtapilot-update [--system]");
            return ExitCode::from(2);
        }
    };
    let started = Instant::now();
    let what = if system {
        "system update round"
    } else {
        "update round"
    };
    let _lock = match try_lock(Path::new(if system { SYSTEM_LOCK } else { RELEASE_LOCK })) {
        Ok(Some(lock)) => lock,
        // Not a failure: the other round does the work.
        Ok(None) => {
            tracing::info!("another {what} is running");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            tracing::error!(err = e, "{what} failed");
            return ExitCode::FAILURE;
        }
    };
    let result = if system {
        system_round(started)
    } else {
        release_round(started)
    };
    match result {
        Ok(()) => {
            tracing::info!("{what} complete");
            ExitCode::SUCCESS
        }
        Err(e) => {
            tracing::error!(err = e, "{what} failed");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_other_arguments() {
        assert_eq!(mode(&[]), Some(Mode::Release));
        assert_eq!(mode(&["--system".to_owned()]), Some(Mode::System));
        assert_eq!(mode(&["--fetch".to_owned()]), Some(Mode::Fetch));
        assert_eq!(mode(&["--other".to_owned()]), None);
        assert_eq!(mode(&["--system".to_owned(), "x".to_owned()]), None);
    }

    #[test]
    fn runs_only_the_fixed_commands() {
        let runner = ExecRunner::new(Instant::now() + Duration::from_secs(5));
        assert!(
            runner
                .run("dpkg", &["-i", "x.deb"])
                .is_err_and(|e| e == "unsupported update command")
        );
        assert!(
            runner
                .run("sh", &["-c", "true"])
                .is_err_and(|e| e == "unsupported update command")
        );
        assert!(allowed("dpkg", &["--configure", "-a"]));
        assert!(allowed("apt-get", &["update"]));
    }

    #[test]
    fn only_a_repair_has_time_after_the_round() {
        let late = ExecRunner::new(Instant::now());
        let install = ["install", "--allow-downgrades", "x.deb"];
        let up = |e: String| e == "round time is up";
        assert!(late.run("apt-get", &install).is_err_and(up));
        // It is started: what it says depends on the machine.
        let repaired = late.repair("dpkg-query", &["--version"]);
        assert!(!repaired.is_err_and(up));
    }

    #[test]
    fn what_follows_an_install_has_time_of_its_own() {
        let now = Instant::now();
        let runner = ExecRunner::new(now);
        let clock = RealClock {
            deadline: Rc::clone(&runner.rescue),
        };
        // The install took all of the time after the round.
        runner.rescue.set(now);
        let up = |e: String| e == "round time is up";
        assert!(runner.repair("dpkg-query", &["--version"]).is_err_and(up));
        assert!(clock.sleep(Duration::ZERO).is_err());
        runner.installed();
        assert!(!runner.repair("dpkg-query", &["--version"]).is_err_and(up));
        assert!(clock.sleep(Duration::ZERO).is_ok());
        // One that ended early takes no time away.
        let later = now + RESCUE * 3;
        runner.rescue.set(later);
        runner.installed();
        assert_eq!(runner.rescue.get(), later);
    }

    #[test]
    fn a_stalled_request_does_not_take_the_round() {
        let round = Duration::from_mins(30);
        // A manifest: one minute, never the whole round.
        assert_eq!(attempt_budget(4096, round), Duration::from_secs(60));
        // A 2.2 MB package: a minute plus 16 KiB/s.
        assert_eq!(
            attempt_budget(2_253_244, round),
            Duration::from_secs(60 + 137)
        );
        // Never past the round's end.
        assert_eq!(
            attempt_budget(2_253_244, Duration::from_secs(40)),
            Duration::from_secs(40)
        );
        assert_eq!(attempt_budget(u64::MAX, round), round);
    }

    #[test]
    fn one_round_holds_the_lock() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("update.lock");
        let held = try_lock(&path).expect("lock").expect("free");
        assert!(
            try_lock(&path).expect("lock").is_none(),
            "a second round must wait"
        );
        drop(held);
        assert!(try_lock(&path).expect("lock").is_some());
    }

    #[test]
    fn nothing_starts_after_the_deadline() {
        let err = exec("systemctl", &["is-active", "x"], Instant::now()).expect_err("late");
        assert_eq!(err, "round time is up");
    }

    #[cfg(unix)]
    #[test]
    fn kills_a_command_at_the_deadline() {
        let begun = Instant::now();
        let err = exec("sleep", &["30"], begun + Duration::from_millis(300)).expect_err("killed");
        assert_eq!(err, "sleep: round time is up ()");
        assert!(begun.elapsed() < Duration::from_secs(10));
    }

    #[cfg(unix)]
    #[test]
    fn keeps_stderr_first_in_errors() {
        let script =
            "head -c 8000 /dev/zero | tr '\\0' o; echo 'E: Unable to locate package' >&2; exit 3";
        let err = exec(
            "sh",
            &["-c", script],
            Instant::now() + Duration::from_secs(20),
        )
        .expect_err("fails");
        assert!(err.contains("E: Unable to locate package"), "{err}");
        assert!(err.len() < MAX_ERROR_OUTPUT + 100);
    }
}
