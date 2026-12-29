//! The board's own bin: what is thrown away from the page is kept here until
//! it is put back or deleted for good (the page "Çöp kutusu"). Windows' bin
//! belongs to each account, and this program is none of them.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use super::files::{carry, copy, file_name, free, movable_inside, remove};
use super::{Answer, Failure};

static COUNT: AtomicU64 = AtomicU64::new(0);

fn bin() -> PathBuf {
    let data = std::env::var_os("ProgramData").unwrap_or_else(|| "C:\\ProgramData".into());
    PathBuf::from(data).join("TahtaPilot").join("cop")
}

/// Takes one thing into the bin.
pub fn put(from: &Path) -> Result<(), Failure> {
    let name = file_name(from);
    let about = fs::symlink_metadata(from).map_err(|e| Failure::io(&e, &name))?;
    let folder = about.is_dir();
    let size = (!folder).then_some(about.len());
    // To the second: 2026-12-22T21:30:00Z.
    let now = jiff::Timestamp::from_second(jiff::Timestamp::now().as_second()).unwrap_or_default();
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let id = format!("{:x}-{count}", now.as_second());
    let room = bin().join(&id);
    let failed = |e: io::Error| Failure::io(&e, &name);
    fs::create_dir_all(&room).map_err(failed)?;
    let into = room.join(&name);
    // What is left behind when the source cannot be taken away whole.
    let mut left = None;
    if fs::rename(from, &into).is_err() {
        // Another drive: copied, and only then taken away. The copy is the
        // only whole one once the taking away has begun, so it stays.
        if let Err(e) = copy(from, &into) {
            let _ = fs::remove_dir_all(&room);
            return Err(Failure::io(&e, &name));
        }
        if let Err(e) = remove(from) {
            left = Some(Failure::io(&e, &name));
        }
    }
    let note = json!({
        "name": name, "from": super::files::shown(from), "when": now,
        "folder": folder, "size": size,
    });
    fs::write(bin().join(format!("{id}.json")), note.to_string()).map_err(failed)?;
    left.map_or(Ok(()), Err)
}

pub fn answer(what: &str, with: &Value) -> Answer {
    match what {
        "list" => Ok(list()),
        "restore" | "delete" => each(what, with),
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

fn list() -> Value {
    let mut all: Vec<Value> = fs::read_dir(bin())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let file = e.file_name().to_string_lossy().into_owned();
            let id = file.strip_suffix(".json")?.to_owned();
            let mut note: Value = serde_json::from_str(&fs::read_to_string(e.path()).ok()?).ok()?;
            note["bin"] = json!(super::files::shown(&bin()));
            note["id"] = json!(id);
            Some(note)
        })
        .collect();
    all.sort_by(|a, b| b["when"].as_str().cmp(&a["when"].as_str()));
    Value::Array(all)
}

fn each(what: &str, with: &Value) -> Answer {
    let mut done = 0;
    let mut failed = Vec::new();
    for item in with["items"].as_array().into_iter().flatten() {
        let id = item["id"].as_str().unwrap_or_default();
        let plain = !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
        if !plain || item["bin"].as_str() != Some(&super::files::shown(&bin())) {
            return Err(Failure::wrong("items"));
        }
        let note_file = bin().join(format!("{id}.json"));
        let note: Option<Value> = fs::read_to_string(&note_file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
        // Another thing may have this name in the bin by now.
        let did = match note.filter(|n| n["when"] == item["when"]) {
            Some(note) => act(what, id, &note, &note_file),
            None => Err(Failure::new("yok", id)),
        };
        match did {
            Ok(()) => done += 1,
            Err(e) => {
                let name = item["name"].as_str().unwrap_or(id);
                failed.push(json!({ "name": name, "error": e.code, "detail": e.detail }));
            }
        }
    }
    Ok(json!({ "done": done, "failed": failed }))
}

fn act(what: &str, id: &str, note: &Value, note_file: &Path) -> Result<(), Failure> {
    let room = bin().join(id);
    let name = note["name"].as_str().unwrap_or_default();
    if what == "restore" {
        let from = Path::new(note["from"].as_str().unwrap_or_default());
        let target = super::files::local(note["from"].as_str().unwrap_or_default())
            .ok()
            .flatten()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        let dir = target.ok_or_else(|| Failure::new("yok", from.display().to_string()))?;
        if !dir.is_dir() {
            return Err(Failure::new("yok", super::files::shown(&dir)));
        }
        // The bin's note says where it came from: a note is only a file.
        movable_inside(&dir)?;
        // A thing that is there by now stays: this one gets another name.
        let held = room.join(name);
        let at = free(&dir, name)?;
        let renamed = if at.file_name() == Some(std::ffi::OsStr::new(name)) {
            held.clone()
        } else {
            let other = room.join(file_name(&at));
            fs::rename(&held, &other).map_err(|e| Failure::io(&e, name))?;
            other
        };
        carry(&renamed, &dir, true)?;
    } else {
        remove(&room).map_err(|e| Failure::io(&e, name))?;
    }
    let _ = fs::remove_dir_all(&room);
    let _ = fs::remove_file(note_file);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_goes_in_and_comes_back_and_goes_for_good() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("ödev.txt");
        fs::write(&file, "merhaba").unwrap();
        put(&file).unwrap();
        assert!(!file.exists());
        let ours = |all: &Value| -> Vec<Value> {
            all.as_array()
                .unwrap()
                .iter()
                .filter(|t| {
                    t["name"] == "ödev.txt" && t["from"].as_str().unwrap().ends_with("ödev.txt")
                })
                .cloned()
                .collect()
        };
        let found = ours(&list());
        let item = found
            .iter()
            .find(|t| {
                t["from"].as_str().unwrap().replace('\\', "/") == super::super::files::shown(&file)
            })
            .unwrap()
            .clone();
        assert_eq!(item["size"], 7);
        let when = item["when"].as_str().unwrap();
        assert_eq!((when.len(), when.ends_with('Z')), (20, true), "{when}");
        assert_eq!(item["folder"], false);
        // Something with the same name is there by now: the bin's one is kept apart.
        fs::write(&file, "yeni").unwrap();
        let done = answer("restore", &json!({ "items": [item.clone()] })).unwrap();
        assert_eq!(done["done"], 1, "{done}");
        assert_eq!(fs::read_to_string(&file).unwrap(), "yeni");
        assert_eq!(
            fs::read_to_string(dir.path().join("ödev (2).txt")).unwrap(),
            "merhaba"
        );
        // A thing that is no longer in the bin is not found again.
        let again = answer("delete", &json!({ "items": [item] })).unwrap();
        assert_eq!(again["done"], 0);
        assert_eq!(again["failed"][0]["error"], "yok");
        // A foreign bin or a name with a way in it is refused.
        let wrong = json!({ "items": [{ "bin": "C:/x", "id": "a", "when": "" }] });
        assert_eq!(answer("delete", &wrong).unwrap_err().code, "istek");
    }
}
