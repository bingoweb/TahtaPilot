//! Board signatures (docs/SECURITY.md §3) for the Rust board side.
//!
//! TLS is not trusted on the MEB network (ADR 0006): the board signs every
//! request with its Ed25519 identity and checks the server's signature on
//! every response. Mirrors `internal/reqsign` and `internal/identity`; the
//! shared vectors in `contracts/fixtures/signing` keep both languages equal.

mod identity;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};

pub use identity::{Identity, IdentityError, write_file_atomic};

pub const HEADER_BOARD: &str = "X-TP-Board";
pub const HEADER_TIME: &str = "X-TP-Time";
pub const HEADER_SIG: &str = "X-TP-Sig";

/// The maximum accepted clock difference between board and server.
pub const MAX_SKEW: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignatureError {
    /// The signature does not match (or a header is malformed).
    Invalid,
    /// The signature matches but its time is outside [`MAX_SKEW`].
    Skew,
}

impl std::fmt::Display for SignatureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Invalid => "invalid request signature",
            Self::Skew => "request time outside allowed skew",
        })
    }
}

impl std::error::Error for SignatureError {}

/// The exact bytes that are signed:
/// `METHOD "\n" PATH "\n" UNIX_SECONDS "\n" hex(sha256(body))`.
///
/// `method` is an HTTP token (ASCII); `path` includes the query, if any.
#[must_use]
pub fn canonical(method: &str, path: &str, unix: i64, body: &[u8]) -> Vec<u8> {
    format!(
        "{}\n{path}\n{unix}\n{}",
        method.to_ascii_uppercase(),
        tp_protocol::sha256_hex(body)
    )
    .into_bytes()
}

/// Signs a request; returns the `X-TP-Time` and `X-TP-Sig` header values.
#[must_use]
pub fn sign(
    key: &SigningKey,
    method: &str,
    path: &str,
    at: SystemTime,
    body: &[u8],
) -> (String, String) {
    let unix = unix_seconds(at);
    let sig = key.sign(&canonical(method, path, unix, body));
    (unix.to_string(), URL_SAFE_NO_PAD.encode(sig.to_bytes()))
}

/// Checks a request signature and its clock skew against `now`.
///
/// # Errors
/// [`SignatureError::Invalid`] before [`SignatureError::Skew`], as in Go.
pub fn verify(
    key: &VerifyingKey,
    method: &str,
    path: &str,
    time_header: &str,
    sig_header: &str,
    body: &[u8],
    now: SystemTime,
) -> Result<(), SignatureError> {
    let unix = verify_signature(key, method, path, time_header, sig_header, body)?;
    let skew = unix_nanos(now) - i128::from(unix) * 1_000_000_000;
    if skew.unsigned_abs() > MAX_SKEW.as_nanos() {
        return Err(SignatureError::Skew);
    }
    Ok(())
}

/// Checks a request signature without the clock; returns its Unix time.
///
/// # Errors
/// [`SignatureError::Invalid`] for a bad time header, signature encoding or signature.
pub fn verify_signature(
    key: &VerifyingKey,
    method: &str,
    path: &str,
    time_header: &str,
    sig_header: &str,
    body: &[u8],
) -> Result<i64, SignatureError> {
    let unix: i64 = time_header.parse().map_err(|_| SignatureError::Invalid)?;
    let sig = decode_signature(sig_header)?;
    key.verify_strict(&canonical(method, path, unix, body), &sig)
        .map_err(|_| SignatureError::Invalid)?;
    Ok(unix)
}

/// Checks the server's `X-TP-Server-Sig` on a board response. `headers` are
/// all values of that header: exactly one must be present (Go:
/// `LongPoll.verifySignature`).
///
/// # Errors
/// [`SignatureError::Invalid`] when the header count, encoding or signature is wrong.
#[expect(
    clippy::too_many_arguments,
    reason = "mirrors the fields Go signs, one per argument"
)]
pub fn verify_response(
    server: &VerifyingKey,
    headers: &[&str],
    method: &str,
    request_uri: &str,
    board: &str,
    request_time: &str,
    request_sig: &str,
    status: u16,
    body: &[u8],
) -> Result<(), SignatureError> {
    let [header] = headers else {
        return Err(SignatureError::Invalid);
    };
    let sig = decode_signature(header)?;
    let canon = tp_protocol::response_canonical(
        method,
        request_uri,
        board,
        request_time,
        request_sig,
        status,
        body,
    );
    server
        .verify_strict(&canon, &sig)
        .map_err(|_| SignatureError::Invalid)
}

/// The bytes the server signs in a tunnel `open` (ADR 0023): the board, the
/// stream id and the Unix second, under their own label so that such a
/// signature never stands for a response.
#[must_use]
pub fn tunnel_open_canonical(board: &str, id: &str, unix: i64) -> Vec<u8> {
    format!("tahtapilot-tunnel-open-v1\n{board}\n{id}\n{unix}").into_bytes()
}

/// The server signs a tunnel `open`; returns its Unix second and signature.
#[must_use]
pub fn sign_tunnel_open(key: &SigningKey, board: &str, id: &str, at: SystemTime) -> (i64, String) {
    let unix = unix_seconds(at);
    let sig = key.sign(&tunnel_open_canonical(board, id, unix));
    (unix, URL_SAFE_NO_PAD.encode(sig.to_bytes()))
}

/// The board checks a tunnel `open`: the server's signature and the clock.
///
/// # Errors
/// [`SignatureError::Invalid`] before [`SignatureError::Skew`], as [`verify`].
pub fn verify_tunnel_open(
    server: &VerifyingKey,
    board: &str,
    id: &str,
    unix: i64,
    sig: &str,
    now: SystemTime,
) -> Result<(), SignatureError> {
    let sig = decode_signature(sig)?;
    server
        .verify_strict(&tunnel_open_canonical(board, id, unix), &sig)
        .map_err(|_| SignatureError::Invalid)?;
    let skew = unix_nanos(now) - i128::from(unix) * 1_000_000_000;
    if skew.unsigned_abs() > MAX_SKEW.as_nanos() {
        return Err(SignatureError::Skew);
    }
    Ok(())
}

/// Decodes a 32-byte public key in canonical unpadded base64url.
///
/// # Errors
/// [`SignatureError::Invalid`] when it is not such a key.
pub fn decode_public_key(value: &str) -> Result<VerifyingKey, SignatureError> {
    let bytes = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| SignatureError::Invalid)?;
    let bytes: [u8; 32] = bytes.try_into().map_err(|_| SignatureError::Invalid)?;
    VerifyingKey::from_bytes(&bytes).map_err(|_| SignatureError::Invalid)
}

fn decode_signature(value: &str) -> Result<Signature, SignatureError> {
    let bytes = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| SignatureError::Invalid)?;
    let bytes: [u8; 64] = bytes.try_into().map_err(|_| SignatureError::Invalid)?;
    Ok(Signature::from_bytes(&bytes))
}

fn unix_nanos(at: SystemTime) -> i128 {
    match at.duration_since(UNIX_EPOCH) {
        Ok(d) => i128::try_from(d.as_nanos()).unwrap_or(i128::MAX),
        Err(e) => -i128::try_from(e.duration().as_nanos()).unwrap_or(i128::MAX),
    }
}

/// Whole Unix seconds, rounded towards negative infinity like Go's `Time.Unix`.
fn unix_seconds(at: SystemTime) -> i64 {
    i64::try_from(unix_nanos(at).div_euclid(1_000_000_000)).unwrap_or(i64::MAX)
}

#[cfg(test)]
pub(crate) fn contracts_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../contracts")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Vectors {
        board_seed: String,
        board_public_key: String,
        server_seed: String,
        server_public_key: String,
        requests: Vec<Request>,
        responses: Vec<Response>,
    }

    #[derive(Deserialize)]
    struct Request {
        name: String,
        method: String,
        path: String,
        unix: i64,
        body: String,
        canonical: String,
        time: String,
        sig: String,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Response {
        name: String,
        method: String,
        request_uri: String,
        board: String,
        request_time: String,
        request_sig: String,
        status: u16,
        body: String,
        canonical: String,
        sig: String,
    }

    fn vectors() -> Vectors {
        let data = std::fs::read(contracts_dir().join("fixtures/signing/vectors.json")).unwrap();
        let v: Vectors = serde_json::from_slice(&data).unwrap();
        assert!(!v.requests.is_empty() && !v.responses.is_empty());
        v
    }

    fn key(seed_hex: &str, public: &str) -> SigningKey {
        let seed: Vec<u8> = (0..seed_hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&seed_hex[i..i + 2], 16).unwrap())
            .collect();
        let key = SigningKey::from_bytes(&seed.try_into().unwrap());
        assert_eq!(
            URL_SAFE_NO_PAD.encode(key.verifying_key().to_bytes()),
            public
        );
        assert_eq!(decode_public_key(public).unwrap(), key.verifying_key());
        key
    }

    fn at(unix: i64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(unix.try_into().unwrap())
    }

    #[test]
    fn request_vectors_from_go() {
        let v = vectors();
        let board = key(&v.board_seed, &v.board_public_key);
        for r in &v.requests {
            assert_eq!(
                canonical(&r.method, &r.path, r.unix, r.body.as_bytes()),
                r.canonical.as_bytes(),
                "{}",
                r.name
            );
            let (time, sig) = sign(&board, &r.method, &r.path, at(r.unix), r.body.as_bytes());
            assert_eq!(
                (time.as_str(), sig.as_str()),
                (r.time.as_str(), r.sig.as_str()),
                "{}",
                r.name
            );
            verify(
                &board.verifying_key(),
                &r.method,
                &r.path,
                &r.time,
                &r.sig,
                r.body.as_bytes(),
                at(r.unix),
            )
            .unwrap();
        }
    }

    #[test]
    fn response_vectors_from_go() {
        let v = vectors();
        let server = key(&v.server_seed, &v.server_public_key).verifying_key();
        for r in &v.responses {
            let canon = tp_protocol::response_canonical(
                &r.method,
                &r.request_uri,
                &r.board,
                &r.request_time,
                &r.request_sig,
                r.status,
                r.body.as_bytes(),
            );
            assert_eq!(canon, r.canonical.as_bytes(), "{}", r.name);
            let check = |headers: &[&str], status: u16, body: &str| {
                verify_response(
                    &server,
                    headers,
                    &r.method,
                    &r.request_uri,
                    &r.board,
                    &r.request_time,
                    &r.request_sig,
                    status,
                    body.as_bytes(),
                )
            };
            assert_eq!(check(&[&r.sig], r.status, &r.body), Ok(()), "{}", r.name);
            assert_eq!(check(&[], r.status, &r.body), Err(SignatureError::Invalid));
            assert_eq!(
                check(&[&r.sig, &r.sig], r.status, &r.body),
                Err(SignatureError::Invalid)
            );
            assert_eq!(
                check(&[&r.sig], r.status + 1, &r.body),
                Err(SignatureError::Invalid)
            );
            assert_eq!(
                check(&[&r.sig], r.status, "x"),
                Err(SignatureError::Invalid)
            );
        }
    }

    /// The cases of Go's `TestSignVerify`.
    #[test]
    fn verify_matches_go_cases() {
        let v = vectors();
        let board = key(&v.board_seed, &v.board_public_key);
        let public = board.verifying_key();
        let now = at(1_792_227_600);
        let body = br#"{"items":[]}"#;
        let (time, sig) = sign(&board, "post", "/v1/board/events", now, body);
        let check = |method: &str, path: &str, body: &[u8], now: SystemTime| {
            verify(&public, method, path, &time, &sig, body, now)
        };
        let later = |s: u64| now + Duration::from_secs(s);
        let earlier = |s: u64| now - Duration::from_secs(s);
        assert_eq!(check("POST", "/v1/board/events", body, now), Ok(()));
        assert_eq!(check("POST", "/v1/board/events", body, later(170)), Ok(()));
        assert_eq!(check("POST", "/v1/board/events", body, later(180)), Ok(()));
        assert_eq!(
            check("POST", "/v1/board/events", body, later(181)),
            Err(SignatureError::Skew)
        );
        assert_eq!(
            check("POST", "/v1/board/events", body, earlier(181)),
            Err(SignatureError::Skew)
        );
        assert_eq!(
            check("POST", "/v1/board/events", body, later(300)),
            Err(SignatureError::Skew)
        );
        assert_eq!(
            check("POST", "/v1/board/events", br#"{"items":[1]}"#, later(300)),
            Err(SignatureError::Invalid)
        );
        assert_eq!(
            check("POST", "/v1/board/events", br#"{"items":[1]}"#, now),
            Err(SignatureError::Invalid)
        );
        assert_eq!(
            check("POST", "/v1/board/poll", body, now),
            Err(SignatureError::Invalid)
        );
        assert_eq!(
            check("GET", "/v1/board/events", body, now),
            Err(SignatureError::Invalid)
        );
        assert_eq!(
            verify(&public, "POST", "/v1/board/events", "x", &sig, body, now),
            Err(SignatureError::Invalid)
        );
        assert_eq!(
            verify(
                &public,
                "POST",
                "/v1/board/events",
                &time,
                "AAAA",
                body,
                now
            ),
            Err(SignatureError::Invalid)
        );
        // Sub-second precision: 180.5 s late is outside the window, as in Go.
        assert_eq!(
            check(
                "POST",
                "/v1/board/events",
                body,
                later(180) + Duration::from_millis(500)
            ),
            Err(SignatureError::Skew)
        );
    }

    /// `verify_strict` refuses a small-order key: with the identity point as
    /// key, R = identity and s = 0 satisfy the plain (cofactorless) equation.
    #[test]
    fn small_order_keys_never_verify() {
        use ed25519_dalek::Verifier as _;
        let mut identity = [0u8; 32];
        identity[0] = 1;
        let weak = VerifyingKey::from_bytes(&identity).unwrap();
        let mut forged = [0u8; 64];
        forged[0] = 1;
        let forged = URL_SAFE_NO_PAD.encode(forged);
        let body = b"{}";
        let canon = canonical("POST", "/v1/board/events", 1, body);
        assert!(
            weak.verify(
                &canon,
                &Signature::from_bytes(
                    &URL_SAFE_NO_PAD.decode(&forged).unwrap().try_into().unwrap()
                )
            )
            .is_ok(),
            "the forgery works against plain verification"
        );
        assert_eq!(
            verify_signature(&weak, "POST", "/v1/board/events", "1", &forged, body),
            Err(SignatureError::Invalid)
        );
        assert_eq!(
            verify_response(&weak, &[&forged], "GET", "/", "b", "1", "s", 200, body),
            Err(SignatureError::Invalid)
        );
    }

    #[test]
    fn public_keys_must_be_canonical_unpadded_base64url() {
        let v = vectors();
        assert!(decode_public_key(&v.board_public_key).is_ok());
        for bad in [
            format!("{}=", v.board_public_key),
            v.board_public_key.replace('_', "/"),
            v.board_public_key[..42].to_owned(),
            format!("{}h", &v.board_public_key[..42]),
        ] {
            assert_eq!(
                decode_public_key(&bad),
                Err(SignatureError::Invalid),
                "{bad}"
            );
        }
    }

    #[test]
    fn unix_seconds_floor_like_go() {
        assert_eq!(unix_seconds(UNIX_EPOCH + Duration::from_millis(1_500)), 1);
        assert_eq!(unix_seconds(UNIX_EPOCH - Duration::from_millis(500)), -1);
    }

    #[test]
    fn tunnel_open_is_bound_to_board_id_and_time() {
        let server = SigningKey::from_bytes(&[9; 32]);
        let public = server.verifying_key();
        let now = UNIX_EPOCH + Duration::from_hours(500_000);
        let (unix, sig) = sign_tunnel_open(&server, "ab", "01", now);
        assert_eq!(
            verify_tunnel_open(&public, "ab", "01", unix, &sig, now),
            Ok(())
        );
        for (board, id, at) in [
            ("ac", "01", unix),
            ("ab", "02", unix),
            ("ab", "01", unix + 1),
        ] {
            assert_eq!(
                verify_tunnel_open(&public, board, id, at, &sig, now),
                Err(SignatureError::Invalid)
            );
        }
        let late = now + MAX_SKEW + Duration::from_secs(1);
        assert_eq!(
            verify_tunnel_open(&public, "ab", "01", unix, &sig, late),
            Err(SignatureError::Skew)
        );
        let other = SigningKey::from_bytes(&[8; 32]).verifying_key();
        assert_eq!(
            verify_tunnel_open(&other, "ab", "01", unix, &sig, now),
            Err(SignatureError::Invalid)
        );
    }
}
