//! XFCE, the desktop of Pardus without ETAP, where Cinnamon would be asked
//! otherwise (D185). What only a program of the session can answer is asked of
//! our own desktop agent; the settings are XFCE's, kept by its `xfconfd`.

use std::{collections::HashMap, fs, path::Path};

use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure, Session, as_user},
    look::{from_uri, to_uri},
    screen::{Mode, Picture, Screen},
};

const AGENT: &str = "/usr/bin/tahtapilot-masaustu";

/// The board has it, also when it has Cinnamon beside it.
pub fn installed() -> bool {
    Path::new("/usr/share/xsessions/xfce.desktop").exists()
}

/// Asks the agent's `iste` (tahtapilot-masaustu/src/ask.rs).
pub fn ask(board: &impl Board, session: &Session, with: &Value) -> Answer {
    let said = as_user(board, session, &[AGENT, "iste", &with.to_string()])?;
    serde_json::from_str(&said).map_err(|e| Failure::new("masaustu", e.to_string()))
}

/// The open windows without this project's own.
pub fn windows(board: &impl Board, session: &Session) -> Result<Vec<Value>, Failure> {
    let mut all = ask(board, session, &json!({ "do": "windows" }))?;
    let all = all.as_array_mut().map_or_default(std::mem::take);
    Ok(all.into_iter().filter(|w| w["own"] != true).collect())
}

/// Closes them as their crosses do; answers with their numbers.
pub fn close(board: &impl Board, session: &Session) -> Answer {
    let all = windows(board, session)?;
    let ids: Value = all.iter().map(|w| w["id"].clone()).collect();
    if !all.is_empty() {
        ask(board, session, &json!({ "do": "close", "ids": ids }))?;
    }
    Ok(ids)
}

/// The programs of those that are still there.
pub fn left(board: &impl Board, session: &Session, ids: &Value) -> Answer {
    let ids = ids.as_array().map_or(&[][..], Vec::as_slice);
    let all = windows(board, session)?.into_iter();
    let left = all.filter(|w| ids.contains(&w["id"]));
    Ok(left.map(|w| w["program"].clone()).collect())
}

/// The programs that have a window, in the order they were opened.
pub fn running(board: &impl Board, session: &Session) -> Answer {
    let mut all: Vec<Value> = Vec::new();
    for window in windows(board, session)? {
        if window["app"].is_string() && !all.contains(&window["app"]) {
            all.push(window["app"].clone());
        }
    }
    Ok(Value::Array(all))
}

/// Opens a program; `again` is what happens when it is open already.
pub fn open(board: &impl Board, session: &Session, id: &str, again: Option<&str>) -> Answer {
    match ask(
        board,
        session,
        &json!({ "do": "open", "id": id, "again": again }),
    )? {
        Value::Bool(true) => Ok(Value::Null),
        _ => Err(Failure::new("yok", id)),
    }
}

/// Everything that was ever chosen in one of the settings' channels; the rest
/// is as the program that reads it has it.
struct Channel(HashMap<String, String>);

impl Channel {
    fn read(board: &impl Board, session: &Session, name: &str) -> Result<Self, Failure> {
        let said = as_user(board, session, &["xfconf-query", "-c", name, "-lv"])?;
        let pairs = said.lines().map(|l| {
            let (key, value) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
            (key.to_owned(), value.trim().to_owned())
        });
        Ok(Self(pairs.collect()))
    }

    fn text(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    fn number(&self, key: &str, usual: u64) -> u64 {
        self.text(key).and_then(|v| v.parse().ok()).unwrap_or(usual)
    }

    fn flag(&self, key: &str, usual: bool) -> bool {
        self.text(key).and_then(|v| v.parse().ok()).unwrap_or(usual)
    }
}

/// Each one's key, kind and value, in turn.
fn set(
    board: &impl Board,
    session: &Session,
    channel: &str,
    to: &[(&str, &str, &str)],
) -> Result<(), Failure> {
    for (key, kind, value) in to {
        let args = ["-c", channel, "-p", key, "-n", "-t", kind, "-s", value];
        as_user(board, session, &[&["xfconf-query"][..], &args].concat())?;
    }
    Ok(())
}

const POWER: &str = "xfce4-power-manager";
const OFF: &str = "/xfce4-power-manager/dpms-on-ac-off";
const DARK: &str = "/xfce4-power-manager/dpms-on-ac-sleep";
const DARKENS: &str = "/xfce4-power-manager/dpms-enabled";
const IDLE: &str = "/xfce4-power-manager/inactivity-on-ac";
const IDLE_DOES: &str = "/xfce4-power-manager/inactivity-sleep-mode-on-ac";
const BUTTON: &str = "/xfce4-power-manager/power-button-action";
/// Pardus sets the picture's own darkness from here at every login.
const TWEAKS: &str = "pardus-xfce-tweaks";
const BLANK: &str = "/blank-screen/timeout";
/// More minutes than this Pardus' own page does not take.
const BLANK_MOST: u64 = 300;
const NOTICES: (&str, &str) = ("xfce4-notifyd", "/do-not-disturb");
const STICKS: &str = "thunar-volman";
const MOUNTS: [&str; 2] = ["/automount-drives/enabled", "/automount-media/enabled"];
const OPENS: &str = "/autobrowse/enabled";

/// The switch in the panel; [`HELD`] does not tell of it.
const PRESENTS: &str = "/xfce4-power-manager/presentation-mode";
/// Whether a program, such as a film, keeps the screen lit.
const HELD: [&str; 7] = [
    "busctl",
    "--user",
    "call",
    "org.freedesktop.PowerManagement",
    "/org/freedesktop/PowerManagement/Inhibit",
    "org.freedesktop.PowerManagement.Inhibit",
    "HasInhibit",
];

/// What the power manager calls them, in its numbers.
const DOES: [&str; 5] = ["nothing", "sleep", "hibernate", "ask", "off"];

/// What the page of advanced settings shows; what does not answer is null.
pub fn advanced(board: &impl Board, session: &Session) -> Value {
    let read = |name: &str| Channel::read(board, session, name).ok();
    let power = read(POWER);
    let screen = power.as_ref().map(|power| {
        let mut times = Vec::new();
        if power.flag(DARKENS, true) {
            times.extend([power.number(DARK, 10), power.number(OFF, 15)]);
        }
        times.extend(read(TWEAKS).map(|t| t.number(BLANK, 20)));
        // Whichever comes first makes it dark.
        times.into_iter().filter(|t| *t > 0).min().unwrap_or(0) * 60
    });
    let sleep = power.as_ref().and_then(|power| {
        let minutes = power.number(IDLE, 0);
        // Hibernating is not called sleep.
        (minutes == 0 || power.number(IDLE_DOES, 1) == 1).then_some(minutes * 60)
    });
    let button = power.as_ref().map(|power| {
        let number = usize::try_from(power.number(BUTTON, 0)).unwrap_or_default();
        DOES.get(number).copied().unwrap_or("nothing")
    });
    let sticks = read(STICKS);
    json!({
        "screen": screen,
        "sleep": sleep,
        "button": button,
        "notices": read(NOTICES.0).map(|n| !n.flag(NOTICES.1, false)),
        "stick": sticks.map(|s| s.flag(MOUNTS[0], false) && s.flag(OPENS, false)),
    })
}

/// One of them; the request was looked at before.
pub fn set_advanced(board: &impl Board, session: &Session, what: &str, to: &Value) -> Answer {
    let set = |channel: &str, to: &[(&str, &str, &str)]| set(board, session, channel, to);
    let minutes = to.as_u64().unwrap_or_default().div_ceil(60);
    let time = &*minutes.to_string();
    let on = to == true;
    match what {
        "screen" => {
            let blank = minutes.min(BLANK_MOST);
            set(TWEAKS, &[(BLANK, "int", &blank.to_string())])?;
            // At once as well: that program looks only at the login. Not in a
            // film or a presentation: the power manager holds this time at 0
            // until its end and puts the old one back then; a new one would
            // darken it.
            let film = as_user(board, session, &HELD).is_ok_and(|said| said.trim() == "b true");
            let power = Channel::read(board, session, POWER);
            if !film && !power.is_ok_and(|power| power.flag(PRESENTS, false)) {
                let now = (blank * 60).to_string();
                as_user(board, session, &["xset", "s", &now, "600"])?;
            }
            if minutes == 0 {
                set(POWER, &[(DARKENS, "bool", "false")])?;
            } else {
                // The X server refuses a screen that goes off before it goes
                // dark, also for a moment in between.
                let to = [
                    (OFF, "uint", "0"),
                    (DARK, "uint", time),
                    (OFF, "uint", time),
                    (DARKENS, "bool", "true"),
                ];
                set(POWER, &to)?;
            }
        }
        // What it does first: with the old one it could do that at once.
        "sleep" if minutes > 0 => {
            set(POWER, &[(IDLE_DOES, "uint", "1"), (IDLE, "uint", time)])?;
        }
        "sleep" => set(POWER, &[(IDLE, "uint", "0")])?,
        "button" => {
            let number = DOES.iter().position(|name| to == name);
            let number = number.ok_or_else(|| Failure::wrong("does"))?.to_string();
            set(POWER, &[(BUTTON, "uint", &number)])?;
        }
        "notices" => {
            let quiet = (!on).to_string();
            set(NOTICES.0, &[(NOTICES.1, "bool", &quiet)])?;
        }
        "stick" if on => {
            // It opens only what it has mounted itself.
            let to = [MOUNTS[0], MOUNTS[1], OPENS].map(|key| (key, "bool", "true"));
            set(STICKS, &to)?;
        }
        "stick" => set(STICKS, &[(OPENS, "bool", "false")])?,
        _ => return Err(Failure::new("bilinmiyor", what)),
    }
    Ok(Value::Null)
}

/// What is connected, as `xrandr` says it.
#[derive(Debug, Default, PartialEq)]
struct Output {
    name: String,
    /// Where its picture begins, when there is one.
    at: Option<(String, String)>,
    /// In degrees.
    turned: u64,
    modes: Vec<Rate>,
}

#[derive(Debug, Default, PartialEq)]
struct Rate {
    size: String,
    /// Pictures a second.
    often: String,
    now: bool,
    best: bool,
}

fn outputs(board: &impl Board, session: &Session) -> Result<Vec<Output>, Failure> {
    let said = as_user(board, session, &["xrandr", "--query"])?;
    Ok(read_outputs(&said))
}

fn read_outputs(said: &str) -> Vec<Output> {
    let mut all: Vec<(bool, Output)> = Vec::new();
    for line in said.lines() {
        let mut words = line.split_whitespace();
        let Some(first) = words.next() else { continue };
        if !line.starts_with(char::is_whitespace) {
            all.push(output(first, &words.collect::<Vec<_>>()));
        } else if let Some((_, output)) = all.last_mut() {
            for word in words {
                let often = word.trim_end_matches(['*', '+']);
                if !often.is_empty() {
                    output.modes.push(Rate {
                        size: first.to_owned(),
                        often: often.to_owned(),
                        ..Rate::default()
                    });
                }
                // The sign may stand apart from its number.
                if let Some(last) = output.modes.last_mut() {
                    last.now |= word.contains('*');
                    last.best |= word.contains('+');
                }
            }
        }
    }
    let connected = all.into_iter().filter(|(connected, _)| *connected);
    connected.map(|(_, output)| output).collect()
}

/// `DP-1 connected primary 1920x1080+0+0 left (normal left …) 510mm x 287mm`
fn output(name: &str, words: &[&str]) -> (bool, Output) {
    let place = words.iter().position(|w| w.split('+').count() == 3);
    let at = place.and_then(|n| {
        let mut parts = words[n].split('+').skip(1).map(str::to_owned);
        Some((parts.next()?, parts.next()?))
    });
    let turned = match place.and_then(|n| words.get(n + 1)) {
        Some(&"left") => 90,
        Some(&"inverted") => 180,
        Some(&"right") => 270,
        _ => 0,
    };
    let output = Output {
        name: name.to_owned(),
        at,
        turned,
        modes: Vec::new(),
    };
    (words.first() == Some(&"connected"), output)
}

/// Where the desktop keeps the picture of an output's workspace.
fn backdrop(output: &str, workspace: u64) -> String {
    format!("/backdrop/screen0/monitor{output}/workspace{workspace}")
}

const DESKTOP: &str = "xfce4-desktop";
/// What Pardus shows until another one is chosen.
const FIRST: &str = "/usr/share/images/desktop-base/default";
/// How the picture fills the screen, in XFCE's numbers and Cinnamon's words.
const STYLES: [&str; 7] = [
    "none",
    "centered",
    "wallpaper",
    "stretched",
    "scaled",
    "zoom",
    "spanned",
];

/// As Cinnamon answers [`crate::look`].
pub fn look(board: &impl Board, session: &Session, kinds: &Value) -> Answer {
    let opens = ask(board, session, &json!({ "do": "defaults", "kinds": kinds }))?;
    let desktop = Channel::read(board, session, DESKTOP)?;
    let shown = outputs(board, session)?
        .into_iter()
        .find(|o| o.at.is_some());
    let at = shown.map_or_default(|o| backdrop(&o.name, 0));
    let picture = desktop.text(&format!("{at}/last-image")).map(str::to_owned);
    let picture = picture.or_else(|| {
        let first = fs::canonicalize(FIRST).ok()?;
        Some(first.to_str()?.to_owned())
    });
    let style = desktop.number(&format!("{at}/image-style"), 5);
    let style = usize::try_from(style).ok().and_then(|n| STYLES.get(n));
    Ok(json!({ "uri": picture.map(|p| to_uri(&p)), "style": style, "opens": opens }))
}

/// `picture-uri` or `picture-options`, as Cinnamon calls them, on every
/// workspace of every screen.
pub fn set_look(board: &impl Board, session: &Session, key: &str, to: &str) -> Answer {
    let (name, kind, value) = if key == "picture-uri" {
        ("last-image", "string", from_uri(to))
    } else {
        let number = STYLES.iter().position(|s| *s == to);
        ("image-style", "int", number.map(|n| n.to_string()))
    };
    let value = value.ok_or_else(|| Failure::wrong(name))?;
    let windows = Channel::read(board, session, "xfwm4")?;
    let workspaces = windows.number("/general/workspace_count", 4).clamp(1, 32);
    let all = outputs(board, session)?;
    for output in all.iter().filter(|o| o.at.is_some()) {
        for workspace in 0..workspaces {
            let at = format!("{}/{name}", backdrop(&output.name, workspace));
            set(board, session, DESKTOP, &[(&at, kind, &value)])?;
        }
    }
    Ok(Value::Null)
}

const DRAWS: &str = "xsettings";
const SCALE: &str = "/Gdk/WindowScalingFactor";
const DOTS: &str = "/Xft/DPI";
/// Text at 100 %.
const DOTS_USUAL: f64 = 96.0;

/// The one screen; nothing when a projector is beside it.
pub fn screen(board: &impl Board, session: &Session) -> Result<Screen, Failure> {
    let mut all = outputs(board, session)?;
    let one = all.pop().filter(|o| all.is_empty() && o.at.is_some());
    let one = one.ok_or_else(|| Failure::new("ekran-cok", ""))?;
    let settings = Channel::read(board, session, DRAWS)?;
    let scale = settings.text(SCALE).and_then(|s| s.parse().ok());
    let mut now = None;
    let mut modes = Vec::new();
    for mode in &one.modes {
        // `1920x1080i`, half a picture at a time, is not one of them.
        let size = mode.size.split_once('x');
        let size = size.and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
        let (Some((wide, high)), Ok(rate)) = (size, mode.often.parse()) else {
            continue;
        };
        let id = format!("{}@{}", mode.size, mode.often);
        if mode.now {
            now = Some(id.clone());
        }
        modes.push(Mode {
            id,
            wide,
            high,
            rate,
            scales: (1..=2).filter(|s| Screen::fits(high, *s)).collect(),
            best: mode.best,
        });
    }
    Ok(Screen {
        serial: 0,
        port: one.name,
        turned: one.turned,
        now: Picture {
            mode: now.ok_or_else(|| Failure::new("masaustu", "xrandr"))?,
            scale: scale.unwrap_or(1.0),
        },
        modes,
    })
}

/// Shows it, or keeps what is shown for the next login.
pub fn draw(
    board: &impl Board,
    session: &Session,
    screen: &Screen,
    new: &Picture,
    keep: bool,
) -> Result<(), Failure> {
    let (size, rate) = new
        .mode
        .split_once('@')
        .ok_or_else(|| Failure::wrong("mode"))?;
    if !keep {
        let args = ["--output", &screen.port, "--mode", size, "--rate", rate];
        as_user(board, session, &[&["xrandr"][..], &args].concat())?;
        let scale = new.scale.to_string();
        return set(board, session, DRAWS, &[(SCALE, "int", &scale)]);
    }
    let displays = Channel::read(board, session, "displays")?;
    let profile = displays.text("/ActiveProfile").unwrap_or("Default");
    let at = format!("/{profile}/{}", screen.port);
    let key = |name: &str| format!("{at}/{name}");
    let to = [
        (at.clone(), "string", screen.port.clone()),
        (key("Active"), "bool", "true".to_owned()),
        (key("Resolution"), "string", size.to_owned()),
        (key("RefreshRate"), "double", rate.to_owned()),
        (key("Rotation"), "int", screen.turned.to_string()),
        (key("Primary"), "bool", "true".to_owned()),
    ];
    let to = to
        .each_ref()
        .map(|(key, kind, value)| (&**key, *kind, &**value));
    set(board, session, "displays", &to)
}

/// How large text is, in percent.
pub fn text(board: &impl Board, session: &Session) -> Option<f64> {
    let settings = Channel::read(board, session, DRAWS).ok()?;
    let dots = settings.text(DOTS).and_then(|d| d.parse::<f64>().ok());
    // -1: as the screen says of itself, which is taken for the usual.
    let dots = dots.filter(|d| *d > 0.0).unwrap_or(DOTS_USUAL);
    Some((dots / DOTS_USUAL * 100.0).round())
}

pub fn set_text(board: &impl Board, session: &Session, percent: u64) -> Answer {
    let dots = (percent * 96 + 50) / 100;
    set(board, session, DRAWS, &[(DOTS, "int", &dots.to_string())]).map(|()| Value::Null)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::board::{session, tests::Fake};

    /// A board with plain Pardus, somebody at it.
    pub fn open() -> Fake {
        Fake::default().on("show-seat", &["2"]).on(
            "show-session 2",
            &["Name=ogretmen
User=1000
Active=yes
Class=user
Desktop=xfce"],
        )
    }

    const RANDR: &str = "Screen 0: minimum 320 x 200, current 1920 x 1080, maximum 16384 x 16384
DP-1 connected primary 1920x1080+0+0 (normal left inverted right x axis y axis) 1430mm x 800mm
   3840x2160     60.00 +  30.00
   1920x1080     60.00*   59.94    50.00
   1920x1080i    60.00
   1280x720      60.00
   1024x768      75.03    60.00
HDMI-1 disconnected (normal left inverted right x axis y axis)
DP-2 disconnected (normal left inverted right x axis y axis)
  1920x1080 (0x4a) 148.500MHz";

    fn said(channel: &'static str) -> &'static str {
        match channel {
            "power" => {
                "/xfce4-power-manager/dpms-on-ac-off            60
/xfce4-power-manager/dpms-on-ac-sleep          20
/xfce4-power-manager/power-button-action       3"
            }
            "volman" => {
                "/autobrowse/enabled         true
/automount-drives/enabled   false"
            }
            _ => "",
        }
    }

    #[test]
    fn a_session_knows_its_desktop() {
        assert!(session(&open()).unwrap().xfce);
        assert!(!session(&Fake::on_screen("etapadmin", 1000)).unwrap().xfce);
        let whose = |desktop: &str, runs: &str| {
            let about = format!(
                "Name=a
User=1000
Active=yes
Class=user
Desktop={desktop}"
            );
            let board = Fake::default()
                .on("show-seat", &["2"])
                .on("show-session 2", &[&about])
                .on("pgrep -u 1000 -x xfce4-session", &[runs]);
            session(&board).unwrap().xfce
        };
        assert!(!whose("cinnamon", "812"));
        // The login screen's default is whichever the board has.
        assert!(whose("lightdm-xsession", "812"));
        assert!(!whose("lightdm-xsession", ""));
    }

    #[test]
    fn the_settings_are_told_in_the_pages_words() {
        let board = open()
            .on("-c xfce4-power-manager -lv", &[said("power")])
            .on("-c thunar-volman -lv", &[said("volman")]);
        let session = session(&board).unwrap();
        assert_eq!(
            advanced(&board, &session),
            json!({ "screen": 1200, "sleep": 0, "button": "ask", "notices": true, "stick": false })
        );
        let hung = open().on("xfconf-query", &["!no bus"]);
        let none = advanced(&hung, &session);
        assert!(none.as_object().unwrap().values().all(Value::is_null));
        let never = open()
            .on(
                "-c xfce4-power-manager -lv",
                &["/xfce4-power-manager/dpms-enabled  false
/xfce4-power-manager/inactivity-on-ac  30
/xfce4-power-manager/inactivity-sleep-mode-on-ac  2"],
            )
            .on("-c pardus-xfce-tweaks -lv", &["/blank-screen/timeout  0"]);
        let never = advanced(&never, &session);
        assert_eq!(
            (&never["screen"], &never["sleep"]),
            (&json!(0), &Value::Null)
        );
    }

    #[test]
    fn a_setting_never_leaves_the_screen_off_before_it_is_dark() {
        let board = open();
        let session = session(&board).unwrap();
        let set = |what: &str, to: Value| set_advanced(&board, &session, what, &to).unwrap();
        set("screen", json!(1800));
        let place = |part: &str| {
            let calls = board.calls.lock().unwrap();
            calls.iter().position(|c| c.contains(part)).unwrap()
        };
        let steps = [
            "dpms-on-ac-off -n -t uint -s 0",
            "dpms-on-ac-sleep -n -t uint -s 30",
            "dpms-on-ac-off -n -t uint -s 30",
            "dpms-enabled -n -t bool -s true",
        ];
        assert!(steps.map(place).is_sorted());
        assert_eq!(board.called("xset s 1800 600"), 1);
        assert_eq!(board.called("/blank-screen/timeout -n -t int -s 30"), 1);
        set("screen", json!(0));
        assert_eq!(board.called("dpms-enabled -n -t bool -s false"), 1);
        set("sleep", json!(3600));
        assert!(place("inactivity-sleep-mode-on-ac") < place("inactivity-on-ac -n -t uint -s 60"));
        set("button", json!("off"));
        assert_eq!(board.called("power-button-action -n -t uint -s 4"), 1);
        set("notices", json!(false));
        assert_eq!(board.called("/do-not-disturb -n -t bool -s true"), 1);
        set("stick", json!(true));
        assert_eq!(
            board.called("/automount-drives/enabled -n -t bool -s true"),
            1
        );
        set("stick", json!(false));
        assert_eq!(
            board.called("/automount-drives/enabled -n -t bool -s false"),
            0
        );
        assert_eq!(board.called("/autobrowse/enabled -n -t bool -s false"), 1);
        // A film and a presentation go on in the light.
        let film = open().on("HasInhibit", &["b true\n"]);
        let presents = "/xfce4-power-manager/presentation-mode  true";
        let shown = open().on("-c xfce4-power-manager -lv", &[presents]);
        for lit in [film, shown] {
            set_advanced(&lit, &session, "screen", &json!(1800)).unwrap();
            assert_eq!(lit.called("xset"), 0);
            assert_eq!(lit.called("/blank-screen/timeout -n -t int -s 30"), 1);
        }
    }

    #[test]
    fn the_one_screen_is_read() {
        let all = read_outputs(RANDR);
        assert_eq!(all.len(), 1);
        assert_eq!((&*all[0].name, all[0].turned), ("DP-1", 0));
        let board = open()
            .on("xrandr", &[RANDR])
            .on("-c xsettings", &["/Gdk/WindowScalingFactor  2"]);
        let session = session(&board).unwrap();
        let one = screen(&board, &session).unwrap();
        assert_eq!((&*one.now.mode, one.now.scale), ("1920x1080@60.00", 2.0));
        let best = one.modes.iter().find(|m| m.best).unwrap();
        assert_eq!((&*best.id, &*best.scales), ("3840x2160@60.00", &[1, 2][..]));
        assert_eq!(one.modes[2].scales, [1]);
        assert!(one.modes.iter().all(|m| m.id != "1920x1080i@60.00"));
        let turned = RANDR.replace("+0+0 (", "+0+0 left (");
        assert_eq!(read_outputs(&turned)[0].turned, 90);
        let two = RANDR.replace("HDMI-1 disconnected", "HDMI-1 connected");
        let two = open().on("xrandr", &[&two]);
        let Err(e) = screen(&two, &session) else {
            panic!("two screens");
        };
        assert_eq!(e.code, "ekran-cok");
    }

    #[test]
    fn a_picture_is_shown_and_kept_apart() {
        let board = open().on("xrandr --query", &[RANDR]);
        let session = session(&board).unwrap();
        let one = screen(&board, &session).unwrap();
        let new = Picture {
            mode: "1280x720@60.00".to_owned(),
            scale: 1.0,
        };
        draw(&board, &session, &one, &new, false).unwrap();
        assert_eq!(
            board.called("xrandr --output DP-1 --mode 1280x720 --rate 60.00"),
            1
        );
        assert_eq!(board.called("WindowScalingFactor -n -t int -s 1"), 1);
        assert_eq!(board.called("-c displays"), 0);
        draw(&board, &session, &one, &new, true).unwrap();
        assert_eq!(board.called("xrandr --output"), 1);
        for one in [
            "-p /Default/DP-1 -n -t string -s DP-1",
            "-p /Default/DP-1/Resolution -n -t string -s 1280x720",
            "-p /Default/DP-1/RefreshRate -n -t double -s 60.00",
        ] {
            assert_eq!(board.called(one), 1, "{one}");
        }
    }

    #[test]
    fn text_is_told_in_percent() {
        for (dots, percent) in [("96", 100.0), ("120", 125.0), ("-1", 100.0), ("", 100.0)] {
            let said = format!("/Xft/DPI   {dots}");
            let board = open().on("-c xsettings", &[&said]);
            let session = session(&board).unwrap();
            assert_eq!(text(&board, &session), Some(percent), "{dots}");
        }
        let board = open();
        set_text(&board, &session(&board).unwrap(), 125).unwrap();
        assert_eq!(board.called("/Xft/DPI -n -t int -s 120"), 1);
    }

    #[test]
    fn a_wallpaper_is_on_every_workspace() {
        let board = open()
            .on("xrandr", &[RANDR])
            .on("-c xfwm4", &["/general/workspace_count  2"])
            .on(
                "-c xfce4-desktop -lv",
                &[
                    "/backdrop/screen0/monitorDP-1/workspace0/last-image   /a b.png
/backdrop/screen0/monitorDP-1/workspace0/image-style  4",
                ],
            )
            .on("iste", &["[]"]);
        let session = session(&board).unwrap();
        let now = look(&board, &session, &json!([])).unwrap();
        assert_eq!(
            now,
            json!({ "uri": "file:///a%20b.png", "style": "scaled", "opens": [] })
        );
        set_look(&board, &session, "picture-uri", "file:///c%20d.png").unwrap();
        for n in [0, 1] {
            let one = format!("monitorDP-1/workspace{n}/last-image -n -t string -s /c d.png");
            assert_eq!(board.called(&one), 1);
        }
        assert_eq!(board.called("workspace2"), 0);
        set_look(&board, &session, "picture-options", "zoom").unwrap();
        assert_eq!(board.called("image-style -n -t int -s 5"), 2);
    }
}
