//! The picture: how many dots, how large things are drawn, and the warm
//! light of the evening. A new picture is tried first and goes back by itself
//! unless it is kept: nobody may be left with a screen they cannot read.

use std::{
    borrow::Cow,
    fs::{self, File},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime},
};

use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure, Session, as_user, desktop, session},
    login, xfce,
};

/// Told to the dashboard, which counts down.
const TRIED: Duration = Duration::from_secs(20);
/// The word that keeps it may be on its way.
const GRACE: Duration = Duration::from_secs(3);
const WARMTH: std::ops::RangeInclusive<u64> = 2500..=6500;
/// Warmth a board starts with, as Pardus has it.
const WARM: u64 = 5500;

/// How often the way back is tried once the dashboard is gone.
const LAST_TRIES: usize = 24;

/// The picture before one that is being tried, and until when. In a file, so
/// that a second dashboard, or the next one after a fall, knows of it too.
pub struct Trial {
    /// A restart takes it away, as it does the tried picture.
    file: Cow<'static, str>,
    /// XFCE writes the tried size of everything down at once, for its user:
    /// what was before has to stay as well, for each of them (D185).
    kept: Cow<'static, str>,
    /// The `until` of the one tried from here.
    mine: AtomicU64,
}

pub static TRIAL: Trial = Trial {
    file: Cow::Borrowed("/run/tahtapilot-ekran.json"),
    kept: Cow::Borrowed("/var/lib/tahtapilot-gorev/ekran"),
    mine: AtomicU64::new(0),
};

impl Trial {
    /// One at a time, over all dashboards.
    fn hold(&self) -> Result<File, Failure> {
        let path = format!("{}.lock", self.file);
        let lock = File::create(&path).and_then(|f| f.lock().map(|()| f));
        lock.map_err(|e| Failure::io(&e, path))
    }

    fn place(&self, session: &Session) -> PathBuf {
        if session.xfce {
            Path::new(&*self.kept).join(format!("{}.json", session.uid))
        } else {
            PathBuf::from(&*self.file)
        }
    }

    fn before(&self, session: &Session) -> Option<(Picture, u64)> {
        read_trial(&self.place(session))
    }

    /// Whether `when` holds for anybody's; else nobody is asked who is there.
    fn waits(&self, when: impl Fn(u64) -> bool) -> bool {
        let kept = fs::read_dir(&*self.kept).into_iter().flatten().flatten();
        let mut all = kept.map(|f| f.path()).chain([PathBuf::from(&*self.file)]);
        all.any(|file| read_trial(&file).is_some_and(|(_, until)| when(until)))
    }

    /// On the disk before the picture changes: the power may be cut then.
    fn write(&self, session: &Session, old: &Picture, until: u64) -> Result<(), Failure> {
        let text = json!({ "mode": old.mode, "scale": old.scale, "until": until });
        let file = self.place(session);
        login::write(&file, Some(&text.to_string()))?;
        settle(&file).map_err(|e| Failure::io(&e, file.display()))
    }

    fn over(&self, session: &Session) {
        let file = self.place(session);
        let _ = fs::remove_file(&file).and_then(|()| settle(&file));
    }
}

fn read_trial(file: &Path) -> Option<(Picture, u64)> {
    let said: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    let mode = said["mode"].as_str()?.to_owned();
    let scale = said["scale"].as_f64()?;
    Some((Picture { mode, scale }, said["until"].as_u64()?))
}

/// A name that came or went stays so after a power cut. Only Linux lets a
/// folder be opened for it.
fn settle(file: &Path) -> std::io::Result<()> {
    match file.parent() {
        Some(folder) if cfg!(unix) => File::open(folder)?.sync_all(),
        _ => Ok(()),
    }
}

/// Milliseconds since 1970.
fn now() -> u64 {
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    since.map_or(0, |s| u64::try_from(s.as_millis()).unwrap_or(u64::MAX))
}

fn time_to_answer() -> u64 {
    u64::try_from((TRIED + GRACE).as_millis()).unwrap_or(u64::MAX)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub mode: String,
    /// As the desktop says it, also one in between.
    pub scale: f64,
}

/// The one screen, as the desktop describes it.
pub struct Screen {
    /// Changes with every change; a request with an old one is refused.
    pub serial: u64,
    pub port: String,
    pub turned: u64,
    pub now: Picture,
    pub modes: Vec<Mode>,
}

impl Screen {
    /// Drawn larger still, windows no longer fit the screen.
    pub fn fits(high: u64, scale: u64) -> bool {
        high / scale >= 700
    }
}

pub struct Mode {
    pub id: String,
    pub wide: u64,
    pub high: u64,
    pub rate: f64,
    pub scales: Vec<u64>,
    /// The size the screen is made for.
    pub best: bool,
}

pub fn answer(board: &impl Board, trial: &Trial, what: &str, with: &Value) -> Answer {
    let session = session(board)?;
    match what {
        "try" => try_one(board, trial, &session, with),
        "keep" => keep(board, trial, &session),
        "back" => back(board, trial, |_| true).map(|()| Value::Null),
        "text" => {
            let size = with["size"].as_u64().filter(|s| (80..=200).contains(s));
            let size = size.ok_or_else(|| Failure::wrong("size"))?;
            if session.xfce {
                return xfce::set_text(board, &session, size);
            }
            let size = format!("{}.{:02}", size / 100, size % 100);
            let key = [INTERFACE, "text-scaling-factor", &size];
            as_user(board, &session, &[&["gsettings", "set"], &key[..]].concat())?;
            Ok(Value::Null)
        }
        "night" => {
            let on = with["on"].as_bool().ok_or_else(|| Failure::wrong("on"))?;
            let warmth = with["warmth"].as_u64().filter(|w| WARMTH.contains(w));
            let warmth = warmth.ok_or_else(|| Failure::wrong("warmth"))?;
            set_night(board, &session, on, &warmth.to_string())
        }
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

/// What the settings page shows.
pub fn read(board: &impl Board, session: &Session) -> Value {
    let picture = look(board, session).ok().map(|s| {
        let sizes = sizes(&s);
        let modes: Vec<Value> = sizes
            .iter()
            .map(|m| json!({ "id": m.id, "wide": m.wide, "high": m.high, "scales": m.scales }))
            .collect();
        let now = s.modes.iter().find(|m| m.id == s.now.mode);
        json!({
            // The same size at another rate is the same choice.
            "mode": now.and_then(|n| sizes.iter().find(|m| (m.wide, m.high) == (n.wide, n.high))).map(|m| &m.id),
            "scale": whole(s.now.scale),
            "modes": modes,
        })
    });
    let text = if session.xfce {
        xfce::text(board, session)
    } else {
        let ask = ["gsettings", "get", INTERFACE, "text-scaling-factor"];
        let said = as_user(board, session, &ask).ok();
        let said = said.and_then(|t| t.parse::<f64>().ok());
        said.map(|t| (t * 100.0).round())
    };
    let night = as_user(board, session, &["sh", "-c", NIGHT_GET]).ok();
    json!({ "picture": picture, "text": text, "night": night.map(|n| night_now(&n)) })
}

const INTERFACE: &str = "org.cinnamon.desktop.interface";

/// Pardus' own night light program keeps its choice here and puts it back at
/// every login. Run as the user: what is in their folders is theirs.
const NIGHT_GET: &str = "command -v redshift >/dev/null || exit 1; \
    timeout 5 head -c 4096 \"$(getent passwd \"$(id -u)\" | cut -d: -f6)/.config/pardus/pardus-night-light/settings.ini\" 2>/dev/null; true";
const NIGHT_SET: &str = "d=\"$(getent passwd \"$(id -u)\" | cut -d: -f6)/.config/pardus/pardus-night-light\"; \
    mkdir -p \"$d\" && printf '[Main]\\nstatus = %s\\ntemp = %s\\nautostart = True\\n\\n' \"$1\" \"$2\" > \"$d/settings.ini\" || exit 1; \
    if [ \"$1\" = True ]; then exec redshift -P -O \"$2\"; else exec redshift -x; fi";

/// On or off, as warm as it was.
pub fn night(board: &impl Board, session: &Session, on: bool) -> Answer {
    let was = as_user(board, session, &["sh", "-c", NIGHT_GET])?;
    let warmth = night_now(&was)["warmth"].to_string();
    set_night(board, session, on, &warmth)
}

fn set_night(board: &impl Board, session: &Session, on: bool, warmth: &str) -> Answer {
    let on = if on { "True" } else { "False" };
    let command = ["sh", "-c", NIGHT_SET, "sh", on, warmth];
    as_user(board, session, &command).map(|_| Value::Null)
}

fn night_now(file: &str) -> Value {
    let value = |key: &str| {
        let mut lines = file.lines().filter_map(|l| l.split_once('='));
        lines.find_map(|(k, v)| (k.trim() == key).then(|| v.trim()))
    };
    let warmth = value("temp").and_then(|t| t.parse().ok());
    let warmth = warmth.filter(|w| WARMTH.contains(w)).unwrap_or(WARM);
    json!({ "on": value("status") == Some("True"), "warmth": warmth })
}

fn try_one(board: &impl Board, trial: &Trial, session: &Session, with: &Value) -> Answer {
    // The login screen is over it: nobody sees what they would keep.
    if !session.active {
        return Err(Failure::new("kilitli", ""));
    }
    let _held = trial.hold()?;
    let screen = look(board, session)?;
    let scale = u8::try_from(with["scale"].as_u64().unwrap_or_default()).unwrap_or_default();
    let new = Picture {
        mode: with["mode"].as_str().unwrap_or_default().to_owned(),
        scale: scale.into(),
    };
    let known = |m: &Mode| m.id == new.mode && m.scales.contains(&scale.into());
    if !screen.modes.iter().any(known) {
        return Err(Failure::wrong("mode"));
    }
    // A second try goes back to what was there before the first.
    let old = trial
        .before(session)
        .map_or_else(|| screen.now.clone(), |(p, _)| p);
    // First: a picture that fails half way goes back too.
    let until = now() + time_to_answer();
    trial.write(session, &old, until)?;
    trial.mine.store(until, Ordering::Relaxed);
    draw(board, session, &screen, &new, false)?;
    Ok(json!({ "seconds": TRIED.as_secs() }))
}

fn keep(board: &impl Board, trial: &Trial, session: &Session) -> Answer {
    let _held = trial.hold()?;
    if trial.before(session).is_none() {
        return Err(Failure::new("geri-dondu", ""));
    }
    let screen = look(board, session)?;
    let now = screen.now.clone();
    draw(board, session, &screen, &now, true)?;
    if session.xfce {
        trial.over(session);
        return Ok(Value::Null);
    }
    // The desktop asks at the board whether to keep it; the answer is here.
    let yes = "(imports.ui.main.wm._cinnamonwm.complete_display_change(true), true)";
    desktop(board, session, yes)?;
    trial.over(session);
    board.sleep(Duration::from_secs(1));
    let question = ["pkill", "-f", "cinnamon-display-changes-dialog"];
    let _ = as_user(board, session, &question);
    Ok(Value::Null)
}

/// Puts the picture before the trial back when `when` says so. What another
/// user of XFCE tried waits for them.
fn back(board: &impl Board, trial: &Trial, when: impl Fn(u64) -> bool) -> Result<(), Failure> {
    if !trial.waits(&when) {
        return Ok(());
    }
    let _held = trial.hold()?;
    let session = session(board)?;
    // Another dashboard may have been here first.
    let Some((old, _)) = trial.before(&session).filter(|(_, until)| when(*until)) else {
        return Ok(());
    };
    let screen = look(board, &session)?;
    draw(board, &session, &screen, &old, false)?;
    trial.over(&session);
    Ok(())
}

/// Asked every few seconds.
pub fn overdue(board: &impl Board, trial: &Trial) {
    // Tried again the next time when it fails. A clock set back does not
    // make it longer.
    let left = |until: u64| until.saturating_sub(now());
    let _ = back(board, trial, |until| {
        left(until) == 0 || left(until) > time_to_answer()
    });
}

/// The dashboard is gone: nobody will keep what was tried from it.
pub fn end(board: &impl Board, trial: &Trial) {
    let mine = trial.mine.load(Ordering::Relaxed);
    for _ in 0..LAST_TRIES {
        if back(board, trial, |until| until == mine).is_ok() {
            return;
        }
        // The desktop may be busy.
        board.sleep(Duration::from_secs(5));
    }
}

const DISPLAYS: [&str; 3] = [
    "org.cinnamon.Muffin.DisplayConfig",
    "/org/cinnamon/Muffin/DisplayConfig",
    "org.cinnamon.Muffin.DisplayConfig",
];

fn look(board: &impl Board, session: &Session) -> Result<Screen, Failure> {
    if session.xfce {
        return xfce::screen(board, session);
    }
    let call = ["busctl", "--user", "--json=short", "call"];
    let args = [&call[..], &DISPLAYS, &["GetCurrentState"]].concat();
    let said = as_user(board, session, &args)?;
    let said: Value =
        serde_json::from_str(&said).map_err(|e| Failure::new("masaustu", e.to_string()))?;
    screen(&said["data"]).ok_or_else(|| Failure::new("ekran-cok", ""))
}

/// Nothing when there is not exactly one screen: a projector beside it is
/// arranged at the board.
fn screen(data: &Value) -> Option<Screen> {
    let ([monitor], [drawn]) = (&data[1].as_array()?[..], &data[2].as_array()?[..]) else {
        return None;
    };
    let mut now = None;
    let mut modes = Vec::new();
    for m in monitor[1].as_array()? {
        let id = m[0].as_str()?.to_owned();
        if m[6]["is-current"]["data"] == true {
            now = Some(id.clone());
        }
        let high = m[2].as_u64()?;
        let scales = m[5].as_array()?.iter().filter_map(Value::as_f64);
        let fits = |scale: &u64| Screen::fits(high, *scale);
        modes.push(Mode {
            id,
            wide: m[1].as_u64()?,
            high,
            rate: m[3].as_f64()?,
            scales: scales.filter_map(whole).filter(fits).collect(),
            best: m[6]["is-preferred"]["data"] == true,
        });
    }
    Some(Screen {
        serial: data[0].as_u64()?,
        port: monitor[0][0].as_str()?.to_owned(),
        turned: drawn[3].as_u64()?,
        now: Picture {
            mode: now?,
            scale: drawn[2].as_f64()?,
        },
        modes,
    })
}

/// In between, the desktop draws everything blurred.
fn whole(scale: f64) -> Option<u64> {
    (1..=3_u8)
        .find(|n| (scale - f64::from(*n)).abs() < 0.01)
        .map(u64::from)
}

/// Every size once, at the rate nearest to 60, in the shape of the screen.
fn sizes(screen: &Screen) -> Vec<&Mode> {
    let most = |m: &&Mode| (m.best, m.wide * m.high);
    let Some(most) = screen.modes.iter().max_by_key(most) else {
        return Vec::new();
    };
    let mut all: Vec<&Mode> = screen
        .modes
        .iter()
        .filter(|m| m.wide * most.high == m.high * most.wide && m.wide >= 1280)
        .collect();
    let off = |m: &Mode| (m.rate - 60.0).abs();
    all.sort_by(|a, b| b.wide.cmp(&a.wide).then(off(a).total_cmp(&off(b))));
    all.dedup_by_key(|m| m.wide);
    all
}

fn draw(
    board: &impl Board,
    session: &Session,
    screen: &Screen,
    new: &Picture,
    keep: bool,
) -> Result<(), Failure> {
    if session.xfce {
        xfce::draw(board, session, screen, new, keep)?;
    } else {
        muffin(board, session, screen, new, keep)?;
    }
    // The warm light belongs to the picture that is gone.
    if !keep {
        let night = as_user(board, session, &["sh", "-c", NIGHT_GET]);
        let night = night.map_or(Value::Null, |n| night_now(&n));
        if night["on"] == true {
            let warmth = night["warmth"].to_string();
            let args = ["timeout", "5", "redshift", "-P", "-O", &warmth];
            let _ = as_user(board, session, &args);
        }
    }
    Ok(())
}

/// Cinnamon's own part that draws it.
fn muffin(
    board: &impl Board,
    session: &Session,
    screen: &Screen,
    new: &Picture,
    keep: bool,
) -> Result<(), Failure> {
    let (serial, turned) = (screen.serial.to_string(), screen.turned.to_string());
    let scale = new.scale.to_string();
    let how = if keep { "2" } else { "1" };
    let args = [
        &["busctl", "--user", "call"][..],
        &DISPLAYS,
        &["ApplyMonitorsConfig", "uua(iiduba(ssa{sv}))a{sv}"],
        // One picture, at the corner, on one screen, without extras.
        &[&serial, how, "1", "0", "0", &scale, &turned, "true"],
        &["1", &screen.port, &new.mode, "0", "0"],
    ]
    .concat();
    as_user(board, session, &args).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    fn state(serial: u64, now: &str) -> String {
        let mode = |id: &str, wide: u64, high: u64, rate: f64, scales: &[f64]| {
            let about = if id == now {
                json!({"is-current": {"type": "b", "data": true}})
            } else {
                json!({})
            };
            json!([id, wide, high, rate, 2.0, scales, about])
        };
        let modes = [
            mode("4k@60", 3840, 2160, 60.0, &[1.0, 1.25, 2.0, 2.2]),
            mode("4k@30", 3840, 2160, 30.0, &[1.0, 2.0]),
            mode("hd@120", 1920, 1080, 120.0, &[1.0]),
            mode("hd@59.94", 1920, 1080, 59.94, &[1.0, 2.0]),
            mode("old@60", 1024, 768, 60.0, &[1.0]),
        ];
        json!({"type": "…", "data": [serial,
            [[["HDMI-1", "HEC", "Product-UHD", "1"], modes, {}]],
            [[0, 0, if now.starts_with("4k") { 2.0 } else { 1.0 }, 0, true, [["HDMI-1"]], {}]], {}]})
        .to_string()
    }

    fn open() -> Fake {
        Fake::on_screen("etapadmin", 1000)
            .on(
                "GetCurrentState",
                &[&state(2, "4k@60"), &state(3, "hd@59.94")],
            )
            .on("Eval", &["(true, '\"true\"')"])
    }

    /// The folder goes away with it.
    fn none() -> (tempfile::TempDir, Trial) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("ekran.json").display().to_string();
        let trial = other(&file);
        (dir, trial)
    }

    /// A second dashboard on the same board.
    fn other(file: &str) -> Trial {
        Trial {
            file: Cow::Owned(file.to_owned()),
            kept: Cow::Owned(format!("{file}.kept")),
            mine: AtomicU64::new(0),
        }
    }

    /// Who is at the board of [`open`].
    fn who() -> Session {
        session(&open()).unwrap()
    }

    const TRY: &str = "ApplyMonitorsConfig";

    const HD: &str = "1 1 0 0 1 0 true 1 HDMI-1 hd@59.94 0 0";
    const FOUR: &str = "1 1 0 0 2 0 true 1 HDMI-1 4k@60 0 0";

    #[test]
    fn every_size_is_offered_once() {
        let board = Fake::logged_in()
            .on("GetCurrentState", &[&state(2, "4k@30")])
            .on("gsettings", &["1.25"])
            .on("getent", &["[Main]\nstatus = True\ntemp = 4000"]);
        let all = read(&board, &session(&board).unwrap());
        assert_eq!(
            all["picture"],
            json!({"mode": "4k@60", "scale": 2, "modes": [
                {"id": "4k@60", "wide": 3840, "high": 2160, "scales": [1, 2]},
                {"id": "hd@59.94", "wide": 1920, "high": 1080, "scales": [1]},
            ]})
        );
        assert_eq!(all["text"], 125.0);
        assert_eq!(all["night"], json!({"on": true, "warmth": 4000}));
        assert_eq!(night_now(""), json!({"on": false, "warmth": 5500}));
    }

    #[test]
    fn a_tried_picture_goes_back_by_itself() {
        let (board, (_dir, trial)) = (open(), none());
        let with = json!({"mode": "hd@59.94", "scale": 1});
        let said = answer(&board, &trial, "try", &with).unwrap();
        assert_eq!(said["seconds"], 20);
        assert_eq!(board.called(&format!("2 {HD}")), 1);
        // Not yet.
        overdue(&board, &trial);
        assert_eq!(board.called(FOUR), 0);
        let (old, _) = trial.before(&who()).unwrap();
        trial.write(&who(), &old, now()).unwrap();
        overdue(&board, &trial);
        assert_eq!(board.called(&format!("3 {FOUR}")), 1);
        // Once, and too late to keep it.
        end(&board, &trial);
        assert_eq!(board.called(FOUR), 1);
        let late = answer(&board, &trial, "keep", &Value::Null);
        assert_eq!(late.unwrap_err().code, "geri-dondu");
    }

    #[test]
    fn the_first_picture_comes_back_whoever_tried() {
        let (board, (_dir, trial)) = (open(), none());
        let with = json!({"mode": "hd@59.94", "scale": 1});
        answer(&board, &trial, "try", &with).unwrap();
        // The line fell silently; a new dashboard tries once more.
        let second = other(&trial.file);
        answer(&board, &second, "try", &with).unwrap();
        let (old, _) = second.before(&who()).unwrap();
        assert_eq!(old.mode, "4k@60");
        let until = second.mine.load(Ordering::Relaxed) + 1;
        second.write(&who(), &old, until).unwrap();
        second.mine.store(until, Ordering::Relaxed);
        // The first one's end does not touch the second one's trial.
        end(&board, &trial);
        assert_eq!(board.called(FOUR), 0);
        end(&board, &second);
        assert_eq!(board.called(&format!("3 {FOUR}")), 1);
        assert!(second.before(&who()).is_none());
    }

    #[test]
    fn a_busy_desktop_is_asked_again() {
        let (board, (_dir, trial)) = (open().on(TRY, &["", "!busy", "!busy", ""]), none());
        let with = json!({"mode": "hd@59.94", "scale": 1});
        answer(&board, &trial, "try", &with).unwrap();
        end(&board, &trial);
        assert_eq!(board.called(FOUR), 3);
        assert!(trial.before(&who()).is_none());
    }

    #[test]
    fn a_scale_in_between_comes_back_as_it_was() {
        let between = state(2, "4k@60").replace("[0,0,2.0,", "[0,0,1.25,");
        let board = Fake::on_screen("etapadmin", 1000).on("GetCurrentState", &[&between]);
        let (_dir, trial) = none();
        let shown = read(&board, &session(&board).unwrap());
        assert_eq!(shown["picture"]["scale"], Value::Null);
        let with = json!({"mode": "4k@60", "scale": 2});
        answer(&board, &trial, "try", &with).unwrap();
        end(&board, &trial);
        assert_eq!(board.called("2 1 1 0 0 1.25 0 true 1 HDMI-1 4k@60 0 0"), 1);
    }

    #[test]
    fn a_kept_picture_stays() {
        let (board, (_dir, trial)) = (open(), none());
        let with = json!({"mode": "hd@59.94", "scale": 1});
        answer(&board, &trial, "try", &with).unwrap();
        answer(&board, &trial, "keep", &Value::Null).unwrap();
        assert_eq!(board.called("3 2 1 0 0 1 0 true 1 HDMI-1 hd@59.94"), 1);
        assert_eq!(board.called("complete_display_change(true)"), 1);
        end(&board, &trial);
        assert_eq!(board.called(FOUR), 0);
    }

    #[test]
    fn plain_pardus_tries_a_picture_without_cinnamon() {
        const HD: &str = "--mode 1920x1080 --rate 60.00";
        const FOUR: &str = "--mode 3840x2160 --rate 60.00";
        let shows = |four: &str, hd: &str| {
            format!(
                "DP-1 connected primary 1x1+0+0 (normal) 1430mm x 800mm
   3840x2160  60.00{four}
   1920x1080  60.00{hd}"
            )
        };
        let board = || {
            let said = [shows("*", ""), shows("", "*")];
            xfce::tests::open().on("xrandr --query", &[&said[0], &said[1]])
        };
        let with = json!({"mode": "1920x1080@60.00", "scale": 1});
        let (tried, (_dir, trial)) = (board(), none());
        answer(&tried, &trial, "try", &with).unwrap();
        assert_eq!((tried.called(HD), tried.called(FOUR)), (1, 0));
        // It outlives a restart, and is that user's alone.
        assert!(!Path::new(&*trial.file).exists());
        assert!(trial.waits(|_| true) && trial.before(&who()).is_none());
        for user in [
            "Name=baska\nUser=1001\nDesktop=xfce",
            "Name=baska\nUser=1000",
        ] {
            let about = format!("{user}\nActive=yes\nClass=user");
            let another = Fake::default()
                .on("show-seat", &["3"])
                .on("show-session 3", &[&about])
                .on("xrandr --query", &[&shows("", "*")]);
            end(&another, &trial);
            assert_eq!(another.called("--mode") + another.called("gdbus"), 0);
        }
        end(&tried, &trial);
        assert_eq!((tried.called(HD), tried.called(FOUR)), (1, 1));
        assert!(!trial.waits(|_| true));
        let (kept, (_dir, trial)) = (board(), none());
        answer(&kept, &trial, "try", &with).unwrap();
        answer(&kept, &trial, "keep", &Value::Null).unwrap();
        let stored = "/Default/DP-1/Resolution -n -t string -s 1920x1080";
        assert_eq!(kept.called(stored), 1);
        end(&kept, &trial);
        assert_eq!(kept.called(FOUR), 0);
        for board in [tried, kept] {
            assert_eq!(board.called("gdbus") + board.called("busctl"), 0);
        }
    }

    #[test]
    fn what_the_screen_cannot_show_is_not_tried() {
        let (board, (_dir, trial)) = (open(), none());
        for with in [
            json!({"mode": "hd@59.94", "scale": 2}),
            json!({"mode": "8k", "scale": 1}),
            Value::Null,
        ] {
            let said = answer(&board, &trial, "try", &with);
            assert_eq!(said.unwrap_err().code, "istek");
        }
        let locked = Fake::logged_in();
        let with = json!({"mode": "4k@60", "scale": 2});
        let said = answer(&locked, &trial, "try", &with);
        assert_eq!(said.unwrap_err().code, "kilitli");
        assert_eq!(board.called("Apply") + locked.called("Apply"), 0);
        assert!(screen(&json!([1, [[], []], [[]]])).is_none());
    }

    #[test]
    fn text_and_night_light_have_limits() {
        let (board, (_dir, trial)) = (open(), none());
        answer(&board, &trial, "text", &json!({"size": 105})).unwrap();
        assert_eq!(board.called("text-scaling-factor 1.05"), 1);
        answer(
            &board,
            &trial,
            "night",
            &json!({"on": true, "warmth": 4000}),
        )
        .unwrap();
        assert_eq!(board.called("sh True 4000"), 1);
        for (what, with) in [
            ("text", json!({"size": 900})),
            ("night", json!({"on": true, "warmth": 100})),
            ("night", json!({"warmth": 4000})),
        ] {
            assert_eq!(
                answer(&board, &trial, what, &with).unwrap_err().code,
                "istek"
            );
        }
    }
}
