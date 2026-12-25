//! What only the user's own session can do for the management page: lock
//! the screen, open a file or a page in front of the people in the room, set
//! the loudspeaker. The service is SYSTEM in session 0 and sees none of that
//! desktop; the helper (W.4) sits in it, as the user, and does these on a
//! second pipe beside the picture's. One JSON line goes in, one comes back:
//! `{"do":"lock"}` → `{"ok":null}` or `{"error":"code","detail":"…"}`.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use super::carry;

use serde_json::{Value, json};
use tokio::io::{
    AsyncBufReadExt as _, AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _, BufReader,
};

/// A request is a line or two; more is not one.
pub const LONGEST: u64 = 8192;
/// The longest an action may take.
const WITHIN: Duration = Duration::from_secs(25);
/// Windows: no console window for a program that has none to show.
pub(super) const NO_WINDOW: u32 = 0x0800_0000;
/// Things that run when they are "opened": what a page offers to open is
/// documents, pictures and folders, never programs.
const RUNS: &[&str] = &[
    "exe",
    "com",
    "bat",
    "cmd",
    "ps1",
    "psm1",
    "psd1",
    "vbs",
    "vbe",
    "js",
    "jse",
    "wsf",
    "wsh",
    "msi",
    "msp",
    "scr",
    "pif",
    "reg",
    "cpl",
    "hta",
    "lnk",
    "url",
    "jar",
    "dll",
    "sys",
    "msc",
    "appx",
    "msix",
    "appref-ms",
    "application",
    "gadget",
    "inf",
    "sct",
    "settingcontent-ms",
];

fn refused(code: &str, detail: impl Into<String>) -> Value {
    json!({ "error": code, "detail": detail.into() })
}

/// Serves one connection: a line in, a line out. `take` and `give` go on with
/// the stream of files (see `carry`).
pub async fn serve_one<S>(stream: S)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (from, mut to) = tokio::io::split(stream);
    let mut from = BufReader::new(from);
    let mut line = String::new();
    let read = tokio::time::timeout(
        Duration::from_secs(5),
        (&mut from).take(LONGEST).read_line(&mut line),
    )
    .await;
    let answer = match read {
        Ok(Ok(n)) if n > 0 => match serde_json::from_str::<Value>(&line) {
            Ok(request) if request["do"] == "take" => {
                return carry::take(&request, from, to).await;
            }
            Ok(request) if request["do"] == "give" => {
                return carry::give(&request, from, to).await;
            }
            Ok(request) => tokio::time::timeout(WITHIN, handle(&request))
                .await
                .unwrap_or_else(|_| refused("gecikti", "oturum yardımcısı")),
            Err(_) => refused("istek", "json"),
        },
        _ => return,
    };
    let mut text = answer.to_string();
    text.push('\n');
    let _ = to.write_all(text.as_bytes()).await;
    let _ = to.flush().await;
}

pub async fn handle(request: &Value) -> Value {
    match request["do"].as_str().unwrap_or_default() {
        "lock" => lock().await,
        "logoff" => log_off().await,
        "open" => open(request).await,
        "printer.main" => default_printer(request).await,
        "wallpaper" => wallpaper(request).await,
        "profile" => profile(),
        "windows" => windows().await,
        "window.close" => window(request, false).await,
        "window.kill" => window(request, true).await,
        "message" => message(request),
        "sound.test" => sound_test().await,
        "idle" => idle().await,
        "close-all" => close_all().await,
        "clean" => clean().await,
        "sound.get" => sound(-1, -1).await,
        "sound.set" => {
            let level = match request["level"].as_i64() {
                None => -1,
                Some(l) if (0..=100).contains(&l) => l,
                Some(_) => return refused("istek", "level"),
            };
            let muted = match request["muted"].as_bool() {
                None => -1,
                Some(m) => i64::from(m),
            };
            sound(level, muted).await
        }
        other => refused("bilinmiyor", other),
    }
}

/// The profile folder of the user this helper runs for.
fn profile() -> Value {
    match std::env::var("USERPROFILE") {
        Ok(folder) => json!({ "ok": folder }),
        Err(_) => refused("yok", "USERPROFILE"),
    }
}

async fn lock() -> Value {
    let root = std::env::var_os("SystemRoot").unwrap_or_default();
    let run = tokio::process::Command::new(Path::new(&root).join("System32").join("rundll32.exe"))
        .args(["user32.dll,LockWorkStation"])
        .creation_flags(NO_WINDOW)
        .status()
        .await;
    match run {
        Ok(s) if s.success() => json!({ "ok": null }),
        Ok(s) => refused("olmadi", format!("rundll32: {s}")),
        Err(e) => refused("program", e.to_string()),
    }
}

/// Ends the session, open programs with it: the page warned of exactly that.
async fn log_off() -> Value {
    let root = std::env::var_os("SystemRoot").unwrap_or_default();
    let run = tokio::process::Command::new(Path::new(&root).join("System32").join("shutdown.exe"))
        .args(["/l", "/f"])
        .creation_flags(NO_WINDOW)
        .status()
        .await;
    match run {
        Ok(s) if s.success() => json!({ "ok": null }),
        Ok(s) => refused("olmadi", format!("shutdown: {s}")),
        Err(e) => refused("program", e.to_string()),
    }
}

/// The folder of the Start menu everybody has.
fn start_menu() -> Option<PathBuf> {
    let data = std::env::var_os("ProgramData")?;
    Some(
        Path::new(&data)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs"),
    )
}

/// Whether a path is a document, picture or folder, or (with `program`) a
/// shortcut of the Start menu; the path to hand on, or why not.
fn target(request: &Value) -> Result<String, Value> {
    let text = request["target"].as_str().unwrap_or_default();
    if text.is_empty() || text.len() > 2000 || text.chars().any(char::is_control) {
        return Err(refused("istek", "target"));
    }
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        let host = lower
            .split_once("//")
            .and_then(|(_, r)| r.split(['/', '?', '#']).next());
        if host.is_none_or(str::is_empty) || text.contains(char::is_whitespace) {
            return Err(refused("istek", "target"));
        }
        return Ok(text.to_owned());
    }
    let path = PathBuf::from(text.replace('/', "\\"));
    if !super::on_a_drive(&path) {
        return Err(refused("istek", "target"));
    }
    let path = std::fs::canonicalize(&path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => refused("yok", text),
        _ => refused("izin", e.to_string()),
    })?;
    let ext = path
        .extension()
        .map_or_else(String::new, |e| e.to_string_lossy().to_ascii_lowercase());
    let shortcut = request["program"] == true;
    if shortcut {
        let inside = start_menu()
            .and_then(|m| std::fs::canonicalize(m).ok())
            .is_some_and(|m| path.starts_with(&m));
        if !inside || ext != "lnk" {
            return Err(refused("program", text));
        }
    } else if RUNS.contains(&ext.as_str()) {
        return Err(refused("program", "program dosyası açılmaz"));
    }
    // `\\?\C:\…` is how the system spells it; the shell wants `C:\…`.
    let shown = path.to_string_lossy();
    Ok(shown.trim_prefix(r"\\?\").to_owned())
}

/// One word for `explorer.exe`, which reads its command line in its own way:
/// outside quotes a comma or `=` ends the word, and the documents folder opens
/// instead (measured 2026-12-25). `Command::arg` quotes only for spaces.
fn shell_word(what: &str) -> String {
    format!("\"{}\"", what.replace('"', "%22"))
}

async fn open(request: &Value) -> Value {
    let what = match target(request) {
        Ok(what) => what,
        Err(refusal) => return refusal,
    };
    if request["program"] == true && request["once"] == true && is_open(&what).await {
        return json!({ "ok": null });
    }
    let root = std::env::var_os("SystemRoot").unwrap_or_default();
    let started = tokio::process::Command::new(Path::new(&root).join("explorer.exe"))
        .raw_arg(shell_word(&what))
        .stdin(Stdio::null())
        .spawn();
    match started {
        // The shell hands it on and ends; nobody waits for the program.
        Ok(mut child) => {
            tokio::spawn(async move {
                let _ = child.wait().await;
            });
            json!({ "ok": null })
        }
        Err(e) => refused("program", e.to_string()),
    }
}

/// Makes a printer this user's default, and keeps Windows from choosing the
/// last used one instead.
async fn default_printer(request: &Value) -> Value {
    let name = request["name"].as_str().unwrap_or_default();
    let script = format!("$name = {}\n{DEFAULT}", crate::winmgmt::shell::quote(name));
    match crate::winmgmt::shell::run(&script, Duration::from_secs(20)).await {
        Ok(_) => json!({ "ok": null }),
        Err(e) => refused(e.code, e.detail),
    }
}

/// The wallpaper of the one at the console; with `path` or `style` it is
/// changed first. Answers what is there now.
async fn wallpaper(request: &Value) -> Value {
    let part =
        |name: &str| crate::winmgmt::shell::quote(request[name].as_str().unwrap_or_default());
    let script = format!(
        "$path = {}; $style = {}\n{WALLPAPER}",
        part("path"),
        part("style")
    );
    match crate::winmgmt::shell::json(&script, Duration::from_secs(20)).await {
        Ok(now) => json!({ "ok": now }),
        Err(e) => refused(e.code, e.detail),
    }
}

/// Windows changes the picture only when the system is told (20 with 3:
/// write it down and tell every window); the fit is read from the registry
/// at that moment.
const WALLPAPER: &str = r#"
$desk = 'HKCU:\Control Panel\Desktop'
if ($style) {
  Set-ItemProperty $desk -Name WallpaperStyle -Value @{ zoom = '10'; scaled = '6'; stretched = '2'; centered = '0' }[$style]
  Set-ItemProperty $desk -Name TileWallpaper -Value '0'
}
if ($path -or $style) {
  if (-not $path) { $path = [string](Get-ItemProperty $desk).WallPaper }
  Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public static class Desk { [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] public static extern bool SystemParametersInfo(int action, int size, string path, int flags); }'
  if (-not [Desk]::SystemParametersInfo(20, 0, $path, 3)) { throw 'wallpaper refused' }
}
$now = Get-ItemProperty $desk
@{ user = $env:USERNAME; wallpaper = [string]$now.WallPaper; fit = [string]$now.WallpaperStyle; tile = [string]$now.TileWallpaper } | ConvertTo-Json -Compress
"#;

const DEFAULT: &str = r"
if (-not (Get-CimInstance Win32_Printer | Where-Object { $_.Name -eq $name })) { throw 'TP:yok' }
$key = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Windows'
Set-ItemProperty $key -Name LegacyDefaultPrinterMode -Value 1 -Type DWord
[void](New-Object -ComObject WScript.Network).SetDefaultPrinter($name)
";

/// Whether the program of a Start menu shortcut already has a window; that
/// one is brought to the front. One started with words of its own is another
/// thing each time.
async fn is_open(shortcut: &str) -> bool {
    let script = format!(
        "$link = {}\n{RUNNING}",
        crate::winmgmt::shell::quote(shortcut)
    );
    crate::winmgmt::shell::run(&script, Duration::from_secs(15))
        .await
        .is_ok_and(|said| said == "open")
}

const RUNNING: &str = r"
$s = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
$t = $s.TargetPath
if (-not $t -or $s.Arguments) { 'closed'; return }
$p = Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.Path -eq $t } | Select-Object -First 1
if (-not $p) { 'closed'; return }
Add-Type -AssemblyName Microsoft.VisualBasic
try { [Microsoft.VisualBasic.Interaction]::AppActivate($p.Id) } catch { }
'open'
";

/// A window of the desktop, as the page lists it.
struct Seen {
    id: u32,
    pid: u32,
    program: String,
    title: String,
}

fn seen() -> Vec<Seen> {
    xcap::Window::all()
        .unwrap_or_default()
        .iter()
        .filter_map(|w| {
            let title = w.title().ok()?;
            let program = w.app_name().unwrap_or_default();
            if title.trim().is_empty() || program.to_lowercase().starts_with("tahtapilot") {
                return None;
            }
            Some(Seen {
                id: w.id().ok()?,
                pid: w.pid().ok()?,
                program,
                title,
            })
        })
        .collect()
}

async fn windows() -> Value {
    let all = tokio::task::spawn_blocking(seen).await.unwrap_or_default();
    let rows: Vec<Value> = all
        .iter()
        .map(|w| json!({ "id": w.id, "program": w.program, "title": w.title }))
        .collect();
    json!({ "ok": rows })
}

/// Whether a program is one that is never ended: the shell and this program.
/// It is known by its file's name; what a window calls its program is in the
/// system's language ("Windows Gezgini").
fn kept(image: &str) -> bool {
    let image = image.to_ascii_lowercase();
    image == "explorer.exe" || image.starts_with("tahtapilot")
}

fn end(pid: u32) -> Value {
    let pid = sysinfo::Pid::from_u32(pid);
    let Ok(mut system) = sysinfo::System::new() else {
        return refused("program", "işlemler okunamadı");
    };
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    let Some(process) = system.process(pid) else {
        return refused("yok", pid.to_string());
    };
    if kept(&process.name().to_string_lossy()) {
        return refused("program", "Bu program kapatılamaz");
    }
    if process.kill() {
        json!({ "ok": null })
    } else {
        refused("program", "kapatılamadı")
    }
}

/// Asks a window to close, or ends its program. The window must be one the
/// list has.
async fn window(request: &Value, kill: bool) -> Value {
    let Some(id) = request["id"].as_u64().and_then(|n| u32::try_from(n).ok()) else {
        return refused("istek", "id");
    };
    let all = tokio::task::spawn_blocking(seen).await.unwrap_or_default();
    let Some(found) = all.iter().find(|w| w.id == id) else {
        return refused("yok", id.to_string());
    };
    if kill {
        return end(found.pid);
    }
    let script = format!("$h = {id}\n{CLOSE}");
    match crate::winmgmt::shell::run(&script, Duration::from_secs(20)).await {
        Ok(_) => json!({ "ok": null }),
        Err(e) => refused(e.code, e.detail),
    }
}

/// Sends `WM_CLOSE` to one window, as its close button does.
const CLOSE: &str = r#"
Add-Type -Namespace TahtaPilot -Name Window -MemberDefinition '[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr window, uint message, System.IntPtr w, System.IntPtr l);'
[void][TahtaPilot.Window]::PostMessage([IntPtr]$h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
"#;

/// Shows words over everything else; without `stays` they go by themselves.
/// The text goes in the environment, so it is never part of the script.
fn message(request: &Value) -> Value {
    let text = request["text"].as_str().unwrap_or_default().trim();
    if text.is_empty() || text.chars().count() > 500 {
        return refused("istek", "text");
    }
    let seconds = shown_for(request);
    let started = crate::winmgmt::shell::detached(
        &format!("$seconds = {seconds}\n{MESSAGE}"),
        &[("TAHTAPILOT_TEXT", text)],
    );
    match started {
        Ok(()) => json!({ "ok": null }),
        Err(e) => refused(e.code, e.detail),
    }
}

/// Seconds a message stays; nothing is until somebody closes it.
fn shown_for(request: &Value) -> u64 {
    match request["seconds"].as_u64() {
        _ if request["stays"] == true => 0,
        Some(s @ 1..=120) => s,
        _ => 20,
    }
}

const MESSAGE: &str = r"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[System.Windows.Forms.Application]::EnableVisualStyles()
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
$form = New-Object System.Windows.Forms.Form
$form.Text = 'Tahta mesajı'
$form.FormBorderStyle = 'FixedDialog'
$form.MaximizeBox = $false; $form.MinimizeBox = $false
$form.StartPosition = 'CenterScreen'
$form.TopMost = $true
$form.BackColor = [System.Drawing.Color]::FromArgb(20, 36, 70)
$form.Size = New-Object System.Drawing.Size([int]($screen.Width * 0.7), [int]($screen.Height * 0.6))
$label = New-Object System.Windows.Forms.Label
$label.Dock = 'Fill'; $label.TextAlign = 'MiddleCenter'; $label.UseMnemonic = $false
$label.ForeColor = [System.Drawing.Color]::White
$label.Padding = New-Object System.Windows.Forms.Padding(40, 20, 40, 20)
$label.Text = $env:TAHTAPILOT_TEXT
$button = New-Object System.Windows.Forms.Button
$button.Text = 'Tamam'; $button.Dock = 'Bottom'; $button.Height = [int]($screen.Height * 0.08)
$button.Font = New-Object System.Drawing.Font('Segoe UI', 18)
$button.BackColor = [System.Drawing.Color]::White
$button.Add_Click({ $form.Close() })
$form.Controls.Add($label); $form.Controls.Add($button)
# As large as all of the text still fits.
$size = [single][math]::Max(24, $screen.Height / 22)
$room = New-Object System.Drawing.Size(($form.ClientSize.Width - 80), [int]::MaxValue)
$height = $form.ClientSize.Height - $button.Height - 40
while ($true) {
  $label.Font = New-Object System.Drawing.Font('Segoe UI', $size)
  $need = [System.Windows.Forms.TextRenderer]::MeasureText($label.Text, $label.Font, $room, [System.Windows.Forms.TextFormatFlags]::WordBreak)
  if ($size -le 14 -or ($need.Height -le $height -and $need.Width -le $room.Width)) { break }
  $size = $size - 2
}
if ($seconds -gt 0) {
  $timer = New-Object System.Windows.Forms.Timer
  $timer.Interval = $seconds * 1000
  $timer.Add_Tick({ $form.Close() })
  $timer.Start()
}
[System.Windows.Forms.Application]::Run($form)
";

async fn sound_test() -> Value {
    // A file of its own: a system sound is silent under the "no sounds" scheme.
    let script = "(New-Object System.Media.SoundPlayer (Join-Path $env:SystemRoot 'Media\\tada.wav')).PlaySync()";
    match crate::winmgmt::shell::run(script, Duration::from_secs(15)).await {
        Ok(_) => json!({ "ok": null }),
        Err(e) => refused(e.code, e.detail),
    }
}

async fn sound(level: i64, muted: i64) -> Value {
    let script = format!("$level = {level}; $mute = {muted}\n{SOUND}");
    match crate::winmgmt::shell::json(&script, Duration::from_secs(20)).await {
        Ok(state) => json!({ "ok": state }),
        Err(e) => refused(e.code, e.detail),
    }
}

/// The default loudspeaker's level and mute, through the audio endpoint
/// interface; PowerShell compiles the few lines it needs.
const SOUND: &str = r#"
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioEndpointVolume {
  int f(); int g(); int h(); int i();
  int SetMasterVolumeLevelScalar(float level, Guid context);
  int j();
  int GetMasterVolumeLevelScalar(out float level);
  int k(); int l(); int m(); int n();
  int SetMute([MarshalAs(UnmanagedType.Bool)] bool mute, Guid context);
  int GetMute(out bool mute);
}
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDevice { int Activate(ref Guid id, int context, int parameters, out IAudioEndpointVolume volume); }
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceEnumerator { int f(); int GetDefaultAudioEndpoint(int flow, int role, out IMMDevice device); }
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumeratorObject { }
public class Audio {
  static IAudioEndpointVolume Volume() {
    var enumerator = new MMDeviceEnumeratorObject() as IMMDeviceEnumerator;
    IMMDevice device;
    Marshal.ThrowExceptionForHR(enumerator.GetDefaultAudioEndpoint(0, 1, out device));
    IAudioEndpointVolume volume;
    Guid id = typeof(IAudioEndpointVolume).GUID;
    Marshal.ThrowExceptionForHR(device.Activate(ref id, 23, 0, out volume));
    return volume;
  }
  public static float Level { get { float v; Marshal.ThrowExceptionForHR(Volume().GetMasterVolumeLevelScalar(out v)); return v; } set { Marshal.ThrowExceptionForHR(Volume().SetMasterVolumeLevelScalar(value, Guid.Empty)); } }
  public static bool Muted { get { bool m; Marshal.ThrowExceptionForHR(Volume().GetMute(out m)); return m; } set { Marshal.ThrowExceptionForHR(Volume().SetMute(value, Guid.Empty)); } }
}
'@
if ($level -ge 0) { [Audio]::Level = [single]($level / 100.0) }
if ($mute -ge 0) { [Audio]::Muted = ($mute -eq 1) }
@{ level = [int][math]::Round([Audio]::Level * 100); muted = [Audio]::Muted } | ConvertTo-Json -Compress
"#;

/// How long nobody has touched this session, whether sound plays in it, and
/// how long this helper has run, which is since the login.
async fn idle() -> Value {
    let age = tokio::task::spawn_blocking(session_age)
        .await
        .ok()
        .flatten();
    match crate::winmgmt::shell::json(IDLE, Duration::from_secs(20)).await {
        Ok(mut state) => {
            state["age"] = json!(age.unwrap_or(0));
            json!({ "ok": state })
        }
        Err(e) => refused(e.code, e.detail),
    }
}

/// How long this session's desktop has run: since the login. The helper's own
/// age would begin anew with every update of the service.
fn session_age() -> Option<u64> {
    let own = sysinfo::Pid::from_u32(std::process::id());
    let mut system = sysinfo::System::new().ok()?;
    system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let session = system.process(own)?.session_id()?;
    system
        .processes()
        .values()
        .filter(|p| p.session_id() == Some(session))
        .filter(|p| p.name().eq_ignore_ascii_case("explorer.exe"))
        .map(sysinfo::Process::run_time)
        .max()
}

/// The last touch from the system, and the loudest moment of one second on
/// the default loudspeaker; with no loudspeaker nothing plays.
const IDLE: &str = r#"
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
[StructLayout(LayoutKind.Sequential)] public struct LASTINPUTINFO { public uint cbSize; public uint dwTime; }
[Guid("C02216F6-8C67-4B5B-9D00-D008E73E0064"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioMeterInformation { int GetPeakValue(out float peak); }
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDevice { int Activate(ref Guid id, int context, int parameters, out IAudioMeterInformation meter); }
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceEnumerator { int f(); int GetDefaultAudioEndpoint(int flow, int role, out IMMDevice device); }
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumeratorObject { }
public class Room {
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LASTINPUTINFO info);
  public static uint Idle() {
    LASTINPUTINFO info = new LASTINPUTINFO();
    info.cbSize = (uint)Marshal.SizeOf(info);
    if (!GetLastInputInfo(ref info)) throw new Exception("GetLastInputInfo");
    return unchecked((uint)Environment.TickCount - info.dwTime) / 1000;
  }
  public static float Peak() {
    var enumerator = new MMDeviceEnumeratorObject() as IMMDeviceEnumerator;
    IMMDevice device;
    Marshal.ThrowExceptionForHR(enumerator.GetDefaultAudioEndpoint(0, 1, out device));
    IAudioMeterInformation meter;
    Guid id = typeof(IAudioMeterInformation).GUID;
    Marshal.ThrowExceptionForHR(device.Activate(ref id, 23, 0, out meter));
    float peak;
    Marshal.ThrowExceptionForHR(meter.GetPeakValue(out peak));
    return peak;
  }
}
'@
$peak = 0
for ($n = 0; $n -lt 10; $n++) {
  try { $peak = [math]::Max($peak, [Room]::Peak()) } catch { }
  Start-Sleep -Milliseconds 100
}
@{ idle = [int64][Room]::Idle(); playing = [bool]($peak -gt 0.001) } | ConvertTo-Json -Compress
"#;

/// The script that presses the close button of those of these windows that
/// the task bar shows, and says which they were: tool bars and the dialogs of
/// a window stay, as on Pardus.
fn close_script(ids: &[String]) -> String {
    format!("$all = @({})\n{CLOSE_ALL}", ids.join(","))
}

const CLOSE_ALL: &str = r#"
Add-Type -Namespace TahtaPilot -Name Taskbar -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr window, uint message, System.IntPtr w, System.IntPtr l);
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern int GetWindowLong(System.IntPtr window, int index);
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern System.IntPtr GetWindow(System.IntPtr window, uint command);
'@
$closed = @()
foreach ($h in $all) {
  $window = [IntPtr][int64]$h
  $style = [TahtaPilot.Taskbar]::GetWindowLong($window, -20)
  if ($style -band 0x80) { continue }
  if ([TahtaPilot.Taskbar]::GetWindow($window, 4) -ne [IntPtr]::Zero -and -not ($style -band 0x40000)) { continue }
  [void][TahtaPilot.Taskbar]::PostMessage($window, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
  $closed += [int64]$h
}
ConvertTo-Json -InputObject @($closed) -Compress
"#;

/// Presses the close button of every window and waits a while; a program that
/// asks about unsaved work keeps its window, and is named.
async fn close_all() -> Value {
    let all = tokio::task::spawn_blocking(seen).await.unwrap_or_default();
    let listed: Vec<String> = all.iter().map(|w| w.id.to_string()).collect();
    if listed.is_empty() {
        return json!({ "ok": { "closed": 0, "left": [] } });
    }
    let script = close_script(&listed);
    let asked = match crate::winmgmt::shell::json(&script, Duration::from_secs(12)).await {
        Ok(said) => said,
        Err(e) => return refused(e.code, e.detail),
    };
    let ids: Vec<String> = asked
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
        .map(|id| id.to_string())
        .collect();
    let mut left = Vec::new();
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let now = tokio::task::spawn_blocking(seen).await.unwrap_or_default();
        left = now
            .into_iter()
            .filter(|w| ids.contains(&w.id.to_string()))
            .collect();
        if left.is_empty() {
            break;
        }
    }
    let closed = ids.len() - left.len();
    let mut names: Vec<String> = left.into_iter().map(|w| w.program).collect();
    names.sort();
    names.dedup();
    json!({ "ok": { "closed": closed, "left": names } })
}

/// The user's temporary folder and the browsers' caches, old files only. As
/// the user: a link put there leads nowhere they could not go anyway.
async fn clean() -> Value {
    let done = tokio::task::spawn_blocking(|| {
        let until = std::time::Instant::now() + Duration::from_secs(18);
        sweep(cache_folders(), until)
    })
    .await;
    match done {
        Ok((freed, more)) => json!({ "ok": { "freed": freed, "more": more } }),
        Err(e) => refused("program", e.to_string()),
    }
}

fn cache_folders() -> Vec<PathBuf> {
    let mut folders = vec![std::env::temp_dir()];
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
        return folders;
    };
    let inside = |of: PathBuf| {
        std::fs::read_dir(of)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
    };
    for browser in [r"Google\Chrome\User Data", r"Microsoft\Edge\User Data"] {
        for profile in inside(local.join(browser)) {
            folders.push(profile.join("Cache"));
            folders.push(profile.join("Code Cache"));
        }
    }
    for profile in inside(local.join(r"Mozilla\Firefox\Profiles")) {
        folders.push(profile.join("cache2"));
    }
    folders
}

/// Removes old files under the folders until `until`; says the bytes freed
/// and whether time ran out. Links are not followed.
fn sweep(mut folders: Vec<PathBuf>, until: std::time::Instant) -> (u64, bool) {
    use std::os::windows::fs::MetadataExt as _;
    let now = std::time::SystemTime::now();
    let mut freed = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if std::time::Instant::now() >= until {
                return (freed, true);
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            // The mark of a link or junction.
            if meta.file_attributes() & crate::winmgmt::tasks::REPARSE != 0 {
                continue;
            }
            if meta.is_dir() {
                folders.push(entry.path());
            } else if crate::winmgmt::tasks::is_old(&meta, now)
                && std::fs::remove_file(entry.path()).is_ok()
            {
                freed += meta.len();
            }
        }
    }
    (freed, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target_of(request: &Value) -> Result<String, String> {
        target(request).map_err(|e| e["error"].as_str().unwrap_or_default().to_owned())
    }

    #[test]
    fn a_message_stays_as_long_as_asked_within_bounds() {
        assert_eq!(shown_for(&json!({})), 20);
        assert_eq!(shown_for(&json!({ "seconds": 60 })), 60);
        assert_eq!(shown_for(&json!({ "seconds": 3600 })), 20);
        assert_eq!(shown_for(&json!({ "seconds": 60, "stays": true })), 0);
    }

    #[tokio::test]
    async fn the_scripts_of_the_room_run() {
        let said = crate::winmgmt::shell::json(IDLE, Duration::from_secs(60)).await;
        let said = said.unwrap();
        assert!(
            said["idle"].is_u64() && said["playing"].is_boolean(),
            "{said}"
        );
        // No window of that number: nothing is closed.
        let none = crate::winmgmt::shell::json(&close_script(&[]), Duration::from_secs(60)).await;
        assert_eq!(none.unwrap(), json!([]));
        assert!(!is_open(r"C:\yok\yok.lnk").await);
    }

    #[test]
    fn a_sweep_takes_old_files_and_does_not_follow_links() {
        use std::os::windows::fs::FileTimesExt as _;
        let dir = tempfile::tempdir().unwrap();
        let ago = std::time::SystemTime::now() - Duration::from_hours(60 * 24);
        let times = std::fs::FileTimes::new()
            .set_created(ago)
            .set_accessed(ago)
            .set_modified(ago);
        let file = |path: PathBuf| {
            std::fs::write(&path, "12345").unwrap();
            let open = std::fs::File::options().write(true).open(&path).unwrap();
            open.set_times(times).unwrap();
            path
        };
        let cache = dir.path().join("cache");
        let outside = dir.path().join("outside");
        std::fs::create_dir_all(cache.join("in")).unwrap();
        std::fs::create_dir(&outside).unwrap();
        let old = file(cache.join("in").join("old"));
        let kept = file(outside.join("kept"));
        let junction = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(cache.join("link"))
            .arg(&outside)
            .output()
            .unwrap();
        assert!(junction.status.success(), "{junction:?}");
        let new = cache.join("new");
        std::fs::write(&new, "x").unwrap();
        let until = std::time::Instant::now() + Duration::from_secs(10);
        assert_eq!(sweep(vec![cache.clone()], until), (5, false));
        assert!(!old.exists() && new.exists() && kept.exists());
        // Out of time: the rest is for the next round.
        assert_eq!(sweep(vec![cache], std::time::Instant::now()), (0, true));
    }

    #[tokio::test]
    async fn a_printer_that_is_not_there_is_not_made_the_default() {
        let said = default_printer(&json!({ "name": "tp-sinama-yok" })).await;
        assert!(said.to_string().contains("TP:yok"), "{said}");
    }

    #[test]
    fn only_pages_documents_and_folders_are_opened() {
        let said = |t: &str| target_of(&json!({ "target": t }));
        assert_eq!(
            said("https://example.org/a?b=1").unwrap(),
            "https://example.org/a?b=1"
        );
        assert_eq!(said("file:///C:/Windows/notepad.exe").unwrap_err(), "istek");
        assert_eq!(said("https://").unwrap_err(), "istek");
        assert_eq!(said("https://a b").unwrap_err(), "istek");
        assert_eq!(said("").unwrap_err(), "istek");
        assert_eq!(said(r"\\server\share\a.txt").unwrap_err(), "istek");
        assert_eq!(said("C:/Windows/System32/cmd.exe").unwrap_err(), "program");
        assert_eq!(
            said("C:/Windows/yok-boyle-bir-dosya.txt").unwrap_err(),
            "yok"
        );
        // A folder and a document are fine.
        assert!(said("C:/Windows").is_ok());
        let dir = tempfile::Builder::new()
            .prefix("tp-open")
            .tempdir()
            .unwrap();
        let note = dir.path().join("not.txt");
        std::fs::write(&note, "x").unwrap();
        let shown = said(&note.to_string_lossy()).unwrap();
        assert!(
            shown.ends_with("not.txt") && !shown.starts_with(r"\\?\"),
            "{shown}"
        );
        let script = dir.path().join("a.ps1");
        std::fs::write(&script, "x").unwrap();
        assert_eq!(said(&script.to_string_lossy()).unwrap_err(), "program");
    }

    #[test]
    fn the_shell_gets_an_address_or_a_path_as_one_word() {
        for (what, word) in [
            (
                "https://example.org/watch?v=a,b",
                r#""https://example.org/watch?v=a,b""#,
            ),
            (r"C:\Ders\a=b,c.pdf", r#""C:\Ders\a=b,c.pdf""#),
            (r"C:\Ders\1. sınıf.pdf", r#""C:\Ders\1. sınıf.pdf""#),
            // A quote in an address would end the word.
            (
                r#"https://example.org/?q="b",c"#,
                r#""https://example.org/?q=%22b%22,c""#,
            ),
        ] {
            assert_eq!(shell_word(what), word);
        }
    }

    #[test]
    fn a_shortcut_opens_only_from_the_start_menu() {
        let dir = tempfile::Builder::new()
            .prefix("tp-open")
            .tempdir()
            .unwrap();
        let link = dir.path().join("a.lnk");
        std::fs::write(&link, "x").unwrap();
        let by = |p: &Path| target_of(&json!({ "target": p.to_string_lossy(), "program": true }));
        assert_eq!(by(&link).unwrap_err(), "program");
        // A shortcut is not a document when it is not asked for as a program.
        assert_eq!(
            target_of(&json!({ "target": link.to_string_lossy() })).unwrap_err(),
            "program"
        );
        if let Some(menu) = start_menu().filter(|m| m.exists()) {
            let first = walk(&menu);
            if let Some(first) = first {
                assert!(by(&first).is_ok(), "{first:?}");
            }
        }
    }

    fn walk(dir: &Path) -> Option<PathBuf> {
        for entry in std::fs::read_dir(dir).ok()?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = walk(&path) {
                    return Some(found);
                }
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
            {
                return Some(path);
            }
        }
        None
    }

    #[tokio::test]
    async fn unknown_and_wrong_requests_are_refused() {
        assert_eq!(
            handle(&json!({ "do": "format" })).await["error"],
            "bilinmiyor"
        );
        assert_eq!(
            handle(&json!({ "do": "sound.set", "level": 101 })).await["error"],
            "istek"
        );
        assert_eq!(handle(&json!({ "do": "open" })).await["error"], "istek");
    }

    #[test]
    fn the_shell_and_this_program_are_never_ended() {
        for image in ["explorer.exe", "Explorer.EXE", "tahtapilot-ekran.exe"] {
            assert!(kept(image), "{image}");
        }
        assert!(!kept("chrome.exe"));
    }

    #[tokio::test]
    async fn windows_and_messages_refuse_what_is_not_theirs() {
        let listed = handle(&json!({ "do": "windows" })).await;
        assert!(listed["ok"].is_array());
        for what in ["window.close", "window.kill"] {
            assert_eq!(handle(&json!({ "do": what })).await["error"], "istek");
            let gone = handle(&json!({ "do": what, "id": 1 })).await;
            assert_eq!(gone["error"], "yok", "{what}");
        }
        for text in ["", "  "] {
            let said = handle(&json!({ "do": "message", "text": text })).await;
            assert_eq!(said["error"], "istek");
        }
        let long = "a".repeat(501);
        let said = handle(&json!({ "do": "message", "text": long })).await;
        assert_eq!(said["error"], "istek");
    }

    #[tokio::test]
    async fn a_line_in_and_a_line_out_over_a_stream() {
        let (mine, theirs) = tokio::io::duplex(1 << 14);
        let serving = tokio::spawn(serve_one(theirs));
        let (read, mut write) = tokio::io::split(mine);
        write.write_all(b"{\"do\":\"nothing\"}\n").await.unwrap();
        let mut lines = BufReader::new(read).lines();
        let said: Value = serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(said["error"], "bilinmiyor");
        serving.await.unwrap();
        // What is not JSON is told so.
        let (mine, theirs) = tokio::io::duplex(1 << 14);
        let serving = tokio::spawn(serve_one(theirs));
        let (read, mut write) = tokio::io::split(mine);
        write.write_all(b"nope\n").await.unwrap();
        let mut lines = BufReader::new(read).lines();
        let said: Value = serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(said["error"], "istek");
        serving.await.unwrap();
    }
}
