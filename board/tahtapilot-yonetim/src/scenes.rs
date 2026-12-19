//! Scenes: several things the board does one after another, kept under a name
//! and begun with one press. They are kept on the board and run here, so that
//! a connection that breaks off leaves none half done (ADR 0035).

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure, as_user, desktop, session},
    login::write,
    panel, requests, screen, show, sound,
};

const SCENES: usize = 24;
const STEPS: usize = 20;
const NAME: usize = 40;
/// Seconds a scene may wait at one step.
const WAIT: std::ops::RangeInclusive<u64> = 1..=60;
/// Seconds the programs have to close.
const CLOSE_TRIES: usize = 10;

pub struct Places {
    own: PathBuf,
    /// Held while one runs.
    lock: PathBuf,
    /// Held while the list is changed.
    change: PathBuf,
}

impl Places {
    pub fn real() -> Self {
        Self::at(Path::new("/"))
    }

    fn at(root: &Path) -> Self {
        Self {
            own: root.join("etc/tahtapilot/senaryolar.json"),
            lock: root.join("run/tahtapilot-senaryo.lock"),
            change: root.join("run/tahtapilot-senaryolar.lock"),
        }
    }
}

pub fn answer(board: &impl Board, at: &Places, what: &str, with: &Value) -> Answer {
    match what {
        "get" => Ok(json!(kept(&at.own)?)),
        "set" => {
            let all = read(with)?;
            let change = fs::File::create(&at.change).and_then(|f| f.lock().map(|()| f));
            let _change = change.map_err(|e| Failure::io(&e, at.change.display()))?;
            // `was` is the list the page changed: another may have come since.
            if with["was"] != json!(kept(&at.own)?) {
                return Err(Failure::new("senaryo-degisti", ""));
            }
            let text = format!("{:#}\n", json!(all));
            write(&at.own, (!all.is_empty()).then_some(&text)).map(|()| Value::Null)
        }
        "now" => now(board),
        "run" => {
            let name = with["name"].as_str().unwrap_or_default();
            let all = kept(&at.own)?;
            let scene = all.iter().find(|s| s["name"] == name);
            let scene = scene.ok_or_else(|| Failure::new("yok", name))?;
            let lock = fs::File::create(&at.lock);
            let lock = lock.map_err(|e| Failure::io(&e, at.lock.display()))?;
            lock.try_lock()
                .map_err(|_| Failure::new("senaryo-suruyor", ""))?;
            run(board, scene["steps"].as_array().map_or(&[], Vec::as_slice))
        }
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

/// One that cannot be read is told: the next change would throw it away.
fn kept(file: &Path) -> Result<Vec<Value>, Failure> {
    let text = match fs::read_to_string(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        text => text.map_err(|e| Failure::io(&e, file.display()))?,
    };
    let all: Value =
        serde_json::from_str(&text).map_err(|e| Failure::new("program", e.to_string()))?;
    read(&json!({ "scenes": all }))
}

/// Only what is known, in its own words.
fn read(with: &Value) -> Result<Vec<Value>, Failure> {
    let wrong = || Failure::wrong("scenes");
    let all = with["scenes"].as_array().filter(|a| a.len() <= SCENES);
    let mut names: Vec<String> = Vec::new();
    let one = |scene: &Value| {
        let name = scene["name"].as_str().map_or_default(str::trim);
        if name.is_empty() || name.chars().count() > NAME || name.contains(char::is_control) {
            return Err(Failure::wrong("name"));
        }
        if names.iter().any(|n| n == name) {
            return Err(Failure::new("senaryo-adi", name));
        }
        names.push(name.to_owned());
        let steps = scene["steps"].as_array().filter(|s| s.len() <= STEPS);
        let steps = steps.ok_or_else(wrong)?.iter().map(step);
        let steps = steps.collect::<Result<Vec<Value>, Failure>>()?;
        Ok(json!({ "name": name, "steps": steps }))
    };
    all.ok_or_else(wrong)?.iter().map(one).collect()
}

/// A step as it is kept, without what it does not know.
fn step(of: &Value) -> Result<Value, Failure> {
    let what = of["do"].as_str().unwrap_or_default();
    let text = |key: &str| of[key].as_str().unwrap_or_default();
    let number = |key: &str, range: std::ops::RangeInclusive<u64>| {
        let number = of[key].as_u64().filter(|n| range.contains(n));
        number.ok_or_else(|| Failure::wrong(key))
    };
    Ok(match what {
        "unlock" | "close" | "mute" | "lock" => json!({ "do": what }),
        "volume" => json!({ "do": what, "level": number("level", 0..=100)? }),
        "brightness" => json!({ "do": what, "level": number("level", 5..=100)? }),
        "wait" => json!({ "do": what, "seconds": number("seconds", WAIT)? }),
        "night" => {
            let on = of["on"].as_bool().ok_or_else(|| Failure::wrong("on"))?;
            json!({ "do": what, "on": on })
        }
        "program" => {
            let id = text("id");
            if !id.contains(".desktop") || id.len() > 250 {
                return Err(Failure::wrong("id"));
            }
            json!({ "do": what, "id": id })
        }
        "page" => json!({ "do": what, "address": show::address(text("address"))? }),
        "file" => {
            let path = text("path");
            if !path.starts_with('/') || path.len() > 4000 || path.contains('\0') {
                return Err(Failure::wrong("path"));
            }
            json!({ "do": what, "path": path })
        }
        "message" => {
            let text = show::message(text("text"))?;
            json!({ "do": what, "text": text, "stays": of["stays"] == true })
        }
        _ => return Err(Failure::wrong("do")),
    })
}

/// Every step is tried; one that fails does not keep the others.
fn run(board: &impl Board, steps: &[Value]) -> Answer {
    // With nobody logged in there is nothing to do any of it with.
    session(board)?;
    let mut failed = Vec::new();
    for (n, step) in steps.iter().enumerate() {
        if let Err(e) = act(board, step) {
            failed.push(json!({ "step": n, "error": e.code, "detail": e.detail }));
        }
    }
    Ok(json!({ "done": steps.len() - failed.len(), "failed": failed }))
}

/// Closes the open windows, without this project's own.
const CLOSE: &str = "wins.filter(w => !/tahtapilot/i.test(w.get_wm_class() || '')) \
    .map(w => { w.delete(now); return w.get_stable_sequence(); })";
/// The programs of those that are still there.
const LEFT: &str = "wins.filter(w => IDS.includes(w.get_stable_sequence())) \
    .map(w => { const a = C.WindowTracker.get_default().get_window_app(w); \
    return a ? a.get_name() : w.get_title() || ''; })";
/// One that is open comes to the front instead of opening twice.
const OPEN: &str = "(a => { if (!a) return false; const w = a.get_windows(); \
    if (w.length) imports.ui.main.activateWindow(w[0]); else a.open_new_window(-1); \
    return true; })(all.lookup_app(ID))";
/// The programs that have a window, in the order they were opened.
const RUNNING: &str = "[...new Set(wins.sort((a, b) => a.get_stable_sequence() - b.get_stable_sequence()) \
    .filter(w => !/tahtapilot/i.test(w.get_wm_class() || '')) \
    .map(w => C.WindowTracker.get_default().get_window_app(w)) \
    .filter(a => a).map(a => a.get_id()))]";

fn act(board: &impl Board, step: &Value) -> Answer {
    let pactl = |what: &str, to: &str| {
        let command = ["pactl", what, "@DEFAULT_SINK@", to];
        as_user(board, &session(board)?, &command).map(|_| Value::Null)
    };
    match step["do"].as_str().unwrap_or_default() {
        "close" => close(board),
        "unlock" => requests::answer(board, "power.unlock", &Value::Null),
        "lock" => requests::answer(board, "power.lock", &Value::Null),
        "volume" => {
            pactl("set-sink-volume", &format!("{}%", step["level"]))?;
            pactl("set-sink-mute", "0")
        }
        "mute" => pactl("set-sink-mute", "1"),
        "brightness" => {
            let part = json!({ "part": "brightness", "level": step["level"] });
            panel::set(board, &part)
        }
        "night" => screen::night(board, &session(board)?, step["on"] == true),
        "program" => {
            let ask = OPEN.replace("ID", &step["id"].to_string());
            match desktop(board, &session(board)?, &ask)? {
                Value::Bool(true) => Ok(Value::Null),
                _ => Err(Failure::new("yok", "")),
            }
        }
        what @ ("page" | "message") => show::answer(board, what, step),
        "file" => requests::answer(board, "files.open", step),
        "wait" => {
            let seconds = step["seconds"].as_u64().unwrap_or_default();
            board.sleep(Duration::from_secs(seconds));
            Ok(Value::Null)
        }
        what => Err(Failure::new("bilinmiyor", what)),
    }
}

/// As the cross of each window does: a program that asks about unsaved work
/// keeps its window, and is named.
fn close(board: &impl Board) -> Answer {
    let session = session(board)?;
    let ids = desktop(board, &session, CLOSE)?;
    if ids.as_array().is_none_or(Vec::is_empty) {
        return Ok(Value::Null);
    }
    let ask = LEFT.replace("IDS", &ids.to_string());
    let mut left: Vec<String> = Vec::new();
    for _ in 0..CLOSE_TRIES {
        board.sleep(Duration::from_secs(1));
        let said = desktop(board, &session, &ask)?;
        let names = said.as_array().into_iter().flatten();
        left = names.filter_map(Value::as_str).map(str::to_owned).collect();
        if left.is_empty() {
            return Ok(Value::Null);
        }
    }
    left.sort();
    left.dedup();
    Err(Failure::new("acik-kaldi", left.join(", ")))
}

/// The board as it is, as the steps that bring it back.
fn now(board: &impl Board) -> Answer {
    let session = session(board)?;
    let running = desktop(board, &session, RUNNING)?;
    let mut steps = vec![json!({ "do": "close" })];
    let sound = sound::read(board, &session);
    let mut outputs = sound["outputs"].as_array().into_iter().flatten();
    if let Some(main) = outputs.find(|d| d["main"] == true) {
        steps.push(if main["muted"] == true {
            json!({ "do": "mute" })
        } else {
            // It may be louder than full.
            let level = main["level"].as_u64().unwrap_or_default().min(100);
            json!({ "do": "volume", "level": level })
        });
    }
    if let Some(level) = panel::read(board)["brightness"].as_u64() {
        steps.push(json!({ "do": "brightness", "level": level.max(5) }));
    }
    let programs = running.as_array().into_iter().flatten();
    let programs = programs.map(|id| json!({ "do": "program", "id": id }));
    // A window without a program of its own cannot be opened again.
    steps.extend(programs.filter(|s| step(s).is_ok()));
    steps.truncate(STEPS);
    Ok(json!(steps))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    fn places() -> (tempfile::TempDir, Places) {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("run")).unwrap();
        let at = Places::at(dir.path());
        (dir, at)
    }

    fn one(steps: &Value) -> Value {
        json!({ "was": [], "scenes": [{ "name": " Derse başla ", "steps": steps }] })
    }

    #[test]
    fn scenes_are_kept_and_nothing_stays_without_them() {
        let (_dir, at) = places();
        let board = Fake::default();
        let ask = |what: &str, with: &Value| answer(&board, &at, what, with);
        assert_eq!(ask("get", &Value::Null), Ok(json!([])));
        let steps = json!([
            { "do": "volume", "level": 40, "x": 1 },
            { "do": "message", "text": " Merhaba " },
        ]);
        ask("set", &one(&steps)).unwrap();
        let kept = json!([{ "name": "Derse başla", "steps": [
            { "do": "volume", "level": 40 },
            { "do": "message", "text": "Merhaba", "stays": false },
        ]}]);
        assert_eq!(ask("get", &Value::Null), Ok(kept.clone()));
        // A page that has not seen it does not write over it.
        let late = ask("set", &json!({ "was": [], "scenes": [] }));
        assert_eq!(late.unwrap_err().code, "senaryo-degisti");
        ask("set", &json!({ "was": kept, "scenes": [] })).unwrap();
        assert!(!at.own.exists());
        // Not taken for none.
        write(&at.own, Some("{")).unwrap();
        assert_eq!(ask("get", &Value::Null).unwrap_err().code, "program");
    }

    #[test]
    fn only_known_steps_are_taken() {
        for bad in [
            json!({ "do": "sh", "text": "rm" }),
            json!({ "do": "volume", "level": 101 }),
            json!({ "do": "brightness", "level": 4 }),
            json!({ "do": "night" }),
            json!({ "do": "program", "id": "chrome" }),
            json!({ "do": "page", "address": "file:///etc" }),
            json!({ "do": "file", "path": "etc" }),
            json!({ "do": "message", "text": " " }),
            json!({ "do": "wait", "seconds": 61 }),
            json!("close"),
        ] {
            let said = read(&one(&json!([bad])));
            assert_eq!(said.unwrap_err().code, "istek", "{bad}");
        }
        let close = json!({ "do": "close" });
        assert!(read(&one(&json!(vec![close.clone(); STEPS]))).is_ok());
        assert!(read(&one(&json!(vec![close; STEPS + 1]))).is_err());
        let twice =
            json!({ "scenes": [{ "name": "a", "steps": [] }, { "name": "a ", "steps": [] }] });
        assert_eq!(read(&twice).unwrap_err().code, "senaryo-adi");
    }

    #[test]
    fn one_step_that_fails_does_not_keep_the_others() {
        let (_dir, at) = places();
        let board = Fake::logged_in().on("Eval", &["(true, '\"false\"')"]);
        let steps = json!([
            { "do": "program", "id": "yok.desktop" },
            { "do": "wait", "seconds": 5 },
            { "do": "volume", "level": 30 },
        ]);
        answer(&board, &at, "set", &one(&steps)).unwrap();
        let run = |name: &str| answer(&board, &at, "run", &json!({ "name": name }));
        let failed = json!([{ "step": 0, "error": "yok", "detail": "" }]);
        let said = json!({ "done": 2, "failed": failed });
        assert_eq!(run("Derse başla"), Ok(said));
        assert_eq!(board.called("set-sink-volume @DEFAULT_SINK@ 30%"), 1);
        assert_eq!(board.called("set-sink-mute @DEFAULT_SINK@ 0"), 1);
        assert_eq!(run("Başka").unwrap_err().code, "yok");
        // Two dashboards do not turn the board both ways at once.
        let held = fs::File::create(&at.lock).unwrap();
        held.lock().unwrap();
        assert_eq!(run("Derse başla").unwrap_err().code, "senaryo-suruyor");
    }

    #[test]
    fn every_step_does_its_own_thing() {
        let open = || {
            Fake::default().on("show-seat", &["7"]).on(
                "show-session 7",
                &["Name=ogretmen\nUser=1001\nActive=yes\nClass=user"],
            )
        };
        for (step, call) in [
            (json!({ "do": "mute" }), "set-sink-mute @DEFAULT_SINK@ 1"),
            (json!({ "do": "unlock" }), "loginctl activate 7"),
            (
                json!({ "do": "lock" }),
                "cinnamon-screensaver-command --lock",
            ),
            (
                json!({ "do": "message", "text": "Merhaba" }),
                "Mesaj Merhaba",
            ),
            (
                json!({ "do": "page", "address": "https://a.b" }),
                "https://a.b",
            ),
            (json!({ "do": "program", "id": "a.desktop" }), "a.desktop"),
        ] {
            let board = open().on("Eval", &["(true, '\"true\"')"]);
            assert!(act(&board, &step).is_ok(), "{step}");
            assert_eq!(board.called(call), 1, "{step}");
        }
        // As warm as it was chosen before.
        let night = open().on("head -c 4096", &["[Main]\nstatus = False\ntemp = 4000"]);
        act(&night, &json!({ "do": "night", "on": true })).unwrap();
        assert_eq!(night.called("sh True 4000"), 1);
        let dark = act(&open(), &json!({ "do": "brightness", "level": 50 }));
        assert_eq!(dark.unwrap_err().code, "ekran-yanitsiz");
        let file = act(&open(), &json!({ "do": "file", "path": "/yok/ders.pdf" }));
        assert_eq!(file.unwrap_err().code, "yok");
    }

    #[test]
    fn with_nobody_logged_in_nothing_is_tried() {
        let board = Fake::default();
        let said = run(&board, &[json!({ "do": "mute" })]);
        assert_eq!(said.unwrap_err().code, "oturum");
        assert_eq!(board.called("pactl"), 0);
    }

    #[test]
    fn a_window_that_asks_is_named() {
        let ids = "(true, '\"[4,7]\"')";
        let left = "(true, '\"[%22Writer%22,%22Writer%22]\"')";
        let none = "(true, '\"[]\"')";
        let asks = Fake::logged_in().on("Eval", &[ids, left]);
        let said = close(&asks).unwrap_err();
        assert_eq!((said.code, said.detail.as_str()), ("acik-kaldi", "Writer"));
        let goes = Fake::logged_in().on("Eval", &[ids, left, none]);
        assert_eq!(close(&goes), Ok(Value::Null));
        assert_eq!(goes.called("[4,7].includes"), 2);
        let empty = Fake::logged_in().on("Eval", &[none]);
        assert_eq!(close(&empty), Ok(Value::Null));
        assert_eq!(empty.called("Eval"), 1);
    }

    #[test]
    fn the_board_as_it_is() {
        let sinks = r#"[{"name":"usb","mute":false,"volume":{"l":{"value_percent":"39%"}}}]"#;
        let running = "(true, '\"[%22a.desktop%22,%22window:3%22]\"')";
        let board = Fake::logged_in()
            .on("Eval", &[running])
            .on("get-default-sink", &["usb"])
            .on("list sinks", &[sinks]);
        let steps = json!([
            { "do": "close" },
            { "do": "volume", "level": 39 },
            { "do": "program", "id": "a.desktop" },
        ]);
        assert_eq!(now(&board), Ok(steps));
    }
}
