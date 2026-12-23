//! The wallpaper of whoever is logged in: what it is, the pictures Windows
//! brought, another one or another fit. Windows lets no program choose what
//! opens a kind of file, so that part of the page is not offered.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

use super::{Answer, Failure, files, session, shell};

const PICTURES: [&str; 4] = ["jpg", "jpeg", "png", "bmp"];
/// More than Windows ever brought; a longer list would only slow the page.
const MOST: usize = 120;
const FITS: [&str; 4] = ["zoom", "scaled", "stretched", "centered"];

pub async fn answer(what: &str, with: &Value) -> Answer {
    match what {
        "get" => get().await,
        "wallpaper" => {
            let path = picture(with)?;
            change(json!({ "do": "wallpaper", "path": path.to_string_lossy() })).await
        }
        "style" => {
            let style = with["style"].as_str().unwrap_or_default();
            if !FITS.contains(&style) {
                return Err(Failure::wrong("style"));
            }
            change(json!({ "do": "wallpaper", "style": style })).await
        }
        "small" => small(&picture(with)?).await,
        _ => Err(Failure::new("desteklenmiyor", what)),
    }
}

async fn change(request: Value) -> Answer {
    session::ask(request).await.map(|_| Value::Null)
}

async fn get() -> Answer {
    let asked = session::ask(json!({ "do": "wallpaper" })).await;
    let brought = tokio::task::spawn_blocking(|| brought(&web()))
        .await
        .map_err(|e| Failure::new("program", e.to_string()))?;
    Ok(said(asked, &brought))
}

/// The page's shape. Nobody at the desktop has no wallpaper to change; a
/// desktop that does not answer is told as that.
fn said(asked: Answer, brought: &[String]) -> Value {
    let (now, silent) = match asked {
        Ok(now) => (Some(now), false),
        Err(failure) => (None, failure.code != "oturum"),
    };
    let text = |key: &str| now.as_ref().and_then(|n| n[key].as_str());
    // The page compares the letters: a picture of the list goes by its name
    // there, however Windows wrote it.
    let wallpaper = text("wallpaper").filter(|p| !p.is_empty()).map(|p| {
        let path = p.replace('\\', "/");
        let listed = brought.iter().find(|b| b.eq_ignore_ascii_case(&path));
        listed.cloned().unwrap_or(path)
    });
    json!({
        "user": text("user"),
        "silent": silent,
        "wallpaper": wallpaper,
        "style": now.as_ref().and_then(fit),
        "pictures": brought,
        // Not null while somebody is there: the page asks that of the programs.
        "opens": now.as_ref().map(|_| json!([])),
        "fonts": [],
    })
}

/// The registry's two numbers in the page's words; a fit it has no word for
/// is left unsaid.
fn fit(now: &Value) -> Option<&'static str> {
    match (now["fit"].as_str()?, now["tile"].as_str().unwrap_or("0")) {
        ("10", "0") => Some("zoom"),
        ("6", "0") => Some("scaled"),
        ("2", "0") => Some("stretched"),
        ("0", "0") => Some("centered"),
        _ => None,
    }
}

fn web() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map_or_else(|| PathBuf::from("C:/Windows"), PathBuf::from)
        .join("Web")
}

/// The pictures Windows brought: its wallpapers and lock screens.
fn brought(web: &Path) -> Vec<String> {
    let mut all = Vec::new();
    let mut folders = vec![web.join("Wallpaper"), web.join("Screen")];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                folders.push(path);
            } else if is_picture(&path) {
                all.push(path.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    all.sort();
    all.truncate(MOST);
    all
}

fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| PICTURES.iter().any(|p| e.eq_ignore_ascii_case(p)))
}

/// A picture file that is there, as the page names it.
fn picture(with: &Value) -> Result<PathBuf, Failure> {
    let path = with["path"].as_str().unwrap_or_default();
    let local = files::local(path)?.ok_or_else(|| Failure::wrong("path"))?;
    if !is_picture(&local) {
        return Err(Failure::wrong("path"));
    }
    if !local.is_file() {
        return Err(Failure::new("yok", path));
    }
    Ok(local)
}

/// A thumbnail, small enough to send many.
async fn small(path: &Path) -> Answer {
    let script = format!("$path = {}\n{SMALL}", shell::quote(&path.to_string_lossy()));
    let data = shell::run(&script, Duration::from_secs(20)).await?;
    Ok(Value::from(format!("data:image/jpeg;base64,{data}")))
}

const SMALL: &str = r"
Add-Type -AssemblyName System.Drawing
$whole = [System.Drawing.Image]::FromFile($path)
$wide = 240
$high = [int][math]::Max(1, $whole.Height * $wide / $whole.Width)
$small = New-Object System.Drawing.Bitmap $wide, $high
$draw = [System.Drawing.Graphics]::FromImage($small)
$draw.InterpolationMode = 'HighQualityBicubic'
$draw.DrawImage($whole, 0, 0, $wide, $high)
$to = New-Object System.IO.MemoryStream
$small.Save($to, [System.Drawing.Imaging.ImageFormat]::Jpeg)
$draw.Dispose(); $small.Dispose(); $whole.Dispose()
[Convert]::ToBase64String($to.ToArray())
";

#[cfg(test)]
mod tests;
