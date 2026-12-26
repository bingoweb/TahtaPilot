//! The board's services: what each does, and starting and stopping them.

use std::{collections::BTreeMap, time::Duration};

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
    let name = name(with)?;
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

fn name(with: &Value) -> Result<&str, Failure> {
    let part = |b: u8| b.is_ascii_alphanumeric() || b"@._-:\\".contains(&b);
    with["name"]
        .as_str()
        .filter(|n| n.ends_with(".service") && !n.starts_with(['-', '.']) && n.bytes().all(part))
        .ok_or_else(|| Failure::wrong("name"))
}

#[derive(Default)]
struct Service {
    about: String,
    active: String,
    sub: String,
    start: String,
}

fn list(board: &impl Board) -> Answer {
    let ask = |what: &str| -> Result<Vec<Value>, Failure> {
        let args = [
            what,
            "--type=service",
            "--all",
            "--no-pager",
            "--output=json",
        ];
        let said = board.run("systemctl", &args)?;
        serde_json::from_str(&said).map_err(|e| Failure::new("program", e.to_string()))
    };
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let mut all = BTreeMap::<String, Service>::new();
    for one in ask("list-unit-files")? {
        let name = text(&one["unit_file"]);
        // A pattern such as `getty@.service` is no service itself.
        if !name.ends_with("@.service") {
            all.entry(name).or_default().start = text(&one["state"]);
        }
    }
    for one in ask("list-units")? {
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
