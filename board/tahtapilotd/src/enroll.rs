//! Enrolment (Go: `board.Enroll`). The identity is written before the server
//! is contacted, and only a durable server receipt counts as success. The
//! files (`identity.json`, `server_key.json`) are the Go service's, so a board
//! keeps its enrolment when the Rust service replaces it.

use std::path::Path;
use std::time::SystemTime;

use reqwest::StatusCode;
use sha2::{Digest as _, Sha256};
use tp_protocol::{
    EnrollmentRequest, EnrollmentResponse, MAX_ENROLLMENT_BYTES, decode_enrollment_request,
    decode_enrollment_response,
};
use tp_signing::{Identity, IdentityError, write_file_atomic};

use crate::config::{Config, endpoint_url};
use crate::endpoints::Endpoints;
use crate::net;

pub const IDENTITY_FILE: &str = "identity.json";
pub const RECEIPT_FILE: &str = "server_key.json";

#[derive(Debug)]
pub enum EnrollError {
    /// Needs a repair or a new configuration; retrying cannot help.
    Config(String),
    /// The server refused the activation code (401 or 403).
    Rejected(u16),
    /// Network, server or disk trouble that may pass.
    Retry(String),
}

impl std::fmt::Display for EnrollError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Config(e) => write!(f, "invalid board enrollment configuration: {e}"),
            Self::Rejected(s) => write!(f, "activation configuration rejected (HTTP {s})"),
            Self::Retry(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for EnrollError {}

/// An enrolled board: its identity and the server's receipt.
pub struct Enrolled {
    pub identity: Identity,
    pub receipt: EnrollmentResponse,
}

/// Never prints the key.
impl std::fmt::Debug for Enrolled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Enrolled")
            .field("receipt", &self.receipt)
            .finish_non_exhaustive()
    }
}

/// Resumes a finished enrolment, or enrols now.
///
/// # Errors
/// See [`EnrollError`].
pub async fn enroll(cfg: &Config, endpoints: &Endpoints) -> Result<Enrolled, EnrollError> {
    if cfg.board_name.trim().is_empty() || cfg.board_name.chars().count() > 128 {
        return Err(EnrollError::Config("invalid board name".into()));
    }
    let receipt_path = cfg.state_dir.join(RECEIPT_FILE);
    let identity_path = cfg.state_dir.join(IDENTITY_FILE);
    match read_receipt(&receipt_path) {
        Ok(stored) => {
            let identity = Identity::load(&identity_path)
                .map_err(|e| EnrollError::Config(format!("load enrolled board identity: {e}")))?;
            check_receipt(&stored, &identity, cfg).map_err(EnrollError::Config)?;
            return Ok(Enrolled {
                identity,
                receipt: stored,
            });
        }
        Err(ReceiptError::Missing) => {}
        Err(ReceiptError::Io(e)) => return Err(EnrollError::Retry(format!("server receipt: {e}"))),
        Err(ReceiptError::Bad(e)) => return Err(EnrollError::Config(e)),
    }
    let (identity, _) =
        Identity::load_or_create(&identity_path, SystemTime::now()).map_err(local_error)?;
    let body = EnrollmentRequest {
        activation_code: cfg.activation_code.clone(),
        public_key: identity.public_key_base64(),
        name: cfg.board_name.clone(),
    }
    .to_json();
    decode_enrollment_request(body.as_bytes())
        .map_err(|_| EnrollError::Config("activation code or name out of range".into()))?;
    // Probe again on every attempt: the endpoint chosen before may be gone.
    let origin = endpoints
        .select()
        .await
        .map_err(|e| EnrollError::Retry(e.to_string()))?;
    let mut response = endpoints
        .client()
        .post(endpoint_url(&origin, "/v1/board/enroll"))
        .header("Content-Type", "application/json")
        .body(body)
        .send()
        .await
        .map_err(|e| EnrollError::Retry(format!("enrollment request: {}", net::describe(&e))))?;
    let status = response.status();
    if status != StatusCode::OK {
        // No body in the message: an upstream may echo the activation code.
        if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
            return Err(EnrollError::Rejected(status.as_u16()));
        }
        return Err(EnrollError::Retry(format!(
            "enrollment HTTP status {}",
            status.as_u16()
        )));
    }
    let json = response
        .headers()
        .get("Content-Type")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|m| m.trim().eq_ignore_ascii_case("application/json"));
    if !json {
        return Err(EnrollError::Retry("enrollment response is not JSON".into()));
    }
    let data = net::read_limited(&mut response, MAX_ENROLLMENT_BYTES + 1)
        .await
        .map_err(|_| EnrollError::Retry("read enrollment response".into()))?;
    let reply = decode_enrollment_response(&data)
        .map_err(|e| EnrollError::Retry(format!("invalid enrollment response: {e}")))?;
    check_receipt(&reply, &identity, cfg).map_err(EnrollError::Retry)?;
    write_file_atomic(&receipt_path, receipt_json(&reply).as_bytes(), 0o600)
        .map_err(|e| EnrollError::Retry(format!("persist server receipt: {e}")))?;
    Ok(Enrolled {
        identity,
        receipt: reply,
    })
}

/// Go's `json.Marshal(protocol.EnrollmentResponse)`.
fn receipt_json(r: &EnrollmentResponse) -> String {
    serde_json::json!({"boardId": r.board_id, "serverPublicKey": r.server_public_key}).to_string()
}

/// Disk trouble can pass; a malformed identity needs a repair.
fn local_error(e: IdentityError) -> EnrollError {
    match e {
        IdentityError::Io(e) => EnrollError::Retry(format!("board identity: {e}")),
        other => EnrollError::Config(other.to_string()),
    }
}

/// The receipt must name the packaged server key and this board.
fn check_receipt(r: &EnrollmentResponse, identity: &Identity, cfg: &Config) -> Result<(), String> {
    if r.server_public_key != cfg.server_key_text {
        return Err("server public key does not match packaged key".into());
    }
    if r.board_id != board_id(identity) {
        return Err("enrollment belongs to another board identity".into());
    }
    Ok(())
}

/// The board id: hex of sha256(public key).
#[must_use]
pub fn board_id(identity: &Identity) -> String {
    tp_protocol::hex_lower(&Sha256::digest(identity.public().to_bytes()))
}

enum ReceiptError {
    Missing,
    Io(std::io::Error),
    Bad(String),
}

/// Opens the receipt once, without following a link, and checks that handle.
fn read_receipt(path: &Path) -> Result<EnrollmentResponse, ReceiptError> {
    use std::io::Read as _;
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.custom_flags(libc_nofollow());
    }
    let file = match options.open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(ReceiptError::Missing),
        Err(e) if is_link_refusal(&e) => {
            return Err(ReceiptError::Bad(
                "server receipt must be a regular file".into(),
            ));
        }
        Err(e) => return Err(ReceiptError::Io(e)),
    };
    // Windows follows links on open; the link check there is best effort.
    #[cfg(not(unix))]
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(ReceiptError::Bad(
            "server receipt must be a regular file".into(),
        ));
    }
    let meta = file.metadata().map_err(ReceiptError::Io)?;
    if !meta.file_type().is_file() {
        return Err(ReceiptError::Bad(
            "server receipt must be a regular file".into(),
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        if meta.permissions().mode() & 0o777 != 0o600 {
            return Err(ReceiptError::Bad(
                "server receipt permissions must be 0600".into(),
            ));
        }
    }
    let mut data = Vec::new();
    file.take(MAX_ENROLLMENT_BYTES as u64 + 1)
        .read_to_end(&mut data)
        .map_err(ReceiptError::Io)?;
    if data.len() > MAX_ENROLLMENT_BYTES {
        return Err(ReceiptError::Bad(
            "invalid server receipt: too large".into(),
        ));
    }
    decode_enrollment_response(&data)
        .map_err(|e| ReceiptError::Bad(format!("invalid server receipt: {e}")))
}

/// `O_NOFOLLOW`: the same value on Linux x86-64 and arm64.
#[cfg(unix)]
const fn libc_nofollow() -> i32 {
    if cfg!(target_os = "linux") {
        0o400_000
    } else {
        0x100
    }
}

/// `open` with `O_NOFOLLOW` on a link fails with ELOOP.
fn is_link_refusal(e: &std::io::Error) -> bool {
    cfg!(unix) && e.raw_os_error() == Some(if cfg!(target_os = "linux") { 40 } else { 62 })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use base64::Engine as _;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use ed25519_dalek::SigningKey;

    use super::*;
    use crate::config::parse_server_urls;
    use crate::net::testserver::{Reply, start};

    const HEALTH: &str = r#"{"ok":true,"product":"tahtapilot"}"#;

    fn server_key() -> String {
        URL_SAFE_NO_PAD.encode(SigningKey::from_bytes(&[9; 32]).verifying_key().to_bytes())
    }

    fn config(dir: &Path, origin: &str) -> Config {
        let key = server_key();
        Config {
            server_urls: parse_server_urls(origin).unwrap(),
            state_dir: dir.to_owned(),
            ipc_socket: dir.join("s.sock"),
            activation_code: "kod".into(),
            server_key: crate::config::parse_server_key(&key).unwrap(),
            server_key_text: key,
            board_name: "Sınıf 3-A".into(),
            dev: false,
            ssh: "127.0.0.1:22".parse().unwrap(),
        }
    }

    /// A server that enrols whatever key it receives; `status` for enroll.
    async fn enrolling_server(
        status: u16,
        key: String,
    ) -> (
        String,
        Arc<std::sync::Mutex<Vec<crate::net::testserver::Request>>>,
    ) {
        start(Arc::new(move |r| {
            if r.uri == "/healthz" {
                return Reply::json(200, HEALTH);
            }
            if status != 200 {
                return Reply::json(status, r#"{"error":"x"}"#);
            }
            let req = decode_enrollment_request(&r.body).unwrap();
            let public = URL_SAFE_NO_PAD.decode(req.public_key).unwrap();
            let id = tp_protocol::sha256_hex(&public);
            Reply::json(
                200,
                &format!(r#"{{"boardId":"{id}","serverPublicKey":"{key}"}}"#),
            )
        }))
        .await
    }

    #[tokio::test]
    async fn enrols_once_then_resumes_offline() {
        let dir = tempfile::tempdir().unwrap();
        let (origin, seen) = enrolling_server(200, server_key()).await;
        let cfg = config(dir.path(), &origin);
        let endpoints = Endpoints::new(cfg.server_urls.clone());
        let first = enroll(&cfg, &endpoints).await.unwrap();
        assert_eq!(first.receipt.board_id, board_id(&first.identity));
        let sent = seen
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.method == "POST")
            .unwrap()
            .clone();
        assert_eq!(sent.uri, "/v1/board/enroll");
        let req = decode_enrollment_request(&sent.body).unwrap();
        assert_eq!(
            (req.activation_code.as_str(), req.name.as_str()),
            ("kod", "Sınıf 3-A")
        );
        let stored = std::fs::read_to_string(dir.path().join(RECEIPT_FILE)).unwrap();
        assert_eq!(
            stored,
            format!(
                "{{\"boardId\":\"{}\",\"serverPublicKey\":\"{}\"}}",
                first.receipt.board_id,
                server_key()
            ),
            "the bytes Go's json.Marshal writes"
        );

        let offline = config(dir.path(), "http://127.0.0.1:9");
        let again = enroll(&offline, &Endpoints::new(offline.server_urls.clone()))
            .await
            .unwrap();
        assert_eq!(again.receipt, first.receipt);
    }

    #[tokio::test]
    async fn refusals_and_wrong_keys() {
        let dir = tempfile::tempdir().unwrap();
        let (origin, _) = enrolling_server(403, server_key()).await;
        let cfg = config(dir.path(), &origin);
        let err = enroll(&cfg, &Endpoints::new(cfg.server_urls.clone()))
            .await
            .unwrap_err();
        assert!(matches!(err, EnrollError::Rejected(403)), "{err}");
        assert!(
            dir.path().join(IDENTITY_FILE).exists(),
            "the identity is kept for the retry"
        );

        let (origin, _) = enrolling_server(500, server_key()).await;
        let cfg = config(dir.path(), &origin);
        let err = enroll(&cfg, &Endpoints::new(cfg.server_urls.clone()))
            .await
            .unwrap_err();
        assert!(matches!(err, EnrollError::Retry(_)), "{err}");

        let other =
            URL_SAFE_NO_PAD.encode(SigningKey::from_bytes(&[3; 32]).verifying_key().to_bytes());
        let (origin, _) = enrolling_server(200, other).await;
        let cfg = config(dir.path(), &origin);
        let err = enroll(&cfg, &Endpoints::new(cfg.server_urls.clone()))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("packaged key"), "{err}");
        assert!(!dir.path().join(RECEIPT_FILE).exists());
    }

    #[test]
    fn a_stored_receipt_must_be_small_and_private() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(RECEIPT_FILE);
        assert!(matches!(read_receipt(&path), Err(ReceiptError::Missing)));
        write_file_atomic(&path, &vec![b' '; MAX_ENROLLMENT_BYTES + 1], 0o600).unwrap();
        assert!(matches!(read_receipt(&path), Err(ReceiptError::Bad(_))));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let good = format!(
                "{{\"boardId\":\"{}\",\"serverPublicKey\":\"{}\"}}",
                "a".repeat(64),
                server_key()
            );
            write_file_atomic(&path, good.as_bytes(), 0o600).unwrap();
            assert!(read_receipt(&path).is_ok());
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            assert!(matches!(read_receipt(&path), Err(ReceiptError::Bad(_))));
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
            let link = dir.path().join("link.json");
            std::os::unix::fs::symlink(&path, &link).unwrap();
            assert!(matches!(read_receipt(&link), Err(ReceiptError::Bad(_))));
        }
    }

    #[tokio::test]
    async fn a_stored_receipt_for_another_board_needs_repair() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path(), "http://127.0.0.1:9");
        Identity::load_or_create(&dir.path().join(IDENTITY_FILE), SystemTime::now()).unwrap();
        let foreign = EnrollmentResponse {
            board_id: "a".repeat(64),
            server_public_key: server_key(),
        };
        write_file_atomic(
            &dir.path().join(RECEIPT_FILE),
            receipt_json(&foreign).as_bytes(),
            0o600,
        )
        .unwrap();
        let err = enroll(&cfg, &Endpoints::new(cfg.server_urls.clone()))
            .await
            .unwrap_err();
        assert!(
            matches!(err, EnrollError::Config(ref e) if e.contains("another board")),
            "{err}"
        );
    }

    #[tokio::test]
    async fn bad_names_stop_before_the_network() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = config(dir.path(), "http://127.0.0.1:9");
        cfg.board_name = "   ".into();
        let err = enroll(&cfg, &Endpoints::new(cfg.server_urls.clone()))
            .await
            .unwrap_err();
        assert!(matches!(err, EnrollError::Config(_)));
        cfg.board_name = "ş".repeat(129);
        assert!(matches!(
            enroll(&cfg, &Endpoints::new(cfg.server_urls.clone())).await,
            Err(EnrollError::Config(_))
        ));
    }
}
