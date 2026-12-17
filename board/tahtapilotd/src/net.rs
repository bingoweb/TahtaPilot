//! The HTTP client every server request uses: rustls (aws-lc-rs with
//! post-quantum key exchange on Pardus), the system's roots, no redirects (a
//! credential-bearing request never leaves the configured origin).

use std::time::Duration;

use reqwest::redirect::Policy;
use reqwest::{Client, Response};

/// A server that does not take the connection in this time is not there.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Builds a client whose every request ends after `timeout`.
///
/// # Panics
/// When the TLS stack cannot start, which is a build defect, not a runtime
/// condition.
#[must_use]
pub fn client(timeout: Duration) -> Client {
    builder()
        .timeout(timeout)
        .build()
        .expect("TLS client configuration is static")
}

/// A client for material downloads: no total limit (a 200 MiB file on a slow
/// school line takes long), but connecting and every read must progress.
///
/// # Panics
/// As [`client`].
#[must_use]
pub fn download_client() -> Client {
    builder()
        .read_timeout(Duration::from_secs(30))
        .build()
        .expect("TLS client configuration is static")
}

/// A client for WebSocket upgrades: no total limit (the connection lives on
/// after the answer), only the connection setup is bounded.
///
/// # Panics
/// As [`client`].
#[must_use]
pub fn upgrade_client() -> Client {
    builder()
        .build()
        .expect("TLS client configuration is static")
}

fn builder() -> reqwest::ClientBuilder {
    #[cfg(not(target_os = "linux"))]
    {
        static PROVIDER: std::sync::Once = std::sync::Once::new();
        PROVIDER.call_once(|| {
            // Development only (see Cargo.toml); Pardus uses aws-lc-rs.
            #[expect(
                deprecated,
                reason = "ring lacks post-quantum key exchange; dev builds only"
            )]
            let provider = rustls::crypto::ring::default_provider();
            let _ = provider.install_default();
        });
    }
    Client::builder()
        .redirect(Policy::none())
        .connect_timeout(CONNECT_TIMEOUT)
}

/// The error with its whole cause chain (DNS, TLS, timeout), without URLs.
#[must_use]
pub fn describe(err: &reqwest::Error) -> String {
    let mut out = if err.is_timeout() {
        "timeout".to_owned()
    } else if err.is_connect() {
        "connect".to_owned()
    } else {
        "request".to_owned()
    };
    let mut source = std::error::Error::source(err);
    while let Some(cause) = source {
        out.push_str(": ");
        out.push_str(&cause.to_string());
        source = cause.source();
    }
    out
}

/// Why a body could not be read.
#[derive(Debug)]
pub enum BodyError {
    TooLarge,
    Read,
}

/// Reads at most `limit` bytes of a response body.
///
/// # Errors
/// [`BodyError::TooLarge`] past `limit`, [`BodyError::Read`] on a transfer error.
pub async fn read_limited(response: &mut Response, limit: usize) -> Result<Vec<u8>, BodyError> {
    let mut out = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| BodyError::Read)? {
        if out.len() + chunk.len() > limit {
            return Err(BodyError::TooLarge);
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// A one-file HTTP/1.1 test server: each connection serves one request with
/// the handler's answer (enough for reqwest with `Connection: close`).
#[cfg(test)]
pub mod testserver {
    use std::fmt::Write as _;
    use std::sync::{Arc, Mutex};

    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::TcpListener;

    #[derive(Debug, Clone)]
    pub struct Request {
        pub method: String,
        pub uri: String,
        pub headers: Vec<(String, String)>,
        pub body: Vec<u8>,
    }

    impl Request {
        pub fn header(&self, name: &str) -> Option<&str> {
            self.headers
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.as_str())
        }
    }

    pub struct Reply {
        pub status: u16,
        pub headers: Vec<(String, String)>,
        pub body: Vec<u8>,
    }

    impl Reply {
        pub fn json(status: u16, body: &str) -> Self {
            Self {
                status,
                headers: vec![("Content-Type".into(), "application/json".into())],
                body: body.as_bytes().to_vec(),
            }
        }
    }

    pub type Handler = Arc<dyn Fn(&Request) -> Reply + Send + Sync>;

    /// Starts the server; returns its origin and the requests it saw.
    pub async fn start(handler: Handler) -> (String, Arc<Mutex<Vec<Request>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    return;
                };
                let handler = handler.clone();
                let log = log.clone();
                tokio::spawn(async move {
                    let Some(request) = read_request(&mut socket).await else {
                        return;
                    };
                    let reply = handler(&request);
                    log.lock().unwrap().push(request);
                    let mut head = format!(
                        "HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n",
                        reply.status,
                        reply.body.len()
                    );
                    for (n, v) in &reply.headers {
                        let _ = write!(head, "{n}: {v}\r\n");
                    }
                    head.push_str("\r\n");
                    let _ = socket.write_all(head.as_bytes()).await;
                    let _ = socket.write_all(&reply.body).await;
                    let _ = socket.shutdown().await;
                });
            }
        });
        (origin, seen)
    }

    /// A server for the test identities (board key `[4; 32]`, server key
    /// `[9; 32]`): `/healthz` is healthy, every other request gets the
    /// handler's status and body, signed when it says so.
    pub async fn signing(
        handler: impl Fn(&Request) -> (u16, String, bool) + Send + Sync + 'static,
    ) -> (String, Arc<Mutex<Vec<Request>>>) {
        use base64::Engine as _;
        use ed25519_dalek::{Signer as _, SigningKey};
        let board = SigningKey::from_bytes(&[4; 32]).verifying_key();
        let board_id = tp_protocol::sha256_hex(board.as_bytes());
        start(Arc::new(move |r: &Request| {
            if r.uri == "/healthz" {
                return Reply::json(200, r#"{"ok":true,"product":"tahtapilot"}"#);
            }
            let (status, body, sign) = handler(r);
            let mut reply = Reply::json(status, &body);
            if sign {
                let canon = tp_protocol::response_canonical(
                    &r.method,
                    &r.uri,
                    &board_id,
                    r.header(tp_signing::HEADER_TIME).unwrap_or(""),
                    r.header(tp_signing::HEADER_SIG).unwrap_or(""),
                    status,
                    body.as_bytes(),
                );
                let sig = SigningKey::from_bytes(&[9; 32]).sign(&canon).to_bytes();
                reply.headers.push((
                    tp_protocol::HEADER_SERVER_SIG.into(),
                    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sig),
                ));
            }
            reply
        }))
        .await
    }

    async fn read_request(socket: &mut tokio::net::TcpStream) -> Option<Request> {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        let end = loop {
            let n = socket.read(&mut chunk).await.ok()?;
            if n == 0 {
                return None;
            }
            buf.extend_from_slice(&chunk[..n]);
            if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break i;
            }
        };
        let head = String::from_utf8(buf[..end].to_vec()).ok()?;
        let mut lines = head.split("\r\n");
        let mut first = lines.next()?.split(' ');
        let method = first.next()?.to_owned();
        let uri = first.next()?.to_owned();
        let headers: Vec<(String, String)> = lines
            .filter_map(|l| l.split_once(':'))
            .map(|(n, v)| (n.trim().to_owned(), v.trim().to_owned()))
            .collect();
        let length: usize = headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case("content-length"))
            .and_then(|(_, v)| v.parse().ok())
            .unwrap_or(0);
        let mut body = buf[end + 4..].to_vec();
        while body.len() < length {
            let n = socket.read(&mut chunk).await.ok()?;
            if n == 0 {
                return None;
            }
            body.extend_from_slice(&chunk[..n]);
        }
        Some(Request {
            method,
            uri,
            headers,
            body,
        })
    }
}
