//! The policies are laid into a key of the one running the tests, never the
//! computer's own.

use windows_registry::CURRENT_USER;

use super::*;

/// A board of its own; its key goes with it.
struct Board {
    at: Places,
    root: String,
    _dir: tempfile::TempDir,
}

impl Drop for Board {
    fn drop(&mut self) {
        let _ = CURRENT_USER.remove_tree(&self.root);
    }
}

fn board(name: &str) -> Board {
    let dir = tempfile::tempdir().unwrap();
    let root = format!(r"Software\TahtaPilotTest\web-{}-{name}", std::process::id());
    let chrome = dir.path().join("chrome.exe");
    fs::write(&chrome, "").unwrap();
    let at = Places {
        hive: CURRENT_USER,
        under: root.clone(),
        own: dir.path().join("tarayici.json"),
        programs: vec![
            ("Google Chrome", chrome.clone()),
            ("Google Chrome", chrome),
            ("Firefox", dir.path().join("yok.exe")),
        ],
    };
    Board {
        at,
        root,
        _dir: dir,
    }
}

impl Board {
    fn set(&self, with: &Value) -> Result<(), Failure> {
        set(&self.at, &Rules::read(with)?)
    }

    fn text(&self, key: &str, name: &str) -> Option<String> {
        let there = CURRENT_USER.open(self.at.path(key)).ok()?;
        there.get_string(name).ok()
    }

    fn number(&self, key: &str, name: &str) -> Option<u32> {
        let there = CURRENT_USER.open(self.at.path(key)).ok()?;
        there.get_u32(name).ok()
    }

    fn there(&self, key: &str) -> bool {
        CURRENT_USER.open(self.at.path(key)).is_ok()
    }
}

fn rules(blocked: &[&str]) -> Value {
    json!({ "blocked": blocked, "home": null, "marks": [], "open": false, "forget": false, "safe": false })
}

#[test]
fn the_rules_are_told_to_the_browsers_and_taken_back() {
    let board = board("all");
    let all = json!({
        "blocked": ["friv.com", "poki.com"], "home": null,
        "marks": [{ "name": "EBA", "address": "https://eba.gov.tr" }],
        "open": true, "forget": true, "safe": true,
    });
    board.set(&all).unwrap();

    for browser in [CHROME, EDGE] {
        let list = format!(r"{browser}\URLBlocklist");
        assert_eq!(board.text(&list, "1").as_deref(), Some("friv.com"));
        assert_eq!(board.text(&list, "2").as_deref(), Some("poki.com"));
        assert_eq!(board.number(browser, "BrowserSignin"), Some(0));
        assert_eq!(board.number(browser, "ForceGoogleSafeSearch"), Some(1));
    }
    let firefox = format!(r"{FIREFOX}\WebsiteFilter\Block");
    assert_eq!(
        board.text(&firefox, "1").as_deref(),
        Some("*://*.friv.com/*")
    );
    let marks = board.text(CHROME, "ManagedBookmarks").unwrap();
    assert!(
        marks.contains("eba.gov.tr") && marks.contains("Sınıf"),
        "{marks}"
    );
    assert_eq!(board.number(CHROME, "IncognitoModeAvailability"), Some(1));
    assert_eq!(board.number(EDGE, "InPrivateModeAvailability"), Some(1));
    assert_eq!(board.number(EDGE, "ClearBrowsingDataOnExit"), Some(1));
    let passwords = board.number(EDGE, "PasswordDeleteOnBrowserCloseEnabled");
    assert_eq!(passwords, Some(1), "Edge would delete saved passwords");
    let clears = format!(r"{CHROME}\ClearBrowsingDataOnExitList");
    assert_eq!(
        board.text(&clears, "1").as_deref(),
        Some("browsing_history")
    );

    let said = get(&board.at).unwrap();
    assert_eq!(said["rules"], all);
    assert_eq!(said["browsers"], json!(["Google Chrome"]));

    board.set(&rules(&[])).unwrap();
    for key in [
        format!(r"{CHROME}\URLBlocklist"),
        format!(r"{EDGE}\URLBlocklist"),
        firefox,
        clears,
        format!(r"{FIREFOX}\SanitizeOnShutdown"),
    ] {
        assert!(!board.there(&key), "{key}");
    }
    assert_eq!(board.text(CHROME, "ManagedBookmarks"), None);
    assert_eq!(board.number(CHROME, "BrowserSignin"), None);
    assert!(!board.at.own.exists());
}

#[test]
fn a_shorter_list_leaves_nothing_behind() {
    let board = board("shorter");
    board.set(&rules(&["a.com", "b.com", "c.com"])).unwrap();
    board.set(&rules(&["c.com"])).unwrap();
    let list = format!(r"{CHROME}\URLBlocklist");
    assert_eq!(board.text(&list, "1").as_deref(), Some("c.com"));
    assert_eq!(board.text(&list, "2"), None);
    assert_eq!(board.text(&list, "3"), None);
}

#[test]
fn what_somebody_else_laid_is_not_written_over() {
    let board = board("foreign");
    let list = board.at.path(&format!(r"{EDGE}\URLBlocklist"));
    CURRENT_USER
        .create(&list)
        .unwrap()
        .set_string("7", "okul.example")
        .unwrap();
    let chrome = CURRENT_USER.create(board.at.path(CHROME)).unwrap();
    chrome.set_u32("ForceGoogleSafeSearch", 0).unwrap();
    chrome.set_string("SomethingElse", "x").unwrap();

    let refused = board.set(&rules(&["friv.com"])).unwrap_err();
    assert_eq!(refused.code, "tarayici-baska");
    assert_eq!(board.text(&format!(r"{CHROME}\URLBlocklist"), "1"), None);
    assert!(!board.at.own.exists());

    CURRENT_USER.remove_tree(&list).unwrap();
    // Their safe search is in the way only once we want to set it too.
    board.set(&rules(&["friv.com"])).unwrap();
    let mut safe = rules(&["friv.com"]);
    safe["safe"] = json!(true);
    assert_eq!(board.set(&safe).unwrap_err().code, "tarayici-baska");
    assert_eq!(board.number(CHROME, "ForceGoogleSafeSearch"), Some(0));
    board.set(&rules(&[])).unwrap();
    assert_eq!(board.text(CHROME, "SomethingElse").as_deref(), Some("x"));
}

#[test]
fn a_wrong_request_changes_nothing() {
    let board = board("wrong");
    let mut home = rules(&[]);
    home["home"] = json!("https://eba.gov.tr");
    let mut mark = rules(&[]);
    mark["marks"] = json!([{ "name": "x", "address": "file:///c:/windows" }]);
    for wrong in [home, mark, rules(&["*"]), rules(&["a b.com"])] {
        assert_eq!(board.set(&wrong).unwrap_err().code, "istek", "{wrong}");
    }
    assert!(!board.there(CHROME));
}

#[test]
fn a_board_nothing_was_laid_on_says_so() {
    let board = board("fresh");
    let said = get(&board.at).unwrap();
    assert_eq!(said["rules"], rules(&[]));
    assert_eq!(said["kisit"], false);
}
