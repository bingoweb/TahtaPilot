//! What starts by itself at login: the `Run` keys and the start folders, of
//! the computer and of one account. It is switched off the way Task Manager
//! does it (`StartupApproved`), so nothing is removed and Task Manager shows
//! the same. An account's own entries are seen while its registry is loaded,
//! that is, while it is logged in.

use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};
use windows_registry::{Key, LOCAL_MACHINE, Type, USERS};

use super::{Answer, Failure};

const RUN: &str = r"Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const FOLDER: &str = r"Microsoft\Windows\Start Menu\Programs\StartUp";

/// One place entries come from.
struct Place {
    /// What an id of it begins with.
    id: &'static str,
    about: &'static str,
    hive: &'static Key,
    /// The `Run` key, for entries of the registry.
    run: Option<String>,
    /// The start folder, for entries that are files.
    folder: Option<PathBuf>,
    /// The key that says which of them are switched off.
    approved: String,
}

/// The computer's places, and those of one account.
struct Board {
    machine: &'static Key,
    /// The path to `Software` in the computer's hive.
    software: String,
    common: PathBuf,
    /// The account's hive and the path to its `Software` in it, and its
    /// start folder; nothing while it is not logged in.
    account: Option<(&'static Key, String, PathBuf)>,
}

impl Board {
    fn places(&self) -> Vec<Place> {
        let run = |id, about, run: String, approved: &str, hive, software: &str| Place {
            id,
            about,
            hive,
            run: Some(run),
            folder: None,
            approved: format!(r"{software}\{APPROVED}\{approved}"),
        };
        let software = &self.software;
        let mut all = vec![
            run(
                "hklm",
                "Bütün hesaplarda, kayıt defterinden",
                format!(r"{software}\{RUN}"),
                "Run",
                self.machine,
                software,
            ),
            run(
                "hklm32",
                "Bütün hesaplarda, kayıt defterinden",
                format!(r"{software}\WOW6432Node\{RUN}"),
                "Run32",
                self.machine,
                software,
            ),
            Place {
                id: "klasor",
                about: "Bütün hesaplarda, açılış klasöründen",
                hive: self.machine,
                run: None,
                folder: Some(self.common.clone()),
                approved: format!(r"{software}\{APPROVED}\StartupFolder"),
            },
        ];
        if let Some((hive, software, folder)) = &self.account {
            all.push(run(
                "kisi",
                "Bu hesapta, kayıt defterinden",
                format!(r"{software}\{RUN}"),
                "Run",
                hive,
                software,
            ));
            all.push(Place {
                id: "kisiklasor",
                about: "Bu hesapta, açılış klasöründen",
                hive,
                run: None,
                folder: Some(folder.clone()),
                approved: format!(r"{software}\{APPROVED}\StartupFolder"),
            });
        }
        all
    }
}

struct Entry {
    /// The name its registry value or its file has.
    name: String,
    command: String,
}

impl Place {
    fn entries(&self) -> Vec<Entry> {
        if let Some(run) = &self.run {
            let Ok(key) = self.hive.open(run) else {
                return Vec::new();
            };
            let Ok(values) = key.values() else {
                return Vec::new();
            };
            return values
                .filter(|(name, _)| !name.is_empty())
                .map(|(name, _)| Entry {
                    command: key.get_string(&name).unwrap_or_default(),
                    name,
                })
                .collect();
        }
        let Some(folder) = &self.folder else {
            return Vec::new();
        };
        let Ok(files) = fs::read_dir(folder) else {
            return Vec::new();
        };
        files
            .filter_map(Result::ok)
            .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))
            .filter_map(|f| {
                let name = f.file_name().into_string().ok()?;
                (!name.eq_ignore_ascii_case("desktop.ini")).then(|| Entry {
                    command: f.path().display().to_string(),
                    name,
                })
            })
            .collect()
    }

    /// An odd first byte is "switched off"; an entry nobody switched has none.
    fn on(&self, name: &str) -> bool {
        let said = self
            .hive
            .open(&self.approved)
            .and_then(|k| k.get_value(name));
        said.ok()
            .and_then(|v| v.first().copied())
            .is_none_or(|first| first & 1 == 0)
    }

    fn switch(&self, name: &str, on: bool) -> Result<(), Failure> {
        // As Task Manager writes it: 2 or 3, and since when it is off.
        let mut bytes = [0_u8; 12];
        bytes[0] = if on { 2 } else { 3 };
        if !on {
            let since = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            // Hundreds of nanoseconds since 1601.
            let since = (since + 11_644_473_600) * 10_000_000;
            bytes[4..].copy_from_slice(&since.to_le_bytes());
        }
        let failed = |e: String| Failure::new("olmadi", e);
        let key = self
            .hive
            .create(&self.approved)
            .map_err(|e| failed(e.to_string()))?;
        key.set_bytes(name, Type::Bytes, &bytes)
            .map_err(|e| failed(e.to_string()))
    }
}

fn get(board: &Board) -> Value {
    let all: Vec<Value> = board
        .places()
        .iter()
        .flat_map(|place| {
            place.entries().into_iter().map(move |entry| {
                let name = match &place.folder {
                    Some(_) => entry
                        .name
                        .rsplit_once('.')
                        .map_or(entry.name.as_str(), |(stem, _)| stem),
                    None => &entry.name,
                };
                json!({
                    "id": format!("{}:{}", place.id, entry.name),
                    "name": name,
                    "about": place.about,
                    "command": entry.command,
                    "on": place.on(&entry.name),
                    "system": true,
                    "part": false,
                })
            })
        })
        .collect();
    Value::Array(all)
}

fn set(board: &Board, with: &Value) -> Result<(), Failure> {
    let on = with["on"].as_bool().ok_or_else(|| Failure::wrong("on"))?;
    let id = with["id"].as_str().unwrap_or_default();
    let (from, name) = id.split_once(':').ok_or_else(|| Failure::wrong("id"))?;
    let places = board.places();
    let place = places.iter().find(|p| p.id == from);
    // Only what is really there: nothing else is written into the keys.
    let place = place
        .filter(|p| p.entries().iter().any(|e| e.name == name))
        .ok_or_else(|| Failure::new("yok", id))?;
    place.switch(name, on)
}

/// The account's number, under which its registry and profile are kept.
fn sid(user: &str) -> Option<String> {
    let users = sysinfo::Users::new_with_refreshed_list().ok()?;
    let found = users.iter().find(|u| u.name().eq_ignore_ascii_case(user));
    found.map(|u| u.id().to_string())
}

fn real(user: &str) -> Board {
    let data = std::env::var_os("ProgramData")
        .map_or_else(|| PathBuf::from("C:/ProgramData"), PathBuf::from);
    let account = sid(user).and_then(|sid| {
        // Loaded only while the account is logged in.
        USERS.open(format!(r"{sid}\Software")).ok()?;
        let list = LOCAL_MACHINE
            .open(format!(
                r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList\{sid}"
            ))
            .ok()?;
        let profile = PathBuf::from(list.get_string("ProfileImagePath").ok()?);
        let folder = profile.join(r"AppData\Roaming").join(FOLDER);
        Some((USERS, format!(r"{sid}\Software"), folder))
    });
    Board {
        machine: LOCAL_MACHINE,
        software: "SOFTWARE".to_owned(),
        common: data.join(FOLDER),
        account,
    }
}

pub async fn answer(what: &str, with: &Value) -> Answer {
    let (what, with) = (what.to_owned(), with.clone());
    tokio::task::spawn_blocking(move || {
        let board = real(with["user"].as_str().unwrap_or_default());
        match what.as_str() {
            "get" => Ok(get(&board)),
            "set" => set(&board, &with).map(|()| Value::Null),
            _ => Err(Failure::new("desteklenmiyor", what)),
        }
    })
    .await
    .map_err(|e| Failure::new("program", e.to_string()))?
}

#[cfg(test)]
mod tests;
