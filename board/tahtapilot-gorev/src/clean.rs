//! Removes what only takes up room: system logs and program caches that
//! nobody needed for a month, and packages already installed. Documents, the
//! trash and the downloads are never touched (owner's decision 2026-12-19).

use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime},
};

use serde_json::{Value, json};

use crate::Board;

const OLD: Duration = Duration::from_hours(30 * 24);
const LOGS: &str = "/var/log/journal";
const PACKAGES: &str = "/var/cache/apt/archives";
/// Below `~/.cache`, what its program makes again when it is missing. Only
/// these: some programs keep real work there, Xournal++ its autosaves.
const CACHES: [&str; 14] = [
    "Google",
    "babl",
    "chromium",
    "fontconfig",
    "gegl-0.4",
    "google-chrome",
    "gstreamer-1.0",
    "mesa_shader_cache",
    "mesa_shader_cache_db",
    "microsoft-edge",
    "mozilla",
    "qtshadercache",
    "qtshadercache-x86_64-little_endian-lp64",
    "thumbnails",
];
const PROGRAM: &str = "/opt/tahtapilot/bin/tahtapilot-gorev";

pub fn run(board: &impl Board) -> Value {
    let mut failed = Vec::new();
    let mut note = |done: Result<String, String>| {
        done.unwrap_or_else(|e| {
            failed.push(e);
            String::new()
        })
    };
    let size = |folder| number(&board.run("du", &["-sb", folder]).unwrap_or_default());
    let before = (size(LOGS), size(PACKAGES));
    note(board.run("journalctl", &["--vacuum-time=30d"]));
    let packages = board.run("apt-get", &["clean"]);
    // Pardus is being updated right now, which ends with the same cleaning.
    if !packages
        .as_ref()
        .is_err_and(|e| e.contains("Could not get lock"))
    {
        note(packages);
    }
    let after = (size(LOGS), size(PACKAGES));
    let mut caches = 0;
    for (user, home) in people(&note(board.run("getent", &["passwd"]))) {
        let folder = format!("{home}/.cache");
        // As its owner: a link put there leads nowhere its owner could not
        // go anyway.
        let args = ["-u", user, "--", PROGRAM, "cache", &folder];
        caches += number(&note(board.run("runuser", &args)));
    }
    json!({
        "result": if failed.is_empty() { "done" } else { "failed" },
        "logs": before.0.saturating_sub(after.0),
        "packages": before.1.saturating_sub(after.1),
        "caches": caches,
        "errors": failed,
    })
}

fn number(out: &str) -> u64 {
    out.split_whitespace()
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

/// Names and homes of the people among the accounts.
fn people(passwd: &str) -> Vec<(&str, &str)> {
    passwd
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(':').collect();
            let [name, _, id, _, _, home, _] = fields[..] else {
                return None;
            };
            let id: u32 = id.parse().ok()?;
            ((1000..60_000).contains(&id) && home.starts_with("/home/")).then_some((name, home))
        })
        .collect()
}

/// Removes the files in the known caches of a `.cache` folder that were
/// neither read nor written for a month, and returns their bytes. Neither
/// links nor other file systems are followed.
pub fn old_files(folder: &Path) -> u64 {
    if folder.file_name().is_none_or(|n| n != ".cache") {
        return 0;
    }
    let Ok(home) = fs::symlink_metadata(folder) else {
        return 0;
    };
    let mut freed = 0;
    let mut folders: Vec<_> = CACHES
        .iter()
        .map(|name| folder.join(name))
        .filter(|f| fs::symlink_metadata(f).is_ok_and(|m| m.is_dir() && together(&home, &m)))
        .filter(|_| home.is_dir())
        .collect();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            // Of the entry itself, not of what a link points to.
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                if together(&home, &meta) {
                    folders.push(entry.path());
                }
            } else if meta.is_file() && is_old(&meta) && fs::remove_file(entry.path()).is_ok() {
                freed += meta.len();
            }
        }
    }
    freed
}

/// Both are on one file system.
#[cfg(unix)]
fn together(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    a.dev() == b.dev()
}

#[cfg(not(unix))]
const fn together(_: &fs::Metadata, _: &fs::Metadata) -> bool {
    true
}

fn is_old(meta: &fs::Metadata) -> bool {
    let now = SystemTime::now();
    let old = |time: SystemTime| now.duration_since(time).is_ok_and(|age| age > OLD);
    meta.modified().is_ok_and(old) && meta.accessed().is_ok_and(old)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Fake;

    const PASSWD: &str = "root:x:0:0:root:/root:/bin/bash
nobody:x:65534:65534:nobody:/nonexistent:/usr/sbin/nologin
etapadmin:x:1000:1000:ETAP:/home/etapadmin:/bin/bash
ogrenci:x:1002:1002::/home/ogrenci:/bin/bash
hizmet:x:1003:1003::/var/lib/hizmet:/bin/false";

    #[test]
    fn everything_is_tried_and_counted() {
        let board = Fake::default()
            .on("du -sb /var/log", &["4000 /var/log/journal", "1500 x"])
            .on("du -sb /var/cache", &["700 x", "900 x"])
            .on(
                "apt-get clean",
                &["!apt-get: broken", "!E: Could not get lock /x"],
            )
            .on("getent", &[PASSWD])
            .on("runuser", &["100", "20"]);
        let done = run(&board);
        assert_eq!(done["logs"], 2500);
        assert_eq!(done["packages"], 0);
        assert_eq!(done["caches"], 120);
        assert_eq!(done["result"], "failed");
        assert_eq!(done["errors"], json!(["apt-get: broken"]));
        assert_eq!(board.called("runuser"), 2);
        let student = format!("runuser -u ogrenci -- {PROGRAM} cache /home/ogrenci/.cache");
        assert_eq!(board.called(&student), 1);
        // An update that runs at the same time is no failure.
        assert_eq!(run(&board)["result"], "done");
    }

    #[test]
    fn only_old_files_of_a_cache_go() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join(".cache");
        fs::create_dir_all(cache.join("google-chrome/b")).unwrap();
        fs::create_dir_all(cache.join("xournalpp/autosaves")).unwrap();
        let file = |path: &Path, read_days: u64, written_days: u64| {
            fs::write(path, "12345").unwrap();
            let ago = |days| SystemTime::now() - Duration::from_hours(24 * days);
            let times = fs::FileTimes::new()
                .set_accessed(ago(read_days))
                .set_modified(ago(written_days));
            let file = fs::File::options().write(true).open(path).unwrap();
            file.set_times(times).unwrap();
        };
        file(&cache.join("google-chrome/b/old"), 31, 40);
        let work = cache.join("xournalpp/autosaves/7.autosave.xopp");
        file(&work, 99, 99);
        file(&cache.join("loose"), 99, 99);
        file(&cache.join("google-chrome/read"), 2, 400);
        file(&cache.join("google-chrome/written"), 400, 2);
        let outside = dir.path().join("outside");
        fs::create_dir(&outside).unwrap();
        file(&outside.join("old"), 99, 99);
        #[cfg(unix)]
        for link in ["google-chrome/link", "mozilla"] {
            std::os::unix::fs::symlink(&outside, cache.join(link)).unwrap();
        }
        assert_eq!(old_files(&outside), 0);
        assert_eq!(old_files(&cache), 5);
        assert!(!cache.join("google-chrome/b/old").exists());
        for kept in ["google-chrome/read", "google-chrome/written", "loose"] {
            assert!(cache.join(kept).exists(), "{kept}");
        }
        assert!(work.exists(), "somebody's drawing");
        assert!(outside.join("old").exists());
        assert_eq!(old_files(&cache), 0);
    }
}
