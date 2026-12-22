//! Service configuration from the environment (once Go `config.LoadBoard`).
//! The systemd unit and `/etc/tahtapilot/board.env` set the same variables
//! for the Go and the Rust service.

use std::net::SocketAddr;
use std::path::PathBuf;

use ed25519_dalek::VerifyingKey;
use reqwest::Url;

#[derive(Debug, Clone)]
pub struct Config {
    /// `TP_SERVER_URLS`, priority order (ADR 0006).
    pub server_urls: Vec<Url>,
    /// `TP_STATE_DIR`, else systemd's `STATE_DIRECTORY`.
    pub state_dir: PathBuf,
    /// `TP_IPC_SOCKET`: the desktop agent connects here.
    #[cfg_attr(
        not(unix),
        allow(dead_code, reason = "the agent socket exists on Unix only")
    )]
    pub ipc_socket: PathBuf,
    /// `TP_ACTIVATION_CODE`.
    pub activation_code: String,
    /// `TP_SERVER_PUBKEY`: the packaged trust anchor (ADR 0007).
    pub server_key: VerifyingKey,
    /// The same key as configured, canonical base64url.
    pub server_key_text: String,
    /// `TP_BOARD_NAME`.
    pub board_name: String,
    /// `TP_DEV=1`: relaxed IPC peer policy and status files in the state
    /// directory, local development only.
    pub dev: bool,
    /// `TP_SSH_ADDR`: the board's own SSH server, on loopback only. Pardus
    /// keeps 22; a Windows board's server is the one inside its service
    /// (ADR 0041), which must not meet an SSH server the school installed.
    #[cfg_attr(
        windows,
        allow(dead_code, reason = "a Windows board has no SSH port to meet")
    )]
    pub ssh: SocketAddr,
}

/// Where the tunnel's bytes go unless `TP_SSH_ADDR` says otherwise.
const DEFAULT_SSH: &str = "127.0.0.1:22";

/// `TP_SSH_ADDR`: a loopback address with a port. Anything else would let
/// the tunnel carry the server's bytes to another machine.
///
/// # Errors
/// A message naming the variable when the value is not such an address.
pub fn parse_ssh_addr(value: &str) -> Result<SocketAddr, String> {
    value
        .trim()
        .parse::<SocketAddr>()
        .ok()
        .filter(|a| a.ip().is_loopback() && a.port() != 0)
        .ok_or_else(|| "TP_SSH_ADDR must be a loopback address with a port, as 127.0.0.1:22".into())
}

/// The state folder when nothing names one: `C:\ProgramData\TahtaPilot` on a
/// Windows board (only the system and administrators may read it, see
/// `winsvc`), `var/board` for development.
fn default_state_dir(get: &impl Fn(&str) -> Option<String>) -> String {
    if cfg!(windows)
        && let Some(data) = get("ProgramData").filter(|d| !d.trim().is_empty())
    {
        return PathBuf::from(data.trim())
            .join("TahtaPilot")
            .to_string_lossy()
            .into_owned();
    }
    PathBuf::from("var")
        .join("board")
        .to_string_lossy()
        .into_owned()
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
            &value_or("STATE_DIRECTORY", &default_state_dir(&get)),
        );
        let ssh = parse_ssh_addr(&value_or("TP_SSH_ADDR", DEFAULT_SSH))?;
        let default_socket = if cfg!(target_os = "linux") {
            tp_protocol::agent::SOCKET_PATH.to_owned()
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
            ssh,
        })
    }
}

/// `KEY=VALUE` lines as `board.env` has them (systemd reads the same file on
/// Pardus): `#` starts a comment line, one pair of quotes around a value is
/// dropped, a line without `=` is ignored.
#[must_use]
pub fn parse_env_file(text: &str) -> std::collections::HashMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim().trim_start_matches('\u{feff}');
            if line.starts_with('#') {
                return None;
            }
            let (key, value) = line.split_once('=')?;
            let (key, value) = (key.trim(), value.trim());
            let value = ['"', '\'']
                .iter()
                .find_map(|q| value.strip_prefix(*q)?.strip_suffix(*q))
                .unwrap_or(value);
            (!key.is_empty()).then(|| (key.to_owned(), value.to_owned()))
        })
        .collect()
}

/// The Windows board's folder for settings, state and the log
/// (`ProgramData` + `TahtaPilot`). `None` elsewhere.
#[must_use]
pub fn windows_folder() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let data = std::env::var_os("ProgramData").filter(|d| !d.is_empty())?;
    Some(PathBuf::from(data).join("TahtaPilot"))
}

/// The service's settings file: `TP_ENV_FILE`, else `board.env` in the
/// Windows folder. On Pardus systemd supplies the environment itself.
fn env_file_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("TP_ENV_FILE").filter(|p| !p.is_empty()) {
        return Some(path.into());
    }
    windows_folder().map(|dir| dir.join("board.env"))
}

/// A settings file: no file is no settings, a file that cannot be read is an
/// error naming it (a file saved as UTF-16 or in a Turkish code page would
/// otherwise lose every setting without a word).
#[cfg_attr(
    all(windows, not(test)),
    expect(
        dead_code,
        reason = "Windows boards read settings through windows_settings"
    )
)]
fn read_env_file(
    path: &std::path::Path,
) -> Result<std::collections::HashMap<String, String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(parse_env_file(&text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Ok(std::collections::HashMap::default())
        }
        Err(e) => Err(format!(
            "settings file {}: {e} (save it as UTF-8)",
            path.display()
        )),
    }
}

/// The production server list packaged into a Windows board (the installer
/// writes the same addresses into Pardus `board.env`).
#[cfg(windows)]
const PACKAGED_SERVER_URLS: &str = "https://tahtapilot.taylansoylu.tech,https://tahtapilot-edge.taylansoylu.workers.dev,https://tahtapilot-edge.fly.dev";
/// The packaged server public key: the same key string as
/// `packaging/server-pubkey.txt` (`cargo arac contracts` refuses a difference).
#[cfg(windows)]
const PACKAGED_SERVER_KEY: &str = "O6d-XVF9RVqmG-Uro1eOxQRCIJSUipuqMCsTUjHZjjs";

#[cfg(windows)]
fn packaged_key() -> String {
    PACKAGED_SERVER_KEY
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .unwrap_or_default()
        .to_owned()
}

#[cfg(windows)]
fn packaged_defaults() -> std::collections::HashMap<String, String> {
    let mut values = std::collections::HashMap::new();
    values.insert("TP_SERVER_URLS".to_owned(), PACKAGED_SERVER_URLS.to_owned());
    values.insert("TP_SERVER_PUBKEY".to_owned(), packaged_key());
    values
}

/// Whether the settings came from the packaged defaults because the default
/// `board.env` was missing or unreadable (read by [`environment`]).
#[cfg(windows)]
static RECOVERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether [`environment`] had to use the packaged server list and key.
#[cfg(windows)]
#[must_use]
pub fn settings_recovered() -> bool {
    RECOVERED.load(std::sync::atomic::Ordering::Relaxed)
}

/// The settings for a Windows board: an explicit `TP_ENV_FILE` must be
/// readable, while a missing or unreadable default `board.env` falls back to
/// the packaged server list and key without writing or replacing any file.
/// A key or address that is present but malformed is left to [`Config::load`];
/// a supplied but blank `TP_SERVER_URLS` is an error.
///
/// # Errors
/// An explicit or readable settings file that cannot be read, or a supplied
/// but blank `TP_SERVER_URLS`.
#[cfg(windows)]
pub(crate) fn windows_settings(
    path: &std::path::Path,
    explicit: bool,
) -> Result<(std::collections::HashMap<String, String>, bool), String> {
    let (mut values, recovered) = match std::fs::read_to_string(path) {
        Ok(text) => (parse_env_file(&text), false),
        Err(e) if explicit => {
            return Err(format!(
                "settings file {}: {e} (save it as UTF-8)",
                path.display()
            ));
        }
        Err(_) => (packaged_defaults(), true),
    };
    if values
        .get("TP_SERVER_URLS")
        .is_some_and(|v| v.trim().is_empty())
    {
        return Err("TP_SERVER_URLS must not be empty".to_owned());
    }
    for (key, fallback) in [
        ("TP_SERVER_URLS", PACKAGED_SERVER_URLS.to_owned()),
        ("TP_SERVER_PUBKEY", packaged_key()),
    ] {
        values.entry(key.to_owned()).or_insert(fallback);
    }
    Ok((values, recovered))
}

/// The process environment, then the settings file; the environment wins.
///
/// # Errors
/// A settings file that exists and cannot be read.
pub fn environment() -> Result<impl Fn(&str) -> Option<String>, String> {
    #[cfg(windows)]
    let file = {
        if std::env::var("TP_SERVER_URLS").is_ok_and(|v| v.trim().is_empty()) {
            return Err("TP_SERVER_URLS must not be empty".to_owned());
        }
        let explicit = std::env::var_os("TP_ENV_FILE").is_some_and(|p| !p.is_empty());
        let (values, recovered) = match env_file_path() {
            Some(path) => windows_settings(&path, explicit)?,
            None => (packaged_defaults(), true),
        };
        RECOVERED.store(recovered, std::sync::atomic::Ordering::Relaxed);
        values
    };
    #[cfg(not(windows))]
    let file = match env_file_path() {
        Some(path) => read_env_file(&path)?,
        None => std::collections::HashMap::default(),
    };
    Ok(move |key: &str| std::env::var(key).ok().or_else(|| file.get(key).cloned()))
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

pub use tp_protocol::servers::parse_server_urls;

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
    fn the_tunnel_reaches_only_a_loopback_ssh_server() {
        let with = |value: &'static str| {
            Config::load(move |k: &str| match k {
                "TP_SERVER_PUBKEY" => Some(KEY.to_owned()),
                "TP_SSH_ADDR" => Some(value.to_owned()),
                _ => None,
            })
        };
        assert_eq!(with("127.0.0.1:22").unwrap().ssh.port(), 22);
        assert_eq!(with(" 127.0.0.1:2222 ").unwrap().ssh.port(), 2222);
        assert_eq!(with("[::1]:2222").unwrap().ssh.port(), 2222);
        for bad in [
            "0.0.0.0:22",
            "192.168.1.5:22",
            "10.0.0.1:22",
            "127.0.0.1",
            "127.0.0.1:0",
            "localhost:22",
            "tahta.example.org:22",
        ] {
            let err = with(bad).unwrap_err();
            assert!(err.contains("TP_SSH_ADDR"), "{bad}: {err}");
        }
        // Not set: the Pardus default.
        let cfg = Config::load(|k: &str| (k == "TP_SERVER_PUBKEY").then(|| KEY.to_owned()));
        assert_eq!(cfg.unwrap().ssh, "127.0.0.1:22".parse().unwrap());
    }

    #[test]
    fn the_settings_file_reads_like_systemds() {
        let text = "\u{feff}# the board\nTP_SERVER_URLS=https://tahta.example.org\n \
            TP_BOARD_NAME = \"Sınıf 5-A\" \nTP_ACTIVATION_CODE='kod'\nnot a pair\n=empty\nTP_DEV=\n";
        let pairs = parse_env_file(text);
        assert_eq!(pairs["TP_SERVER_URLS"], "https://tahta.example.org");
        assert_eq!(pairs["TP_BOARD_NAME"], "Sınıf 5-A");
        assert_eq!(pairs["TP_ACTIVATION_CODE"], "kod");
        assert_eq!(pairs["TP_DEV"], "");
        assert_eq!(pairs.len(), 4, "{pairs:?}");
    }

    #[test]
    fn a_settings_file_that_cannot_be_read_is_named_not_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("board.env");
        assert!(
            read_env_file(&file).unwrap().is_empty(),
            "no file, no settings"
        );
        // UTF-16 with a byte order mark, as `>` writes it in Windows PowerShell.
        std::fs::write(&file, b"\xff\xfeT\x00P\x00").unwrap();
        let err = read_env_file(&file).unwrap_err();
        assert!(err.contains("board.env") && err.contains("UTF-8"), "{err}");
        std::fs::write(&file, "TP_DEV=1\n").unwrap();
        assert_eq!(read_env_file(&file).unwrap()["TP_DEV"], "1");
    }

    #[test]
    fn a_windows_board_keeps_its_state_under_program_data() {
        let cfg = Config::load(|k: &str| match k {
            "TP_SERVER_PUBKEY" => Some(KEY.to_owned()),
            "ProgramData" => Some(r"C:\ProgramData".to_owned()),
            _ => None,
        })
        .unwrap();
        if cfg!(windows) {
            assert_eq!(cfg.state_dir, PathBuf::from(r"C:\ProgramData\TahtaPilot"));
        } else {
            assert_eq!(cfg.state_dir, PathBuf::from("var").join("board"));
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_defaults_recover_without_changing_existing_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("board.env");
        let identity = dir.path().join("identity.json");
        std::fs::write(&identity, b"existing identity").unwrap();
        let (values, recovered) = windows_settings(&file, false).unwrap();
        assert!(recovered);
        let cfg = Config::load(|k| values.get(k).cloned()).unwrap();
        assert_eq!(cfg.server_urls.len(), 3);
        assert_eq!(cfg.server_key_text, packaged_key());
        assert!(!file.exists());
        assert!(windows_settings(&file, true).is_err());
        let broken = b"\xff\xfeT\x00P\x00";
        std::fs::write(&file, broken).unwrap();
        assert!(windows_settings(&file, false).unwrap().1);
        assert!(windows_settings(&file, true).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), broken);
        assert_eq!(std::fs::read(&identity).unwrap(), b"existing identity");
        std::fs::write(&file, "TP_SERVER_PUBKEY=invalid\nTP_BOARD_NAME=Fixture\n").unwrap();
        let (values, recovered) = windows_settings(&file, false).unwrap();
        assert!(!recovered);
        assert_eq!(values["TP_BOARD_NAME"], "Fixture");
        assert!(Config::load(|k| values.get(k).cloned()).is_err());
        std::fs::write(&file, "TP_SERVER_URLS=\n").unwrap();
        assert!(windows_settings(&file, false).is_err());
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
