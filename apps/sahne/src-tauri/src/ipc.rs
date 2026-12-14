// Daemon link (docs/PROTOCOL.md §8). Thin glue only: Rust moves whole NDJSON
// lines between the Unix socket and the "stage" webview and never parses,
// builds or changes a frame. The stage owns hello/welcome handling.

#![cfg_attr(not(unix), expect(dead_code, reason = "the IPC transport is Unix-only; Windows builds compile the stubs"))]

#[cfg(unix)] use std::sync::PoisonError;

/// Socket lines from the daemon, emitted to the stage as a JSON string.
pub const EVT_IPC_IN: &str = "tp://ipc-in";
/// Lines from the stage (a JSON string payload) written to the socket.
pub const EVT_IPC_OUT: &str = "tp://ipc-out";
/// `true` after each connect, `false` after each disconnect.
pub const EVT_IPC_STATUS: &str = "tp://ipc-status";
/// One frame per line, at most this many bytes including the newline (PROTOCOL §8).
pub const MAX_FRAME_BYTES: usize = 64 * 1024;
pub const DEFAULT_SOCKET: &str = "/run/tahtapilot/sahne.sock";

/// Reconnect delay: 1 s doubling to at most 30 s; reset after the first line received.
pub fn retry_delay(attempt: u32) -> std::time::Duration {
    std::time::Duration::from_secs(1u64 << attempt.min(5)).min(std::time::Duration::from_secs(30))
}

#[cfg(unix)]
pub fn start(app: &tauri::AppHandle) {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::net::UnixStream;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use tauri::{Emitter, Listener, Manager};

    let path = std::env::var("TP_IPC_SOCKET").unwrap_or_else(|_| DEFAULT_SOCKET.to_string());
    let writer: Arc<Mutex<Option<UnixStream>>> = Arc::new(Mutex::new(None));
    app.manage(LabState {
        writer: Arc::clone(&writer),
        pending: Mutex::new(std::collections::HashSet::new()),
        capturing: std::sync::atomic::AtomicBool::new(false),
        probing: std::sync::atomic::AtomicBool::new(false),
        console_rate: Mutex::new((std::time::Instant::now(), 0)),
    });

    let out = Arc::clone(&writer);
    app.listen_any(EVT_IPC_OUT, move |event| {
        let Ok(line) = serde_json::from_str::<String>(event.payload()) else { return };
        if line.len() >= MAX_FRAME_BYTES || line.contains('\n') {
            return;
        }
        let mut guard = out.lock().unwrap_or_else(PoisonError::into_inner);
        let failed = match guard.as_mut() {
            Some(stream) => stream.write_all(format!("{line}\n").as_bytes()).is_err(),
            None => false, // not connected: the stage resends state after the next welcome
        };
        if failed && let Some(stream) = guard.take() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    });

    let app = app.clone();
    std::thread::spawn(move || {
        let mut attempt = 0u32;
        loop {
            if let Ok(stream) = UnixStream::connect(&path) {
                let reader = stream.try_clone();
                let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                if let Ok(reader) = reader {
                    *writer.lock().unwrap_or_else(PoisonError::into_inner) = Some(stream);
                    let _ = app.emit_to("stage", EVT_IPC_STATUS, true);
                    let mut lines = BufReader::new(reader);
                    let mut buf = Vec::new();
                    loop {
                        buf.clear();
                        match lines.by_ref().take(MAX_FRAME_BYTES as u64).read_until(b'\n', &mut buf) {
                            Ok(n) if n > 0 && buf.ends_with(b"\n") => {
                                buf.pop();
                                // A line means the daemon accepted us; a rejected peer is
                                // closed before any line and keeps backing off.
                                attempt = 0;
                                if let Ok(line) = std::str::from_utf8(&buf)
                                    && !handle_lab(&app, line)
                                {
                                    let _ = app.emit_to("stage", EVT_IPC_IN, line);
                                }
                            }
                            _ => break, // EOF, error or an over-long line
                        }
                    }
                    if let Some(stream) = writer.lock().unwrap_or_else(PoisonError::into_inner).take() {
                        let _ = stream.shutdown(std::net::Shutdown::Both);
                    }
                    app.state::<LabState>().pending.lock().unwrap_or_else(PoisonError::into_inner).clear();
                    let _ = app.emit_to("stage", EVT_IPC_STATUS, false);
                }
            }
            std::thread::sleep(retry_delay(attempt));
            attempt = attempt.saturating_add(1);
        }
    });
}

/// Windows/macOS development builds have no daemon socket.
#[cfg(not(unix))]
pub fn start(_app: &tauri::AppHandle) {}


#[cfg(unix)]
struct LabState {
    writer: std::sync::Arc<std::sync::Mutex<Option<std::os::unix::net::UnixStream>>>,
    pending: std::sync::Mutex<std::collections::HashSet<String>>,
    capturing: std::sync::atomic::AtomicBool,
    probing: std::sync::atomic::AtomicBool,
    console_rate: std::sync::Mutex<(std::time::Instant, u32)>,
}

#[cfg(unix)]
impl LabState {
    fn send(&self, value: &serde_json::Value) {
        use std::io::Write;
        let Ok(line) = serde_json::to_string(value) else { return };
        if line.len() + 1 >= MAX_FRAME_BYTES {
            return;
        }
        let mut writer = self.writer.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(stream) = writer.as_mut()
            && stream.write_all(format!("{line}\n").as_bytes()).is_err()
            && let Some(stream) = writer.take()
        {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }

    fn result(&self, id: &str, ok: bool, error: &str, data: &serde_json::Value) {
        self.send(&serde_json::json!({
            "t": "lab-result", "id": id, "ok": ok, "error": error, "data": data,
        }));
    }
}

#[cfg(unix)]
#[derive(serde::Deserialize)]
struct LabRequest {
    t: String,
    id: String,
    kind: String,
    args: serde_json::Value,
}

#[cfg(unix)]
fn handle_lab(app: &tauri::AppHandle, line: &str) -> bool {
    use std::sync::atomic::Ordering;
    use tauri::{Emitter, Manager};

    let Ok(req) = serde_json::from_str::<LabRequest>(line) else { return false };
    if req.t != "lab" {
        return false;
    }
    let state = app.state::<LabState>();
    if req.id.len() != 22 || !req.id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') {
        return true;
    }
    match req.kind.as_str() {
        "shot" | "frame" => {
            if state.capturing.swap(true, Ordering::SeqCst) {
                state.result(&req.id, false, "busy", &serde_json::Value::Null);
                return true;
            }
            let app = app.clone();
            std::thread::spawn(move || {
                let state = app.state::<LabState>();
                let frame = req.kind == "frame";
                match crate::lab::capture_jpeg(frame) {
                    Ok(captured) => {
                        let max = if frame { 200 * 1024 } else { 4 * 1024 * 1024 };
                        if captured.bytes.len() > max {
                            state.result(&req.id, false, "capture_failed", &serde_json::Value::Null);
                        } else {
                            for chunk in crate::lab::shot_chunks(&req.id, &captured.bytes) {
                                state.send(&serde_json::json!({
                                    "t": "lab-shot", "id": chunk.id, "seq": chunk.seq,
                                    "last": chunk.last, "b64": chunk.b64,
                                }));
                            }
                            state.result(&req.id, true, "", &serde_json::json!({
                                "width": captured.width, "height": captured.height,
                                "bytes": captured.bytes.len(),
                            }));
                        }
                    }
                    Err(error) => state.result(&req.id, false, error, &serde_json::Value::Null),
                }
                state.capturing.store(false, Ordering::SeqCst);
            });
        }
        "probe" => {
            if state.probing.swap(true, Ordering::SeqCst) {
                state.result(&req.id, false, "busy", &serde_json::Value::Null);
                return true;
            }
            let app = app.clone();
            std::thread::spawn(move || {
                let state = app.state::<LabState>();
                match crate::probe::collect() {
                    Ok(data) => state.result(&req.id, true, "", &data),
                    Err(_) => state.result(&req.id, false, "probe_failed", &serde_json::Value::Null),
                }
                state.probing.store(false, Ordering::SeqCst);
            });
        }
        "press" => {
            let target = req.args.get("target").and_then(serde_json::Value::as_str).unwrap_or("");
            let destination = if target.starts_with("handle.") || target.starts_with("confirm.") {
                "handle"
            } else {
                "stage"
            };
            state.pending.lock().unwrap_or_else(PoisonError::into_inner).insert(req.id.clone());
            if app.emit_to(destination, "lab-press",
                serde_json::json!({ "id": req.id, "target": target })).is_err() {
                state.pending.lock().unwrap_or_else(PoisonError::into_inner).remove(&req.id);
                state.result(&req.id, false, "not_found", &serde_json::Value::Null);
            }
        }
        "reload" => {
            state.pending.lock().unwrap_or_else(PoisonError::into_inner).insert(req.id.clone());
            if app.emit_to("stage", "lab-reload",
                serde_json::json!({ "id": req.id })).is_err() {
                state.pending.lock().unwrap_or_else(PoisonError::into_inner).remove(&req.id);
                state.result(&req.id, false, "not_found", &serde_json::Value::Null);
            }
        }
        _ => state.result(&req.id, false, "unknown_kind", &serde_json::Value::Null),
    }
    true
}

// The frontend replies only to IDs dispatched by the authenticated daemon IPC.
#[cfg(unix)]
#[expect(clippy::needless_pass_by_value, reason = "Tauri command arguments are extracted by value")]
#[tauri::command]
pub fn lab_result(app: tauri::AppHandle, id: String, ok: bool, error: Option<String>) {
    use tauri::Manager;
    let state = app.state::<LabState>();
    if !state.pending.lock().unwrap_or_else(PoisonError::into_inner).remove(&id) {
        return;
    }
    state.result(&id, ok, if ok { "" } else { error.as_deref().unwrap_or("not_found") },
        &serde_json::Value::Null);
}

#[cfg(not(unix))]
#[tauri::command]
pub fn lab_result(_id: String, _ok: bool, _error: Option<String>) {}

// Shell console events never contain screenshots and are rate limited on both sides.
#[cfg(unix)]
#[expect(clippy::needless_pass_by_value, reason = "Tauri command arguments are extracted by value")]
#[tauri::command]
pub fn lab_console(app: tauri::AppHandle, level: String, msg: String) {
    use tauri::Manager;
    if level != "warn" && level != "error" {
        return;
    }
    let state = app.state::<LabState>();
    {
        let mut rate = state.console_rate.lock().unwrap_or_else(PoisonError::into_inner);
        let now = std::time::Instant::now();
        if now.duration_since(rate.0) >= std::time::Duration::from_secs(1) {
            *rate = (now, 0);
        }
        if rate.1 >= 20 {
            return;
        }
        rate.1 += 1;
    }
    state.send(&serde_json::json!({
        "t": "lab-console", "level": level, "msg": msg.chars().take(500).collect::<String>(),
    }));
}

#[cfg(not(unix))]
#[tauri::command]
pub fn lab_console(_level: String, _msg: String) {}

#[cfg(test)]
mod tests {
    use super::retry_delay;
    use std::time::Duration;

    #[test]
    fn retry_delay_doubles_to_thirty_seconds() {
        let got: Vec<u64> = (0..8).map(|a| retry_delay(a).as_secs()).collect();
        assert_eq!(got, vec![1, 2, 4, 8, 16, 30, 30, 30]);
        assert_eq!(retry_delay(u32::MAX), Duration::from_secs(30));
    }
}
