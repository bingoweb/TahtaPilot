//! What the server needs from its environment (`TP_*`).

use std::{net::SocketAddr, path::PathBuf, time::Duration};

pub struct Config {
    /// `TP_LISTEN`; loopback only, the way in is the Cloudflare Tunnel (ADR 0006).
    pub listen: SocketAddr,
    /// `TP_PUBLIC_URL`: the address in the QR code.
    pub public_url: String,
    /// `TP_DB`. Beside it: the server's key, `lab/`, `update-cache/`, `spool/`.
    pub db: PathBuf,
    /// `TP_SPOOL_DIR`: files on their way from a phone to its board.
    pub spool: PathBuf,
    /// `TP_POLL_HOLD`: how long a board's question waits for news (`25s`).
    pub poll_hold: Duration,
    /// `TP_WEB_DIR`: the release's phone app and lab page.
    pub web: PathBuf,
    /// `TP_ENROLLMENT_MODE=open`: a new board needs no activation code.
    pub open_enrollment: bool,
    /// `TP_ACTIVATION_CODE`; empty refuses new boards in code mode.
    pub activation_code: String,
    /// `TP_MAX_BOARDS`
    pub max_boards: i64,
    /// `TP_UPDATE_HOOK_SECRET`; empty turns GitHub's news off.
    pub hook_secret: String,
    /// From `TP_UPDATE_REPO`: `https://github.com/<owner>/<repository>/releases`.
    pub releases: String,
    /// `TP_LAB_TOKEN`; empty turns the lab and the computer's tunnel off.
    pub lab_token: String,
    /// Touched when a release comes out, for the server's own updater.
    pub wake_file: PathBuf,
}

impl Config {
    /// Reads the settings through `get`.
    ///
    /// # Errors
    ///
    /// Names the setting that cannot be used.
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let or = |name: &str, default: &str| {
            get(name)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| default.to_owned())
        };
        let listen: SocketAddr = or("TP_LISTEN", "127.0.0.1:8080")
            .parse()
            .map_err(|e| format!("TP_LISTEN: {e}"))?;
        if !listen.ip().is_loopback() {
            return Err("TP_LISTEN must be a loopback address (ADR 0006)".into());
        }
        let poll_hold = or("TP_POLL_HOLD", "25s")
            .strip_suffix('s')
            .and_then(|s| s.parse().ok())
            .filter(|s| (5..=110).contains(s))
            .map(Duration::from_secs)
            .ok_or("TP_POLL_HOLD must be between 5s and 110s")?;
        let open_enrollment = match or("TP_ENROLLMENT_MODE", "code").as_str() {
            "open" => true,
            "code" => false,
            _ => return Err("TP_ENROLLMENT_MODE must be code or open".into()),
        };
        let max_boards = or("TP_MAX_BOARDS", "200")
            .parse()
            .ok()
            .filter(|n| (1..=100_000).contains(n))
            .ok_or("TP_MAX_BOARDS must be between 1 and 100000")?;
        let hook_secret = get("TP_UPDATE_HOOK_SECRET").unwrap_or_default();
        if !hook_secret.is_empty() && hook_secret.chars().count() < 32 {
            return Err("TP_UPDATE_HOOK_SECRET must have at least 32 characters".into());
        }
        let lab_token = get("TP_LAB_TOKEN").unwrap_or_default();
        if !lab_token.is_empty() && lab_token.len() < 43 {
            return Err("TP_LAB_TOKEN must have at least 43 characters".into());
        }
        let repository = or("TP_UPDATE_REPO", "bingoweb/tahtapilot-releases");
        if !valid_repository(&repository) {
            return Err("TP_UPDATE_REPO must be owner/repository".into());
        }
        let db = PathBuf::from(or("TP_DB", "var/server.db"));
        Ok(Self {
            listen,
            public_url: or("TP_PUBLIC_URL", "http://127.0.0.1:8080")
                .trim_end_matches('/')
                .to_owned(),
            spool: match or("TP_SPOOL_DIR", "") {
                dir if dir.is_empty() => db.with_file_name("spool"),
                dir => dir.into(),
            },
            db,
            poll_hold,
            web: or("TP_WEB_DIR", "apps/kumanda/dist").into(),
            open_enrollment,
            activation_code: or("TP_ACTIVATION_CODE", ""),
            max_boards,
            hook_secret,
            releases: format!("https://github.com/{repository}/releases"),
            lab_token,
            wake_file: "/run/tahtapilot-server/update-now".into(),
        })
    }
}

/// `owner/repository`, and nothing that could lead elsewhere in an address.
fn valid_repository(name: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p != "."
            && p != ".."
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
    };
    name.split_once('/')
        .is_some_and(|(o, r)| part(o) && part(r))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(settings: &[(&str, &str)]) -> Result<Config, String> {
        Config::from_env(|name| {
            let found = settings.iter().find(|(n, _)| *n == name);
            found.map(|(_, v)| (*v).to_owned())
        })
    }

    #[test]
    fn the_defaults_and_the_live_settings_are_understood() {
        let c = with(&[]).unwrap();
        assert!(!c.open_enrollment);
        assert_eq!(c.poll_hold, Duration::from_secs(25));
        assert_eq!(c.spool, PathBuf::from("var/spool"));
        let c = with(&[
            ("TP_PUBLIC_URL", "https://tahta.example/"),
            ("TP_DB", "/var/lib/tp/server.db"),
            ("TP_ENROLLMENT_MODE", "open"),
            ("TP_ACTIVATION_CODE", ""),
        ])
        .unwrap();
        assert!(c.open_enrollment);
        assert_eq!(c.public_url, "https://tahta.example");
        assert_eq!(c.spool, PathBuf::from("/var/lib/tp/spool"));
        assert_eq!(
            c.releases,
            "https://github.com/bingoweb/tahtapilot-releases/releases"
        );
    }

    #[test]
    fn a_setting_that_cannot_be_used_stops_the_server() {
        for (name, value) in [
            ("TP_LISTEN", "0.0.0.0:8080"),
            ("TP_LISTEN", "8080"),
            ("TP_POLL_HOLD", "4s"),
            ("TP_POLL_HOLD", "25"),
            ("TP_ENROLLMENT_MODE", "closed"),
            ("TP_MAX_BOARDS", "0"),
            ("TP_UPDATE_HOOK_SECRET", "short"),
            ("TP_LAB_TOKEN", "short"),
        ] {
            let refused = with(&[(name, value)]).err().unwrap_or_default();
            assert!(refused.contains(name), "{name}={value}: {refused:?}");
        }
        for name in ["a", "a/", "/b", "a/..", "./b", "a/b/c", "a/b?c", "a/b#"] {
            assert!(with(&[("TP_UPDATE_REPO", name)]).is_err(), "{name}");
        }
    }
}
