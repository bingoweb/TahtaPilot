//! One bounded release round: fetch the signed manifest, download and check the
//! package, install it with apt, wait for the service to report the new
//! release, roll back otherwise.

use std::fs;
use std::io::{self, Read, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ed25519_dalek::VerifyingKey;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use tp_protocol::release;
use tp_update::{MAX_MANIFEST_BYTES, MAX_SIGNATURE_BYTES, Manifest, Source};

pub const SIGNAL_WINDOW: Duration = Duration::from_mins(3);
pub const HEALTH_TIMEOUT: Duration = Duration::from_secs(90);
const SIGNAL_RETRY: Duration = Duration::from_secs(20);
const HEALTH_POLL: Duration = Duration::from_secs(3);
const IN_USE_FRESH: Duration = Duration::from_mins(2);
/// The updater keeps a changed conffile, as an unattended upgrade must.
pub const APT_CONF: [&str; 4] = [
    "-o",
    "Dpkg::Options::=--force-confdef",
    "-o",
    "Dpkg::Options::=--force-confold",
];
pub const APT_WAIT: [&str; 4] = ["-o", "DPkg::Lock::Timeout=600", "-o", "Acquire::Retries=3"];
/// Asks dpkg how our own package stands.
const STANDING: [&str; 3] = ["-W", "-f=${db:Status-Abbrev}|${Version}", "tahtapilot"];

/// Runs one of the fixed commands (never a shell); the output on success.
pub trait Runner {
    /// # Errors
    /// The command failed or is not allowed; the message carries its output.
    fn run(&self, name: &str, args: &[&str]) -> Result<String, String>;
    /// A repair or a rollback: it has time of its own after the round's.
    ///
    /// # Errors
    /// As `run`.
    fn repair(&self, name: &str, args: &[&str]) -> Result<String, String>;
    /// An install has ended: what follows it, `repair` and the clock, has time
    /// of its own from now on, however long the install took.
    fn installed(&self);
}

/// An HTTP response about to be read.
pub struct Body {
    pub status: u16,
    pub content_range: Option<String>,
    pub reader: Box<dyn Read>,
}

/// GET requests; `offset > 0` asks for the rest of a file (`Range`) and
/// `want` is the most bytes the answer should carry (its time budget).
pub trait Http {
    /// # Errors
    /// The request failed before a response.
    fn open(&self, url: &str, offset: u64, want: u64) -> Result<Body, String>;
}

/// Time, replaceable in tests.
pub trait Clock {
    fn now(&self) -> SystemTime;
    /// # Errors
    /// The round's time is up.
    fn sleep(&self, d: Duration) -> Result<(), String>;
}

/// Where the updaters keep and read things.
#[derive(Debug, Clone)]
pub struct Paths {
    pub release_key: PathBuf,
    pub cache: PathBuf,
    pub state: PathBuf,
    pub system_state: PathBuf,
    pub system_status: PathBuf,
    pub board_key: PathBuf,
    pub status: PathBuf,
    pub signal: PathBuf,
    pub reboot_required: PathBuf,
}

impl Paths {
    #[must_use]
    pub fn board() -> Self {
        Self {
            release_key: "/usr/share/tahtapilot/release-key.pub".into(),
            cache: "/var/cache/tahtapilot-update".into(),
            state: "/var/lib/tahtapilot-update/state.json".into(),
            system_state: "/var/lib/tahtapilot-update/system-state.json".into(),
            system_status: "/var/lib/tahtapilot-update/system.json".into(),
            board_key: "/var/lib/tahtapilot/server_key.json".into(),
            status: "/run/tahtapilot/status.json".into(),
            signal: "/run/tahtapilot/update-now".into(),
            reboot_required: "/run/reboot-required".into(),
        }
    }
}

/// A school network drops for a moment now and then: only this many rounds in
/// a row that fetched nothing (about ten minutes) make the unit fail.
const UNREACHED_ROUNDS: u32 = 5;

/// The last round, a release that must never be tried again, and an owed rollback.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    pub last_check: String,
    pub last_result: String,
    pub installed_version: String,
    pub failed_version: String,
    pub rollback_to: String,
    /// Rounds in a row that could not fetch a manifest or a package.
    #[serde(skip_serializing_if = "unset")]
    pub unreached: u32,
}

fn unset<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

pub struct Updater<'a> {
    pub http: &'a dyn Http,
    pub runner: &'a dyn Runner,
    pub clock: &'a dyn Clock,
    pub sources: Vec<Source>,
    pub paths: Paths,
}

/// RFC 3339 in UTC to the second.
#[must_use]
pub fn rfc3339(at: SystemTime) -> String {
    let secs = at
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    jiff::Timestamp::from_second(secs).map_or_else(|_| String::new(), |t| t.to_string())
}

fn join(errors: impl IntoIterator<Item = Option<String>>) -> String {
    errors.into_iter().flatten().collect::<Vec<_>>().join("; ")
}

fn private_dir(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)
    }
    #[cfg(not(unix))]
    {
        fs::create_dir_all(path)
    }
}

fn open_partial(path: &Path, append: bool) -> io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.create(true).write(true);
    if append {
        options.append(true);
    } else {
        options.truncate(true);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options.open(path)
}

impl Updater<'_> {
    /// Whether the service said "in use" in the last two minutes.
    #[must_use]
    pub fn in_use(&self) -> bool {
        #[derive(Deserialize)]
        struct Status {
            #[serde(default)]
            at: i64,
            #[serde(default, rename = "inUse")]
            in_use: bool,
        }
        let Some(status) = fs::read(&self.paths.status)
            .ok()
            .and_then(|raw| serde_json::from_slice::<Status>(&raw).ok())
        else {
            return false;
        };
        let at = UNIX_EPOCH + Duration::from_secs(u64::try_from(status.at).unwrap_or(0));
        status.in_use
            && self
                .clock
                .now()
                .duration_since(at)
                .map_or(true, |age| age <= IN_USE_FRESH)
    }

    fn read_state(&self) -> Result<State, String> {
        let raw = match fs::read(&self.paths.state) {
            Ok(raw) => raw,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(State::default()),
            Err(e) => return Err(format!("update state: {e}")),
        };
        if let Ok(state) = serde_json::from_slice(&raw) {
            return Ok(state);
        }
        let mut bad = self.paths.state.clone().into_os_string();
        bad.push(".bad");
        fs::rename(&self.paths.state, bad).map_err(|e| format!("update state: {e}"))?;
        tracing::warn!("update state unreadable, starting fresh");
        Ok(State::default())
    }

    fn save_state(&self, state: &State) -> Result<(), String> {
        let mut raw = serde_json::to_vec(state).map_err(|e| e.to_string())?;
        raw.push(b'\n');
        tp_signing::write_file_atomic(&self.paths.state, &raw, 0o600)
            .map_err(|e| format!("update state: {e}"))
    }

    /// The board id's first 16 bytes.
    fn fingerprint(&self) -> Vec<u8> {
        #[derive(Deserialize)]
        struct Row {
            #[serde(default, rename = "boardId")]
            board_id: String,
        }
        let id = fs::read(&self.paths.board_key)
            .ok()
            .and_then(|raw| serde_json::from_slice::<Row>(&raw).ok())
            .map_or_else(String::new, |row| row.board_id);
        if id.is_empty() {
            return b"0".to_vec();
        }
        let mut id = id.into_bytes();
        id.truncate(16);
        id
    }

    /// Checks the signed manifest once; installs a newer release.
    ///
    /// # Errors
    /// What failed; the state file still records the round.
    pub fn round(&self) -> Result<(), String> {
        let key = fs::read(&self.paths.release_key)
            .map_err(|_| "release key missing".to_owned())
            .and_then(|raw| tp_update::parse_release_key(&raw))?;
        private_dir(&self.paths.cache).map_err(|e| format!("update cache: {e}"))?;
        let mut state = self.read_state()?;
        state.last_check = rfc3339(self.clock.now());
        let installed = match self
            .runner
            .run("dpkg-query", &["-W", "-f=${Version}", "tahtapilot"])
        {
            Ok(v) => v.trim().to_owned(),
            Err(e) => {
                "query-failed".clone_into(&mut state.last_result);
                let _ = self.save_state(&state);
                return Err(e);
            }
        };
        state.installed_version.clone_from(&installed);
        let retry = if state.rollback_to.is_empty() {
            None
        } else if installed == state.failed_version {
            let configure = self.runner.repair("dpkg", &["--configure", "-a"]).err();
            match self.rollback(&state.rollback_to) {
                Ok(()) => {
                    state.rollback_to = String::new();
                    "rollback-retried".clone_into(&mut state.last_result);
                    return self.save_state(&state);
                }
                Err(e) => Some(join([configure, Some(e)])),
            }
        } else {
            state.rollback_to = String::new();
            None
        };
        let work = self.check_release(&key, &installed, &mut state);
        state.unreached = match state.last_result.as_str() {
            "manifest-failed" | "download-failed" => state.unreached.saturating_add(1),
            _ => 0,
        };
        let work = if let Some(retry) = retry {
            if matches!(
                state.last_result.as_str(),
                "failed-version-skipped" | "up-to-date"
            ) {
                "rollback-failed".clone_into(&mut state.last_result);
            }
            if state.last_result == "installed" {
                Ok(())
            } else {
                Err(join([Some(retry), work.err()]))
            }
        } else {
            match work {
                Err(e) if (1..UNREACHED_ROUNDS).contains(&state.unreached) => {
                    tracing::warn!(err = e, "nothing fetched, the next round asks again");
                    Ok(())
                }
                work => work,
            }
        };
        tracing::info!(
            result = %state.last_result,
            installed = %state.installed_version,
            "release round by the Rust updater"
        );
        let saved = self.save_state(&state);
        match (work, saved) {
            (Ok(()), Ok(())) => Ok(()),
            (work, saved) => Err(join([work.err(), saved.err()])),
        }
    }

    fn fetch(&self, url: &str, max: u64) -> Result<Vec<u8>, String> {
        let body = self.http.open(url, 0, max)?;
        if body.status != 200 {
            return Err(format!("HTTP {}", body.status));
        }
        let mut data = Vec::new();
        body.reader
            .take(max + 1)
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
        if data.len() as u64 > max {
            return Err("release response exceeds size limit".to_owned());
        }
        Ok(data)
    }

    fn fetch_signed(
        &self,
        manifest: &str,
        signature: &str,
        key: &VerifyingKey,
    ) -> Result<Manifest, String> {
        let raw = self.fetch(manifest, MAX_MANIFEST_BYTES)?;
        let sig = self.fetch(signature, MAX_SIGNATURE_BYTES)?;
        tp_update::verify(&raw, &sig, key)
    }

    fn fetch_manifest(&self, key: &VerifyingKey) -> Result<(Manifest, usize), String> {
        let mut all = Vec::new();
        for (i, source) in self.sources.iter().enumerate() {
            match self.fetch_signed(&source.manifest, &source.signature, key) {
                Ok(m) => return Ok((m, i)),
                Err(e) => all.push(Some(e)),
            }
        }
        Err(format!("all signed manifest sources failed: {}", join(all)))
    }

    /// Three minutes after the phone asked for an update, an older manifest
    /// (a mirror not caught up yet) is asked again.
    fn signal_deadline(&self) -> Option<SystemTime> {
        let modified = fs::metadata(&self.paths.signal).ok()?.modified().ok()?;
        let age = self.clock.now().duration_since(modified).ok()?;
        (age < SIGNAL_WINDOW).then(|| modified + SIGNAL_WINDOW)
    }

    fn check_release(
        &self,
        key: &VerifyingKey,
        installed: &str,
        state: &mut State,
    ) -> Result<(), String> {
        let deadline = self.signal_deadline();
        loop {
            let (m, source) = match self.fetch_manifest(key) {
                Ok(found) => found,
                Err(e) => {
                    "manifest-failed".clone_into(&mut state.last_result);
                    return Err(e);
                }
            };
            if m.version == state.failed_version {
                "failed-version-skipped".clone_into(&mut state.last_result);
                return Ok(());
            }
            if release::compare(&m.version, installed).is_le() {
                if deadline.is_some_and(|d| self.clock.now() + SIGNAL_RETRY <= d) {
                    self.clock.sleep(SIGNAL_RETRY)?;
                    continue;
                }
                "up-to-date".clone_into(&mut state.last_result);
                return Ok(());
            }
            if tp_update::rollout_bucket(&self.fingerprint()) >= m.rollout {
                "rollout-skipped".clone_into(&mut state.last_result);
                return Ok(());
            }
            return self.install(key, &m, source, installed, state);
        }
    }

    fn install(
        &self,
        key: &VerifyingKey,
        m: &Manifest,
        source: usize,
        installed: &str,
        state: &mut State,
    ) -> Result<(), String> {
        self.cache_previous(key, installed);
        let back = if !state.rollback_to.is_empty() && self.cached(&state.rollback_to).is_file() {
            state.rollback_to.clone()
        } else {
            installed.to_owned()
        };
        let package = match self.download_with_fallback(key, m, source) {
            Ok(p) => p,
            Err(e) => {
                "download-failed".clone_into(&mut state.last_result);
                return Err(e);
            }
        };
        if let Err(e) = self
            .runner
            .run("apt-get", &[&APT_WAIT[..], &["update"]].concat())
        {
            "apt-update-failed".clone_into(&mut state.last_result);
            return Err(e);
        }
        let started = self.clock.now();
        let package_arg = package.to_string_lossy().into_owned();
        let args = [
            &APT_WAIT[..],
            &APT_CONF[..],
            // For Debian 0.48.2 is older than 0.481; what is newer was decided above.
            &["-y", "install", "--allow-downgrades", &package_arg],
        ]
        .concat();
        // Not cut off at the end of the round: a package left half way would be given up.
        let installing = self.runner.repair("apt-get", &args);
        self.runner.installed();
        // Asked also when apt ran out of time: what it has done decides.
        let status = self.runner.repair("dpkg-query", &STANDING);
        // apt fails as well when only another package is broken.
        if let Err(e) = installing
            && status.as_deref() != Ok(&format!("ii |{}", m.version))
        {
            if status.as_deref() == Ok(&format!("ii |{installed}"))
                || (!state.rollback_to.is_empty()
                    && status.as_deref().is_ok_and(|s| {
                        s.split_once('|')
                            .is_some_and(|(_, version)| version == installed)
                    }))
            {
                // apt stopped before it touched the old package: try again later.
                // One cut off in another package refuses until that is finished.
                if e.contains("dpkg --configure -a") {
                    let _ = self.runner.repair("dpkg", &["--configure", "-a"]);
                }
                state.last_result = match lock_holder(&e) {
                    // A package manager left open on the board (Synaptic):
                    // named, so the lab journal says who to close.
                    Some(holder) => format!("dpkg-busy:{holder}"),
                    None => "install-failed".to_owned(),
                };
                return Err(e);
            }
            state.failed_version.clone_from(&m.version);
            "install-rollback".clone_into(&mut state.last_result);
            let configure = self.runner.repair("dpkg", &["--configure", "-a"]).err();
            let rollback = self.rollback(&back).err();
            state.rollback_to = if rollback.is_some() {
                back
            } else {
                String::new()
            };
            return Err(join([Some(e), configure, rollback]));
        }
        if let Err(e) = self.check_health(&m.version, started) {
            state.failed_version.clone_from(&m.version);
            "rollback".clone_into(&mut state.last_result);
            let _ = fs::remove_file(&package);
            let rollback = self.rollback(&back).err();
            state.rollback_to = if rollback.is_some() {
                back
            } else {
                String::new()
            };
            return Err(join([Some(format!("health check: {e}")), rollback]));
        }
        state.installed_version.clone_from(&m.version);
        state.rollback_to = String::new();
        "installed".clone_into(&mut state.last_result);
        self.prune();
        Ok(())
    }

    fn cached(&self, version: &str) -> PathBuf {
        self.paths
            .cache
            .join(format!("tahtapilot_{version}_amd64.deb"))
    }

    fn rollback(&self, installed: &str) -> Result<(), String> {
        let previous = self.cached(installed);
        if !previous.is_file() {
            return Err("previous package unavailable".to_owned());
        }
        let previous = previous.to_string_lossy().into_owned();
        let args = [
            &APT_WAIT[..],
            &APT_CONF[..],
            &["-y", "--allow-downgrades", "install", &previous],
        ]
        .concat();
        self.runner.repair("apt-get", &args).map(drop).or_else(|e| {
            // As after an install: another package may be the broken one.
            let status = self.runner.repair("dpkg-query", &STANDING);
            let back = status.is_ok_and(|status| status == format!("ii |{installed}"));
            if back { Ok(()) } else { Err(e) }
        })
    }

    /// Keeps the installed release's package for a rollback, from a source
    /// that still has its signed manifest.
    fn cache_previous(&self, key: &VerifyingKey, installed: &str) {
        if !release::is_release(installed) || self.cached(installed).exists() {
            return;
        }
        for source in &self.sources {
            let Some((manifest, signature)) = source.release_manifest(&format!("v{installed}"))
            else {
                continue;
            };
            let Ok(m) = self.fetch_signed(&manifest, &signature, key) else {
                continue;
            };
            if m.version == installed && self.download(&source.package(&m), &m).is_ok() {
                return;
            }
        }
    }

    fn check_health(&self, want: &str, started: SystemTime) -> Result<(), String> {
        #[derive(Deserialize)]
        struct Status {
            #[serde(default)]
            version: String,
            #[serde(default)]
            at: i64,
        }
        let started = started
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
        // Not by the time of day: the board may sleep in between, and a good
        // release would be taken back.
        let mut waited = Duration::ZERO;
        loop {
            let active = self
                .runner
                .repair("systemctl", &["is-active", "tahtapilotd"])
                .is_ok_and(|out| out.trim() == "active");
            let reported = active
                && fs::read(&self.paths.status)
                    .ok()
                    .and_then(|raw| serde_json::from_slice::<Status>(&raw).ok())
                    .is_some_and(|s| s.version == want && s.at >= started);
            if reported {
                return Ok(());
            }
            waited += HEALTH_POLL;
            if waited >= HEALTH_TIMEOUT {
                return Err("updated daemon did not report healthy version within 90s".to_owned());
            }
            self.clock.sleep(HEALTH_POLL)?;
        }
    }

    /// Drops stale partial downloads and all but the two newest packages.
    fn prune(&self) {
        let Ok(entries) = fs::read_dir(&self.paths.cache) else {
            return;
        };
        let mut packages = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(meta) = entry.metadata() else { continue };
            if name.ends_with(".deb.part") {
                if meta.is_file() {
                    let _ = fs::remove_file(entry.path());
                }
                continue;
            }
            if meta.is_file() && name.starts_with("tahtapilot_") && name.ends_with("_amd64.deb") {
                packages.push((meta.modified().unwrap_or(UNIX_EPOCH), entry.path()));
            }
        }
        packages.sort_by_key(|p| std::cmp::Reverse(p.0));
        for (_, path) in packages.iter().skip(2) {
            let _ = fs::remove_file(path);
        }
    }

    fn download_with_fallback(
        &self,
        key: &VerifyingKey,
        m: &Manifest,
        source: usize,
    ) -> Result<PathBuf, String> {
        let mut failures = Vec::new();
        for (i, origin) in self.sources.iter().enumerate().skip(source) {
            let target = if i == source {
                m.clone()
            } else {
                match self.fetch_signed(&origin.manifest, &origin.signature, key) {
                    Ok(t) if t.version == m.version && t.sha256 == m.sha256 && t.size == m.size => {
                        t
                    }
                    Ok(_) => {
                        failures.push(Some("mirror manifest differs".to_owned()));
                        continue;
                    }
                    Err(e) => {
                        failures.push(Some(e));
                        continue;
                    }
                }
            };
            match self.download(&origin.package(&target), &target) {
                Ok(path) => return Ok(path),
                Err(e) => failures.push(Some(e)),
            }
        }
        Err(format!("all release packages failed: {}", join(failures)))
    }

    /// Downloads into `<deb>.part`, resuming one left by an earlier round,
    /// and keeps it only when size and SHA-256 match the manifest. A part that
    /// the server cannot go on from is dropped, so the next try starts anew.
    fn download(&self, url: &str, m: &Manifest) -> Result<PathBuf, String> {
        let done = self.paths.cache.join(&m.deb);
        if valid_package(&done, m).is_ok() {
            return Ok(done);
        }
        let _ = fs::remove_file(&done);
        let partial = self.paths.cache.join(format!("{}.part", m.deb));
        let mut offset = fs::metadata(&partial).map_or(0, |meta| meta.len());
        if offset >= m.size() {
            let _ = fs::remove_file(&partial);
            offset = 0;
        }
        let body = self.http.open(url, offset, m.size() - offset)?;
        match body.status {
            206 => {
                let want = format!("bytes {offset}-");
                if offset == 0
                    || !body
                        .content_range
                        .as_deref()
                        .is_some_and(|r| r.starts_with(&want))
                {
                    let _ = fs::remove_file(&partial);
                    return Err("unexpected package content range".to_owned());
                }
            }
            200 => offset = 0,
            other => {
                if other == 416 {
                    let _ = fs::remove_file(&partial);
                }
                return Err(format!("package HTTP {other}"));
            }
        }
        let mut file = open_partial(&partial, offset > 0).map_err(|e| e.to_string())?;
        io::copy(&mut body.reader.take(m.size() - offset + 1), &mut file)
            .map_err(|e| e.to_string())?;
        file.flush().map_err(|e| e.to_string())?;
        drop(file);
        if let Err(e) = valid_package(&partial, m) {
            let _ = fs::remove_file(&partial);
            return Err(e);
        }
        fs::rename(&partial, &done).map_err(|e| e.to_string())?;
        Ok(done)
    }
}

/// The program apt waited for, from "held by process N (name)"; a plain
/// name only, since it ends up in the state file.
pub fn lock_holder(apt_error: &str) -> Option<&str> {
    let (_, rest) = apt_error.split_once("held by process ")?;
    let (_, rest) = rest.split_once(" (")?;
    let (name, _) = rest.split_once(')')?;
    let plain = !name.is_empty()
        && name.len() <= 32
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    plain.then_some(name)
}

fn valid_package(path: &Path, m: &Manifest) -> Result<(), String> {
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let size = file.metadata().map_err(|e| e.to_string())?.len();
    if size != m.size() {
        return Err(format!("package size mismatch: {size}"));
    }
    let mut hash = Sha256::new();
    let mut buf = vec![0; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    if tp_protocol::hex_lower(&hash.finalize()) != m.sha256 {
        return Err("package SHA-256 mismatch".to_owned());
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests;
