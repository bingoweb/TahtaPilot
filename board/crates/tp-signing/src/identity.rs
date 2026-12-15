//! The board's long-lived Ed25519 identity file (Go: `internal/identity`).
//!
//! The identity is written to disk before it is ever sent to the server, so a
//! crash during enrolment retries with the same key. The file format is
//! shared byte for byte with the Go service, so a board keeps its identity
//! when the Rust service replaces it (ROADMAP 5.7) and after a rollback.

use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;
use std::time::SystemTime;

use base64::Engine as _;
use base64::alphabet;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::engine::{GeneralPurpose, GeneralPurposeConfig};
use ed25519_dalek::{SigningKey, VerifyingKey};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

const FILE_VERSION: i64 = 1;

/// Go's `base64.StdEncoding`: padded, and lenient about the unused bits.
const STD_LENIENT: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_allow_trailing_bits(true),
);
const STD: GeneralPurpose = GeneralPurpose::new(&alphabet::STANDARD, GeneralPurposeConfig::new());

#[derive(Debug)]
pub enum IdentityError {
    Io(io::Error),
    Parse(String),
    Version(i64),
    CorruptSeed,
    Random(String),
    Clock(String),
}

impl std::fmt::Display for IdentityError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "identity file: {e}"),
            Self::Parse(e) => write!(f, "parse identity: {e}"),
            Self::Version(v) => write!(f, "unsupported identity version {v}"),
            Self::CorruptSeed => f.write_str("identity seed is corrupt"),
            Self::Random(e) => write!(f, "generate ed25519 key: {e}"),
            Self::Clock(e) => write!(f, "system clock out of range: {e}"),
        }
    }
}

impl std::error::Error for IdentityError {}

impl From<io::Error> for IdentityError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// Go's zero `time.Time`, written when a file had no `createdAt`.
fn go_zero_time() -> Timestamp {
    "0001-01-01T00:00:00Z"
        .parse()
        .expect("year 1 is inside jiff's range")
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileFormat {
    version: i64,
    seed: Zeroizing<String>,
    #[serde(default = "go_zero_time")]
    created_at: Timestamp,
}

/// A board's signing key.
pub struct Identity {
    pub key: SigningKey,
    pub created_at: Timestamp,
}

impl Identity {
    /// A fresh identity in memory.
    ///
    /// # Errors
    /// [`IdentityError::Random`] when the system has no randomness,
    /// [`IdentityError::Clock`] when the time is outside the supported range.
    pub fn generate(now: SystemTime) -> Result<Self, IdentityError> {
        let created_at =
            Timestamp::try_from(now).map_err(|e| IdentityError::Clock(e.to_string()))?;
        let mut seed = Zeroizing::new([0u8; 32]);
        getrandom::fill(seed.as_mut()).map_err(|e| IdentityError::Random(e.to_string()))?;
        Ok(Self {
            key: SigningKey::from_bytes(&seed),
            created_at,
        })
    }

    #[must_use]
    pub fn public(&self) -> VerifyingKey {
        self.key.verifying_key()
    }

    /// The raw public key, base64url without padding.
    #[must_use]
    pub fn public_key_base64(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.public().to_bytes())
    }

    /// A short, log-safe identifier: the first 8 hex characters of sha256(pub).
    #[must_use]
    pub fn fingerprint(&self) -> String {
        let mut hex = tp_protocol::hex_lower(&Sha256::digest(self.public().to_bytes()));
        hex.truncate(8);
        hex
    }

    /// Reads an identity file. A missing file is `IdentityError::Io` with
    /// `io::ErrorKind::NotFound`.
    ///
    /// # Errors
    /// Read, parse (including a bad `createdAt`, as Go), version and seed failures.
    pub fn load(path: &Path) -> Result<Self, IdentityError> {
        let data = Zeroizing::new(fs::read(path)?);
        let file: FileFormat =
            serde_json::from_slice(&data).map_err(|e| IdentityError::Parse(e.to_string()))?;
        if file.version != FILE_VERSION {
            return Err(IdentityError::Version(file.version));
        }
        let decoded = Zeroizing::new(
            STD_LENIENT
                .decode(file.seed.as_bytes())
                .map_err(|_| IdentityError::CorruptSeed)?,
        );
        let seed: &[u8; 32] = decoded
            .as_slice()
            .try_into()
            .map_err(|_| IdentityError::CorruptSeed)?;
        Ok(Self {
            key: SigningKey::from_bytes(seed),
            created_at: file.created_at,
        })
    }

    /// Writes the identity atomically with mode 0600, in the exact bytes
    /// Go's `identity.Save` writes.
    ///
    /// # Errors
    /// Any I/O failure; the previous file then stays as it was.
    pub fn save(&self, path: &Path) -> Result<(), IdentityError> {
        let file = FileFormat {
            version: FILE_VERSION,
            seed: Zeroizing::new(STD.encode(self.key.to_bytes())),
            created_at: self.created_at,
        };
        let data = Zeroizing::new(
            serde_json::to_vec_pretty(&file).map_err(|e| IdentityError::Parse(e.to_string()))?,
        );
        write_file_atomic(path, &data, 0o600)?;
        Ok(())
    }

    /// Loads the identity at `path`, creating and saving a new one when none
    /// exists. A corrupt file is an error, never silently replaced.
    ///
    /// # Errors
    /// As [`Identity::load`], [`Identity::generate`] and [`Identity::save`].
    pub fn load_or_create(path: &Path, now: SystemTime) -> Result<(Self, bool), IdentityError> {
        match Self::load(path) {
            Ok(id) => Ok((id, false)),
            Err(IdentityError::Io(e)) if e.kind() == io::ErrorKind::NotFound => {
                let id = Self::generate(now)?;
                id.save(path)?;
                Ok((id, true))
            }
            Err(e) => Err(e),
        }
    }
}

/// Writes `data` to a new file beside `path`, syncs it, renames it over `path`
/// and syncs the directory (Unix), as Go's `identity.WriteFileAtomic`. The
/// file gets exactly `mode`, whatever the process umask (Go chmods too).
///
/// # Errors
/// Any I/O failure; the temporary file is removed.
pub fn write_file_atomic(path: &Path, data: &[u8], mode: u32) -> io::Result<()> {
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    create_private_dir(dir)?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::other("path has no file name"))?;
    let suffix = getrandom::u64().map_err(io::Error::other)?;
    let tmp = dir.join(format!(".tmp-{}-{suffix:016x}", name.to_string_lossy()));

    let result = (|| {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        private_file(&mut options);
        let mut file = options.open(&tmp)?;
        file.write_all(data)?;
        set_mode(&file, mode)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result?;
    sync_dir(dir);
    Ok(())
}

#[cfg(unix)]
fn create_private_dir(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt as _;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
}

#[cfg(not(unix))]
fn create_private_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)
}

/// Creates the temporary file 0600 from the start, like Go's `os.CreateTemp`,
/// so the seed is never readable by others before `set_mode` runs.
#[cfg(unix)]
fn private_file(options: &mut OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt as _;
    options.mode(0o600);
}

#[cfg(not(unix))]
fn private_file(_: &mut OpenOptions) {}

#[cfg(unix)]
fn set_mode(file: &fs::File, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    file.set_permissions(fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "same signature as the Unix version"
)]
fn set_mode(_: &fs::File, _: u32) -> io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn sync_dir(dir: &Path) {
    if let Ok(d) = fs::File::open(dir) {
        let _ = d.sync_all();
    }
}

#[cfg(not(unix))]
fn sync_dir(_: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tp-signing-{name}-{:016x}",
            getrandom::u64().unwrap()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fixture() -> std::path::PathBuf {
        crate::contracts_dir().join("fixtures/signing/identity.json")
    }

    #[test]
    fn loads_the_go_identity_fixture() {
        let id = Identity::load(&fixture()).unwrap();
        assert_eq!(
            id.public_key_base64(),
            "A6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg"
        );
        assert_eq!(id.fingerprint(), "56475aa7");
        assert_eq!(id.created_at.to_string(), "2026-12-15T09:00:00Z");
    }

    /// The fixture is what Go's `identity.Save` wrote; Rust must write the
    /// same bytes, so either service can read the other's file.
    #[test]
    fn saves_the_same_bytes_as_go() {
        let dir = temp_dir("golden");
        let path = dir.join("identity.json");
        Identity::load(&fixture()).unwrap().save(&path).unwrap();
        assert_eq!(fs::read(&path).unwrap(), fs::read(fixture()).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn go_lenient_seed_and_missing_time() {
        let dir = temp_dir("lenient");
        let path = dir.join("identity.json");
        // Same seed as the fixture, but the last character carries non-zero
        // unused bits ("H" → "J"): Go's StdEncoding accepts it.
        fs::write(&path, r#"{"version":1,"seed":"AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=","createdAt":"2026-12-15T09:00:00Z"}"#.replace("Hh8=", "Hh9=")).unwrap();
        let id = Identity::load(&path).unwrap();
        assert_eq!(id.fingerprint(), "56475aa7");
        fs::write(
            &path,
            r#"{"version":1,"seed":"AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8="}"#,
        )
        .unwrap();
        assert_eq!(
            Identity::load(&path).unwrap().created_at.to_string(),
            "0001-01-01T00:00:00Z"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn load_or_create_is_stable_and_round_trips() {
        let dir = temp_dir("stable");
        let path = dir.join("state").join("identity.json");
        let now = UNIX_EPOCH + Duration::new(1_797_325_200, 123_000_000);
        let (first, created) = Identity::load_or_create(&path, now).unwrap();
        assert!(created);
        assert_eq!(first.created_at.to_string(), "2026-12-15T09:00:00.123Z");
        let (second, created) = Identity::load_or_create(&path, UNIX_EPOCH).unwrap();
        assert!(!created);
        assert_eq!(first.key.to_bytes(), second.key.to_bytes());
        assert_eq!(second.created_at, first.created_at);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&path), 0o600);
            assert_eq!(mode(path.parent().unwrap()), 0o700);
        }
        let leftovers = fs::read_dir(path.parent().unwrap()).unwrap().count();
        assert_eq!(leftovers, 1, "no temporary file stays behind");
        fs::remove_dir_all(dir).unwrap();
    }

    /// A service runs with `UMask=0007`, yet files the session reads must be
    /// 0644: the mode is set after creation, as Go's `Chmod`.
    #[cfg(unix)]
    #[test]
    fn mode_ignores_the_umask() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = temp_dir("umask");
        let path = dir.join("status.json");
        write_file_atomic(&path, b"{}", 0o666).unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o666
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn corrupt_files_are_errors_never_replaced() {
        let dir = temp_dir("corrupt");
        let path = dir.join("identity.json");
        let seed = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=";
        for (text, version) in [
            (
                r#"{"version":1,"seed":"AAAA","createdAt":"2026-12-15T09:00:00Z"}"#.to_owned(),
                None,
            ),
            (
                format!(r#"{{"version":2,"seed":"{seed}","createdAt":"2026-12-15T09:00:00Z"}}"#),
                Some(2),
            ),
            (
                format!(r#"{{"version":1,"seed":"{seed}","createdAt":"now"}}"#),
                None,
            ),
            ("not json".to_owned(), None),
        ] {
            fs::write(&path, &text).unwrap();
            let err = Identity::load_or_create(&path, SystemTime::now())
                .err()
                .unwrap();
            match (err, version) {
                (IdentityError::Version(v), Some(want)) => assert_eq!(v, want),
                (IdentityError::CorruptSeed | IdentityError::Parse(_), None) => {}
                (other, _) => panic!("{text}: {other}"),
            }
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
