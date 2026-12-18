//! One round: read the signed manifest, download and check the server and the
//! phone page of the same release, switch to it, wait until it answers, and go
//! back to the one before when it does not.

use std::{
    fs,
    io::{self, Read as _},
    path::{Component, Path, PathBuf},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest as _, Sha256};
use tp_protocol::release;
use tp_update::{Asset, MAX_MANIFEST_BYTES, MAX_PACKAGE_BYTES, MAX_SIGNATURE_BYTES, Manifest};

/// How long a server may take to answer with its release.
pub const HEALTH_LIMIT: Duration = Duration::from_secs(30);
const HEALTH_POLL: Duration = Duration::from_millis(500);
const HEALTH_ANSWER: Duration = Duration::from_secs(2);
const MANIFEST_LIMIT: Duration = Duration::from_mins(1);
const FILE_LIMIT: Duration = Duration::from_mins(10);
const KEPT_RELEASES: usize = 3;
const STATE: &str = "state.json";
const SWITCHING: &str = "switching.json";

/// What a round touches outside its own folder.
pub trait Host {
    /// The body of a 200 answer of at most `max` bytes.
    fn get(&self, url: &str, max: u64, limit: Duration) -> Result<Vec<u8>, String>;
    /// The release `current` points at.
    fn current(&self) -> Result<Option<String>, String>;
    fn switch(&self, version: &str) -> Result<(), String>;
    fn restart(&self) -> Result<(), String>;
}

pub struct Updater<'a> {
    pub host: &'a dyn Host,
    /// Holds `releases/<version>`, the `current` link, `state.json` and,
    /// during a switch, `switching.json`.
    pub root: PathBuf,
    pub release_key: PathBuf,
    /// The signature is beside it, with `.sig`.
    pub manifest_url: String,
    /// Each release's files are under its tag.
    pub files_url: String,
    pub health_url: String,
    pub health_limit: Duration,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    UpToDate,
    /// The newest release failed here before and is not tried again.
    Refused(String),
    Installed(String),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct State {
    failed_version: String,
}

/// On disk from before the link moves until a server is known to answer, so
/// the next round can finish what a reboot cut off.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Switching {
    version: String,
    previous: Option<String>,
}

#[derive(Deserialize)]
struct Health {
    product: String,
    version: String,
}

impl Updater<'_> {
    pub fn round(&self) -> Result<Outcome, String> {
        if let Some(cut) = self.read::<Switching>(SWITCHING)? {
            let current = self.host.current()?;
            if current.as_ref() == Some(&cut.version) && !self.answers(&cut.version) {
                return self.settle(&cut);
            }
            // Cut off before the link moved, or on the way back. Any other
            // release was put there by hand and stays.
            if current == cut.previous
                && let Some(previous) = &cut.previous
                && !self.answers(previous)
            {
                self.go_back(previous, &cut.version)?;
            }
            self.settled()?;
        }
        let m = self.manifest()?;
        let version = m.version.as_str();
        let server = tp_update::asset(m.server.as_deref(), &tp_update::server_file(version))?;
        let web = tp_update::asset(m.web.as_deref(), &tp_update::web_file(version))?;
        let state = self.read::<State>(STATE)?;
        if state.is_some_and(|s| s.failed_version == version) {
            return Ok(Outcome::Refused(m.version));
        }
        let previous = self.host.current()?;
        if previous
            .as_deref()
            .is_some_and(|p| release::compare(version, p).is_le())
        {
            return Ok(Outcome::UpToDate);
        }
        let program = self.download(&m, &server)?;
        let page = self.download(&m, &web)?;
        self.place(version, &program, &page)
            .map_err(|e| format!("release files: {e}"))?;

        let switching = Switching {
            version: m.version,
            previous,
        };
        self.write(SWITCHING, &switching)?;
        self.host.switch(&switching.version)?;
        self.settle(&switching)
    }

    /// Starts the release `current` now points at; back to the one before
    /// when it does not answer.
    fn settle(&self, Switching { version, previous }: &Switching) -> Result<Outcome, String> {
        let Err(why) = self.start(version) else {
            self.settled()?;
            self.prune().map_err(|e| format!("old releases: {e}"))?;
            return Ok(Outcome::Installed(version.clone()));
        };
        let mut errors = vec![format!("server {version} did not start: {why}")];
        let state = State {
            failed_version: version.clone(),
        };
        errors.extend(self.write(STATE, &state).err());
        if let Some(previous) = previous {
            match self.go_back(previous, version) {
                Ok(()) => errors.push(format!("{previous} is back")),
                Err(e) => errors.push(e),
            }
        }
        errors.extend(self.settled().err());
        Err(errors.join("; "))
    }

    fn settled(&self) -> Result<(), String> {
        fs::remove_file(self.root.join(SWITCHING)).map_err(|e| format!("{SWITCHING}: {e}"))
    }

    fn manifest(&self) -> Result<Manifest, String> {
        let key = fs::read(&self.release_key)
            .map_err(|e| format!("release key: {e}"))
            .and_then(|raw| tp_update::parse_release_key(&raw))?;
        let get = |url: &str, max| {
            self.host
                .get(url, max, MANIFEST_LIMIT)
                .map_err(|e| format!("release manifest: {e}"))
        };
        let raw = get(&self.manifest_url, MAX_MANIFEST_BYTES)?;
        let sig = get(&format!("{}.sig", self.manifest_url), MAX_SIGNATURE_BYTES)?;
        tp_update::verify(&raw, &sig, &key)
    }

    fn download(&self, m: &Manifest, asset: &Asset) -> Result<Vec<u8>, String> {
        let url = format!("{}/{}/{}", self.files_url, m.tag, asset.file);
        let raw = self
            .host
            .get(&url, asset.size, FILE_LIMIT)
            .map_err(|e| format!("{}: {e}", asset.file))?;
        if raw.len() as u64 != asset.size
            || tp_protocol::hex_lower(&Sha256::digest(&raw)) != asset.sha256
        {
            return Err(format!("{}: not the signed file", asset.file));
        }
        Ok(raw)
    }

    /// Puts the release into `releases/<version>`, whole or not at all.
    fn place(&self, version: &str, program: &[u8], page: &[u8]) -> io::Result<()> {
        let releases = self.root.join("releases");
        fs::create_dir_all(&releases)?;
        let staging = releases.join(format!(".{version}.tmp"));
        remove_dir(&staging)?;
        let placed = (|| {
            fs::create_dir(&staging)?;
            let server = staging.join("tahtapilot-server");
            fs::write(&server, program)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                fs::set_permissions(&server, fs::Permissions::from_mode(0o755))?;
            }
            unpack(page, &staging.join("web"))?;
            sync(&staging)?;
            let release = releases.join(version);
            remove_dir(&release)?;
            fs::rename(&staging, release)?;
            sync_entry(&releases)
        })();
        if placed.is_err() {
            let _ = remove_dir(&staging);
        }
        placed
    }

    /// Is it `version` that answers right now?
    fn answers(&self, version: &str) -> bool {
        self.host
            .get(&self.health_url, 4096, HEALTH_ANSWER)
            .ok()
            .and_then(|raw| serde_json::from_slice::<Health>(&raw).ok())
            .is_some_and(|h| h.product == "tahtapilot" && h.version == version)
    }

    fn start(&self, version: &str) -> Result<(), String> {
        self.host.restart()?;
        let deadline = Instant::now() + self.health_limit;
        loop {
            if self.answers(version) {
                return Ok(());
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(format!("no healthy answer within {:?}", self.health_limit));
            }
            std::thread::sleep(HEALTH_POLL.min(left));
        }
    }

    /// Back to `previous`. The newer server may already have moved the
    /// database on; when `previous` cannot open it any more, the newer one
    /// returns: it may be up and only slow to answer.
    fn go_back(&self, previous: &str, failed: &str) -> Result<(), String> {
        self.host.switch(previous)?;
        let Err(why) = self.start(previous) else {
            return Ok(());
        };
        let mut error = format!("{previous} cannot start any more either: {why}; {failed} stays");
        self.host.switch(failed)?;
        if let Err(e) = self.host.restart() {
            error = format!("{error}; {e}");
        }
        Err(error)
    }

    fn read<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>, String> {
        match fs::read(self.root.join(name)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{name}: {e}")),
            Ok(raw) => serde_json::from_slice(&raw)
                .map(Some)
                .map_err(|e| format!("{name}: {e}")),
        }
    }

    fn write(&self, name: &str, value: &impl Serialize) -> Result<(), String> {
        serde_json::to_string(value)
            .map_err(io::Error::from)
            .and_then(|json| {
                let line = format!("{json}\n");
                tp_signing::write_file_atomic(&self.root.join(name), line.as_bytes(), 0o600)
            })
            .map_err(|e| format!("{name}: {e}"))
    }

    fn prune(&self) -> io::Result<()> {
        let releases = self.root.join("releases");
        let mut versions = Vec::new();
        for entry in fs::read_dir(&releases)? {
            let entry = entry?;
            if let Ok(name) = entry.file_name().into_string()
                && release::is_release(&name)
                && entry.file_type()?.is_dir()
            {
                versions.push(name);
            }
        }
        versions.sort_unstable_by(|a, b| release::compare(b, a));
        for old in versions.iter().skip(KEPT_RELEASES) {
            fs::remove_dir_all(releases.join(old))?;
        }
        Ok(())
    }
}

fn remove_dir(path: &Path) -> io::Result<()> {
    match fs::remove_dir_all(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Writes `path` and all that is in it through to the disk: the link must
/// never lead to a release whose files a power cut emptied.
fn sync(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        for entry in fs::read_dir(path)? {
            sync(&entry?.path())?;
        }
    }
    sync_entry(path)
}

#[cfg(unix)]
pub fn sync_entry(path: &Path) -> io::Result<()> {
    fs::File::open(path)?.sync_all()
}

/// Windows syncs neither folders nor files open for reading; development only.
#[cfg(not(unix))]
#[expect(clippy::unnecessary_wraps, reason = "as on the VPS")]
pub fn sync_entry(_: &Path) -> io::Result<()> {
    Ok(())
}

/// Unpacks the phone page; only plain files and folders inside `into`.
fn unpack(archive: &[u8], into: &Path) -> io::Result<()> {
    let refuse = |what: &str| io::Error::other(format!("web archive: {what}"));
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    let mut total = 0_u64;
    for entry in archive.entries()? {
        let mut entry = entry?;
        // Put together part by part: CI's archive begins with "./", and
        // Linux makes no folder called "web/.".
        let mut target = into.to_owned();
        for part in entry.path()?.components() {
            match part {
                Component::CurDir => {}
                Component::Normal(name) => target.push(name),
                _ => return Err(refuse("a path outside it")),
            }
        }
        match entry.header().entry_type() {
            tar::EntryType::Directory => fs::create_dir_all(target)?,
            tar::EntryType::Regular => {
                let size = entry.size();
                total = total.saturating_add(size);
                if total > MAX_PACKAGE_BYTES {
                    return Err(refuse("too large"));
                }
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                let mut file = fs::File::create_new(target)?;
                if io::copy(&mut entry.by_ref().take(size), &mut file)? != size {
                    return Err(refuse("cut short"));
                }
            }
            _ => return Err(refuse("neither a file nor a folder")),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
