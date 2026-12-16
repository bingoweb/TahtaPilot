//! Small files other board processes read (Go: `status.go`,
//! `updatesignal.go`): the service's heartbeat for the updaters (which pause
//! while the board is in use), the update signal their systemd path unit
//! watches, and the saved controller that keeps "in use" across a restart.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tokio::sync::watch;
use tp_protocol::v2::Controller;
use tp_signing::write_file_atomic;

pub const STATUS_PATH: &str = "/run/tahtapilot/status.json";
pub const UPDATE_SIGNAL_PATH: &str = "/run/tahtapilot/update-now";
pub const STATUS_INTERVAL: Duration = Duration::from_secs(30);
const RETRY: Duration = Duration::from_millis(100);

/// The release this binary belongs to; packaging sets `TP_VERSION`.
pub const VERSION: &str = match option_env!("TP_VERSION") {
    Some(v) => v,
    None => "dev",
};

/// The release's codename (Go: `version.Codename`): the three names take
/// turns by the release number after the dot; anything else is the first.
#[must_use]
pub fn codename(version: &str) -> &'static str {
    const SIGNATURE: [&str; 3] = ["Taylan", "Arya", "Melinda"];
    let release = version
        .split_once('.')
        .filter(|(major, minor)| {
            !major.is_empty()
                && minor.len() == 3
                && major.bytes().all(|b| b.is_ascii_digit())
                && minor.bytes().all(|b| b.is_ascii_digit())
        })
        .and_then(|(_, minor)| minor.parse::<usize>().ok());
    release.map_or(SIGNATURE[0], |n| SIGNATURE[n % 3])
}

/// `/run/tahtapilot/…` on a real board, the state directory otherwise.
#[must_use]
pub fn run_path(state_dir: &Path, dev: bool, system: &str) -> PathBuf {
    if dev || !cfg!(target_os = "linux") {
        let name = Path::new(system).file_name().expect("a file name");
        state_dir.join(name)
    } else {
        PathBuf::from(system)
    }
}

/// `{"version":…,"at":<unix s>,"inUse":…}` plus a newline, as Go writes it.
#[must_use]
pub fn status_json(at: SystemTime, in_use: bool) -> String {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Status {
        version: &'static str,
        at: u64,
        in_use: bool,
    }
    let at = at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let status = Status {
        version: VERSION,
        at,
        in_use,
    };
    serde_json::to_string(&status).expect("the status serialises") + "\n"
}

/// The controller saved by [`run_status`]; `None` when there is none or the
/// file is unreadable.
#[must_use]
pub fn load_controller(path: &Path) -> Option<Controller> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()?
}

/// Writes the status every 30 s and whenever the controller changes, and
/// saves the controller then (`null` when none); a failed write is retried
/// soon and logged once until it works again.
pub async fn run_status(
    path: PathBuf,
    saved: PathBuf,
    mut controller: watch::Receiver<Option<Controller>>,
) {
    let mut ticker = tokio::time::interval(STATUS_INTERVAL);
    let mut failed = false;
    loop {
        let now = controller.borrow_and_update().clone();
        let data = status_json(SystemTime::now(), now.is_some());
        let (target, keep) = (path.clone(), saved.clone());
        let wrote = tokio::task::spawn_blocking(move || {
            let kept = serde_json::to_vec(&now).expect("a controller serialises");
            write_file_atomic(&keep, &kept, 0o600)?;
            write_file_atomic(&target, data.as_bytes(), 0o644)
        })
        .await;
        match wrote {
            Ok(Ok(())) => failed = false,
            Ok(Err(e)) => {
                if !failed {
                    tracing::warn!(err = %e, "daemon status write failed");
                }
                failed = true;
            }
            Err(_) => failed = true,
        }
        if failed {
            tokio::time::sleep(RETRY).await;
            continue;
        }
        tokio::select! {
            _ = ticker.tick() => {}
            changed = controller.changed() => if changed.is_err() { return },
        }
    }
}

/// Writes a changed update signal (a positive release number) for the
/// updater's path unit; failures are logged once per value.
pub struct UpdateSignal {
    path: PathBuf,
    failed: Option<i64>,
}

impl UpdateSignal {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path, failed: None }
    }

    pub fn notify(&mut self, value: i64) {
        if value <= 0 {
            return;
        }
        let text = value.to_string();
        let result = match std::fs::read(&self.path) {
            Ok(old) if old == text.as_bytes() => return,
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => write_file_atomic(&self.path, text.as_bytes(), 0o644),
        };
        match result {
            Ok(()) => self.failed = None,
            Err(e) => {
                if self.failed != Some(value) {
                    tracing::warn!(value, err = %e, "update signal write failed");
                }
                self.failed = Some(value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codename_matches_go() {
        for (version, name) in [
            ("0.001", "Arya"),
            ("0.002", "Melinda"),
            ("0.003", "Taylan"),
            ("0.999", "Taylan"),
            ("1.001", "Arya"),
            ("0.251", "Melinda"),
            ("dev", "Taylan"),
            ("0.0.0-dev", "Taylan"),
            ("0.01", "Taylan"),
            ("x.001", "Taylan"),
        ] {
            assert_eq!(codename(version), name, "{version}");
        }
    }

    #[test]
    fn status_matches_the_go_file() {
        let at = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        assert_eq!(
            status_json(at, true),
            format!("{{\"version\":\"{VERSION}\",\"at\":1700000000,\"inUse\":true}}\n")
        );
        let dir = Path::new("/var/lib/tahtapilot");
        assert_eq!(run_path(dir, true, STATUS_PATH), dir.join("status.json"));
    }

    #[test]
    fn the_update_signal_changes_only_on_a_new_value() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("update-now");
        let mut signal = UpdateSignal::new(path.clone());
        signal.notify(0);
        assert!(!path.exists());
        signal.notify(247);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "247");
        let before = std::fs::metadata(&path).unwrap().modified().unwrap();
        signal.notify(247);
        assert_eq!(
            std::fs::metadata(&path).unwrap().modified().unwrap(),
            before
        );
        signal.notify(248);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "248");
    }

    #[tokio::test]
    async fn status_follows_use() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("status.json");
        let saved = dir.path().join("controller.json");
        let (tx, rx) = watch::channel(None);
        let task = tokio::spawn(run_status(path.clone(), saved.clone(), rx));
        // Polled, not slept: a busy CI machine is slow to schedule the task.
        let written = async |needle: &str| {
            for _ in 0..100 {
                if std::fs::read_to_string(&path).is_ok_and(|s| s.contains(needle)) {
                    return true;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            false
        };
        assert!(written("\"inUse\":false").await);
        assert_eq!(load_controller(&saved), None);
        let ayse = Controller {
            name: "Ayşe".into(),
            since: "2026-12-16T09:00:00Z".into(),
        };
        tx.send(Some(ayse.clone())).unwrap();
        assert!(written("\"inUse\":true").await);
        assert_eq!(load_controller(&saved), Some(ayse), "a restart still knows");
        drop(tx);
        tokio::time::timeout(Duration::from_secs(1), task)
            .await
            .unwrap()
            .unwrap();
    }
}
