// Daemon link (docs/PROTOCOL.md §8). Thin glue only: Rust moves whole NDJSON
// lines between the Unix socket and the "stage" webview and never parses,
// builds or changes a frame. The stage owns hello/welcome handling.

#![cfg_attr(not(unix), allow(dead_code))]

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
    use tauri::{Emitter, Listener};

    let path = std::env::var("TP_IPC_SOCKET").unwrap_or_else(|_| DEFAULT_SOCKET.to_string());
    let writer: Arc<Mutex<Option<UnixStream>>> = Arc::new(Mutex::new(None));

    let out = Arc::clone(&writer);
    app.listen_any(EVT_IPC_OUT, move |event| {
        let Ok(line) = serde_json::from_str::<String>(event.payload()) else { return };
        if line.len() >= MAX_FRAME_BYTES || line.contains('\n') {
            return;
        }
        let mut guard = out.lock().unwrap_or_else(|e| e.into_inner());
        let failed = match guard.as_mut() {
            Some(stream) => stream.write_all(format!("{line}\n").as_bytes()).is_err(),
            None => false, // not connected: the stage resends state after the next welcome
        };
        if failed {
            if let Some(stream) = guard.take() {
                let _ = stream.shutdown(std::net::Shutdown::Both);
            }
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
                    *writer.lock().unwrap_or_else(|e| e.into_inner()) = Some(stream);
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
                                if let Ok(line) = std::str::from_utf8(&buf) {
                                    let _ = app.emit_to("stage", EVT_IPC_IN, line);
                                }
                            }
                            _ => break, // EOF, error or an over-long line
                        }
                    }
                    if let Some(stream) = writer.lock().unwrap_or_else(|e| e.into_inner()).take() {
                        let _ = stream.shutdown(std::net::Shutdown::Both);
                    }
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
