//! What only the user's own session can do for the management page: lock
//! the screen, open a file or a page in front of the people in the room, set
//! the loudspeaker. The service is SYSTEM in session 0 and sees none of that
//! desktop; the helper (W.4) sits in it, as the user, and does these on a
//! second pipe beside the picture's. One JSON line goes in, one comes back:
//! `{"do":"lock"}` → `{"ok":null}` or `{"error":"code","detail":"…"}`.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{
    AsyncBufReadExt as _, AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _, BufReader,
};

/// A request is a line or two; more is not one.
pub const LONGEST: u64 = 8192;
/// The longest an action may take.
const WITHIN: Duration = Duration::from_secs(25);
/// Windows: no console window for a program that has none to show.
const NO_WINDOW: u32 = 0x0800_0000;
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

/// Serves one connection: a line in, a line out.
pub async fn serve_one<S>(stream: S)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (from, mut to) = tokio::io::split(stream);
    let mut line = String::new();
    let read = tokio::time::timeout(
        Duration::from_secs(5),
        BufReader::new(from.take(LONGEST)).read_line(&mut line),
    )
    .await;
    let answer = match read {
        Ok(Ok(n)) if n > 0 => match serde_json::from_str::<Value>(&line) {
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
        "open" => open(request),
        "profile" => profile(),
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

fn open(request: &Value) -> Value {
    let what = match target(request) {
        Ok(what) => what,
        Err(refusal) => return refusal,
    };
    let root = std::env::var_os("SystemRoot").unwrap_or_default();
    let started = tokio::process::Command::new(Path::new(&root).join("explorer.exe"))
        .arg(&what)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn target_of(request: &Value) -> Result<String, String> {
        target(request).map_err(|e| e["error"].as_str().unwrap_or_default().to_owned())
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
