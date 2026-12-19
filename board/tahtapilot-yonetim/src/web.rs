//! What the board's browsers may do, for every account: sites that stay
//! closed, the page they begin with, bookmarks, what they forget. Told with
//! the browsers' own policies, in Chrome, Chromium and Firefox (ADR 0034).

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Map, Value, json};

use crate::{
    board::{Answer, Failure},
    login::{write, write_by},
    show,
};

const SITES: usize = 500;
const MARKS: usize = 50;
const NAME: usize = 60;

pub struct Places {
    /// What was chosen, for us to read again.
    own: PathBuf,
    /// Chrome and Chromium read every file of their folder; this one is ours.
    chrome: [PathBuf; 2],
    /// Firefox reads this one instead of its package's.
    firefox: PathBuf,
    /// The package's, with the ministry's certificates.
    package: PathBuf,
    /// There while Pardus's own restrictions (eta-kisit) are on.
    kisit: PathBuf,
    programs: [(&'static str, PathBuf); 3],
}

impl Places {
    pub fn real() -> Self {
        Self::at(Path::new("/"))
    }

    fn at(root: &Path) -> Self {
        Self {
            own: root.join("etc/tahtapilot/tarayici.json"),
            chrome: [
                root.join("etc/opt/chrome/policies/managed/tahtapilot.json"),
                root.join("etc/chromium/policies/managed/tahtapilot.json"),
            ],
            firefox: root.join("etc/firefox/policies/policies.json"),
            package: root.join("usr/share/firefox-esr/distribution/policies.json"),
            kisit: root.join("var/lib/eta/eta-kisit/applied_profile.lock.json"),
            programs: [
                ("Google Chrome", root.join("opt/google/chrome/chrome")),
                ("Firefox", root.join("usr/lib/firefox-esr/firefox-esr")),
                ("Chromium", root.join("usr/bin/chromium")),
            ],
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Rules {
    /// Names of sites; what is under them is closed too.
    blocked: Vec<String>,
    home: Option<String>,
    /// Name and address.
    marks: Vec<(String, String)>,
    /// No private windows.
    open: bool,
    /// Nothing stays when the browser closes.
    forget: bool,
    /// Google's safe search, which only Chrome can be told.
    safe: bool,
}

impl Rules {
    fn read(from: &Value) -> Result<Self, Failure> {
        let list = |key: &'static str, most: usize| {
            let all = from[key].as_array().filter(|a| a.len() <= most);
            all.ok_or_else(|| Failure::wrong(key))
        };
        let flag = |key: &str| from[key].as_bool().ok_or_else(|| Failure::wrong(key));
        let mut blocked = list("blocked", SITES)?
            .iter()
            .map(|s| s.as_str().filter(|s| site(s)).map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| Failure::wrong("blocked"))?;
        blocked.sort();
        blocked.dedup();
        let home = match &from["home"] {
            Value::Null => None,
            home => Some(show::address(home.as_str().unwrap_or_default())?.to_owned()),
        };
        let mark = |m: &Value| {
            let name = m["name"].as_str().map_or_default(str::trim);
            if name.is_empty() || name.chars().count() > NAME || name.contains(char::is_control) {
                return Err(Failure::wrong("marks"));
            }
            let address = show::address(m["address"].as_str().unwrap_or_default())?;
            Ok((name.to_owned(), address.to_owned()))
        };
        Ok(Self {
            blocked,
            home,
            marks: list("marks", MARKS)?
                .iter()
                .map(mark)
                .collect::<Result<_, _>>()?,
            open: flag("open")?,
            forget: flag("forget")?,
            safe: flag("safe")?,
        })
    }

    fn told(&self) -> Value {
        let mark = |(name, address): &(String, String)| json!({ "name": name, "address": address });
        json!({
            "blocked": self.blocked,
            "home": self.home,
            "marks": self.marks.iter().map(mark).collect::<Vec<_>>(),
            "open": self.open,
            "forget": self.forget,
            "safe": self.safe,
        })
    }

    /// Both kinds of browser read the same list.
    fn managed(&self) -> Value {
        let mark = |(name, url): &(String, String)| json!({ "name": name, "url": url });
        let first = json!({ "toplevel_name": "Sınıf" });
        std::iter::once(first)
            .chain(self.marks.iter().map(mark))
            .collect()
    }

    fn chrome(&self) -> Map<String, Value> {
        let mut all = Map::new();
        let mut put = |key: &str, value: Value| all.insert(key.to_owned(), value);
        if !self.blocked.is_empty() {
            put("URLBlocklist", json!(self.blocked));
        }
        if let Some(home) = &self.home {
            put("HomepageLocation", json!(home));
            put("HomepageIsNewTabPage", json!(false));
            put("ShowHomeButton", json!(true));
            // 4: the pages of the list.
            put("RestoreOnStartup", json!(4));
            put("RestoreOnStartupURLs", json!([home]));
        }
        if !self.marks.is_empty() {
            put("ManagedBookmarks", self.managed());
            put("BookmarkBarEnabled", json!(true));
        }
        if self.open {
            // 1: none.
            put("IncognitoModeAvailability", json!(1));
        }
        if self.forget {
            let kinds = [
                "browsing_history",
                "download_history",
                "cookies_and_other_site_data",
                "cached_images_and_files",
                "autofill",
                "hosted_app_data",
            ];
            put("ClearBrowsingDataOnExitList", json!(kinds));
            // 0: no account of Chrome itself, which clearing would leave in.
            put("BrowserSignin", json!(0));
            put("PasswordManagerEnabled", json!(false));
        }
        if self.safe {
            put("ForceGoogleSafeSearch", json!(true));
        }
        all
    }

    fn firefox(&self) -> Map<String, Value> {
        let mut all = Map::new();
        let mut put = |key: &str, value: Value| all.insert(key.to_owned(), value);
        if !self.blocked.is_empty() {
            let of = |s: &String| format!("*://*.{s}/*");
            let sites: Vec<String> = self.blocked.iter().map(of).collect();
            put("WebsiteFilter", json!({ "Block": sites }));
        }
        if let Some(home) = &self.home {
            let home = json!({ "URL": home, "Locked": true, "StartPage": "homepage-locked" });
            put("Homepage", home);
            put("ShowHomeButton", json!(true));
        }
        if !self.marks.is_empty() {
            put("ManagedBookmarks", self.managed());
            put("DisplayBookmarksToolbar", json!("always"));
        }
        if self.open {
            put("DisablePrivateBrowsing", json!(true));
        }
        if self.forget {
            let kinds = ["Cache", "Cookies", "FormData", "History", "Sessions"];
            let mut kinds: Map<String, Value> = kinds
                .map(|k| (k.to_owned(), json!(true)))
                .into_iter()
                .collect();
            kinds.insert("Locked".to_owned(), json!(true));
            put("SanitizeOnShutdown", Value::Object(kinds));
            put("OfferToSaveLogins", json!(false));
        }
        all
    }
}

/// A site's name as the browsers know it: `xn--` for other letters.
fn site(name: &str) -> bool {
    let part = |p: &str| {
        let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
        !p.is_empty() && p.len() < 64 && p.bytes().all(plain) && !p.starts_with('-')
    };
    name.len() < 254 && name.contains('.') && name.split('.').all(part)
}

pub fn answer(at: &Places, what: &str, with: &Value) -> Answer {
    match what {
        "get" => get(at),
        "set" => set(at, &Rules::read(with)?).map(|()| Value::Null),
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

fn get(at: &Places) -> Answer {
    let there = at.programs.iter().filter(|(_, p)| p.exists());
    Ok(json!({
        "browsers": there.map(|(name, _)| name).collect::<Vec<_>>(),
        "rules": kept(&at.own)?.rules.told(),
        "kisit": at.kisit.exists(),
    }))
}

/// What we laid before.
#[derive(Default)]
struct Kept {
    rules: Rules,
    /// Firefox's file is ours; the package's removal reads this too.
    firefox: bool,
}

/// One that cannot be read is told, not taken for none: the next change
/// would throw its rules away.
fn kept(file: &Path) -> Result<Kept, Failure> {
    let text = match fs::read_to_string(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Kept::default()),
        text => text.map_err(|e| Failure::io(&e, file.display()))?,
    };
    let all: Value =
        serde_json::from_str(&text).map_err(|e| Failure::new("program", e.to_string()))?;
    Ok(Kept {
        rules: Rules::read(&all)?,
        firefox: all["firefox"] == true,
    })
}

fn set(at: &Places, rules: &Rules) -> Result<(), Failure> {
    let before = kept(&at.own)?;
    let there = fs::exists(&at.firefox).map_err(|e| Failure::io(&e, at.firefox.display()))?;
    let foreign = there && !before.firefox;
    // Whoever wrote that one, it was not us.
    if foreign && !rules.firefox().is_empty() {
        let file = at.firefox.display().to_string();
        return Err(Failure::new("tarayici-baska", file));
    }
    lay(at, rules, foreign).inspect_err(|_| {
        // What is shown must be what the browsers were told.
        let _ = lay(at, &before.rules, foreign);
    })
}

fn lay(at: &Places, rules: &Rules, foreign: bool) -> Result<(), Failure> {
    let none = *rules == Rules::default();
    let text = |all: Value| format!("{all:#}\n");
    let chrome = (!none).then(|| text(Value::Object(rules.chrome())));
    // Ours takes the place of the package's whole file: its certificates stay.
    let firefox = if rules.firefox().is_empty() {
        None
    } else {
        let mut all = rules.firefox();
        if let Some(certificates) = certificates(&at.package)? {
            all.insert(CERTIFICATES.to_owned(), certificates);
        }
        Some(text(json!({ "policies": all })))
    };
    // First, so that what follows is known to be ours, and gone last.
    if !none {
        let mut own = rules.told();
        own["firefox"] = json!(firefox.is_some());
        write(&at.own, Some(&text(own)))?;
    }
    for file in &at.chrome {
        // Chrome reads whatever is beside it.
        let new = file.parent().and_then(Path::parent);
        let new = new.unwrap_or(file).join("tahtapilot.yeni");
        write_by(&new, file, chrome.as_deref())?;
    }
    if !foreign {
        write(&at.firefox, firefox.as_deref())?;
    }
    if none {
        write(&at.own, None)?;
    }
    Ok(())
}

const CERTIFICATES: &str = "Certificates";

/// The ministry's, without which its network would not open a page in
/// Firefox: a file that cannot be read stops us. The rest of it is not taken:
/// eta-kisit writes there what holds only while it is on.
fn certificates(file: &Path) -> Result<Option<Value>, Failure> {
    let text = match fs::read_to_string(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        text => text.map_err(|e| Failure::io(&e, file.display()))?,
    };
    let all: Value =
        serde_json::from_str(&text).map_err(|e| Failure::new("program", e.to_string()))?;
    Ok(all["policies"].get(CERTIFICATES).cloned())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Root(PathBuf);

    impl Root {
        fn new(name: &str) -> Self {
            let at = std::env::temp_dir().join(format!("tp-web-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&at);
            fs::create_dir_all(&at).unwrap();
            Self(at)
        }

        fn put(&self, at: &str, text: &str) {
            write(&self.0.join(at), Some(text)).unwrap();
        }

        fn read(&self, at: &str) -> Value {
            let text = fs::read_to_string(self.0.join(at)).unwrap();
            serde_json::from_str(&text).unwrap()
        }

        fn ask(&self, what: &str, with: &Value) -> Answer {
            answer(&Places::at(&self.0), what, with)
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const CHROME: &str = "etc/opt/chrome/policies/managed/tahtapilot.json";
    const FIREFOX: &str = "etc/firefox/policies/policies.json";
    const PACKAGE: &str = "usr/share/firefox-esr/distribution/policies.json";

    fn nothing() -> Value {
        json!({ "blocked": [], "home": null, "marks": [], "open": false, "forget": false, "safe": false })
    }

    fn all() -> Value {
        json!({
            "blocked": ["oyun.com", "example.com", "oyun.com"],
            "home": "https://www.eba.gov.tr",
            "marks": [{ "name": " EBA ", "address": "https://www.eba.gov.tr" }],
            "open": true, "forget": true, "safe": true,
        })
    }

    #[test]
    fn every_browser_is_told_in_its_own_words() {
        let root = Root::new("hepsi");
        root.put(
            PACKAGE,
            r#"{"policies":{"Certificates":{"Install":["MEB1.crt"]},"DNSOverHTTPS":{}}}"#,
        );
        root.ask("set", &all()).unwrap();
        let chrome = root.read(CHROME);
        assert_eq!(
            chrome,
            root.read("etc/chromium/policies/managed/tahtapilot.json")
        );
        assert_eq!(chrome["URLBlocklist"], json!(["example.com", "oyun.com"]));
        assert_eq!(
            chrome["RestoreOnStartupURLs"],
            json!(["https://www.eba.gov.tr"])
        );
        assert_eq!(chrome["ManagedBookmarks"][1]["name"], "EBA");
        assert_eq!(chrome["IncognitoModeAvailability"], 1);
        assert_eq!(chrome["BrowserSignin"], 0);
        assert_eq!(chrome["PasswordManagerEnabled"], false);
        let cleared = chrome["ClearBrowsingDataOnExitList"].as_array().unwrap();
        assert!(cleared.contains(&json!("cookies_and_other_site_data")));
        assert!(!cleared.contains(&json!("password_signin")));
        assert_eq!(chrome["ForceGoogleSafeSearch"], true);
        let firefox = &root.read(FIREFOX)["policies"];
        assert_eq!(firefox["Certificates"]["Install"][0], "MEB1.crt");
        assert_eq!(firefox["WebsiteFilter"]["Block"][1], "*://*.oyun.com/*");
        assert_eq!(firefox["Homepage"]["URL"], "https://www.eba.gov.tr");
        assert_eq!(firefox["Homepage"]["StartPage"], "homepage-locked");
        assert_eq!(firefox["SanitizeOnShutdown"]["Cookies"], true);
        assert_eq!(firefox["DisablePrivateBrowsing"], true);
        assert_eq!(firefox["OfferToSaveLogins"], false);
        assert_eq!(firefox["ManagedBookmarks"][1]["name"], "EBA");
        // What eta-kisit put there is not ours to keep.
        assert!(firefox.get("DNSOverHTTPS").is_none());
        // Nothing but our file where Chrome reads every file.
        let beside = fs::read_dir(root.0.join("etc/opt/chrome/policies/managed")).unwrap();
        assert_eq!(beside.count(), 1);
        let rules = &root.ask("get", &json!({})).unwrap()["rules"];
        assert_eq!(rules["blocked"], json!(["example.com", "oyun.com"]));
        assert_eq!(rules["marks"][0]["name"], "EBA");
    }

    #[test]
    fn without_rules_nothing_of_ours_stays() {
        let root = Root::new("bos");
        root.ask("set", &all()).unwrap();
        // Firefox has no word for this one: the package's file counts again.
        let mut safe = nothing();
        safe["safe"] = json!(true);
        root.ask("set", &safe).unwrap();
        assert!(root.0.join(CHROME).exists() && !root.0.join(FIREFOX).exists());
        root.ask("set", &nothing()).unwrap();
        assert!(!root.0.join(CHROME).exists());
        assert!(!root.0.join("etc/tahtapilot/tarayici.json").exists());
        assert_eq!(root.ask("get", &json!({})).unwrap()["rules"], nothing());
    }

    #[test]
    fn somebody_elses_file_is_left_alone() {
        let root = Root::new("baska");
        root.put(FIREFOX, "{}");
        assert_eq!(root.ask("set", &all()).unwrap_err().code, "tarayici-baska");
        assert_eq!(root.read(FIREFOX), json!({}));
        assert!(!root.0.join(CHROME).exists());
        // What Firefox has no word for goes on without it, and leaves it be.
        let mut safe = nothing();
        safe["safe"] = json!(true);
        root.ask("set", &safe).unwrap();
        root.ask("set", &nothing()).unwrap();
        assert_eq!(root.read(FIREFOX), json!({}));
    }

    #[test]
    fn what_could_not_be_laid_is_not_shown() {
        let root = Root::new("yarim");
        let mut first = nothing();
        first["blocked"] = json!(["a.com"]);
        root.ask("set", &first).unwrap();
        fs::remove_file(root.0.join(FIREFOX)).unwrap();
        fs::create_dir(root.0.join(FIREFOX)).unwrap();
        assert!(root.ask("set", &all()).is_err());
        assert_eq!(root.ask("get", &json!({})).unwrap()["rules"], first);
        assert_eq!(root.read(CHROME)["URLBlocklist"], json!(["a.com"]));
    }

    #[test]
    fn rules_that_cannot_be_read_are_not_lost() {
        let root = Root::new("okunmaz");
        root.put("etc/tahtapilot/tarayici.json", "{");
        assert!(root.ask("get", &json!({})).is_err());
        assert!(root.ask("set", &all()).is_err());
        assert!(!root.0.join(CHROME).exists());
    }

    #[test]
    fn a_package_file_that_cannot_be_read_stops_it() {
        let root = Root::new("bozuk");
        root.put(PACKAGE, "{");
        assert_eq!(root.ask("set", &all()).unwrap_err().code, "program");
        assert!(!root.0.join(CHROME).exists());
    }

    #[test]
    fn only_sites_and_pages_are_taken() {
        let root = Root::new("yanlis");
        for site in [
            "*",
            "com",
            "a..com",
            "https://a.com",
            "a.com/x",
            "A.com",
            "-a.com",
            "a.com.",
        ] {
            let mut with = nothing();
            with["blocked"] = json!([site]);
            assert!(root.ask("set", &with).is_err(), "{site}");
        }
        for (key, value) in [
            ("home", json!("javascript:alert(1)")),
            ("home", json!("file:///etc")),
            ("marks", json!([{ "name": "", "address": "https://a.com" }])),
            ("marks", json!([{ "name": "a", "address": "a.com" }])),
            ("open", Value::Null),
        ] {
            let mut with = nothing();
            with[key] = value;
            assert!(root.ask("set", &with).is_err(), "{key}");
        }
        assert!(!root.0.join("etc").exists());
    }

    #[test]
    fn the_browsers_that_are_there_are_named() {
        let root = Root::new("adlar");
        root.put("opt/google/chrome/chrome", "");
        root.put("var/lib/eta/eta-kisit/applied_profile.lock.json", "{}");
        let said = root.ask("get", &json!({})).unwrap();
        assert_eq!(said["browsers"], json!(["Google Chrome"]));
        assert_eq!(said["kisit"], true);
    }
}
