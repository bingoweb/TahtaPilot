//! What the board's browsers may do, for every account: sites that stay
//! closed, bookmarks, what they forget. Told with the policies Chrome, Edge
//! and Firefox read from the registry (ADR 0034 does it for Pardus). What
//! somebody else laid there is never written over.
//!
//! No page to begin with: Chrome and Edge take one only on a computer that
//! belongs to a domain.

use std::{
    collections::BTreeSet,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};
use windows_registry::{Key, LOCAL_MACHINE};

use super::{Answer, Failure};

const SITES: usize = 500;
const MARKS: usize = 50;
const NAME: usize = 60;

const CHROME: &str = r"Policies\Google\Chrome";
const EDGE: &str = r"Policies\Microsoft\Edge";
const FIREFOX: &str = r"Policies\Mozilla\Firefox";

#[derive(Clone, Debug, Default, PartialEq)]
struct Rules {
    /// Names of sites; what is under them is closed too.
    blocked: Vec<String>,
    /// Name and address.
    marks: Vec<(String, String)>,
    /// No private windows.
    open: bool,
    /// Nothing stays when the browser closes.
    forget: bool,
    /// Google's safe search.
    safe: bool,
}

impl Rules {
    fn read(from: &Value) -> Result<Self, Failure> {
        let list = |key: &'static str, most: usize| {
            let all = from[key].as_array().filter(|a| a.len() <= most);
            all.ok_or_else(|| Failure::wrong(key))
        };
        let flag = |key: &str| from[key].as_bool().ok_or_else(|| Failure::wrong(key));
        if !from["home"].is_null() {
            return Err(Failure::wrong("home"));
        }
        let mut blocked = list("blocked", SITES)?
            .iter()
            .map(|s| s.as_str().filter(|s| site(s)).map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| Failure::wrong("blocked"))?;
        blocked.sort();
        blocked.dedup();
        let mark = |m: &Value| {
            let name = m["name"].as_str().unwrap_or_default().trim();
            if name.is_empty() || name.chars().count() > NAME || name.contains(char::is_control) {
                return Err(Failure::wrong("marks"));
            }
            let address = m["address"].as_str().unwrap_or_default();
            let address =
                tp_plan::scenes::address(address).ok_or_else(|| Failure::wrong("address"))?;
            Ok((name.to_owned(), address.to_owned()))
        };
        Ok(Self {
            blocked,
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
            "home": null,
            "marks": self.marks.iter().map(mark).collect::<Vec<_>>(),
            "open": self.open,
            "forget": self.forget,
            "safe": self.safe,
        })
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

#[derive(Debug)]
enum Data {
    Text(String),
    Lines(String),
    Number(u32),
}

/// One value of the registry that the rules want there.
#[derive(Debug)]
struct Policy {
    key: String,
    name: String,
    data: Data,
}

/// The key holds a list: anything in it that we did not write would be taken
/// as part of ours.
fn is_list(key: &str) -> bool {
    [
        "URLBlocklist",
        "ClearBrowsingDataOnExitList",
        r"WebsiteFilter\Block",
    ]
    .iter()
    .any(|end| key.ends_with(end))
}

fn policies(rules: &Rules) -> Vec<Policy> {
    let mut all = Vec::new();
    let mut put = |key: &str, name: &str, data: Data| {
        all.push(Policy {
            key: key.to_owned(),
            name: name.to_owned(),
            data,
        });
    };
    let marks = |named: &str| {
        let mark = |(name, url): &(String, String)| json!({ "name": name, "url": url });
        let first = json!({ named: "Sınıf" });
        let all: Value = std::iter::once(first)
            .chain(rules.marks.iter().map(mark))
            .collect();
        all.to_string()
    };
    for browser in [CHROME, EDGE] {
        for (at, site) in (1..).zip(&rules.blocked) {
            let list = format!(r"{browser}\URLBlocklist");
            put(&list, &at.to_string(), Data::Text(site.clone()));
        }
    }
    for (at, site) in (1..).zip(&rules.blocked) {
        let list = format!(r"{FIREFOX}\WebsiteFilter\Block");
        put(
            &list,
            &at.to_string(),
            Data::Text(format!("*://*.{site}/*")),
        );
    }
    if !rules.marks.is_empty() {
        let toplevel = marks("toplevel_name");
        put(CHROME, "ManagedBookmarks", Data::Text(toplevel.clone()));
        put(CHROME, "BookmarkBarEnabled", Data::Number(1));
        put(EDGE, "ManagedFavorites", Data::Text(toplevel.clone()));
        put(EDGE, "FavoritesBarEnabled", Data::Number(1));
        put(FIREFOX, "ManagedBookmarks", Data::Lines(toplevel));
        put(
            FIREFOX,
            "DisplayBookmarksToolbar",
            Data::Text("always".to_owned()),
        );
    }
    if rules.open {
        // 1: none.
        put(CHROME, "IncognitoModeAvailability", Data::Number(1));
        put(EDGE, "InPrivateModeAvailability", Data::Number(1));
        put(FIREFOX, "DisablePrivateBrowsing", Data::Number(1));
    }
    if rules.forget {
        let kinds = [
            "browsing_history",
            "download_history",
            "cookies_and_other_site_data",
            "cached_images_and_files",
            "autofill",
            "hosted_app_data",
        ];
        for (at, kind) in (1..).zip(kinds) {
            let list = format!(r"{CHROME}\ClearBrowsingDataOnExitList");
            put(&list, &at.to_string(), Data::Text(kind.to_owned()));
        }
        // Edge's clearing takes the saved passwords too unless it is told
        // not to; written first, so it is never there without this.
        put(EDGE, "PasswordDeleteOnBrowserCloseEnabled", Data::Number(1));
        put(EDGE, "ClearBrowsingDataOnExit", Data::Number(1));
        // 0: no account of the browser itself, which clearing would leave in.
        for browser in [CHROME, EDGE] {
            put(browser, "BrowserSignin", Data::Number(0));
            put(browser, "PasswordManagerEnabled", Data::Number(0));
        }
        let firefox = format!(r"{FIREFOX}\SanitizeOnShutdown");
        for kind in [
            "Cache", "Cookies", "FormData", "History", "Sessions", "Locked",
        ] {
            put(&firefox, kind, Data::Number(1));
        }
        put(FIREFOX, "OfferToSaveLogins", Data::Number(0));
    }
    if rules.safe {
        put(CHROME, "ForceGoogleSafeSearch", Data::Number(1));
        put(EDGE, "ForceGoogleSafeSearch", Data::Number(1));
    }
    all
}

struct Places {
    /// The policies' hive and the path to them in it.
    hive: &'static Key,
    under: String,
    /// What was chosen and what was written, for us to read again.
    own: PathBuf,
    programs: Vec<(&'static str, PathBuf)>,
}

impl Places {
    fn real() -> Self {
        let folder = |name: &str, otherwise: &str| {
            std::env::var_os(name).map_or_else(|| PathBuf::from(otherwise), PathBuf::from)
        };
        let data = folder("ProgramData", "C:/ProgramData");
        let program = folder("ProgramFiles", "C:/Program Files");
        let old = folder("ProgramFiles(x86)", "C:/Program Files (x86)");
        let chrome = r"Google\Chrome\Application\chrome.exe";
        Self {
            hive: LOCAL_MACHINE,
            under: "SOFTWARE".to_owned(),
            own: data.join(r"TahtaPilot\tarayici.json"),
            programs: vec![
                ("Google Chrome", program.join(chrome)),
                ("Google Chrome", old.join(chrome)),
                (
                    "Microsoft Edge",
                    old.join(r"Microsoft\Edge\Application\msedge.exe"),
                ),
                ("Firefox", program.join(r"Mozilla Firefox\firefox.exe")),
            ],
        }
    }

    fn path(&self, key: &str) -> String {
        format!(r"{}\{key}", self.under)
    }
}

/// What we laid before: the rules, and the values that are therefore ours.
#[derive(Default)]
struct Before {
    rules: Rules,
    written: BTreeSet<(String, String)>,
}

/// One that cannot be read is told, not taken for none: the next change
/// would not know its own values any more.
fn kept(file: &Path) -> Result<Before, Failure> {
    let text = match fs::read_to_string(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Before::default()),
        text => text.map_err(|e| Failure::io(&e, file.display()))?,
    };
    let wrong = || Failure::new("program", file.display().to_string());
    let all: Value = serde_json::from_str(&text).map_err(|_| wrong())?;
    let written = all["written"].as_array().ok_or_else(wrong)?;
    let pair = |one: &Value| Some((one[0].as_str()?.to_owned(), one[1].as_str()?.to_owned()));
    Ok(Before {
        rules: Rules::read(&all["rules"])?,
        written: written.iter().filter_map(pair).collect(),
    })
}

fn keep(file: &Path, rules: &Rules, written: &BTreeSet<(String, String)>) -> Result<(), Failure> {
    let io = |e: std::io::Error| Failure::io(&e, file.display());
    if written.is_empty() {
        return match fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(e)),
            _ => Ok(()),
        };
    }
    let all = json!({ "rules": rules.told(), "written": written });
    let new = file.with_extension("yeni");
    // On the disk before it takes the old one's place: an empty record would
    // leave rules that nothing could lift any more.
    let mut record = fs::File::create(&new).map_err(io)?;
    record.write_all(all.to_string().as_bytes()).map_err(io)?;
    record.sync_all().map_err(io)?;
    drop(record);
    fs::rename(&new, file).map_err(io)
}

fn registry(error: &windows_registry::Result<()>) -> Result<(), Failure> {
    // Not there is what a removal wants.
    const NOT_FOUND: i32 = 0x8007_0002_u32.cast_signed();
    match error {
        Ok(()) => Ok(()),
        Err(e) if e.code().0 == NOT_FOUND => Ok(()),
        Err(e) => Err(Failure::new("olmadi", e.to_string())),
    }
}

fn get(at: &Places) -> Answer {
    let mut browsers: Vec<&str> = at
        .programs
        .iter()
        .filter(|(_, program)| program.exists())
        .map(|(name, _)| *name)
        .collect();
    browsers.dedup();
    Ok(json!({
        "browsers": browsers,
        "rules": kept(&at.own)?.rules.told(),
        "kisit": false,
    }))
}

/// Somebody else's value at a place we would write to.
fn foreign(at: &Places, wanted: &[Policy], ours: &BTreeSet<(String, String)>) -> Option<String> {
    let keys: BTreeSet<&str> = wanted.iter().map(|p| p.key.as_str()).collect();
    keys.into_iter().find_map(|key| {
        let there = at.hive.open(at.path(key)).ok()?;
        let mut values = there.values().ok()?;
        values.find_map(|(name, _)| {
            let wants = is_list(key) || wanted.iter().any(|p| p.key == key && p.name == name);
            let own = ours.contains(&(key.to_owned(), name.clone()));
            (wants && !own).then(|| format!(r"{key}\{name}"))
        })
    })
}

fn set(at: &Places, rules: &Rules) -> Result<(), Failure> {
    let before = kept(&at.own)?;
    let wanted = policies(rules);
    if let Some(value) = foreign(at, &wanted, &before.written) {
        return Err(Failure::new("tarayici-baska", value));
    }
    lay(at, rules, &wanted, &before.written).inspect_err(|_| {
        // What is shown must be what the browsers were told.
        let old = policies(&before.rules);
        let now = wanted.iter().map(|p| (p.key.clone(), p.name.clone()));
        let both = before.written.iter().cloned().chain(now).collect();
        let _ = lay(at, &before.rules, &old, &both);
    })
}

fn lay(
    at: &Places,
    rules: &Rules,
    wanted: &[Policy],
    written: &BTreeSet<(String, String)>,
) -> Result<(), Failure> {
    let new: BTreeSet<(String, String)> = wanted
        .iter()
        .map(|p| (p.key.clone(), p.name.clone()))
        .collect();
    // First, so that what follows is known to be ours.
    let both: BTreeSet<(String, String)> = written.union(&new).cloned().collect();
    keep(&at.own, rules, &both)?;
    for (key, name) in written.difference(&new) {
        if let Ok(there) = at.hive.options().write().open(at.path(key)) {
            registry(&there.remove_value(name))?;
        }
    }
    for policy in wanted {
        let there = at
            .hive
            .create(at.path(&policy.key))
            .map_err(|e| Failure::new("olmadi", e.to_string()))?;
        let name = &policy.name;
        match &policy.data {
            Data::Text(text) => there.set_string(name, text),
            Data::Lines(text) => there.set_multi_string(name, &[text]),
            Data::Number(number) => there.set_u32(name, *number),
        }
        .map_err(|e| Failure::new("olmadi", e.to_string()))?;
    }
    // The keys of lists that nothing is left in.
    let emptied: BTreeSet<&str> = written
        .iter()
        .map(|(key, _)| key.as_str())
        .filter(|key| is_list(key) || key.ends_with("SanitizeOnShutdown"))
        .filter(|key| !new.iter().any(|(k, _)| k == key))
        .collect();
    for key in emptied {
        let path = at.path(key);
        let empty = at.hive.open(&path).is_ok_and(|there| {
            let values = there.values().is_ok_and(|mut v| v.next().is_none());
            values && there.keys().is_ok_and(|mut k| k.next().is_none())
        });
        if empty {
            registry(&at.hive.remove_tree(&path))?;
        }
    }
    keep(&at.own, rules, &new)
}

/// Takes back every rule, for a program that is being removed: nobody could
/// lift them afterwards.
pub fn clear() -> Result<(), String> {
    set(&Places::real(), &Rules::default()).map_err(|e| format!("{}: {}", e.code, e.detail))
}

/// One change at a time: the second would not know what the first wrote.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub async fn answer(what: &str, with: &Value) -> Answer {
    let (what, with) = (what.to_owned(), with.clone());
    tokio::task::spawn_blocking(move || {
        let _held = ONE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let at = Places::real();
        match what.as_str() {
            "get" => get(&at),
            "set" => set(&at, &Rules::read(&with)?).map(|()| Value::Null),
            _ => Err(Failure::new("desteklenmiyor", what)),
        }
    })
    .await
    .map_err(|e| Failure::new("program", e.to_string()))?
}

#[cfg(test)]
mod tests;
