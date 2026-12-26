//! What is in a file and whose it is: text, rights and archives. Done as root,
//! so never through a link somebody at the board may have put there.

use std::{
    fs::{self, File, Permissions},
    io::{self, Read as _, Write as _},
    os::{
        fd::{AsRawFd as _, OwnedFd},
        unix::fs::{MetadataExt as _, PermissionsExt as _, lchown},
    },
    path::{Path, PathBuf},
};

use rustix::fs::{Mode, OFlags, ResolveFlags, openat2};
use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure, HOURS},
    files::{self, Held, held, movable, own, own_room, owned, settle},
};

/// Nobody edits more than this by hand.
const MOST: u64 = 1 << 20;

pub fn answer(board: &impl Board, what: &str, with: &Value) -> Answer {
    match what {
        "rights" => rights(&files::path(with, "path")?),
        "set-rights" => set_rights(board, &files::path(with, "path")?, with),
        "text" => text(&files::path(with, "path")?),
        "write" => write(&files::path(with, "path")?, with),
        "new-file" => {
            let dir = Held::open(&files::path(with, "path")?)?;
            dir.expected(with)?;
            let at = files::free(&dir.way(""), files::name(with)?)?;
            File::create_new(&at).map_err(|e| Failure::io(&e, dir.at.display()))?;
            own(&at, &dir)?;
            Ok(json!(files::file_name(&at)))
        }
        "pack" => pack(board, with),
        "unpack" => unpack(board, &files::path(with, "path")?, with),
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

/// One thing as it really is, kept open; a link is refused.
struct Thing(OwnedFd);

impl Thing {
    fn open(dir: &Held, name: &str) -> Result<Self, Failure> {
        let flags = OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let it = openat2(&dir.dir, name, flags, Mode::empty(), ResolveFlags::BENEATH)
            .map_err(|e| Failure::io(&e.into(), name))?;
        let it = Self(it);
        if it.about()?.file_type().is_symlink() {
            return Err(Failure::new("baglanti-dosyasi", name));
        }
        Ok(it)
    }

    fn way(&self) -> PathBuf {
        let (me, it) = (std::process::id(), self.0.as_raw_fd());
        PathBuf::from(format!("/proc/{me}/fd/{it}"))
    }

    fn about(&self) -> Result<fs::Metadata, Failure> {
        let way = self.way();
        fs::metadata(&way).map_err(|e| Failure::io(&e, way.display()))
    }
}

/// The names of users or groups by their numbers.
fn called(file: &str, id: u32) -> String {
    let all = fs::read_to_string(file).unwrap_or_default();
    let id = id.to_string();
    let name = all.lines().find_map(|l| {
        let mut parts = l.split(':');
        let name = parts.next()?;
        (parts.nth(1)? == id).then(|| name.to_owned())
    });
    name.unwrap_or(id)
}

fn rights(path: &Path) -> Answer {
    let (dir, name) = held(path)?;
    let about = Thing::open(&dir, &name)?.about()?;
    let mut people: Vec<Value> = files::homes()
        .into_iter()
        .map(|h| json!({ "user": h.user, "name": h.title }))
        .collect();
    people.push(json!({ "user": "root", "name": "Sistem (root)" }));
    Ok(json!({
        "mode": about.mode() & 0o777,
        "owner": called("/etc/passwd", about.uid()),
        "group": called("/etc/group", about.gid()),
        "folder": about.is_dir(),
        "people": people,
    }))
}

/// For `chmod` over a whole folder: `X` lets folders be opened and leaves a
/// file a program only when it is one.
fn in_words(mode: u32) -> String {
    let one = |who: char, shift: u32| {
        let bits = mode >> shift;
        let read = if bits & 4 == 0 { "" } else { "rX" };
        let write = if bits & 2 == 0 { "" } else { "w" };
        format!("{who}={read}{write}")
    };
    [one('u', 6), one('g', 3), one('o', 0)].join(",")
}

fn set_rights(board: &impl Board, path: &Path, with: &Value) -> Answer {
    let (dir, name) = held(path)?;
    let at = dir.at.join(&name);
    movable(&at)?;
    dir.expected(with)?;
    let all = with["all"] == true;
    // Over a whole folder of the system this could not be put right again.
    if all && files::is_system(&at) {
        return Err(Failure::new("korunan", at.display().to_string()));
    }
    let mode = match &with["mode"] {
        Value::Null => None,
        mode => {
            let mode = mode.as_u64().and_then(|m| u32::try_from(m).ok());
            Some(
                mode.filter(|m| *m <= 0o777)
                    .ok_or_else(|| Failure::wrong("mode"))?,
            )
        }
    };
    let owner = match with["owner"].as_str() {
        None => None,
        Some("root") => Some((0, 0)),
        Some(user) => {
            let home = files::homes().into_iter().find(|h| h.user == user);
            let home = home.ok_or_else(|| Failure::wrong("owner"))?;
            let gid = fs::metadata(&home.path)
                .map_err(|e| Failure::io(&e, &home.path))?
                .gid();
            Some((home.uid, gid))
        }
    };
    let it = Thing::open(&dir, &name)?;
    let folder = it.about()?.is_dir();
    let refused = |e: io::Error| match e.kind() {
        // A USB stick knows no owners and no rights.
        io::ErrorKind::PermissionDenied => Failure::new("haksiz-disk", name.clone()),
        _ => Failure::io(&e, &name),
    };
    let way = it.way();
    let inside = all && folder;
    // `chmod -R` follows a link that is put in while it walks.
    let over = |args: &[&str]| {
        shut_in(board, &way, None, &[args, &["--", "/ic"]].concat()).map_err(|e| {
            let no = e.detail.contains("not permitted");
            Failure::new(if no { "haksiz-disk" } else { "olmadi" }, e.detail)
        })
    };
    // First the owner: that takes special rights away.
    if let Some((uid, gid)) = owner {
        if inside {
            over(&["chown", "-hR", &format!("{uid}:{gid}")])?;
        } else {
            std::os::unix::fs::chown(&way, Some(uid), Some(gid)).map_err(refused)?;
        }
    }
    if let Some(mode) = mode {
        if inside {
            over(&["chmod", "-R", &in_words(mode)])?;
        }
        // What a program or a shared folder has beyond these stays.
        let special = it.about()?.mode() & 0o7000;
        fs::set_permissions(&way, Permissions::from_mode(special | mode)).map_err(refused)?;
    }
    Ok(Value::Null)
}

/// Changes with every change of the file.
fn stamp(about: &fs::Metadata) -> String {
    let (time, part) = (about.mtime(), about.mtime_nsec());
    format!("{}-{time}.{part}-{}", about.ino(), about.len())
}

/// The whole text, or a reason why it cannot be edited here.
fn text(path: &Path) -> Answer {
    // What a link leads to is edited, and the link stays.
    let real = path
        .canonicalize()
        .map_err(|e| Failure::io(&e, path.display()))?;
    let (dir, name) = held(&real)?;
    let it = Thing::open(&dir, &name)?;
    let about = it.about()?;
    if !about.is_file() {
        return Err(Failure::new("metin-degil", name));
    }
    if about.len() > MOST {
        return Err(Failure::new("metin-buyuk", name));
    }
    let mut raw = Vec::new();
    File::open(it.way())
        .and_then(|f| f.take(MOST + 1).read_to_end(&mut raw))
        .map_err(|e| Failure::io(&e, &name))?;
    let text = String::from_utf8(raw).ok().filter(|t| !t.contains('\0'));
    let text = text.ok_or_else(|| Failure::new("metin-degil", &name))?;
    Ok(json!({
        "path": real, "text": text, "stamp": stamp(&about), "system": files::is_system(&dir.at),
    }))
}

/// Whole or not at all, with the owner and the rights it had.
fn write(path: &Path, with: &Value) -> Answer {
    let text = with["text"]
        .as_str()
        .ok_or_else(|| Failure::wrong("text"))?;
    let (dir, name) = held(path)?;
    dir.expected(with)?;
    let about = Thing::open(&dir, &name)?.about()?;
    if !about.is_file() || with["stamp"].as_str() != Some(&stamp(&about)) {
        return Err(Failure::new("metin-degisti", name));
    }
    let failed = |e: io::Error| Failure::io(&e, &name);
    let (room, called) = own_room(&dir)?;
    let half = room.way("y");
    let done = File::create_new(&half)
        .and_then(|mut f| {
            f.write_all(text.as_bytes())?;
            f.sync_all()
        })
        .and_then(
            |()| match lchown(&half, Some(about.uid()), Some(about.gid())) {
                // A USB stick knows no owners.
                Err(e) if e.kind() != io::ErrorKind::PermissionDenied => Err(e),
                _ => Ok(()),
            },
        )
        .and_then(|()| {
            match fs::set_permissions(&half, Permissions::from_mode(about.mode() & 0o7777)) {
                Err(e) if e.kind() != io::ErrorKind::PermissionDenied => Err(e),
                _ => Ok(()),
            }
        })
        .and_then(|()| fs::rename(&half, dir.way(&name)));
    if done.is_err() {
        let _ = fs::remove_file(&half);
    }
    let _ = fs::remove_dir(dir.way(&called));
    done.map_err(failed)?;
    let about = Thing::open(&dir, &name)?.about()?;
    Ok(json!({ "stamp": stamp(&about) }))
}

/// One zip of things that are in the same folder.
fn pack(board: &impl Board, with: &Value) -> Answer {
    let all = files::paths(with)?;
    let (from, first) = held(&all[0])?;
    let to = Held::open(&from.at)?;
    to.expected(with)?;
    // With a dot before it a name is never an option.
    let mut names = Vec::new();
    for path in &all {
        let name = path.file_name().and_then(|n| n.to_str());
        let name = name.filter(|_| path.parent() == all[0].parent());
        names.push(format!(
            "./{}",
            name.ok_or_else(|| Failure::wrong("paths"))?
        ));
    }
    let stem = match Path::new(&first).file_stem().and_then(|s| s.to_str()) {
        _ if all.len() > 1 => "Arşiv",
        Some(stem) if from.way(&first).is_file() => stem,
        _ => &first,
    };
    let (room, called) = own_room(&to)?;
    let half = room.way("y.zip");
    // Links are kept as links, and one that is put in meanwhile leads nowhere.
    let mut args = vec!["zip", "-q", "-r", "-y", "/oda/y.zip"];
    args.extend(names.iter().map(String::as_str));
    let done = shut_in(
        board,
        &room.way(""),
        Some((&from.way(""), "/oda", "/ic")),
        &args,
    )
    .map_err(|e| match archive(e) {
        // Nothing is broken: a file went away or cannot be read.
        e if e.code == "arsiv-bozuk" => Failure::new("sikismadi", e.detail),
        e => e,
    })
    .and_then(|()| owned(board, &half, &to))
    .and_then(|()| settle(&half, &to, &format!("{stem}.zip")).map_err(|e| Failure::io(&e, stem)));
    let _ = fs::remove_file(&half);
    let _ = files::remove(&to.way(&called));
    Ok(json!(files::file_name(&done?)))
}

fn archive(e: Failure) -> Failure {
    let has = |word: &str| e.detail.contains(word);
    let code = match () {
        () if has("bwrap:") || has(": not found") => "arsiv-araci",
        () if has("No space left") || has("File size limit") || has("File too large") => "dolu",
        () if has("password") || has("encrypted") => "arsiv-parolali",
        () if has("Unsupported Method") => "arsiv-turu",
        () => "arsiv-bozuk",
    };
    e.or_late(code)
}

const TARS: [&str; 10] = [
    ".tar",
    ".tar.gz",
    ".tgz",
    ".tar.xz",
    ".txz",
    ".tar.bz2",
    ".tbz2",
    ".tar.zst",
    ".tzst",
    ".tar.lzma",
];
const OTHERS: [&str; 4] = [".zip", ".7z", ".gz", ".xz"];

/// Into a folder with the archive's name, or the one thing that is in it.
fn unpack(board: &impl Board, path: &Path, with: &Value) -> Answer {
    let (dir, name) = held(path)?;
    dir.expected(with)?;
    let small = name.to_lowercase();
    let ends = |all: &[&str]| all.iter().find(|e| small.ends_with(**e)).map(|e| e.len());
    let tar = ends(&TARS);
    let end = tar
        .or_else(|| ends(&OTHERS))
        .ok_or_else(|| Failure::new("arsiv-degil", &name))?;
    let stem = name
        .get(..name.len() - end)
        .filter(|s| !s.is_empty())
        .unwrap_or("Arşiv");
    let it = Thing::open(&dir, &name)?;
    if !it.about()?.is_file() {
        return Err(Failure::new("arsiv-degil", name));
    }
    let (room, called) = own_room(&dir)?;
    let inside = room.way("y");
    let done = fs::create_dir(&inside)
        .map_err(|e| Failure::io(&e, &name))
        .and_then(|()| taken_out(board, &it.way(), &inside, room_left(&dir), tar.is_some()))
        .and_then(|()| {
            owned(board, &inside, &dir)?;
            let mut all = fs::read_dir(&inside)
                .map_err(|e| Failure::io(&e, &name))?
                .flatten();
            let (what, to) = match (all.next(), all.next()) {
                (None, _) => return Err(Failure::new("arsiv-bos", &name)),
                // These hold one file and no name for it.
                (Some(one), None) if tar.is_none() && ends(&[".gz", ".xz"]).is_some() => {
                    (one.path(), stem.to_owned())
                }
                (Some(one), None) if one.file_name().to_str().is_some() => {
                    let to = one.file_name().to_string_lossy().into_owned();
                    (one.path(), to)
                }
                _ => (inside.clone(), stem.to_owned()),
            };
            settle(&what, &dir, &to).map_err(|e| Failure::io(&e, &name))
        });
    let _ = files::remove(&dir.way(&called));
    Ok(json!(files::file_name(&done?)))
}

/// What one file may grow to, in blocks of 512: an eighth of the free room stays.
fn room_left(dir: &Held) -> u64 {
    rustix::fs::fstatvfs(&dir.dir).map_or(u64::MAX >> 10, |disk| {
        disk.f_bavail.saturating_mul(disk.f_frsize) / 512 / 8 * 7
    })
}

fn taken_out(
    board: &impl Board,
    from: &Path,
    to: &Path,
    most: u64,
    tar: bool,
) -> Result<(), Failure> {
    // The shell that waits for it says so when a file grew too large.
    let limit = format!("ulimit -c 0; ulimit -f {most}; \"$@\"; exit $?");
    let mut args = vec!["sh", "-c", &limit, "sh"];
    if tar {
        args.extend([
            "tar",
            "--no-same-owner",
            "--no-same-permissions",
            "-xf",
            "/arsiv",
        ]);
    } else {
        // Without a word for one that is locked it would ask for it.
        args.extend(["7z", "x", "-y", "-bd", "-bso0", "-p-", "-o/ic", "/arsiv"]);
    }
    shut_in(board, to, Some((from, "/ic", "/arsiv")), &args).map_err(archive)
}

/// Runs a program where only `to` can be written and only `from` can be read:
/// no link and no name in an archive leads out of there. Both are handed over
/// open, so nothing else can be put in their place. `from` comes with the two
/// names they have in there; `to` alone is `/ic`.
fn shut_in(
    board: &impl Board,
    to: &Path,
    from: Option<(&Path, &str, &str)>,
    program: &[&str],
) -> Result<(), Failure> {
    let (from, to_name, from_name) = from.unwrap_or((Path::new("/dev/null"), "/ic", ""));
    let (Some(from), Some(to)) = (from.to_str(), to.to_str()) else {
        return Err(Failure::wrong("path"));
    };
    let open = "exec 3<\"$1\" 4<\"$2\"; shift 2; exec bwrap \"$@\"";
    let mut args = vec!["-c", open, "sh", to, from];
    // No user namespace: in one, root could not read the users' own files.
    args.extend([
        "--unshare-ipc",
        "--unshare-pid",
        "--unshare-net",
        "--unshare-uts",
    ]);
    args.extend(["--die-with-parent", "--new-session", "--cap-drop", "ALL"]);
    for cap in ["CAP_DAC_OVERRIDE", "CAP_FOWNER", "CAP_CHOWN", "CAP_FSETID"] {
        args.extend(["--cap-add", cap]);
    }
    args.extend(["--ro-bind", "/usr", "/usr", "--symlink", "usr/bin", "/bin"]);
    args.extend([
        "--symlink",
        "usr/lib",
        "/lib",
        "--symlink",
        "usr/lib64",
        "/lib64",
    ]);
    args.extend([
        "--dev",
        "/dev",
        "--tmpfs",
        "/tmp",
        "--bind-fd",
        "3",
        to_name,
    ]);
    if !from_name.is_empty() {
        args.extend(["--ro-bind-fd", "4", from_name]);
    }
    args.extend(["--chdir", "/ic"]);
    args.extend(program);
    board.run_for(HOURS, "sh", &args).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    fn ask(what: &str, with: &Value) -> Answer {
        answer(&Fake::default(), what, with)
    }

    fn folder() -> tempfile::TempDir {
        // Under /tmp, which is none of the system's folders.
        tempfile::tempdir_in("/tmp").unwrap()
    }

    #[test]
    fn a_text_is_written_whole_and_only_over_what_was_read() {
        let dir = folder();
        let at = dir.path().join("not.txt");
        fs::write(&at, "bir\r\niki").unwrap();
        fs::set_permissions(&at, Permissions::from_mode(0o640)).unwrap();
        std::os::unix::fs::symlink(&at, dir.path().join("kisayol")).unwrap();
        let mut read = ask("text", &json!({"path": dir.path().join("kisayol")})).unwrap();
        assert_eq!(
            (&read["text"], &read["path"]),
            (&json!("bir\r\niki"), &json!(at))
        );
        read["text"] = json!("üç");
        let stamp = ask("write", &read).unwrap()["stamp"].clone();
        assert_eq!(fs::read_to_string(&at).unwrap(), "üç");
        assert_eq!(fs::metadata(&at).unwrap().mode() & 0o777, 0o640);
        assert_eq!(ask("write", &read).unwrap_err().code, "metin-degisti");
        read["stamp"] = stamp;
        ask("write", &read).unwrap();
        read["path"] = json!(dir.path().join("kisayol"));
        assert_eq!(ask("write", &read).unwrap_err().code, "baglanti-dosyasi");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);

        for (name, what, code) in [
            ("a", &b"a\0b"[..], "metin-degil"),
            ("b", &[0xFF, 0xFE][..], "metin-degil"),
            ("c", &vec![b'a'; 1 + (1 << 20)][..], "metin-buyuk"),
        ] {
            fs::write(dir.path().join(name), what).unwrap();
            let no = ask("text", &json!({"path": dir.path().join(name)})).unwrap_err();
            assert_eq!(no.code, code);
        }
        let no = ask(
            "write",
            &json!({"path": "/etc/hostname", "text": "x", "stamp": ""}),
        );
        assert_eq!(no.unwrap_err().code, "degisti");
    }

    #[test]
    fn a_new_file_takes_no_ones_place() {
        let dir = folder();
        let with = json!({"path": dir.path(), "name": "Yeni metin.txt"});
        assert_eq!(ask("new-file", &with).unwrap(), "Yeni metin.txt");
        assert_eq!(ask("new-file", &with).unwrap(), "Yeni metin (2).txt");
    }

    #[test]
    fn rights_are_changed_but_never_through_a_link() {
        let dir = folder();
        let at = dir.path().join("a");
        fs::write(&at, "").unwrap();
        fs::set_permissions(&at, Permissions::from_mode(0o2755)).unwrap();
        ask("set-rights", &json!({"path": at, "mode": 0o640})).unwrap();
        assert_eq!(fs::metadata(&at).unwrap().mode() & 0o7777, 0o2640);
        let said = ask("rights", &json!({ "path": at })).unwrap();
        assert_eq!(
            (&said["mode"], &said["folder"]),
            (&json!(0o640), &json!(false))
        );
        std::os::unix::fs::symlink(&at, dir.path().join("l")).unwrap();
        for (with, code) in [
            (
                json!({"path": dir.path().join("l"), "mode": 0o777}),
                "baglanti-dosyasi",
            ),
            (json!({"path": at, "mode": 0o4777}), "istek"),
            (json!({"path": at, "owner": "yok-boyle"}), "istek"),
            (
                json!({"path": "/etc", "mode": 0o777, "system": true}),
                "korunan",
            ),
            (json!({"path": "/etc/hostname", "mode": 0o777}), "degisti"),
            (
                json!({"path": "/etc/ssl", "mode": 0o777, "system": true, "all": true}),
                "korunan",
            ),
        ] {
            assert_eq!(ask("set-rights", &with).unwrap_err().code, code, "{with}");
        }
        assert_eq!(fs::metadata(&at).unwrap().mode() & 0o777, 0o640);

        let board = Fake::default();
        let sub = dir.path().join("k");
        fs::create_dir(&sub).unwrap();
        answer(
            &board,
            "set-rights",
            &json!({"path": sub, "mode": 0o750, "all": true}),
        )
        .unwrap();
        assert_eq!(board.called("chmod -R u=rXw,g=rX,o= -- /ic"), 1);
        assert_eq!(fs::metadata(&sub).unwrap().mode() & 0o777, 0o750);
    }

    #[test]
    fn archives_are_opened_shut_in_and_leave_nothing_half() {
        let dir = folder();
        let at = |name: &str| dir.path().join(name);
        for name in ["Ödev.zip", "a.TAR.GZ", "a.txt"] {
            fs::write(at(name), "x").unwrap();
        }
        let left = || fs::read_dir(dir.path()).unwrap().count();
        for (said, code) in [
            ("!ERROR: Wrong password", "arsiv-parolali"),
            ("!Can not open the file as archive", "arsiv-bozuk"),
            ("!No space left on device", "dolu"),
            ("!File size limit exceeded", "dolu"),
            ("!bwrap: Can't find source path", "arsiv-araci"),
            ("!sh: 1: 7z: not found", "arsiv-araci"),
            ("!ERROR: Unsupported Method : a", "arsiv-turu"),
            ("", "arsiv-bos"),
        ] {
            let board = Fake::default().on("bwrap", &[said]);
            let no = answer(&board, "unpack", &json!({"path": at("Ödev.zip")})).unwrap_err();
            assert_eq!((no.code, left()), (code, 3));
            assert_eq!(board.called("--cap-drop ALL"), 1);
        }
        let board = Fake::default();
        let _ = answer(&board, "unpack", &json!({"path": at("a.TAR.GZ")}));
        assert_eq!(board.called("tar --no-same-owner"), 1);
        assert_eq!(
            ask("unpack", &json!({"path": at("a.txt")}))
                .unwrap_err()
                .code,
            "arsiv-degil"
        );

        let with = json!({"paths": [at("a.txt"), "/etc/hostname"]});
        assert_eq!(ask("pack", &with).unwrap_err().code, "istek");
        let board = Fake::default().on("zip", &["!zip I/O error: No space left on device"]);
        let no = answer(&board, "pack", &json!({"paths": [at("a.txt")]})).unwrap_err();
        assert_eq!((no.code, left()), ("dolu", 3));
        assert_eq!(board.called("/oda/y.zip ./a.txt"), 1);
        let board = Fake::default().on("zip", &["!zip warning: could not open for reading: a.txt"]);
        let no = answer(&board, "pack", &json!({"paths": [at("a.txt")]})).unwrap_err();
        assert_eq!((no.code, left()), ("sikismadi", 3));
    }
}
