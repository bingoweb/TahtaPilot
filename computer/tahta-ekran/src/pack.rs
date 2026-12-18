//! Files as one tar stream: packing this computer's, unpacking the board's.
//! Nothing that exists is ever replaced; a taken name gets a number.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, SystemTime},
};

use tar::{Archive, Builder, EntryType, Header};

/// The last entry. GNU tar takes a stream cut between two files for a whole
/// one; without this entry the board delivers nothing.
pub const COMPLETE: &str = ".tp-tamam";

/// What went wrong, as a sentence for the window.
#[derive(Debug)]
pub enum Error {
    /// A file on this computer.
    File(String),
    /// The connection; `ssh` has said why.
    Stream(io::Error),
}

/// One thing to pack, with its name in the stream.
pub struct Item {
    path: PathBuf,
    name: String,
    folder: bool,
    pub size: u64,
}

impl Item {
    /// It is not inside another one.
    pub fn is_top(&self) -> bool {
        !self.name.contains('/')
    }
}

/// Everything under `paths`, folders before what is in them, and whether
/// something was left out. Ends early once `cancelled`.
pub fn collect(paths: &[PathBuf], cancelled: &AtomicBool) -> Result<(Vec<Item>, bool), Error> {
    let mut items: Vec<Item> = Vec::new();
    let mut skipped = false;
    for path in paths {
        let name = display_name(path);
        // Two folders can each hold a file of this name.
        let mut free = name.clone();
        let mut n = 1;
        while items.iter().any(|i| i.name == free) {
            n += 1;
            free = numbered(&name, n, path.is_dir());
        }
        skipped |= walk(path, &free, &mut items, cancelled)?;
    }
    Ok((items, skipped))
}

fn walk(
    path: &Path,
    name: &str,
    items: &mut Vec<Item>,
    cancelled: &AtomicBool,
) -> Result<bool, Error> {
    if cancelled.load(Ordering::Relaxed) {
        return Err(Error::Stream(io::ErrorKind::Interrupted.into()));
    }
    let unreadable = |_| Error::File(format!("“{}” okunamadı.", short(&display_name(path))));
    let meta = fs::metadata(path).map_err(unreadable)?;
    items.push(Item {
        path: path.to_owned(),
        name: name.to_owned(),
        folder: meta.is_dir(),
        size: if meta.is_dir() { 0 } else { meta.len() },
    });
    if !meta.is_dir() {
        return Ok(false);
    }
    let mut skipped = false;
    let mut inside = fs::read_dir(path)
        .and_then(Iterator::collect::<io::Result<Vec<_>>>)
        .map_err(unreadable)?;
    inside.sort_by_key(fs::DirEntry::file_name);
    for entry in inside {
        let path = entry.path();
        // A link to a folder can lead back to where it lies.
        let linked = entry.file_type().is_ok_and(|t| t.is_symlink());
        if linked && path.is_dir() {
            skipped = true;
            continue;
        }
        let name = format!("{name}/{}", display_name(&path));
        skipped |= walk(&path, &name, items, cancelled)?;
    }
    Ok(skipped)
}

/// The last part of a path; a whole drive has none.
pub fn display_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || "Sürücü".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// A name that fits the window: its start and its end.
pub fn short(name: &str) -> String {
    let letters: Vec<char> = name.chars().collect();
    if letters.len() <= 40 {
        return name.to_owned();
    }
    let part = |range: &[char]| range.iter().collect::<String>();
    format!(
        "{}…{}",
        part(&letters[..24]).trim_end(),
        part(&letters[letters.len() - 14..]).trim_start()
    )
}

/// `ödev.pdf` → `ödev (2).pdf`; a folder has no ending.
fn numbered(name: &str, n: u32, folder: bool) -> String {
    match name.rfind('.') {
        Some(dot) if dot > 0 && !folder => format!("{} ({n}){}", &name[..dot], &name[dot..]),
        _ => format!("{name} ({n})"),
    }
}

/// Writes `items` and the closing entry. `to` is told every byte.
pub fn pack(items: &[Item], to: impl Write) -> Result<(), Error> {
    let mut tar = Builder::new(to);
    for item in items {
        let mut header = Header::new_gnu();
        header.set_size(item.size);
        header.set_mode(if item.folder { 0o755 } else { 0o644 });
        header.set_entry_type(if item.folder {
            EntryType::Directory
        } else {
            EntryType::Regular
        });
        header.set_mtime(modified(&item.path));
        if item.folder {
            tar.append_data(&mut header, &item.name, io::empty())
                .map_err(Error::Stream)?;
            continue;
        }
        let broken = || {
            let name = short(&display_name(&item.path));
            Error::File(format!("“{name}” okunamadı."))
        };
        let mut file = Exact {
            file: File::open(&item.path).map_err(|_| broken())?,
            left: item.size,
            failed: false,
        };
        let sent = tar.append_data(&mut header, &item.name, &mut file);
        if file.failed {
            return Err(broken());
        }
        sent.map_err(Error::Stream)?;
    }
    let mut header = Header::new_gnu();
    header.set_size(0);
    header.set_mode(0o644);
    tar.append_data(&mut header, COMPLETE, io::empty())
        .and_then(|()| tar.into_inner())
        .and_then(|mut to| to.flush())
        .map_err(Error::Stream)
}

fn modified(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_secs())
}

/// Exactly as many bytes as the header says: a file that grows meanwhile is
/// cut there, one that shrinks is an error.
struct Exact {
    file: File,
    left: u64,
    failed: bool,
}

impl Read for Exact {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.left == 0 {
            return Ok(0);
        }
        let most = usize::try_from(self.left).map_or(buf.len(), |left| left.min(buf.len()));
        let got = match self.file.read(&mut buf[..most]) {
            Ok(0) => Err(io::ErrorKind::UnexpectedEof.into()),
            got => got,
        };
        match &got {
            Ok(n) => self.left -= *n as u64,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => self.failed = true,
        }
        got
    }
}

/// A folder of our own inside `into` that goes away with this value.
pub struct Staging(PathBuf);

impl Staging {
    pub fn new(into: &Path) -> io::Result<Self> {
        fs::create_dir_all(into)?;
        let pid = std::process::id();
        let mut refused = io::ErrorKind::AlreadyExists.into();
        for n in 0..1000 {
            let dir = into.join(format!(".tahtapilot-{pid}-{n}"));
            match fs::create_dir(&dir) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                // Windows says this of a name whose folder is just being
                // removed; another name works.
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied => refused = e,
                made => return made.map(|()| Self(dir)),
            }
        }
        Err(refused)
    }

    /// Moves what was unpacked for each of `chosen` beside this folder.
    pub fn deliver(&self, chosen: &[String], into: &Path) -> io::Result<Vec<PathBuf>> {
        let mut delivered = Vec::new();
        for (i, path) in chosen.iter().enumerate() {
            let name = windows_name(last_part(path));
            let from = self.0.join(i.to_string()).join(&name);
            let folder = from.is_dir();
            let to = reserve(into, &name, folder)?;
            let moved = if folder {
                fs::read_dir(&from).and_then(|mut inside| {
                    inside.try_for_each(|entry| {
                        let entry = entry?;
                        fs::rename(entry.path(), to.join(entry.file_name()))
                    })
                })
            } else {
                fs::rename(&from, &to)
            };
            if let Err(e) = moved {
                let _ = if folder {
                    fs::remove_dir_all(&to)
                } else {
                    fs::remove_file(&to)
                };
                return Err(e);
            }
            delivered.push(to);
        }
        Ok(delivered)
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn last_part(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The first of `name`, `name (2)`, … that is not in `dir`.
fn free(dir: &Path, name: &str, folder: bool) -> PathBuf {
    let mut to = dir.join(name);
    let mut n = 1;
    while fs::symlink_metadata(&to).is_ok() {
        n += 1;
        to = dir.join(numbered(name, n, folder));
    }
    to
}

/// Takes a free name with an empty file or folder of ours. A rename replaces
/// what it finds, so it may only ever find this.
fn reserve(dir: &Path, name: &str, folder: bool) -> io::Result<PathBuf> {
    loop {
        let to = free(dir, name, folder);
        let made = if folder {
            fs::create_dir(&to)
        } else {
            File::create_new(&to).map(drop)
        };
        match made {
            // Someone else took it in the meantime.
            Err(_) if fs::symlink_metadata(&to).is_ok() => {}
            made => return made.map(|()| to),
        }
    }
}

/// Unpacks the board's stream; `chosen` are the paths that were asked for,
/// without their first slash, and the only ones taken from it.
pub fn unpack(from: impl Read, chosen: &[String], staging: &Staging) -> Result<(), Error> {
    let mut tar = Archive::new(from);
    for entry in tar.entries().map_err(Error::Stream)? {
        let mut entry = entry.map_err(Error::Stream)?;
        let path = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
        let Some(to) = place(&path, chosen) else {
            continue;
        };
        let to = staging.0.join(to);
        let broken = |_| {
            let name = short(last_part(path.trim_end_matches('/')));
            Error::File(format!("“{name}” bu bilgisayara yazılamadı."))
        };
        match entry.header().entry_type() {
            EntryType::Directory => fs::create_dir_all(&to).map_err(broken)?,
            EntryType::Regular | EntryType::Continuous => {
                let modified = entry.header().mtime().unwrap_or(0);
                let dir = to.parent().unwrap_or(&staging.0);
                fs::create_dir_all(dir).map_err(broken)?;
                // Linux tells `a` from `A`, Windows does not.
                let name = display_name(&to);
                let mut file = File::create_new(free(dir, &name, false)).map_err(broken)?;
                let mut buf = vec![0; 64 * 1024];
                loop {
                    let n = entry.read(&mut buf).map_err(Error::Stream)?;
                    if n == 0 {
                        break;
                    }
                    file.write_all(&buf[..n]).map_err(broken)?;
                }
                // A date before 1970 comes as a number beyond any time.
                let modified = Duration::from_secs(modified);
                if let Some(time) = SystemTime::UNIX_EPOCH.checked_add(modified) {
                    let _ = file.set_modified(time);
                }
            }
            _ => {}
        }
    }
    // The zeros after the end: closing early would end tar with an error.
    io::copy(&mut tar.into_inner(), &mut io::sink()).map_err(Error::Stream)?;
    Ok(())
}

/// Where an entry goes in the staging folder: the number of the chosen path
/// it belongs to, then its own path from there.
fn place(entry: &str, chosen: &[String]) -> Option<PathBuf> {
    let entry = entry.trim_end_matches('/');
    let (i, inside) = chosen.iter().enumerate().find_map(|(i, path)| {
        let rest = entry.strip_prefix(path.as_str())?;
        (rest.is_empty() || rest.starts_with('/')).then_some((i, rest))
    })?;
    let mut to = PathBuf::from(i.to_string());
    to.push(windows_name(last_part(&chosen[i])));
    to.extend(
        inside
            .split('/')
            .filter(|p| !p.is_empty())
            .map(windows_name),
    );
    Some(to)
}

/// A name Windows takes, and never one that leads out of its folder.
fn windows_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let kept = kept.trim_end_matches(['.', ' ']);
    let stem = kept.split('.').next().unwrap_or("").trim_end();
    let stem = stem.to_ascii_uppercase();
    let port = |p: &str| {
        stem.strip_prefix(p)
            .is_some_and(|n| n.len() == 1 && n != "0" && n.bytes().all(|b| b.is_ascii_digit()))
    };
    let reserved =
        ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || port("COM") || port("LPT");
    if kept.is_empty() || reserved {
        format!("_{kept}")
    } else {
        kept.to_owned()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    static GO_ON: AtomicBool = AtomicBool::new(false);

    /// A folder for one test, gone afterwards.
    pub fn scratch() -> Staging {
        Staging::new(&std::env::temp_dir().join("tahta-ekran-test")).unwrap()
    }

    impl Staging {
        pub fn path(&self) -> &Path {
            &self.0
        }
    }

    #[test]
    fn taken_names_get_a_number() {
        assert_eq!(numbered("ödev.pdf", 2, false), "ödev (2).pdf");
        assert_eq!(numbered("a.tar.gz", 3, false), "a.tar (3).gz");
        assert_eq!(numbered(".bashrc", 2, false), ".bashrc (2)");
        assert_eq!(numbered("3.sınıf", 2, true), "3.sınıf (2)");
    }

    #[test]
    fn long_names_keep_both_ends() {
        assert_eq!(short("ödev.pdf"), "ödev.pdf");
        let long = "Üçüncü sınıf hayat bilgisi yıllık planı 2026-2027 son hâli.docx";
        assert_eq!(short(long), "Üçüncü sınıf hayat bilgi…son hâli.docx");
    }

    #[test]
    fn names_are_made_safe_for_windows() {
        for (name, want) in [
            ("ışık ğüş.txt", "ışık ğüş.txt"),
            ("saat 10:30?.png", "saat 10_30_.png"),
            ("..", "_"),
            ("son. ", "son"),
            ("con.txt", "_con.txt"),
            ("COM1", "_COM1"),
            ("com10", "com10"),
            ("a\\..\\b", "a_.._b"),
        ] {
            assert_eq!(windows_name(name), want);
        }
    }

    #[test]
    fn only_what_was_asked_for_is_placed() {
        let chosen = ["tmp/a b".to_owned(), "tmp/a".to_owned()];
        let at = |entry| place(entry, &chosen).map(|p| p.to_string_lossy().replace('\\', "/"));
        assert_eq!(at("tmp/a b").as_deref(), Some("0/a b"));
        assert_eq!(at("tmp/a/").as_deref(), Some("1/a"));
        assert_eq!(at("tmp/a/x/../../c:y").as_deref(), Some("1/a/x/_/_/c_y"));
        assert_eq!(at("tmp/abc"), None);
        assert_eq!(at("etc/passwd"), None);
    }

    #[test]
    fn files_and_folders_survive_the_trip() {
        let (from, into) = (scratch(), scratch());
        let folder = from.path().join("klasör ğ");
        fs::create_dir_all(folder.join("boş")).unwrap();
        fs::write(folder.join("ışık.txt"), "içerik").unwrap();
        // Longer than a plain tar header's 100 bytes.
        let long = format!("{}.txt", "ş".repeat(80));
        fs::write(from.path().join(&long), vec![7; 100_000]).unwrap();

        let (items, skipped) = collect(&[folder, from.path().join(&long)], &GO_ON).unwrap();
        assert!(!skipped);
        assert_eq!(items.iter().map(|i| i.size).sum::<u64>(), 100_007);
        let mut stream = Vec::new();
        pack(&items, &mut stream).unwrap();

        fs::write(into.path().join(&long), "older").unwrap();
        let staging = Staging::new(into.path()).unwrap();
        let chosen = ["klasör ğ".to_owned(), long.clone()];
        unpack(stream.as_slice(), &chosen, &staging).unwrap();
        let got = staging.deliver(&chosen, into.path()).unwrap();
        drop(staging);
        assert_eq!(got[0], into.path().join("klasör ğ"));
        assert_eq!(
            fs::read_to_string(got[0].join("ışık.txt")).unwrap(),
            "içerik"
        );
        assert!(got[0].join("boş").is_dir());
        assert_eq!(fs::read(&got[1]).unwrap(), vec![7; 100_000]);
        assert_eq!(
            fs::read_to_string(into.path().join(&long)).unwrap(),
            "older"
        );
        assert_eq!(fs::read_dir(into.path()).unwrap().count(), 3);
    }

    /// `a` and `A` are two files on the board and one name on Windows; the
    /// second is dated before 1970, which tar writes as a negative number.
    #[test]
    fn odd_files_of_the_board_arrive_too() {
        let mut tar = Builder::new(Vec::new());
        for (name, modified) in [("k/a", 1), ("k/A", u64::MAX - 10_799)] {
            let mut header = Header::new_gnu();
            header.set_size(1);
            header.set_mode(0o644);
            header.set_mtime(modified);
            tar.append_data(&mut header, name, &name.as_bytes()[2..])
                .unwrap();
        }
        let stream = tar.into_inner().unwrap();
        let into = scratch();
        let staging = Staging::new(into.path()).unwrap();
        let chosen = ["k".to_owned()];
        unpack(stream.as_slice(), &chosen, &staging).unwrap();
        let got = staging.deliver(&chosen, into.path()).unwrap();
        let mut read: Vec<_> = fs::read_dir(&got[0])
            .unwrap()
            .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
            .collect();
        read.sort();
        assert_eq!(read, ["A", "a"]);
    }

    #[test]
    fn what_did_not_come_leaves_no_empty_file() {
        let into = scratch();
        let staging = Staging::new(into.path()).unwrap();
        assert!(staging.deliver(&["a/b".to_owned()], into.path()).is_err());
        drop(staging);
        assert_eq!(fs::read_dir(into.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_cancelled_walk_ends() {
        let from = scratch();
        let ended = collect(&[from.path().to_owned()], &AtomicBool::new(true));
        assert!(matches!(ended, Err(Error::Stream(_))));
    }

    #[test]
    fn two_files_of_one_name_both_go() {
        let from = scratch();
        let path = |dir: &str| from.path().join(dir).join("ödev.pdf");
        for dir in ["a", "b"] {
            fs::create_dir(from.path().join(dir)).unwrap();
            fs::write(path(dir), dir).unwrap();
        }
        let (items, _) = collect(&[path("a"), path("b")], &GO_ON).unwrap();
        let names: Vec<_> = items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["ödev.pdf", "ödev (2).pdf"]);
    }

    #[test]
    fn a_missing_or_shrunk_file_is_named() {
        let from = scratch();
        let path = from.path().join("ödev.pdf");
        let said = |e| match e {
            Error::File(text) => text,
            Error::Stream(e) => panic!("{e}"),
        };
        let collect = || collect(std::slice::from_ref(&path), &GO_ON);
        let missing = collect().err().unwrap();
        assert_eq!(said(missing), "“ödev.pdf” okunamadı.");
        fs::write(&path, "0123456789").unwrap();
        let (items, _) = collect().unwrap();
        fs::write(&path, "0123").unwrap();
        let shrunk = pack(&items, io::sink()).err().unwrap();
        assert_eq!(said(shrunk), "“ödev.pdf” okunamadı.");
    }
}
