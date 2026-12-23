//! The material vault (`<state>/vault`, Go: `material.go`): files the phone
//! sent, named `<materialId>.<ext>`, readable by the desktop agent (0755
//! directory, 0644 files), kept seven days and at most 4 GiB. Partial
//! downloads live in `.part/` until their SHA-256 matches; the agent can open
//! only the one whose name it was told (0711, ADR 0057). Model 2
//! opens every file in its own program, so nothing is converted.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tp_protocol::v2::{FILM_EXTENSION, MATERIAL_EXTENSIONS};

pub const RETENTION: Duration = Duration::from_hours(7 * 24);
pub const MAX_BYTES: u64 = 4 * 1024 * 1024 * 1024;
/// A partial download untouched this long was abandoned.
pub const PART_RETENTION: Duration = Duration::from_hours(24);

pub struct Vault {
    dir: PathBuf,
}

impl Vault {
    #[must_use]
    pub fn new(state_dir: &Path) -> Self {
        Self {
            dir: state_dir.join("vault"),
        }
    }

    #[cfg(test)]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The final path of a material; `ext` is one of the schema's extensions.
    #[must_use]
    pub fn path(&self, material_id: &str, ext: &str) -> PathBuf {
        self.dir.join(format!("{material_id}.{ext}"))
    }

    #[must_use]
    pub fn part(&self, material_id: &str) -> PathBuf {
        self.dir.join(".part").join(material_id)
    }

    /// The stored file of a material, whatever its extension.
    #[must_use]
    pub fn find(&self, material_id: &str) -> Option<PathBuf> {
        MATERIAL_EXTENSIONS
            .iter()
            .chain(&[FILM_EXTENSION])
            .map(|ext| self.path(material_id, ext))
            .find(|p| std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_file()))
    }

    /// Creates the vault and its `.part` directory with their modes.
    ///
    /// # Errors
    /// Any I/O failure.
    pub fn prepare(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(self.dir.join(".part"))?;
        set_mode(&self.dir, 0o755)?;
        set_mode(&self.dir.join(".part"), 0o711)
    }

    /// Removes files older than [`RETENTION`] and partial downloads older
    /// than [`PART_RETENTION`], then the oldest files until everything,
    /// partial downloads included, fits [`MAX_BYTES`]. A file that cannot be
    /// removed is logged and skipped.
    ///
    /// # Errors
    /// When the vault cannot be listed.
    pub fn sweep(&self, now: SystemTime) -> std::io::Result<()> {
        self.sweep_to(now, MAX_BYTES)
    }

    fn sweep_to(&self, now: SystemTime, max: u64) -> std::io::Result<()> {
        let parts = self.dir.join(".part");
        let mut total = 0u64;
        for (modified, size, path) in files(&parts)? {
            if age(now, modified) > PART_RETENTION {
                remove(&path);
            } else {
                total += size;
            }
        }
        let mut kept = Vec::new();
        for (modified, size, path) in files(&self.dir)? {
            if age(now, modified) > RETENTION {
                remove(&path);
            } else {
                total += size;
                kept.push((modified, size, path));
            }
        }
        kept.sort();
        for (_, size, path) in kept {
            if total <= max {
                break;
            }
            if remove(&path) {
                total -= size;
            }
        }
        Ok(())
    }
}

fn age(now: SystemTime, then: SystemTime) -> Duration {
    now.duration_since(then).unwrap_or_default()
}

/// Regular files directly in `dir` with their time and size; a missing
/// directory has none.
fn files(dir: &Path) -> std::io::Result<Vec<(SystemTime, u64, PathBuf)>> {
    let entries = match std::fs::read_dir(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        r => r?,
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.file_type().is_file() {
            continue;
        }
        if let Ok(modified) = meta.modified() {
            out.push((modified, meta.len(), entry.path()));
        }
    }
    Ok(out)
}

fn remove(path: &Path) -> bool {
    match std::fs::remove_file(path) {
        Ok(()) => true,
        Err(e) => {
            tracing::warn!(err = %e, "vault file not removed");
            false
        }
    }
}

#[cfg(unix)]
pub fn set_mode(path: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
#[expect(clippy::unnecessary_wraps, reason = "same signature as on Unix")]
pub fn set_mode(_: &Path, _: u32) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs::{File, FileTimes};

    use super::*;

    fn file(path: &Path, size: usize, age: Duration) {
        std::fs::write(path, vec![0u8; size]).unwrap();
        let at = SystemTime::now() - age;
        File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_times(FileTimes::new().set_modified(at))
            .unwrap();
    }

    #[test]
    fn sweep_drops_old_then_oldest() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::new(dir.path());
        vault.prepare().unwrap();
        let id = |n: u8| format!("{}{n}", "A".repeat(21));
        file(&vault.path(&id(1), "pdf"), 10, Duration::from_hours(8 * 24));
        file(&vault.path(&id(2), "pdf"), 10, Duration::from_hours(3));
        file(&vault.path(&id(3), "mp4"), 10, Duration::from_hours(2));
        file(&vault.path(&id(4), "png"), 10, Duration::from_hours(1));
        file(&vault.part(&id(5)), 999, Duration::from_hours(25));
        file(&vault.part(&id(6)), 5, Duration::from_hours(1));
        vault.sweep_to(SystemTime::now(), 30).unwrap();
        assert_eq!(vault.find(&id(1)), None, "older than seven days");
        assert_eq!(vault.find(&id(2)), None, "oldest over the cap");
        assert_eq!(vault.find(&id(3)), Some(vault.path(&id(3), "mp4")));
        assert!(vault.find(&id(4)).is_some());
        assert!(
            !std::fs::exists(vault.part(&id(5))).unwrap(),
            "an abandoned partial download goes"
        );
        assert!(
            std::fs::exists(vault.part(&id(6))).unwrap(),
            "a recent one stays and counts toward the cap"
        );
    }

    #[test]
    fn find_ignores_other_names() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::new(dir.path());
        vault.prepare().unwrap();
        let id = "TWF0ZXJpYWxNYXRlcmlhbA";
        std::fs::write(vault.dir().join(format!("{id}.exe")), b"x").unwrap();
        assert_eq!(vault.find(id), None);
        std::fs::create_dir(vault.path(id, "pdf")).unwrap();
        assert_eq!(vault.find(id), None, "a directory is not a file");
    }
}
