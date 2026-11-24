// Phase 0 glue: fixed helper invocation, window inspection and report-file access.
use std::{fs, io::Write, process::Command};
use tauri::{Emitter, Manager};

#[expect(clippy::needless_pass_by_value, reason = "Tauri command arguments are extracted by value")]
#[tauri::command]
pub fn field_ready(window: tauri::WebviewWindow, app: tauri::AppHandle) -> Result<(), String> {
    require_center(&window)?;
    if std::env::var("TP_FIELD_SELFTEST").as_deref() == Ok("1") {
        app.emit_to("field-tests", "tp://field-selftest", ())
            .map_err(|_| "selftest_start_failed")?;
    }
    Ok(())
}

fn require_center(window: &tauri::WebviewWindow) -> Result<(), String> {
    if window.label() != "field-tests" {
        return Err("field_window_required".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn run_field_probe(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    task: String,
) -> Result<String, String> {
    require_center(&window)?;
    if task != "system" && task != "network" {
        return Err("invalid_field_task".into());
    }
    let resources = app
        .path()
        .resource_dir()
        .map_err(|_| "resources_unavailable")?
        .join("field-tests");
    tauri::async_runtime::spawn_blocking(move || {
        let helper = resources.join(if cfg!(windows) {
            "tp-netprobe.exe"
        } else {
            "tp-netprobe"
        });
        let mut cmd = Command::new(helper);
        if task == "system" {
            cmd.arg("-system").arg("-content").arg(resources.join("content"));
        } else {
            cmd.arg("-json")
                .arg("-config")
                .arg(resources.join("targets.json"));
        }
        let out = cmd
            .output()
            .map_err(|_| "field_helper_unavailable".to_string())?;
        if !out.status.success() || out.stdout.len() > 512 * 1024 {
            return Err("field_helper_failed".into());
        }
        String::from_utf8(out.stdout).map_err(|_| "invalid_helper_output".into())
    })
    .await
    .map_err(|_| "field_task_failed")?
}

#[expect(clippy::needless_pass_by_value, reason = "Tauri command arguments are extracted by value")]
#[tauri::command]
pub fn save_field_report(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    session_id: String,
    contents: String,
) -> Result<String, String> {
    require_center(&window)?;
    if session_id.len() > 80
        || session_id.is_empty()
        || !session_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        || contents.len() > 2 * 1024 * 1024
    {
        return Err("invalid_field_report".into());
    }
    let desktop = app
        .path()
        .desktop_dir()
        .or_else(|_| app.path().home_dir().map(|home| home.join("Desktop")))
        .or_else(|_| app.path().document_dir())
        .map_err(|_| "desktop_unavailable")?;
    let folder = desktop.join("TahtaPilot-Saha-Raporlari");
    fs::create_dir_all(&folder).map_err(|_| "report_folder_unavailable")?;
    let path = folder.join(format!("TahtaPilot-Saha-Raporu-{session_id}.md"));
    let temporary = path.with_extension("tmp");
    let mut file = fs::File::create(&temporary).map_err(|_| "report_write_failed")?;
    file.write_all(contents.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|_| "report_write_failed")?;
    drop(file);
    if cfg!(windows) && path.exists() {
        fs::copy(&temporary, &path).map_err(|_| "report_write_failed")?;
        fs::remove_file(&temporary).map_err(|_| "report_write_failed")?;
    } else {
        fs::rename(&temporary, &path).map_err(|_| "report_write_failed")?;
    }
    Ok(path.to_string_lossy().into_owned())
}

#[expect(clippy::needless_pass_by_value, reason = "Tauri command arguments are extracted by value")]
#[tauri::command]
pub fn field_window_snapshot(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
) -> Result<serde_json::Value, String> {
    require_center(&window)?;
    let windows: Vec<_> = ["stage", "handle", "field-tests"].iter().map(|label| {
        match app.get_webview_window(label) {
            Some(w) if w.is_visible().unwrap_or(false) => serde_json::json!({
                "label": label, "visible": true, "alwaysOnTop": w.is_always_on_top().ok(),
                "decorated": w.is_decorated().ok(), "scale": w.scale_factor().ok(),
                "position": w.outer_position().ok().map(|p| [p.x, p.y]),
                "size": w.inner_size().ok().map(|s| [s.width, s.height]),
                "monitor": w.current_monitor().ok().flatten().map(|m| serde_json::json!({ "size": [m.size().width, m.size().height], "scale": m.scale_factor() })),
            }),
            Some(_) => serde_json::json!({ "label": label, "visible": false }),
            None => serde_json::json!({ "label": label, "missing": true }),
        }
    }).collect();
    Ok(serde_json::json!({ "windows": windows }))
}

#[expect(clippy::needless_pass_by_value, reason = "Tauri command arguments are extracted by value")]
#[tauri::command]
pub fn quit_field_tests(window: tauri::WebviewWindow, app: tauri::AppHandle) -> Result<(), String> {
    require_center(&window)?;
    app.exit(0);
    Ok(())
}
