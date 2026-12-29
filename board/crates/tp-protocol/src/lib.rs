//! `TahtaPilot`'s wire types for the board and the server.
//!
//! `contracts/` is the source of truth; this crate and the phone's
//! `packages/protocol` are held to the same conformance suite
//! (`contracts/fixtures`). Never loosen a check to make a fixture pass.

pub mod agent;
mod board;
mod enrollment;
mod envelope;
pub mod release;
mod report;
pub mod servers;
pub mod v2;

pub use board::{
    HEADER_SERVER_SIG, MAX_CURSOR, MAX_EVENT_ENVELOPES, MAX_EVENTS_BODY, MAX_POLL_BODY,
    MAX_POLL_ENVELOPES, response_canonical,
};
pub use enrollment::{
    EnrollmentRequest, EnrollmentResponse, MAX_ENROLLMENT_BYTES, decode_enrollment_request,
    decode_enrollment_response,
};
pub use envelope::{
    Envelope, ErrorCode, Invalid, Kind, MAX_ENVELOPE_BYTES, PatchOp, VERSION, decode,
};
pub use report::{
    BOARD_REPORT_CODES, BOARD_REPORT_PLATFORMS, BOARD_REPORT_STAGES, BoardReport,
    MAX_BOARD_REPORT_BYTES, decode_board_report, validate_board_report,
};

/// An error and everything that led to it, in one line.
#[must_use]
pub fn with_causes(error: &dyn std::error::Error) -> String {
    let causes = std::iter::successors(Some(error), |e| e.source());
    causes
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(": ")
}

/// Lowercase hex of `bytes`.
#[must_use]
pub fn hex_lower(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(char::from(DIGITS[usize::from(b >> 4)]));
        out.push(char::from(DIGITS[usize::from(b & 0x0f)]));
    }
    out
}

/// Lowercase hex of SHA-256(`data`).
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex_lower(&Sha256::digest(data))
}

#[cfg(test)]
pub(crate) fn contracts_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../contracts")
}

/// The `.json` files of `contracts/fixtures/<dir>`, sorted by name.
#[cfg(test)]
pub(crate) fn fixture_files(dir: &str) -> Vec<(String, Vec<u8>)> {
    let dir = contracts_dir().join("fixtures").join(dir);
    let mut out: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read(&p).unwrap(),
            )
        })
        .collect();
    out.sort();
    assert!(!out.is_empty(), "no fixtures in {}", dir.display());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_and_sha256_are_lowercase() {
        assert_eq!(hex_lower(&[0x00, 0x0f, 0xa0, 0xff]), "000fa0ff");
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn an_error_is_told_with_its_causes() {
        #[derive(Debug)]
        struct Outer(std::io::Error);
        impl std::fmt::Display for Outer {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("request")
            }
        }
        impl std::error::Error for Outer {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                Some(&self.0)
            }
        }
        let error = Outer(std::io::Error::other("no route"));
        assert_eq!(with_causes(&error), "request: no route");
    }
}
