//! Service configuration from the environment (Go: `config.LoadBoard`).
//! The systemd unit and `/etc/tahtapilot/board.env` set the same variables
//! for the Go and the Rust service.

use std::net::IpAddr;
use std::path::PathBuf;

use ed25519_dalek::VerifyingKey;
use reqwest::Url;

#[derive(Debug, Clone)]
pub struct Config {
    /// `TP_SERVER_URLS`, priority order (ADR 0006).
    pub server_urls: Vec<Url>,
    /// `TP_STATE_DIR`, else systemd's `STATE_DIRECTORY`.
    pub state_dir: PathBuf,
    #[expect(dead_code, reason = "the agent socket arrives in Step 5.4b")]
    /// `TP_IPC_SOCKET`: the desktop agent connects here.
    pub ipc_socket: PathBuf,
    /// `TP_ACTIVATION_CODE`.
    pub activation_code: String,
    /// `TP_SERVER_PUBKEY`: the packaged trust anchor (ADR 0007).
    pub server_key: VerifyingKey,
    /// The same key as configured, canonical base64url.
    pub server_key_text: String,
    /// `TP_BOARD_NAME`.
    pub board_name: String,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the agent peer check arrives in Step 5.4b")
    )]
    /// `TP_DEV=1`: relaxed IPC peer policy, local development only.
    pub dev: bool,
}

impl Config {
    /// Reads the configuration; `get` returns a variable's value.
    ///
    /// # Errors
    /// A message naming the variable that is wrong.
    pub fn load(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let value_or = |key: &str, default: &str| {
            get(key)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| default.to_owned())
        };
        let server_urls = parse_server_urls(&value_or("TP_SERVER_URLS", "http://127.0.0.1:8080"))?;
        let server_key_text = get("TP_SERVER_PUBKEY").unwrap_or_default();
        let server_key = parse_server_key(&server_key_text)?;
        let state_dir = value_or(
            "TP_STATE_DIR",
            &value_or(
                "STATE_DIRECTORY",
                &PathBuf::from("var").join("board").to_string_lossy(),
            ),
        );
        let default_socket = if cfg!(target_os = "linux") {
            "/run/tahtapilot/sahne.sock".to_owned()
        } else {
            PathBuf::from("var")
                .join("sahne.sock")
                .to_string_lossy()
                .into_owned()
        };
        Ok(Self {
            server_urls,
            state_dir: state_dir.into(),
            ipc_socket: value_or("TP_IPC_SOCKET", &default_socket).into(),
            activation_code: value_or("TP_ACTIVATION_CODE", "open"),
            server_key,
            server_key_text,
            board_name: value_or("TP_BOARD_NAME", "Akıllı Tahta"),
            dev: get("TP_DEV").as_deref() == Some("1"),
        })
    }
}

/// The packaged Ed25519 key: canonical unpadded base64url of 32 bytes. There
/// is no default and no trust on first use, in development too.
///
/// # Errors
/// When the value is not such a key.
pub fn parse_server_key(value: &str) -> Result<VerifyingKey, String> {
    tp_signing::decode_public_key(value).map_err(|_| {
        "TP_SERVER_PUBKEY must be a canonical base64url 32-byte Ed25519 public key".to_owned()
    })
}

/// A comma-separated, priority-ordered endpoint list: https only, plain http
/// only for loopback hosts in development; no path, query or credentials.
///
/// # Errors
/// A message naming the bad entry.
pub fn parse_server_urls(raw: &str) -> Result<Vec<Url>, String> {
    let mut out = Vec::new();
    for part in raw.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let trimmed = part.trim_end_matches('/');
        let url = Url::parse(trimmed)
            .ok()
            .filter(|u| u.host_str().is_some_and(|h| !h.is_empty()))
            .ok_or_else(|| format!("TP_SERVER_URLS: invalid url {part:?}"))?;
        if url.path() != "/"
            || url.query().is_some()
            || url.fragment().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(format!(
                "TP_SERVER_URLS: {part:?} must not contain a path or query"
            ));
        }
        match url.scheme() {
            "https" => {}
            "http" if is_loopback(&url) => {}
            "http" => return Err(format!("TP_SERVER_URLS: {part:?} must use https")),
            _ => return Err(format!("TP_SERVER_URLS: unsupported scheme in {part:?}")),
        }
        out.push(url);
    }
    if out.is_empty() {
        return Err("TP_SERVER_URLS: at least one url required".to_owned());
    }
    Ok(out)
}

fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(d)) => d == "localhost",
        Some(url::Host::Ipv4(ip)) => IpAddr::V4(ip).is_loopback(),
        Some(url::Host::Ipv6(ip)) => IpAddr::V6(ip).is_loopback(),
        None => false,
    }
}

/// `origin + route`, for a URL that passed [`parse_server_urls`].
#[must_use]
pub fn endpoint_url(origin: &Url, route_and_query: &str) -> String {
    let base = origin.as_str().trim_end_matches('/');
    format!("{base}{route_and_query}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

    #[test]
    fn server_urls_like_go() {
        let cases = [
            (
                "https://tahta.example.org, https://tp.example.workers.dev",
                Some(2),
            ),
            ("http://127.0.0.1:8080", Some(1)),
            ("http://localhost:8080", Some(1)),
            ("http://[::1]:8080/", Some(1)),
            ("http://tahta.example.org", None),
            ("https://tahta.example.org/api", None),
            ("https://tahta.example.org/api/", None),
            ("https://tahta.example.org?x=1", None),
            ("https://u:p@tahta.example.org", None),
            ("ftp://x", None),
            (" , ", None),
        ];
        for (raw, want) in cases {
            assert_eq!(parse_server_urls(raw).ok().map(|v| v.len()), want, "{raw}");
        }
        let urls = parse_server_urls("https://tahta.example.org/").unwrap();
        assert_eq!(
            endpoint_url(&urls[0], "/healthz"),
            "https://tahta.example.org/healthz"
        );
    }

    #[test]
    fn defaults_and_key() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| (*v).to_owned())
            }
        };
        let cfg = Config::load(env(&[
            ("TP_SERVER_PUBKEY", KEY),
            ("STATE_DIRECTORY", "/var/lib/tahtapilot"),
        ]))
        .unwrap();
        assert_eq!(cfg.state_dir, PathBuf::from("/var/lib/tahtapilot"));
        assert_eq!(cfg.activation_code, "open");
        assert_eq!(cfg.board_name, "Akıllı Tahta");
        assert!(!cfg.dev);
        assert_eq!(cfg.server_urls[0].as_str(), "http://127.0.0.1:8080/");
        let cfg = Config::load(env(&[
            ("TP_SERVER_PUBKEY", KEY),
            ("TP_STATE_DIR", "s"),
            ("STATE_DIRECTORY", "x"),
            ("TP_DEV", "1"),
        ]))
        .unwrap();
        assert_eq!(cfg.state_dir, PathBuf::from("s"));
        assert!(cfg.dev);
        for bad in ["", "x", &format!("{KEY}="), &KEY[1..]] {
            let err = Config::load(|k: &str| (k == "TP_SERVER_PUBKEY").then(|| bad.to_owned()))
                .unwrap_err();
            assert!(err.contains("TP_SERVER_PUBKEY"), "{bad}: {err}");
        }
    }
}
