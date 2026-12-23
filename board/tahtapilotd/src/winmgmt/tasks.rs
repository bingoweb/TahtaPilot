//! The tasks a Windows board does by itself (ADR 0024): cleaning, ready
//! before the first lesson, switched off in the evening. The settings and
//! their times are the ones of Pardus (`tp_plan`); the service runs them, and
//! what must be done in the room it asks of the helper of the user there.

use std::collections::{BTreeMap, BTreeSet};
use std::os::windows::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, SystemTime};

use jiff::ZonedDateTime;
use serde_json::{Value, json};
use tp_plan::tasks::Settings;

use super::{Answer, Failure, power, session, shell};

/// How often the times are looked at.
const EVERY: Duration = Duration::from_secs(30);
/// Nobody has touched the board for this long.
const QUIET: u64 = 600;
/// A session younger than this is in use, and its windows are today's.
const FRESH: u64 = 600;
/// A desktop needs a while after the login.
const SETTLED: u64 = 40;
const ASK_EVERY: Duration = Duration::from_secs(15);
const WARNING: Duration = Duration::from_secs(60);
const OLD: Duration = Duration::from_hours(30 * 24);
/// Windows' mark of a link or junction.
pub(crate) const REPARSE: u32 = 0x400;
/// A longer pause between two looks than this means the board slept.
const SLEPT: i64 = 120;
/// One look at the user's caches takes up to twenty seconds.
const CLEAN_ROUNDS: usize = 15;
const NAMES: [&str; 3] = ["clean", "prepare", "off"];

static HOME: OnceLock<PathBuf> = OnceLock::new();
static RUNNING: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
/// When each task last ended, also when its result could not be written, so
/// that it is not begun again and again.
static DONE: Mutex<BTreeMap<&'static str, i64>> = Mutex::new(BTreeMap::new());

/// Where the settings and results are, in the service's own folder.
pub(super) fn home() -> Result<&'static Path, Failure> {
    let home = HOME
        .get()
        .ok_or_else(|| Failure::new("olmadi", "görev klasörü yok"))?;
    Ok(home)
}

/// Called once by the service; the tasks run as long as it does.
pub fn start(state_dir: &Path) {
    if HOME.set(state_dir.to_path_buf()).is_err() {
        return;
    }
    tokio::spawn(async {
        let mut before = None;
        loop {
            let now = ZonedDateTime::now();
            let second = now.timestamp().as_second();
            look(&now, watched_since(before, second));
            before = Some(second);
            tokio::time::sleep(EVERY).await;
        }
    });
}

/// From when the clock has been watched without a break. The board is only
/// switched off when its time passed under that watch: one switched on, or
/// woken, later that evening stays on, as on Pardus.
fn watched_since(before: Option<i64>, now: i64) -> i64 {
    before.filter(|b| now - b <= SLEPT).unwrap_or(now)
}

/// A program's id as the list of the Start menu gives it.
fn program(id: &str) -> bool {
    session::menu_id(id)
}

fn settings(home: &Path) -> Settings {
    Settings::read(&home.join("gorev"), program)
}

fn read(home: &Path, name: &str) -> Value {
    std::fs::read(home.join("gorev").join(format!("{name}.json")))
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or(Value::Null)
}

fn write(path: &Path, value: &impl serde::Serialize) -> Result<(), Failure> {
    let raw = serde_json::to_vec(value).map_err(|e| Failure::new("program", e.to_string()))?;
    tp_signing::write_file_atomic(path, &raw, 0o600).map_err(|e| Failure::io(&e, path.display()))
}

/// Starts what is due.
fn look(now: &ZonedDateTime, since: i64) {
    let Some(home) = HOME.get() else {
        return;
    };
    let settings = settings(home);
    let last = |name| last_end(home, name);
    if settings.clean_pending(now, last("clean")) {
        spawn("clean", false, Duration::ZERO);
    }
    if let Some(left) = settings.prepare_due(now, last("prepare")) {
        spawn("prepare", false, left);
    }
    if let Some(left) = settings.off_due(now, last("off").max(since)) {
        spawn("off", false, left);
    }
}

/// When a task last ended, as written down or as remembered.
fn last_end(home: &Path, name: &str) -> i64 {
    let done = DONE.lock().unwrap_or_else(PoisonError::into_inner);
    let done = done.get(name).copied().unwrap_or(0);
    read(home, name)["at"].as_i64().unwrap_or(0).max(done)
}

fn ended(name: &'static str, at: i64) {
    let mut done = DONE.lock().unwrap_or_else(PoisonError::into_inner);
    done.insert(name, at);
}

/// The board is switched off only when what came of the evening is written
/// down: otherwise the next start would switch it off again.
fn switches_off(name: &str, result: &Value, written: bool) -> bool {
    name == "off" && written && result["result"] == "done"
}

/// Holds a task's name while it runs.
struct Running(&'static str);

impl Running {
    fn take(name: &'static str) -> Option<Self> {
        let mut all = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
        all.insert(name).then_some(Self(name))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let mut all = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
        all.remove(self.0);
    }
}

/// Runs one task by itself; `false` when it already runs.
fn spawn(name: &'static str, asked: bool, left: Duration) -> bool {
    let (Some(home), Some(running)) = (HOME.get(), Running::take(name)) else {
        return false;
    };
    tokio::spawn(async move {
        let _running = running;
        let mut result = match name {
            "clean" => clean().await,
            "prepare" => prepare(home, asked, left).await,
            _ => off(home, left).await,
        };
        let now = ZonedDateTime::now();
        ended(name, now.timestamp().as_second());
        result["at"] = json!(now.timestamp().as_second());
        result["when"] = json!(now.strftime("%-d %-m %H.%M").to_string());
        result["asked"] = json!(asked);
        tracing::info!(task = name, %result, "scheduled task done");
        let file = home.join("gorev").join(format!("{name}.json"));
        let written = write(&file, &result);
        if let Err(e) = &written {
            tracing::warn!(task = name, err = e.detail, "result not written");
        }
        if switches_off(name, &result, written.is_ok())
            && let Err(e) = power::answer("off").await
        {
            tracing::warn!(err = e.detail, "not switched off");
        }
    });
    true
}

pub(super) fn status() -> Answer {
    let home = home()?;
    let running: Vec<&str> = {
        let all = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
        NAMES.into_iter().filter(|n| all.contains(n)).collect()
    };
    Ok(json!({
        "settings": settings(home),
        "running": running,
        "clean": read(home, "clean"),
        "prepare": read(home, "prepare"),
        "off": read(home, "off"),
    }))
}

pub(super) fn set(with: &Value) -> Answer {
    set_in(home()?, with)
}

fn set_in(home: &Path, with: &Value) -> Answer {
    let raw = with["settings"].to_string();
    let mut new = Settings::given(raw.as_bytes(), &settings(home), program)
        .map_err(|_| Failure::wrong("settings"))?;
    new.changed = ZonedDateTime::now().timestamp().as_second();
    write(&home.join("gorev").join("settings.json"), &new)?;
    Ok(Value::Null)
}

pub(super) fn run_now(with: &Value) -> Answer {
    let name = match with["name"].as_str() {
        Some("clean") => "clean",
        Some("prepare") => "prepare",
        _ => return Err(Failure::wrong("name")),
    };
    if spawn(name, true, Duration::ZERO) {
        Ok(Value::Null)
    } else {
        Err(Failure::new("program", "Zaten çalışıyor"))
    }
}

/// What the helper knows of the room: seconds since the last touch, whether
/// sound plays, and how old the session is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Room {
    idle: u64,
    playing: bool,
    age: u64,
}

/// `None`: nobody is logged in.
async fn room() -> Result<Option<Room>, Failure> {
    let said = session::ask(json!({ "do": "idle" })).await;
    let nobody = matches!(&said, Err(e) if e.code == "oturum") && nobody_logged_in().await;
    room_from(said, nobody)
}

/// A helper that cannot be found is not an empty room: that takes `nobody`.
fn room_from(said: Answer, nobody: bool) -> Result<Option<Room>, Failure> {
    match said {
        Ok(said) => room_of(&said)
            .map(Some)
            .ok_or_else(|| Failure::new("program", said.to_string())),
        Err(e) if e.code == "oturum" => {
            if nobody {
                Ok(None)
            } else {
                Err(Failure::new("ekran-yanitsiz", "oturum yardımcısı yok"))
            }
        }
        Err(e) => Err(e),
    }
}

/// No user at the screen and no desktop in any session; not knowing is no.
async fn nobody_logged_in() -> bool {
    let user = "[string](Get-CimInstance Win32_ComputerSystem).UserName";
    let empty = shell::run(user, Duration::from_secs(30))
        .await
        .is_ok_and(|u| u.is_empty());
    empty
        && tokio::task::spawn_blocking(no_desktop)
            .await
            .unwrap_or(false)
}

fn no_desktop() -> bool {
    let Ok(mut system) = sysinfo::System::new() else {
        return false;
    };
    system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let processes = system.processes();
    !processes.is_empty()
        && !processes
            .values()
            .any(|p| p.name().eq_ignore_ascii_case("explorer.exe"))
}

/// An installation cut short leaves half a program: Windows Installer holds a
/// lock of its own, the board's update runs as a task, and a program being
/// installed or removed from the computer has winget running.
const INSTALLING: &str = r"
$busy = $false
try { [System.Threading.Mutex]::OpenExisting('Global\_MSIExecute').Dispose(); $busy = $true }
catch [System.Threading.WaitHandleCannotBeOpenedException] { }
catch { $busy = $true }
$update = Get-ScheduledTask -TaskName 'TahtaPilotGuncelle' -ErrorAction SilentlyContinue
if ($update -and $update.State -eq 'Running') { $busy = $true }
if (Get-Process -Name winget -ErrorAction SilentlyContinue) { $busy = $true }
[string]$busy
";

async fn installing() -> bool {
    says_busy(&shell::run(INSTALLING, Duration::from_secs(30)).await)
}

/// Not knowing is busy.
fn says_busy(said: &Result<String, Failure>) -> bool {
    !matches!(said.as_deref(), Ok("False"))
}

fn room_of(said: &Value) -> Option<Room> {
    Some(Room {
        idle: said["idle"].as_u64()?,
        playing: said["playing"].as_bool()?,
        age: said["age"].as_u64()?,
    })
}

/// Whether the board may be switched off; not knowing keeps it on.
fn free(room: &Result<Option<Room>, Failure>) -> bool {
    match room {
        Ok(None) => true,
        Ok(Some(r)) => r.age >= FRESH && !r.playing && r.idle >= QUIET,
        Err(_) => false,
    }
}

/// Only what is old: files of the system's temporary folder, and in the
/// user's session the ones of their temporary folder and browser caches.
async fn clean() -> Value {
    let mut errors = Vec::new();
    let system = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("Temp"));
    let mut freed = match system {
        Some(folder) => tokio::task::spawn_blocking(move || old_files_at_top(&folder))
            .await
            .unwrap_or(0),
        None => 0,
    };
    for _ in 0..CLEAN_ROUNDS {
        match session::ask(json!({ "do": "clean" })).await {
            Ok(said) => {
                freed += said["freed"].as_u64().unwrap_or(0);
                if said["more"] != true {
                    break;
                }
            }
            // Nobody logged in: their part waits for another night.
            Err(e) if e.code == "oturum" => break,
            Err(e) => {
                errors.push(e.detail);
                break;
            }
        }
    }
    json!({
        "result": if errors.is_empty() { "done" } else { "failed" },
        "caches": freed,
        "errors": errors,
    })
}

/// As the service, only the files that lie in the folder itself: anybody may
/// make folders in it, and one turned into a link must lead nowhere.
fn old_files_at_top(folder: &Path) -> u64 {
    let mut freed = 0;
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_file()
            && meta.file_attributes() & REPARSE == 0
            && is_old(&meta, SystemTime::now())
            && std::fs::remove_file(entry.path()).is_ok()
        {
            freed += meta.len();
        }
    }
    freed
}

/// Neither made, written nor read for a month.
pub(crate) fn is_old(meta: &std::fs::Metadata, now: SystemTime) -> bool {
    let old = |time: std::io::Result<SystemTime>| {
        time.is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age > OLD))
    };
    old(meta.created()) && old(meta.modified()) && old(meta.accessed())
}

async fn prepare(home: &Path, asked: bool, wait: Duration) -> Value {
    let mut waited = Duration::ZERO;
    let room = loop {
        // Nobody and not knowing are the same here: it waits.
        let said = session::ask(json!({ "do": "idle" })).await;
        let found = said.ok().and_then(|said| room_of(&said));
        if found.is_some_and(|r| asked || r.age >= SETTLED) {
            break found;
        }
        if asked || waited >= wait {
            break None;
        }
        tokio::time::sleep(ASK_EVERY).await;
        waited += ASK_EVERY;
    };
    let Some(room) = room else {
        return json!({ "result": "no-session" });
    };
    // Read again after the wait: the owner may have changed their mind.
    let what = settings(home).prepare;
    if !asked && !what.on {
        return json!({ "result": "off" });
    }
    let fresh = room.age < FRESH;
    if !asked && in_use(&room) {
        return json!({ "result": "in-use" });
    }
    let mut errors = Vec::new();
    let (mut closed, mut left) = (0, json!([]));
    if asked || !fresh {
        match session::ask(json!({ "do": "close-all" })).await {
            Ok(said) => {
                closed = said["closed"].as_u64().unwrap_or(0);
                left = said["left"].clone();
            }
            Err(e) => errors.push(e.detail),
        }
    }
    if let Some(level) = what.volume {
        let set = json!({ "do": "sound.set", "level": level, "muted": false });
        if let Err(e) = session::ask(set).await {
            errors.push(e.detail);
        }
    }
    let mut missing = Vec::new();
    for id in &what.programs {
        match session::program(&json!({ "id": id, "once": true })).await {
            Ok(_) => {}
            Err(e) if e.code == "yok" => missing.push(id.clone()),
            Err(e) => errors.push(e.detail),
        }
    }
    json!({
        "result": if errors.is_empty() { "done" } else { "failed" },
        "closed": closed,
        "left": left,
        "opened": what.programs.len() - missing.len(),
        "missing": missing,
        "errors": errors,
    })
}

/// Switches off a board nobody uses, after a minute's warning; a board in use
/// is waited for as long as `wait`.
async fn off(home: &Path, wait: Duration) -> Value {
    let set = settings(home).off;
    let still = || settings(home).off == set;
    let mut waited = Duration::ZERO;
    loop {
        if !still() {
            return json!({ "result": "off" });
        }
        let now = room().await;
        if free(&now) && !installing().await && warned(&now).await {
            tokio::time::sleep(WARNING).await;
            waited += WARNING;
            // A touch in that minute is the answer, and so is an
            // installation that began in it.
            if still() && free(&room().await) && !installing().await {
                return json!({ "result": "done" });
            }
        }
        if waited >= wait {
            return json!({ "result": "in-use" });
        }
        tokio::time::sleep(WARNING).await;
        waited += WARNING;
    }
}

/// Somebody is at a board whose windows are not from just now, or it plays
/// something: the morning leaves it alone.
fn in_use(room: &Room) -> bool {
    room.playing || (room.age >= FRESH && room.idle < QUIET)
}

/// Nobody is left without a warning.
async fn warned(room: &Result<Option<Room>, Failure>) -> bool {
    if matches!(room, Ok(None)) {
        return true;
    }
    let message = json!({
        "do": "message",
        "text": "Tahta bir dakika sonra kapanacak.\nKullanmayı sürdürmek için ekrana dokunun.",
        "seconds": WARNING.as_secs(),
    });
    session::ask(message).await.is_ok()
}

#[cfg(test)]
mod tests {
    use std::os::windows::fs::FileTimesExt as _;

    use super::*;

    #[test]
    fn settings_are_kept_with_the_programs_of_the_start_menu() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        assert!(!settings(home).clean.on);
        let mut sent = serde_json::to_value(Settings::default()).unwrap();
        sent["prepare"]["programs"] = json!(["Office/Word.lnk"]);
        sent["off"]["on"] = json!(true);
        set_in(home, &json!({ "settings": sent })).unwrap();
        let kept = settings(home);
        assert!(kept.off.on && kept.changed > 0);
        assert_eq!(kept.prepare.programs, ["Office/Word.lnk"]);
        for wrong in ["a.desktop", r"C:\x.lnk", "../x.lnk"] {
            let mut bad = sent.clone();
            bad["prepare"]["programs"] = json!([wrong]);
            let said = set_in(home, &json!({ "settings": bad }));
            assert_eq!(said.unwrap_err().code, "istek", "{wrong}");
        }
    }

    #[test]
    fn the_board_stays_on_while_somebody_is_at_it_or_nothing_is_known() {
        let room = |idle, playing, age| Ok(Some(Room { idle, playing, age }));
        assert!(free(&room(QUIET, false, FRESH)));
        assert!(free(&Ok(None)));
        assert!(!free(&room(QUIET - 1, false, FRESH)));
        assert!(!free(&room(QUIET, true, FRESH)));
        assert!(!free(&room(QUIET, false, FRESH - 1)));
        assert!(!free(&Err(Failure::new("ekran-yanitsiz", ""))));
        assert_eq!(room_of(&json!({ "idle": 1, "playing": false })), None);
    }

    #[test]
    fn an_evening_that_passed_unwatched_is_not_made_up_for() {
        assert_eq!(watched_since(None, 1000), 1000);
        assert_eq!(watched_since(Some(970), 1000), 970);
        // It slept.
        assert_eq!(watched_since(Some(1000 - SLEPT - 1), 1000), 1000);
        let mut s = Settings::default();
        s.off.on = true;
        let at = |t: &str| -> ZonedDateTime { format!("{t}+03:00[+03:00]").parse().unwrap() };
        let now = at("2026-12-21T18:00:10");
        let second = now.timestamp().as_second();
        let due = |since| s.off_due(&now, since).is_some();
        assert!(due(watched_since(Some(second - 30), second)));
        assert!(!due(watched_since(None, second)));
    }

    #[test]
    fn the_morning_leaves_a_board_in_use_alone() {
        let room = |idle, playing, age| Room { idle, playing, age };
        assert!(!in_use(&room(QUIET, false, FRESH)));
        assert!(!in_use(&room(0, false, FRESH - 1)));
        assert!(in_use(&room(QUIET - 1, false, FRESH)));
        assert!(in_use(&room(QUIET, true, FRESH - 1)));
    }

    #[tokio::test]
    async fn an_installation_or_not_knowing_keeps_the_board_on() {
        assert!(!says_busy(&Ok("False".to_owned())));
        assert!(says_busy(&Ok("True".to_owned())));
        assert!(says_busy(&Ok(String::new())));
        assert!(says_busy(&Err(Failure::new("gecikti", ""))));
        // The script itself runs and says one of the two, whatever runs here.
        let said = shell::run(INSTALLING, Duration::from_secs(60)).await;
        assert!(matches!(said.as_deref(), Ok("True" | "False")), "{said:?}");
    }

    #[test]
    fn a_missing_helper_is_an_empty_room_only_when_nobody_is_there() {
        let gone = || Err(Failure::new("oturum", ""));
        assert_eq!(room_from(gone(), true).unwrap(), None);
        assert!(room_from(gone(), false).is_err());
        assert!(room_from(Err(Failure::new("gecikti", "")), true).is_err());
        assert!(room_from(Ok(json!({})), true).is_err());
        let seen = json!({ "idle": 1, "playing": false, "age": 2 });
        assert!(room_from(Ok(seen), false).unwrap().is_some());
    }

    #[test]
    fn a_task_that_ended_is_remembered_and_off_needs_it_written_down() {
        let dir = tempfile::tempdir().unwrap();
        // A name no task has: the memory is the process's own.
        assert_eq!(last_end(dir.path(), "sinama"), 0);
        ended("sinama", 500);
        assert_eq!(last_end(dir.path(), "sinama"), 500);
        let file = dir.path().join("gorev").join("sinama.json");
        write(&file, &json!({ "at": 900 })).unwrap();
        assert_eq!(last_end(dir.path(), "sinama"), 900);
        let done = json!({ "result": "done" });
        assert!(switches_off("off", &done, true));
        assert!(!switches_off("off", &done, false));
        assert!(!switches_off("clean", &done, true));
        assert!(!switches_off("off", &json!({ "result": "in-use" }), true));
    }

    #[test]
    fn only_old_files_of_the_folder_itself_go() {
        let dir = tempfile::tempdir().unwrap();
        let ago = SystemTime::now() - 2 * OLD;
        let times = std::fs::FileTimes::new()
            .set_created(ago)
            .set_accessed(ago)
            .set_modified(ago);
        let file = |name: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, "12345").unwrap();
            let file = std::fs::File::options().write(true).open(&path).unwrap();
            file.set_times(times).unwrap();
            path
        };
        std::fs::create_dir(dir.path().join("in")).unwrap();
        let deep = file("in/old");
        let old = file("old");
        let new = dir.path().join("new");
        std::fs::write(&new, "x").unwrap();
        assert_eq!(old_files_at_top(dir.path()), 5);
        assert!(!old.exists() && deep.exists() && new.exists());
    }
}
