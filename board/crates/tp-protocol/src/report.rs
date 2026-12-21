//! Windows board startup report contract (`contracts/schema/board-report.schema.json`,
//! ADR 0043). A report is untrusted diagnostics: it names a fixed stage and
//! code and file presence, never a message, path or identity.

use serde::{Deserialize, Serialize};

use crate::Invalid;

pub const MAX_BOARD_REPORT_BYTES: usize = 1024;
pub const BOARD_REPORT_PLATFORMS: [&str; 1] = ["windows"];
pub const BOARD_REPORT_STAGES: [&str; 6] = [
    "state-folder",
    "log-file",
    "settings",
    "runtime",
    "enrollment",
    "service-loop",
];
pub const BOARD_REPORT_CODES: [&str; 8] = [
    "unsafe-state-folder",
    "state-folder-io",
    "log-file-unwritable",
    "invalid-settings",
    "runtime-start",
    "enrollment-rejected",
    "enrollment-retry",
    "service-loop-failed",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the report contract fixes four presence flags"
)]
pub struct BoardReport {
    pub platform: String,
    pub version: String,
    pub stage: String,
    pub code: String,
    pub settings_file: bool,
    pub identity_file: bool,
    pub receipt_file: bool,
    pub packaged_defaults: bool,
}

impl BoardReport {
    /// The request body exactly as the server expects it.
    ///
    /// # Panics
    /// When the report cannot be serialized; every field is a string or a
    /// boolean, so that cannot happen.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a report is plain JSON")
    }
}

/// # Errors
/// [`Invalid`] when the body is too large, has another shape or names a value
/// outside the fixed lists.
pub fn decode_board_report(data: &[u8]) -> Result<BoardReport, Invalid> {
    if data.len() > MAX_BOARD_REPORT_BYTES {
        return Err(Invalid::new("board report too large"));
    }
    let report: BoardReport =
        serde_json::from_slice(data).map_err(|_| Invalid::new("invalid board report JSON"))?;
    validate_board_report(&report)?;
    Ok(report)
}

/// Checks the fixed values of an already parsed report.
///
/// # Errors
/// [`Invalid`] naming the field that is outside its list.
pub fn validate_board_report(report: &BoardReport) -> Result<(), Invalid> {
    if !BOARD_REPORT_PLATFORMS.contains(&report.platform.as_str()) {
        return Err(Invalid::new("board report platform"));
    }
    if !board_version(&report.version) {
        return Err(Invalid::new("board report version"));
    }
    if !BOARD_REPORT_STAGES.contains(&report.stage.as_str()) {
        return Err(Invalid::new("board report stage"));
    }
    if !BOARD_REPORT_CODES.contains(&report.code.as_str()) {
        return Err(Invalid::new("board report code"));
    }
    Ok(())
}

/// `dev` or three numbers separated by dots.
fn board_version(version: &str) -> bool {
    if version == "dev" {
        return true;
    }
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_board_report_fixtures() {
        let path = crate::contracts_dir().join("fixtures/board-report.json");
        let cases: Vec<serde_json::Value> =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_ne!(cases.len(), 0);
        for case in cases {
            let body = serde_json::to_vec(&case["value"]).unwrap();
            assert_eq!(
                decode_board_report(&body).is_ok(),
                case["valid"].as_bool().unwrap(),
                "{}",
                case["name"]
            );
        }
    }

    #[test]
    fn a_report_round_trips_and_is_capped() {
        let report = BoardReport {
            platform: "windows".into(),
            version: "0.48.22".into(),
            stage: "settings".into(),
            code: "invalid-settings".into(),
            settings_file: true,
            identity_file: false,
            receipt_file: false,
            packaged_defaults: true,
        };
        assert_eq!(decode_board_report(report.to_json().as_bytes()), Ok(report));
        assert!(decode_board_report(&vec![b' '; MAX_BOARD_REPORT_BYTES + 1]).is_err());
    }
}
