//! The board's folders. Everything is done as root; what is new belongs to
//! whoever the folder belongs to, and nothing is ever written over.

use std::{
    collections::VecDeque,
    fs, io,
    io::Read as _,
    os::{
        fd::{AsRawFd as _, OwnedFd},
        unix::fs::{
            DirBuilderExt as _, MetadataExt as _, OpenOptionsExt as _, PermissionsExt as _, lchown,
        },
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant, UNIX_EPOCH},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use rustix::{
    fs::{CWD, Mode, OFlags, RenameFlags, ResolveFlags, openat2, renameat_with},
    io::Errno,
};
use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure, HOURS, LATE, as_user, session},
    contents, show, trash,
};

/// More than this nobody reads, and the tunnel would carry it for long.
const MOST: usize = 5000;
const MOST_FOUND: usize = 300;
const SEARCH_TIME: Duration = Duration::from_secs(20);
const TEXT: u64 = 256 << 10;
const PICTURE: u64 = 4 << 20;
/// Numbers the half done ones.
static COPIES: AtomicU32 = AtomicU32::new(0);

pub fn answer(board: &impl Board, what: &str, with: &Value) -> Answer {
    match what {
        "places" => Ok(places(board)),
        "list" => list(&path(with, "path")?),
        "new" => {
            let dir = Held::open(&path(with, "path")?)?;
            dir.expected(with)?;
            let at = free(&dir.way(""), name(with)?)?;
            fs::create_dir(&at).map_err(|e| Failure::io(&e, dir.at.display()))?;
            own(&at, &dir)?;
            Ok(json!(file_name(&at)))
        }
        "rename" => {
            let (dir, from) = held(&path(with, "path")?)?;
            movable(&dir.at.join(&from))?;
            dir.expected(with)?;
            let to = name(with)?;
            put(&dir.way(&from), &dir.way(to)).map_err(|e| Failure::io(&e, to))?;
            Ok(Value::Null)
        }
        "move" | "copy" => {
            let to = Held::open(&path(with, "to")?)?;
            to.expected(with)?;
            each(with, |path| {
                let (dir, name) = held(path)?;
                if what == "move" {
                    movable(&dir.at.join(&name))?;
                    dir.expected(with)?;
                }
                carry(board, &dir, &name, &to, what == "move")
            })
        }
        "trash" => each(with, |path| {
            let (dir, name) = held(path)?;
            let from = dir.at.join(name);
            movable(&from)?;
            dir.expected(with)?;
            trash::put(board, &from)
        }),
        "open" => {
            let at = path(with, "path")?;
            fs::metadata(&at).map_err(|e| Failure::io(&e, at.display()))?;
            open(board, &at)
        }
        "read" => read(&path(with, "path")?),
        "size" => {
            let all = paths(with)?;
            let mut args = vec!["-scbx", "--"];
            args.extend(all.iter().filter_map(|p| p.to_str()));
            // It also fails when one file is gone by now.
            let said = board.said_for(Duration::from_mins(15), "du", &args);
            let total = said.lines().find_map(|l| l.strip_suffix("\ttotal"));
            // It always says one, unless it took too long.
            let total = total.and_then(|n| n.parse::<u64>().ok());
            Ok(json!(total.ok_or_else(|| Failure::new(LATE, "du"))?))
        }
        "rights" | "set-rights" | "text" | "write" | "new-file" | "pack" | "unpack" => {
            contents::answer(board, what, with)
        }
        "find" => {
            let text = with["text"].as_str().unwrap_or_default();
            let until = Instant::now() + SEARCH_TIME;
            Ok(find(&path(with, "path")?, text, until))
        }
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

/// A whole path without `..`.
pub fn path(with: &Value, key: &str) -> Result<PathBuf, Failure> {
    let text = with[key].as_str().unwrap_or_default();
    checked(text).ok_or_else(|| Failure::wrong(key))
}

fn checked(text: &str) -> Option<PathBuf> {
    let up = text.split('/').any(|part| part == "..");
    (text.starts_with('/') && !text.contains('\0') && !up).then(|| PathBuf::from(text))
}

pub fn paths(with: &Value) -> Result<Vec<PathBuf>, Failure> {
    let all = with["paths"].as_array().into_iter().flatten();
    let all: Option<Vec<PathBuf>> = all.map(|p| checked(p.as_str()?)).collect();
    all.filter(|all| !all.is_empty())
        .ok_or_else(|| Failure::wrong("paths"))
}

/// One part of a path.
pub fn name(with: &Value) -> Result<&str, Failure> {
    let name = with["name"].as_str().unwrap_or_default().trim();
    let wrong = name.is_empty()
        || name.len() > 255
        || [".", ".."].contains(&name)
        || name.contains(['/', '\0', '\n']);
    if wrong {
        return Err(Failure::new("ad", name));
    }
    Ok(name)
}

/// Does it for every path; the ones that failed are told with their reason.
fn each(with: &Value, work: impl Fn(&Path) -> Result<(), Failure>) -> Answer {
    let mut failed = Vec::new();
    let mut done = 0;
    for path in paths(with)? {
        match work(&path) {
            Ok(()) => done += 1,
            Err(e) => {
                failed.push(json!({
                    "name": file_name(&path),
                    "path": path,
                    "error": e.code,
                    "detail": e.detail,
                }));
            }
        }
    }
    Ok(json!({ "done": done, "failed": failed }))
}

pub fn file_name(path: &Path) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    name.unwrap_or_else(|| "/".to_owned())
}

/// Where people keep things, for the list beside the files.
fn places(board: &impl Board) -> Value {
    let user = session(board).ok();
    let homes = homes();
    let mut own = Vec::new();
    if let Some(user) = &user {
        for (kind, word) in [
            ("desktop", "DESKTOP"),
            ("downloads", "DOWNLOAD"),
            ("documents", "DOCUMENTS"),
            ("pictures", "PICTURES"),
            ("videos", "VIDEOS"),
            ("music", "MUSIC"),
        ] {
            // A folder that is not set up is the home folder itself.
            if let Ok(at) = as_user(board, user, &["xdg-user-dir", word])
                && Path::new(&at).is_dir()
                && homes.iter().all(|h| h.path != at)
            {
                own.push(json!({ "kind": kind, "path": at }));
            }
        }
    }
    let name = user.map(|u| u.user);
    let homes: Vec<Value> = homes
        .into_iter()
        .map(|h| {
            let own = name.as_ref() == Some(&h.user);
            json!({ "path": h.path, "name": h.title, "own": own })
        })
        .collect();
    let drives: Vec<Value> = drives()
        .iter()
        .map(|d| json!({ "path": d, "name": file_name(d) }))
        .collect();
    json!({ "own": own, "homes": homes, "drives": drives })
}

pub struct Home {
    pub user: String,
    pub title: String,
    pub path: String,
    pub uid: u32,
}

/// Of the board's people, not of its services.
pub fn homes() -> Vec<Home> {
    let mut homes = read_homes(&fs::read_to_string("/etc/passwd").unwrap_or_default());
    homes.retain(|h| Path::new(&h.path).is_dir());
    homes
}

fn read_homes(passwd: &str) -> Vec<Home> {
    passwd
        .lines()
        .filter_map(|line| {
            let parts: Vec<&str> = line.split(':').collect();
            let [user, _, uid, _, about, home, ..] = parts[..] else {
                return None;
            };
            let uid = uid.parse().ok()?;
            let title = about.split(',').next().filter(|t| !t.is_empty());
            (1000..60_000).contains(&uid).then(|| Home {
                user: user.to_owned(),
                title: title.unwrap_or(user).to_owned(),
                path: home.to_owned(),
                uid,
            })
        })
        .collect()
}

/// USB sticks and the like.
pub fn drives() -> Vec<PathBuf> {
    read_drives(&fs::read_to_string("/proc/self/mounts").unwrap_or_default())
}

fn read_drives(mounts: &str) -> Vec<PathBuf> {
    let at = mounts.lines().filter_map(|l| l.split(' ').nth(1));
    at.filter(|at| at.starts_with("/media/"))
        // The kernel writes a space as \040.
        .map(|at| PathBuf::from(at.replace("\\040", " ").replace("\\134", "\\")))
        .collect()
}

/// A folder as it really is, kept open: somebody at the board may put a link
/// to another one in its place meanwhile, and this is done as root.
pub struct Held {
    pub dir: OwnedFd,
    pub at: PathBuf,
}

impl Held {
    pub fn open(dir: &Path) -> Result<Self, Failure> {
        let at = dir
            .canonicalize()
            .map_err(|e| Failure::io(&e, dir.display()))?;
        let flags = OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC;
        let dir = openat2(CWD, &at, flags, Mode::empty(), ResolveFlags::NO_SYMLINKS)
            .map_err(|e| Failure::io(&e.into(), at.display()))?;
        Ok(Self { dir, at })
    }

    /// To something in it, for the programs that are started here as well.
    pub fn way(&self, name: &str) -> PathBuf {
        let (me, dir) = (std::process::id(), self.dir.as_raw_fd());
        PathBuf::from(format!("/proc/{me}/fd/{dir}/{name}"))
    }

    /// The dashboard has asked before a change in the system's folders. It
    /// knows them by what the list said, which may have been another folder.
    pub fn expected(&self, with: &Value) -> Result<(), Failure> {
        if is_system(&self.at) && with["system"] != true {
            return Err(Failure::new("degisti", self.at.display().to_string()));
        }
        Ok(())
    }
}

/// The folder a thing is in, and its name there.
pub fn held(path: &Path) -> Result<(Held, String), Failure> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(Failure::new("korunan", path.display().to_string()));
    };
    let name = name.to_str().ok_or_else(|| Failure::wrong("paths"))?;
    Ok((Held::open(dir)?, name.to_owned()))
}

/// The beginning of a plain file; a pipe or a device would never end.
pub fn beginning(path: &Path, most: u64, links: bool) -> io::Result<Vec<u8>> {
    let mut flags = OFlags::NONBLOCK;
    flags.set(OFlags::NOFOLLOW, !links);
    let flags = i32::try_from(flags.bits()).map_err(io::Error::other)?;
    let file = fs::File::options()
        .read(true)
        .custom_flags(flags)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut raw = Vec::new();
    file.take(most).read_to_end(&mut raw)?;
    Ok(raw)
}

fn list(dir: &Path) -> Answer {
    let failed = |e: io::Error| Failure::io(&e, dir.display());
    let real = dir.canonicalize().map_err(failed)?;
    let entries = fs::read_dir(dir).map_err(|e| Failure::io(&e, dir.display()))?;
    let mut rows = entries.filter_map(|e| row(&e.ok()?.path()));
    let all: Vec<Value> = rows.by_ref().take(MOST).collect();
    let more = rows.next().is_some();
    Ok(json!({ "path": real, "rows": all, "more": more, "system": is_system(&real) }))
}

fn row(path: &Path) -> Option<Value> {
    // Nothing could be done with a name that is not text.
    let name = path.file_name()?.to_str()?;
    let own = fs::symlink_metadata(path).ok()?;
    let link = own.file_type().is_symlink();
    // A broken link is shown as itself.
    let about = fs::metadata(path).unwrap_or(own);
    let changed = about.modified().ok()?.duration_since(UNIX_EPOCH);
    let mut row = json!({
        "name": name,
        "folder": about.is_dir(),
        "size": (!about.is_dir()).then_some(about.len()),
        "changed": changed.map_or(0, |t| t.as_secs()),
        "link": link,
    });
    if name.ends_with(".desktop") && about.is_file() && about.len() < TEXT {
        let called = beginning(path, TEXT, true).unwrap_or_default();
        if let Some(title) = std::str::from_utf8(&called).ok().and_then(title) {
            row["title"] = json!(title);
        }
    }
    Some(row)
}

/// What the desktop writes under a shortcut.
fn title(entry: &str) -> Option<&str> {
    let own = entry.split("\n[").next()?;
    let called = |key: &str| own.lines().find_map(|l| l.strip_prefix(key)).map(str::trim);
    called("Name[tr]=").or_else(|| called("Name="))
}

/// Outside the places people keep things in.
pub fn is_system(path: &Path) -> bool {
    let own = ["/home", "/media", "/mnt", "/tmp", "/srv"];
    !own.iter().any(|own| path.starts_with(own))
}

/// Neither the board's main folders, nor somebody's home, nor a whole drive.
pub fn movable(path: &Path) -> Result<(), Failure> {
    let home = |h: &Home| {
        let at = Path::new(&h.path);
        at.starts_with(path) || at.canonicalize().is_ok_and(|at| at.starts_with(path))
    };
    let refused = path.components().count() <= 2
        || homes().iter().any(home)
        || drives().iter().any(|d| d.starts_with(path));
    if refused {
        return Err(Failure::new("korunan", path.display().to_string()));
    }
    Ok(())
}

/// What is new in a folder belongs to whom the folder does.
pub fn own(path: &Path, dir: &Held) -> Result<(), Failure> {
    let failed = |e: io::Error| Failure::io(&e, dir.at.display());
    let to = fs::metadata(dir.way("")).map_err(failed)?;
    match lchown(path, Some(to.uid()), Some(to.gid())) {
        // A USB stick knows no owners.
        Err(e) if e.kind() != io::ErrorKind::PermissionDenied => Err(failed(e)),
        _ => Ok(()),
    }
}

/// `ödev.pdf` → `ödev (2).pdf` when there is one already.
pub fn free(dir: &Path, name: &str) -> Result<PathBuf, Failure> {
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

/// Renames, but never onto something.
fn put(from: &Path, to: &Path) -> io::Result<()> {
    match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
        // Some USB file systems cannot do it in one step.
        Err(Errno::INVAL) if fs::symlink_metadata(to).is_err() => fs::rename(from, to),
        Err(Errno::INVAL) => Err(io::ErrorKind::AlreadyExists.into()),
        done => done.map_err(io::Error::from),
    }
}

fn is_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

pub fn remove(path: &Path) -> io::Result<()> {
    if is_folder(path) {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn carry(
    board: &impl Board,
    from: &Held,
    name: &str,
    to: &Held,
    moves: bool,
) -> Result<(), Failure> {
    if moves && from.at == to.at {
        return Ok(());
    }
    let here = from.way(name);
    fs::symlink_metadata(&here).map_err(|e| Failure::io(&e, name))?;
    if is_folder(&here) && to.at.starts_with(from.at.join(name)) {
        return Err(Failure::new("icine", name));
    }
    if moves {
        match settle(&here, to, name) {
            Ok(at) => return owned(board, &at, to),
            Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {}
            Err(e) => return Err(Failure::io(&e, name)),
        }
    }
    // It gets its name when it is whole.
    let (room, called) = own_room(to)?;
    let half = room.way("y");
    let done = copy(board, &here, &half)
        .and_then(|()| owned(board, &half, to))
        .and_then(|()| settle(&half, to, name).map_err(|e| Failure::io(&e, name)));
    if done.is_err() {
        let _ = remove(&half);
    }
    let _ = fs::remove_dir(to.way(&called));
    done?;
    if moves {
        remove(&here).map_err(|e| Failure::new("kaynak-kaldi", format!("{name}: {e}")))?;
    }
    Ok(())
}

/// A new empty folder in this one that only root can write into: whoever owns
/// this one could put a link where a copy is about to be written.
pub fn own_room(to: &Held) -> Result<(Held, String), Failure> {
    let failed = |e: io::Error| Failure::io(&e, to.at.display());
    let name = loop {
        let count = COPIES.fetch_add(1, Ordering::Relaxed);
        let name = format!(".tahtapilot-{}-{count}", std::process::id());
        match fs::DirBuilder::new().mode(0o700).create(to.way(&name)) {
            Ok(()) => break name,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(failed(e)),
        }
    };
    let flags = OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let dir = openat2(&to.dir, &name, flags, Mode::empty(), ResolveFlags::BENEATH)
        .map_err(|e| failed(e.into()))?;
    let at = to.at.join(&name);
    let room = Held { dir, at };
    // Another folder may have been put in its place; from here on it is
    // root's. A stick that knows no owners knows no links either.
    let way = room.way("");
    let me = rustix::process::geteuid().as_raw();
    match fs::set_permissions(&way, fs::Permissions::from_mode(0o700))
        .and_then(|()| lchown(&way, Some(me), None))
    {
        Err(e) if e.kind() != io::ErrorKind::PermissionDenied => return Err(failed(e)),
        _ => {}
    }
    if fs::read_dir(&way).map_err(failed)?.next().is_some() {
        return Err(Failure::new("degisti", room.at.display().to_string()));
    }
    Ok((room, name))
}

/// Gives a thing a name nothing else has there.
pub fn settle(from: &Path, to: &Held, name: &str) -> io::Result<PathBuf> {
    loop {
        let at = free(&to.way(""), name).map_err(|_| io::ErrorKind::AlreadyExists)?;
        match put(from, &at) {
            Ok(()) => return Ok(at),
            // Somebody was quicker with it.
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
}

fn copy(board: &impl Board, from: &Path, to: &Path) -> Result<(), Failure> {
    let (Some(from), Some(to)) = (from.to_str(), to.to_str()) else {
        return Err(Failure::wrong("paths"));
    };
    let args = ["-a", "--no-preserve=ownership", "-T", "--", from, to];
    board.run_for(HOURS, "cp", &args).map(|_| ()).map_err(|e| {
        let code = match &e.detail {
            said if said.contains("No space left") => "dolu",
            said if said.contains("No such file") => "yok",
            _ => "olmadi",
        };
        e.or_late(code)
    })
}

/// Gives a moved or copied thing, with all in it, to the folder's owner.
pub fn owned(board: &impl Board, path: &Path, dir: &Held) -> Result<(), Failure> {
    let to = fs::metadata(dir.way("")).map_err(|e| Failure::io(&e, dir.at.display()))?;
    let owner = format!("{}:{}", to.uid(), to.gid());
    let target = path.to_str().ok_or_else(|| Failure::wrong("paths"))?;
    match board.run_for(HOURS, "chown", &["-hR", &owner, "--", target]) {
        // A USB stick knows no owners.
        Err(e) if !e.detail.contains("not permitted") => Err(e.or_late("izin")),
        _ => Ok(()),
    }
}

/// In the board's default program for it, on its screen.
fn open(board: &impl Board, path: &Path) -> Answer {
    let uri = format!("G.File.new_for_path({}).get_uri()", json!(path));
    show::launch(board, &session(board)?, &uri)
}

/// The beginning of a text, or a picture, to look at before it is fetched.
fn read(path: &Path) -> Answer {
    let failed = |e: io::Error| Failure::io(&e, path.display());
    let about = fs::metadata(path).map_err(failed)?;
    // A pipe or a device would never end.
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
        let data = STANDARD.encode(beginning(path, PICTURE, true).map_err(failed)?);
        return Ok(json!({ "kind": "picture", "type": picture, "data": data }));
    }
    let raw = beginning(path, TEXT, true).map_err(failed)?;
    let cut = about.len() > TEXT;
    Ok(match text(&raw, cut) {
        Some(text) => json!({ "kind": "text", "text": text, "cut": cut }),
        None => json!({ "kind": "none" }),
    })
}

/// `None` for anything that is not text. The last letter may be cut in two.
fn text(raw: &[u8], cut: bool) -> Option<&str> {
    if raw.contains(&0) {
        return None;
    }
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
            // What is left of a small İ, or of a letter written in two.
            '\u{300}'..='\u{36F}' => None,
            c => Some(c),
        })
        .collect()
}

/// Files and folders with `wanted` in their name, the nearest first.
fn find(dir: &Path, wanted: &str, until: Instant) -> Value {
    // The kernel's own folders hold no files.
    let kernel = ["/proc", "/sys", "/dev", "/run"].map(Path::new);
    let wanted = fold(wanted.trim());
    let mut waiting = VecDeque::from([dir.to_owned()]);
    let mut rows = Vec::new();
    let mut more = false;
    while let Some(next) = waiting.pop_front() {
        if rows.len() >= MOST_FOUND || Instant::now() > until {
            more = true;
            break;
        }
        let entries = fs::read_dir(&next).into_iter().flatten();
        for entry in entries.filter_map(Result::ok) {
            let (path, name) = (entry.path(), entry.file_name());
            let Some(name) = name.to_str().filter(|n| !n.starts_with('.')) else {
                continue;
            };
            // Links are not followed.
            let folder = entry.file_type().is_ok_and(|t| t.is_dir());
            if folder && !kernel.contains(&path.as_path()) {
                waiting.push_back(path.clone());
            }
            if fold(name).contains(&wanted)
                && let Some(mut row) = row(&path)
            {
                row["in"] = json!(next);
                rows.push(row);
            }
        }
    }
    json!({ "rows": rows, "more": more })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{Real, tests::Fake};

    fn ask(what: &str, with: &Value) -> Value {
        match answer(&Real, what, with) {
            Ok(value) => value,
            Err(e) => json!(e.code),
        }
    }

    fn names(listed: &Value) -> Vec<&str> {
        let rows = listed["rows"].as_array().unwrap();
        let mut all: Vec<&str> = rows.iter().map(|r| r["name"].as_str().unwrap()).collect();
        all.sort_unstable();
        all
    }

    #[test]
    fn a_folder_is_listed_with_its_links() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("Ders")).unwrap();
        fs::write(dir.path().join("ödev.txt"), "abc").unwrap();
        std::os::unix::fs::symlink("yok", dir.path().join("kopuk")).unwrap();
        let listed = ask("list", &json!({ "path": dir.path() }));
        assert_eq!(names(&listed), ["Ders", "kopuk", "ödev.txt"]);
        let rows = listed["rows"].as_array().unwrap();
        let row = |n: &str| rows.iter().find(|r| r["name"] == n).unwrap();
        assert_eq!(row("Ders")["folder"], true);
        assert_eq!(row("Ders")["size"], Value::Null);
        assert_eq!(row("ödev.txt")["size"], 3);
        assert_eq!(row("kopuk")["link"], true);
        assert_eq!(listed["system"], false);
        assert_eq!(ask("list", &json!({ "path": "/yok" })), "yok");
        for bad in ["", "ev", "/home/../etc", "/a\0b"] {
            assert_eq!(ask("list", &json!({ "path": bad })), "istek", "{bad}");
        }
    }

    #[test]
    fn a_shortcut_is_called_as_on_the_desktop() {
        let turkish =
            "[Desktop Entry]\nName=Files\nName[tr]=Dosyalar\n\n[Desktop Action a]\nName[tr]=Yeni";
        assert_eq!(title(turkish), Some("Dosyalar"));
        let one = "[Desktop Entry]\nName=VLC\n[Desktop Action a]\nName[tr]=Yeni";
        assert_eq!(title(one), Some("VLC"));
        assert_eq!(title("boş"), None);
    }

    #[test]
    fn nothing_is_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let at = |n: &str| dir.path().join(n);
        let text = |n: &str| fs::read_to_string(at(n)).unwrap();
        let new = json!({ "path": dir.path(), "name": "Ders" });
        assert_eq!(ask("new", &new), "Ders");
        assert_eq!(ask("new", &new), "Ders (2)");
        fs::write(at("a.txt"), "a").unwrap();
        fs::write(at("b.txt"), "b").unwrap();
        let rename = |from: &str, to: &str| ask("rename", &json!({ "path": at(from), "name": to }));
        assert_eq!(rename("a.txt", "b.txt"), "var");
        assert_eq!(rename("a.txt", "c.txt"), Value::Null);
        assert_eq!(text("b.txt"), "b");
        for bad in ["", " ", ".", "..", "a/b"] {
            assert_eq!(rename("b.txt", bad), "ad", "{bad}");
        }
        fs::write(at("Ders/b.txt"), "eski").unwrap();
        let both = json!({ "paths": [at("b.txt"), at("yok")], "to": at("Ders") });
        let said = ask("copy", &both);
        assert_eq!(
            (&said["done"], &said["failed"][0]["error"]),
            (&json!(1), &json!("yok"))
        );
        assert_eq!(text("Ders/b (2).txt"), "b");
        assert_eq!(text("Ders/b.txt"), "eski");
        assert_eq!(text("b.txt"), "b");
        ask(
            "move",
            &json!({ "paths": [at("b.txt")], "to": at("Ders (2)") }),
        );
        assert!(!at("b.txt").exists() && at("Ders (2)/b.txt").exists());
        // Into itself, and to where it is already.
        let said = ask("move", &json!({ "paths": [at("Ders")], "to": at("Ders") }));
        assert_eq!(said["failed"][0]["error"], "icine");
        assert_eq!(said["failed"][0]["path"], json!(at("Ders")));
        let said = ask("move", &json!({ "paths": [at("Ders")], "to": dir.path() }));
        assert_eq!(said["done"], 1);
        assert!(at("Ders/b.txt").exists());
        // Nothing half done stays behind.
        assert_eq!(
            names(&ask("list", &json!({ "path": dir.path() }))),
            ["Ders", "Ders (2)", "c.txt"]
        );
    }

    #[test]
    fn a_link_does_not_lead_around_the_protection() {
        let dir = tempfile::tempdir().unwrap();
        let at = |n: &str| dir.path().join(n);
        std::os::unix::fs::symlink("/", at("Oyunlar")).unwrap();
        std::os::unix::fs::symlink("/usr/lib", at("Ders")).unwrap();
        let listed = ask("list", &json!({ "path": at("Ders") }));
        assert_eq!(listed["system"], true);
        assert_ne!(listed["path"], json!(at("Ders")));
        let first = |what: &str, with: &Value| ask(what, with)["failed"][0]["error"].clone();
        let to = at("");
        for what in ["trash", "move"] {
            let with = json!({ "paths": [at("Oyunlar/usr")], "to": to, "system": true });
            assert_eq!(first(what, &with), "korunan", "{what}");
            let with = json!({ "paths": [at("Ders/os-release")], "to": to });
            assert_eq!(first(what, &with), "degisti", "{what}");
        }
        let with = json!({ "path": at("Oyunlar/usr"), "name": "a", "system": true });
        assert_eq!(ask("rename", &with), "korunan");
        assert_eq!(
            ask("new", &json!({ "path": at("Ders"), "name": "a" })),
            "degisti"
        );
        fs::write(at("a"), "").unwrap();
        let with = json!({ "paths": [at("a")], "to": at("Ders") });
        assert_eq!(ask("copy", &with), "degisti");
        // The link itself is a thing like any other.
        let with = json!({ "path": at("Ders"), "name": "Yeni" });
        assert_eq!(ask("rename", &with), Value::Null);
        assert!(fs::symlink_metadata(at("Yeni")).unwrap().is_symlink());
    }

    #[test]
    fn what_grows_with_the_folder_has_its_time() {
        let with = json!({ "paths": ["/home"] });
        let board = Fake::default().on("du", &["5\t/home\n5\ttotal"]);
        assert_eq!(answer(&board, "size", &with).unwrap(), 5);
        assert!(board.limit("du") > crate::board::USUAL * 10);
        let slow = Fake::default().on("du", &[""]);
        assert_eq!(answer(&slow, "size", &with).unwrap_err().code, "gecikti");
        copy(&board, Path::new("/a"), Path::new("/b")).unwrap();
        assert_eq!(board.limit("cp"), HOURS);
    }

    #[test]
    fn a_copy_is_not_written_through_a_planted_link() {
        let dir = tempfile::tempdir().unwrap();
        let at = |n: &str| dir.path().join(n);
        fs::write(at("onemli"), "eski").unwrap();
        fs::write(at("a.txt"), "yeni").unwrap();
        fs::create_dir(at("Ders")).unwrap();
        // Other tests count on meanwhile.
        for n in 0..200 {
            let name = format!("Ders/.tahtapilot-{}-{n}", std::process::id());
            std::os::unix::fs::symlink(at("onemli"), at(&name)).unwrap();
        }
        let with = json!({ "paths": [at("a.txt")], "to": at("Ders") });
        assert_eq!(ask("copy", &with)["done"], 1);
        assert_eq!(fs::read_to_string(at("onemli")).unwrap(), "eski");
        assert_eq!(fs::read_to_string(at("Ders/a.txt")).unwrap(), "yeni");
        assert_eq!(fs::read_dir(at("Ders")).unwrap().count(), 201);
        // A folder goes the same way, and its own room is gone after it.
        let with = json!({ "paths": [at("Ders")], "to": dir.path() });
        assert_eq!(ask("copy", &with)["done"], 1);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 4);
    }

    #[test]
    fn what_cannot_be_taken_away_has_its_own_word() {
        let dir = tempfile::tempdir().unwrap();
        // Not even root takes something out of here, and it is another drive.
        let from = Held::open(Path::new("/proc")).unwrap();
        let to = Held::open(dir.path()).unwrap();
        let why = carry(&Real, &from, "version", &to, true).unwrap_err();
        assert_eq!(why.code, "kaynak-kaldi");
        assert!(dir.path().join("version").exists());
    }

    #[test]
    fn a_folder_that_is_held_stays_the_same() {
        let dir = tempfile::tempdir().unwrap();
        let at = |n: &str| dir.path().join(n);
        fs::create_dir(at("Ders")).unwrap();
        fs::create_dir(at("baska")).unwrap();
        let held = Held::open(&at("Ders")).unwrap();
        fs::rename(at("Ders"), at("eski")).unwrap();
        std::os::unix::fs::symlink(at("baska"), at("Ders")).unwrap();
        fs::write(at("a.txt"), "a").unwrap();
        let from = Held::open(dir.path()).unwrap();
        carry(&Real, &from, "a.txt", &held, false).unwrap();
        assert!(at("eski/a.txt").exists() && !at("baska/a.txt").exists());
    }

    #[test]
    fn the_boards_own_folders_stay() {
        for path in ["/", "/usr", "/home", "/etc"] {
            let said = ask("trash", &json!({ "paths": [path] }));
            assert_eq!(said["failed"][0]["error"], "korunan", "{path}");
        }
        assert!(movable(Path::new("/home/x/ödev.txt")).is_ok());
        assert!(is_system(Path::new("/etc/apt")) && is_system(Path::new("/homes")));
        assert!(!is_system(Path::new("/home/etapadmin")));
    }

    #[test]
    fn people_and_drives_are_found() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\n\
            etapadmin:x:1000:1000:Etap Yetkili,,,:/home/etapadmin:/bin/bash\n\
            nobody:x:65534:65534:n:/:/x\nali:x:1003:1003::/home/ali:/bin/sh\n";
        let homes = read_homes(passwd);
        let all: Vec<_> = homes.iter().map(|h| (h.title.as_str(), h.uid)).collect();
        assert_eq!(all, [("Etap Yetkili", 1000), ("ali", 1003)]);
        let mounts = "/dev/sda1 /media/etapadmin/OKUL\\040USB vfat rw 0 0\n\
            /dev/nvme0n1p2 / ext4 rw 0 0\n";
        assert_eq!(
            read_drives(mounts),
            [Path::new("/media/etapadmin/OKUL USB")]
        );
    }

    #[test]
    fn a_look_inside() {
        let dir = tempfile::tempdir().unwrap();
        let look = |name: &str, raw: &[u8]| {
            let at = dir.path().join(name);
            fs::write(&at, raw).unwrap();
            read(&at).unwrap()
        };
        assert_eq!(look("a.PNG", &[0, 1])["data"], "AAE=");
        assert_eq!(look("a.txt", "ışık".as_bytes())["text"], "ışık");
        assert_eq!(look("a.bin", &[0, 1])["kind"], "none");
        assert_eq!(read(dir.path()).unwrap()["kind"], "none");
        let pipe = dir.path().join("boru");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.unwrap().success());
        assert!(beginning(&pipe, 9, true).is_err());
        assert_eq!(text(&"aş".as_bytes()[..2], true), Some("a"));
        assert_eq!(text(&[b'a', 0xC5], false), None);
    }

    #[test]
    fn a_search_knows_turkish() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("a/b")).unwrap();
        fs::write(dir.path().join("a/b/ÖDEV Işık.pdf"), "").unwrap();
        fs::write(dir.path().join(".odev"), "").unwrap();
        let later = Instant::now() + Duration::from_secs(9);
        let found = find(dir.path(), "odev isik", later);
        assert_eq!(names(&found), ["ÖDEV Işık.pdf"]);
        assert_eq!(found["rows"][0]["in"], json!(dir.path().join("a/b")));
        assert_eq!(find(dir.path(), "yok", later)["rows"], json!([]));
    }

    #[test]
    fn a_file_opens_on_the_screen() {
        let dir = tempfile::tempdir().unwrap();
        let with = json!({ "path": dir.path() });
        let answers = ["(true, '\"true\"')", "(true, '\"%22yok%22\"')"];
        let board = Fake::logged_in().on("Eval", &answers);
        assert_eq!(answer(&board, "open", &with), Ok(Value::Null));
        assert_eq!(answer(&board, "open", &with).unwrap_err().code, "acilmadi");
    }
}
