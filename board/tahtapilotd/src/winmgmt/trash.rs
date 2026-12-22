//! The board's own bin: what is thrown away from the page is kept here until
//! it is put back or deleted for good (the page "Çöp kutusu"). Windows' bin
//! belongs to each account, and this program is none of them.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use super::files::{carry, copy, file_name, free, movable_inside, remove};
use super::{Answer, Failure};

static COUNT: AtomicU64 = AtomicU64::new(0);

fn bin() -> PathBuf {
    let data = std::env::var_os("ProgramData").unwrap_or_else(|| "C:\\ProgramData".into());
    PathBuf::from(data).join("TahtaPilot").join("cop")
}

/// Seconds since 1970 as `2026-12-22T21:30:00Z`.
fn iso(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Days to a date: Howard Hinnant's civil-from-days.
    let z = i64::try_from(days).unwrap_or(0) + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Takes one thing into the bin.
pub fn put(from: &Path) -> Result<(), Failure> {
    let name = file_name(from);
    let about = fs::symlink_metadata(from).map_err(|e| Failure::io(&e, &name))?;
    let folder = about.is_dir();
    let size = (!folder).then_some(about.len());
    let id = format!("{:x}-{}", now(), COUNT.fetch_add(1, Ordering::Relaxed));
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
        "name": name, "from": super::files::shown(from), "when": iso(now()),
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
    fn a_time_is_written_as_a_date() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(1_782_163_800), "2026-06-22T21:30:00Z");
        assert_eq!(iso(1_798_000_000), "2026-12-23T04:26:40Z");
        assert_eq!(iso(951_782_400), "2000-02-29T00:00:00Z");
    }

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
