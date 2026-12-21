//! Automatic startup failure reports for a Windows board (ADR 0043): a fixed
//! stage and code, which files exist and whether the packaged defaults were
//! used, sent best effort to the fixed production addresses. No raw message,
//! path, key or identity ever leaves the machine.

use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use tp_protocol::BoardReport;

use crate::config;
use crate::status::VERSION;

/// The three production addresses, in priority order (ADR 0006).
const ENDPOINTS: [&str; 3] = [
    "https://tahtapilot.taylansoylu.tech",
    "https://tahtapilot-edge.taylansoylu.workers.dev",
    "https://tahtapilot-edge.fly.dev",
];
/// A report that has not been answered in this time moves to the next address.
const TIMEOUT: Duration = Duration::from_secs(2);

/// A failure stage as the report contract names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    StateFolder,
    LogFile,
    Settings,
    Runtime,
    Enrollment,
    ServiceLoop,
}

impl Stage {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::StateFolder => "state-folder",
            Self::LogFile => "log-file",
            Self::Settings => "settings",
            Self::Runtime => "runtime",
            Self::Enrollment => "enrollment",
            Self::ServiceLoop => "service-loop",
        }
    }
}

/// Sends one report for `stage`/`code`, at most once per code in the process,
/// from its own small runtime so that a failure before the daemon's runtime
/// exists (or on its thread) can still report, and waits for it at most one
/// endpoint round plus a second so a failing start does not exit before it is
/// sent.
pub fn report(stage: Stage, code: &'static str) {
    if cfg!(test) || std::env::var("TP_DEV").as_deref() == Ok("1") {
        return;
    }
    if !first_time(code) {
        return;
    }
    let report = build(stage, code);
    let (done, sent) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("board-report".into())
        .spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            runtime.block_on(send(&report));
            let _ = done.send(());
        });
    if spawned.is_ok() {
        let _ = sent.recv_timeout(TIMEOUT * 3 + Duration::from_secs(1));
    }
}

/// The fixed stage and code for an existing `note_failure(stage, message)`
/// call; the message itself is never sent.
pub fn classify(stage: &str, message: &str) -> (Stage, &'static str) {
    let unsafe_folder = ["belongs to", "link or not a folder", "still open to"]
        .iter()
        .any(|part| message.contains(part));
    match stage {
        "state folder" if unsafe_folder => (Stage::StateFolder, "unsafe-state-folder"),
        "state folder" => (Stage::StateFolder, "state-folder-io"),
        "log file" => (Stage::LogFile, "log-file-unwritable"),
        "settings" => (Stage::Settings, "invalid-settings"),
        "runtime" => (Stage::Runtime, "runtime-start"),
        "enrolment" if message.contains("rejected") => (Stage::Enrollment, "enrollment-rejected"),
        "enrolment" => (Stage::Enrollment, "enrollment-retry"),
        _ => (Stage::ServiceLoop, "service-loop-failed"),
    }
}

/// Names the failure in the log, the fallback file and the event log, then
/// reports its fixed code.
pub fn from_note(stage: &str, message: &str) {
    let (stage, code) = classify(stage, message);
    report(stage, code);
}

fn first_time(code: &str) -> bool {
    static SEEN: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
    let Ok(mut seen) = SEEN.lock() else {
        return false;
    };
    seen.insert(code.to_owned())
}

/// What the process knows about itself, without a word of free text.
fn build(stage: Stage, code: &'static str) -> BoardReport {
    let folder = config::windows_folder();
    let settings_file = std::env::var_os("TP_ENV_FILE")
        .filter(|p| !p.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| folder.as_ref().map(|dir| dir.join("board.env")))
        .is_some_and(|path| path.is_file());
    let state_dir = std::env::var_os("TP_STATE_DIR")
        .filter(|p| !p.is_empty())
        .map(std::path::PathBuf::from)
        .or(folder)
        .unwrap_or_default();
    BoardReport {
        platform: "windows".into(),
        version: VERSION.to_owned(),
        stage: stage.as_str().into(),
        code: code.to_owned(),
        settings_file,
        identity_file: state_dir.join(crate::enroll::IDENTITY_FILE).is_file(),
        receipt_file: state_dir.join(crate::enroll::RECEIPT_FILE).is_file(),
        packaged_defaults: config::settings_recovered(),
    }
}

async fn send(report: &BoardReport) {
    let body = report.to_json();
    let client = crate::net::client(TIMEOUT);
    for origin in ENDPOINTS {
        let sent = client
            .post(format!("{origin}/v1/board-report"))
            .header("Content-Type", "application/json")
            .body(body.clone())
            .send()
            .await;
        if sent.is_ok_and(|response| response.status().is_success()) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_map_to_fixed_stages_and_codes() {
        assert_eq!(
            classify("state folder", "C:\\x belongs to S-1-5-21"),
            (Stage::StateFolder, "unsafe-state-folder")
        );
        assert_eq!(
            classify("state folder", "icacls: denied"),
            (Stage::StateFolder, "state-folder-io")
        );
        assert_eq!(
            classify("settings", "TP_SERVER_PUBKEY must be a key"),
            (Stage::Settings, "invalid-settings")
        );
        assert_eq!(
            classify("enrolment", "activation configuration rejected (HTTP 403)"),
            (Stage::Enrollment, "enrollment-rejected")
        );
        assert_eq!(
            classify("enrolment", "no healthy server endpoint: x"),
            (Stage::Enrollment, "enrollment-retry")
        );
    }

    #[test]
    fn a_report_carries_only_fixed_values() {
        let report = build(Stage::Settings, "invalid-settings");
        assert_eq!(report.platform, "windows");
        let body = report.to_json();
        assert!(body.len() < tp_protocol::MAX_BOARD_REPORT_BYTES);
        assert_eq!(
            tp_protocol::decode_board_report(body.as_bytes()),
            Ok(report)
        );
    }
}
