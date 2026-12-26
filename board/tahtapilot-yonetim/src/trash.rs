//! The board's bins: everybody's own, and those on USB sticks. What is in one
//! is touched only as its owner, whose files say where things came from.

use std::{
    fs,
    os::unix::fs::MetadataExt as _,
    path::{Component, Path, PathBuf},
    time::Duration,
};

use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure, HOURS, unescape},
    files::{beginning, drives, free, homes},
};

const ROOT: &str = "root";
/// Nobody writes more into one.
const INFO: u64 = 64 << 10;

struct Bin {
    /// With `files` and `info` in it.
    at: PathBuf,
    /// What the paths in it begin at.
    top: PathBuf,
    user: String,
}

/// Bins that exist. What was in a folder of the system's is in root's own.
fn bins() -> Vec<Bin> {
    let homes = homes();
    let people = homes.iter().map(|h| (h.uid, h.user.as_str(), &*h.path));
    let people: Vec<_> = people.chain([(0, ROOT, "/root")]).collect();
    let own = people.iter().map(|(_, user, home)| Bin {
        at: Path::new(home).join(".local/share/Trash"),
        top: PathBuf::from("/"),
        user: (*user).to_owned(),
    });
    let drives = drives();
    let on_drives = drives.iter().flat_map(|d| {
        people.iter().map(move |(uid, user, _)| Bin {
            at: d.join(format!(".Trash-{uid}")),
            top: d.clone(),
            user: (*user).to_owned(),
        })
    });
    let all = own.chain(on_drives);
    all.filter(|b| b.at.join("info").is_dir() && (b.user != ROOT || plain(b)))
        .collect()
}

/// Root follows no links of other people's: a stick can be prepared at home.
fn plain(bin: &Bin) -> bool {
    ["files", "info"].iter().all(|part| {
        let at = bin.at.join(part);
        at.canonicalize().is_ok_and(|real| real == at)
            && fs::metadata(&at).is_ok_and(|m| m.uid() == 0)
    })
}

/// Root puts a thing only where its bin says by itself, through no link.
fn lawful(bin: &Bin, dir: &Path) -> bool {
    let mut parts = dir.components();
    let there = dir
        .ancestors()
        .find_map(|a| Some((a, a.canonicalize().ok()?)));
    dir.starts_with(&bin.top)
        && parts.all(|p| p != Component::ParentDir)
        && there.is_some_and(|(a, real)| a == real)
}

/// Moves one thing there, as the owner of the folder it is in.
pub fn put(board: &impl Board, path: &Path) -> Result<(), Failure> {
    let failed = |e: std::io::Error| Failure::io(&e, path.display());
    fs::symlink_metadata(path).map_err(failed)?;
    let dir = path.parent().unwrap_or(path);
    let uid = fs::metadata(dir).map_err(failed)?.uid();
    let homes = homes();
    let user = homes.iter().find(|h| h.uid == uid);
    let user = user.map_or(ROOT, |h| h.user.as_str());
    // Only its name changes, on the same disk.
    let limit = Duration::from_mins(1);
    as_owner(board, limit, user, &["gio", "trash", "--"], path)
}

/// Runs a command on one path as this user.
fn as_owner(
    board: &impl Board,
    limit: Duration,
    user: &str,
    command: &[&str],
    path: &Path,
) -> Result<(), Failure> {
    let mut args = vec!["-u", user, "--"];
    args.extend(command);
    args.push(path.to_str().ok_or_else(|| Failure::wrong("paths"))?);
    match board.run_for(limit, "runuser", &args) {
        Ok(_) => Ok(()),
        Err(e) if e.detail.contains("ermission denied") => Err(e.or_late("izin")),
        Err(e) => Err(e.or_late("olmadi")),
    }
}

pub fn answer(board: &impl Board, what: &str, with: &Value) -> Answer {
    let work = match what {
        "list" => return Ok(bins().iter().flat_map(things).collect()),
        "restore" => restore,
        "delete" => delete,
        _ => return Err(Failure::new("bilinmiyor", what)),
    };
    let mut done = 0;
    let mut failed = Vec::new();
    for item in with["items"].as_array().into_iter().flatten() {
        let (bin, name) = chosen(item)?;
        // Another thing may have this name in the bin by now.
        let same = about(&bin, name).is_some_and(|(_, when)| item["when"] == *when);
        let did = if same {
            work(board, &bin, name)
        } else {
            Err(Failure::new("yok", name))
        };
        match did {
            Ok(()) => done += 1,
            Err(e) => {
                failed.push(json!({ "name": name, "error": e.code, "detail": e.detail }));
            }
        }
    }
    Ok(json!({ "done": done, "failed": failed }))
}

/// Only a bin there really is, and one name directly in it.
fn chosen(item: &Value) -> Result<(Bin, &str), Failure> {
    let wrong = || Failure::wrong("items");
    let name = item["id"].as_str().ok_or_else(wrong)?;
    if name.contains(['/', '\0']) || ["", ".", ".."].contains(&name) {
        return Err(wrong());
    }
    let at = Path::new(item["bin"].as_str().ok_or_else(wrong)?);
    let bin = bins().into_iter().find(|b| b.at == at);
    Ok((bin.ok_or_else(wrong)?, name))
}

fn info(bin: &Bin, id: &str) -> PathBuf {
    bin.at.join("info").join(format!("{id}.trashinfo"))
}

fn things(bin: &Bin) -> Vec<Value> {
    let infos = fs::read_dir(bin.at.join("info")).into_iter().flatten();
    infos
        .filter_map(|entry| {
            let file = entry.ok()?.file_name();
            let id = file.to_str()?.strip_suffix(".trashinfo")?;
            let (from, when) = about(bin, id)?;
            let here = fs::symlink_metadata(bin.at.join("files").join(id)).ok()?;
            Some(json!({
                "bin": bin.at,
                "id": id,
                "name": from.file_name()?.to_str()?,
                "from": from.parent(),
                "when": when,
                "folder": here.is_dir(),
                "size": (!here.is_dir()).then_some(here.len()),
            }))
        })
        .collect()
}

/// Where a thing came from, and when it was thrown away.
fn about(bin: &Bin, id: &str) -> Option<(PathBuf, String)> {
    let said = String::from_utf8(beginning(&info(bin, id), INFO, false).ok()?).ok()?;
    let value = |key: &str| said.lines().find_map(|l| l.strip_prefix(key));
    let from = String::from_utf8(unescape(value("Path=")?)?).ok()?;
    let when = value("DeletionDate=").unwrap_or_default().to_owned();
    Some((bin.top.join(from), when))
}

fn restore(board: &impl Board, bin: &Bin, id: &str) -> Result<(), Failure> {
    let gone = || Failure::new("yok", id);
    let (from, _) = about(bin, id).ok_or_else(gone)?;
    let dir = from.parent().ok_or_else(gone)?;
    let name = from.file_name().and_then(|n| n.to_str()).ok_or_else(gone)?;
    if bin.user == ROOT && !lawful(bin, dir) {
        return Err(Failure::new("izin", dir.display().to_string()));
    }
    as_owner(board, HOURS, &bin.user, &["mkdir", "-p", "--"], dir)?;
    let to = free(dir, name)?;
    let here = bin.at.join("files").join(id);
    let source = here.to_str().ok_or_else(gone)?;
    as_owner(board, HOURS, &bin.user, &["mv", "-nT", "--", source], &to)?;
    // Somebody was quicker with the name.
    if fs::symlink_metadata(&here).is_ok() {
        return Err(Failure::new("var", name));
    }
    as_owner(board, HOURS, &bin.user, &["rm", "-f", "--"], &info(bin, id))
}

/// For good; the dashboard has asked.
fn delete(board: &impl Board, bin: &Bin, id: &str) -> Result<(), Failure> {
    let here = bin.at.join("files").join(id);
    as_owner(board, HOURS, &bin.user, &["rm", "-rf", "--"], &here)?;
    as_owner(board, HOURS, &bin.user, &["rm", "-f", "--"], &info(bin, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{Real, tests::Fake};

    /// Runs as whoever the test is: there is no other user to be.
    struct Own;

    impl Board for Own {
        fn run_for(
            &self,
            limit: Duration,
            program: &str,
            args: &[&str],
        ) -> Result<String, Failure> {
            match (program, args) {
                ("runuser", ["-u", _, "--", program, rest @ ..]) => {
                    Real.run_for(limit, program, rest)
                }
                _ => Real.run_for(limit, program, args),
            }
        }
        fn said_for(&self, limit: Duration, program: &str, args: &[&str]) -> String {
            Real.said_for(limit, program, args)
        }
        fn feed(&self, program: &str, args: &[&str], input: &str) -> Result<Value, Failure> {
            Real.feed(program, args, input)
        }
        fn panel(
            &self,
            _: &[u8],
            _: Option<std::time::Duration>,
        ) -> Result<Option<crate::panel::Reply>, Failure> {
            Ok(None)
        }

        fn sleep(&self, _: std::time::Duration) {}
    }

    fn bin(top: &Path) -> Bin {
        let at = top.join(".Trash-1000");
        for part in ["files", "info"] {
            fs::create_dir_all(at.join(part)).unwrap();
        }
        fs::write(at.join("files/odev.2.txt"), "abc").unwrap();
        let info = "[Trash Info]\nPath=Ders/%C3%B6dev.txt\nDeletionDate=2026-12-19T10:00:00\n";
        fs::write(at.join("info/odev.2.txt.trashinfo"), info).unwrap();
        let (top, user) = (top.to_owned(), "ali".to_owned());
        Bin { at, top, user }
    }

    #[test]
    fn a_thing_goes_back_to_where_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let at = |n: &str| dir.path().join(n);
        let bin = bin(dir.path());
        let all = things(&bin);
        assert_eq!(all.len(), 1);
        assert_eq!(
            (&all[0]["name"], &all[0]["size"]),
            (&json!("ödev.txt"), &json!(3))
        );
        assert_eq!(all[0]["from"], json!(at("Ders")));
        // Another one has its name by now.
        fs::create_dir(at("Ders")).unwrap();
        fs::write(at("Ders/ödev.txt"), "yeni").unwrap();
        restore(&Own, &bin, "odev.2.txt").unwrap();
        assert_eq!(fs::read_to_string(at("Ders/ödev (2).txt")).unwrap(), "abc");
        assert_eq!(fs::read_to_string(at("Ders/ödev.txt")).unwrap(), "yeni");
        assert_eq!(things(&bin), [] as [Value; 0]);
        let again = restore(&Own, &bin, "odev.2.txt");
        assert_eq!(again.unwrap_err().code, "yok");
    }

    #[test]
    fn root_puts_nothing_where_a_prepared_stick_says() {
        let dir = tempfile::tempdir().unwrap();
        let top = dir.path().canonicalize().unwrap();
        let mut bin = bin(&top);
        bin.user = ROOT.to_owned();
        std::os::unix::fs::symlink("/etc", top.join("Ders")).unwrap();
        let said = restore(&Own, &bin, "odev.2.txt").unwrap_err();
        assert_eq!(said.code, "izin");
        for bad in ["/etc/cron.d", "yok/../../etc", "Ders/a"] {
            assert!(!lawful(&bin, &top.join(bad)), "{bad}");
        }
        assert!(lawful(&bin, &top.join("yeni/alt")));
        assert_eq!(plain(&bin), fs::metadata(&top).unwrap().uid() == 0);
        fs::remove_dir_all(bin.at.join("files")).unwrap();
        std::os::unix::fs::symlink("/etc", bin.at.join("files")).unwrap();
        assert!(!plain(&bin));
    }

    #[test]
    fn a_pipe_in_a_bin_holds_nothing_up() {
        let dir = tempfile::tempdir().unwrap();
        let bin = bin(dir.path());
        let pipe = info(&bin, "boru");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.unwrap().success());
        std::os::unix::fs::symlink("/dev/zero", info(&bin, "sonsuz")).unwrap();
        assert_eq!(things(&bin).len(), 1);
    }

    #[test]
    fn only_the_chosen_thing_is_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let bin = bin(dir.path());
        fs::write(bin.at.join("files/kalan"), "").unwrap();
        delete(&Own, &bin, "odev.2.txt").unwrap();
        assert!(bin.at.join("files/kalan").exists());
        assert!(!bin.at.join("files/odev.2.txt").exists());
        assert!(!info(&bin, "odev.2.txt").exists());
    }

    #[test]
    fn nothing_outside_a_bin_can_be_named() {
        let board = Fake::default();
        for (bin, id) in [
            ("/", "etc"),
            ("/home/x/.local/share/Trash", "../a"),
            ("/", ".."),
            ("/", ""),
        ] {
            let with = json!({ "items": [{ "bin": bin, "id": id }] });
            let said = answer(&board, "delete", &with);
            assert_eq!(said.unwrap_err().code, "istek");
        }
        assert_eq!(board.called(""), 0);
    }
}
