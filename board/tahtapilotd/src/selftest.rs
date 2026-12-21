//! The field self-test (Go: `selftest.go`), model 2: version, server, clock,
//! desktop agent (`shell`), vault and system update. Conversion, media and
//! the `WebKit` stage are gone with ADR 0019: files open in Pardus programs.
//! It runs once per release at start and again whenever the server or the
//! lab asks; each report goes to `POST /v1/board/report`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, watch};
use tp_signing::write_file_atomic;

use crate::daemon::sample;
use crate::status::VERSION;
use crate::transport::{LongPoll, retry_delay, unix_ms};

pub const BUILD_PATH: &str = "/usr/share/tahtapilot/build.json";

/// Where the release facts are read from: the package's file on Pardus, a
/// file in the state folder on a Windows board (the service writes it, see
/// `winsvc`; the installer will add the commit).
#[must_use]
pub fn build_path(state_dir: &Path) -> PathBuf {
    if cfg!(windows) {
        state_dir.join("build.json")
    } else {
        PathBuf::from(BUILD_PATH)
    }
}

/// A Windows board has no package to carry `build.json`: the service leaves
/// one for this version unless one for it is there already (the installer
/// puts the commit in).
#[cfg(windows)]
pub fn ensure_build_file(state_dir: &Path) {
    let path = build_path(state_dir);
    if build(&path).is_ok_and(|(version, _)| version == VERSION) {
        return;
    }
    let text = format!(r#"{{"version":"{VERSION}","commit":""}}"#);
    if let Err(e) = std::fs::write(&path, text) {
        tracing::warn!(err = %e, "write build file");
    }
}
pub const SYSTEM_STATUS_PATH: &str = "/var/lib/tahtapilot-update/system.json";
const SERVER_WAIT: Duration = Duration::from_mins(2);
const AGENT_WAIT: Duration = Duration::from_mins(3);
const MAX_DETAIL: usize = 120;
const MAX_REPORT: usize = 16 * 1024;
/// A report the server cannot be reached for is given up after this many
/// tries (minutes with the backoff), so later requests still run.
const REPORT_ATTEMPTS: u32 = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub name: &'static str,
    pub state: &'static str,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub version: String,
    pub commit: String,
    pub checks: Vec<Check>,
    pub at: i64,
}

#[derive(Debug, Deserialize)]
struct Build {
    version: String,
    #[serde(default)]
    commit: String,
}

/// What the checks look at.
pub struct Env {
    pub state_dir: PathBuf,
    pub build_path: PathBuf,
    pub system_path: PathBuf,
    /// True once a poll has succeeded.
    pub server: watch::Receiver<bool>,
    /// The connected desktop agent's version.
    pub agent: watch::Receiver<Option<String>>,
    pub carrier: Arc<LongPoll>,
    /// How long to wait for the server and for the agent.
    pub waits: (Duration, Duration),
}

impl Env {
    /// The production waits: two minutes for the server, three for the agent.
    pub const WAITS: (Duration, Duration) = (SERVER_WAIT, AGENT_WAIT);
}

fn check(name: &'static str, passed: bool, detail: &str) -> Check {
    let mut detail = detail.to_owned();
    if let Some((cut, _)) = detail.char_indices().nth(MAX_DETAIL) {
        detail.truncate(cut);
    }
    Check {
        name,
        state: if passed { "passed" } else { "failed" },
        detail,
    }
}

async fn wait_for<T>(
    mut rx: watch::Receiver<T>,
    limit: Duration,
    ok: impl FnMut(&T) -> bool,
) -> bool {
    tokio::time::timeout(limit, rx.wait_for(ok))
        .await
        .is_ok_and(|r| r.is_ok())
}

/// Reads the build file; `None` when it is missing or malformed.
fn build(path: &Path) -> Result<(String, String), String> {
    let raw =
        std::fs::read(path).map_err(|e| format!("selftest build metadata unavailable: {e}"))?;
    let b: Build = serde_json::from_slice(&raw)
        .map_err(|e| format!("selftest build metadata invalid: {e}"))?;
    Ok((b.version, b.commit))
}

/// Runs every check (waits up to two minutes for the server and three for
/// the agent).
///
/// # Errors
/// When the build file cannot be read: there is nothing to report against.
pub async fn run_checks(env: &Env) -> Result<Report, String> {
    let path = env.build_path.clone();
    let (version, commit) = blocking(move || build(&path))
        .await
        .unwrap_or_else(|| Err("selftest build metadata unavailable".into()))?;
    let mut checks = Vec::new();
    let matched = version == VERSION;
    checks.push(check(
        "version",
        matched,
        if matched {
            "matched"
        } else {
            "build version mismatch"
        },
    ));
    let server = wait_for(env.server.clone(), env.waits.0, |v| *v).await;
    checks.push(check(
        "server",
        server,
        if server {
            "connected"
        } else {
            "server not connected"
        },
    ));
    let clock = env.carrier.clock_offset();
    checks.push(check(
        "clock",
        clock.is_some(),
        &clock.map_or_else(|| "no server time".to_owned(), |ms| format!("{ms:+} ms")),
    ));
    let agent = wait_for(env.agent.clone(), env.waits.1, Option::is_some).await;
    checks.push(check(
        "shell",
        agent,
        if agent {
            "connected"
        } else {
            "desktop agent not connected (session closed?)"
        },
    ));
    let dir = env.state_dir.clone();
    let vault = blocking(move || vault_readable(&dir))
        .await
        .unwrap_or(false);
    checks.push(check(
        "vault",
        vault,
        if vault {
            "readable by the session"
        } else {
            "state directory not readable by the session"
        },
    ));
    let path = env.system_path.clone();
    let (system, detail) = blocking(move || system_update(&path))
        .await
        .unwrap_or((false, "no system update yet".into()));
    checks.push(check("system", system, &detail));
    Ok(Report {
        version,
        commit,
        checks,
        at: unix_ms(env.carrier.now()) / 1000,
    })
}

/// The agent runs as the teacher: the state directory and the vault must be
/// world-readable and searchable, and not under a `private` directory.
fn vault_readable(state_dir: &Path) -> bool {
    let vault = state_dir.join("vault");
    if std::fs::create_dir_all(&vault).is_err() || crate::vault::set_mode(&vault, 0o755).is_err() {
        return false;
    }
    let Ok(real) = std::fs::canonicalize(state_dir) else {
        return false;
    };
    if real.components().any(|c| c.as_os_str() == "private") {
        return false;
    }
    [state_dir, vault.as_path()]
        .iter()
        .all(|p| others_can_read(p))
}

#[cfg(unix)]
fn others_can_read(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o005 == 0o005)
}

#[cfg(not(unix))]
fn others_can_read(path: &Path) -> bool {
    path.is_dir()
}

/// The system updater's last result; no file yet is a pass.
fn system_update(path: &Path) -> (bool, String) {
    #[derive(Deserialize)]
    struct Status {
        #[serde(default)]
        at: String,
        #[serde(default)]
        result: String,
        #[serde(default, rename = "rebootRequired")]
        reboot_required: bool,
        #[serde(default)]
        remaining: i64,
    }
    let Ok(raw) = std::fs::read(path) else {
        return (true, "no system update yet".into());
    };
    match serde_json::from_slice::<Status>(&raw) {
        Ok(s) if !s.result.is_empty() => {
            let ok = s.result == "upgraded" || s.result == "paused-in-use";
            let mut detail = format!("{} {} remaining={}", s.result, s.at, s.remaining);
            if s.reboot_required {
                detail.push_str(" · restart pending");
            }
            (ok, detail)
        }
        _ => (false, "no system update yet".into()),
    }
}

/// Sends a report; true once the server took it (a signed 204). A 4xx is
/// final (the server refuses this report), other failures are retried.
async fn send(carrier: &LongPoll, report: &Report) -> bool {
    let Ok(body) = serde_json::to_vec(report) else {
        return false;
    };
    if body.len() > MAX_REPORT {
        tracing::error!("selftest report over 16 KiB");
        return false;
    }
    for attempt in 0..REPORT_ATTEMPTS {
        if attempt > 0 {
            tokio::time::sleep(retry_delay((attempt - 1).min(5), sample())).await;
        }
        let body = Some((body.clone(), "application/json"));
        match carrier.call("POST", "/v1/board/report", body).await {
            Ok(a) if a.signed && a.status.as_u16() == 204 => return true,
            Ok(a) if a.status.is_client_error() => {
                tracing::error!(status = a.status.as_u16(), "selftest report refused");
                return false;
            }
            Ok(a) => tracing::warn!(status = a.status.as_u16(), "selftest report refused"),
            Err(e) => tracing::warn!(err = %e, "selftest report not sent"),
        }
    }
    false
}

#[derive(Serialize, Deserialize)]
struct Marker {
    version: String,
    at: i64,
}

#[derive(Serialize, Deserialize, Default)]
struct Handled {
    handled: i64,
}

/// Runs file work off the runtime thread.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tokio::task::spawn_blocking(work).await.ok()
}

async fn write(path: PathBuf, data: String) -> std::io::Result<()> {
    blocking(move || write_file_atomic(&path, data.as_bytes(), 0o600))
        .await
        .unwrap_or_else(|| Err(std::io::Error::other("write task failed")))
}

fn json_line<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_default() + "\n"
}

fn read_json<T: for<'a> Deserialize<'a>>(path: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Runs once per release at start, then for every server request newer
/// than the last one handled (`selftest-request.json`) and for every lab
/// request. Server numbers are seconds; a lab run never moves that mark.
pub async fn run(env: Env, mut server: watch::Receiver<i64>, mut lab: mpsc::Receiver<()>) {
    let marker = env.state_dir.join("selftest.json");
    let (build_path, marker_path) = (env.build_path.clone(), marker.clone());
    let done = blocking(move || {
        let release = build(&build_path).map(|(v, _)| v);
        read_json::<Marker>(&marker_path)
            .is_some_and(|m| release.as_ref().is_ok_and(|v| *v == m.version))
    })
    .await
    .unwrap_or(false);
    if !done {
        run_once(&env, &marker).await;
    }
    let requested = env.state_dir.join("selftest-request.json");
    let path = requested.clone();
    let mut handled = blocking(move || read_json::<Handled>(&path))
        .await
        .flatten()
        .unwrap_or_default()
        .handled;
    loop {
        tokio::select! {
            changed = server.changed() => {
                if changed.is_err() {
                    return;
                }
                let n = *server.borrow_and_update();
                if n <= handled || !run_once(&env, &marker).await {
                    continue;
                }
                let data = json_line(&Handled { handled: n });
                if let Err(e) = write(requested.clone(), data).await {
                    tracing::warn!(err = %e, "selftest request marker write failed");
                    continue;
                }
                handled = n;
            }
            Some(()) = lab.recv() => {
                run_once(&env, &marker).await;
            }
        }
    }
}

/// One run; true when its report reached the server.
async fn run_once(env: &Env, marker: &Path) -> bool {
    let report = match run_checks(env).await {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!(err = e, "board selftest incomplete");
            return false;
        }
    };
    let failed: Vec<&str> = report
        .checks
        .iter()
        .filter(|c| c.state == "failed")
        .map(|c| c.name)
        .collect();
    tracing::info!(failed = failed.join(","), "board selftest finished");
    if !send(&env.carrier, &report).await {
        return false;
    }
    let data = json_line(&Marker {
        version: report.version.clone(),
        at: report.at,
    });
    if let Err(e) = write(marker.to_owned(), data).await {
        tracing::warn!(err = %e, "selftest marker write failed");
    }
    true
}

#[cfg(test)]
mod tests {
    use ed25519_dalek::SigningKey;

    use super::*;
    use crate::config::parse_server_urls;
    use crate::endpoints::Endpoints;

    fn env(dir: &Path, server: bool, agent: bool) -> Env {
        env_at("http://127.0.0.1:9", dir, server, agent)
    }

    fn env_at(origin: &str, dir: &Path, server: bool, agent: bool) -> Env {
        let key = SigningKey::from_bytes(&[4; 32]);
        let id = tp_protocol::sha256_hex(key.verifying_key().as_bytes());
        let carrier = Arc::new(LongPoll::new(
            Arc::new(Endpoints::new(parse_server_urls(origin).unwrap())),
            key,
            id,
            SigningKey::from_bytes(&[9; 32]).verifying_key(),
            dir.to_owned(),
        ));
        Env {
            state_dir: dir.to_owned(),
            build_path: dir.join("build.json"),
            system_path: dir.join("system.json"),
            server: watch::channel(server).1,
            agent: watch::channel(agent.then(|| "0.300".to_owned())).1,
            carrier,
            waits: (Duration::from_millis(50), Duration::from_millis(50)),
        }
    }

    #[tokio::test]
    async fn reports_each_check() {
        let dir = tempfile::tempdir().unwrap();
        let e = env(dir.path(), true, false);
        assert!(run_checks(&e).await.is_err(), "no build file, no report");
        std::fs::write(
            &e.build_path,
            format!(r#"{{"version":"{VERSION}","commit":"abc"}}"#),
        )
        .unwrap();
        std::fs::write(
            &e.system_path,
            r#"{"at":"2026-12-16","result":"failed","rebootRequired":true,"remaining":3}"#,
        )
        .unwrap();
        let r = run_checks(&e).await.unwrap();
        let states: Vec<_> = r.checks.iter().map(|c| (c.name, c.state)).collect();
        assert_eq!(
            states,
            [
                ("version", "passed"),
                ("server", "passed"),
                ("clock", "failed"),
                ("shell", "failed"),
                ("vault", "passed"),
                ("system", "failed"),
            ]
        );
        assert_eq!(
            r.checks[5].detail,
            "failed 2026-12-16 remaining=3 · restart pending"
        );
        assert_eq!(r.commit, "abc");
        let names: Vec<_> = r.checks.iter().map(|c| c.name).collect();
        for name in names {
            assert!(
                [
                    "version", "server", "clock", "shell", "office", "media", "vault", "stage",
                    "system"
                ]
                .contains(&name),
                "the server accepts {name}"
            );
        }
    }

    #[test]
    fn details_are_cut_to_120_characters() {
        let c = check("system", false, &"ğ".repeat(200));
        assert_eq!(c.detail.chars().count(), MAX_DETAIL);
        assert_eq!(
            system_update(Path::new("/nonexistent/system.json")),
            (true, "no system update yet".into())
        );
    }

    #[tokio::test]
    async fn server_requests_run_once_and_lab_runs_leave_their_mark() {
        let (origin, seen) = crate::net::testserver::signing(|r| {
            assert!(r.uri.starts_with("/v1/board/report"));
            (204, String::new(), true)
        })
        .await;
        let dir = tempfile::tempdir().unwrap();
        let e = env_at(&origin, dir.path(), true, true);
        std::fs::write(
            &e.build_path,
            format!(r#"{{"version":"{VERSION}","commit":"abc"}}"#),
        )
        .unwrap();
        // This release already ran: no run at start.
        std::fs::write(
            dir.path().join("selftest.json"),
            format!(r#"{{"version":"{VERSION}","at":1}}"#),
        )
        .unwrap();
        let reports = || {
            seen.lock()
                .unwrap()
                .iter()
                .filter(|q| q.uri != "/healthz")
                .count()
        };
        let (server, server_rx) = watch::channel(0);
        let (lab, lab_rx) = mpsc::channel(1);
        let task = tokio::spawn(run(e, server_rx, lab_rx));
        let settle = || tokio::time::sleep(Duration::from_millis(400));
        server.send_replace(1_700_000_000);
        settle().await;
        assert_eq!(reports(), 1, "a server request runs");
        server.send_replace(1_700_000_000);
        settle().await;
        assert_eq!(reports(), 1, "the same request does not run again");
        lab.send(()).await.unwrap();
        settle().await;
        assert_eq!(reports(), 2, "a lab request runs");
        server.send_replace(1_600_000_000);
        settle().await;
        assert_eq!(reports(), 2, "an older request does not run");
        let mark = std::fs::read_to_string(dir.path().join("selftest-request.json")).unwrap();
        assert_eq!(
            mark, "{\"handled\":1700000000}\n",
            "the lab run left the mark alone"
        );
        task.abort();
    }
}
