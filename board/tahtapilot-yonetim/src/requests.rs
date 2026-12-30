//! Reads the requests and gives each to what can answer it.

use std::{
    io::{BufRead as _, Write as _},
    path::Path,
    sync::{
        Arc,
        mpsc::{self, Sender},
    },
    thread,
};

use serde_json::{Value, json};

use crate::{
    advanced, bluetooth,
    board::{Answer, Board, Failure, Real, as_user, desktop, greeters, session},
    check, disks, events, files, health, login, logs, look, net, packages, panel, printers,
    processes, run, scenes, screen, services, show, sound, sources, startup, status, system, term,
    timers, trash, users, wake, wall, web, xfce,
};

/// Until the connection is gone. A change that was begun is finished first;
/// what apt does goes on in a unit of its own.
pub fn serve() {
    let (sender, changes) = mpsc::channel();
    thread::spawn(move || status::tell(&Real, &changes, &say));
    let mut changing = Vec::new();
    let terminals = Arc::new(term::Terminals::default());
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(asked) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        // What is typed stays in its order, and mostly wants no answer.
        let typed = asked["do"].as_str().and_then(|w| w.strip_prefix("term."));
        if let Some(what) = typed {
            let answer = terminals.answer(what, &asked["with"], say);
            if asked["id"].is_u64() {
                say(&answered(&asked, answer));
            }
            continue;
        }
        let tell = sender.clone();
        // One slow answer, a folder's size for one, holds up no other.
        let changes = asked["do"].as_str().is_some_and(events::changes);
        let work = thread::spawn(move || {
            let said = reply(&Real, &asked, &tell);
            events::mark(&asked, &said);
            say(&said);
        });
        if changes {
            changing.retain(|w: &thread::JoinHandle<()>| !w.is_finished());
            changing.push(work);
        }
    }
    for work in changing {
        let _ = work.join();
    }
    screen::end(&Real, &screen::TRIAL);
    run::leave();
}

/// One line; the connection may be gone already.
fn say(value: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{value}").and_then(|()| out.flush());
}

fn reply(board: &impl Board, asked: &Value, changed: &Sender<()>) -> Value {
    let what = asked["do"].as_str().unwrap_or_default();
    let answer = answer(board, what, &asked["with"]);
    // What only looks is asked again and again while its page is open.
    if events::changes(what) {
        let _ = changed.send(());
    }
    answered(asked, answer)
}

fn answered(asked: &Value, answer: Answer) -> Value {
    match answer {
        Ok(value) => json!({ "id": asked["id"], "ok": value }),
        Err(e) => json!({ "id": asked["id"], "error": e.code, "detail": e.detail }),
    }
}

pub fn answer(board: &impl Board, what: &str, with: &Value) -> Answer {
    if let Some((part, what)) = what.split_once('.') {
        match part {
            "files" => return files::answer(board, what, with),
            "trash" => return trash::answer(board, what, with),
            "packages" => return packages::answer(board, what, with),
            "login" => return login::answer(board, &login::Places::real(), what, with),
            "users" => return users::answer(board, &login::Places::real(), what, with),
            "net" if what == "check" => {
                return Ok(check::run(board, &net::Places::real().servers));
            }
            "net" => return net::answer(board, &net::Places::real(), what, with),
            "look" => return look::answer(board, &look::Places::real(), what, with),
            "web" => return web::answer(&web::Places::real(), what, with),
            "advanced" => return advanced::answer(board, &advanced::Places::real(), what, with),
            "wake" => return wake::answer(board, Path::new(health::SYS), what, with),
            "wall" => return wall::answer(board, &wall::Places::real(), what, with),
            "disks" => return disks::answer(board, what, with),
            "health" => return health::answer(board, Path::new(health::SYS), what, with),
            "printers" => return printers::answer(board, Path::new(printers::LOCK), what, with),
            "bluetooth" => return bluetooth::answer(board, what, with),
            "system" => return system::answer(board, &system::Places::real(), what, with),
            "events" => return events::answer(board, what, with),
            "scene" => return scenes::answer(board, &scenes::Places::real(), what, with),
            "startup" => {
                return startup::answer(board, &startup::Places::real(), what, with);
            }
            "proc" => return processes::answer(Path::new(processes::PROC), what, with),
            "services" => return services::answer(board, what, with),
            "sources" => return sources::answer(board, Path::new(sources::APT), what, with),
            "timers" => return timers::answer(board, what, with),
            "show" => return show::answer(board, what, with),
            "sound" => return sound::answer(board, what, with),
            "screen" => return screen::answer(board, &screen::TRIAL, what, with),
            _ => {}
        }
    }
    match what {
        "window.close" => window(board, with, "close", "w => w.delete(now)"),
        "window.kill" => window(board, with, "kill", "w => w.kill()"),
        "programs.list" => packages::programs(board),
        "programs.open" => {
            let id = with["id"].as_str().ok_or_else(|| Failure::wrong("id"))?;
            let session = session(board)?;
            if session.xfce {
                return xfce::open(board, &session, id, None);
            }
            let ask = format!(
                "(a => a ? (a.open_new_window(-1), true) : false)(all.lookup_app({}))",
                json!(id)
            );
            match desktop(board, &session, &ask)? {
                Value::Bool(true) => Ok(Value::Null),
                _ => Err(Failure::new("yok", id)),
            }
        }
        "tasks.get" => {
            let said = board.run(status::TASKS, &["status"])?;
            serde_json::from_str(&said).map_err(|e| Failure::new("program", e.to_string()))
        }
        "tasks.set" => board.feed(status::TASKS, &["set"], &with["settings"].to_string()),
        "tasks.run" => {
            let Some(name @ ("clean" | "prepare")) = with["name"].as_str() else {
                return Err(Failure::wrong("name"));
            };
            let unit = format!("--unit=tahtapilot-gorev-{name}");
            let args = ["-q", "--collect", &unit, status::TASKS, name, "--now"];
            board.run("systemd-run", &args).map(|_| Value::Null)
        }
        "logs.read" => logs::read(board, with),
        "settings.get" => Ok(settings(board)),
        "panel.set" => panel::set(board, with),
        "power.profile" => {
            let name = with["name"].as_str().unwrap_or_default();
            if !profiles(board)["all"]
                .as_array()
                .is_some_and(|all| all.contains(&json!(name)))
            {
                return Err(Failure::wrong("name"));
            }
            board
                .run("powerprofilesctl", &["set", name])
                .map(|_| Value::Null)
        }
        "power.lock" => lock(board),
        "power.unlock" => unlock(board),
        "power.restart" => power(board, "reboot"),
        "power.off" => power(board, "poweroff"),
        "power.sleep" => sleep(board, Path::new(health::SYS)),
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

/// How XFCE's helper calls it, and what Cinnamon does with the window.
fn window(board: &impl Board, with: &Value, how: &str, ask: &str) -> Answer {
    let id = with["id"].as_u64().ok_or_else(|| Failure::wrong("id"))?;
    let session = session(board)?;
    if session.xfce {
        return xfce::ask(board, &session, &json!({ "do": how, "ids": [id] }));
    }
    desktop(board, &session, &format!("win({id}).map({ask}).length"))
}

/// As the desktop's own menu does.
fn lock(board: &impl Board) -> Answer {
    let session = session(board)?;
    if session.xfce {
        return as_user(board, &session, &["xflock4"]).map(|_| Value::Null);
    }
    // ETAP locks with lightdm, by a setting that needs the session's
    // environment.
    let ask = "imports.misc.util.spawnCommandLine('cinnamon-screensaver-command --lock')";
    desktop(board, &session, &format!("({ask}, true)"))
}

/// Never in the middle of an installation.
fn power(board: &impl Board, verb: &str) -> Answer {
    if !packages::all_idle(board) {
        return Err(Failure::new("kurulum", ""));
    }
    board.run("systemctl", &[verb]).map(|_| Value::Null)
}

/// Only where a packet can wake it: asleep it answers nothing else.
fn sleep(board: &impl Board, sys: &Path) -> Answer {
    if !packages::all_idle(board) {
        return Err(Failure::new("kurulum", ""));
    }
    let cards = wake::answer(board, sys, "ready", &Value::Null)?;
    let waking = |c: &Value| c["cable"] == true;
    if !cards.as_array().is_some_and(|all| all.iter().any(waking)) {
        return Err(Failure::new("uyku-kablo", ""));
    }
    board.run(status::TASKS, &["sleep"]).map(|_| Value::Null)
}

/// Everything the settings page shows; what the board cannot say is missing.
fn settings(board: &impl Board) -> Value {
    thread::scope(|all| {
        // The slow one: the screen takes its time over every answer.
        let panel = all.spawn(|| panel::read(board));
        let profile = all.spawn(|| profiles(board));
        let session = session(board).ok();
        let both = session.as_ref().map(|s| {
            thread::scope(|two| {
                let sound = two.spawn(|| sound::read(board, s));
                let screen = screen::read(board, s);
                (sound.join().unwrap_or_default(), screen)
            })
        });
        let (sound, screen) = both.unwrap_or_default();
        json!({
            "sound": sound,
            "screen": screen,
            "panel": panel.join().unwrap_or_default(),
            "profile": profile.join().unwrap_or_default(),
        })
    })
}

/// How hard the processor works: the names, and the one in use.
fn profiles(board: &impl Board) -> Value {
    let Ok(said) = board.run("powerprofilesctl", &["list"]) else {
        return Value::Null;
    };
    let names = said.lines().filter_map(|l| {
        // What is said about one has a value after its colon.
        let name = l.trim().strip_suffix(':')?;
        let used = name.strip_prefix("* ");
        Some((used.is_some(), used.unwrap_or(name)))
    });
    let names: Vec<(bool, &str)> = names.collect();
    json!({
        "now": names.iter().find(|(now, _)| *now).map(|(_, name)| name),
        "all": names.iter().map(|(_, name)| name).collect::<Vec<_>>(),
    })
}

fn unlock(board: &impl Board) -> Answer {
    let session = session(board)?;
    if session.xfce {
        // Its locker covers the desktop until it is told so.
        board.run("loginctl", &["unlock-session", &session.id])?;
    }
    board.run("loginctl", &["activate", &session.id])?;
    board.sleep(std::time::Duration::from_secs(1));
    // The login screen would stay behind, with its own X server.
    for id in greeters(board) {
        board.run("loginctl", &["terminate-session", &id])?;
    }
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;
    use crate::board::tests::Fake;

    fn ask(board: &Fake, what: &str, with: &Value) -> Value {
        let (changed, _changes) = mpsc::channel();
        reply(board, &json!({"id": 3, "do": what, "with": with}), &changed)
    }

    #[test]
    fn every_request_is_answered_with_its_number() {
        let board = Fake::logged_in().on("Eval", &["(true, '\"1\"')"]);
        assert_eq!(
            ask(&board, "window.close", &json!({"id": 7})),
            json!({"id": 3, "ok": 1})
        );
        assert_eq!(ask(&board, "window.close", &json!({}))["error"], "istek");
        assert_eq!(ask(&board, "yok", &Value::Null)["error"], "bilinmiyor");
        assert_eq!(ask(&board, "show.message", &json!({}))["error"], "istek");
        let nobody = Fake::default();
        assert_eq!(ask(&nobody, "power.lock", &Value::Null)["error"], "oturum");
    }

    #[test]
    fn what_is_asked_again_and_again_hurries_no_status() {
        let (tell, told) = mpsc::channel();
        let ask = |what: &str| reply(&Fake::default(), &json!({ "do": what }), &tell);
        for what in [
            "health.get",
            "programs.list",
            "packages.updates",
            "users.get",
        ] {
            ask(what);
            assert!(told.try_recv().is_err(), "{what}");
        }
        ask("health.clear");
        assert!(told.try_recv().is_ok());
    }

    /// What this program answers, and whether it changes something.
    fn listed() -> BTreeMap<String, bool> {
        let list = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../contracts/yonetim-istekler.json"
        );
        let list = std::fs::read(list).unwrap();
        let list: BTreeMap<String, Value> = serde_json::from_slice(&list).unwrap();
        let ours = list.into_iter().filter(|(_, one)| {
            let by = one["by"].as_array().unwrap();
            by.iter().any(|b| b == "pardus")
        });
        ours.map(|(name, one)| (name, one["changes"].as_bool().unwrap()))
            .collect()
    }

    /// The words the `answer` of a file knows, read from its text: a word
    /// that is asked after something else would not say that it is unknown.
    fn words(source: &str) -> Vec<String> {
        let code = source.split("#[cfg(test)]").next().unwrap();
        let (_, body) = code.split_once("pub fn answer(").unwrap();
        let end = ["\n}\n", "\n    }\n\n"]
            .iter()
            .filter_map(|e| body.find(e))
            .min();
        let mut words = Vec::new();
        for line in body[..end.unwrap()].lines().map(str::trim) {
            let arm = line.split_once("=>").map(|(arm, _)| arm);
            let arm = arm.filter(|a| a.starts_with('"')).unwrap_or_default();
            let arm = arm.split(" if ").next().unwrap();
            words.extend(arm.split('"').skip(1).step_by(2).map(str::to_owned));
            let asked = line.split("what == \"").skip(1);
            words.extend(asked.filter_map(|w| Some(w.split_once('"')?.0.to_owned())));
        }
        words
    }

    #[test]
    fn the_list_has_every_request_and_no_other() {
        let parts = [
            ("advanced", include_str!("advanced.rs")),
            ("bluetooth", include_str!("bluetooth.rs")),
            ("disks", include_str!("disks.rs")),
            ("events", "pub fn answer(\nwhat == \"get\"\n}\n"),
            ("files", include_str!("contents.rs")),
            ("files", include_str!("files.rs")),
            ("health", include_str!("health.rs")),
            ("login", include_str!("login.rs")),
            ("look", include_str!("look.rs")),
            ("net", include_str!("net.rs")),
            ("packages", include_str!("packages.rs")),
            ("printers", include_str!("printers.rs")),
            ("proc", include_str!("processes.rs")),
            ("scene", include_str!("scenes.rs")),
            ("screen", include_str!("screen.rs")),
            ("services", include_str!("services.rs")),
            ("show", include_str!("show.rs")),
            ("sound", include_str!("sound.rs")),
            ("sources", include_str!("sources.rs")),
            ("startup", include_str!("startup.rs")),
            ("system", include_str!("system.rs")),
            ("term", include_str!("term.rs")),
            ("timers", include_str!("timers.rs")),
            ("trash", include_str!("trash.rs")),
            ("users", include_str!("users.rs")),
            ("wake", include_str!("wake.rs")),
            ("wall", include_str!("wall.rs")),
            ("web", include_str!("web.rs")),
        ];
        let own = words(include_str!("requests.rs")).into_iter();
        let mut known: BTreeSet<String> = own.filter(|w| w.contains('.')).collect();
        known.insert("net.check".to_owned());
        for (part, source) in parts {
            known.extend(words(source).iter().map(|w| format!("{part}.{w}")));
        }
        assert_eq!(listed().into_keys().collect::<BTreeSet<_>>(), known);
    }

    /// With words that fit nothing, so that nothing is done where it runs.
    #[test]
    fn no_request_of_the_list_is_unknown() {
        let with = json!({ "id": "-", "user": "-", "path": "-", "paths": ["-"], "name": "-" });
        for what in listed().into_keys().filter(|w| !w.starts_with("term.")) {
            for board in [Fake::default(), Fake::logged_in()] {
                assert_ne!(ask(&board, &what, &with)["error"], "bilinmiyor", "{what}");
            }
        }
    }

    #[test]
    fn a_change_is_finished_and_told_and_a_look_is_neither() {
        // What is typed goes another way.
        for (what, changes) in listed().iter().filter(|(w, _)| !w.starts_with("term.")) {
            assert_eq!(events::changes(what), *changes, "{what}");
        }
    }

    #[test]
    fn a_program_the_board_does_not_have_is_said() {
        let board = Fake::logged_in().on("Eval", &["(true, '\"false\"')"]);
        let said = ask(&board, "programs.open", &json!({"id": "a'\".desktop"}));
        assert_eq!(said["error"], "yok");
    }

    #[test]
    fn only_a_board_that_a_packet_can_wake_sleeps() {
        let dir = tempfile::tempdir().unwrap();
        let card = dir.path().join("class/net/enx1");
        std::fs::create_dir_all(card.join("device")).unwrap();
        std::fs::write(card.join("type"), "1").unwrap();
        std::fs::write(card.join("address"), "00:00:5e:00:53:01").unwrap();
        let idle = || {
            Fake::default()
                .on("is-active", &["!inactive\nfailed\ninactive"])
                .on("ethtool", &["Supports Wake-on: g\nWake-on: g"])
        };
        let board = idle();
        let said = sleep(&board, dir.path()).unwrap_err();
        assert_eq!((said.code, board.called("gorev sleep")), ("uyku-kablo", 0));
        std::fs::write(card.join("carrier"), "1").unwrap();
        sleep(&board, dir.path()).unwrap();
        assert_eq!(board.called("gorev sleep"), 1);
    }

    #[test]
    fn the_board_stays_on_while_it_installs() {
        for said in [
            "!activating\ninactive\ninactive",
            "!inactive\nactivating",
            "",
        ] {
            let busy = Fake::default().on("is-active tahtapilot-is", &[said]);
            assert_eq!(ask(&busy, "power.off", &Value::Null)["error"], "kurulum");
            assert_eq!(busy.called("poweroff"), 0);
        }
        let said = "!inactive\nfailed\ninactive";
        let idle = Fake::default().on("is-active tahtapilot-is", &[said]);
        assert_eq!(ask(&idle, "power.restart", &Value::Null)["ok"], Value::Null);
        assert_eq!(idle.called("systemctl reboot"), 1);
    }

    #[test]
    fn the_settings_say_what_the_board_has() {
        let list = "performance:\n    Driver:     intel_pstate\n    Degraded:   no\n\n\
            * balanced:\n    Driver:     intel_pstate\n\n  power-saver:\n    Driver:     x";
        let board = Fake::default().on("powerprofilesctl list", &[list]);
        let all = ask(&board, "settings.get", &Value::Null)["ok"].take();
        let names = json!({"now": "balanced", "all": ["performance", "balanced", "power-saver"]});
        assert_eq!(all["profile"], names);
        assert_eq!((&all["sound"], &all["panel"]), (&Value::Null, &Value::Null));
        let set = |name| ask(&board, "power.profile", &json!({ "name": name }));
        assert_eq!(set("--help")["error"], "istek");
        assert_eq!(set("power-saver")["ok"], Value::Null);
        assert_eq!(board.called("powerprofilesctl set"), 1);
    }

    #[test]
    fn unlocking_takes_the_login_screen_away() {
        let board = Fake::logged_in();
        assert_eq!(ask(&board, "power.unlock", &Value::Null)["ok"], Value::Null);
        assert_eq!(board.called("loginctl activate 7"), 1);
        assert_eq!(board.called("loginctl terminate-session c3"), 1);
        assert_eq!(board.called("unlock-session"), 0);
    }

    #[test]
    fn plain_pardus_is_never_asked_as_cinnamon() {
        let board = xfce::tests::open().on("iste", &["1", "1", "true", "true", "false"]);
        let ok = |what: &str, with: Value| ask(&board, what, &with)["ok"].take();
        assert_eq!(ok("window.close", json!({ "id": 7 })), 1);
        assert_eq!(ok("window.kill", json!({ "id": 7 })), 1);
        assert_eq!(board.called(r#"iste {"do":"kill","ids":[7]}"#), 1);
        assert_eq!(
            ok("programs.open", json!({ "id": "a.desktop" })),
            Value::Null
        );
        let page = json!({ "address": "https://a.b" });
        assert_eq!(ok("show.page", page), Value::Null);
        assert_eq!(board.called(r#"{"do":"launch","target":"https://a.b"}"#), 1);
        let none = ask(&board, "programs.open", &json!({ "id": "yok.desktop" }));
        assert_eq!(none["error"], "yok");
        ok("power.lock", Value::Null);
        assert_eq!(board.called("xflock4"), 1);
        ok("power.unlock", Value::Null);
        {
            let calls = board.calls.lock().unwrap();
            let place = |part: &str| calls.iter().position(|c| c.contains(part)).unwrap();
            // The locker first: the desktop would come up covered by it.
            assert!(place("unlock-session 2") < place("activate 2"));
        }
        ok("screen.text", json!({ "size": 125 }));
        assert_eq!(board.called("/Xft/DPI"), 1);
        ok("advanced.notices", json!({ "on": true }));
        assert_eq!(board.called("/do-not-disturb"), 1);
        assert_eq!(board.called("gdbus") + board.called("gsettings"), 0);
    }
}
