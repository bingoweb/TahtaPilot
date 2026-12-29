//! The files of a Windows board (the page "Dosyalar" and the bin).
//!
//! The page speaks in paths with slashes, so a path here is `/` (the list of
//! drives) or `C:/Users/ayse/Belgeler`: a drive, then forward slashes. A
//! change never reaches Windows' own folders, the programs' folders, a whole
//! drive, a profile folder or this program's state (`korunan`).

use std::collections::VecDeque;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, UNIX_EPOCH};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sysinfo::Disks;

use super::{Answer, Failure};

const MOST: usize = 5000;
const MOST_FOUND: usize = 300;
const SEARCH_TIME: Duration = Duration::from_secs(20);
const TEXT: u64 = 256 << 10;
const PICTURE: u64 = 4 << 20;
const EDITABLE: u64 = 1 << 20;
static SAVES: AtomicU64 = AtomicU64::new(0);
/// What a name may not have on Windows, besides a slash.
const FORBIDDEN: [char; 8] = ['<', '>', ':', '"', '|', '?', '*', '\\'];
const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Where a path from the page really is: `None` is the list of drives.
pub fn local(text: &str) -> Result<Option<PathBuf>, Failure> {
    let wrong = || Failure::wrong("path");
    if text == "/" {
        return Ok(None);
    }
    if text.contains('\0') || text.contains('\\') || text.starts_with("//") {
        return Err(wrong());
    }
    // The list of drives joins its names on with a slash: `/C:`.
    let mut parts = text.trim_prefix('/').split('/');
    let drive = parts.next().ok_or_else(wrong)?;
    let letter = match drive.as_bytes() {
        [l, b':'] | [l] if l.is_ascii_alphabetic() => l.to_ascii_uppercase() as char,
        _ => return Err(wrong()),
    };
    let mut path = PathBuf::from(format!("{letter}:\\"));
    for part in parts.filter(|p| !p.is_empty()) {
        if part == "." || part == ".." || part.contains(FORBIDDEN) || part.ends_with([' ', '.']) {
            return Err(wrong());
        }
        path.push(part);
    }
    Ok(Some(path))
}

/// A path as the page writes it.
pub fn shown(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let text = text.trim_prefix("//?/").to_owned();
    match text.strip_suffix('/') {
        Some(drive) if drive.ends_with(':') => drive.to_owned(),
        _ => text,
    }
}

fn path(with: &Value, key: &str) -> Result<Option<PathBuf>, Failure> {
    local(with[key].as_str().unwrap_or_default())
}

fn real(with: &Value, key: &str) -> Result<PathBuf, Failure> {
    path(with, key)?.ok_or_else(|| Failure::wrong(key))
}

fn paths(with: &Value) -> Result<Vec<PathBuf>, Failure> {
    let all = with["paths"].as_array().into_iter().flatten();
    let all: Option<Vec<PathBuf>> = all.map(|p| local(p.as_str()?).ok().flatten()).collect();
    all.filter(|all| !all.is_empty())
        .ok_or_else(|| Failure::wrong("paths"))
}

/// One part of a path, for a new thing or a new name.
fn name(with: &Value) -> Result<&str, Failure> {
    let name = with["name"].as_str().unwrap_or_default().trim();
    let stem = name.split('.').next().unwrap_or_default().to_lowercase();
    let wrong = name.is_empty()
        || name.len() > 255
        || [".", ".."].contains(&name)
        || name.contains(FORBIDDEN)
        || name.contains(['/', '\0', '\n'])
        || name.ends_with(['.', ' '])
        || RESERVED.contains(&stem.as_str());
    if wrong {
        return Err(Failure::new("ad", name));
    }
    Ok(name)
}

pub(super) fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| shown(path), |n| n.to_string_lossy().into_owned())
}

/// The path as the file system has it: links, junctions and short names
/// (`PROGRA~1`) in the way to it are followed, the thing itself is not. A
/// path that cannot be resolved (it is not there yet) stays as it was.
fn resolved(path: &Path) -> PathBuf {
    let Some((dir, name)) = path.parent().zip(path.file_name()) else {
        return path.to_path_buf();
    };
    fs::canonicalize(dir).map_or_else(|_| path.to_path_buf(), |dir| dir.join(name))
}

/// A real path as the page writes it, in lower case.
fn lower(path: &Path) -> String {
    shown(&resolved(path)).to_lowercase()
}

/// The same for a folder that is gone into: a link to it is followed too.
fn lower_folder(dir: &Path) -> String {
    let real = fs::canonicalize(dir).unwrap_or_else(|_| resolved(dir));
    shown(&real).to_lowercase()
}

/// A folder from the environment, as the page writes it in lower case.
fn env_folder(name: &str, default: &str) -> String {
    let folder = std::env::var_os(name).map_or_else(|| PathBuf::from(default), PathBuf::from);
    shown(&folder).to_lowercase()
}

/// The drive Windows is on, as `c:`.
fn system_drive() -> String {
    let drive = env_folder("SystemDrive", "C:");
    drive.chars().take(2).collect()
}

/// Where Windows and the programs live, and what carries this connection.
fn system_roots() -> Vec<String> {
    let data = env_folder("ProgramData", "C:/ProgramData");
    vec![
        env_folder("SystemRoot", "C:/Windows"),
        env_folder("ProgramFiles", "C:/Program Files"),
        env_folder("ProgramFiles(x86)", "C:/Program Files (x86)"),
        format!("{data}/tahtapilot"),
    ]
}

/// The folders people keep things in: a profile and a drive other than the
/// one Windows is on. Anything else is the system's own.
fn is_system(path: &Path) -> bool {
    let low = lower_folder(path);
    let drive = system_drive();
    let own = low.starts_with(&format!("{drive}/users/")) || !low.starts_with(&drive);
    !own
}

/// Neither Windows, nor the programs, nor a drive, nor a profile, nor what
/// carries this connection.
fn movable(path: &Path) -> Result<(), Failure> {
    let low = lower(path);
    let drive = system_drive();
    let users = format!("{drive}/users/");
    let depth = low.split('/').filter(|p| !p.is_empty()).count();
    let inside = |root: &str| low == root || low.starts_with(&format!("{root}/"));
    let refused = depth <= 2 && low.starts_with(&drive) && !low.starts_with(&users)
        || depth <= 1
        || system_roots().iter().any(|r| inside(r))
        || (low.starts_with(&users) && depth <= 3)
        || low.contains("/$recycle.bin")
        || low.contains("/system volume information");
    if refused {
        return Err(Failure::new("korunan", shown(path)));
    }
    Ok(())
}

/// The dashboard has asked before a change in the system's folders.
pub(super) fn expected(dir: &Path, with: &Value) -> Result<(), Failure> {
    if is_system(dir) && with["system"] != true {
        return Err(Failure::new("degisti", shown(dir)));
    }
    Ok(())
}

pub async fn answer(what: &str, with: &Value, home: Option<PathBuf>) -> Answer {
    let with = with.clone();
    let what = what.to_owned();
    tokio::task::spawn_blocking(move || work(&what, &with, home.as_deref()))
        .await
        .map_err(|e| Failure::new("program", e.to_string()))?
}

fn work(what: &str, with: &Value, home: Option<&Path>) -> Answer {
    match what {
        "places" => Ok(places(home)),
        "list" => list(path(with, "path")?),
        "new" | "new-file" => {
            let dir = real(with, "path")?;
            movable_inside(&dir)?;
            expected(&dir, with)?;
            let at = free(&dir, name(with)?)?;
            if what == "new" {
                fs::create_dir(&at)
            } else {
                fs::File::create_new(&at).map(|_| ())
            }
            .map_err(|e| Failure::io(&e, shown(&dir)))?;
            Ok(json!(file_name(&at)))
        }
        "rename" => {
            let from = real(with, "path")?;
            movable(&from)?;
            let dir = from.parent().ok_or_else(|| Failure::wrong("path"))?;
            expected(dir, with)?;
            let to = name(with)?;
            let at = dir.join(to);
            if at.symlink_metadata().is_ok() && !same_name(&from, &at) {
                return Err(Failure::new("var", to));
            }
            fs::rename(&from, &at).map_err(|e| Failure::io(&e, to))?;
            Ok(Value::Null)
        }
        "move" | "copy" => {
            let to = real(with, "to")?;
            expected(&to, with)?;
            movable_inside(&to)?;
            each(with, |from| {
                if what == "move" {
                    movable(from)?;
                    expected(from.parent().ok_or_else(|| Failure::wrong("paths"))?, with)?;
                }
                carry(from, &to, what == "move")
            })
        }
        "trash" => each(with, |from| {
            movable(from)?;
            expected(from.parent().ok_or_else(|| Failure::wrong("paths"))?, with)?;
            super::trash::put(from)
        }),
        "read" => read(&real(with, "path")?),
        "size" => {
            let total: u64 = paths(with)?.iter().map(|p| size_of(p, 0)).sum();
            Ok(json!(total))
        }
        "find" => {
            let text = with["text"].as_str().unwrap_or_default();
            Ok(find(
                &real(with, "path")?,
                text,
                Instant::now() + SEARCH_TIME,
            ))
        }
        "text" => text(&real(with, "path")?),
        "write" => write(&real(with, "path")?, with),
        _ => Err(Failure::new("desteklenmiyor", format!("files.{what}"))),
    }
}

fn same_name(a: &Path, b: &Path) -> bool {
    a.parent() == b.parent() && file_name(a).to_lowercase() == file_name(b).to_lowercase()
}

/// A folder to put things in is not a drive's own root of Windows.
pub(super) fn movable_inside(dir: &Path) -> Result<(), Failure> {
    let low = lower_folder(dir);
    let inside = |root: &str| low == root || low.starts_with(&format!("{root}/"));
    if system_roots().iter().any(|r| inside(r)) {
        return Err(Failure::new("korunan", shown(dir)));
    }
    Ok(())
}

/// Does it for every path; the ones that failed are told with their reason.
fn each(with: &Value, work: impl Fn(&Path) -> Result<(), Failure>) -> Answer {
    let mut failed = Vec::new();
    let mut done = 0;
    let asked = with["paths"].as_array().into_iter().flatten();
    for (path, asked) in paths(with)?.iter().zip(asked) {
        match work(path) {
            Ok(()) => done += 1,
            Err(e) => {
                failed.push(json!({
                    "name": file_name(path),
                    "path": asked,
                    "error": e.code,
                    "detail": e.detail,
                }));
            }
        }
    }
    Ok(json!({ "done": done, "failed": failed }))
}

/// Where people keep things, for the list beside the files.
fn places(home: Option<&Path>) -> Value {
    let mut own = Vec::new();
    if let Some(home) = home {
        for (kind, folder) in [
            ("desktop", "Desktop"),
            ("downloads", "Downloads"),
            ("documents", "Documents"),
            ("pictures", "Pictures"),
            ("videos", "Videos"),
            ("music", "Music"),
        ] {
            let at = home.join(folder);
            if at.is_dir() {
                own.push(json!({ "kind": kind, "path": shown(&at) }));
            }
        }
    }
    let homes: Vec<Value> = fs::read_dir("C:\\Users")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let hidden = [
                "public",
                "default",
                "default user",
                "all users",
                "defaultuser0",
            ];
            (!hidden.contains(&name.to_lowercase().as_str())).then(|| {
                let mine = home.is_some_and(|h| h == e.path());
                json!({ "path": shown(&e.path()), "name": name, "own": mine })
            })
        })
        .collect();
    json!({ "own": own, "homes": homes, "drives": drives() })
}

fn drives() -> Vec<Value> {
    let Ok(disks) = Disks::new_with_refreshed_list() else {
        return Vec::new();
    };
    let mut all: Vec<Value> = disks
        .iter()
        .filter_map(|d| {
            let mount = d.mount_point().to_string_lossy().into_owned();
            let letter = mount.chars().next().filter(char::is_ascii_alphabetic)?;
            let label = d.name().to_string_lossy().into_owned();
            let name = if label.is_empty() {
                format!("Disk ({letter}:)")
            } else {
                format!("{label} ({letter}:)")
            };
            Some(json!({ "path": format!("{}:", letter.to_ascii_uppercase()), "name": name }))
        })
        .collect();
    all.sort_by_key(|d| d["path"].as_str().map(str::to_owned));
    all.dedup_by_key(|d| d["path"].as_str().map(str::to_owned));
    all
}

fn list(dir: Option<PathBuf>) -> Answer {
    let Some(dir) = dir else {
        let rows: Vec<Value> = drives()
            .iter()
            .map(|d| {
                let name = d["path"].as_str().unwrap_or_default();
                json!({ "name": name, "title": d["name"], "folder": true, "size": null, "changed": 0, "link": false })
            })
            .collect();
        return Ok(json!({ "path": "/", "rows": rows, "more": false, "system": true }));
    };
    let failed = |e: io::Error| Failure::io(&e, shown(&dir));
    let entries = fs::read_dir(&dir).map_err(failed)?;
    let mut rows = entries.filter_map(|e| row(&e.ok()?.path()));
    let all: Vec<Value> = rows.by_ref().take(MOST).collect();
    let more = rows.next().is_some();
    Ok(json!({ "path": shown(&dir), "rows": all, "more": more, "system": is_system(&dir) }))
}

fn row(path: &Path) -> Option<Value> {
    // Nothing could be done with a name that is not text.
    let name = path.file_name()?.to_str()?;
    let own = fs::symlink_metadata(path).ok()?;
    let link = own.file_type().is_symlink();
    // A broken link is shown as itself.
    let about = fs::metadata(path).unwrap_or(own);
    let changed = about.modified().ok()?.duration_since(UNIX_EPOCH);
    Some(json!({
        "name": name,
        "folder": about.is_dir(),
        "size": (!about.is_dir()).then_some(about.len()),
        "changed": changed.map_or(0, |t| t.as_secs()),
        "link": link,
    }))
}

/// A free name in a folder: `a.txt`, then `a (2).txt`.
pub(super) fn free(dir: &Path, name: &str) -> Result<PathBuf, Failure> {
    let (stem, end) = match name.rsplit_once('.') {
        Some((stem, end)) if !stem.is_empty() => (stem, format!(".{end}")),
        _ => (name, String::new()),
    };
    (1..1000)
        .map(|n| match n {
            1 => dir.join(name),
            _ => dir.join(format!("{stem} ({n}){end}")),
        })
        .find(|at| fs::symlink_metadata(at).is_err())
        .ok_or_else(|| Failure::new("var", name))
}

pub(super) fn carry(from: &Path, to: &Path, moves: bool) -> Result<(), Failure> {
    let name = file_name(from);
    fs::symlink_metadata(from).map_err(|e| Failure::io(&e, &name))?;
    if moves && from.parent() == Some(to) {
        return Ok(());
    }
    let (inner, outer) = (lower(to), lower(from));
    if from.is_dir() && (inner == outer || inner.starts_with(&format!("{outer}/"))) {
        return Err(Failure::new("icine", name));
    }
    let at = free(to, &name)?;
    if moves {
        match fs::rename(from, &at) {
            Ok(()) => return Ok(()),
            // Another drive: copied and then taken away.
            Err(e) if e.kind() == io::ErrorKind::CrossesDevices || e.raw_os_error() == Some(17) => {
            }
            Err(e) => return Err(Failure::io(&e, &name)),
        }
    }
    copy(from, &at).map_err(|e| {
        let _ = remove(&at);
        Failure::io(&e, &name)
    })?;
    if moves {
        take_away(from, &name)?;
    }
    Ok(())
}

/// The last step of a move to another drive: the copy is there already.
fn take_away(from: &Path, name: &str) -> Result<(), Failure> {
    remove(from).map_err(|e| Failure::new("kaynak-kaldi", format!("{name}: {e}")))
}

pub(super) fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let about = fs::symlink_metadata(from)?;
    if about.is_dir() {
        fs::create_dir(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else if about.is_file() {
        fs::copy(from, to).map(|_| ())
    } else {
        // A link is not followed out of the folder.
        Ok(())
    }
}

pub fn remove(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

pub(super) fn size_of(path: &Path, depth: usize) -> u64 {
    let Ok(about) = fs::symlink_metadata(path) else {
        return 0;
    };
    if !about.is_dir() {
        return about.len();
    }
    if depth > 64 {
        return 0;
    }
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| size_of(&e.path(), depth + 1))
        .sum()
}

fn read(path: &Path) -> Answer {
    let failed = |e: io::Error| Failure::io(&e, shown(path));
    let about = fs::metadata(path).map_err(failed)?;
    if !about.is_file() {
        return Ok(json!({ "kind": "none" }));
    }
    let end = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    let picture = match end.to_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        _ => "",
    };
    if !picture.is_empty() {
        if about.len() > PICTURE {
            return Ok(json!({ "kind": "large" }));
        }
        let data = STANDARD.encode(beginning(path, PICTURE).map_err(failed)?);
        return Ok(json!({ "kind": "picture", "type": picture, "data": data }));
    }
    let raw = beginning(path, TEXT).map_err(failed)?;
    let cut = about.len() > TEXT;
    Ok(match text_of(&raw, cut) {
        Some(text) => json!({ "kind": "text", "text": text, "cut": cut }),
        None => json!({ "kind": "none" }),
    })
}

fn beginning(path: &Path, most: u64) -> io::Result<Vec<u8>> {
    use std::io::Read as _;
    let mut raw = Vec::new();
    fs::File::open(path)?.take(most).read_to_end(&mut raw)?;
    Ok(raw)
}

/// `None` for anything that is not text. The last letter may be cut in two.
fn text_of(raw: &[u8], cut: bool) -> Option<&str> {
    if raw.contains(&0) {
        return None;
    }
    let raw = raw.trim_prefix(&[0xEF, 0xBB, 0xBF]);
    match std::str::from_utf8(raw) {
        Ok(text) => Some(text),
        Err(e) if cut && e.error_len().is_none() => {
            std::str::from_utf8(&raw[..e.valid_up_to()]).ok()
        }
        Err(_) => None,
    }
}

/// Small letters, the Turkish ones without their marks: "odev" finds "Ödev".
fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| match c {
            'ı' | 'î' => Some('i'),
            'ş' => Some('s'),
            'ğ' => Some('g'),
            'ç' => Some('c'),
            'ö' => Some('o'),
            'ü' | 'û' => Some('u'),
            'â' => Some('a'),
            '\u{300}'..='\u{36F}' => None,
            c => Some(c),
        })
        .collect()
}

/// Files and folders with `wanted` in their name, the nearest first.
fn find(dir: &Path, wanted: &str, until: Instant) -> Value {
    let wanted = fold(wanted.trim());
    let mut waiting = VecDeque::from([dir.to_owned()]);
    let mut rows = Vec::new();
    let mut more = false;
    while let Some(next) = waiting.pop_front() {
        if rows.len() >= MOST_FOUND || Instant::now() > until {
            more = true;
            break;
        }
        for entry in fs::read_dir(&next)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
        {
            let (path, name) = (entry.path(), entry.file_name());
            let Some(name) = name.to_str().filter(|n| !n.starts_with(['.', '$'])) else {
                continue;
            };
            // Links are not followed, nor Windows' own folders.
            let folder = entry.file_type().is_ok_and(|t| t.is_dir());
            let own = movable_inside(&path).is_err();
            if folder && !own {
                waiting.push_back(path.clone());
            }
            if fold(name).contains(&wanted)
                && let Some(mut row) = row(&path)
            {
                row["in"] = json!(shown(&next));
                rows.push(row);
            }
        }
    }
    json!({ "rows": rows, "more": more })
}

/// Changes with every change of the file.
fn stamp(about: &fs::Metadata) -> String {
    let changed = about
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    format!("{changed}-{}", about.len())
}

/// The whole text, or a reason why it cannot be edited here.
fn text(path: &Path) -> Answer {
    let failed = |e: io::Error| Failure::io(&e, shown(path));
    let about = fs::metadata(path).map_err(failed)?;
    let name = file_name(path);
    if !about.is_file() {
        return Err(Failure::new("metin-degil", name));
    }
    if about.len() > EDITABLE {
        return Err(Failure::new("metin-buyuk", name));
    }
    let raw = beginning(path, EDITABLE + 1).map_err(failed)?;
    let text = text_of(&raw, false).map(str::to_owned);
    let text = text.ok_or_else(|| Failure::new("metin-degil", &name))?;
    let dir = path.parent().unwrap_or(path);
    Ok(
        json!({ "path": shown(path), "text": text, "stamp": stamp(&about), "system": is_system(dir) }),
    )
}

/// Whole or not at all.
fn write(path: &Path, with: &Value) -> Answer {
    let text = with["text"]
        .as_str()
        .ok_or_else(|| Failure::wrong("text"))?;
    let dir = path.parent().ok_or_else(|| Failure::wrong("path"))?;
    movable(path)?;
    expected(dir, with)?;
    let name = file_name(path);
    let about = fs::metadata(path).map_err(|e| Failure::io(&e, &name))?;
    if !about.is_file() || with["stamp"].as_str() != Some(&stamp(&about)) {
        return Err(Failure::new("metin-degisti", name));
    }
    // Saves run side by side: each has a name of its own, never an old one.
    let n = SAVES.fetch_add(1, Ordering::Relaxed);
    let half = dir.join(format!(".tahtapilot-{}-{n}.tmp", std::process::id()));
    let put = || -> io::Result<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&half)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&half, path)
    };
    let done = put();
    if done.is_err() {
        let _ = fs::remove_file(&half);
    }
    done.map_err(|e| Failure::io(&e, &name))?;
    let about = fs::metadata(path).map_err(|e| Failure::io(&e, &name))?;
    Ok(json!({ "stamp": stamp(&about) }))
}

#[cfg(test)]
mod tests;
