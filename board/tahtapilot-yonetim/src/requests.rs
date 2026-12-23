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
    board::{Answer, Board, Failure, Real, desktop, greeters, session},
    check, disks, events, files, health, login, logs, look, net, packages, panel, printers,
    processes, scenes, screen, services, show, sound, sources, startup, status, system, term,
    timers, trash, users, wake, wall, web,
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
        let changes = must_finish(&asked);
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
}

fn must_finish(asked: &Value) -> bool {
    let parts = asked["do"].as_str().and_then(|what| what.split_once('.'));
    matches!(
        parts,
        Some(
            (
                "files",
                "new"
                    | "rename"
                    | "move"
                    | "copy"
                    | "trash"
                    | "new-file"
                    | "write"
                    | "pack"
                    | "unpack"
                    | "set-rights"
            ) | ("trash", "restore" | "delete")
                | ("login", "set" | "now")
                | ("net", "up" | "down" | "set" | "join" | "keep" | "back")
                | (
                    "look",
                    "wallpaper" | "style" | "open" | "font-add" | "font-remove"
                )
                | ("wall", "set" | "keep")
                | ("advanced", "sleep" | "usb")
                | ("disks", "eject" | "format")
                | ("packages", "install-file")
                | ("sources" | "web", "set")
                | ("scene", "set" | "run")
                | ("printers", "add")
                | ("bluetooth", "pair")
                | ("system", "name" | "clock" | "language" | "keyboard")
                | (
                    "users",
                    "new" | "password" | "name" | "admin" | "lock" | "delete"
                )
        )
    )
}

/// One line; the connection may be gone already.
fn say(value: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{value}").and_then(|()| out.flush());
}

fn reply(board: &impl Board, asked: &Value, changed: &Sender<()>) -> Value {
    let what = asked["do"].as_str().unwrap_or_default();
    let answer = answer(board, what, &asked["with"]);
    // These are asked again and again while their page is open.
    if ![
        "files.",
        "proc.",
        "logs.",
        "services.list",
        "timers.list",
        "system.get",
        "printers.get",
        "bluetooth.get",
        "net.",
        "disks.",
        "health.get",
        "wake.",
        "wall.get",
        "web.get",
        "events.",
        "scene.get",
        "look.",
        "advanced.",
    ]
    .iter()
    .any(|w| what.starts_with(w))
    {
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
    let window = || with["id"].as_u64().ok_or_else(|| Failure::wrong("id"));
    match what {
        "window.close" => {
            let ask = format!("win({}).map(w => w.delete(now)).length", window()?);
            desktop(board, &session(board)?, &ask)
        }
        "window.kill" => {
            let ask = format!("win({}).map(w => w.kill()).length", window()?);
            desktop(board, &session(board)?, &ask)
        }
        "programs.list" => packages::programs(board),
        "programs.open" => {
            let id = with["id"].as_str().ok_or_else(|| Failure::wrong("id"))?;
            let ask = format!(
                "(a => a ? (a.open_new_window(-1), true) : false)(all.lookup_app({}))",
                json!(id)
            );
            match desktop(board, &session(board)?, &ask)? {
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
        "power.lock" => {
            // As its own menu does: ETAP locks with lightdm, by a setting
            // that needs the session's environment.
            let ask = "imports.misc.util.spawnCommandLine('cinnamon-screensaver-command --lock')";
            desktop(board, &session(board)?, &format!("({ask}, true)"))
        }
        "power.unlock" => unlock(board),
        "power.restart" => power(board, "reboot"),
        "power.off" => power(board, "poweroff"),
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

/// Never in the middle of an installation.
fn power(board: &impl Board, verb: &str) -> Answer {
    if !packages::all_idle(board) {
        return Err(Failure::new("kurulum", ""));
    }
    board.run("systemctl", &[verb]).map(|_| Value::Null)
}

/// Everything the settings page shows; what the board cannot say is missing.
fn settings(board: &impl Board) -> Value {
    thread::scope(|all| {
        // The slow one: the screen takes its time over every answer.
        let panel = all.spawn(|| panel::read(board));
        let session = session(board).ok();
        let sound = session.as_ref().map(|s| sound::read(board, s));
        let screen = session.as_ref().map(|s| screen::read(board, s));
        json!({
            "sound": sound,
            "screen": screen,
            "panel": panel.join().unwrap_or_default(),
            "profile": profiles(board),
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
    fn a_file_is_not_left_half_changed_when_the_line_drops() {
        for what in ["new-file", "write", "pack", "unpack", "set-rights"] {
            assert!(
                must_finish(&json!({ "do": format!("files.{what}") })),
                "{what}"
            );
        }
        assert!(must_finish(&json!({"do": "scene.run"})));
        assert!(must_finish(&json!({"do": "scene.set"})));
        assert!(must_finish(&json!({"do": "advanced.sleep"})));
        assert!(must_finish(&json!({"do": "advanced.usb"})));
        assert!(!must_finish(&json!({"do": "files.text"})));
    }

    #[test]
    fn what_is_asked_again_and_again_hurries_no_status() {
        let (tell, told) = mpsc::channel();
        let ask = |what: &str| reply(&Fake::default(), &json!({ "do": what }), &tell);
        ask("health.get");
        assert!(told.try_recv().is_err());
        ask("health.clear");
        assert!(told.try_recv().is_ok());
    }

    #[test]
    fn a_program_the_board_does_not_have_is_said() {
        let board = Fake::logged_in().on("Eval", &["(true, '\"false\"')"]);
        let said = ask(&board, "programs.open", &json!({"id": "a'\".desktop"}));
        assert_eq!(said["error"], "yok");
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
    }
}
