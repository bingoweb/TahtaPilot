//! What happened at the board, told from its journal: who logged in, what was
//! plugged in, when the network went, what failed, and what was changed from
//! the dashboard. Each such change leaves its mark there itself (ADR 0036).

use std::{collections::HashMap, os::unix::net::UnixDatagram, time::Duration};

use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure},
    health,
    health::of_an_account,
    logs::{RUN, TOO_LONG},
};

const JOURNAL: &str = "/run/systemd/journal/socket";
const OURS: &str = "tahtapilot-yonetim";
/// As much as a page of one day shows.
const ROWS: usize = 500;
/// Seconds: the longest time that is asked for at once.
const LONGEST: u64 = 8 * 86_400;
/// Microseconds after the start in which what is plugged in is only found.
const SETTLING: u64 = 60_000_000;
/// Seconds within which the same again is one row with a number.
const SAME: u64 = 600;

const WANTED: &str = "--grep=session\\): session (opened|closed) for user|NetworkManager state is now|\
    : Product: |USB disconnect|: Failed with result|out of memory: killed process|\
    ^Power key pressed short|^did ";

/// What only looks. Everything else leaves a mark: one forgotten here costs a
/// line too many, never one too few.
const LOOKS: [&str; 20] = [
    "get", "list", "read", "find", "size", "places", "text", "rights", "show", "plan", "file",
    "updates", "history", "store", "scan", "check", "usage", "small", "seen", "ready",
];
/// Changes whose words also look elsewhere; the second takes away what is told
/// of an installation that is over, and leaves no mark.
const CHANGES: [&str; 2] = ["screen.text", SEEN];
const SEEN: &str = "packages.seen";

/// Whether a request changes something: it is then finished when the
/// connection drops, and the status is told anew after it.
pub fn changes(what: &str) -> bool {
    let act = what.split_once('.').map_or(what, |(_, act)| act);
    // `login.now` ends a session; the scene's only looks.
    let looks = LOOKS.contains(&act) || what == "scene.now";
    !looks || CHANGES.contains(&what)
}

/// Writes down that the dashboard changed something: its name, never what
/// came with it, for that may be a password.
pub fn mark(asked: &Value, said: &Value) {
    if let Some(entry) = entry(asked, said)
        && let Ok(socket) = UnixDatagram::unbound()
        // A journal that hangs holds up no answer.
        && socket.set_nonblocking(true).is_ok()
    {
        // Without a journal the change itself still counts.
        let _ = socket.send_to(entry.as_bytes(), JOURNAL);
    }
}

fn entry(asked: &Value, said: &Value) -> Option<String> {
    let what = asked["do"].as_str()?;
    // It is written as it came: nothing in it may begin a field of its own.
    let word = |b: u8| b.is_ascii_lowercase() || matches!(b, b'.' | b'-');
    if !what.bytes().all(word) {
        return None;
    }
    // What is done to many things tells those that failed in its answer.
    let part = &said["ok"]["failed"][0]["error"];
    let ended = said["error"].as_str().or(part.as_str()).unwrap_or("tamam");
    if !what.contains('.') || !changes(what) || what == SEEN || ended == "bilinmiyor" {
        return None;
    }
    Some(format!(
        "PRIORITY=6\nSYSLOG_IDENTIFIER={OURS}\nMESSAGE=did {what} {ended}\n"
    ))
}

/// `with`: `from` and `to` in seconds.
pub fn answer(board: &impl Board, what: &str, with: &Value) -> Answer {
    if what != "get" {
        return Err(Failure::new("bilinmiyor", what));
    }
    let time = |key: &str| with[key].as_u64().ok_or_else(|| Failure::wrong(key));
    let (from, to) = (time("from")?, time("to")?);
    if to <= from || to - from > LONGEST {
        return Err(Failure::wrong("to"));
    }
    let (since, until) = (format!("--since=@{from}"), format!("--until=@{to}"));
    let fields = "--output-fields=MESSAGE,SYSLOG_IDENTIFIER,_PID,_UID,_TRANSPORT,_BOOT_ID";
    let mut args = vec!["-c", RUN, "sh", "--quiet", "--no-pager", "--output=json"];
    args.extend([fields, &since, &until, "--case-sensitive=no", WANTED]);
    for who in [
        "systemd",
        "systemd-logind",
        "kernel",
        "lightdm",
        "NetworkManager",
        OURS,
    ] {
        args.extend(["-t", who]);
    }
    let said = match board.run_for(Duration::from_secs(30), "sh", &args) {
        Ok(said) => said,
        // Nothing that matches is a failure for it, without a word.
        Err(e) if e.detail.is_empty() => String::new(),
        Err(e) => return Err(e),
    };
    if said.lines().next_back() == Some(TOO_LONG) {
        return Err(Failure::new("uzun-surdu", ""));
    }
    let mut rows = rows(said.lines().filter_map(|l| serde_json::from_str(l).ok()));
    let mut on = health::boots(board, usize::MAX);
    on.retain(|b| {
        let at = |key: &str| b[key].as_u64().unwrap_or_default();
        at("from") < to && at("to") >= from
    });
    let more = rows.len() > ROWS;
    rows.reverse();
    rows.truncate(ROWS);
    Ok(json!({ "rows": rows, "on": on, "more": more }))
}

#[derive(Default)]
struct Seen {
    boot: String,
    /// By the place they are plugged into.
    plugged: HashMap<String, String>,
    /// Whether the network was there, once it is known.
    up: Option<bool>,
    /// Its end was told, so its return is too.
    told: bool,
}

/// The oldest first, as they come.
fn rows(lines: impl Iterator<Item = Value>) -> Vec<Value> {
    let mut seen = Seen::default();
    let mut rows: Vec<Value> = Vec::new();
    for line in lines {
        let boot = line["_BOOT_ID"].as_str().unwrap_or_default();
        if boot != seen.boot {
            seen = Seen {
                boot: boot.to_owned(),
                ..Seen::default()
            };
        }
        let time = |key: &str| line[key].as_str().and_then(|t| t.parse::<u64>().ok());
        let Some(at) = time("__REALTIME_TIMESTAMP").map(|t| t / 1_000_000) else {
            continue;
        };
        let settling = time("__MONOTONIC_TIMESTAMP").is_some_and(|t| t < SETTLING);
        let Some(mut row) = row(&line, &mut seen, settling) else {
            continue;
        };
        // Its return belongs to the row that told its end.
        if row["kind"] == "online" {
            if let Some(gone) = rows.iter_mut().rev().find(|r| r["kind"] == "offline") {
                gone["until"] = json!(at);
            }
            continue;
        }
        let counts = ["failed", "killed", "button", "remote"];
        let same = |r: &&mut Value| {
            ["kind", "name", "ended"].iter().all(|k| r[k] == row[k])
                && at.saturating_sub(r["at"].as_u64().unwrap_or_default()) < SAME
        };
        if counts.iter().any(|k| row["kind"] == *k)
            && let Some(last) = rows.iter_mut().rev().find(same)
        {
            last["count"] = json!(last["count"].as_u64().unwrap_or(1) + 1);
            continue;
        }
        row["at"] = json!(at);
        rows.push(row);
    }
    rows
}

fn row(line: &Value, seen: &mut Seen, settling: bool) -> Option<Value> {
    let said = line["MESSAGE"].as_str()?;
    let who = line["SYSLOG_IDENTIFIER"].as_str()?;
    // Anybody can write under any name; these two the journal adds itself.
    let true_one = if who == "kernel" {
        line["_TRANSPORT"] == "kernel"
    } else {
        line["_UID"] == "0"
    };
    if !true_one {
        return None;
    }
    match who {
        "lightdm" => login(said),
        "NetworkManager" => network(said, seen, settling),
        "kernel" => kernel(said, seen, settling),
        // Those of an account's own are no failure of the board.
        "systemd" if line["_PID"] == "1" => {
            let (unit, result) = said.split_once(": Failed with result")?;
            let row = json!({ "kind": "failed", "name": unit });
            let ended = of_an_account(unit) && result.contains("'signal'");
            (!ended).then_some(row)
        }
        "systemd-logind" => {
            let pressed = said.starts_with("Power key");
            pressed.then(|| json!({ "kind": "button" }))
        }
        OURS => {
            let (name, ended) = said.strip_prefix("did ")?.split_once(' ')?;
            Some(json!({ "kind": "remote", "name": name, "ended": ended }))
        }
        _ => None,
    }
}

fn login(said: &str) -> Option<Value> {
    let (who, rest) = said.split_once(":session): session ")?;
    // The login screen has a session of its own.
    if who.ends_with("-greeter") {
        return None;
    }
    let (verb, user) = rest.split_once(" for user ")?;
    let user = user.split(['(', ' ']).next()?;
    let kind = if verb == "opened" { "login" } else { "logout" };
    Some(json!({ "kind": kind, "name": user }))
}

fn network(said: &str, seen: &mut Seen, settling: bool) -> Option<Value> {
    match said.rsplit(' ').next()? {
        "CONNECTING" if settling => {
            seen.up.get_or_insert(false);
            None
        }
        "CONNECTING" | "DISCONNECTING" => None,
        "CONNECTED_SITE" | "CONNECTED_GLOBAL" => {
            seen.up = Some(true);
            let told = std::mem::take(&mut seen.told);
            told.then(|| json!({ "kind": "online" }))
        }
        _ => {
            // At the start it is not there yet; later it was.
            let was = seen.up.replace(false).unwrap_or(!settling);
            seen.told |= was;
            was.then(|| json!({ "kind": "offline" }))
        }
    }
}

fn kernel(said: &str, seen: &mut Seen, settling: bool) -> Option<Value> {
    if let Some((_, killed)) = said.split_once("illed process ") {
        let name = killed.split_once('(')?.1.split(')').next()?;
        return Some(json!({ "kind": "killed", "name": name }));
    }
    let (place, rest) = said.strip_prefix("usb ")?.split_once(": ")?;
    let hub = |name: &str| name.to_lowercase().contains("hub");
    if let Some(name) = rest.strip_prefix("Product: ") {
        let name = name.trim();
        seen.plugged.insert(place.to_owned(), name.to_owned());
        let shown = !settling && !hub(name);
        return shown.then(|| json!({ "kind": "plugged", "name": name }));
    }
    if settling || !rest.starts_with("USB disconnect") {
        return None;
    }
    let name = seen.plugged.remove(place);
    let shown = !name.as_deref().is_some_and(hub);
    shown.then(|| json!({ "kind": "unplugged", "name": name }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    fn line(at: u64, who: &str, said: &str) -> Value {
        let time = (at * 1_000_000).to_string();
        json!({
            "__REALTIME_TIMESTAMP": time, "__MONOTONIC_TIMESTAMP": time,
            "SYSLOG_IDENTIFIER": who, "MESSAGE": said, "_PID": "1", "_BOOT_ID": "a",
            "_UID": "0", "_TRANSPORT": if who == "kernel" { "kernel" } else { "syslog" },
        })
    }

    fn told(who: &str, lines: &[(u64, &str)]) -> Value {
        json!(rows(lines.iter().map(|(at, said)| line(*at, who, said))))
    }

    #[test]
    fn who_logged_in_but_not_the_login_screen() {
        let pam = "pam_unix(lightdm-autologin:session): session opened for user ogretmen(uid=1001) by (uid=0)";
        let said = [
            (
                100,
                "pam_unix(lightdm-greeter:session): session opened for user lightdm(uid=108) by (uid=0)",
            ),
            (101, pam),
            (
                102,
                "pam_unix(lightdm:session): session closed for user ogretmen",
            ),
        ];
        let rows = json!([
            { "at": 101, "kind": "login", "name": "ogretmen" },
            { "at": 102, "kind": "logout", "name": "ogretmen" },
        ]);
        assert_eq!(told("lightdm", &said), rows);
    }

    #[test]
    fn what_was_there_at_the_start_is_only_remembered() {
        let said = [
            (5, "usb 3-7.4: Product: USB Receiver"),
            (90, "usb 3-1: Product: USB2.0 Hub  "),
            (91, "usb 3-2: Product: DataTraveler 3.0"),
            (95, "usb 3-7.4: USB disconnect, device number 5"),
            (96, "usb 3-1: USB disconnect, device number 6"),
            (97, "usb 4-9: USB disconnect, device number 7"),
        ];
        let rows = json!([
            { "at": 91, "kind": "plugged", "name": "DataTraveler 3.0" },
            { "at": 95, "kind": "unplugged", "name": "USB Receiver" },
            { "at": 97, "kind": "unplugged", "name": null },
        ]);
        assert_eq!(told("kernel", &said), rows);
    }

    #[test]
    fn the_network_goes_and_comes_once() {
        let went = "manager: NetworkManager state is now CONNECTED_LOCAL";
        let came = "manager: NetworkManager state is now CONNECTED_SITE";
        let said = [
            (10, "manager: NetworkManager state is now CONNECTING"),
            (11, went),
            (12, came),
            (150, went),
            (151, "manager: NetworkManager state is now CONNECTING"),
            (152, "manager: NetworkManager state is now DISCONNECTED"),
            (160, "manager: NetworkManager state is now CONNECTED_GLOBAL"),
            (161, came),
        ];
        let rows = json!([{ "at": 150, "kind": "offline", "until": 160 }]);
        assert_eq!(told("NetworkManager", &said), rows);
        // Never there: it did not go.
        let never = [
            (10, "manager: NetworkManager state is now CONNECTING"),
            (70, went),
        ];
        assert_eq!(told("NetworkManager", &never), json!([]));
        // The board has been on since the day before.
        let rows = json!([{ "at": 900, "kind": "offline", "until": 950 }]);
        assert_eq!(told("NetworkManager", &[(900, went), (950, came)]), rows);
    }

    #[test]
    fn the_same_again_is_counted() {
        let cups = "cups.service: Failed with result 'timeout'.";
        let ahenk = "ahenk.service: Failed with result 'exit-code'.";
        let said = [(100, ahenk), (110, cups), (111, ahenk), (900, cups)];
        let rows_of = json!([
            { "at": 100, "kind": "failed", "name": "ahenk.service", "count": 2 },
            { "at": 110, "kind": "failed", "name": "cups.service" },
            { "at": 900, "kind": "failed", "name": "cups.service" },
        ]);
        assert_eq!(told("systemd", &said), rows_of);
        // A login that ended is no failure of the board.
        let ended = [(100, "user@1001.service: Failed with result 'signal'.")];
        assert_eq!(told("systemd", &ended), json!([]));
        let broken = [(100, "user@1001.service: Failed with result 'exit-code'.")];
        assert_eq!(told("systemd", &broken)[0]["name"], "user@1001.service");
        let said = [
            (903, "did sound.set tamam"),
            (904, "did sound.set tamam"),
            (905, "did sound.set yok"),
        ];
        let remote = json!([
            { "at": 903, "kind": "remote", "name": "sound.set", "ended": "tamam", "count": 2 },
            { "at": 905, "kind": "remote", "name": "sound.set", "ended": "yok" },
        ]);
        assert_eq!(told(OURS, &said), remote);
        // An account's own service is nobody's failure.
        let mut own = line(1, "systemd", cups);
        own["_PID"] = json!("85464");
        assert_eq!(json!(rows([own].into_iter())), json!([]));
    }

    #[test]
    fn nobody_writes_in_anothers_name() {
        for (who, said) in [
            (OURS, "did users.delete tamam"),
            ("kernel", "usb 3-2: Product: Bellek"),
            ("systemd-logind", "Power key pressed short."),
        ] {
            let mut forged = line(90, who, said);
            assert_eq!(rows([forged.clone()].into_iter()).len(), 1, "{who}");
            forged["_UID"] = json!("1001");
            forged["_TRANSPORT"] = json!("syslog");
            assert_eq!(json!(rows([forged].into_iter())), json!([]), "{who}");
        }
    }

    #[test]
    fn a_full_memory_and_the_button() {
        let said = [(
            9,
            "Out of memory: Killed process 12 (chrome) total-vm:1kB, anon-rss:1kB",
        )];
        let rows = json!([{ "at": 9, "kind": "killed", "name": "chrome" }]);
        assert_eq!(told("kernel", &said), rows);
        let said = [(9, "Power key pressed short.")];
        let rows = json!([{ "at": 9, "kind": "button" }]);
        assert_eq!(told("systemd-logind", &said), rows);
    }

    #[test]
    fn a_day_is_told_newest_first() {
        let said = [
            line(200, OURS, "did files.trash tamam"),
            line(300, OURS, "did web.set tamam"),
        ];
        let said = said.map(|l| l.to_string()).join("\n");
        let boots = r#"[{"index":-1,"boot_id":"a","first_entry":1000000,"last_entry":90000000},
            {"index":0,"boot_id":"b","first_entry":150000000,"last_entry":400000000}]"#;
        let board = Fake::default()
            .on("sh -c", &[&said])
            .on("--list-boots", &[boots]);
        let day = answer(&board, "get", &json!({ "from": 100, "to": 1000 })).unwrap();
        assert_eq!(day["rows"][0]["name"], "web.set");
        let on = json!([{ "from": 150, "to": 400, "now": true, "end": null }]);
        assert_eq!(day["on"], on);
        assert_eq!(board.called("--since=@100 --until=@1000"), 1);
        for (from, to) in [(5, 5), (0, LONGEST + 1)] {
            let wrong = answer(&board, "get", &json!({ "from": from, "to": to }));
            assert_eq!(wrong.unwrap_err().code, "istek");
        }
        let ask = |said: &str| {
            let board = Fake::default().on("sh -c", &[said]);
            answer(&board, "get", &json!({ "from": 1, "to": 2 }))
        };
        assert_eq!(ask("!").unwrap()["rows"], json!([]));
        assert_eq!(ask("{}\nuzun").unwrap_err().code, "uzun-surdu");
    }

    #[test]
    fn a_change_is_marked_without_what_came_with_it() {
        let asked = json!({ "id": 1, "do": "users.password", "with": { "password": "gizli" } });
        let done = entry(&asked, &json!({ "id": 1, "ok": null })).unwrap();
        assert!(done.ends_with("MESSAGE=did users.password tamam\n"));
        assert!(!done.contains("gizli"));
        let failed = entry(&asked, &json!({ "error": "parola" })).unwrap();
        assert!(failed.ends_with("did users.password parola\n"));
        for looks in ["web.get", "scene.now", "files.list", "status"] {
            assert_eq!(entry(&json!({ "do": looks }), &json!({})), None, "{looks}");
        }
        for changes in ["login.now", "screen.text"] {
            assert!(entry(&json!({ "do": changes }), &json!({})).is_some());
        }
        let copy = json!({ "do": "files.copy" });
        let part = json!({ "ok": { "done": 1, "failed": [{ "name": "gizli", "error": "dolu" }] } });
        assert!(
            entry(&copy, &part)
                .unwrap()
                .ends_with("did files.copy dolu\n")
        );
        let more = json!({ "do": "sound.x\nMESSAGE=did users.delete tamam" });
        assert_eq!(entry(&more, &json!({ "error": "istek" })), None);
        // A name the board does not know could hold anything.
        let odd = json!({ "do": "a.b\nMESSAGE=x" });
        assert_eq!(entry(&odd, &json!({ "error": "bilinmiyor" })), None);
    }
}
