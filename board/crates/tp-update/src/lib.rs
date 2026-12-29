//! The signed release manifest: what `tp-release` writes, what the board's
//! and the server's updater check, and where they fetch it.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signature, Signer as _, SigningKey, Verifier as _, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use tp_protocol::release;

pub const MAX_MANIFEST_BYTES: u64 = 4096;
pub const MAX_SIGNATURE_BYTES: u64 = 256;
pub const MAX_PACKAGE_BYTES: u64 = 300 << 20;
pub const DEFAULT_REPO: &str = "bingoweb/tahtapilot-releases";

/// The signed release descriptor. `server` and `web` are for the server's
/// updater, which reads them with `asset`; a board never looks inside, so
/// their form may change without it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub version: String,
    pub codename: String,
    pub tag: String,
    pub commit: String,
    pub deb: String,
    pub sha256: String,
    pub size: i64,
    pub rollout: i64,
    #[serde(rename = "publishedAt")]
    pub published_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<Box<RawValue>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web: Option<Box<RawValue>>,
}

impl Manifest {
    /// A release for every board, without server files.
    #[must_use]
    pub fn new(version: &str, commit: &str, sha256: &str, size: i64, published_at: &str) -> Self {
        Self {
            version: version.to_owned(),
            codename: release::codename(version).to_owned(),
            tag: format!("v{version}"),
            commit: commit.to_owned(),
            deb: format!("tahtapilot_{version}_amd64.deb"),
            sha256: sha256.to_owned(),
            size,
            rollout: 100,
            published_at: published_at.to_owned(),
            server: None,
            web: None,
        }
    }

    /// The package size, checked positive by `verify`.
    #[must_use]
    pub fn size(&self) -> u64 {
        u64::try_from(self.size).unwrap_or(0)
    }
}

/// One file of the server's part of a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    pub file: String,
    pub sha256: String,
    pub size: u64,
}

/// The server program's file name in a release.
#[must_use]
pub fn server_file(version: &str) -> String {
    format!("tahtapilot-server_{version}_linux_amd64")
}

/// The phone page's file name in a release.
#[must_use]
pub fn web_file(version: &str) -> String {
    format!("tahtapilot-web_{version}.tar.gz")
}

/// Reads `server` or `web`, which must name `file`.
///
/// # Errors
/// It is missing, or names something else.
pub fn asset(raw: Option<&RawValue>, file: &str) -> Result<Asset, String> {
    raw.and_then(|raw| serde_json::from_str::<Asset>(raw.get()).ok())
        .filter(|a| a.file == file && is_hex(&a.sha256, 64))
        .filter(|a| (1..=MAX_PACKAGE_BYTES).contains(&a.size))
        .ok_or_else(|| format!("release without a valid {file}"))
}

/// One line, optionally ending in a single `\n`.
fn release_line(raw: &[u8]) -> Option<&[u8]> {
    let line = raw.trim_suffix(b"\n");
    (!line.is_empty() && !line.iter().any(|b| matches!(b, b'\r' | b'\n'))).then_some(line)
}

fn canonical_base64(line: &[u8], len: usize) -> Option<Vec<u8>> {
    let decoded = URL_SAFE_NO_PAD.decode(line).ok()?;
    (decoded.len() == len && URL_SAFE_NO_PAD.encode(&decoded).as_bytes() == line).then_some(decoded)
}

/// Exactly one unpadded base64url Ed25519 public key.
///
/// # Errors
/// "release key missing" for anything else.
pub fn parse_release_key(raw: &[u8]) -> Result<VerifyingKey, String> {
    release_line(raw)
        .and_then(|line| canonical_base64(line, 32))
        .and_then(|key| VerifyingKey::from_bytes(&key.try_into().ok()?).ok())
        .ok_or_else(|| "release key missing".to_owned())
}

/// The signature line `verify` expects beside the exact bytes `raw`.
#[must_use]
pub fn sign(key: &SigningKey, raw: &[u8]) -> String {
    format!("{}\n", URL_SAFE_NO_PAD.encode(key.sign(raw).to_bytes()))
}

fn is_hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Checks the signature over the exact bytes, then the schema and fields.
///
/// # Errors
/// What was wrong; nothing is decoded before the signature holds.
pub fn verify(raw: &[u8], sig: &[u8], key: &VerifyingKey) -> Result<Manifest, String> {
    if raw.is_empty()
        || raw.len() as u64 > MAX_MANIFEST_BYTES
        || sig.is_empty()
        || sig.len() as u64 > MAX_SIGNATURE_BYTES
    {
        return Err("invalid release signature or manifest size".to_owned());
    }
    let line = release_line(sig).ok_or("signature line: invalid release key/signature line")?;
    let signature = canonical_base64(line, 64)
        .and_then(|s| Some(Signature::from_bytes(&s.try_into().ok()?)))
        .ok_or("invalid release signature")?;
    key.verify(raw, &signature)
        .map_err(|_| "invalid release signature".to_owned())?;
    let m: Manifest =
        serde_json::from_slice(raw).map_err(|e| format!("invalid release manifest: {e}"))?;
    let valid = release::is_release(&m.version)
        && m.codename == release::codename(&m.version)
        && m.tag == format!("v{}", m.version)
        && m.deb == format!("tahtapilot_{}_amd64.deb", m.version)
        && is_hex(&m.commit, 40)
        && is_hex(&m.sha256, 64)
        && m.size > 0
        && m.size() <= MAX_PACKAGE_BYTES
        && (0..=100).contains(&m.rollout);
    if !valid {
        return Err("invalid release manifest fields".to_owned());
    }
    m.published_at
        .parse::<jiff::Timestamp>()
        .map_err(|e| format!("invalid publishedAt: {e}"))?;
    Ok(m)
}

/// Staged delivery: FNV-1a of the board's id, stable across reboots.
#[must_use]
pub fn rollout_bucket(fingerprint: &[u8]) -> i64 {
    let mut hash: u32 = 0x811c_9dc5;
    for &b in fingerprint {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    i64::from(hash % 100)
}

/// One complete origin of manifest, signature and package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub manifest: String,
    pub signature: String,
    pub package_base: String,
    /// GitHub Releases keep each release under its tag.
    pub tag_dir: bool,
}

impl Source {
    #[must_use]
    pub fn package(&self, m: &Manifest) -> String {
        if self.tag_dir {
            format!("{}/{}/{}", self.package_base, m.tag, m.deb)
        } else {
            format!("{}/{}", self.package_base, m.deb)
        }
    }

    /// An older release's manifest and signature, where the origin keeps them.
    #[must_use]
    pub fn release_manifest(&self, tag: &str) -> Option<(String, String)> {
        self.tag_dir.then(|| {
            (
                format!("{}/{tag}/manifest.json", self.package_base),
                format!("{}/{tag}/manifest.json.sig", self.package_base),
            )
        })
    }
}

/// Where a GitHub repository (`owner/name`) keeps its release files.
///
/// # Errors
/// An invalid repository name.
pub fn releases(repo: &str) -> Result<String, String> {
    if valid_repo(repo) {
        Ok(format!("https://github.com/{repo}/releases"))
    } else {
        Err(format!("invalid release repository {repo:?}"))
    }
}

fn valid_repo(repo: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
    };
    repo.split_once('/')
        .is_some_and(|(owner, name)| part(owner) && part(name))
}

/// GitHub Releases first, then each server's mirror (`/v1/update`).
///
/// # Errors
/// An invalid repository name.
pub fn sources(repo: &str, servers: &[url::Url]) -> Result<Vec<Source>, String> {
    let base = releases(repo)?;
    let mut out = vec![Source {
        manifest: format!("{base}/latest/download/manifest.json"),
        signature: format!("{base}/latest/download/manifest.json.sig"),
        package_base: format!("{base}/download"),
        tag_dir: true,
    }];
    for server in servers {
        let mirror = format!("{}/v1/update", server.as_str().trim_end_matches('/'));
        out.push(Source {
            manifest: format!("{mirror}/manifest.json"),
            signature: format!("{mirror}/manifest.json.sig"),
            package_base: mirror,
            tag_dir: false,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_key() -> SigningKey {
        SigningKey::from_bytes(&[7; 32])
    }

    fn manifest_json(version: &str, sha256: &str, size: i64) -> String {
        serde_json::to_string(&Manifest::new(
            version,
            &"a".repeat(40),
            sha256,
            size,
            "2026-12-16T00:13:48Z",
        ))
        .unwrap()
    }

    fn signed(raw: &str) -> Result<Manifest, String> {
        let key = test_key();
        verify(
            raw.as_bytes(),
            sign(&key, raw.as_bytes()).as_bytes(),
            &key.verifying_key(),
        )
    }

    #[test]
    fn accepts_the_published_release() {
        // v0.251 as published, with the key every board carries.
        let raw = include_bytes!("../tests/fixtures/manifest.json");
        let sig = include_bytes!("../tests/fixtures/manifest.json.sig");
        let key = parse_release_key(include_bytes!("../tests/fixtures/release-key.pub"))
            .expect("the packaged release key");
        let m = verify(raw, sig, &key).expect("the published manifest");
        assert_eq!(
            (m.version.as_str(), m.size, m.server.is_some()),
            ("0.251", 22_730_228, true)
        );
        let server = asset(m.server.as_deref(), &server_file("0.251")).expect("its server");
        assert!(server.size > 1 << 20, "{server:?}");
        assert!(asset(m.web.as_deref(), &web_file("0.251")).is_ok());
        assert!(asset(m.web.as_deref(), &web_file("0.252")).is_err());
        assert!(asset(None, &web_file("0.251")).is_err());
        // What `tp-release` writes keeps the same form, byte for byte.
        let again = format!("{}\n", serde_json::to_string(&m).expect("json"));
        assert_eq!(again.as_bytes(), raw);
        let mut changed = raw.to_vec();
        changed[16] = b'9';
        assert!(verify(&changed, sig, &key).is_err(), "one changed byte");
    }

    #[test]
    fn fixture_key_is_the_packaged_one() {
        // The workspace is also checked on its own, without the packaging folder.
        let packaged = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../packaging/debian/release-key.pub"
        );
        if let Ok(raw) = std::fs::read(packaged) {
            assert_eq!(raw, include_bytes!("../tests/fixtures/release-key.pub"));
        }
    }

    #[test]
    fn verifies_the_signature_line() {
        let key = test_key();
        let raw = manifest_json("0.023", &"b".repeat(64), 10);
        let sig = sign(&key, raw.as_bytes()).into_bytes();
        let public = key.verifying_key();
        assert!(verify(raw.as_bytes(), &sig, &public).is_ok());
        assert!(verify(raw.as_bytes(), &sig[..sig.len() - 1], &public).is_ok());
        let mut crlf = sig[..sig.len() - 1].to_vec();
        crlf.extend_from_slice(b"\r\n");
        assert!(verify(raw.as_bytes(), &crlf, &public).is_err());
        let other = SigningKey::from_bytes(&[8; 32]).verifying_key();
        assert!(verify(raw.as_bytes(), &sig, &other).is_err());
        let mut padded = sig[..sig.len() - 1].to_vec();
        padded.extend_from_slice(b"==");
        assert!(verify(raw.as_bytes(), &padded, &public).is_err());
        assert!(verify(&vec![b' '; 4097], &sig, &public).is_err());
    }

    #[test]
    fn rejects_bad_fields_and_unknown_ones() {
        let good = manifest_json("0.023", &"b".repeat(64), 10);
        assert!(signed(&good).is_ok());
        for (from, to) in [
            (r#""version":"0.023""#, r#""version":"0.23""#),
            (r#""codename":"Melinda""#, r#""codename":"Arya""#),
            (r#""tag":"v0.023""#, r#""tag":"v0.024""#),
            (
                r#""deb":"tahtapilot_0.023_amd64.deb""#,
                r#""deb":"../bad.deb""#,
            ),
            (r#""size":10"#, r#""size":316669952"#),
            (r#""size":10"#, r#""size":0"#),
            (r#""rollout":100"#, r#""rollout":-1"#),
            (r#""rollout":100"#, r#""rollout":101"#),
            (r#""2026-12-16T00:13:48Z""#, r#""yesterday""#),
            (r#""rollout":100"#, r#""rollout":100,"unknown":true"#),
            (r#""rollout":100"#, r#""rollout":100,"rollout":100"#),
        ] {
            assert!(good.contains(from), "{from}");
            let bad = good.replace(from, to);
            assert!(signed(&bad).is_err(), "accepted: {bad}");
        }
        assert!(signed(&good.replace(&"a".repeat(40), "bad")).is_err());
        assert!(signed(&good.replace(&"b".repeat(64), "xyz")).is_err());
        assert!(signed(&format!("{good} {{}}")).is_err(), "two values");
        let with_server = good.replace('}', r#","server":{"version":"0.023"}}"#);
        assert!(signed(&with_server).is_ok());
    }

    #[test]
    fn parses_only_canonical_keys() {
        let key = URL_SAFE_NO_PAD.encode(test_key().verifying_key().to_bytes());
        assert!(parse_release_key(key.as_bytes()).is_ok());
        assert!(parse_release_key(format!("{key}\n").as_bytes()).is_ok());
        assert!(parse_release_key(format!("{key}\n\n").as_bytes()).is_err());
        assert!(parse_release_key(format!("{key}=").as_bytes()).is_err());
        assert!(parse_release_key(b"").is_err());
    }

    #[test]
    fn a_board_keeps_its_rollout_bucket() {
        assert_eq!(rollout_bucket(b"0123456789abcdef"), 45);
    }

    #[test]
    fn orders_github_before_mirrors() {
        let servers = [url::Url::parse("https://board.example").expect("url")];
        let got = sources("owner/releases", &servers).expect("sources");
        assert_eq!(got.len(), 2);
        assert_eq!(
            got[0].manifest,
            "https://github.com/owner/releases/releases/latest/download/manifest.json"
        );
        assert_eq!(
            got[1].manifest,
            "https://board.example/v1/update/manifest.json"
        );
        let m = signed(&manifest_json("0.023", &"b".repeat(64), 10)).expect("manifest");
        assert_eq!(
            got[0].package(&m),
            "https://github.com/owner/releases/releases/download/v0.023/tahtapilot_0.023_amd64.deb"
        );
        assert_eq!(
            got[1].package(&m),
            "https://board.example/v1/update/tahtapilot_0.023_amd64.deb"
        );
        assert!(got[1].release_manifest("v0.022").is_none());
        assert!(sources("bad repo", &servers).is_err());
    }
}
