//! The signed manifest, and the key it is signed with.

use std::{
    fs,
    io::Write as _,
    path::{Path, PathBuf},
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::SigningKey;
use serde_json::value::{RawValue, to_raw_value};
use sha2::{Digest as _, Sha256};
use tp_update::{Asset, Manifest};

/// Writes a new private seed to `path` and returns the public key.
pub fn keygen(path: &Path) -> Result<String, String> {
    let mut seed = [0; 32];
    getrandom::fill(&mut seed).map_err(|e| e.to_string())?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options
        .open(path)
        .and_then(|mut f| f.write_all(URL_SAFE_NO_PAD.encode(seed).as_bytes()))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let public = SigningKey::from_bytes(&seed).verifying_key();
    Ok(URL_SAFE_NO_PAD.encode(public.to_bytes()))
}

fn signing_key(encoded: &str) -> Result<SigningKey, String> {
    URL_SAFE_NO_PAD
        .decode(encoded)
        .ok()
        .and_then(|seed| <[u8; 32]>::try_from(seed).ok())
        .map(|seed| SigningKey::from_bytes(&seed))
        .ok_or_else(|| "invalid release signing key".to_owned())
}

/// The size and SHA-256 of `path`, which must be called `name`.
fn describe(path: &Path, name: &str) -> Result<Asset, String> {
    if path.file_name().is_none_or(|n| n != name) {
        return Err(format!("{} should be called {name}", path.display()));
    }
    let body = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Asset {
        file: name.to_owned(),
        sha256: tp_protocol::hex_lower(&Sha256::digest(&body)),
        size: body.len() as u64,
    })
}

fn raw(asset: &Asset) -> Result<Box<RawValue>, String> {
    to_raw_value(asset).map_err(|e| e.to_string())
}

pub struct Files {
    pub deb: PathBuf,
    pub server: PathBuf,
    pub web: PathBuf,
}

/// Writes `manifest.json` and `manifest.json.sig` into `out`. Both are read
/// back the way the updaters do, so nothing they refuse is ever published.
pub fn sign(
    seed: &str,
    files: &Files,
    version: &str,
    commit: &str,
    now: jiff::Timestamp,
    out: &Path,
) -> Result<(), String> {
    let key = signing_key(seed)?;
    let (server_file, web_file) = (
        tp_update::server_file(version),
        tp_update::web_file(version),
    );
    let deb = describe(&files.deb, &format!("tahtapilot_{version}_amd64.deb"))?;
    let size = i64::try_from(deb.size).map_err(|e| e.to_string())?;
    let at = format!("{now:.0}");
    let mut m = Manifest::new(version, commit, &deb.sha256, size, &at);
    m.server = Some(raw(&describe(&files.server, &server_file)?)?);
    m.web = Some(raw(&describe(&files.web, &web_file)?)?);
    let mut json = serde_json::to_vec(&m).map_err(|e| e.to_string())?;
    json.push(b'\n');
    let signature = tp_update::sign(&key, &json);

    let read = tp_update::verify(&json, signature.as_bytes(), &key.verifying_key())?;
    tp_update::asset(read.server.as_deref(), &server_file)?;
    tp_update::asset(read.web.as_deref(), &web_file)?;

    fs::create_dir_all(out)
        .and_then(|()| fs::write(out.join("manifest.json"), json))
        .and_then(|()| fs::write(out.join("manifest.json.sig"), signature))
        .map_err(|e| format!("{}: {e}", out.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMIT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    struct Release {
        dir: tempfile::TempDir,
        seed: String,
        public: String,
        files: Files,
    }

    fn release() -> Release {
        let dir = tempfile::tempdir().unwrap();
        let seed_file = dir.path().join("signing.seed");
        let public = keygen(&seed_file).unwrap();
        let file = |name: &str| {
            let path = dir.path().join(name);
            fs::write(&path, format!("bytes of {name}")).unwrap();
            path
        };
        let files = Files {
            deb: file("tahtapilot_0.023_amd64.deb"),
            server: file("tahtapilot-server_0.023_linux_amd64"),
            web: file("tahtapilot-web_0.023.tar.gz"),
        };
        let seed = fs::read_to_string(&seed_file).unwrap();
        Release {
            dir,
            seed,
            public,
            files,
        }
    }

    impl Release {
        fn sign(&self, version: &str, commit: &str) -> Result<(), String> {
            let now = "2026-10-30T11:00:00.75Z".parse().unwrap();
            let out = self.dir.path().join("out");
            sign(&self.seed, &self.files, version, commit, now, &out)
        }

        fn out(&self, name: &str) -> Vec<u8> {
            fs::read(self.dir.path().join("out").join(name)).unwrap()
        }
    }

    #[test]
    fn a_new_key_stays_in_its_file() {
        let r = release();
        assert_ne!(r.seed, r.public);
        assert_eq!((r.seed.len(), r.public.len()), (43, 43));
        assert!(tp_update::parse_release_key(r.public.as_bytes()).is_ok());
        let path = r.dir.path().join("signing.seed");
        assert!(keygen(&path).is_err(), "never over an existing key");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn the_updaters_accept_what_is_signed() {
        let r = release();
        r.sign("0.023", COMMIT).unwrap();
        let key = tp_update::parse_release_key(r.public.as_bytes()).unwrap();
        let (json, sig) = (r.out("manifest.json"), r.out("manifest.json.sig"));
        let m = tp_update::verify(&json, &sig, &key).unwrap();
        let deb = b"bytes of tahtapilot_0.023_amd64.deb";
        assert_eq!(m.size(), deb.len() as u64);
        assert_eq!(m.sha256, tp_protocol::hex_lower(&Sha256::digest(deb)));
        assert_eq!((m.version.as_str(), m.rollout), ("0.023", 100));
        assert_eq!(m.published_at, "2026-10-30T11:00:00Z");
        let web = tp_update::asset(m.web.as_deref(), "tahtapilot-web_0.023.tar.gz").unwrap();
        let body = b"bytes of tahtapilot-web_0.023.tar.gz";
        assert_eq!(web.sha256, tp_protocol::hex_lower(&Sha256::digest(body)));
        let changed = String::from_utf8(json)
            .unwrap()
            .replace("web_0.023", "web_0.024");
        assert!(tp_update::verify(changed.as_bytes(), &sig, &key).is_err());
    }

    #[test]
    fn a_wrong_release_is_not_signed() {
        let mut r = release();
        assert!(r.sign("0.023", "main").is_err(), "not a commit");
        assert!(r.sign("0.024", COMMIT).is_err(), "another version's files");
        fs::write(&r.files.web, "").unwrap();
        assert!(r.sign("0.023", COMMIT).is_err(), "an empty file");
        fs::write(&r.files.web, "page").unwrap();
        r.seed.push('A');
        assert!(r.sign("0.023", COMMIT).is_err(), "a damaged key");
        assert!(!r.dir.path().join("out").exists());
    }
}
