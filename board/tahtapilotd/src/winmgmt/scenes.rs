//! Scenes on a Windows board (ADR 0035): the same kept list as on Pardus,
//! with the steps Windows can do.

use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;

use serde_json::{Value, json};
use tp_plan::scenes::{self, Rules, Wrong};

use super::{Answer, Failure, files, session, tasks};

/// What a Windows board does in a step; it has no way to unlock, to dim the
/// screen or to warm its colours.
const RULES: Rules = Rules {
    steps: &[
        "close", "program", "page", "file", "message", "volume", "mute", "wait", "lock",
    ],
    program: session::menu_id,
    file: |path| files::local(path).is_ok_and(|p| p.is_some()),
};

/// Held while the list is changed.
static CHANGE: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(tokio::sync::Mutex::default);
/// Held while one runs.
static RUN: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(tokio::sync::Mutex::default);

pub(super) async fn answer(what: &str, with: &Value) -> Answer {
    let file = tasks::home()?.join("senaryolar.json");
    match what {
        "get" => Ok(json!(kept(&file)?)),
        "set" => {
            let _change = CHANGE.lock().await;
            set(&file, with)
        }
        "run" => {
            let name = with["name"].as_str().unwrap_or_default();
            let all = kept(&file)?;
            let scene = all.iter().find(|s| s["name"] == name);
            let scene = scene.ok_or_else(|| Failure::new("yok", name))?;
            let _run = RUN
                .try_lock()
                .map_err(|_| Failure::new("senaryo-suruyor", ""))?;
            // With nobody logged in there is nothing to do any of it with.
            session::ask(json!({ "do": "profile" })).await?;
            let steps = scene["steps"].as_array().map_or(&[][..], Vec::as_slice);
            let mut failed = Vec::new();
            for (n, step) in steps.iter().enumerate() {
                if let Err(e) = act(step).await {
                    failed.push(json!({ "step": n, "error": e.code, "detail": e.detail }));
                }
            }
            Ok(json!({ "done": steps.len() - failed.len(), "failed": failed }))
        }
        _ => Err(Failure::new("desteklenmiyor", format!("scene.{what}"))),
    }
}

fn read(with: &Value) -> Result<Vec<Value>, Failure> {
    scenes::read(with, &RULES).map_err(|wrong| match wrong {
        Wrong::Part(part) => Failure::wrong(part),
        Wrong::SameName(name) => Failure::new("senaryo-adi", name),
    })
}

/// One that cannot be read is told: the next change would throw it away.
fn kept(file: &Path) -> Result<Vec<Value>, Failure> {
    let text = match std::fs::read_to_string(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        text => text.map_err(|e| Failure::io(&e, file.display()))?,
    };
    let all: Value =
        serde_json::from_str(&text).map_err(|e| Failure::new("program", e.to_string()))?;
    read(&json!({ "scenes": all }))
}

fn set(file: &Path, with: &Value) -> Answer {
    let all = read(with)?;
    // `was` is the list the page changed: another may have come since.
    if with["was"] != json!(kept(file)?) {
        return Err(Failure::new("senaryo-degisti", ""));
    }
    let raw = format!("{:#}\n", json!(all));
    tp_signing::write_file_atomic(file, raw.as_bytes(), 0o600)
        .map_err(|e| Failure::io(&e, file.display()))?;
    Ok(Value::Null)
}

async fn act(step: &Value) -> Answer {
    let sound = |level: Option<u64>, muted: bool| {
        let mut set = json!({ "do": "sound.set", "muted": muted });
        if let Some(level) = level {
            set["level"] = level.into();
        }
        session::ask(set)
    };
    match step["do"].as_str().unwrap_or_default() {
        "close" => {
            let said = session::ask(json!({ "do": "close-all" })).await?;
            let left: Vec<&str> = said["left"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if left.is_empty() {
                Ok(Value::Null)
            } else {
                Err(Failure::new("acik-kaldi", left.join(", ")))
            }
        }
        // One that is open is not opened twice.
        "program" => session::program(&json!({ "id": step["id"], "once": true })).await,
        "page" => session::page(step).await,
        "file" => session::open(step).await,
        "message" => session::message(step).await,
        "volume" => sound(step["level"].as_u64(), false).await,
        "mute" => sound(None, true).await,
        "wait" => {
            let seconds = step["seconds"].as_u64().unwrap_or_default();
            tokio::time::sleep(Duration::from_secs(seconds)).await;
            Ok(Value::Null)
        }
        "lock" => session::ask(json!({ "do": "lock" })).await,
        what => Err(Failure::new("bilinmiyor", what)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_are_kept_with_the_steps_of_windows() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("senaryolar.json");
        assert_eq!(kept(&file).unwrap(), Vec::<Value>::new());
        let steps = json!([
            { "do": "program", "id": "Office/Word.lnk" },
            { "do": "file", "path": "C:/Users/ogretmen/Desktop/Sunu.pptx" },
            { "do": "lock" },
        ]);
        let scenes = json!([{ "name": "Derse başla", "steps": steps }]);
        set(&file, &json!({ "was": [], "scenes": scenes })).unwrap();
        assert_eq!(json!(kept(&file).unwrap()), scenes);
        let late = set(&file, &json!({ "was": [], "scenes": [] }));
        assert_eq!(late.unwrap_err().code, "senaryo-degisti");
        for bad in [
            json!({ "do": "unlock" }),
            json!({ "do": "brightness", "level": 50 }),
            json!({ "do": "file", "path": "/" }),
            json!({ "do": "program", "id": "a.desktop" }),
        ] {
            let all = json!({ "scenes": [{ "name": "a", "steps": [bad] }] });
            assert_eq!(read(&all).unwrap_err().code, "istek", "{all}");
        }
    }
}
