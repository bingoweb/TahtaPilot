//! Windows' own habits that get in the way of a lesson: offers, news, the
//! game bar, sticks that start by themselves (ADR 0056). Each is a few
//! registry values. What stood there before is kept beside, so that switching
//! one off again leaves the board as it was found.

use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};
use windows_registry::{Key, LOCAL_MACHINE, USERS};

use super::{Answer, Failure};

const MEMORY: &str = r"SOFTWARE\TahtaPilot\Ayarlar";
/// Beside a kept value's name: there was none.
const NONE: &str = "|yok";

enum Want {
    Is(u32),
    /// Windows takes less for the same on some editions.
    AtMost(u32),
    /// A number written as text, without the bit that lets the keys start it;
    /// and what Windows has by itself.
    Quiet(u32),
}

struct Part {
    /// The logged-in account's, not the computer's.
    own: bool,
    path: &'static str,
    name: &'static str,
    want: Want,
    /// What Windows has by itself; nothing: no value at all.
    usual: Option<u32>,
}

const fn own(path: &'static str, name: &'static str, want: u32, usual: Option<u32>) -> Part {
    Part {
        own: true,
        path,
        name,
        want: Want::Is(want),
        usual,
    }
}

const fn all(path: &'static str, name: &'static str, want: u32, usual: Option<u32>) -> Part {
    Part {
        own: false,
        path,
        name,
        want: Want::Is(want),
        usual,
    }
}

const fn quiet(path: &'static str, usual: u32) -> Part {
    Part {
        own: true,
        path,
        name: "Flags",
        want: Want::Quiet(usual),
        usual: Some(usual),
    }
}

/// `StickyKeys`, `FilterKeys` and `ToggleKeys` share it: "a key pressed again
/// and again starts it".
const HOTKEY: u32 = 4;

const OFFERS: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";

const TWEAKS: [(&str, &[Part]); 9] = [
    (
        "oneriler",
        &[
            own(OFFERS, "SubscribedContent-338388Enabled", 0, None),
            own(OFFERS, "SubscribedContent-338389Enabled", 0, None),
            own(OFFERS, "SubscribedContent-310093Enabled", 0, None),
            own(OFFERS, "SubscribedContent-338393Enabled", 0, None),
            own(OFFERS, "SubscribedContent-353694Enabled", 0, None),
            own(OFFERS, "SubscribedContent-353696Enabled", 0, None),
            own(OFFERS, "SystemPaneSuggestionsEnabled", 0, None),
            own(OFFERS, "SilentInstalledAppsEnabled", 0, None),
            own(OFFERS, "SoftLandingEnabled", 0, None),
            own(OFFERS, "RotatingLockScreenOverlayEnabled", 0, None),
            own(
                r"Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement",
                "ScoobeSystemSettingEnabled",
                0,
                None,
            ),
        ],
    ),
    (
        "haberler",
        &[
            all(
                r"SOFTWARE\Policies\Microsoft\Windows\Windows Feeds",
                "EnableFeeds",
                0,
                None,
            ),
            // The same on Windows 11.
            all(
                r"SOFTWARE\Policies\Microsoft\Dsh",
                "AllowNewsAndInterests",
                0,
                None,
            ),
        ],
    ),
    (
        "arama",
        &[
            own(
                r"Software\Policies\Microsoft\Windows\Explorer",
                "DisableSearchBoxSuggestions",
                1,
                None,
            ),
            own(
                r"Software\Microsoft\Windows\CurrentVersion\Search",
                "BingSearchEnabled",
                0,
                None,
            ),
        ],
    ),
    (
        "oyun",
        &[
            all(
                r"SOFTWARE\Policies\Microsoft\Windows\GameDVR",
                "AllowGameDVR",
                0,
                None,
            ),
            own(
                r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
                "AppCaptureEnabled",
                0,
                None,
            ),
            own(r"System\GameConfigStore", "GameDVR_Enabled", 0, Some(1)),
        ],
    ),
    (
        "tuslar",
        &[
            quiet(r"Control Panel\Accessibility\StickyKeys", 510),
            quiet(r"Control Panel\Accessibility\Keyboard Response", 126),
            quiet(r"Control Panel\Accessibility\ToggleKeys", 62),
        ],
    ),
    (
        "otomatik",
        &[
            all(
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer",
                "NoDriveTypeAutoRun",
                255,
                None,
            ),
            all(
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer",
                "NoAutorun",
                1,
                None,
            ),
            own(
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers",
                "DisableAutoplay",
                1,
                Some(0),
            ),
        ],
    ),
    (
        "uzantilar",
        &[own(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
            "HideFileExt",
            0,
            Some(1),
        )],
    ),
    (
        "gizlilik",
        &[
            Part {
                own: false,
                path: r"SOFTWARE\Policies\Microsoft\Windows\DataCollection",
                name: "AllowTelemetry",
                want: Want::AtMost(1),
                usual: None,
            },
            all(
                r"SOFTWARE\Policies\Microsoft\Windows\AdvertisingInfo",
                "DisabledByGroupPolicy",
                1,
                None,
            ),
            all(
                r"SOFTWARE\Policies\Microsoft\Windows\System",
                "PublishUserActivities",
                0,
                None,
            ),
        ],
    ),
    (
        "acilis",
        &[all(
            r"SYSTEM\CurrentControlSet\Control\Session Manager\Power",
            "HiberbootEnabled",
            0,
            Some(1),
        )],
    ),
];

/// Where the values are; elsewhere in the tests.
struct Place {
    machine: &'static Key,
    /// Before every path of the computer; empty on a board.
    under: String,
    /// The account's hive, what goes before its paths, and its number;
    /// nothing while nobody is logged in.
    account: Option<(&'static Key, String, String)>,
    /// What the account is called.
    name: Option<String>,
}

fn failed(e: &impl ToString) -> Failure {
    Failure::new("olmadi", e.to_string())
}

impl Part {
    /// The hive and the whole path; an account's needs somebody there.
    fn at(&self, place: &Place) -> Option<(&'static Key, String)> {
        if self.own {
            let (hive, under, _) = place.account.as_ref()?;
            return Some((hive, format!(r"{under}{}", self.path)));
        }
        Some((place.machine, format!(r"{}{}", place.under, self.path)))
    }

    /// Whether the board does already as wished.
    fn done(&self, hive: &Key, path: &str) -> bool {
        let Ok(key) = hive.open(path) else {
            return false;
        };
        match self.want {
            Want::Is(wanted) => key.get_u32(self.name).is_ok_and(|now| now == wanted),
            Want::AtMost(most) => key.get_u32(self.name).is_ok_and(|now| now <= most),
            Want::Quiet(_) => flags(&key).is_some_and(|now| now & HOTKEY == 0),
        }
    }

    fn make(&self, hive: &Key, path: &str) -> windows_registry::Result<()> {
        let key = hive.create(path)?;
        match self.want {
            Want::Is(wanted) | Want::AtMost(wanted) => key.set_u32(self.name, wanted),
            Want::Quiet(usual) => {
                let now = flags(&key).unwrap_or(usual);
                key.set_string(self.name, (now & !HOTKEY).to_string())
            }
        }
    }

    /// Windows' own, when nobody knows what stood there before.
    fn usual(&self, hive: &Key, path: &str) -> windows_registry::Result<()> {
        let key = hive.create(path)?;
        match (&self.want, self.usual) {
            (Want::Quiet(usual), _) => {
                let now = flags(&key).unwrap_or(*usual);
                key.set_string(self.name, (now | HOTKEY).to_string())
            }
            (_, Some(number)) => key.set_u32(self.name, number),
            (_, None) => key.remove_value(self.name),
        }
    }

    /// Each account has its own memory.
    fn memory(&self, place: &Place, id: &str) -> (String, String) {
        let whose = match &place.account {
            Some((_, _, sid)) if self.own => sid.as_str(),
            _ => "tahta",
        };
        (
            format!(r"{}{MEMORY}\{id}\{whose}", place.under),
            format!("{}|{}", self.path, self.name),
        )
    }

    /// Keeps what stands there, also when it is already as wished: the way
    /// back is to what was found, not to Windows' own.
    fn apply(&self, place: &Place, id: &str) -> Result<(), Failure> {
        let (hive, path) = self.at(place).ok_or_else(nobody)?;
        let (kept, name) = self.memory(place, id);
        let kept = place.machine.create(kept).map_err(|e| failed(&e))?;
        let none = format!("{name}{NONE}");
        let done = self.done(hive, &path);
        if done && (kept.get_value(&name).is_ok() || kept.get_value(&none).is_ok()) {
            return Ok(());
        }
        let now = hive.open(&path).and_then(|key| key.get_value(self.name));
        // First kept, then changed: what stood there is never lost.
        if let Ok(value) = now {
            kept.set_value(&name, &value).map_err(|e| failed(&e))?;
            let _ = kept.remove_value(&none);
        } else {
            kept.set_u32(&none, 1).map_err(|e| failed(&e))?;
            let _ = kept.remove_value(&name);
        }
        if done {
            return Ok(());
        }
        self.make(hive, &path).map_err(|e| failed(&e))
    }

    /// What was kept goes back. A value somebody changed since then stays.
    fn put_back(&self, place: &Place, id: &str) -> Result<(), Failure> {
        let (hive, path) = self.at(place).ok_or_else(nobody)?;
        let (kept, name) = self.memory(place, id);
        let Ok(kept) = place.machine.options().read().write().open(kept) else {
            return Ok(());
        };
        let none = format!("{name}{NONE}");
        if self.done(hive, &path) {
            let key = hive.create(&path).map_err(|e| failed(&e))?;
            if let Ok(value) = kept.get_value(&name) {
                key.set_value(self.name, &value).map_err(|e| failed(&e))?;
            } else if kept.get_value(&none).is_ok() {
                key.remove_value(self.name).map_err(|e| failed(&e))?;
            }
        }
        let _ = kept.remove_value(&name);
        let _ = kept.remove_value(&none);
        Ok(())
    }
}

fn nobody() -> Failure {
    Failure::new("oturum", "")
}

fn flags(key: &Key) -> Option<u32> {
    key.get_string("Flags").ok()?.trim().parse().ok()
}

/// Whether the whole switch is on; null for what belongs to an account while
/// nobody is there.
fn whole(place: &Place, parts: &[Part]) -> Option<bool> {
    let each = |part: &Part| part.at(place).map(|(hive, path)| part.done(hive, &path));
    let all: Option<Vec<bool>> = parts.iter().map(each).collect();
    all.map(|all| all.into_iter().all(|one| one))
}

fn get(place: &Place) -> Value {
    let one = |(id, parts): &(&str, &[Part])| json!({ "id": id, "on": whole(place, parts) });
    let all: Vec<Value> = TWEAKS.iter().map(one).collect();
    json!({ "user": place.name, "all": all })
}

fn set(place: &Place, with: &Value) -> Result<(), Failure> {
    // Two pages at once would take each other's new value for the old one.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let on = with["on"].as_bool().ok_or_else(|| Failure::wrong("on"))?;
    let id = with["id"].as_str().unwrap_or_default();
    let (id, parts) = TWEAKS
        .iter()
        .find(|(name, _)| *name == id)
        .ok_or_else(|| Failure::wrong("id"))?;
    // Nobody there is said before the first change.
    if whole(place, parts).is_none() {
        return Err(nobody());
    }
    if on {
        let made = parts.iter().try_for_each(|part| part.apply(place, id));
        if made.is_err() {
            // Not half of it.
            for part in *parts {
                let _ = part.put_back(place, id);
            }
        }
        return made;
    }
    for part in *parts {
        part.put_back(place, id)?;
    }
    // It was found like this, or somebody else made it so: Windows' own then.
    if whole(place, parts) == Some(true) {
        for part in *parts {
            let (hive, path) = part.at(place).ok_or_else(nobody)?;
            part.usual(hive, &path).map_err(|e| failed(&e))?;
        }
    }
    Ok(())
}

/// Puts everything kept back, before the program goes: the computer's, and
/// that of the accounts whose registry is loaded.
fn clear(machine: &'static Key, users: &'static Key, under: &str) -> Result<(), Failure> {
    for (id, parts) in &TWEAKS {
        let Ok(kept) = machine.open(format!(r"{under}{MEMORY}\{id}")) else {
            continue;
        };
        let accounts: Vec<String> = kept.keys().map_or_default(Iterator::collect);
        for whose in accounts {
            let loaded = users.open(format!(r"{under}{whose}\Software")).is_ok();
            let place = Place {
                machine,
                under: under.to_owned(),
                account: loaded.then(|| (users, format!(r"{under}{whose}\"), whose.clone())),
                name: None,
            };
            for part in parts.iter().filter(|p| p.at(&place).is_some()) {
                part.put_back(&place, id)?;
            }
        }
    }
    Ok(())
}

pub fn leave() -> Result<(), String> {
    clear(LOCAL_MACHINE, USERS, "").map_err(|e| e.detail)
}

/// The account at the board, which the board itself finds out.
fn real(sid: Option<String>) -> Place {
    let account = sid.and_then(|sid| {
        // Loaded only while the account is logged in.
        USERS.open(format!(r"{sid}\Software")).ok()?;
        Some((USERS, format!(r"{sid}\"), sid))
    });
    // Windows writes it there at every logon, also for a domain's account.
    let name = account.as_ref().and_then(|(_, own, _)| {
        let session = USERS.open(format!(r"{own}Volatile Environment")).ok()?;
        session.get_string("USERNAME").ok()
    });
    Place {
        machine: LOCAL_MACHINE,
        under: String::new(),
        account,
        name,
    }
}

pub async fn answer(what: &str, with: &Value) -> Answer {
    let sid = crate::winscreen::console_user(what == "set").await;
    let (what, with) = (what.to_owned(), with.clone());
    tokio::task::spawn_blocking(move || {
        let place = real(sid);
        match what.as_str() {
            "get" => Ok(get(&place)),
            "set" => set(&place, &with).map(|()| Value::Null),
            _ => Err(Failure::new("desteklenmiyor", format!("tweaks.{what}"))),
        }
    })
    .await
    .map_err(|e| Failure::new("program", e.to_string()))?
}

#[cfg(test)]
mod tests {
    use windows_registry::CURRENT_USER;

    use super::*;

    const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows";

    struct Fake {
        place: Place,
        root: String,
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = CURRENT_USER.remove_tree(&self.root);
        }
    }

    fn fake(name: &str) -> Fake {
        let root = format!(
            r"Software\TahtaPilotTest\tweaks-{}-{name}",
            std::process::id()
        );
        let place = Place {
            machine: CURRENT_USER,
            under: format!(r"{root}\makine\"),
            account: Some((CURRENT_USER, format!(r"{root}\kisi\"), "kisi".to_owned())),
            name: Some("ogretmen".to_owned()),
        };
        CURRENT_USER.create(&root).unwrap();
        Fake { place, root }
    }

    fn on(place: &Place, id: &str) -> Value {
        let all = get(place);
        let one = all["all"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == id);
        one.unwrap()["on"].clone()
    }

    fn switch(place: &Place, id: &str, on: bool) {
        set(place, &json!({"id": id, "on": on})).unwrap();
    }

    #[test]
    fn every_one_goes_on_and_leaves_nothing_behind() {
        let fake = fake("hepsi");
        for (id, parts) in &TWEAKS {
            assert_eq!(on(&fake.place, id), false, "{id}");
            switch(&fake.place, id, true);
            assert_eq!(on(&fake.place, id), true, "{id}");
            switch(&fake.place, id, false);
            assert_eq!(on(&fake.place, id), false, "{id}");
            for part in *parts {
                let (hive, path) = part.at(&fake.place).unwrap();
                let now = hive.open(&path).and_then(|k| k.get_value(part.name));
                assert!(now.is_err(), "{id} {} was not there before", part.name);
            }
        }
    }

    #[test]
    fn what_stood_there_comes_back() {
        let fake = fake("eski");
        let (_, under, _) = fake.place.account.as_ref().unwrap();
        let key = |path: &str| CURRENT_USER.create(format!("{under}{path}")).unwrap();
        let keys = key(r"Control Panel\Accessibility\StickyKeys");
        keys.set_string("Flags", "511").unwrap();
        let store = key(r"System\GameConfigStore");
        store.set_u32("GameDVR_Enabled", 7).unwrap();
        for id in ["tuslar", "oyun"] {
            switch(&fake.place, id, true);
            // Asked twice, the first memory stays.
            switch(&fake.place, id, true);
        }
        assert_eq!(keys.get_string("Flags").unwrap(), "507");
        assert_eq!(store.get_u32("GameDVR_Enabled").unwrap(), 0);
        for id in ["tuslar", "oyun"] {
            switch(&fake.place, id, false);
        }
        assert_eq!(keys.get_string("Flags").unwrap(), "511");
        assert_eq!(store.get_u32("GameDVR_Enabled").unwrap(), 7);
    }

    #[test]
    fn one_somebody_else_made_goes_back_to_windows_own() {
        let fake = fake("baska");
        let (_, under, _) = fake.place.account.as_ref().unwrap();
        let (_, parts) = TWEAKS.iter().find(|t| t.0 == "uzantilar").unwrap();
        let advanced = CURRENT_USER
            .create(format!("{under}{}", parts[0].path))
            .unwrap();
        advanced.set_u32("HideFileExt", 0).unwrap();
        assert_eq!(on(&fake.place, "uzantilar"), true);
        switch(&fake.place, "uzantilar", false);
        assert_eq!(advanced.get_u32("HideFileExt").unwrap(), 1);
        // Less than asked is enough where Windows says so.
        let data = format!(r"{}{POLICY}\DataCollection", fake.place.under);
        let data = CURRENT_USER.create(data).unwrap();
        data.set_u32("AllowTelemetry", 0).unwrap();
        switch(&fake.place, "gizlilik", true);
        assert_eq!(data.get_u32("AllowTelemetry").unwrap(), 0);
        // And it is there again after the way back, though never changed.
        switch(&fake.place, "gizlilik", false);
        assert_eq!(on(&fake.place, "gizlilik"), false);
        assert_eq!(data.get_u32("AllowTelemetry").unwrap(), 0);
    }

    #[test]
    fn it_goes_back_before_the_program_goes() {
        let fake = fake("kaldir");
        let (_, own, _) = fake.place.account.as_ref().unwrap();
        // Both hives stand under one root here, as `clear` takes them.
        let under = own.strip_suffix(r"kisi\").unwrap().to_owned();
        let place = Place {
            machine: CURRENT_USER,
            under: under.clone(),
            account: Some((CURRENT_USER, own.clone(), "kisi".to_owned())),
            name: None,
        };
        CURRENT_USER.create(format!(r"{own}Software")).unwrap();
        let store = CURRENT_USER.create(format!(r"{own}System\GameConfigStore"));
        store.unwrap().set_u32("GameDVR_Enabled", 1).unwrap();
        for id in ["oyun", "acilis", "uzantilar"] {
            switch(&place, id, true);
        }
        clear(CURRENT_USER, CURRENT_USER, &under).unwrap();
        for id in ["oyun", "acilis", "uzantilar"] {
            assert_eq!(on(&place, id), false, "{id}");
        }
        let store = CURRENT_USER.open(format!(r"{own}System\GameConfigStore"));
        assert_eq!(store.unwrap().get_u32("GameDVR_Enabled").unwrap(), 1);
    }

    #[test]
    fn nobody_there_changes_nothing_of_an_account() {
        let mut fake = fake("kimse");
        fake.place.account = None;
        assert_eq!(on(&fake.place, "oyun"), Value::Null);
        assert_eq!(on(&fake.place, "haberler"), false);
        let refused = set(&fake.place, &json!({"id": "oyun", "on": true}));
        assert_eq!(refused.unwrap_err().code, "oturum");
        let policy = format!(r"{}{POLICY}\GameDVR", fake.place.under);
        assert!(CURRENT_USER.open(policy).is_err(), "not even its half");
        switch(&fake.place, "haberler", true);
        for with in [json!({"id": "yok", "on": true}), json!({"id": "haberler"})] {
            assert_eq!(set(&fake.place, &with).unwrap_err().code, "istek");
        }
    }
}
