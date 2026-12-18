//! The VPS itself: GitHub, the `current` link and the server's service.

use std::{
    io::Read as _,
    path::PathBuf,
    process::{Command, Stdio},
    time::Duration,
};

use tp_protocol::release;

use crate::updater::Host;

const SERVICE: &str = "tahtapilot-server";
const MAX_ERROR_OUTPUT: usize = 4096;

pub struct Vps {
    http: reqwest::blocking::Client,
    root: PathBuf,
}

/// The whole chain of causes, without the address.
fn explain(e: reqwest::Error) -> String {
    let e = e.without_url();
    std::iter::successors(Some(&e as &dyn std::error::Error), |e| e.source())
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(": ")
}

impl Vps {
    pub fn new(root: PathBuf) -> Result<Self, String> {
        // Development builds have no default TLS provider (Cargo.toml).
        #[cfg(not(target_os = "linux"))]
        {
            #[expect(
                deprecated,
                reason = "ring lacks post-quantum key exchange; dev builds only"
            )]
            let provider = rustls::crypto::ring::default_provider();
            let _ = provider.install_default();
        }
        let http = reqwest::blocking::Client::builder()
            .user_agent("tahtapilot-server-update")
            .connect_timeout(Duration::from_secs(30))
            .build()
            .map_err(explain)?;
        Ok(Self { http, root })
    }
}

impl Host for Vps {
    fn get(&self, url: &str, max: u64, limit: Duration) -> Result<Vec<u8>, String> {
        let response = self.http.get(url).timeout(limit).send().map_err(explain)?;
        if response.status() != reqwest::StatusCode::OK {
            return Err(format!("HTTP {}", response.status().as_u16()));
        }
        let mut body = Vec::new();
        response
            .take(max + 1)
            .read_to_end(&mut body)
            .map_err(|e| e.to_string())?;
        if body.len() as u64 > max {
            return Err(format!("longer than {max} bytes"));
        }
        Ok(body)
    }

    fn current(&self) -> Result<Option<String>, String> {
        let target = match std::fs::read_link(self.root.join("current")) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            other => other.map_err(|e| format!("current release link: {e}"))?,
        };
        target
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| release::is_release(name))
            .map(|name| Some(name.to_owned()))
            .ok_or_else(|| format!("unexpected current release link: {}", target.display()))
    }

    #[cfg(unix)]
    fn switch(&self, version: &str) -> Result<(), String> {
        let next = self.root.join(".current-next");
        let _ = std::fs::remove_file(&next);
        std::os::unix::fs::symlink(self.root.join("releases").join(version), &next)
            .and_then(|()| std::fs::rename(&next, self.root.join("current")))
            .and_then(|()| crate::updater::sync_entry(&self.root))
            .map_err(|e| format!("current release link: {e}"))
    }

    #[cfg(not(unix))]
    fn switch(&self, _: &str) -> Result<(), String> {
        Err("releases are switched on the VPS only".to_owned())
    }

    fn restart(&self) -> Result<(), String> {
        let done = Command::new("systemctl")
            .args(["restart", SERVICE])
            .env_clear()
            .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("systemctl: {e}"))?;
        if done.status.success() {
            return Ok(());
        }
        let mut said = [done.stderr, done.stdout].concat();
        said.truncate(MAX_ERROR_OUTPUT);
        Err(format!(
            "systemctl: {} ({})",
            done.status,
            String::from_utf8_lossy(&said).trim()
        ))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_link_moves_at_once_and_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let vps = Vps::new(dir.path().to_owned()).unwrap();
        assert_eq!(vps.current(), Ok(None));
        for version in ["0.022", "0.023"] {
            std::fs::create_dir_all(dir.path().join("releases").join(version)).unwrap();
            // Left by a round that was cut off.
            std::os::unix::fs::symlink("nowhere", dir.path().join(".current-next")).unwrap();
            vps.switch(version).unwrap();
            assert_eq!(vps.current(), Ok(Some(version.to_owned())));
            assert!(dir.path().join("current").is_dir());
        }
        std::fs::remove_file(dir.path().join("current")).unwrap();
        std::os::unix::fs::symlink("/etc", dir.path().join("current")).unwrap();
        assert!(vps.current().is_err());
    }
}
