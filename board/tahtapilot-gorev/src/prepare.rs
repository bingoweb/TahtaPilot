//! The board before the first lesson: the windows of the day before closed,
//! the sound at its level, the chosen programs open. Somebody at the board
//! is never interrupted, and a program that asks about unsaved work keeps its
//! window (owner's decision 2026-12-19).

use std::{collections::BTreeSet, time::Duration};

use serde_json::{Value, json};
use tp_plan::tasks::Prepare;

use crate::Board;

/// Nobody has touched the board for this long.
pub const QUIET: Duration = Duration::from_mins(10);
/// Windows of a session younger than this are today's.
pub const FRESH: Duration = Duration::from_mins(10);
/// A desktop needs a while after the login.
const SETTLED: Duration = Duration::from_secs(40);
const ASK_EVERY: Duration = Duration::from_secs(15);
/// How long programs may take to close.
const CLOSE_TRIES: usize = 10;

pub struct Session {
    pub user: String,
    pub id: String,
    pub age: Duration,
    /// Its X server; every login has one of its own.
    pub display: String,
    /// Its desktop is XFCE, that of Pardus without ETAP (D185).
    pub xfce: bool,
}

/// `wait` is how long a login is waited for; nothing when the owner asked,
/// who is told at once.
pub fn run(board: &impl Board, what: impl Fn() -> Prepare, wait: Option<Duration>) -> Value {
    let asked = wait.is_none();
    let mut waited = Duration::ZERO;
    let session = loop {
        let found = session(board).ok().flatten();
        if found.as_ref().is_some_and(|s| asked || s.age >= SETTLED) {
            break found;
        }
        if wait.is_none_or(|wait| waited >= wait) {
            break None;
        }
        board.sleep(ASK_EVERY);
        waited += ASK_EVERY;
    };
    let Some(session) = session else {
        return json!({ "result": "no-session" });
    };
    let what = what();
    if !asked && !what.on {
        return json!({ "result": "off" });
    }
    if !asked && (phone_in_use(board).unwrap_or(false) || playing(board, &session).unwrap_or(false))
    {
        return json!({ "result": "in-use" });
    }
    match prepare(board, &what, asked, &session) {
        Ok(done) => done,
        Err(e) => json!({ "result": "failed", "errors": [e] }),
    }
}

fn prepare(
    board: &impl Board,
    what: &Prepare,
    asked: bool,
    session: &Session,
) -> Result<Value, String> {
    let fresh = session.age < FRESH;
    if !asked && !fresh && untouched(board, session)? < QUIET {
        return Ok(json!({ "result": "in-use" }));
    }
    let mut errors = Vec::new();
    let (mut closed, mut left) = (0, Vec::new());
    if asked || !fresh {
        let open = close(board, session)?;
        left.clone_from(&open);
        for _ in 0..CLOSE_TRIES {
            if left.is_empty() {
                break;
            }
            board.sleep(Duration::from_secs(1));
            left = windows(board, session)?;
        }
        closed = open.len().saturating_sub(left.len());
    }
    if let Some(volume) = what.volume {
        let level = format!("{volume}%");
        for args in [
            ["set-sink-mute", "@DEFAULT_SINK@", "0"],
            ["set-sink-volume", "@DEFAULT_SINK@", &level],
        ] {
            if let Err(e) = as_user(board, session, &[&["pactl"][..], &args].concat()) {
                errors.push(e);
            }
        }
    }
    let (mut opened, mut missing) = (0, Vec::new());
    if !what.programs.is_empty() {
        (opened, missing) = open(board, session, &what.programs, &mut errors)?;
    }
    let left: BTreeSet<String> = left.into_iter().collect();
    Ok(json!({
        "result": if errors.is_empty() { "done" } else { "failed" },
        "closed": closed,
        "left": left,
        "opened": opened,
        "missing": missing,
        "errors": errors,
    }))
}

/// The same windows as in the panel, without this project's own.
const WINDOWS: &str = "wins.map(name)";
const CLOSE: &str = "wins.map(w => { const n = name(w); w.delete(now); return n; })";
/// A program whose window stayed open is not opened twice. Answers with the
/// ones the board does not have.
const OPEN: &str = "IDS.filter(id => { const a = C.AppSystem.get_default().lookup_app(id); \
    if (a && !a.get_windows().length) a.open_new_window(-1); return !a; })";

/// The programs of the windows it told to close.
fn close(board: &impl Board, session: &Session) -> Result<Vec<String>, String> {
    if !session.xfce {
        return Ok(names(&desktop(board, session, CLOSE)?));
    }
    let open = of_xfce(board, session)?;
    let ids: Value = open.iter().map(|w| w["id"].clone()).collect();
    agent(board, session, &json!({ "do": "close", "ids": ids }))?;
    Ok(programs(&open))
}

fn windows(board: &impl Board, session: &Session) -> Result<Vec<String>, String> {
    if !session.xfce {
        return Ok(names(&desktop(board, session, WINDOWS)?));
    }
    Ok(programs(&of_xfce(board, session)?))
}

/// Answers with how many are open now, and the ones the board does not have.
fn open(
    board: &impl Board,
    session: &Session,
    ids: &[String],
    errors: &mut Vec<String>,
) -> Result<(usize, Vec<String>), String> {
    if !session.xfce {
        let script = OPEN.replace("IDS", &json!(ids).to_string());
        let missing = names(&desktop(board, session, &script)?);
        return Ok((ids.len() - missing.len(), missing));
    }
    let (mut opened, mut missing) = (0, Vec::new());
    for id in ids {
        let ask = json!({ "do": "open", "id": id, "again": "leave" });
        match agent(board, session, &ask) {
            Ok(Value::Bool(true)) => opened += 1,
            Ok(_) => missing.push(id.clone()),
            // The others open all the same.
            Err(e) => errors.push(format!("{id}: {e}")),
        }
    }
    Ok((opened, missing))
}

/// The windows on XFCE, without this project's own.
fn of_xfce(board: &impl Board, session: &Session) -> Result<Vec<Value>, String> {
    let all = agent(board, session, &json!({ "do": "windows" }))?;
    let all = all.as_array().into_iter().flatten();
    Ok(all.filter(|w| w["own"] != true).cloned().collect())
}

fn programs(windows: &[Value]) -> Vec<String> {
    names(&windows.iter().map(|w| w["program"].clone()).collect())
}

/// XFCE has nobody to ask: our own program in the session answers instead.
fn agent(board: &impl Board, session: &Session, with: &Value) -> Result<Value, String> {
    let with = with.to_string();
    let display = format!("DISPLAY={}", session.display);
    let ask = [&display, "/usr/bin/tahtapilot-masaustu", "iste", &with];
    let said = as_user(board, session, &ask)?;
    serde_json::from_str(&said).map_err(|e| e.to_string())
}

/// Asks Cinnamon itself.
fn desktop(board: &impl Board, session: &Session, ask: &str) -> Result<Value, String> {
    let script = format!(
        "(() => {{ const C = imports.gi.Cinnamon, now = global.get_current_time(), \
         name = w => {{ const a = C.WindowTracker.get_default().get_window_app(w); \
         return a ? a.get_name() : w.get_wm_class() || ''; }}, \
         wins = global.get_window_actors().map(a => a.meta_window) \
         .filter(w => !w.is_skip_taskbar() && [0, 3, 4].includes(w.get_window_type()) \
         && !/tahtapilot/i.test(w.get_wm_class() || '')); \
         return encodeURIComponent(JSON.stringify({ask})).replace(/'/g, '%27'); }})()"
    );
    // A JSON string is a GVariant string too.
    let script = json!(script).to_string();
    let out = as_user(
        board,
        session,
        &[
            "timeout",
            "20",
            "gdbus",
            "call",
            "--session",
            "--dest",
            "org.Cinnamon",
            "--object-path",
            "/org/Cinnamon",
            "--method",
            "org.Cinnamon.Eval",
            &script,
        ],
    )?;
    answer(&out).ok_or_else(|| {
        let out: String = out.chars().take(200).collect();
        format!("the desktop said {out}")
    })
}

/// For how long nobody has touched the board.
pub fn untouched(board: &impl Board, session: &Session) -> Result<Duration, String> {
    let ask = "imports.gi.Meta.IdleMonitor.get_core().get_idletime()";
    let idle = if session.xfce {
        agent(board, session, &json!({ "do": "idle" }))?
    } else {
        desktop(board, session, ask)?
    };
    Ok(Duration::from_millis(idle.as_u64().ok_or("no idle time")?))
}

/// Reads `(true, '"%5B%5D"')`.
fn answer(out: &str) -> Option<Value> {
    let text = out
        .strip_prefix("(true, '\"")?
        .strip_suffix("\"')")?
        .as_bytes();
    let mut raw = Vec::with_capacity(text.len());
    let mut at = 0;
    while let Some(&b) = text.get(at) {
        if b == b'%' {
            let hex = std::str::from_utf8(text.get(at + 1..at + 3)?).ok()?;
            raw.push(u8::from_str_radix(hex, 16).ok()?);
            at += 3;
        } else {
            raw.push(b);
            at += 1;
        }
    }
    serde_json::from_slice(&raw).ok()
}

fn names(list: &Value) -> Vec<String> {
    let all = list.as_array().into_iter().flatten();
    all.filter_map(|n| n.as_str().map(str::to_owned)).collect()
}

pub fn as_user(board: &impl Board, session: &Session, command: &[&str]) -> Result<String, String> {
    let run = format!("XDG_RUNTIME_DIR=/run/user/{}", session.id);
    let bus = format!(
        "DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/{}/bus",
        session.id
    );
    // What is theirs may hang: a stopped sound server, for one.
    let args = ["-k", "2", "25", "runuser", "-u", &session.user, "--"];
    board.run(
        "timeout",
        &[&args[..], &["env", &run, &bus], command].concat(),
    )
}

/// Something is heard from the board: a film nobody has to touch.
pub fn playing(board: &impl Board, session: &Session) -> Result<bool, String> {
    let sinks = as_user(board, session, &["pactl", "list", "short", "sinks"])?;
    Ok(sinks.contains("RUNNING"))
}

/// Whoever is logged in at the screen, also while it is locked: then the
/// login screen is the active one. Nobody is `None`; an error means that it
/// is not known.
pub fn session(board: &impl Board) -> Result<Option<Session>, String> {
    let show = |args: &[&str]| board.run("loginctl", args);
    let seat = |what| show(&["show-seat", "seat0", "-p", what, "--value"]);
    let all = format!("{} {}", seat("ActiveSession")?, seat("Sessions")?);
    let mut other = false;
    for id in all.split_whitespace() {
        let about = show(&["show-session", id])?;
        let value = |key: &str| {
            about
                .lines()
                .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
                .unwrap_or_default()
        };
        if value("Class") != "user" || value("Type") != "x11" {
            other |= value("Class") != "greeter";
            continue;
        }
        let since = value("TimestampMonotonic").parse().ok();
        let up = board.run("cat", &["/proc/uptime"])?;
        let up = up.split_whitespace().next().and_then(|up| up.parse().ok());
        let up = up.and_then(|up| Duration::try_from_secs_f64(up).ok());
        let display = Some(value("Display")).filter(|d| !d.is_empty());
        let xfce = match value("Desktop") {
            // The login screen's default is whichever the board has.
            "lightdm-xsession" => {
                let runs = ["-u", value("User"), "-x", "xfce4-session"];
                board.run("pgrep", &runs).is_ok_and(|p| !p.is_empty())
            }
            desktop => desktop.starts_with("xfce"),
        };
        return Ok(Some(Session {
            xfce,
            display: display.unwrap_or(":0").to_owned(),
            user: value("Name").to_owned(),
            id: value("User").to_owned(),
            age: up
                .ok_or("no uptime")?
                .saturating_sub(Duration::from_micros(since.ok_or("no login time")?)),
        }));
    }
    if other {
        return Err("a session of another kind".to_owned());
    }
    Ok(None)
}

/// A phone controls the board: the service's own word, as the updater asks.
pub fn phone_in_use(board: &impl Board) -> Result<bool, String> {
    let status = board.run("cat", &["/run/tahtapilot/status.json"])?;
    let status: Value = serde_json::from_str(&status).map_err(|e| e.to_string())?;
    let now = board.run("date", &["+%s"])?.parse::<i64>();
    let now = now.map_err(|e| e.to_string())?;
    Ok(status["inUse"] == true && now - status["at"].as_i64().unwrap_or(0) <= 120)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::tests::Fake;
    use tp_plan::tasks::Settings;

    const TIME: Option<Duration> = Some(Duration::from_mins(30));
    const IDLE: &str = "get_idletime";
    const ABOUT: &str = "Id=7
User=1000
Name=etapadmin
TimestampMonotonic=60000000
Type=x11
Display=:1
Class=user";

    fn what() -> Prepare {
        Prepare {
            on: true,
            volume: Some(40),
            programs: vec!["a.desktop".to_owned(), "yok.desktop".to_owned()],
            ..Settings::default().prepare
        }
    }

    /// A board on since yesterday.
    pub fn board() -> Fake {
        Fake::default()
            .on("ActiveSession", &["c3"])
            .on("show-seat", &["c3 7"])
            .on("show-session c3", &["Class=greeter\nType=x11"])
            .on("show-session 7", &[ABOUT])
            .on("date +%s", &["1000"])
    }

    pub fn said(value: &Value) -> String {
        let text = value.to_string().replace('%', "%25");
        let text = text.replace('"', "%22").replace('Ç', "%C3%87");
        format!("(true, '\"{text}\"')")
    }

    #[test]
    fn yesterday_is_closed_and_today_opened() {
        let board = board()
            .on("/proc/uptime", &["90000.10 1.0"])
            .on(IDLE, &[&said(&json!(3_600_000))])
            .on("w.delete", &[&said(&json!(["Çizim", "Yazı", "Yazı"]))])
            .on(
                "wins.map(name)",
                &[&said(&json!(["Yazı", "Yazı"])), &said(&json!(["Yazı"]))],
            )
            .on("open_new_window", &[&said(&json!(["yok.desktop"]))]);
        let done = run(&board, what, TIME);
        assert_eq!(done["result"], "done");
        assert_eq!(done["closed"], 2);
        assert_eq!(done["left"], json!(["Yazı"]));
        assert_eq!(done["opened"], 1);
        assert_eq!(done["missing"], json!(["yok.desktop"]));
        assert_eq!(board.called("pactl set-sink-volume @DEFAULT_SINK@ 40%"), 1);
        // Never by force.
        assert_eq!(board.called("kill"), 0);
    }

    /// Pardus without ETAP, on since yesterday.
    pub fn xfce() -> Fake {
        let about = format!("{ABOUT}\nDesktop=xfce");
        Fake::default()
            .on("ActiveSession", &["7"])
            .on("show-session 7", &[&about])
            .on("date +%s", &["1000"])
            .on("/proc/uptime", &["90000.10 1.0"])
            .on(
                r#"DISPLAY=:1 /usr/bin/tahtapilot-masaustu iste {"do":"idle"}"#,
                &["3600000"],
            )
    }

    #[test]
    fn plain_pardus_is_prepared_too() {
        let window =
            |id: u32, program: &str, own: bool| json!({ "id": id, "program": program, "own": own });
        let first = json!([
            window(1, "Eşleştir", true),
            window(4, "Çizim", false),
            window(7, "Yazı", false)
        ]);
        let then = json!([window(1, "Eşleştir", true), window(7, "Yazı", false)]);
        let board = xfce()
            .on(
                r#"iste {"do":"windows"}"#,
                &[&first.to_string(), &then.to_string()],
            )
            .on(r#"iste {"do":"close","ids":[4,7]}"#, &["2"])
            .on(
                r#"iste {"again":"leave","do":"open","id":"a.desktop"}"#,
                &["true"],
            )
            .on(
                r#"iste {"again":"leave","do":"open","id":"yok.desktop"}"#,
                &["false"],
            );
        let done = run(&board, what, TIME);
        assert_eq!(done["result"], "done", "{done}");
        assert_eq!(
            (&done["closed"], &done["left"]),
            (&json!(1), &json!(["Yazı"]))
        );
        assert_eq!(
            (&done["opened"], &done["missing"]),
            (&json!(1), &json!(["yok.desktop"]))
        );
        assert_eq!(board.called("gdbus"), 0);
        let stuck = xfce()
            .on(r#"iste {"do":"windows"}"#, &["[]"])
            .on(r#"iste {"do":"close","ids":[]}"#, &["0"])
            .on(r#""id":"a.desktop""#, &["!gio: exit status: 1"])
            .on(r#""id":"yok.desktop""#, &["true"]);
        let done = run(&stuck, what, TIME);
        assert_eq!(done["result"], "failed");
        assert_eq!((&done["opened"], &done["left"]), (&json!(1), &json!([])));
        assert_eq!(done["errors"].as_array().unwrap().len(), 1);
        let hung = xfce().on(r#"{"do":"windows"}"#, &["!no display"]);
        assert_eq!(run(&hung, what, TIME)["result"], "failed");
    }

    #[test]
    fn somebody_at_the_board_is_left_alone() {
        let busy = board()
            .on("/proc/uptime", &["90000.10 1.0"])
            .on(IDLE, &[&said(&json!(5000))]);
        assert_eq!(run(&busy, what, TIME)["result"], "in-use");
        assert_eq!(busy.called("delete") + busy.called("pactl set"), 0);

        let status = r#"{"at":990,"inUse":true}"#;
        let phone = board()
            .on("/proc/uptime", &["90000.10 1.0"])
            .on("status.json", &[status]);
        assert_eq!(run(&phone, what, TIME)["result"], "in-use");
        assert_eq!(phone.called("delete") + phone.called("pactl set"), 0);

        let film = board()
            .on("/proc/uptime", &["90000.10 1.0"])
            .on("short sinks", &["42 alsa_output.usb PipeWire RUNNING"]);
        assert_eq!(run(&film, what, TIME)["result"], "in-use");
        assert_eq!(film.called("gdbus"), 0);
    }

    #[test]
    fn the_session_on_the_screen_is_meant() {
        // Another teacher's session waits behind it.
        let board = Fake::default()
            .on("ActiveSession", &["9"])
            .on("show-seat", &["7 9"])
            .on("show-session 7", &[ABOUT])
            .on(
                "show-session 9",
                &[&ABOUT.replace("etapadmin", "ogretmen").replace(":1", ":2")],
            )
            .on("/proc/uptime", &["90000.10 1.0"]);
        let shown = session(&board).unwrap().unwrap();
        assert_eq!((&*shown.user, &*shown.display), ("ogretmen", ":2"));
    }

    #[test]
    fn turned_off_while_it_waited() {
        let board = board().on("/proc/uptime", &["90000.10 1.0"]);
        let off = || Prepare {
            on: false,
            ..what()
        };
        assert_eq!(run(&board, off, TIME)["result"], "off");
        assert_eq!(board.called("delete") + board.called("pactl"), 0);
    }

    #[test]
    fn a_board_just_switched_on_keeps_its_windows() {
        // Logged in a minute after the start; the desktop settles first.
        let board = board()
            .on("/proc/uptime", &["70.0 1.0", "85.0 1.0", "101.0 1.0"])
            .on("open_new_window", &[&said(&json!([]))]);
        let done = run(&board, what, TIME);
        assert_eq!((&done["closed"], &done["opened"]), (&json!(0), &json!(2)));
        assert_eq!(board.called("delete") + board.called(IDLE), 0);
        assert_eq!(*board.slept.borrow(), 2 * ASK_EVERY);
    }

    #[test]
    fn nobody_logs_in() {
        let board = Fake::default().on("show-seat", &["c1"]);
        assert_eq!(run(&board, what, TIME)["result"], "no-session");
        assert_eq!(*board.slept.borrow(), TIME.unwrap());
        assert_eq!(run(&board, what, None)["result"], "no-session");
        assert_eq!(*board.slept.borrow(), TIME.unwrap());
    }

    #[test]
    fn a_desktop_that_does_not_answer_is_a_failure() {
        let board = board()
            .on("/proc/uptime", &["90000.10 1.0"])
            .on("gdbus", &["(false, 'x')"]);
        let done = run(&board, what, None);
        assert_eq!(done["result"], "failed");
        assert_eq!(answer("(true, '\"%5\"')"), None);
    }
}
