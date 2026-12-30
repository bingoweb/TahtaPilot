//! What the owner's dashboard and the scheduled tasks ask of the desktop.
//! Cinnamon answers them itself; XFCE has nobody to ask, so this program does
//! it there, run once for each question as whoever is logged in (D185):
//! `tahtapilot-masaustu iste '{"do":"windows"}'` prints one line of JSON.

use std::{
    path::PathBuf,
    process::{Command, ExitCode, Stdio},
};

use serde_json::{Value, json};

use crate::{
    desk::Screen as _,
    menu::{Around, Menu, Program},
    programs::Session,
    x11::X11,
};

pub const WORD: &str = "iste";

/// Set once the session's own variables are there.
const INSIDE: &str = "TAHTAPILOT_ISTE";
/// These the caller knows better: there may be more than one screen.
const CALLERS: [&str; 3] = ["DISPLAY", "XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS"];

pub fn run(with: &str) -> ExitCode {
    #[cfg(unix)]
    if std::env::var_os(INSIDE).is_none() {
        eprintln!("{}", inside(with));
        return ExitCode::FAILURE;
    }
    let said = serde_json::from_str(with)
        .map_err(|e| e.to_string())
        .and_then(|asked| answer(&asked));
    match said {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// The question comes over SSH, from root: the folders of the menu, the
/// language and the key to the screen are the session's own, which its
/// systemd knows. Comes back only when it failed.
#[cfg(unix)]
fn inside(with: &str) -> std::io::Error {
    use std::os::unix::process::CommandExt as _;
    let said = Command::new("systemctl")
        .args(["--user", "show-environment"])
        .stdin(Stdio::null())
        .output();
    let said = said.map_or_default(|o| o.stdout);
    let said = String::from_utf8_lossy(&said);
    let own = std::env::current_exe().unwrap_or_else(|_| "tahtapilot-masaustu".into());
    Command::new(own)
        .args([WORD, with])
        .env_remove("LC_ALL")
        .envs(variables(&said))
        .env(INSIDE, "1")
        .exec()
}

/// `NAME=value`, a line each. One in quotes holds something odd; nothing of
/// what is needed here does.
fn variables(said: &str) -> impl Iterator<Item = (&str, &str)> {
    said.lines()
        .filter_map(|l| l.split_once('='))
        .filter(|(name, value)| !name.is_empty() && !value.starts_with("$'"))
        .filter(|(name, _)| !CALLERS.contains(name))
}

fn menu() -> Menu {
    let get = |name: &str| std::env::var(name).ok();
    let folders: Vec<PathBuf> = Session::from_env(get).app_dirs;
    Menu::read(&Around {
        folders: &folders,
        desktop: &get("XDG_CURRENT_DESKTOP").unwrap_or_default(),
        path: &get("PATH").unwrap_or_default(),
    })
}

fn answer(asked: &Value) -> Result<Value, String> {
    let text = |key: &str| asked[key].as_str().ok_or_else(|| format!("no {key}"));
    match asked["do"].as_str().unwrap_or_default() {
        "windows" => {
            let x = X11::connect()?;
            Ok(json!(windows(&x, &menu())?))
        }
        "close" => {
            let x = X11::connect()?;
            let ids = open(&x, &asked["ids"])?;
            for id in &ids {
                x.close(*id)?;
            }
            x.settle()?;
            Ok(json!(ids.len()))
        }
        "kill" => {
            let x = X11::connect()?;
            let ids = open(&x, &asked["ids"])?;
            for id in &ids {
                // First: one that hangs does not notice that its window went.
                if let Some(process) = x.process(*id) {
                    let _ = done("kill", &["-9", &process.to_string()]);
                }
                x.cut(*id)?;
            }
            Ok(json!(ids.len()))
        }
        "idle" => X11::connect()?.idle().map(Value::from),
        "programs" => {
            let menu = menu();
            let all = menu
                .shown()
                .map(|p| json!({ "id": p.id, "name": p.name, "file": p.file }));
            Ok(all.collect())
        }
        "open" => program(text("id")?, &asked["again"]),
        "launch" => begin(&["gio", "open", text("target")?]).map(|()| Value::Bool(true)),
        "defaults" => {
            let menu = menu();
            let kinds = asked["kinds"].as_array().into_iter().flatten();
            kinds.map(|kind| chosen(&menu, kind)).collect()
        }
        "default" => {
            let id = text("id")?;
            let types = asked["types"].as_array().into_iter().flatten();
            choose(&menu(), id, types.filter_map(Value::as_str))
        }
        what => Err(format!("unknown: {what}")),
    }
}

/// The windows a person would name, in the order they were opened. One of
/// this project's own is marked: nothing closes those by itself.
fn windows(x: &X11, menu: &Menu) -> Result<Vec<Value>, String> {
    let desk = x.desk()?;
    let listed = desk.clients.iter().filter(|c| c.listed());
    Ok(listed
        .map(|c| {
            let program = menu.of_window(&c.instance, &c.class);
            let own = |name: &str| name.to_lowercase().contains("tahtapilot");
            json!({
                "id": marked(x.process(c.id), c.id),
                "program": program.map_or(&c.class, |p| &p.name),
                "title": x.title(c.id),
                "app": program.map(|p| &p.id),
                "own": own(&c.instance) || own(&c.class),
            })
        })
        .collect())
}

/// The X server gives the number of a window that is gone to a window of the
/// next program, which must not be closed in its place: the process belongs
/// to the number. A window's own has 29 bits.
const WINDOW: u32 = 29;

fn marked(process: Option<u32>, window: u32) -> u64 {
    (u64::from(process.unwrap_or_default()) << WINDOW) | u64::from(window)
}

/// The window of such a number, as long as it is that process's.
fn unmarked(id: u64, process: impl Fn(u32) -> Option<u32>) -> Option<u32> {
    let window = u32::try_from(id & ((1 << WINDOW) - 1)).ok()?;
    (marked(process(window), window) == id).then_some(window)
}

/// Those of the windows that are still there; no other may be touched.
fn open(x: &X11, ids: &Value) -> Result<Vec<u32>, String> {
    let desk = x.desk()?;
    let ids = ids.as_array().into_iter().flatten();
    let ids = ids.filter_map(|id| unmarked(id.as_u64()?, |window| x.process(window)));
    Ok(ids.filter(|id| desk.listed(*id).is_some()).collect())
}

/// Opens a program; one the board does not have is told with `false`. When it
/// has a window already, `again` says what happens: `"front"` brings that one
/// to the front, `"leave"` does nothing, and otherwise a new one opens.
fn program(id: &str, again: &Value) -> Result<Value, String> {
    let menu = menu();
    let Some(program) = menu.get(id) else {
        return Ok(Value::Bool(false));
    };
    if again.is_string() {
        let x = X11::connect()?;
        let desk = x.desk()?;
        let its = desk.clients.iter().filter(|c| {
            let of = menu.of_window(&c.instance, &c.class);
            c.listed() && of.is_some_and(|p| p.id == id)
        });
        // The one that was used last.
        let above = |id: u32| desk.stack.iter().position(|s| *s == id);
        if let Some(window) = its.max_by_key(|c| above(c.id)) {
            if again == "front" {
                x.activate(window.id)?;
                x.settle()?;
            }
            return Ok(Value::Bool(true));
        }
    }
    let file = program.file.to_str().ok_or("path not UTF-8")?;
    begin(&["gio", "launch", file]).map(|()| Value::Bool(true))
}

/// Begins it as a part of the session: it has the session's language and
/// outlives this question.
fn begin(command: &[&str]) -> Result<(), String> {
    let args = unit(command);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    done("systemd-run", &args)
}

fn unit(command: &[&str]) -> Vec<String> {
    let how = [
        "--user",
        "--quiet",
        "--collect",
        "--wait",
        // `gio` ends once it has begun the program, which stays.
        "--property=KillMode=process",
        // LibreOffice would first ask about a document it lost (D141).
        "--setenv=OOO_DISABLE_RECOVERY=1",
        "--",
    ];
    // systemd would put a variable's value in the place of `$name`.
    let command = command.iter().map(|part| part.replace('$', "$$"));
    how.map(str::to_owned).into_iter().chain(command).collect()
}

fn done(program: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()
        .map_err(|e| format!("{program}: {e}"))?;
    let said = || format!("{}: {status}", args.last().unwrap_or(&program));
    status.success().then_some(()).ok_or_else(said)
}

/// `gio`'s own words for what opens a type.
fn mime(of: &str) -> String {
    let said = Command::new("gio")
        .args(["mime", of])
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let said = said.map_or_default(|o| o.stdout);
    String::from_utf8_lossy(&said).into_owned()
}

/// The program that opens it now, and all that are known to.
fn handlers(said: &str) -> (Option<&str>, Vec<&str>) {
    let mut lines = said.lines();
    let first = lines.next().unwrap_or_default();
    let now = first
        .strip_prefix("Default application for ")
        .and_then(|l| Some(l.rsplit_once(": ")?.1.trim()));
    let all = lines
        .filter(|l| l.starts_with(char::is_whitespace))
        .map(str::trim)
        .collect();
    (now, all)
}

/// `gio`'s list leaves out a program that is there twice, once hidden, as
/// Chrome is: what the program says of itself counts as well.
fn able<'a>(menu: &'a Menu, of: &str, known: &[&str]) -> Vec<&'a Program> {
    let opens = |p: &&Program| p.opens(of) || known.contains(&&*p.id);
    menu.shown().filter(opens).collect()
}

/// `[kind, [type, …]]`: the first type speaks for the kind.
fn chosen(menu: &Menu, kind: &Value) -> Result<Value, String> {
    let first = kind[1][0].as_str().ok_or("no type")?;
    let said = mime(first);
    let (now, known) = handlers(&said);
    let mut all = able(menu, first, &known);
    // One that no menu has may have been chosen all the same.
    let now = now.and_then(|id| menu.get(id));
    if let Some(now) = now.filter(|now| all.iter().all(|p| p.id != now.id)) {
        all.insert(0, now);
    }
    let all: Vec<Value> = all
        .iter()
        .map(|p| json!({ "id": p.id, "name": p.name }))
        .collect();
    Ok(json!({ "kind": kind[0], "now": now.map(|p| &p.id), "all": all }))
}

/// Opens them all with this program from now on, as far as it can; nothing
/// when it cannot open the first.
fn choose<'a>(
    menu: &Menu,
    id: &str,
    types: impl Iterator<Item = &'a str>,
) -> Result<Value, String> {
    let its = |of: &str| {
        let said = mime(of);
        able(menu, of, &handlers(&said).1)
            .iter()
            .any(|p| p.id == id)
    };
    let types: Vec<(&str, bool)> = types.map(|of| (of, its(of))).collect();
    if !types.first().is_some_and(|(_, able)| *able) {
        return Ok(Value::Null);
    }
    for (of, _) in types.iter().filter(|(_, able)| *able) {
        done("gio", &["mime", of, id])?;
    }
    Ok(Value::Bool(true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sessions_own_variables_are_read() {
        let said = "HOME=/home/a
DISPLAY=:0
XDG_RUNTIME_DIR=/run/user/1
DBUS_SESSION_BUS_ADDRESS=unix:path=/x
LANG=tr_TR.UTF-8
ODD=$'a b'
XDG_DATA_DIRS=/usr/share/xfce4:/usr/share
broken
=x
EMPTY=
";
        let all: Vec<(&str, &str)> = variables(said).collect();
        assert_eq!(
            all,
            [
                ("HOME", "/home/a"),
                ("LANG", "tr_TR.UTF-8"),
                ("XDG_DATA_DIRS", "/usr/share/xfce4:/usr/share"),
                ("EMPTY", ""),
            ]
        );
    }

    #[test]
    fn a_number_taken_over_by_another_program_is_not_the_window() {
        let id = marked(Some(4_194_304), 0x1fff_ffff);
        // JavaScript holds it exactly.
        assert!(id < 1 << 53);
        assert_eq!(unmarked(id, |_| Some(4_194_304)), Some(0x1fff_ffff));
        for other in [Some(812), None] {
            assert_eq!(unmarked(id, |_| other), None);
        }
        // Where the X server does not tell the process, the window's own is left.
        assert_eq!(unmarked(marked(None, 7), |_| None), Some(7));
        assert_eq!(unmarked(u64::MAX, |_| None), None);
    }

    #[test]
    fn a_program_outlives_the_one_that_began_it() {
        let all = unit(&["gio", "open", "/home/a/Fiyat $$ ${HOME}.pdf"]);
        let ours = all.iter().position(|a| a == "--").unwrap();
        assert!(all[..ours].contains(&"--property=KillMode=process".to_owned()));
        assert!(all[..ours].contains(&"--setenv=OOO_DISABLE_RECOVERY=1".to_owned()));
        assert_eq!(
            all[ours + 1..],
            ["gio", "open", "/home/a/Fiyat $$$$ $${HOME}.pdf"]
        );
    }

    #[test]
    fn what_opens_a_type_is_read() {
        let said = "Default application for “text/html”: brave-browser.desktop
Registered applications:
	brave-browser.desktop
	firefox-esr.desktop
Recommended applications:
	firefox-esr.desktop
";
        let (now, all) = handlers(said);
        assert_eq!(now, Some("brave-browser.desktop"));
        assert!(all.contains(&"firefox-esr.desktop"));
        let none = "No default applications for “x/y”
No registered applications
";
        assert_eq!(handlers(none), (None, vec![]));
        assert_eq!(handlers(""), (None, vec![]));
    }

    #[test]
    fn what_is_not_known_is_refused() {
        for bad in [json!({}), json!({ "do": "sh" }), json!({ "do": "open" })] {
            assert!(answer(&bad).is_err(), "{bad}");
        }
    }
}
