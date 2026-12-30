//! What the board does by itself while nobody touches it, its power button,
//! the desktop's own notifications and USB sticks (ADR 0055). The first ones
//! belong to whoever is logged in; the sticks to the whole board.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure, Session, as_user, session},
    login::write,
    status::TASKS,
    xfce,
};

const POWER: &str = "org.cinnamon.settings-daemon.plugins.power";
const NOTICES: &str = "org.cinnamon.desktop.notifications";
const MEDIA: &str = "org.cinnamon.desktop.media-handling";

/// As the page names them, and as Cinnamon does.
const BUTTON: [(&str, &str); 4] = [
    ("ask", "interactive"),
    ("off", "shutdown"),
    ("sleep", "suspend"),
    ("nothing", "nothing"),
];
/// Half a day; what is longer is "never".
const LONGEST: u64 = 12 * 3600;

/// Refuses the part of a device that stores files, before anything is mounted;
/// a keyboard or a camera is another class and is not touched. One that was
/// plugged in before stays until the next start, so that no file is cut off
/// half written. The boards' own network card (Realtek 8152) may come up as a
/// disc with its Windows driver first; `usb_modeswitch` must reach it then, or
/// the board would be cut off for good.
const RULE: &str = "# TahtaPilot: USB sticks and disks are closed on the dashboard.\n\
    ATTRS{idVendor}==\"0bda\", ATTRS{idProduct}==\"8151\", GOTO=\"tahtapilot_usb_end\"\n\
    ACTION==\"add\", SUBSYSTEM==\"usb\", ENV{DEVTYPE}==\"usb_interface\", ATTR{bInterfaceClass}==\"08\", ATTR{authorized}=\"0\"\n\
    LABEL=\"tahtapilot_usb_end\"\n";

/// Where the board keeps them; elsewhere in the tests.
pub struct Places {
    rule: PathBuf,
    usb: PathBuf,
}

impl Places {
    pub fn real() -> Self {
        Self::at(Path::new("/etc"), Path::new("/sys"))
    }

    fn at(etc: &Path, sys: &Path) -> Self {
        Self {
            rule: etc.join("udev/rules.d/90-tahtapilot-usb-bellek.rules"),
            usb: sys.join("bus/usb"),
        }
    }
}

pub fn answer(board: &impl Board, at: &Places, what: &str, with: &Value) -> Answer {
    let on = || with["on"].as_bool().ok_or_else(|| Failure::wrong("on"));
    let seconds = || {
        let whole = |s: &u64| *s == 0 || (60..=LONGEST).contains(s);
        let given = with["seconds"].as_u64().filter(whole);
        given.ok_or_else(|| Failure::wrong("seconds"))
    };
    let set = |schema: &str, key: &str, value: &str| {
        let command = ["gsettings", "set", schema, key, value];
        as_user(board, &session(board)?, &command).map(|_| Value::Null)
    };
    // XFCE keeps them in its own way (D185).
    let on_xfce = |to: &Value| {
        let session = session(board).ok().filter(|s| s.xfce)?;
        Some(xfce::set_advanced(board, &session, what, to))
    };
    match what {
        "get" => Ok(get(board, at)),
        "screen" => {
            let seconds = seconds()?;
            on_xfce(&json!(seconds))
                .unwrap_or_else(|| set(POWER, "sleep-display-ac", &seconds.to_string()))
        }
        "sleep" => {
            let seconds = seconds()?;
            if seconds > 0 {
                can_sleep(board)?;
            }
            if let Some(done) = on_xfce(&json!(seconds)) {
                return done;
            }
            if seconds == 0 {
                return set(POWER, "sleep-inactive-ac-type", "nothing");
            }
            // The time first: with the old one it could sleep at once.
            set(POWER, "sleep-inactive-ac-timeout", &seconds.to_string())?;
            set(POWER, "sleep-inactive-ac-type", "suspend")
        }
        "button" => {
            let does = with["does"].as_str().unwrap_or_default();
            let one = BUTTON.iter().find(|(name, _)| *name == does);
            let (_, value) = one.ok_or_else(|| Failure::wrong("does"))?;
            let sleeps = *value == "suspend";
            if sleeps {
                can_sleep(board)?;
            }
            let session = session(board)?;
            // The login screen, and the accounts that log in later.
            let on = if sleeps { "on" } else { "off" };
            board.run(TASKS, &["sleep", "button", on])?;
            if sleeps {
                // It leaves a mark there, so that it can be taken back.
                let command = [TASKS, "button", "sleep"];
                return as_user(board, &session, &command).map(|_| Value::Null);
            }
            on_xfce(&with["does"]).unwrap_or_else(|| set(POWER, "button-power", value))
        }
        "notices" => {
            let on = on()?;
            on_xfce(&json!(on))
                .unwrap_or_else(|| set(NOTICES, "display-notifications", &on.to_string()))
        }
        "stick" => {
            let on = on()?;
            on_xfce(&json!(on)).unwrap_or_else(|| set(MEDIA, "automount-open", &on.to_string()))
        }
        "usb" => usb(board, at, on()?),
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

/// Pardus forbids sleep: a board that has not slept and woken yet would do
/// nothing at all (ADR 0061).
fn can_sleep(board: &impl Board) -> Result<(), Failure> {
    let ask = [
        "call",
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
        "CanSuspend",
    ];
    if board.run("busctl", &ask)?.contains("\"na\"") {
        return Err(Failure::new("uyku-denenmedi", ""));
    }
    Ok(())
}

/// What the board cannot say is null, and the page leaves it out.
fn get(board: &impl Board, at: &Places) -> Value {
    let session = session(board).ok();
    let read = |schema: &str| {
        let command = ["gsettings", "list-recursively", schema];
        let cinnamon = session.as_ref().filter(|s| !s.xfce);
        let said = cinnamon.map(|s| as_user(board, s, &command));
        said.and_then(Result::ok).unwrap_or_default()
    };
    let (power, notices, media) = (read(POWER), read(NOTICES), read(MEDIA));
    let seconds = |key: &str| value(&power, key).and_then(|v| v.parse::<u64>().ok());
    let flag = |text: &str, key: &str| value(text, key).and_then(|v| v.parse::<bool>().ok());
    let sleep = match value(&power, "sleep-inactive-ac-type") {
        Some("nothing") => Some(0),
        Some("suspend") => seconds("sleep-inactive-ac-timeout"),
        // Another one, switching off for one, is not called sleep.
        _ => None,
    };
    let button = value(&power, "button-power");
    let mut all = json!({
        "user": session.as_ref().map(|s: &Session| &s.user),
        "screen": seconds("sleep-display-ac"),
        "sleep": sleep,
        // Another one of Cinnamon's goes by its own name.
        "button": button.map(|b| BUTTON.iter().find(|(_, v)| *v == b).map_or(b, |(name, _)| name)),
        "buttons": BUTTON.map(|(name, _)| name),
        "notices": flag(&notices, "display-notifications"),
        "stick": flag(&media, "automount-open"),
        "usb": !at.rule.exists(),
        "hours": null,
    });
    if let Some(session) = session.filter(|s| s.xfce)
        && let Value::Object(own) = xfce::advanced(board, &session)
    {
        for (name, value) in own {
            all[name] = value;
        }
    }
    all
}

/// `org.cinnamon… button-power 'shutdown'`
fn value<'a>(said: &'a str, key: &str) -> Option<&'a str> {
    said.lines()
        .find_map(|line| {
            let mut parts = line.splitn(3, ' ').skip(1);
            (parts.next()? == key).then(|| parts.next())?
        })
        .map(|v| v.trim().trim_matches('\''))
}

/// Whether the board itself runs from a USB disk: at the next start the rule
/// would take it away.
fn runs_from_usb(board: &impl Board) -> Result<bool, Failure> {
    let root = board.run("findmnt", &["-nvo", "SOURCE", "/"])?;
    let parts = board.run("lsblk", &["-snro", "TRAN", &root])?;
    Ok(parts.split_whitespace().any(|t| t == "usb"))
}

fn usb(board: &impl Board, at: &Places, on: bool) -> Answer {
    if !on && runs_from_usb(board)? {
        return Err(Failure::new("usb-disk", ""));
    }
    let old = fs::read_to_string(&at.rule).ok();
    write(&at.rule, (!on).then_some(RULE))?;
    if let Err(e) = board.run("udevadm", &["control", "--reload"]) {
        write(&at.rule, old.as_deref())?;
        return Err(e);
    }
    if on {
        welcome(&at.usb);
    }
    Ok(Value::Null)
}

/// Those refused while they were closed work without being pulled out. One
/// that cannot be woken works when it is plugged in again.
fn welcome(usb: &Path) {
    let all = fs::read_dir(usb.join("devices")).into_iter().flatten();
    for part in all.filter_map(Result::ok) {
        let is = |file: &str, what: &str| {
            fs::read_to_string(part.path().join(file)).is_ok_and(|t| t.trim() == what)
        };
        if is("bInterfaceClass", "08") && is("authorized", "0") {
            // The kernel looks for a driver only when it is asked to.
            let _ = fs::write(part.path().join("authorized"), "1").and_then(|()| {
                fs::write(
                    usb.join("drivers_probe"),
                    part.file_name().as_encoded_bytes(),
                )
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    const SAID: &str = "org.cinnamon.settings-daemon.plugins.power button-power 'shutdown'\n\
        org.cinnamon.settings-daemon.plugins.power sleep-display-ac 2700\n\
        org.cinnamon.settings-daemon.plugins.power sleep-inactive-ac-timeout 1800\n\
        org.cinnamon.settings-daemon.plugins.power sleep-inactive-ac-type 'nothing'";

    fn board() -> Fake {
        Fake::logged_in()
            .on("list-recursively org.cinnamon.settings-daemon", &[SAID])
            .on("list-recursively org.cinnamon.desktop.notifications", &["org.cinnamon.desktop.notifications display-notifications true"])
            .on("list-recursively org.cinnamon.desktop.media", &["org.cinnamon.desktop.media-handling automount false\norg.cinnamon.desktop.media-handling automount-open true"])
    }

    fn places(dir: &tempfile::TempDir) -> Places {
        let part = dir.path().join("bus/usb/devices");
        for (name, class, authorized) in [
            ("3-1:1.0", "08", "0"),
            ("3-2:1.0", "03", "0"),
            ("3-3:1.0", "08", "1"),
        ] {
            fs::create_dir_all(part.join(name)).unwrap();
            fs::write(
                part.join(name).join("bInterfaceClass"),
                format!("{class}\n"),
            )
            .unwrap();
            fs::write(
                part.join(name).join("authorized"),
                format!("{authorized}\n"),
            )
            .unwrap();
        }
        Places::at(dir.path(), dir.path())
    }

    #[test]
    fn what_is_set_is_told_in_the_pages_words() {
        let dir = tempfile::tempdir().unwrap();
        let at = places(&dir);
        assert_eq!(
            answer(&board(), &at, "get", &Value::Null).unwrap(),
            json!({
                "user": "etapadmin", "screen": 2700, "sleep": 0, "button": "off",
                "buttons": ["ask", "off", "sleep", "nothing"],
                "notices": true, "stick": true, "usb": true, "hours": null,
            })
        );
        // Nobody is there: only what belongs to the whole board.
        let nobody = answer(&Fake::default(), &at, "get", &Value::Null).unwrap();
        assert_eq!(
            (&nobody["screen"], &nobody["usb"]),
            (&Value::Null, &json!(true))
        );
    }

    #[test]
    fn plain_pardus_tells_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let board = xfce::tests::open().on(
            "-c xfce4-power-manager -lv",
            &["/xfce4-power-manager/power-button-action  4"],
        );
        let said = answer(&board, &places(&dir), "get", &Value::Null).unwrap();
        assert_eq!(
            (&said["user"], &said["button"], &said["screen"]),
            (&json!("ogretmen"), &json!("off"), &json!(600))
        );
        // What belongs to the whole board stays.
        assert_eq!(said["usb"], true);
        assert_eq!(board.called("gsettings"), 0);
    }

    #[test]
    fn the_time_is_there_before_the_board_may_sleep() {
        let dir = tempfile::tempdir().unwrap();
        let at = places(&dir);
        let board = Fake::logged_in();
        let set = |what: &str, with: Value| answer(&board, &at, what, &with);
        set("sleep", json!({"seconds": 3600})).unwrap();
        {
            let calls = board.calls.lock().unwrap();
            let at = |part: &str| calls.iter().position(|c| c.contains(part)).unwrap();
            assert!(at("sleep-inactive-ac-timeout 3600") < at("sleep-inactive-ac-type suspend"));
        }
        set("sleep", json!({"seconds": 0})).unwrap();
        assert_eq!(board.called("sleep-inactive-ac-type nothing"), 1);
        set("screen", json!({"seconds": 0})).unwrap();
        assert_eq!(board.called("sleep-display-ac 0"), 1);
        set("button", json!({"does": "ask"})).unwrap();
        assert_eq!(board.called("button-power interactive"), 1);
        assert_eq!(board.called("tahtapilot-gorev sleep button off"), 1);
        set("button", json!({"does": "sleep"})).unwrap();
        assert_eq!(board.called("tahtapilot-gorev sleep button on"), 1);
        assert_eq!(board.called("tahtapilot-gorev button sleep"), 1);
        set("notices", json!({"on": false})).unwrap();
        assert_eq!(board.called("display-notifications false"), 1);
        set("stick", json!({"on": false})).unwrap();
        assert_eq!(board.called("automount-open false"), 1);
        for (what, with) in [
            ("sleep", json!({"seconds": 5})),
            ("screen", json!({"seconds": 90_000})),
            ("screen", json!({"seconds": "600"})),
            ("button", json!({"does": "shutdown"})),
            ("notices", json!({})),
            ("usb", json!({"on": "no"})),
        ] {
            assert_eq!(set(what, with).unwrap_err().code, "istek", "{what}");
        }
        let nobody = answer(&Fake::default(), &at, "screen", &json!({"seconds": 600}));
        assert_eq!(nobody.unwrap_err().code, "oturum");
    }

    #[test]
    fn a_board_that_never_slept_is_not_told_to() {
        let dir = tempfile::tempdir().unwrap();
        let at = places(&dir);
        let board = Fake::logged_in().on("CanSuspend", &["s \"na\""]);
        for (what, with) in [
            ("sleep", json!({"seconds": 600})),
            ("button", json!({"does": "sleep"})),
        ] {
            let said = answer(&board, &at, what, &with);
            assert_eq!(said.unwrap_err().code, "uyku-denenmedi");
        }
        answer(&board, &at, "sleep", &json!({"seconds": 0})).unwrap();
        assert_eq!(board.called("gsettings set"), 1);
        assert_eq!(board.called("sleep button"), 0);
    }

    #[test]
    fn sticks_are_closed_and_opened_again() {
        let dir = tempfile::tempdir().unwrap();
        let at = places(&dir);
        let board = Fake::default();
        let read = |part: &str| fs::read_to_string(at.usb.join(part)).unwrap();
        answer(&board, &at, "usb", &json!({"on": false})).unwrap();
        assert_eq!(fs::read_to_string(&at.rule).unwrap(), RULE);
        assert_eq!(
            read("devices/3-3:1.0/authorized"),
            "1\n",
            "one in use stays"
        );
        answer(&board, &at, "usb", &json!({"on": true})).unwrap();
        assert!(!at.rule.exists());
        assert_eq!(read("devices/3-1:1.0/authorized"), "1");
        assert_eq!(read("devices/3-2:1.0/authorized"), "0\n", "no stick");
        assert_eq!(read("drivers_probe"), "3-1:1.0");
        assert_eq!(board.called("udevadm control --reload"), 2);
    }

    #[test]
    fn a_board_on_a_usb_disk_keeps_it() {
        let dir = tempfile::tempdir().unwrap();
        let at = places(&dir);
        let board = Fake::default()
            .on("findmnt", &["/dev/sda1"])
            .on("lsblk -snro TRAN /dev/sda1", &["usb\nusb"]);
        let refused = answer(&board, &at, "usb", &json!({"on": false}));
        assert_eq!(refused.unwrap_err().code, "usb-disk");
        assert!(!at.rule.exists());
    }

    #[test]
    fn switching_off_when_idle_is_not_called_sleep() {
        let dir = tempfile::tempdir().unwrap();
        let read = |kind: &str| {
            let said = SAID.replace("type 'nothing'", kind);
            let board = Fake::logged_in().on("list-recursively org.cinnamon.settings", &[&said]);
            answer(&board, &places(&dir), "get", &Value::Null).unwrap()["sleep"].take()
        };
        assert_eq!(read("type 'suspend'"), 1800);
        assert_eq!(read("type 'shutdown'"), Value::Null);
    }

    #[test]
    fn a_rule_that_is_not_read_does_not_stay() {
        let dir = tempfile::tempdir().unwrap();
        let at = places(&dir);
        let board = Fake::default().on("udevadm", &["!no"]);
        assert!(answer(&board, &at, "usb", &json!({"on": false})).is_err());
        assert!(!at.rule.exists());
        // Nor does it go when opening fails.
        fs::create_dir_all(at.rule.parent().unwrap()).unwrap();
        fs::write(&at.rule, RULE).unwrap();
        assert!(answer(&board, &at, "usb", &json!({"on": true})).is_err());
        assert_eq!(
            answer(&board, &at, "get", &Value::Null).unwrap()["usb"],
            false
        );
    }
}
