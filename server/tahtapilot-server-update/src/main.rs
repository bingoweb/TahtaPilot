//! `tahtapilot-server-update`: one signed release round on the VPS, then
//! exit. A systemd timer starts it every two minutes, and the server's news
//! of a release at once (infra/vps).

mod updater;
mod vps;

use std::process::ExitCode;

use updater::{Outcome, Updater};
use vps::Vps;

const ROOT: &str = "/opt/tahtapilot-server";
const RELEASE_KEY: &str = "/etc/tahtapilot-server/release-key.pub";
const HEALTH_URL: &str = "http://127.0.0.1:8080/healthz";
/// Where CI puts the server's files; the manifest is with the board's package.
const SERVER_FILES: &str = "bingoweb/tahtapilot-sunucu";

fn setting(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_owned())
}

fn run() -> Result<Outcome, String> {
    let manifests = tp_update::releases(&setting("TP_UPDATE_REPO", tp_update::DEFAULT_REPO))?;
    let files = tp_update::releases(&setting("TP_SERVER_ASSET_REPO", SERVER_FILES))?;
    Updater {
        host: &Vps::new(ROOT.into())?,
        root: ROOT.into(),
        release_key: RELEASE_KEY.into(),
        manifest_url: format!("{manifests}/latest/download/manifest.json"),
        files_url: format!("{files}/download"),
        health_url: HEALTH_URL.to_owned(),
        health_limit: updater::HEALTH_LIMIT,
    }
    .round()
}

fn main() -> ExitCode {
    match run() {
        // Every two minutes: no line for a round with nothing to do.
        Ok(Outcome::UpToDate) => {}
        Ok(Outcome::Refused(version)) => {
            println!("{version} failed here before, waiting for the next release");
        }
        Ok(Outcome::Installed(version)) => println!("server {version} installed"),
        Err(e) => {
            eprintln!("server update failed: {e}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
