//! HTTP messages between the board service and the server (Go:
//! `internal/protocol/board.go`). They wrap envelopes; they are not envelopes.

use crate::sha256_hex;

pub const HEADER_SERVER_SIG: &str = "X-TP-Server-Sig";
pub const MAX_POLL_ENVELOPES: usize = 64;
pub const MAX_EVENT_ENVELOPES: usize = 32;
pub const MAX_EVENTS_BODY: usize = 64 * 1024;
pub const MAX_POLL_BODY: usize = 1 << 20;
pub const MAX_CURSOR: i64 = (1 << 53) - 1;

/// The byte string the server signs for a board response. It binds the
/// response to the exact signed request: method, path with query, board,
/// request time and the board's request signature (which covers its body).
///
/// `method` is an HTTP token (ASCII), upper-cased like Go's `strings.ToUpper`.
#[must_use]
pub fn response_canonical(
    method: &str,
    request_uri: &str,
    board: &str,
    request_time: &str,
    request_sig: &str,
    status: u16,
    body: &[u8],
) -> Vec<u8> {
    format!(
        "tahtapilot-response-v1\n{}\n{request_uri}\n{board}\n{request_time}\n{request_sig}\n{status}\n{}",
        method.to_ascii_uppercase(),
        sha256_hex(body)
    )
    .into_bytes()
}
