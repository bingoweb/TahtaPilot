//! The live screen of a Windows board (W.4, ADR 0045).
//!
//! The service lives in session 0 and sees no desktop, so a helper of the same
//! program runs in each user's own session (`tahtapilot-ekran.exe
//! screen-helper`, started at logon by one scheduled task, hidden). It looks
//! at the screen and presses keys, and speaks RFB (`rfbserver`) on a named
//! pipe with a random name, which it writes into its own user's profile.
//! The service (SYSTEM) finds the helper of the session that is in front of
//! the screen, reads that file, connects, and hands the owner's SSH channel
//! over to the pipe. Nothing here opens a port (AGENTS.md 6.1).
//!
//! Whose helper it is comes from the helper's own process, never from a
//! file anyone can write: the process runs as the account of the user at
//! the console (nobody else can run a program as them), its program is the
//! service's own copy, and the file is read from a drive path in that
//! process's own `LOCALAPPDATA`, so another user cannot put a pipe of their
//! own in its place. The helper runs from a copy of the program so that the service
//! program can be replaced by an update while helpers run.
//!
//! Not covered: the lock and logon screens and the UAC prompt belong to
//! another desktop than a user's session can look at.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use enigo::{Axis, Button, Coordinate, Direction, Enigo, Key, Keyboard as _, Mouse as _, Settings};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::windows::named_pipe::{
    ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions,
};
use tokio::sync::Semaphore;

use crate::rfbserver::{self, Desktop, Frame};

pub use carry::{Ended, Way, bridge};

/// The scheduled task that starts a helper in every session that logs on.
#[cfg(not(test))]
const TASK: &str = "TahtaPilotEkran";
/// The helper's program: the service's own, copied beside it.
const HELPER_PROGRAM: &str = "tahtapilot-ekran.exe";
/// The file in the user's profile that tells where the helper listens.
const FILE: &str = "ekran.pipe";
/// The file a helper holds locked while it runs: one for each user.
const LOCK: &str = "ekran.lock";
/// The folder in the user's local application data.
const FOLDER: &str = "TahtaPilot";
/// The Windows error for a pipe whose instances are all busy.
const PIPE_BUSY: i32 = 231;
/// How long a helper may take to show the first bytes of its picture.
const BANNER_WITHIN: Duration = Duration::from_secs(8);
/// What one helper serves at once; more is somebody opening and closing it.
const AT_ONCE: usize = 4;
/// A notice is a line or two: never read more than this of it.
const NOTICE_MAX: u64 = 512;

fn user_folder(local: &Path) -> PathBuf {
    local.join(FOLDER)
}

/// What a helper writes into its file.
#[derive(serde::Deserialize)]
struct Notice {
    pipe: String,
    pid: u32,
}

impl Notice {
    /// The notice in a user's local application data, if it is a good one.
    fn read(local: &Path) -> Option<Self> {
        let mut text = String::new();
        File::open(user_folder(local).join(FILE))
            .ok()?
            .take(NOTICE_MAX)
            .read_to_string(&mut text)
            .ok()?;
        let notice: Self = serde_json::from_str(&text).ok()?;
        notice.valid().then_some(notice)
    }

    fn valid(&self) -> bool {
        self.pipe.len() == 32 + "tahtapilot-ekran-".len()
            && self.pipe.starts_with("tahtapilot-ekran-")
            && self
                .pipe
                .bytes()
                .all(|b| b == b'-' || b.is_ascii_alphanumeric())
    }
}

// ---------------------------------------------------------------- the helper

/// `tahtapilot-ekran.exe screen-helper`: runs in a user's session until it
/// ends.
pub fn helper() -> ExitCode {
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
        return ExitCode::from(2);
    };
    let folder = user_folder(&local);
    if std::fs::create_dir_all(&folder).is_err() {
        return ExitCode::from(2);
    }
    // One helper for a session: whoever holds the lock is it, a second one
    // started by the task or the service finds it taken and leaves.
    let Ok(lock) = File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(folder.join(LOCK))
    else {
        return ExitCode::from(2);
    };
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => return ExitCode::SUCCESS,
        Err(std::fs::TryLockError::Error(_)) => return ExitCode::from(2),
    }
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return ExitCode::FAILURE;
    };
    let _ = enigo::set_dpi_awareness();
    let file = folder.join(FILE);
    let code = match runtime.block_on(listen(&file)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            note(&file, &format!("helper ended: {e}"));
            ExitCode::FAILURE
        }
    };
    let _ = std::fs::remove_file(&file);
    drop(lock);
    code
}

/// A line in the helper's own small log, never more than a few lines long.
fn note(file: &Path, line: &str) {
    let log = file.with_file_name("ekran.log");
    let old = std::fs::read_to_string(&log).unwrap_or_default();
    let keep: Vec<&str> = old.lines().rev().take(40).collect();
    let mut text: String = keep.into_iter().rev().flat_map(|l| [l, "\n"]).collect();
    text.push_str(line);
    text.push('\n');
    let _ = std::fs::write(log, text);
}

/// One more instance of the pipe, retried until the system gives one.
async fn instance(path: &str, first: bool, file: &Path) -> io::Result<NamedPipeServer> {
    let mut tries = 0;
    loop {
        let made = ServerOptions::new()
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .create(path);
        match made {
            Ok(server) => return Ok(server),
            // A name that is taken at the start is not for retrying.
            Err(e) if first || tries >= 30 => return Err(e),
            Err(e) => {
                tries += 1;
                note(file, &format!("pipe not made: {e}"));
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
    }
}

async fn listen(file: &Path) -> io::Result<()> {
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(io::Error::other)?;
    let name = tp_protocol::hex_lower(&random);
    let name = format!("tahtapilot-ekran-{name}");
    let path = format!(r"\\.\pipe\{name}");
    let mut server = instance(&path, true, file).await?;
    // The second pipe is made before the notice says where they are.
    let control_path = format!("{path}-ctl");
    match instance(&control_path, true, file).await {
        Ok(control) => {
            tokio::spawn(control_listen(control, control_path, file.to_owned()));
        }
        Err(e) => note(file, &format!("control pipe not made: {e}")),
    }
    let notice = serde_json::json!({ "pipe": name, "pid": std::process::id() });
    let temporary = file.with_extension("new");
    std::fs::write(&temporary, notice.to_string())?;
    std::fs::rename(&temporary, file)?;
    let seats = Arc::new(Semaphore::new(AT_ONCE));
    loop {
        if let Err(e) = server.connect().await {
            // Somebody opened it and went at once: take it from the start.
            note(file, &format!("pipe connect: {e}"));
            server = instance(&path, false, file).await?;
            continue;
        }
        let connected = std::mem::replace(&mut server, instance(&path, false, file).await?);
        let Ok(seat) = seats.clone().try_acquire_owned() else {
            drop(connected);
            continue;
        };
        let log = file.to_owned();
        tokio::spawn(async move {
            let screen = match Screen::new() {
                Ok(screen) => screen,
                Err(e) => return note(&log, &format!("no screen: {e}")),
            };
            if let Err(e) = rfbserver::serve(connected, screen).await {
                note(&log, &format!("picture ended: {e}"));
            }
            drop(seat);
        });
    }
}

/// The second pipe: one request line, one answer line (see `control`).
async fn control_listen(mut server: NamedPipeServer, path: String, file: PathBuf) {
    let seats = Arc::new(Semaphore::new(AT_ONCE));
    loop {
        if server.connect().await.is_err() {
            let Ok(next) = instance(&path, false, &file).await else {
                return note(&file, "control pipe ended");
            };
            server = next;
            continue;
        }
        let Ok(next) = instance(&path, false, &file).await else {
            return note(&file, "control pipe ended");
        };
        let connected = std::mem::replace(&mut server, next);
        let Ok(seat) = seats.clone().try_acquire_owned() else {
            drop(connected);
            continue;
        };
        tokio::spawn(async move {
            control::serve_one(connected).await;
            drop(seat);
        });
    }
}

/// How a key that went down is let up.
enum Route {
    /// A key of the keyboard, pressed.
    Key(Key),
    /// A character typed whole: nothing to let go of.
    Typed,
}

/// The primary screen and the keyboard and mouse, of this session.
struct Screen {
    input: Enigo,
    /// Where the primary screen begins on the whole desktop.
    origin: (i32, i32),
    buttons: u8,
    /// The wheel's two buttons, as the client last said them.
    wheel: u8,
    /// What is down, by the keysym the client named it with.
    down: HashMap<u32, Route>,
    /// Control, Alt or Windows keys down: characters are then shortcuts.
    shortcut: usize,
}

impl Screen {
    fn new() -> io::Result<Self> {
        let input = Enigo::new(&Settings::default()).map_err(io::Error::other)?;
        Ok(Self {
            input,
            origin: (0, 0),
            buttons: 0,
            wheel: 0,
            down: HashMap::new(),
            shortcut: 0,
        })
    }

    fn set_button(&mut self, bit: u8, button: Button, down: bool) {
        let direction = if down {
            Direction::Press
        } else {
            Direction::Release
        };
        let _ = self.input.button(button, direction);
        if down {
            self.buttons |= bit;
        } else {
            self.buttons &= !bit;
        }
    }
}

impl Drop for Screen {
    /// What the client left down when it went is let up.
    fn drop(&mut self) {
        for (bit, button) in [(1, Button::Left), (2, Button::Middle), (4, Button::Right)] {
            if self.buttons & bit != 0 {
                self.set_button(bit, button, false);
            }
        }
        for (_, route) in self.down.drain() {
            if let Route::Key(key) = route {
                let _ = self.input.key(key, Direction::Release);
            }
        }
    }
}

impl Desktop for Screen {
    fn grab(&mut self) -> io::Result<Frame> {
        let monitors = xcap::Monitor::all().map_err(io::Error::other)?;
        let monitor = monitors
            .iter()
            .find(|m| m.is_primary().unwrap_or(false))
            .or(monitors.first())
            .ok_or_else(|| io::Error::other("no screen"))?;
        self.origin = (
            monitor.x().map_err(io::Error::other)?,
            monitor.y().map_err(io::Error::other)?,
        );
        let image = monitor.capture_image().map_err(io::Error::other)?;
        let (w, h) = (image.width(), image.height());
        let mut pixels: Vec<u32> = image
            .as_raw()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from_be_bytes([0, p[0], p[1], p[2]]))
            .collect();
        let size = u16::try_from(w).ok().zip(u16::try_from(h).ok());
        let Some((w16, h16)) = size else {
            return Err(io::Error::other("screen too large"));
        };
        if let Ok((x, y)) = self.input.location() {
            draw_pointer(
                &mut pixels,
                (w as usize, h as usize),
                (x - self.origin.0, y - self.origin.1),
            );
        }
        Ok(Frame {
            w: w16,
            h: h16,
            pixels,
        })
    }

    fn pointer(&mut self, x: u16, y: u16, buttons: u8) {
        let _ = self.input.move_mouse(
            i32::from(x) + self.origin.0,
            i32::from(y) + self.origin.1,
            Coordinate::Abs,
        );
        let changed = self.buttons ^ buttons;
        for (bit, button) in [(1, Button::Left), (2, Button::Middle), (4, Button::Right)] {
            if changed & bit != 0 {
                self.set_button(bit, button, buttons & bit != 0);
            }
        }
        // The wheel is two buttons that go down and up: one click each time
        // one goes down.
        for (bit, length) in [(0x08, -1), (0x10, 1)] {
            if (buttons ^ self.wheel) & bit != 0 && buttons & bit != 0 {
                let _ = self.input.scroll(length, Axis::Vertical);
            }
        }
        self.wheel = buttons & 0x18;
    }

    fn clipboard(&mut self) -> Option<String> {
        arboard::Clipboard::new().ok()?.get_text().ok()
    }

    fn clipboard_stamp(&mut self) -> Option<u32> {
        clipboard_win::seq_num().map(std::num::NonZeroU32::get)
    }

    fn set_clipboard(&mut self, text: &str) {
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            let _ = clipboard.set_text(text);
        }
    }

    fn key(&mut self, symbol: u32, down: bool) {
        // AltGr is not pressed: the client has made its character already,
        // and the board's own layout might read the press as Alt.
        if symbol == 0xFE03 {
            return;
        }
        if !down {
            let Some(route) = self.down.remove(&symbol) else {
                return;
            };
            if let Route::Key(key) = route {
                let _ = self.input.key(key, Direction::Release);
            }
            if is_shortcut_modifier(symbol) {
                self.shortcut = self.shortcut.saturating_sub(1);
            }
            return;
        }
        let route = match plan(symbol, self.shortcut > 0) {
            Plan::Nothing => return,
            Plan::Virtual(code) => Route::Key(Key::Other(code)),
            Plan::Shortcut(c) => Route::Key(Key::Unicode(c)),
            Plan::Type(c) => {
                let _ = self.input.text(&c.to_string());
                Route::Typed
            }
        };
        if let Route::Key(key) = &route {
            let _ = self.input.key(*key, Direction::Press);
        }
        if is_shortcut_modifier(symbol) && !self.down.contains_key(&symbol) {
            self.shortcut += 1;
        }
        self.down.insert(symbol, route);
    }
}

/// What a key that went down is turned into.
#[derive(Debug, PartialEq, Eq)]
enum Plan {
    /// A key of the keyboard, by its virtual-key code.
    Virtual(u32),
    /// A character while Control, Alt or Windows is down: the key itself,
    /// for the program to read as a shortcut.
    Shortcut(char),
    /// A character typed as that character, whatever the layout of this
    /// board makes of its key (₺, €, ş).
    Type(char),
    Nothing,
}

fn plan(symbol: u32, shortcut: bool) -> Plan {
    if let Some(code) = virtual_key(symbol) {
        return Plan::Virtual(code);
    }
    match xkeysym::Keysym::new(symbol).key_char() {
        Some(c) if shortcut => Plan::Shortcut(c),
        Some(c) => Plan::Type(c),
        None => Plan::Nothing,
    }
}

/// Control, Alt and the Windows key turn a character into a shortcut.
const fn is_shortcut_modifier(symbol: u32) -> bool {
    matches!(symbol, 0xFFE3 | 0xFFE4 | 0xFFE7..=0xFFEE)
}

/// The Windows virtual-key code of an X11 keysym that is not a character.
fn virtual_key(symbol: u32) -> Option<u32> {
    Some(match symbol {
        0xFF08 => 0x08,                              // BackSpace
        0xFF09 => 0x09,                              // Tab
        0xFF0D | 0xFF8D => 0x0D,                     // Return, keypad Enter
        0xFF13 => 0x13,                              // Pause
        0xFF14 => 0x91,                              // Scroll lock
        0xFF1B => 0x1B,                              // Escape
        0xFFFF => 0x2E,                              // Delete
        0xFF50 => 0x24,                              // Home
        0xFF51 => 0x25,                              // Left
        0xFF52 => 0x26,                              // Up
        0xFF53 => 0x27,                              // Right
        0xFF54 => 0x28,                              // Down
        0xFF55 => 0x21,                              // Page up
        0xFF56 => 0x22,                              // Page down
        0xFF57 => 0x23,                              // End
        0xFF63 => 0x2D,                              // Insert
        0xFF61 => 0x2C,                              // Print
        0xFF67 => 0x5D,                              // Menu
        0xFFE1 => 0xA0,                              // Shift left
        0xFFE2 => 0xA1,                              // Shift right
        0xFFE3 => 0xA2,                              // Control left
        0xFFE4 => 0xA3,                              // Control right
        0xFFE5 => 0x14,                              // Caps lock
        0xFF7F => 0x90,                              // Num lock
        0xFFE9 | 0xFFE7 => 0xA4,                     // Alt left, Meta left
        0xFFEA | 0xFFE8 => 0xA5,                     // Alt right
        0xFFEB | 0xFFED => 0x5B,                     // Super left
        0xFFEC | 0xFFEE => 0x5C,                     // Super right
        0xFFBE..=0xFFC9 => 0x70 + (symbol - 0xFFBE), // F1 to F12
        0xFFB0..=0xFFB9 => 0x60 + (symbol - 0xFFB0), // keypad 0 to 9
        0xFFAA => 0x6A,                              // keypad *
        0xFFAB => 0x6B,                              // keypad +
        0xFFAD => 0x6D,                              // keypad -
        0xFFAE => 0x6E,                              // keypad .
        0xFFAF => 0x6F,                              // keypad /
        _ => return None,
    })
}

/// A small arrow, drawn on the picture where the pointer is: the screen
/// grab leaves it out.
fn draw_pointer(pixels: &mut [u32], (w, h): (usize, usize), (px, py): (i32, i32)) {
    const ARROW: [&str; 16] = [
        "X",
        "XX",
        "X.X",
        "X..X",
        "X...X",
        "X....X",
        "X.....X",
        "X......X",
        "X.......X",
        "X........X",
        "X.....XXXXX",
        "X..X..X",
        "X.X X..X",
        "XX  X..X",
        "X    X..X",
        "     XXXX",
    ];
    for (dy, row) in ARROW.iter().enumerate() {
        for (dx, c) in row.bytes().enumerate() {
            let colour = match c {
                b'X' => 0x0000_0000,
                b'.' => 0x00FF_FFFF,
                _ => continue,
            };
            let at = |origin: i32, step: usize| {
                usize::try_from(origin.saturating_add(i32::try_from(step).unwrap_or(i32::MAX))).ok()
            };
            if let (Some(x), Some(y)) = (at(px, dx), at(py, dy))
                && x < w
                && y < h
            {
                pixels[y * w + x] = colour;
            }
        }
    }
}

// --------------------------------------------------------------- the service

/// The helper's program, beside the service's own.
fn helper_program() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name(HELPER_PROGRAM))
}

/// One running program, as the system lists it.
struct Found {
    pid: u32,
    /// The account it runs as, as a SID string.
    user: Option<String>,
    program: Option<PathBuf>,
    command: Vec<String>,
    /// `LOCALAPPDATA` of its own environment.
    local: Option<PathBuf>,
}

fn list() -> Vec<Found> {
    let Ok(mut system) = System::new() else {
        return Vec::new();
    };
    // Names first, then the command line, user and environment of ours only.
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    let ours: Vec<sysinfo::Pid> = system
        .processes()
        .iter()
        .filter(|(_, p)| {
            p.name()
                .to_string_lossy()
                .to_lowercase()
                .starts_with("tahtapilot")
        })
        .map(|(pid, _)| *pid)
        .collect();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&ours),
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::Always)
            .with_user(UpdateKind::Always)
            .with_cmd(UpdateKind::Always)
            .with_environ(UpdateKind::Always),
    );
    ours.iter()
        .filter_map(|pid| system.process(*pid))
        .map(|p| Found {
            pid: p.pid().as_u32(),
            user: p.user_id().map(|u| u.to_string()),
            program: p.exe().map(Path::to_path_buf),
            command: p
                .cmd()
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect(),
            local: p.environ().iter().find_map(|v| {
                let v = v.to_string_lossy();
                let (name, value) = v.split_once('=')?;
                name.eq_ignore_ascii_case("LOCALAPPDATA")
                    .then(|| PathBuf::from(value))
            }),
        })
        .collect()
}

/// A path on a drive of this computer: never a network share, never a
/// device such as a pipe (the service would reach out as itself to them).
fn on_a_drive(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    let mut parts = path.components();
    matches!(
        parts.next(),
        Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_))
    ) && matches!(parts.next(), Some(Component::RootDir))
}

/// The notices of the helpers that are the real one of the user at the
/// console: the service's own copy of the program, started as a helper, run
/// by that user's account (nobody else can run a program as them).
fn choose(found: &[Found], program: &Path, sid: &str) -> Vec<Notice> {
    let same = |a: &Path, b: &Path| {
        a.as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(&b.as_os_str().to_string_lossy())
    };
    found
        .iter()
        .filter(|f| f.user.as_deref() == Some(sid))
        .filter(|f| f.program.as_deref().is_some_and(|p| same(p, program)))
        .filter(|f| f.command.iter().skip(1).any(|a| a == "screen-helper"))
        .filter_map(|f| {
            let local = f.local.as_deref().filter(|l| on_a_drive(l))?;
            let notice = Notice::read(local)?;
            (notice.pid == f.pid).then_some(notice)
        })
        .collect()
}

/// A SID as the system writes it: `S-1-5-21-…`.
fn parse_sid(text: &str) -> Option<String> {
    let sid = text.trim();
    let ok = sid.len() < 128
        && sid.starts_with("S-1-")
        && sid.bytes().all(|b| b == b'-' || b.is_ascii_alphanumeric());
    ok.then(|| sid.to_owned())
}

/// The account of the user at the console (the one in front of the screen),
/// as a SID. Windows Home has no `query.exe`, so this asks the management
/// store; it needs no programming interface of its own.
pub(crate) async fn console_user(fresh: bool) -> Option<String> {
    // Asking takes a second, so what only looks takes the last answer, also
    // "nobody". What acts asks anew: the user may have been switched.
    static KNOWN: std::sync::Mutex<Option<(std::time::Instant, Option<String>)>> =
        std::sync::Mutex::new(None);
    const AGE: Duration = Duration::from_secs(15);
    if !fresh
        && let Ok(known) = KNOWN.lock()
        && let Some((at, sid)) = known.as_ref()
        && at.elapsed() < AGE
    {
        return sid.clone();
    }
    let sid = ask_console_user().await;
    if let Ok(mut known) = KNOWN.lock() {
        *known = Some((std::time::Instant::now(), sid.clone()));
    }
    sid
}

async fn ask_console_user() -> Option<String> {
    const SCRIPT: &str = r#"$ErrorActionPreference = 'Stop'
$u = (Get-CimInstance Win32_ComputerSystem).UserName
if (-not $u) { exit 3 }
$d, $n = $u -split '\\', 2
$f = "Domain='" + $d.Replace("'", "\'") + "'"
$a = Get-CimInstance Win32_UserAccount -Filter $f | Where-Object { $_.Name -eq $n } | Select-Object -First 1
if (-not $a) { exit 4 }
$a.SID
"#;
    let root = std::env::var_os("SystemRoot")?;
    let program = Path::new(&root)
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    let out = tokio::time::timeout(
        Duration::from_secs(20),
        tokio::process::Command::new(program)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
            ])
            .arg("-Command")
            .arg(SCRIPT)
            .stdin(std::process::Stdio::null())
            .kill_on_drop(true)
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    out.status
        .success()
        .then(|| parse_sid(&String::from_utf8_lossy(&out.stdout)))
        .flatten()
}

async fn open(path: &str) -> io::Result<NamedPipeClient> {
    let mut tries = 0;
    loop {
        match ClientOptions::new().open(path) {
            Err(e) if e.raw_os_error() == Some(PIPE_BUSY) && tries < 20 => {
                tries += 1;
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            other => return other,
        }
    }
}

/// The helpers of the user at the console, as their notices say.
async fn notices(fresh: bool) -> io::Result<Vec<Notice>> {
    let none = |what: &str| io::Error::new(io::ErrorKind::NotFound, what.to_owned());
    let program = helper_program().ok_or_else(|| none("no program"))?;
    let sid = console_user(fresh)
        .await
        .ok_or_else(|| none("no console user"))?;
    let listed = tokio::task::spawn_blocking(move || choose(&list(), &program, &sid));
    let found = tokio::time::timeout(Duration::from_secs(20), listed)
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "listing the helpers"))?
        .map_err(io::Error::other)?;
    Ok(found)
}

/// The helper of the user at the console: its pipe and the first bytes
/// it said. A session that cannot be seen (locked, disconnected) answers
/// nothing and the next helper is tried.
pub async fn connect() -> io::Result<(NamedPipeClient, [u8; 12])> {
    let notices = notices(true).await?;
    connect_any(&notices).await
}

/// A second pipe of the helper of the user at the console, for a stream of
/// files; `NotFound` means nobody is there.
pub async fn files_pipe() -> io::Result<NamedPipeClient> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, "no helper");
    for notice in &notices(true).await? {
        match open(&format!(r"\\.\pipe\{}-ctl", notice.pipe)).await {
            Ok(client) => return Ok(client),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// What the helper of the user at the console said to a request.
pub enum Reply {
    Done(serde_json::Value),
    Refused { code: String, detail: String },
}

/// Asks the helper of the user at the console to do something in that
/// user's session. `NotFound` means nobody is there to do it.
pub async fn session(request: &serde_json::Value) -> io::Result<Reply> {
    let reading = matches!(request["do"].as_str(), Some("windows" | "sound.get"));
    let notices = notices(!reading).await?;
    let mut last = io::Error::new(io::ErrorKind::NotFound, "no helper");
    for notice in &notices {
        let path = format!(r"\\.\pipe\{}-ctl", notice.pipe);
        match ask(&path, request).await {
            Ok(reply) => return Ok(reply),
            Err(e) => last = e,
        }
    }
    Err(last)
}

async fn ask(path: &str, request: &serde_json::Value) -> io::Result<Reply> {
    let mut client = open(path).await?;
    let mut line = request.to_string();
    line.push('\n');
    client.write_all(line.as_bytes()).await?;
    client.flush().await?;
    let mut said = String::new();
    tokio::time::timeout(
        Duration::from_secs(40),
        tokio::io::BufReader::new(client.take(control::LONGEST * 8)).read_line(&mut said),
    )
    .await
    .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "helper silent"))??;
    let said: serde_json::Value = serde_json::from_str(&said)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    if let Some(code) = said["error"].as_str() {
        return Ok(Reply::Refused {
            code: code.to_owned(),
            detail: said["detail"].as_str().unwrap_or_default().to_owned(),
        });
    }
    Ok(Reply::Done(said["ok"].clone()))
}

async fn connect_any(notices: &[Notice]) -> io::Result<(NamedPipeClient, [u8; 12])> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, "no helper");
    for notice in notices {
        let path = format!(r"\\.\pipe\{}", notice.pipe);
        let mut client = match open(&path).await {
            Ok(client) => client,
            Err(e) => {
                last = e;
                continue;
            }
        };
        let mut banner = [0u8; 12];
        match tokio::time::timeout(BANNER_WITHIN, client.read_exact(&mut banner)).await {
            Ok(Ok(_)) if banner.starts_with(b"RFB ") => return Ok((client, banner)),
            Ok(Err(e)) => last = e,
            _ => last = io::Error::new(io::ErrorKind::TimedOut, "helper silent"),
        }
    }
    Err(last)
}

/// Stops the helpers (they run the copy, never the service's program).
#[cfg(not(test))]
fn stop_helpers(program: &Path) {
    let Ok(mut system) = System::new() else {
        return;
    };
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    for process in system.processes().values() {
        if process
            .exe()
            .is_some_and(|p| p.as_os_str().eq_ignore_ascii_case(program.as_os_str()))
        {
            process.kill();
        }
    }
}

/// Makes the helper's copy of this program, with the old helpers gone.
#[cfg(not(test))]
fn refresh_copy() -> io::Result<PathBuf> {
    let own = std::env::current_exe()?;
    let program = helper_program().ok_or_else(|| io::Error::other("no program"))?;
    stop_helpers(&program);
    let temporary = program.with_extension("new");
    let mut tries = 0;
    loop {
        let done =
            std::fs::copy(&own, &temporary).and_then(|_| std::fs::rename(&temporary, &program));
        match done {
            Ok(()) => return Ok(program),
            Err(e) if tries >= 10 => return Err(e),
            Err(_) => {
                tries += 1;
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    }
}

/// Makes the helper's copy, registers the task that starts a helper at each
/// logon, and starts one in the sessions that are open already. Safe to run
/// again; the service does it each time it starts.
#[cfg(not(test))]
pub async fn keep_helper() {
    let program = match tokio::task::spawn_blocking(refresh_copy).await {
        Ok(Ok(program)) => program,
        Ok(Err(e)) => return tracing::warn!(err = %e, "screen helper program not copied"),
        Err(_) => return,
    };
    let script = format!(
        r#"$ErrorActionPreference = 'Stop'
$exe = '{exe}'
$action = New-ScheduledTaskAction -Execute "$env:SystemRoot\System32\conhost.exe" -Argument ('--headless "' + $exe + '" screen-helper')
$trigger = New-ScheduledTaskTrigger -AtLogOn
$principal = New-ScheduledTaskPrincipal -GroupId 'S-1-5-32-545' -RunLevel Limited
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances Parallel -StartWhenAvailable -Priority 4
Register-ScheduledTask -TaskName '{TASK}' -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Force | Out-Null
Start-ScheduledTask -TaskName '{TASK}'
"#,
        exe = program.display().to_string().replace('\'', "''")
    );
    let run = tokio::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
        ])
        .arg("-Command")
        .arg(script)
        .stdin(std::process::Stdio::null())
        .output();
    match tokio::time::timeout(Duration::from_secs(60), run).await {
        Ok(Ok(out)) if out.status.success() => tracing::info!("screen helper task registered"),
        Ok(Ok(out)) => tracing::warn!(
            code = ?out.status.code(),
            said = %String::from_utf8_lossy(&out.stderr).chars().take(300).collect::<String>(),
            "screen helper task not registered"
        ),
        Ok(Err(e)) => tracing::warn!(err = %e, "screen helper task not registered"),
        Err(_) => tracing::warn!("screen helper task timed out"),
    }
}

mod carry;
mod control;

#[cfg(test)]
mod tests;
