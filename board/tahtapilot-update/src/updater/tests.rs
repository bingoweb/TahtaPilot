//! Whole rounds, on fakes for apt, HTTP and time.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::Cursor;
use std::rc::Rc;

use ed25519_dalek::SigningKey;

use super::*;

/// A fixed test key (never a release key).
fn test_key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

fn manifest_json(version: &str, sha256: &str, size: u64) -> String {
    let size = i64::try_from(size).expect("size");
    let commit = "a".repeat(40);
    let m = Manifest::new(version, &commit, sha256, size, "2026-12-16T00:13:48Z");
    serde_json::to_string(&m).expect("manifest")
}

fn sign(key: &SigningKey, raw: &[u8]) -> Vec<u8> {
    tp_update::sign(key, raw).into_bytes()
}

type Hook = Box<dyn Fn()>;
type Reply = (String, Result<String, String>);

#[derive(Default)]
pub struct FakeRunner {
    calls: RefCell<Vec<String>>,
    repairs: RefCell<Vec<String>>,
    pub replies: Rc<RefCell<Vec<Reply>>>,
    hooks: RefCell<Vec<(String, Hook)>>,
    /// The round's time is over: only `repair` still gets an answer.
    pub time_up: Rc<Cell<bool>>,
    /// The time after it is over too, until an install has ended.
    pub rescue_up: Rc<Cell<bool>>,
}

impl FakeRunner {
    /// The answer to every later command line containing `part` (newest rule wins).
    pub fn reply(&self, part: &str, answer: Result<&str, &str>) {
        self.replies.borrow_mut().push((
            part.to_owned(),
            answer.map(str::to_owned).map_err(str::to_owned),
        ));
    }

    /// Runs `hook` before answering a command line containing `part`.
    pub fn on_call(&self, part: &str, hook: impl Fn() + 'static) {
        self.hooks
            .borrow_mut()
            .push((part.to_owned(), Box::new(hook)));
    }

    /// Those that change something and were given the time after the round.
    pub fn repairs(&self) -> Vec<String> {
        let mut repairs = self.repairs.borrow().clone();
        repairs.retain(|c| c.starts_with("apt-get ") || c.starts_with("dpkg "));
        repairs
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }
}

impl Runner for FakeRunner {
    fn repair(&self, name: &str, args: &[&str]) -> Result<String, String> {
        let line = format!("{name} {}", args.join(" "));
        self.repairs.borrow_mut().push(line);
        if self.rescue_up.get() {
            return Err("round time is up".to_owned());
        }
        let answer = self.answer(name, args);
        // It ran out while this one worked: killed.
        if self.rescue_up.get() {
            return Err("round time is up".to_owned());
        }
        answer
    }

    fn installed(&self) {
        self.rescue_up.set(false);
    }

    fn run(&self, name: &str, args: &[&str]) -> Result<String, String> {
        if self.time_up.get() {
            return Err("round time is up".to_owned());
        }
        self.answer(name, args)
    }
}

impl FakeRunner {
    fn answer(&self, name: &str, args: &[&str]) -> Result<String, String> {
        let line = std::iter::once(name)
            .chain(args.iter().copied())
            .collect::<Vec<_>>()
            .join(" ");
        self.calls.borrow_mut().push(line.clone());
        for (part, hook) in self.hooks.borrow().iter() {
            if line.contains(part.as_str()) {
                hook();
            }
        }
        let replies = self.replies.borrow();
        if let Some((_, answer)) = replies
            .iter()
            .rev()
            .find(|(part, _)| line.contains(part.as_str()))
        {
            return answer.clone();
        }
        if line == "systemctl is-active tahtapilotd" {
            return Ok("active".to_owned());
        }
        Ok(String::new())
    }
}

#[derive(Default)]
pub struct FakeHttp {
    files: RefCell<HashMap<String, Vec<u8>>>,
    /// Requests as `url@offset`.
    opened: RefCell<Vec<String>>,
    /// A resumed request: 0 answered right, 1 with the whole file, 2 with a wrong range,
    /// 3 refused (416).
    pub range_mode: Cell<u8>,
}

impl FakeHttp {
    pub fn put(&self, url: &str, body: &[u8]) {
        self.files
            .borrow_mut()
            .insert(url.to_owned(), body.to_vec());
    }

    pub fn remove(&self, url: &str) {
        self.files.borrow_mut().remove(url);
    }

    pub fn opened(&self) -> Vec<String> {
        self.opened.borrow().clone()
    }
}

impl Http for FakeHttp {
    fn open(&self, url: &str, offset: u64, _want: u64) -> Result<Body, String> {
        self.opened.borrow_mut().push(format!("{url}@{offset}"));
        let Some(body) = self.files.borrow().get(url).cloned() else {
            return Ok(Body {
                status: 404,
                content_range: None,
                reader: Box::new(Cursor::new(Vec::new())),
            });
        };
        let start = usize::try_from(offset).expect("offset");
        if start > 0 && self.range_mode.get() == 3 {
            return Ok(Body {
                status: 416,
                content_range: Some(format!("bytes */{}", body.len())),
                reader: Box::new(Cursor::new(Vec::new())),
            });
        }
        if start > 0 && start < body.len() && self.range_mode.get() != 1 {
            let from = if self.range_mode.get() == 2 { 0 } else { start };
            return Ok(Body {
                status: 206,
                content_range: Some(format!("bytes {from}-{}/{}", body.len() - 1, body.len())),
                reader: Box::new(Cursor::new(body[start..].to_vec())),
            });
        }
        Ok(Body {
            status: 200,
            content_range: None,
            reader: Box::new(Cursor::new(body)),
        })
    }
}

pub struct FakeClock {
    now: Cell<SystemTime>,
    on_sleep: RefCell<Option<Hook>>,
}

impl Clock for FakeClock {
    fn now(&self) -> SystemTime {
        self.now.get()
    }

    fn sleep(&self, d: Duration) -> Result<(), String> {
        self.now.set(self.now.get() + d);
        if let Some(hook) = self.on_sleep.borrow().as_ref() {
            hook();
        }
        Ok(())
    }
}

const GITHUB: &str = "https://github.example/r";
const MIRROR: &str = "https://board.example/v1/update";

pub struct Fixture {
    _dir: tempfile::TempDir,
    pub paths: Paths,
    pub runner: FakeRunner,
    pub http: Rc<FakeHttp>,
    pub clock: Rc<FakeClock>,
    key: SigningKey,
}

/// The service's heartbeat, as `tahtapilotd` writes it.
pub fn heartbeat(path: &Path, version: &str, at: u64, in_use: bool) {
    std::fs::create_dir_all(path.parent().expect("dir")).expect("dir");
    let raw = format!(r#"{{"version":"{version}","at":{at},"inUse":{in_use}}}"#);
    std::fs::write(path, raw).expect("status");
}

pub fn write_status(f: &Fixture, version: &str, in_use: bool) {
    heartbeat(&f.paths.status, version, f.now_secs(), in_use);
}

impl Fixture {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let at = |p: &str| dir.path().join(p);
        let paths = Paths {
            release_key: at("release-key.pub"),
            cache: at("cache"),
            state: at("lib/state.json"),
            system_state: at("lib/system-state.json"),
            system_status: at("lib/system.json"),
            board_key: at("board/server_key.json"),
            status: at("run/status.json"),
            signal: at("run/update-now"),
            reboot_required: at("run/reboot-required"),
        };
        let key = test_key();
        std::fs::write(
            &paths.release_key,
            format!(
                "{}\n",
                base64::Engine::encode(
                    &base64::engine::general_purpose::URL_SAFE_NO_PAD,
                    key.verifying_key().to_bytes()
                )
            ),
        )
        .expect("key");
        let f = Self {
            _dir: dir,
            paths,
            runner: FakeRunner::default(),
            http: Rc::new(FakeHttp::default()),
            clock: Rc::new(FakeClock {
                now: Cell::new(
                    UNIX_EPOCH + Duration::from_hours(500_000), // 2027-01-15T08:00:00Z
                ),
                on_sleep: RefCell::new(None),
            }),
            key,
        };
        f.runner.reply("-f=${Version} tahtapilot", Ok("0.250"));
        f
    }

    pub fn now_secs(&self) -> u64 {
        self.clock
            .now()
            .duration_since(UNIX_EPOCH)
            .expect("now")
            .as_secs()
    }

    pub fn advance(&self, d: Duration) {
        self.clock.now.set(self.clock.now.get() + d);
    }

    pub fn sources() -> Vec<Source> {
        vec![
            Source {
                manifest: format!("{GITHUB}/latest/manifest.json"),
                signature: format!("{GITHUB}/latest/manifest.json.sig"),
                package_base: format!("{GITHUB}/download"),
                tag_dir: true,
            },
            Source {
                manifest: format!("{MIRROR}/manifest.json"),
                signature: format!("{MIRROR}/manifest.json.sig"),
                package_base: MIRROR.to_owned(),
                tag_dir: false,
            },
        ]
    }

    pub fn updater(&self) -> Updater<'_> {
        Updater {
            http: &*self.http,
            runner: &self.runner,
            clock: &*self.clock,
            sources: Self::sources(),
            paths: self.paths.clone(),
        }
    }

    /// A signed manifest and its package; `latest` also on both "latest" URLs.
    pub fn publish(&self, version: &str, deb: &[u8], latest: bool) -> String {
        let sha = tp_protocol::hex_lower(&Sha256::digest(deb));
        let raw = manifest_json(version, &sha, deb.len() as u64);
        let sig = sign(&self.key, raw.as_bytes());
        let tag = format!("{GITHUB}/download/v{version}");
        self.http
            .put(&format!("{tag}/manifest.json"), raw.as_bytes());
        self.http.put(&format!("{tag}/manifest.json.sig"), &sig);
        self.http
            .put(&format!("{tag}/tahtapilot_{version}_amd64.deb"), deb);
        if latest {
            for base in [format!("{GITHUB}/latest"), MIRROR.to_owned()] {
                self.http
                    .put(&format!("{base}/manifest.json"), raw.as_bytes());
                self.http.put(&format!("{base}/manifest.json.sig"), &sig);
            }
            self.http
                .put(&format!("{MIRROR}/tahtapilot_{version}_amd64.deb"), deb);
        }
        raw
    }

    /// The new service reports `version` once apt installs it.
    pub fn service_reports(&self, version: &str) {
        let (path, version) = (self.paths.status.clone(), version.to_owned());
        let at = self.now_secs() + 86_400; // after any wait in the round
        self.runner.on_call("-y install", move || {
            heartbeat(&path, &version, at, false);
        });
    }

    pub fn state(&self) -> State {
        serde_json::from_slice(&std::fs::read(&self.paths.state).expect("state")).expect("json")
    }

    /// Four rounds in a row fetched nothing: the next miss is told.
    fn four_misses(&self) {
        std::fs::create_dir_all(self.paths.state.parent().expect("dir")).expect("dir");
        std::fs::write(&self.paths.state, r#"{"unreached":4}"#).expect("state");
    }

    fn installs(&self) -> Vec<String> {
        self.runner
            .calls()
            .into_iter()
            .filter(|c| c.contains(" install "))
            .collect()
    }
}

#[test]
fn installs_a_newer_release_even_during_a_lesson() {
    let f = Fixture::new();
    write_status(&f, "0.250", true);
    f.publish("0.250", b"old package", false);
    f.publish("0.251", b"new package", true);
    f.service_reports("0.251");
    f.updater().round().expect("round");
    let state = f.state();
    assert_eq!(
        (
            state.last_result.as_str(),
            state.installed_version.as_str(),
            state.failed_version.as_str()
        ),
        ("installed", "0.251", "")
    );
    assert!(state.last_check.ends_with('Z'), "{}", state.last_check);
    let installs = f.installs();
    assert_eq!(installs.len(), 1);
    assert!(installs[0].contains("--force-confdef") && installs[0].contains("--force-confold"));
    assert!(installs[0].ends_with("tahtapilot_0.251_amd64.deb"));
    assert!(f.runner.calls().iter().any(|c| c.ends_with(" update")));
    // The installed release is kept for a rollback, next to the new one.
    assert!(f.paths.cache.join("tahtapilot_0.250_amd64.deb").is_file());
    assert!(f.paths.cache.join("tahtapilot_0.251_amd64.deb").is_file());
}

#[test]
fn the_first_release_with_three_numbers_follows_the_last_old_one() {
    let f = Fixture::new();
    f.runner.reply("-f=${Version} tahtapilot", Ok("0.481"));
    f.publish("0.481", b"old package", false);
    f.publish("0.48.2", b"new package", true);
    f.service_reports("0.48.2");
    f.updater().round().expect("round");
    assert_eq!(f.state().last_result, "installed");
    let installs = f.installs();
    assert!(installs[0].contains("--allow-downgrades"), "{installs:?}");
    assert!(installs[0].ends_with("tahtapilot_0.48.2_amd64.deb"));
    assert!(f.paths.cache.join("tahtapilot_0.481_amd64.deb").is_file());
    // Only the install itself, no way back.
    assert_eq!(f.runner.repairs(), installs);
}

#[test]
fn a_bad_release_with_three_numbers_goes_back_to_the_old_one() {
    let f = Fixture::new();
    f.runner.reply("-f=${Version} tahtapilot", Ok("0.481"));
    f.publish("0.481", b"old package", false);
    f.publish("0.48.2", b"new package", true);
    assert!(f.updater().round().is_err());
    let state = f.state();
    assert_eq!(
        (&*state.last_result, &*state.failed_version),
        ("rollback", "0.48.2")
    );
    let repairs = f.runner.repairs();
    assert_eq!(repairs.len(), 2, "{repairs:?}");
    assert!(repairs[1].ends_with("tahtapilot_0.481_amd64.deb"));
}

#[test]
fn stays_when_up_to_date_failed_or_not_in_the_rollout() {
    let f = Fixture::new();
    f.publish("0.250", b"same", true);
    f.updater().round().expect("round");
    assert_eq!(f.state().last_result, "up-to-date");

    let f = Fixture::new();
    f.publish("0.251", b"new", true);
    std::fs::create_dir_all(f.paths.state.parent().expect("dir")).expect("dir");
    std::fs::write(&f.paths.state, r#"{"failedVersion":"0.251"}"#).expect("state");
    f.updater().round().expect("round");
    assert_eq!(f.state().last_result, "failed-version-skipped");

    let f = Fixture::new();
    let raw = f
        .publish("0.251", b"new", true)
        .replace(r#""rollout":100"#, r#""rollout":0"#);
    let sig = sign(&f.key, raw.as_bytes());
    f.http
        .put(&format!("{GITHUB}/latest/manifest.json"), raw.as_bytes());
    f.http
        .put(&format!("{GITHUB}/latest/manifest.json.sig"), &sig);
    f.updater().round().expect("round");
    assert_eq!(f.state().last_result, "rollout-skipped");
    assert_eq!(f.installs(), Vec::<String>::new());
}

#[test]
fn rolls_back_when_the_new_service_does_not_report() {
    let f = Fixture::new();
    f.publish("0.250", b"old package", false);
    f.publish("0.251", b"new package", true);
    // An old heartbeat from before the install does not count.
    write_status(&f, "0.251", false);
    f.advance(Duration::from_secs(5));
    let err = f.updater().round().expect_err("health fails");
    assert!(err.contains("health check"), "{err}");
    let state = f.state();
    assert_eq!(
        (state.last_result.as_str(), state.failed_version.as_str()),
        ("rollback", "0.251")
    );
    let installs = f.installs();
    assert!(
        installs[1].contains("--allow-downgrades install")
            && installs[1].ends_with("tahtapilot_0.250_amd64.deb")
    );
    assert!(
        !f.paths.cache.join("tahtapilot_0.251_amd64.deb").exists(),
        "the bad package is dropped"
    );
}

fn failed_rollback_fixture() -> Fixture {
    let f = Fixture::new();
    f.publish("0.250", b"old", false);
    f.publish("0.251", b"new", true);
    f.runner.reply("--allow-downgrades install", Err("locked"));
    assert!(f.updater().round().is_err());
    assert_eq!(f.state().last_result, "rollback");
    assert_eq!(f.state().rollback_to, "0.250");
    f.runner.reply("-f=${Version} tahtapilot", Ok("0.251"));
    f
}

#[test]
fn failed_rollback_is_retried_before_requesting_a_manifest() {
    let f = failed_rollback_fixture();
    f.runner.reply("--allow-downgrades install", Ok(""));
    let requests = f.http.opened().len();
    let repairs = f.runner.repairs().len();
    f.updater().round().expect("retry");
    assert_eq!(f.state().last_result, "rollback-retried");
    assert_eq!(f.state().rollback_to, "");
    assert_eq!(f.http.opened().len(), requests);
    let calls = f.runner.repairs();
    assert_eq!(calls[repairs], "dpkg --configure -a");
    assert_eq!(calls.len(), repairs + 2);
    assert!(calls[repairs + 1].contains("--allow-downgrades install"));
    assert!(calls[repairs + 1].ends_with("tahtapilot_0.250_amd64.deb"));
}

#[test]
fn failed_rollback_keeps_its_target_and_joins_errors() {
    for version in ["0.250", "0.251"] {
        let f = failed_rollback_fixture();
        f.publish(version, b"release", true);
        f.runner
            .reply("dpkg --configure -a", Err("configure failed"));
        let err = f.updater().round().expect_err("retry failed");
        assert!(
            err.contains("locked") && err.contains("configure failed"),
            "{err}"
        );
        assert_eq!(f.state().last_result, "rollback-failed");
        assert_eq!(f.state().rollback_to, "0.250");
    }
    let f = failed_rollback_fixture();
    f.http.remove(&format!("{GITHUB}/latest/manifest.json"));
    f.http.remove(&format!("{MIRROR}/manifest.json"));
    let err = f.updater().round().expect_err("retry and release failed");
    assert!(err.contains("locked") && err.contains("manifest"), "{err}");
    assert_eq!(f.state().last_result, "manifest-failed");
}

#[test]
fn only_a_lasting_outage_fails_the_round() {
    let f = Fixture::new();
    let outage = |rounds: u32| {
        for source in [format!("{GITHUB}/latest"), MIRROR.to_owned()] {
            f.http.remove(&format!("{source}/manifest.json"));
        }
        for _ in 0..rounds {
            f.updater().round().expect("a short outage is no fault");
            assert_eq!(f.state().last_result, "manifest-failed");
        }
    };
    outage(4);
    let err = f.updater().round().expect_err("a lasting outage");
    assert!(err.contains("manifest"), "{err}");
    f.publish("0.250", b"release", true);
    f.updater().round().expect("reached again");
    assert_eq!(f.state().last_result, "up-to-date");
    outage(4);
}

#[test]
fn a_gap_during_the_download_is_no_fault_either() {
    let f = Fixture::new();
    f.publish("0.251", b"new package", true);
    for url in [format!("{GITHUB}/download/v0.251"), MIRROR.to_owned()] {
        f.http.remove(&format!("{url}/tahtapilot_0.251_amd64.deb"));
    }
    for _ in 0..4 {
        f.updater().round().expect("asked again");
        assert_eq!(f.state().last_result, "download-failed");
    }
    f.updater().round().expect_err("a lasting one");
    f.publish("0.251", b"new package", true);
    f.service_reports("0.251");
    f.updater().round().expect("there again");
    assert_eq!(
        (f.state().last_result.as_str(), f.state().unreached),
        ("installed", 0)
    );
}

#[test]
fn a_newer_release_rescues_a_missing_rollback_package() {
    let f = failed_rollback_fixture();
    std::fs::remove_file(f.updater().cached("0.250")).expect("remove");
    f.publish("0.252", b"rescue", true);
    f.service_reports("0.252");
    f.updater().round().expect("rescue");
    assert_eq!(f.state().last_result, "installed");
    assert_eq!(f.state().rollback_to, "");
    assert!(
        f.installs()
            .last()
            .expect("install")
            .ends_with("tahtapilot_0.252_amd64.deb")
    );
}

#[test]
fn another_bad_release_keeps_the_original_rollback_target() {
    let f = failed_rollback_fixture();
    f.publish("0.252", b"bad again", true);
    assert!(f.updater().round().is_err());
    assert_eq!(f.state().rollback_to, "0.250");
    assert_eq!(f.state().failed_version, "0.252");
    assert_eq!(f.state().last_result, "rollback");
    assert!(
        f.runner
            .repairs()
            .last()
            .expect("rollback")
            .ends_with("tahtapilot_0.250_amd64.deb")
    );
}

#[test]
fn an_untouched_half_installed_release_keeps_the_owed_rollback() {
    for (error, result) in [
        ("install failed", "install-failed"),
        ("held by process 7 (synaptic)", "dpkg-busy:synaptic"),
    ] {
        let f = failed_rollback_fixture();
        f.publish("0.252", b"rescue", true);
        f.runner.reply("-y install", Err(error));
        f.runner.reply("${db:Status-Abbrev}", Ok("iF |0.251"));
        assert!(f.updater().round().is_err());
        assert_eq!(f.state().failed_version, "0.251");
        assert_eq!(f.state().rollback_to, "0.250");
        assert_eq!(f.state().last_result, result);
    }
}

#[test]
fn a_different_installed_version_clears_the_owed_rollback() {
    let f = failed_rollback_fixture();
    f.runner.reply("-f=${Version} tahtapilot", Ok("0.253"));
    let repairs = f.runner.repairs().len();
    f.updater().round().expect("ordinary round");
    assert_eq!(f.state().rollback_to, "");
    assert_eq!(f.state().last_result, "failed-version-skipped");
    assert_eq!(f.runner.repairs().len(), repairs);
}

#[test]
fn an_immediate_rollback_leaves_no_owed_target() {
    for install_fails in [false, true] {
        let f = Fixture::new();
        f.publish("0.250", b"old", false);
        f.publish("0.251", b"new", true);
        if install_fails {
            f.runner.reply("-y install", Err("postinst failed"));
            f.runner.reply("${db:Status-Abbrev}", Ok("iF |0.251"));
        }
        assert!(f.updater().round().is_err());
        assert_eq!(f.state().rollback_to, "");
    }
}

#[test]
fn rolls_back_when_the_service_is_not_active() {
    let f = Fixture::new();
    f.publish("0.250", b"old package", false);
    f.publish("0.251", b"new package", true);
    f.service_reports("0.251");
    f.runner
        .reply("systemctl is-active tahtapilotd", Err("failed"));
    assert!(f.updater().round().is_err());
    assert_eq!(f.state().last_result, "rollback");
}

#[test]
fn a_package_manager_left_open_is_named() {
    // 2026-12-17: Synaptic held the dpkg lock and every round said install-failed.
    let f = Fixture::new();
    f.publish("0.250", b"old", false);
    f.publish("0.251", b"new", true);
    f.runner.reply(
        "-y install",
        Err("apt-get: exit status: 100 (E: Unable to acquire the dpkg frontend lock (/var/lib/dpkg/lock-frontend), is another process using it?\nWaiting for cache lock: Could not get lock /var/lib/dpkg/lock-frontend. It is held by process 242085 (synaptic)...)"),
    );
    f.runner.reply("${db:Status-Abbrev}", Ok("ii |0.250"));
    assert!(f.updater().round().is_err());
    let state = f.state();
    assert_eq!(
        (state.last_result.as_str(), state.failed_version.as_str()),
        ("dpkg-busy:synaptic", "")
    );
    assert_eq!(
        super::lock_holder("held by process 7 (apt-get)..."),
        Some("apt-get")
    );
    assert_eq!(super::lock_holder("held by process 7 (a b)"), None);
    assert_eq!(super::lock_holder("locked"), None);
}

#[test]
fn install_failures_retry_or_roll_back() {
    // apt stopped before touching the old package: retried later.
    let f = Fixture::new();
    f.publish("0.250", b"old", false);
    f.publish("0.251", b"new", true);
    f.runner.reply("-y install", Err("locked"));
    f.runner.reply("${db:Status-Abbrev}", Ok("ii |0.250"));
    assert!(f.updater().round().is_err());
    let state = f.state();
    assert_eq!(
        (state.last_result.as_str(), state.failed_version.as_str()),
        ("install-failed", "")
    );

    // Half installed: repaired and rolled back, never tried again.
    let f = Fixture::new();
    f.publish("0.250", b"old", false);
    f.publish("0.251", b"new", true);
    f.runner.reply("-y install", Err("postinst failed"));
    f.runner.reply("${db:Status-Abbrev}", Ok("iF |0.251"));
    assert!(f.updater().round().is_err());
    let state = f.state();
    assert_eq!(
        (state.last_result.as_str(), state.failed_version.as_str()),
        ("install-rollback", "0.251")
    );
    assert!(f.runner.calls().iter().any(|c| c == "dpkg --configure -a"));
    assert!(
        f.installs()
            .last()
            .is_some_and(|c| c.contains("--allow-downgrades"))
    );
}

/// apt fails for another package that is broken, but ours is in.
#[test]
fn another_broken_package_does_not_undo_an_update() {
    let f = Fixture::new();
    f.publish("0.250", b"old", false);
    f.publish("0.251", b"new", true);
    f.service_reports("0.251");
    f.runner.reply("-y install", Err("aaa: postinst"));
    f.runner.reply("${db:Status-Abbrev}", Ok("ii |0.251"));
    f.updater().round().expect("round");
    let state = f.state();
    assert_eq!(
        (state.last_result.as_str(), state.failed_version.as_str()),
        ("installed", "")
    );
    assert_eq!(f.installs().len(), 1);

    // Nor a way back.
    let f = Fixture::new();
    f.publish("0.250", b"old", false);
    f.publish("0.251", b"new", true);
    f.runner
        .reply("--allow-downgrades install", Err("aaa: postinst"));
    f.runner.reply("${db:Status-Abbrev}", Ok("ii |0.250"));
    let err = f.updater().round().expect_err("no healthy version");
    assert!(err.contains("health check"), "{err}");
    let state = f.state();
    assert_eq!(
        (state.last_result.as_str(), state.rollback_to.as_str()),
        ("rollback", "")
    );
}

/// The time runs out while apt works: what it has done is still looked at.
#[test]
fn a_release_is_not_given_up_because_the_time_is_over() {
    let late = |f: &Fixture| {
        let time_up = Rc::clone(&f.runner.time_up);
        f.runner.on_call("-y install", move || time_up.set(true));
    };
    // apt waited for the lock and has not touched the old package.
    let f = Fixture::new();
    f.publish("0.250", b"old", false);
    f.publish("0.251", b"new", true);
    late(&f);
    f.runner.reply("-y install", Err("locked"));
    f.runner.reply("${db:Status-Abbrev}", Ok("ii |0.250"));
    assert!(f.updater().round().is_err());
    let state = f.state();
    assert_eq!(
        (state.last_result.as_str(), state.failed_version.as_str()),
        ("install-failed", "")
    );
    // The new one is in and well.
    let f = Fixture::new();
    f.publish("0.251", b"new", true);
    f.service_reports("0.251");
    late(&f);
    f.updater().round().expect("round");
    assert_eq!(f.state().last_result, "installed");
    // An install that has begun is not cut off half way.
    let f = Fixture::new();
    f.publish("0.251", b"new", true);
    f.service_reports("0.251");
    let time_up = Rc::clone(&f.runner.time_up);
    f.runner.on_call(" update", move || time_up.set(true));
    f.updater().round().expect("round");
    assert_eq!(f.state().last_result, "installed");
}

/// The install is killed at the end of the time after the round.
#[test]
fn an_install_that_is_cut_off_does_not_give_a_good_release_up() {
    let cut = |status: &str| {
        let f = Fixture::new();
        f.publish("0.250", b"old", false);
        f.publish("0.251", b"new", true);
        let (time_up, rescue_up) = (Rc::clone(&f.runner.time_up), Rc::clone(&f.runner.rescue_up));
        f.runner.on_call("-y install", move || {
            time_up.set(true);
            rescue_up.set(true);
        });
        f.runner.reply("${db:Status-Abbrev}", Ok(status));
        f
    };
    // The old package was not touched: tried again later.
    let f = cut("ii |0.250");
    assert!(f.updater().round().is_err());
    let state = f.state();
    assert_eq!(
        (state.last_result.as_str(), state.failed_version.as_str()),
        ("install-failed", "")
    );
    // The new one is in and well.
    let f = cut("ii |0.251");
    f.service_reports("0.251");
    f.updater().round().expect("round");
    assert_eq!(f.state().last_result, "installed");
    // apt was cut off in another package: finished, so that the next round can go on.
    let f = Fixture::new();
    f.publish("0.250", b"old", false);
    f.publish("0.251", b"new", true);
    let interrupted = "E: dpkg was interrupted, you must manually run 'dpkg --configure -a'";
    f.runner.reply("-y install", Err(interrupted));
    f.runner.reply("${db:Status-Abbrev}", Ok("ii |0.250"));
    assert!(f.updater().round().is_err());
    assert_eq!(f.state().failed_version, "");
    assert_eq!(f.runner.repairs().last().unwrap(), "dpkg --configure -a");
    // Left half way: the old one is back in the same round.
    let f = cut("iF |0.251");
    assert!(f.updater().round().is_err());
    let state = f.state();
    assert_eq!(
        (state.last_result.as_str(), state.rollback_to.as_str()),
        ("install-rollback", "")
    );
    assert_eq!(state.failed_version, "0.251");
}

#[test]
fn falls_back_to_the_mirror_and_rejects_a_bad_package() {
    let f = Fixture::new();
    f.publish("0.251", b"new package", true);
    f.http.remove(&format!(
        "{GITHUB}/download/v0.251/tahtapilot_0.251_amd64.deb"
    ));
    f.service_reports("0.251");
    f.updater().round().expect("round");
    assert_eq!(f.state().last_result, "installed");
    assert!(
        f.http
            .opened()
            .iter()
            .any(|u| u.starts_with(&format!("{MIRROR}/tahtapilot_0.251")))
    );

    let f = Fixture::new();
    f.publish("0.251", b"new package", true);
    for url in [
        format!("{GITHUB}/download/v0.251/tahtapilot_0.251_amd64.deb"),
        format!("{MIRROR}/tahtapilot_0.251_amd64.deb"),
    ] {
        f.http.put(&url, b"bad package");
    }
    f.four_misses();
    let err = f.updater().round().expect_err("bad hash");
    assert!(err.contains("SHA-256"), "{err}");
    assert_eq!(f.state().last_result, "download-failed");
    assert_eq!(f.installs(), Vec::<String>::new());
    assert!(
        !f.paths
            .cache
            .join("tahtapilot_0.251_amd64.deb.part")
            .exists()
    );
}

#[test]
fn installs_when_the_previous_release_is_gone_or_unsigned() {
    let f = Fixture::new();
    f.publish("0.251", b"new", true);
    f.service_reports("0.251");
    f.updater().round().expect("round");
    assert_eq!(f.state().last_result, "installed");

    let f = Fixture::new();
    f.publish("0.250", b"old", false);
    f.http.put(
        &format!("{GITHUB}/download/v0.250/manifest.json.sig"),
        b"bad\n",
    );
    f.publish("0.251", b"new", true);
    f.service_reports("0.251");
    f.updater().round().expect("round");
    assert!(!f.paths.cache.join("tahtapilot_0.250_amd64.deb").exists());
}

#[test]
fn resumes_a_download_and_prunes_the_cache() {
    let f = Fixture::new();
    let deb = b"0123456789 new package";
    f.publish("0.251", deb, true);
    f.service_reports("0.251");
    std::fs::create_dir_all(&f.paths.cache).expect("cache");
    std::fs::write(
        f.paths.cache.join("tahtapilot_0.251_amd64.deb.part"),
        &deb[..10],
    )
    .expect("part");
    std::fs::write(
        f.paths.cache.join("tahtapilot_0.100_amd64.deb.part"),
        b"stale",
    )
    .expect("part");
    for (i, v) in ["0.240", "0.245", "0.248"].iter().enumerate() {
        let path = f.paths.cache.join(format!("tahtapilot_{v}_amd64.deb"));
        std::fs::write(&path, b"x").expect("old");
        let file = std::fs::File::options()
            .write(true)
            .open(&path)
            .expect("open");
        file.set_modified(UNIX_EPOCH + Duration::from_secs(1_000 + i as u64))
            .expect("time");
    }
    f.updater().round().expect("round");
    assert!(
        f.http
            .opened()
            .iter()
            .any(|u| u.ends_with("tahtapilot_0.251_amd64.deb@10"))
    );
    assert_eq!(
        std::fs::read(f.paths.cache.join("tahtapilot_0.251_amd64.deb")).expect("deb"),
        deb
    );
    let mut left: Vec<_> = std::fs::read_dir(&f.paths.cache)
        .expect("cache")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(
        left,
        ["tahtapilot_0.248_amd64.deb", "tahtapilot_0.251_amd64.deb"]
    );
}

#[test]
fn asks_again_while_the_update_signal_is_fresh() {
    let f = Fixture::new();
    f.publish("0.250", b"same", true);
    std::fs::create_dir_all(f.paths.signal.parent().expect("dir")).expect("dir");
    let signal = std::fs::File::create(&f.paths.signal).expect("signal");
    signal.set_modified(f.clock.now()).expect("time");
    let publisher = Fixture::new();
    // The mirror catches up after the first wait.
    let raw = publisher.publish("0.251", b"new", true);
    let sig = sign(&f.key, raw.as_bytes());
    let deb_url = format!("{GITHUB}/download/v0.251/tahtapilot_0.251_amd64.deb");
    let manifest_url = format!("{GITHUB}/latest/manifest.json");
    let sig_url = format!("{GITHUB}/latest/manifest.json.sig");
    let http = Rc::clone(&f.http);
    let (raw2, sig2) = (raw.clone(), sig.clone());
    *f.clock.on_sleep.borrow_mut() = Some(Box::new(move || {
        http.put(&manifest_url, raw2.as_bytes());
        http.put(&sig_url, &sig2);
        http.put(&deb_url, b"new");
    }));
    f.service_reports("0.251");
    f.updater().round().expect("round");
    assert_eq!(f.state().last_result, "installed");

    // Outside the window the round ends at once.
    let f = Fixture::new();
    f.publish("0.250", b"same", true);
    std::fs::create_dir_all(f.paths.signal.parent().expect("dir")).expect("dir");
    let signal = std::fs::File::create(&f.paths.signal).expect("signal");
    signal
        .set_modified(f.clock.now() - SIGNAL_WINDOW)
        .expect("time");
    f.updater().round().expect("round");
    assert_eq!(f.state().last_result, "up-to-date");
}

#[test]
fn recovers_from_a_damaged_state_file() {
    let f = Fixture::new();
    f.publish("0.250", b"same", true);
    std::fs::create_dir_all(f.paths.state.parent().expect("dir")).expect("dir");
    std::fs::write(&f.paths.state, "{").expect("state");
    f.updater().round().expect("round");
    assert_eq!(f.state().last_result, "up-to-date");
    let mut bad = f.paths.state.clone().into_os_string();
    bad.push(".bad");
    assert!(std::path::PathBuf::from(bad).exists());
}

#[test]
fn state_file_fields() {
    let state = State {
        last_result: "installed".to_owned(),
        ..State::default()
    };
    assert_eq!(
        serde_json::to_string(&state).expect("json"),
        r#"{"lastCheck":"","lastResult":"installed","installedVersion":"","failedVersion":"","rollbackTo":""}"#
    );
    assert_eq!(
        rfc3339(UNIX_EPOCH + Duration::from_millis(1_800_000_000_500)),
        "2027-01-15T08:00:00Z"
    );
}

#[test]
fn in_use_only_while_fresh() {
    let f = Fixture::new();
    assert!(!f.updater().in_use());
    write_status(&f, "0.250", true);
    assert!(f.updater().in_use());
    f.advance(Duration::from_secs(121));
    assert!(!f.updater().in_use());
}

#[test]
fn health_window_starts_after_the_install() {
    let f = Fixture::new();
    f.publish("0.251", b"new", true);
    // apt takes longer than the whole health window.
    let clock = Rc::clone(&f.clock);
    f.runner.on_call("-y install", move || {
        clock.now.set(clock.now.get() + Duration::from_secs(100));
    });
    let (status, clock) = (f.paths.status.clone(), Rc::clone(&f.clock));
    *f.clock.on_sleep.borrow_mut() = Some(Box::new(move || {
        let at = clock
            .now()
            .duration_since(UNIX_EPOCH)
            .expect("now")
            .as_secs();
        heartbeat(&status, "0.251", at, false);
    }));
    f.updater()
        .round()
        .expect("the health window began before apt returned");
    assert_eq!(f.state().installed_version, "0.251");
}

#[test]
fn restarts_when_the_server_ignores_the_range() {
    let f = Fixture::new();
    let deb = b"0123456789 new package";
    f.publish("0.251", deb, true);
    f.service_reports("0.251");
    f.http.range_mode.set(1);
    std::fs::create_dir_all(&f.paths.cache).expect("cache");
    std::fs::write(
        f.paths.cache.join("tahtapilot_0.251_amd64.deb.part"),
        b"garbage!!!",
    )
    .expect("part");
    f.updater().round().expect("round");
    assert_eq!(
        std::fs::read(f.paths.cache.join("tahtapilot_0.251_amd64.deb")).expect("deb"),
        deb
    );
}

#[test]
fn rejects_a_wrong_content_range() {
    let f = Fixture::new();
    f.publish("0.251", b"0123456789 new package", true);
    f.http.range_mode.set(2);
    std::fs::create_dir_all(&f.paths.cache).expect("cache");
    std::fs::write(
        f.paths.cache.join("tahtapilot_0.251_amd64.deb.part"),
        b"0123456789",
    )
    .expect("part");
    f.http
        .remove(&format!("{MIRROR}/tahtapilot_0.251_amd64.deb"));
    f.four_misses();
    let err = f.updater().round().expect_err("wrong range");
    assert!(err.contains("unexpected package content range"), "{err}");
    assert_eq!(f.installs(), Vec::<String>::new());
}

#[test]
fn a_part_that_cannot_be_resumed_is_fetched_anew() {
    for mode in [2, 3] {
        let f = Fixture::new();
        let deb = b"0123456789 new package";
        f.publish("0.251", deb, true);
        f.service_reports("0.251");
        f.http.range_mode.set(mode);
        std::fs::create_dir_all(&f.paths.cache).expect("cache");
        std::fs::write(
            f.paths.cache.join("tahtapilot_0.251_amd64.deb.part"),
            b"0123456789",
        )
        .expect("part");
        let _ = f.updater().round();
        f.advance(Duration::from_hours(1));
        f.updater().round().expect("the next round");
        assert_eq!(f.state().last_result, "installed", "mode {mode}");
    }
}

#[test]
fn refuses_a_mirror_with_another_manifest() {
    let f = Fixture::new();
    f.publish("0.251", b"new package", true);
    f.http.remove(&format!(
        "{GITHUB}/download/v0.251/tahtapilot_0.251_amd64.deb"
    ));
    let other = manifest_json("0.251", &"0".repeat(64), 11);
    f.http
        .put(&format!("{MIRROR}/manifest.json"), other.as_bytes());
    f.http.put(
        &format!("{MIRROR}/manifest.json.sig"),
        &sign(&f.key, other.as_bytes()),
    );
    f.four_misses();
    let err = f.updater().round().expect_err("mirror differs");
    assert!(err.contains("mirror manifest differs"), "{err}");
    assert_eq!(f.installs(), Vec::<String>::new());
}

#[test]
fn keeps_a_partial_download_while_up_to_date() {
    let f = Fixture::new();
    f.publish("0.250", b"same", true);
    std::fs::create_dir_all(&f.paths.cache).expect("cache");
    let partial = f.paths.cache.join("tahtapilot_0.251_amd64.deb.part");
    std::fs::write(&partial, b"interrupted").expect("part");
    f.updater().round().expect("round");
    assert_eq!(f.state().last_result, "up-to-date");
    assert!(partial.exists());
}

#[test]
fn every_round_checks() {
    let f = Fixture::new();
    f.publish("0.250", b"same", true);
    f.updater().round().expect("round");
    f.advance(Duration::from_mins(1));
    f.updater().round().expect("round");
    let latest = format!("{GITHUB}/latest/manifest.json@0");
    assert_eq!(f.http.opened().iter().filter(|u| **u == latest).count(), 2);
}
