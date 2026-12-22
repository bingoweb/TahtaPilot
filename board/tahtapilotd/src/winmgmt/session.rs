//! What the management page asks of the room itself: lock the screen, open a
//! file or a program in front of the people there, the loudspeaker. The
//! helper of the user at the console does it in that user's own session
//! (`winscreen`); this part asks it and tells the page what came back.

use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::files;
use super::{Answer, Failure};
use crate::winscreen::{self, Reply};

/// How long a profile folder is remembered.
const REMEMBER: Duration = Duration::from_secs(30);

/// Failures a helper may say; anything else is a plain failure.
fn code_of(code: &str) -> &'static str {
    match code {
        "istek" => "istek",
        "yok" => "yok",
        "izin" => "izin",
        "program" => "program",
        "gecikti" => "gecikti",
        "bilinmiyor" => "bilinmiyor",
        _ => "olmadi",
    }
}

/// Asks the helper; nobody at the console is "no open session".
pub async fn ask(request: Value) -> Answer {
    match winscreen::session(&request).await {
        Ok(Reply::Done(value)) => Ok(value),
        Ok(Reply::Refused { code, detail }) => Err(Failure::new(code_of(&code), detail)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(Failure::new("oturum", "")),
        Err(e) => Err(Failure::new("ekran-yanitsiz", e.to_string())),
    }
}

/// Opens a file or folder of the board in the room.
pub async fn open(with: &Value) -> Answer {
    let path = with["path"].as_str().unwrap_or_default();
    let Some(local) = files::local(path)? else {
        return Err(Failure::wrong("path"));
    };
    ask(json!({ "do": "open", "target": local.to_string_lossy() })).await
}

/// Only what the list of programs says: a relative path inside the Start
/// menu, nothing up.
pub fn menu_id(id: &str) -> bool {
    !(id.is_empty() || id.contains("..") || id.contains(':') || id.starts_with(['/', '\\']))
        && id.to_ascii_lowercase().ends_with(".lnk")
}

/// Starts a program of the Start menu (its shortcut's id the list gave).
pub async fn program(with: &Value) -> Answer {
    let id = with["id"].as_str().unwrap_or_default();
    if !menu_id(id) {
        return Err(Failure::new("yok", id));
    }
    let data = std::env::var_os("ProgramData").ok_or_else(|| Failure::new("yok", id))?;
    let file = Path::new(&data)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join(id.replace('/', "\\"));
    let once = with["once"] == true;
    let target = file.to_string_lossy();
    ask(json!({ "do": "open", "target": target, "program": true, "once": once })).await
}

/// Words on the board's screen.
pub async fn message(with: &Value) -> Answer {
    let text = with["text"].as_str().unwrap_or_default();
    if text.trim().is_empty() || text.chars().count() > 500 {
        return Err(Failure::wrong("text"));
    }
    ask(json!({ "do": "message", "text": text, "stays": with["stays"] == true })).await
}

/// A web page in the board's browser.
pub async fn page(with: &Value) -> Answer {
    let address = with["address"].as_str().unwrap_or_default().trim();
    if address.is_empty() {
        return Err(Failure::wrong("address"));
    }
    let address = if address.contains("://") {
        address.to_owned()
    } else {
        format!("https://{address}")
    };
    // The shell reads a comma as the start of another thing to open.
    let address = address.replace(',', "%2C");
    ask(json!({ "do": "open", "target": address })).await
}

/// Closes a window, or ends its program.
pub async fn window(what: &str, with: &Value) -> Answer {
    let Some(id) = with["id"].as_u64() else {
        return Err(Failure::wrong("id"));
    };
    ask(json!({ "do": format!("window.{what}"), "id": id })).await
}

/// A short sound from the board's loudspeaker.
pub async fn sound_test(with: &Value) -> Answer {
    if with["kind"] != "output" || with["id"] != "varsayilan" {
        return Err(Failure::wrong("id"));
    }
    ask(json!({ "do": "sound.test" })).await
}

/// What the status says of the desktop: whether somebody is at it, and the
/// windows they have open.
pub async fn desktop() -> Value {
    match ask(json!({ "do": "windows" })).await {
        Ok(windows) => json!({ "state": "open", "windows": windows }),
        Err(e) if e.code == "oturum" => json!({ "state": "out", "windows": null }),
        Err(_) => json!({ "state": "open", "windows": null }),
    }
}

/// What the settings page shows of this board: the loudspeaker. The rest of
/// the page's parts are not for a Windows board and are left out.
pub async fn settings() -> Value {
    let sound = ask(json!({ "do": "sound.get" })).await.ok().map(|state| {
        json!({
            "outputs": [device(&state)],
            "microphones": null,
        })
    });
    json!({ "sound": sound, "screen": null, "panel": null, "profile": null })
}

fn device(state: &Value) -> Value {
    json!({
        "id": "varsayilan",
        "name": "Varsayılan hoparlör",
        "main": true,
        "level": state["level"],
        "muted": state["muted"],
        "screen": false,
    })
}

pub async fn sound(with: &Value) -> Answer {
    if with["kind"] != "output" {
        return Err(Failure::wrong("kind"));
    }
    if with["id"] != "varsayilan" {
        return Err(Failure::new("yok", with["id"].as_str().unwrap_or_default()));
    }
    let mut request = json!({ "do": "sound.set" });
    if let Some(level) = with["level"].as_u64() {
        request["level"] = level.into();
    }
    if let Some(muted) = with["muted"].as_bool() {
        request["muted"] = muted.into();
    }
    ask(request).await?;
    Ok(Value::Null)
}

/// The profile folder of the user at the console, remembered a little.
#[derive(Default)]
pub struct Cache {
    profile: Mutex<Option<(Instant, PathBuf)>>,
}

/// A folder on a drive of this computer, written as the system writes it.
fn on_a_drive(path: &Path) -> bool {
    let mut parts = path.components();
    matches!(
        parts.next(),
        Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_))
    ) && matches!(parts.next(), Some(Component::RootDir))
        && !path.components().any(|c| matches!(c, Component::ParentDir))
}

impl Cache {
    pub async fn profile(&self) -> Option<PathBuf> {
        let fresh = |held: &Option<(Instant, PathBuf)>| {
            held.as_ref()
                .filter(|(at, _)| at.elapsed() < REMEMBER)
                .map(|(_, p)| p.clone())
        };
        if let Some(path) = fresh(&*self.profile.lock().ok()?) {
            return Some(path);
        }
        let said = ask(json!({ "do": "profile" })).await.ok()?;
        let path = PathBuf::from(said.as_str()?);
        if !on_a_drive(&path) || !path.is_dir() {
            return None;
        }
        *self.profile.lock().ok()? = Some((Instant::now(), path.clone()));
        Some(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_program_is_a_shortcut_of_the_menu_and_nothing_else() {
        for wrong in [
            "",
            "../x.lnk",
            "C:/x.lnk",
            "/x.lnk",
            "a.exe",
            "a/../../b.lnk",
            "\\x.lnk",
        ] {
            let said = program(&json!({ "id": wrong })).await;
            assert_eq!(said.unwrap_err().code, "yok", "{wrong}");
        }
    }

    #[tokio::test]
    async fn the_sound_page_names_only_the_one_loudspeaker() {
        let wrong = sound(&json!({ "kind": "microphone", "id": "varsayilan" })).await;
        assert_eq!(wrong.unwrap_err().code, "istek");
        let other = sound(&json!({ "kind": "output", "id": "baska" })).await;
        assert_eq!(other.unwrap_err().code, "yok");
    }

    #[tokio::test]
    async fn what_the_room_is_told_must_be_something() {
        assert_eq!(
            message(&json!({ "text": " " })).await.unwrap_err().code,
            "istek"
        );
        assert_eq!(page(&json!({})).await.unwrap_err().code, "istek");
        assert_eq!(window("close", &json!({})).await.unwrap_err().code, "istek");
        let speaker = json!({ "kind": "output", "id": "x" });
        assert_eq!(sound_test(&speaker).await.unwrap_err().code, "istek");
    }

    #[test]
    fn a_profile_must_be_a_folder_on_a_drive() {
        assert!(on_a_drive(Path::new(r"C:\Users\ogretmen")));
        assert!(!on_a_drive(Path::new(r"\\server\share\a")));
        assert!(!on_a_drive(Path::new(r"C:\Users\..\Windows")));
        assert!(!on_a_drive(Path::new("relative")));
    }

    #[test]
    fn the_settings_say_the_sound_in_the_pages_own_shape() {
        let said = device(&json!({ "level": 40, "muted": false }));
        assert_eq!(said["level"], 40);
        assert_eq!(said["main"], true);
        assert_eq!(said["screen"], false);
    }
}
