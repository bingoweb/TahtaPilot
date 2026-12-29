//! The board's services: what each does, and starting and stopping them.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    time::Duration,
};

use serde_json::{Value, json};

use crate::board::{Answer, Board, Failure};

/// Without one of these the board is out of reach, or does not work at all:
/// they may be started again, never stopped. The name servers are among them
/// because the way to the board goes through a name.
pub const KEPT: [&str; 12] = [
    "ssh.service",
    "tahtapilotd.service",
    "NetworkManager.service",
    "wpa_supplicant.service",
    "dns-server.service",
    "smartdns-rs.service",
    "systemd-resolved.service",
    "dbus.service",
    "polkit.service",
    "systemd-logind.service",
    "systemd-journald.service",
    "systemd-udevd.service",
];
/// Starting one of these switches the board off, puts it to sleep or leaves it
/// without its desktop; "Kilit ve güç" does it, after asking.
const ENDS: [&str; 14] = [
    "tahtapilot-kapanma",
    "systemd-poweroff",
    "systemd-halt",
    "systemd-reboot",
    "systemd-kexec",
    "systemd-soft-reboot",
    "systemd-exit",
    "systemd-suspend",
    "systemd-hibernate",
    "systemd-hybrid-sleep",
    "rescue",
    "emergency",
    "initrd-",
    "system-update-cleanup",
];
/// Starting one of these again takes the desktop and the sessions with it.
const NEVER_AGAIN: [&str; 2] = ["dbus.service", "systemd-logind.service"];

pub fn answer(board: &impl Board, what: &str, with: &Value) -> Answer {
    if what == "list" {
        return list(board);
    }
    let name = unit(with, ".service")?;
    match what {
        "show" => {
            let args = ["status", "--no-pager", "--full", "--lines=40", "--", name];
            // It ends with a failure for one that is stopped.
            Ok(json!({ "text": board.said("systemctl", &args) }))
        }
        // The work of a timer may take long, and goes on by itself.
        "begin" => {
            if ends(name) {
                return Err(Failure::new("gerekli", name));
            }
            allowed(board, "start", name)?;
            let args = ["start", "--no-block", "--", name];
            board.run("systemctl", &args).map(|_| Value::Null)
        }
        "start" | "stop" | "restart" | "enable" | "disable" => {
            let stops = matches!(what, "stop" | "disable");
            let again = what == "restart" && NEVER_AGAIN.contains(&name);
            if (stops && KEPT.contains(&name)) || again {
                return Err(Failure::new("gerekli", name));
            }
            if matches!(what, "start" | "restart" | "enable") && ends(name) {
                return Err(Failure::new("gerekli", name));
            }
            allowed(board, what, name)?;
            // One that never gets ready is not waited for without an end;
            // systemd goes on with it.
            let args = [what, "--", name];
            board
                .run_for(Duration::from_mins(1), "systemctl", &args)
                .map(|_| Value::Null)
        }
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

fn ends(name: &str) -> bool {
    ENDS.iter().any(|e| name.starts_with(e))
}

/// What the unit itself says: its real name, what its end does, and what
/// goes or comes with it.
fn allowed(board: &impl Board, what: &str, name: &str) -> Result<(), Failure> {
    let fields = "--property=Id,SuccessAction,Conflicts,RequiredBy,BoundBy,RequisiteOf,ConsistsOf";
    let said = board.run("systemctl", &["show", fields, "--", name])?;
    let value = |key: &str| {
        let found = said
            .lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('='));
        found.unwrap_or_default()
    };
    let kept = |key: &str| value(key).split_whitespace().any(|n| KEPT.contains(&n));
    let with_it = ["RequiredBy", "BoundBy", "RequisiteOf", "ConsistsOf"];
    let no = match what {
        // Another name of one that is kept, or one that it cannot be without.
        "stop" | "disable" => kept("Id") || with_it.iter().any(|k| kept(k)),
        _ => {
            let end = value("SuccessAction");
            let again = what == "restart" && NEVER_AGAIN.contains(&value("Id"));
            !matches!(end, "" | "none") || ends(value("Id")) || kept("Conflicts") || again
        }
    };
    if no {
        return Err(Failure::new("gerekli", name));
    }
    Ok(())
}

/// The unit a request names, of the kind that `ending` tells.
pub fn unit<'a>(with: &'a Value, ending: &str) -> Result<&'a str, Failure> {
    let part = |b: u8| b.is_ascii_alphanumeric() || b"@._-:\\".contains(&b);
    with["name"]
        .as_str()
        .filter(|n| !n.is_empty() && n.ends_with(ending))
        .filter(|n| !n.starts_with(['-', '.']) && n.bytes().all(part))
        .ok_or_else(|| Failure::wrong("name"))
}

#[derive(Default)]
struct Service {
    about: String,
    active: String,
    sub: String,
    start: String,
}

/// What `systemctl` lists, as JSON.
pub fn lines(board: &impl Board, args: &[&str]) -> Result<Vec<Value>, Failure> {
    let args = [args, &["--no-pager", "--output=json"]].concat();
    let said = board.run("systemctl", &args)?;
    serde_json::from_str(&said).map_err(|e| Failure::new("program", e.to_string()))
}

/// Every unit of this kind that has a file, and whether it starts by itself.
/// `list-unit-files` looks at the files of all kinds first, a quarter of a
/// second long; asked by name, only these are looked at.
pub fn files(board: &impl Board, kind: &str) -> Result<BTreeMap<String, String>, Failure> {
    // A pattern such as `getty@.service` is no unit itself.
    let pattern = format!("@.{kind}");
    let dirs = board.run("systemctl", &["show", "--property=UnitPath", "--value"])?;
    let mut names = BTreeSet::new();
    for dir in dirs.split_whitespace() {
        // Some of them are not there.
        for file in fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let is = name.rsplit_once('.').is_some_and(|(_, end)| end == kind);
            if is && !name.ends_with(&pattern) {
                names.insert(name);
            }
        }
    }
    // Without that word it tells of services with a script in `/etc/init.d`
    // first, out of their order.
    let mut args = vec!["SYSTEMCTL_SKIP_SYSV=1", "systemctl", "is-enabled", "--"];
    args.extend(names.iter().map(String::as_str));
    // It ends with a failure when one of them is off.
    let said = if names.is_empty() {
        String::new()
    } else {
        board.said("env", &args)
    };
    // One word for each, in this order; it says nothing of one it cannot read.
    if said.lines().count() == names.len() && !names.is_empty() {
        let states = said.lines().map(|s| s.trim().to_owned());
        return Ok(names.into_iter().zip(states).collect());
    }
    let all = lines(board, &["list-unit-files", &format!("--type={kind}")])?;
    let all = all.iter().filter_map(|one| {
        let name = one["unit_file"].as_str().filter(|n| !n.ends_with(&pattern));
        Some((name?.to_owned(), one["state"].as_str()?.to_owned()))
    });
    Ok(all.collect())
}

fn list(board: &impl Board) -> Answer {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let mut all = BTreeMap::<String, Service>::new();
    for (name, start) in files(board, "service")? {
        all.entry(name).or_default().start = start;
    }
    for one in lines(board, &["list-units", "--type=service", "--all"])? {
        // Only named by another, and not there.
        if one["load"] == "not-found" {
            continue;
        }
        let of = all.entry(text(&one["unit"])).or_default();
        of.about = text(&one["description"]);
        of.active = text(&one["active"]);
        of.sub = text(&one["sub"]);
    }
    let rows = all
        .into_iter()
        .filter(|(name, s)| s.start != "alias" && !ends(name));
    let rows = rows.map(|(name, s)| {
        json!({
            "kept": KEPT.contains(&name.as_str()),
            "name": name,
            "about": s.about,
            "active": if s.active.is_empty() { "inactive" } else { &s.active },
            "sub": s.sub,
            "start": s.start,
        })
    });
    Ok(rows.collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    #[test]
    fn both_lists_become_one() {
        let files = r#"[{"unit_file":"cron.service","state":"enabled"},
            {"unit_file":"getty@.service","state":"enabled"},
            {"unit_file":"cups.service","state":"disabled"},
            {"unit_file":"sshd.service","state":"alias"}]"#;
        let units = r#"[
            {"unit":"cron.service","load":"loaded","active":"active","sub":"running","description":"Cron"},
            {"unit":"getty@tty1.service","load":"loaded","active":"active","sub":"running","description":"Getty"},
            {"unit":"gone.service","load":"not-found","active":"inactive","sub":"dead","description":"gone"}]"#;
        let board = Fake::default()
            .on("list-unit-files", &[files])
            .on("list-units", &[units]);
        let all = answer(&board, "list", &Value::Null).unwrap();
        let names: Vec<_> = all.as_array().unwrap().iter().map(|s| &s["name"]).collect();
        assert_eq!(
            names,
            ["cron.service", "cups.service", "getty@tty1.service"]
        );
        assert_eq!(
            (&all[0]["active"], &all[0]["start"]),
            (&json!("active"), &json!("enabled"))
        );
        assert_eq!(all[1]["active"], "inactive");
    }

    #[test]
    fn units_are_asked_by_the_names_of_their_files() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["b.timer", "a.timer", "c@.timer", "a.service", "atimer"] {
            fs::write(dir.path().join(name), "").unwrap();
        }
        let dirs = format!("/yok {}", dir.path().display());
        let old = r#"[{"unit_file":"a.timer","state":"static"}]"#;
        let of = |said: &str| {
            let board = Fake::default()
                .on("UnitPath", &[dirs.as_str()])
                .on(
                    "SYSTEMCTL_SKIP_SYSV=1 systemctl is-enabled -- a.timer b.timer",
                    &[said],
                )
                .on("list-unit-files --type=timer", &[old]);
            let all = files(&board, "timer").unwrap();
            let all: Vec<String> = all.iter().map(|(n, s)| format!("{n} {s}")).collect();
            (all.join(", "), board.called("list-unit-files"))
        };
        // `said`: also when one that is off makes it a failure.
        let right = "a.timer enabled, b.timer disabled".to_owned();
        assert_eq!(of("!enabled\ndisabled"), (right, 0));
        // One is missing, and nobody knows which: the slow way.
        assert_eq!(of("enabled"), ("a.timer static".to_owned(), 1));
    }

    #[test]
    fn what_the_board_needs_is_not_stopped() {
        let board = Fake::default();
        let ask = |what, name| answer(&board, what, &json!({ "name": name }));
        for name in KEPT {
            assert_eq!(ask("stop", name).unwrap_err().code, "gerekli");
            assert_eq!(ask("disable", name).unwrap_err().code, "gerekli");
        }
        assert_eq!(ask("restart", "dbus.service").unwrap_err().code, "gerekli");
        assert_eq!(board.called("systemctl"), 0);
        assert_eq!(ask("restart", "ssh.service"), Ok(Value::Null));
        assert_eq!(ask("stop", "cups.service"), Ok(Value::Null));
        assert_eq!(board.called("systemctl stop -- cups.service"), 1);
    }

    #[test]
    fn nothing_here_switches_the_board_off() {
        let off = "Id=systemd-poweroff.service\nSuccessAction=poweroff-force\nConflicts=";
        for (name, said) in [
            ("systemd-poweroff.service", ""),
            ("tahtapilot-kapanma.service", ""),
            ("systemd-suspend.service", ""),
            ("rescue.service", ""),
            // Under another name, or one that was not thought of.
            ("kapat.service", off),
            ("other.service", "Id=other.service\nSuccessAction=reboot"),
            (
                "other.service",
                "Id=other.service\nConflicts=x.service NetworkManager.service",
            ),
        ] {
            let board = Fake::default().on("systemctl show", &[said]);
            let start = answer(&board, "start", &json!({ "name": name }));
            assert_eq!(start.unwrap_err().code, "gerekli", "{name}");
            assert_eq!(board.called("systemctl start"), 0);
        }
        let alias = Fake::default().on("systemctl show", &["Id=ssh.service"]);
        let stop = answer(&alias, "stop", &json!({"name": "sshd.service"}));
        assert_eq!(stop.unwrap_err().code, "gerekli");
        let needed = "Id=a.service\nRequiredBy=b.service dbus.service";
        let board = Fake::default().on("systemctl show", &[needed]);
        let stop = answer(&board, "stop", &json!({"name": "a.service"}));
        assert_eq!(stop.unwrap_err().code, "gerekli");
        assert!(answer(&board, "start", &json!({"name": "a.service"})).is_ok());
    }

    #[test]
    fn only_a_service_has_a_name_here() {
        let board = Fake::default();
        let ask = |what, name| answer(&board, what, &json!({ "name": name }));
        for name in [
            "",
            "x",
            "-f.service",
            "a b.service",
            "reboot.target",
            "../x.service",
        ] {
            assert_eq!(ask("stop", name).unwrap_err().code, "istek", "{name}");
        }
        assert_eq!(ask("mask", "a.service").unwrap_err().code, "bilinmiyor");
        assert_eq!(board.called(""), 0);
    }
}
