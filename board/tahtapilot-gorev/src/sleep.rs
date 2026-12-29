//! The board put to sleep instead of switched off (ADR 0061): a board that is
//! off hears no packet over its USB network adapter, one that sleeps does.
//!
//! Pardus forbids sleep since 2026-10. It stays forbidden until this very
//! board has slept and come back with its devices and its network; from then
//! on its own power button puts it to sleep too. A board that twice in a row
//! had to be started again instead of waking gets its old button back.

use std::{
    fs::{self, File},
    io::Write as _,
    path::{Path, PathBuf},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Board, prepare, read, write};

const NAME: &str = "sleep";
const OWN: &str = "/opt/tahtapilot/bin/tahtapilot-gorev";
const ALLOW: &str =
    "# TahtaPilot: this board has slept and woken (ADR 0061).\n[Sleep]\nAllowSuspend=yes\n";
const KEY: &str = "# TahtaPilot: the power button puts the board to sleep (ADR 0061).\n[Login]\nHandlePowerKey=suspend\n";
const POWER: [&str; 2] = ["org.cinnamon.settings-daemon.plugins.power", "button-power"];
/// Once may have been the mains.
const MISSES: u8 = 2;
/// How long devices and network may take to come back.
const BACK_WITHIN: Duration = Duration::from_secs(40);
const LOOK_EVERY: Duration = Duration::from_secs(2);

/// Where the board keeps them; elsewhere in the tests.
pub struct Places {
    home: PathBuf,
    /// Sleep is allowed for good, and only for this once.
    allow: PathBuf,
    once: PathBuf,
    /// The button at the login screen; also tells `button` what is wanted.
    key: PathBuf,
    /// In an account's own folder: its button was changed by us.
    ours: PathBuf,
    sys: PathBuf,
}

impl Places {
    pub fn real(home: &Path) -> Self {
        Self::at(home, Path::new("/"))
    }

    fn at(home: &Path, root: &Path) -> Self {
        let allow = "systemd/sleep.conf.d/90-tahtapilot-uyku.conf";
        Self {
            home: home.to_owned(),
            allow: root.join("etc").join(allow),
            once: root.join("run").join(allow),
            key: root.join("etc/systemd/logind.conf.d/90-tahtapilot-uyku.conf"),
            ours: home.join(".local/state/tahtapilot-dugme"),
            sys: root.join("sys"),
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct State {
    /// It has slept and come back whole.
    proved: bool,
    /// The owner wants another thing of the button.
    other: bool,
    /// Asleep, or never woken.
    sleeping: bool,
    missed: u8,
    /// How often the kernel had slept before.
    slept: u64,
    /// The devices and networks it had then.
    had: Vec<String>,
    /// Those that did not come back from a sleep since the last start.
    lost: Vec<String>,
}

fn state(at: &Places) -> State {
    serde_json::from_value(read(&at.home, NAME)).unwrap_or_default()
}

fn keep(at: &Places, state: &State) -> Result<(), String> {
    fs::create_dir_all(&at.home).map_err(|e| format!("{}: {e}", at.home.display()))?;
    write(&at.home.join(format!("{NAME}.json")), state)
}

/// Held only while the state is changed, never while something is waited for.
fn alone(at: &Places) -> Result<File, String> {
    let file = at.home.join(format!("{NAME}.lock"));
    let said = |e: std::io::Error| format!("{}: {e}", file.display());
    fs::create_dir_all(&at.home).map_err(said)?;
    let lock = File::create(&file).map_err(said)?;
    lock.lock().map_err(said)?;
    Ok(lock)
}

pub fn status(home: &Path) -> Value {
    let state = state(&Places::real(home));
    json!({ "proved": state.proved, "button": state.proved && !state.other, "missed": state.missed })
}

/// Puts the board to sleep, also where nobody has seen it wake yet.
pub fn start(board: &impl Board, at: &Places) -> Result<(), String> {
    if !allowed(board)? {
        put(&at.once, ALLOW)?;
    }
    let asleep = board.run("systemctl", &["suspend"]);
    if asleep.is_err() {
        gone(&at.once)?;
    }
    asleep.map(drop)
}

fn allowed(board: &impl Board) -> Result<bool, String> {
    let ask = [
        "call",
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
        "CanSuspend",
    ];
    // `s "yes"`, or `s "challenge"` for somebody who is not at the screen.
    let said = board.run("busctl", &ask)?;
    Ok(said.contains("yes") || said.contains("challenge"))
}

/// Just before it sleeps, whoever asked for it.
pub fn before(at: &Places) -> Result<(), String> {
    let _alone = alone(at)?;
    let mut state = state(at);
    state.sleeping = true;
    state.slept = slept(at);
    // What an earlier sleep has lost is still missed: a second one without it
    // proves nothing.
    let now = there(at);
    let lost = without(&state.lost, now.clone());
    state.had = [now, lost].concat();
    keep(at, &state)
}

/// Awake again.
pub fn after(board: &impl Board, at: &Places) -> Result<(), String> {
    // It was for this once; whoever asks again gets it again.
    gone(&at.once)?;
    let (state, slept) = {
        let _alone = alone(at)?;
        let mut state = state(at);
        state.sleeping = false;
        let slept = slept(at) > state.slept;
        if slept {
            state.missed = 0;
        } else {
            // A button that puts nothing to sleep is no button.
            miss(&mut state);
        }
        keep(at, &state)?;
        (state, slept)
    };
    if !slept {
        println!("sleep: did not sleep, {} in a row", state.missed);
        return apply(board, at, &state);
    }
    // Its connections are from before; nobody would notice for a while.
    let again = board.run("systemctl", &["try-restart", "tahtapilotd.service"]);
    // A board that has proven itself keeps nobody waiting for a stick that
    // was pulled out in the night.
    if !state.proved {
        let missing = back(board, at, &state.had);
        println!("sleep: awake, missing {missing:?}");
        let state = {
            let _alone = alone(at)?;
            let mut now = self::state(at);
            now.proved = missing.is_empty();
            now.lost = missing;
            keep(at, &now)?;
            now
        };
        apply(board, at, &state)?;
    }
    again.map(drop)
}

/// Once more it did not go as it should; too often, and it is as before.
fn miss(state: &mut State) {
    state.missed = state.missed.saturating_add(1);
    state.proved &= state.missed < MISSES;
}

/// What has not come back, once there is nothing left to wait for. A device
/// about to go may still be there at the first look, so two must agree.
fn back(board: &impl Board, at: &Places, had: &[String]) -> Vec<String> {
    let mut waited = Duration::ZERO;
    let mut whole = 0;
    loop {
        board.sleep(LOOK_EVERY);
        waited += LOOK_EVERY;
        let missing = without(had, there(at));
        whole = if missing.is_empty() { whole + 1 } else { 0 };
        if whole == 2 || waited >= BACK_WITHIN {
            return missing;
        }
    }
}

/// Of `all` those that are not in `now`; two of a kind are two.
fn without(all: &[String], mut now: Vec<String>) -> Vec<String> {
    let mut gone = all.to_vec();
    gone.retain(|one| {
        let found = now.iter().position(|n| n == one);
        found.map(|found| now.swap_remove(found)).is_none()
    });
    gone
}

/// At the start of the board: one that was asleep has not woken.
pub fn boot(board: &impl Board, at: &Places) -> Result<(), String> {
    let state = {
        let _alone = alone(at)?;
        let mut state = state(at);
        state.lost.clear();
        if state.sleeping {
            state.sleeping = false;
            miss(&mut state);
            println!("sleep: never woke, {} in a row", state.missed);
        }
        keep(at, &state)?;
        state
    };
    // Also where the mains went away before everything was written.
    apply(board, at, &state)
}

/// The owner chose what the button does.
pub fn choose(board: &impl Board, at: &Places, sleep: bool) -> Result<(), String> {
    let state = {
        let _alone = alone(at)?;
        let mut state = state(at);
        state.other = !sleep;
        keep(at, &state)?;
        state
    };
    apply(board, at, &state)
}

/// The board as its state says; changes nothing where it already is.
fn apply(board: &impl Board, at: &Places, state: &State) -> Result<(), String> {
    let set = |file: &Path, on: bool, words: &str| {
        let is = fs::read_to_string(file).ok();
        if is.as_deref() == on.then_some(words) {
            return Ok(false);
        }
        if on { put(file, words) } else { gone(file) }.map(|()| true)
    };
    let allow = set(&at.allow, state.proved, ALLOW)?;
    let key = set(&at.key, state.proved && !state.other, KEY)?;
    if !allow && !key {
        return Ok(());
    }
    // It reads its settings again and ends no session.
    let again = [
        "kill",
        "--kill-whom=main",
        "--signal=HUP",
        "systemd-logind.service",
    ];
    board.run("systemctl", &again)?;
    // Other accounts get theirs when they log in.
    if let Ok(Some(session)) = prepare::session(board) {
        prepare::as_user(board, &session, &[OWN, "button"])?;
    }
    Ok(())
}

/// In an account's own session: "off" becomes sleep where the board sleeps
/// well, and only what was changed here is ever changed back.
pub fn button(board: &impl Board, at: &Places) -> Result<(), String> {
    let now = board.run("gsettings", &["get", POWER[0], POWER[1]])?;
    let (wanted, ours) = (at.key.exists(), at.ours.exists());
    match now.trim().trim_matches('\'') {
        // With the mark, the account has chosen "off" again since.
        "shutdown" if wanted && !ours && allowed(board)? => button_sleeps(board, at),
        "suspend" if !wanted && ours => {
            set(board, "shutdown")?;
            gone(&at.ours)
        }
        _ if !wanted => gone(&at.ours),
        _ => Ok(()),
    }
}

/// The owner chose sleep for this account, whatever its button did before: that
/// too is taken back from a board that no longer wakes.
pub fn button_sleeps(board: &impl Board, at: &Places) -> Result<(), String> {
    put(&at.ours, "")?;
    set(board, "suspend").inspect_err(|_| drop(gone(&at.ours)))
}

fn set(board: &impl Board, new: &str) -> Result<(), String> {
    let args = ["set", POWER[0], POWER[1], new];
    board.run("gsettings", &args).map(drop)
}

/// Whole or not at all, also when the mains go away; everybody may read it.
fn put(file: &Path, text: &str) -> Result<(), String> {
    let said = |e: std::io::Error| format!("{}: {e}", file.display());
    let folder = file.parent().unwrap_or(file);
    fs::create_dir_all(folder).map_err(said)?;
    // Without `.conf` at its end nobody reads it before it is whole.
    let new = file.with_extension("yeni");
    let mut how = File::options();
    how.write(true).create(true).truncate(true);
    // The whole program is built on Windows too, for its tests.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o644);
    let mut to = how.open(&new).map_err(said)?;
    to.write_all(text.as_bytes()).map_err(said)?;
    to.sync_all().map_err(said)?;
    fs::rename(&new, file).map_err(said)?;
    // Only Linux lets a folder be opened for it.
    #[cfg(unix)]
    File::open(folder)
        .and_then(|f| f.sync_all())
        .map_err(said)?;
    Ok(())
}

fn gone(file: &Path) -> Result<(), String> {
    match fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("{}: {e}", file.display()))
        }
        _ => Ok(()),
    }
}

fn text(file: &Path) -> String {
    let said = fs::read_to_string(file).unwrap_or_default();
    said.trim().to_owned()
}

fn slept(at: &Places) -> u64 {
    let count = text(&at.sys.join("power/suspend_stats/success"));
    count.parse().unwrap_or(0)
}

fn inside(folder: &Path) -> Vec<PathBuf> {
    let all = fs::read_dir(folder).into_iter().flatten();
    all.filter_map(Result::ok).map(|e| e.path()).collect()
}

/// The makers' numbers of everything on USB, the touch screen and the network
/// adapter among them, and the network cards that are connected.
fn there(at: &Places) -> Vec<String> {
    let usb = inside(&at.sys.join("bus/usb/devices")).into_iter();
    let usb = usb.filter(|d| d.join("idVendor").exists()).map(|d| {
        let (maker, thing) = (text(&d.join("idVendor")), text(&d.join("idProduct")));
        format!("{maker}:{thing}")
    });
    let nets = inside(&at.sys.join("class/net")).into_iter();
    let nets = nets
        .filter(|n| n.join("device").exists() && text(&n.join("carrier")) == "1")
        .filter_map(|n| Some(n.file_name()?.to_string_lossy().into_owned()));
    usb.chain(nets).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{prepare::tests, tests::Fake};

    fn board() -> Fake {
        tests::board().on("/proc/uptime", &["90000.10 1.0"])
    }

    struct Made {
        dir: tempfile::TempDir,
        at: Places,
    }

    fn made() -> Made {
        let dir = tempfile::tempdir().unwrap();
        let at = Places::at(&dir.path().join("home"), dir.path());
        let made = Made { dir, at };
        made.device("3-7.3", "0bda:8152");
        made.device("3-2", "1ff7:0f32");
        made.set("sys/class/net/enx1/carrier", "1\n");
        made.set("sys/class/net/enx1/device/x", "");
        made.set("sys/class/net/docker0/carrier", "1\n");
        made.slept(3);
        made
    }

    impl Made {
        fn set(&self, file: &str, text: &str) {
            put(&self.dir.path().join(file), text).unwrap();
        }

        fn device(&self, name: &str, id: &str) {
            let (vendor, product) = id.split_once(':').unwrap();
            self.set(&format!("sys/bus/usb/devices/{name}/idVendor"), vendor);
            self.set(&format!("sys/bus/usb/devices/{name}/idProduct"), product);
        }

        fn slept(&self, times: u64) {
            self.set("sys/power/suspend_stats/success", &format!("{times}\n"));
        }

        /// Sleeps and wakes.
        fn night(&self, board: &Fake, times: u64) {
            before(&self.at).unwrap();
            self.slept(times);
            after(board, &self.at).unwrap();
        }

        fn files(&self) -> [bool; 3] {
            [&self.at.allow, &self.at.once, &self.at.key].map(|f| f.exists())
        }
    }

    const NO: &str = "s \"na\"";
    const YES: &str = "s \"yes\"";

    #[test]
    fn sleep_is_allowed_for_once_and_the_button_waits() {
        let made = made();
        let no = Fake::default().on("CanSuspend", &[NO]);
        start(&no, &made.at).unwrap();
        assert_eq!(no.called("systemctl suspend"), 1);
        assert_eq!(made.files(), [false, true, false]);
        let refused = Fake::default()
            .on("CanSuspend", &[NO])
            .on("systemctl suspend", &["!busy"]);
        assert!(start(&refused, &made.at).is_err());
        assert_eq!(made.files(), [false; 3]);
        let yes = Fake::default().on("CanSuspend", &[YES]);
        start(&yes, &made.at).unwrap();
        assert_eq!(made.files(), [false; 3]);
    }

    #[test]
    fn a_board_that_came_back_whole_sleeps_by_its_button() {
        let made = made();
        start(&Fake::default().on("CanSuspend", &[NO]), &made.at).unwrap();
        let board = board();
        made.night(&board, 4);
        assert_eq!(made.files(), [true, false, true]);
        assert_eq!(board.called("--signal=HUP systemd-logind"), 1);
        assert_eq!(board.called("tahtapilot-gorev button"), 1);
        assert_eq!(board.called("try-restart tahtapilotd"), 1);
        // The next nights change nothing.
        made.night(&board, 5);
        assert_eq!(board.called("systemd-logind"), 1);
    }

    #[test]
    fn one_that_did_not_sleep_or_lost_a_device_proves_nothing() {
        let made = made();
        let board = board();
        made.night(&board, 3);
        assert_eq!(board.called("try-restart"), 0);
        before(&made.at).unwrap();
        made.slept(4);
        fs::remove_dir_all(made.dir.path().join("sys/bus/usb/devices/3-2")).unwrap();
        after(&board, &made.at).unwrap();
        assert!(*board.slept.borrow() >= BACK_WITHIN);
        // Still without it: nothing is missing since the last sleep.
        made.night(&board, 5);
        assert_eq!(made.files(), [false; 3]);
        made.device("3-2", "1ff7:0f32");
        before(&made.at).unwrap();
        made.slept(6);
        made.set("sys/class/net/enx1/carrier", "0\n");
        after(&board, &made.at).unwrap();
        assert_eq!(made.files(), [false; 3]);
        assert_eq!(board.called("try-restart"), 3);
        made.set("sys/class/net/enx1/carrier", "1\n");
        made.night(&board, 7);
        assert_eq!(made.files(), [true, false, true]);
    }

    #[test]
    fn a_board_that_never_wakes_gets_its_old_button_back() {
        let made = made();
        let board = board();
        made.night(&board, 4);
        // The mains, once; it wakes the next time.
        before(&made.at).unwrap();
        made.slept(0);
        boot(&board, &made.at).unwrap();
        boot(&board, &made.at).unwrap();
        made.night(&board, 1);
        before(&made.at).unwrap();
        made.slept(0);
        boot(&board, &made.at).unwrap();
        assert_eq!(made.files(), [true, false, true]);
        before(&made.at).unwrap();
        boot(&board, &made.at).unwrap();
        assert_eq!(made.files(), [false; 3]);
        assert_eq!(board.called("tahtapilot-gorev button"), 2);
        // It may prove itself again.
        made.night(&board, 1);
        assert_eq!(made.files(), [true, false, true]);
    }

    #[test]
    fn a_button_that_puts_nothing_to_sleep_is_given_up() {
        let made = made();
        let board = board();
        made.night(&board, 4);
        made.night(&board, 4);
        assert_eq!(made.files(), [true, false, true]);
        made.night(&board, 4);
        assert_eq!(made.files(), [false; 3]);
    }

    #[test]
    fn a_proven_board_waits_for_nothing_and_mends_its_files() {
        let made = made();
        let board = board();
        made.night(&board, 4);
        let waited = *board.slept.borrow();
        fs::remove_dir_all(made.dir.path().join("sys/bus/usb/devices/3-2")).unwrap();
        made.night(&board, 5);
        assert_eq!(*board.slept.borrow(), waited);
        // The mains went away in between.
        fs::write(&made.at.allow, "").unwrap();
        fs::remove_file(&made.at.key).unwrap();
        boot(&board, &made.at).unwrap();
        assert_eq!(fs::read_to_string(&made.at.allow).unwrap(), ALLOW);
        assert_eq!(made.files(), [true, false, true]);
        let told = board.called("systemd-logind");
        boot(&board, &made.at).unwrap();
        assert_eq!(board.called("systemd-logind"), told);
    }

    #[test]
    fn the_owners_other_choice_stays() {
        let made = made();
        let board = board();
        choose(&board, &made.at, false).unwrap();
        made.night(&board, 4);
        assert_eq!(made.files(), [true, false, false]);
        choose(&board, &made.at, true).unwrap();
        assert_eq!(made.files(), [true, false, true]);
    }

    #[test]
    fn an_account_gets_the_boards_button() {
        let made = made();
        let ask = |now: &str, can: &str| {
            let board = Fake::default()
                .on("gsettings get", &[now])
                .on("CanSuspend", &[can]);
            button(&board, &made.at).unwrap();
            let calls = board.calls.borrow();
            let set = calls.iter().find(|c| c.starts_with("gsettings set"));
            set.map(|c| c.rsplit(' ').next().unwrap().to_owned())
        };
        // Without a word from the board nothing changes, whatever it can do.
        for now in ["'shutdown'", "'suspend'", "'interactive'"] {
            assert_eq!(ask(now, NO).or(ask(now, YES)), None, "{now}");
        }
        put(&made.at.key, KEY).unwrap();
        assert_eq!(ask("'interactive'", YES), None);
        assert_eq!(ask("'shutdown'", NO), None);
        assert_eq!(ask("'shutdown'", YES), Some("suspend".to_owned()));
        // "Off" chosen again at the board stays.
        assert_eq!(ask("'shutdown'", YES), None);
        fs::remove_file(&made.at.key).unwrap();
        assert_eq!(ask("'suspend'", YES), Some("shutdown".to_owned()));
        assert_eq!(ask("'suspend'", YES), None, "its own choice");
        // The owner's choice is taken back too, whatever was there before.
        put(&made.at.key, KEY).unwrap();
        assert_eq!(ask("'interactive'", YES), None);
        button_sleeps(&Fake::default(), &made.at).unwrap();
        fs::remove_file(&made.at.key).unwrap();
        assert_eq!(ask("'suspend'", NO), Some("shutdown".to_owned()));
    }
}
