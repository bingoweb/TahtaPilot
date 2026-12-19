use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::SigningKey;
use serde_json::value::to_raw_value;

use super::*;

const MANIFEST: &str = "https://example.test/manifest.json";
const HEALTH: &str = "http://127.0.0.1/healthz";

/// A VPS whose running server answers with its release.
struct FakeVps {
    files: RefCell<HashMap<String, Vec<u8>>>,
    current: RefCell<Option<String>>,
    running: RefCell<Option<String>>,
    restarts: Cell<usize>,
    downloads: Cell<usize>,
    /// What a release answers instead; `None` is no answer.
    broken: RefCell<HashMap<String, Option<String>>>,
    /// The power goes at this many switches and restarts from now.
    cut: Cell<Option<usize>>,
}

impl FakeVps {
    fn power(&self) {
        if let Some(left) = self.cut.get() {
            self.cut.set(left.checked_sub(1));
            assert!(left > 0, "the power is gone");
        }
    }

    fn breaks(&self, version: &str) {
        self.broken.borrow_mut().insert(version.to_owned(), None);
    }
}

fn health(product: &str, version: &str) -> String {
    format!(r#"{{"product":"{product}","version":"{version}","ok":true}}"#)
}

impl Host for FakeVps {
    fn get(&self, url: &str, max: u64, _: Duration) -> Result<Vec<u8>, String> {
        if url == HEALTH {
            let running = self.running.borrow().clone().ok_or("refused")?;
            return match self.broken.borrow().get(&running) {
                None => Ok(health("tahtapilot", &running).into()),
                Some(Some(other)) => Ok(other.clone().into()),
                Some(None) => Err("HTTP 503".to_owned()),
            };
        }
        let body = self.files.borrow().get(url).cloned().ok_or("HTTP 404")?;
        if !url.starts_with(MANIFEST) {
            self.downloads.update(|n| n + 1);
        }
        (body.len() as u64 <= max)
            .then_some(body)
            .ok_or_else(|| "too long".to_owned())
    }

    fn current(&self) -> Result<Option<String>, String> {
        Ok(self.current.borrow().clone())
    }

    fn switch(&self, version: &str) -> Result<(), String> {
        self.power();
        *self.current.borrow_mut() = Some(version.to_owned());
        Ok(())
    }

    fn restart(&self) -> Result<(), String> {
        self.power();
        self.restarts.update(|n| n + 1);
        *self.running.borrow_mut() = self.current.borrow().clone();
        Ok(())
    }
}

struct Fixture {
    vps: FakeVps,
    dir: tempfile::TempDir,
}

fn key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

fn web_archive(name: &str, kind: tar::EntryType) -> Vec<u8> {
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::default(),
    ));
    let mut add = |name: &str, kind, body: &[u8]| {
        let mut header = tar::Header::new_gnu();
        // `set_path` refuses the bad names this is for.
        header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
        header.set_entry_type(kind);
        header.set_mode(0o644);
        header.set_size(body.len() as u64);
        header.set_cksum();
        tar.append(&header, body).unwrap();
    };
    add("./", tar::EntryType::Directory, b"");
    let body: &[u8] = if kind == tar::EntryType::Regular {
        b"<html>"
    } else {
        b""
    };
    add(name, kind, body);
    tar.into_inner().unwrap().finish().unwrap()
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let public = URL_SAFE_NO_PAD.encode(key().verifying_key().to_bytes());
        fs::write(dir.path().join("release-key.pub"), format!("{public}\n")).unwrap();
        fs::create_dir_all(dir.path().join("releases/0.022/web")).unwrap();
        let vps = FakeVps {
            files: RefCell::default(),
            current: RefCell::new(Some("0.022".to_owned())),
            running: RefCell::new(Some("0.022".to_owned())),
            restarts: Cell::new(0),
            downloads: Cell::new(0),
            broken: RefCell::default(),
            cut: Cell::new(None),
        };
        let f = Self { vps, dir };
        f.publish("0.023");
        f
    }

    fn publish(&self, version: &str) {
        let page = web_archive("./assets/app.js", tar::EntryType::Regular);
        self.publish_web(version, &page);
    }

    fn publish_web(&self, version: &str, web: &[u8]) {
        let commit = "a".repeat(40);
        let at = "2026-12-19T08:00:00Z";
        let mut m = Manifest::new(version, &commit, &"b".repeat(64), 10, at);
        let program = format!("server {version}").into_bytes();
        let mut files = self.vps.files.borrow_mut();
        let mut add = |file: String, body: &[u8]| {
            files.insert(
                format!("https://example.test/v{version}/{file}"),
                body.to_vec(),
            );
            let sha256 = tp_protocol::hex_lower(&Sha256::digest(body));
            let size = body.len() as u64;
            Some(to_raw_value(&Asset { file, sha256, size }).unwrap())
        };
        m.server = add(tp_update::server_file(version), &program);
        m.web = add(tp_update::web_file(version), web);
        let raw = serde_json::to_vec(&m).unwrap();
        files.insert(
            format!("{MANIFEST}.sig"),
            tp_update::sign(&key(), &raw).into(),
        );
        files.insert(MANIFEST.to_owned(), raw);
    }

    fn round(&self) -> Result<Outcome, String> {
        Updater {
            host: &self.vps,
            root: self.dir.path().to_owned(),
            release_key: self.dir.path().join("release-key.pub"),
            manifest_url: MANIFEST.to_owned(),
            files_url: "https://example.test".to_owned(),
            health_url: HEALTH.to_owned(),
            health_limit: Duration::from_millis(20),
        }
        .round()
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.dir.path().join(path)).unwrap()
    }

    fn releases(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(self.dir.path().join("releases"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort_unstable();
        names
    }

    fn now_on(&self) -> String {
        self.vps.current.borrow().clone().unwrap()
    }
}

#[test]
fn a_new_release_is_installed_once() {
    let f = Fixture::new();
    assert_eq!(f.round(), Ok(Outcome::Installed("0.023".to_owned())));
    assert_eq!(f.now_on(), "0.023");
    assert_eq!(f.read("releases/0.023/tahtapilot-server"), "server 0.023");
    assert_eq!(f.read("releases/0.023/web/assets/app.js"), "<html>");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let program = f.dir.path().join("releases/0.023/tahtapilot-server");
        let mode = fs::metadata(program).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
    }
    assert_eq!(f.round(), Ok(Outcome::UpToDate));
    assert_eq!((f.vps.restarts.get(), f.vps.downloads.get()), (1, 2));
}

#[test]
fn the_first_release_needs_no_previous_one() {
    let f = Fixture::new();
    *f.vps.current.borrow_mut() = None;
    assert_eq!(f.round(), Ok(Outcome::Installed("0.023".to_owned())));
}

#[test]
fn an_older_release_is_left_alone() {
    let f = Fixture::new();
    *f.vps.current.borrow_mut() = Some("0.024".to_owned());
    assert_eq!(f.round(), Ok(Outcome::UpToDate));
    assert_eq!(f.vps.restarts.get(), 0);
}

#[test]
fn a_silent_server_goes_back_and_is_not_tried_again() {
    let f = Fixture::new();
    f.vps.breaks("0.023");
    let e = f.round().unwrap_err();
    assert!(e.contains("0.022 is back"), "{e}");
    assert_eq!((f.now_on().as_str(), f.vps.restarts.get()), ("0.022", 2));
    // The same file the Go updater wrote.
    assert_eq!(f.read("state.json"), "{\"failedVersion\":\"0.023\"}\n");
    assert_eq!(f.round(), Ok(Outcome::Refused("0.023".to_owned())));
    assert_eq!((f.vps.restarts.get(), f.vps.downloads.get()), (2, 2));
    // The next release gets its chance.
    f.publish("0.024");
    assert_eq!(f.round(), Ok(Outcome::Installed("0.024".to_owned())));
}

#[test]
fn the_new_server_stays_when_the_old_one_cannot_start_either() {
    let f = Fixture::new();
    f.vps.breaks("0.022");
    f.vps.breaks("0.023");
    let e = f.round().unwrap_err();
    assert!(e.contains("0.023 stays"), "{e}");
    assert_eq!((f.now_on().as_str(), f.vps.restarts.get()), ("0.023", 3));
    assert_eq!(f.round(), Ok(Outcome::Refused("0.023".to_owned())));
}

#[test]
fn another_server_is_not_the_new_one() {
    for answer in [health("tahtapilot", "0.022"), health("other", "0.023")] {
        let f = Fixture::new();
        let other = Some(answer.clone());
        f.vps.broken.borrow_mut().insert("0.023".to_owned(), other);
        let e = f.round().unwrap_err();
        assert!(e.contains("0.022 is back"), "{answer}: {e}");
    }
}

#[test]
fn what_already_runs_is_left_alone() {
    // The switch was done, or someone has put in another release since.
    for current in ["0.023", "0.024"] {
        let f = Fixture::new();
        let marker = f.dir.path().join("switching.json");
        fs::write(&marker, r#"{"version":"0.023","previous":"0.022"}"#).unwrap();
        for place in [&f.vps.current, &f.vps.running] {
            *place.borrow_mut() = Some(current.to_owned());
        }
        assert_eq!(f.round(), Ok(Outcome::UpToDate), "{current}");
        assert_eq!((f.now_on().as_str(), f.vps.restarts.get()), (current, 0));
        assert!(!marker.exists());
    }
}

/// A good release takes two steps (switch, restart), a bad one four.
#[test]
fn the_next_round_finishes_a_switch_that_was_cut_off() {
    for (good, steps) in [(true, 2), (false, 4)] {
        for step in 0..steps {
            let f = Fixture::new();
            if !good {
                f.vps.breaks("0.023");
            }
            f.vps.cut.set(Some(step));
            let round = std::panic::AssertUnwindSafe(|| f.round());
            assert!(std::panic::catch_unwind(round).is_err());
            f.vps.cut.set(None);
            // One round to finish, one more for what it left.
            let rounds = [f.round(), f.round()];
            let want = if good { "0.023" } else { "0.022" };
            assert_eq!(f.now_on(), want, "{good} {step}: {rounds:?}");
            assert_eq!(*f.vps.running.borrow(), *f.vps.current.borrow());
            assert!(!f.dir.path().join("switching.json").exists());
            let last = if good {
                Outcome::UpToDate
            } else {
                Outcome::Refused("0.023".to_owned())
            };
            assert_eq!(f.round(), Ok(last), "{good} {step}");
        }
    }
}

#[test]
fn an_unreadable_state_stops_the_round() {
    let f = Fixture::new();
    let state = f.dir.path().join("state.json");
    for raw in [
        "not-json",
        "{}",
        r#"{"failedVersion":"0.023","extra":true}"#,
    ] {
        fs::write(&state, raw).unwrap();
        assert!(f.round().is_err(), "{raw}");
    }
    fs::remove_file(&state).unwrap();
    fs::create_dir(&state).unwrap();
    assert!(f.round().is_err());
    assert_eq!((f.vps.restarts.get(), f.vps.downloads.get()), (0, 0));
}

#[test]
fn only_the_signed_files_are_installed() {
    let f = Fixture::new();
    let change = |url: &str, body: &[u8]| {
        let mut files = f.vps.files.borrow_mut();
        files.insert(url.to_owned(), body.to_vec());
    };
    let program = "https://example.test/v0.023/tahtapilot-server_0.023_linux_amd64";
    change(program, b"Server 0.023");
    let e = f.round().unwrap_err();
    assert!(e.contains("not the signed file"), "{e}");
    change(MANIFEST, b"{}");
    assert!(f.round().unwrap_err().contains("signature"));
    assert_eq!((f.now_on().as_str(), f.vps.restarts.get()), ("0.022", 0));
    assert_eq!(f.releases(), ["0.022"]);
}

#[test]
fn releases_with_three_numbers_follow_the_old_ones() {
    let f = Fixture::new();
    for version in ["0.479", "0.480", "0.481"] {
        fs::create_dir(f.dir.path().join("releases").join(version)).unwrap();
    }
    for now in [&f.vps.current, &f.vps.running] {
        *now.borrow_mut() = Some("0.481".to_owned());
    }
    f.publish("0.48.2");
    assert_eq!(f.round(), Ok(Outcome::Installed("0.48.2".to_owned())));
    assert_eq!(f.releases(), ["0.48.2", "0.480", "0.481"]);
    f.vps.breaks("0.48.10");
    f.publish("0.48.10");
    assert!(f.round().unwrap_err().contains("0.48.2 is back"));
    assert_eq!(f.now_on(), "0.48.2");
}

#[test]
fn the_newest_three_releases_are_kept() {
    let f = Fixture::new();
    for version in ["0.009", "0.020", "0.021"] {
        fs::create_dir(f.dir.path().join("releases").join(version)).unwrap();
    }
    // Left by a round that was cut off.
    fs::create_dir(f.dir.path().join("releases/.0.023.tmp")).unwrap();
    assert!(f.round().is_ok());
    assert_eq!(f.releases(), ["0.021", "0.022", "0.023"]);
}

#[test]
fn the_page_cannot_leave_its_folder() {
    use tar::EntryType::{Regular, Symlink};
    for (name, kind) in [
        ("../outside.txt", Regular),
        ("/tmp/absolute.txt", Regular),
        ("folder/../../outside.txt", Regular),
        ("link", Symlink),
    ] {
        let f = Fixture::new();
        f.publish_web("0.023", &web_archive(name, kind));
        let e = f.round().unwrap_err();
        assert!(e.contains("web archive"), "{name}: {e}");
        assert_eq!(f.releases(), ["0.022"], "{name}");
        assert!(!f.dir.path().join("outside.txt").exists());
        assert_eq!(f.now_on(), "0.022");
    }
}
