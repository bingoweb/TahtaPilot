//! What runs on the board, from `/proc`, and ending one.

use std::{collections::HashMap, fs, os::unix::fs::MetadataExt as _, path::Path};

use rustix::{
    io::Errno,
    process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal, setpriority_process},
};
use serde_json::{Value, json};

use crate::{
    board::{Answer, Failure},
    services,
};

pub const PROC: &str = "/proc";

pub fn answer(proc: &Path, what: &str, with: &Value) -> Answer {
    if what == "list" {
        return list(proc);
    }
    let pid = number(with)?;
    // Held before it is looked at: its number cannot go to another now.
    let held = pidfd_open(pid, PidfdFlags::empty());
    let one = same(proc, pid, with)?;
    match what {
        "end" => {
            kept(proc, pid, &one)?;
            let force = with["force"].as_bool().unwrap_or(false);
            let signal = if force { Signal::KILL } else { Signal::TERM };
            held.and_then(|held| pidfd_send_signal(held, signal))
        }
        "nice" => {
            let nice = with["nice"].as_i64().and_then(|n| i32::try_from(n).ok());
            let nice = nice
                .filter(|n| (-20..=19).contains(n))
                .ok_or_else(|| Failure::wrong("nice"))?;
            // Each of its threads has one of its own.
            let threads = fs::read_dir(proc.join(digits(pid)).join("task"));
            let threads = threads.into_iter().flatten().flatten();
            for thread in threads.filter_map(|t| t.file_name().to_str()?.parse().ok()) {
                if thread != pid.as_raw_nonzero().get() {
                    let _ = setpriority_process(Pid::from_raw(thread), nice);
                }
            }
            setpriority_process(Some(pid), nice)
        }
        _ => return Err(Failure::new("bilinmiyor", what)),
    }
    .map(|()| Value::Null)
    .map_err(|e| match e {
        Errno::SRCH => Failure::new("yok", one.name),
        e => Failure::new("olmadi", e.to_string()),
    })
}

/// `/proc/N/stat`, as far as it is shown.
#[derive(Debug, PartialEq, Eq)]
struct One {
    name: String,
    state: char,
    parent: i32,
    /// Ticks of the processor it has used.
    used: u64,
    nice: i64,
    /// Ticks after the board was switched on; with the number, its identity.
    start: u64,
    pages: u64,
}

fn read(stat: &str) -> Option<One> {
    // The name may have spaces and brackets of its own.
    let (_, rest) = stat.split_once(" (")?;
    let (name, rest) = rest.rsplit_once(") ")?;
    let parts: Vec<&str> = rest.split_whitespace().collect();
    let number = |i: usize| parts.get(i)?.parse::<u64>().ok();
    Some(One {
        name: name.to_owned(),
        state: parts.first()?.chars().next()?,
        parent: parts.get(1)?.parse().ok()?,
        used: number(11)? + number(12)?,
        nice: parts.get(16)?.parse().ok()?,
        start: number(19)?,
        pages: number(21)?,
    })
}

/// Everything that runs, with what it used until now: the page knows from two
/// answers how busy each one is.
fn list(proc: &Path) -> Answer {
    let failed = |e: std::io::Error| Failure::io(&e, proc.display());
    let stat = fs::read_to_string(proc.join("stat")).map_err(failed)?;
    let all = stat.lines().next().unwrap_or_default().split_whitespace();
    // What guests used is in the users' time already.
    let total: u64 = all
        .skip(1)
        .take(8)
        .filter_map(|n| n.parse::<u64>().ok())
        .sum();
    let people = people(&fs::read_to_string("/etc/passwd").unwrap_or_default());
    let page = rustix::param::page_size() as u64;
    let rows = fs::read_dir(proc).map_err(failed)?.flatten();
    let rows = rows.filter_map(|entry| {
        let pid: i32 = entry.file_name().to_str()?.parse().ok()?;
        // It may end while it is being looked at.
        let one = read(&fs::read_to_string(entry.path().join("stat")).ok()?)?;
        let uid = entry.metadata().ok()?.uid();
        let command = command(&entry.path());
        Some(json!({
            "pid": pid,
            "parent": one.parent,
            "name": one.name,
            "state": one.state,
            "user": people.get(&uid).cloned().unwrap_or_else(|| uid.to_string()),
            "used": one.used,
            "memory": one.pages * page,
            "nice": one.nice,
            "start": one.start,
            // The kernel's own threads have no command.
            "system": command.is_empty(),
            "command": command,
        }))
    });
    Ok(json!({ "total": total, "rows": rows.collect::<Vec<_>>() }))
}

fn command(at: &Path) -> String {
    let raw = fs::read(at.join("cmdline")).unwrap_or_default();
    let text = String::from_utf8_lossy(&raw).replace('\0', " ");
    text.trim().chars().take(600).collect()
}

fn people(passwd: &str) -> HashMap<u32, String> {
    let all = passwd.lines().filter_map(|l| {
        let mut parts = l.split(':');
        let name = parts.next()?;
        Some((parts.nth(1)?.parse().ok()?, name.to_owned()))
    });
    all.collect()
}

fn number(with: &Value) -> Result<Pid, Failure> {
    let pid = with["pid"].as_i64().and_then(|n| i32::try_from(n).ok());
    pid.filter(|n| *n > 0)
        .and_then(Pid::from_raw)
        .ok_or_else(|| Failure::wrong("pid"))
}

fn digits(pid: Pid) -> String {
    pid.as_raw_nonzero().to_string()
}

/// The one that was shown: its number may belong to another by now.
fn same(proc: &Path, pid: Pid, with: &Value) -> Result<One, Failure> {
    let start = with["start"]
        .as_u64()
        .ok_or_else(|| Failure::wrong("start"))?;
    let about = fs::read_to_string(proc.join(digits(pid)).join("stat"));
    about
        .ok()
        .and_then(|s| read(&s))
        .filter(|one| one.start == start)
        .ok_or_else(|| Failure::new("yok", digits(pid)))
}

/// What the board or this connection cannot do without is not ended.
fn kept(proc: &Path, pid: Pid, one: &One) -> Result<(), Failure> {
    let at = proc.join(digits(pid));
    let group = fs::read_to_string(at.join("cgroup")).unwrap_or_default();
    // Some have groups of their own below: `…/systemd-udevd.service/udev`.
    let service = group
        .trim()
        .split('/')
        .any(|part| services::KEPT.contains(&part));
    // This program, and what carries its connection.
    let mut above = i32::try_from(std::process::id()).ok();
    let mut own = false;
    while let Some(id) = above.filter(|id| *id > 1) {
        own |= id == pid.as_raw_nonzero().get();
        let stat = fs::read_to_string(proc.join(id.to_string()).join("stat"));
        above = stat.ok().and_then(|s| read(&s)).map(|one| one.parent);
    }
    if pid.is_init() || own || service || command(&at).is_empty() {
        return Err(Failure::new("gerekli", one.name.clone()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::*;

    fn real(what: &str, with: &Value) -> Answer {
        answer(Path::new(PROC), what, with)
    }

    fn find(pid: u32) -> Option<Value> {
        let all = real("list", &Value::Null).unwrap();
        let rows = all["rows"].as_array().unwrap();
        rows.iter().find(|r| r["pid"] == pid).cloned()
    }

    #[test]
    fn a_name_may_have_brackets() {
        let stat = "42 (Web (Content) x) S 7 42 42 0 -1 4194304 100 0 0 0 \
            150 50 0 0 20 -5 9 0 8812 9 321 x";
        let one = read(stat).unwrap();
        assert_eq!((one.name.as_str(), one.state), ("Web (Content) x", 'S'));
        assert_eq!((one.parent, one.used, one.nice), (7, 200, -5));
        assert_eq!((one.start, one.pages), (8812, 321));
        assert_eq!(read("42 (half) S 7"), None);
    }

    #[test]
    fn one_is_shown_slowed_and_ended() {
        let mut child = Command::new("sleep").arg("300").spawn().unwrap();
        let row = find(child.id()).unwrap();
        let own = Command::new("id").arg("-un").output().unwrap().stdout;
        assert_eq!(row["user"], String::from_utf8(own).unwrap().trim());
        let with = |nice: i32| json!({"pid": row["pid"], "start": row["start"], "nice": nice});
        real("nice", &with(10)).unwrap();
        let row = find(child.id()).unwrap();
        assert_eq!(
            (&row["nice"], &row["command"]),
            (&json!(10), &json!("sleep 300"))
        );
        assert_eq!(real("nice", &with(50)).unwrap_err().code, "istek");
        // Another that got the same number.
        let other = json!({"pid": row["pid"], "start": 1});
        assert_eq!(real("end", &other).unwrap_err().code, "yok");
        real("end", &with(0)).unwrap();
        child.wait().unwrap();
        assert_eq!(real("end", &with(0)).unwrap_err().code, "yok");
    }

    #[test]
    fn what_carries_the_connection_stays() {
        let proc = tempfile::tempdir().unwrap();
        // Numbers far above what a machine gives out.
        for (pid, command, group) in [
            ("1", "/sbin/init", "/init.scope"),
            ("2147480001", "", "/"),
            (
                "2147480002",
                "tahtapilotd",
                "/system.slice/tahtapilotd.service",
            ),
            ("2147480003", "cron", "/system.slice/cron.service"),
            (
                "2147480004",
                "udevd",
                "/system.slice/systemd-udevd.service/udev",
            ),
        ] {
            let at = proc.path().join(pid);
            fs::create_dir(&at).unwrap();
            let stat = format!("{pid} (x) S 1 1 1 0 -1 0 0 0 0 0 1 1 0 0 20 0 1 0 5 9 1 x");
            fs::write(at.join("stat"), stat).unwrap();
            fs::write(at.join("cmdline"), command).unwrap();
            fs::write(at.join("cgroup"), format!("0::{group}\n")).unwrap();
        }
        let end = |pid: i64| {
            let said = answer(proc.path(), "end", &json!({"pid": pid, "start": 5}));
            said.unwrap_err().code
        };
        for pid in [1, 2_147_480_001, 2_147_480_002, 2_147_480_004] {
            assert_eq!(end(pid), "gerekli");
        }
        // Asked to end, but there is none.
        assert_eq!(end(2_147_480_003), "yok");
        assert_eq!((end(0), end(-5)), ("istek", "istek"));
        let own = find(std::process::id()).unwrap();
        let own = json!({"pid": own["pid"], "start": own["start"]});
        assert_eq!(real("end", &own).unwrap_err().code, "gerekli");
    }
}
