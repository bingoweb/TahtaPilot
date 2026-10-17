// Thin glue only (AGENTS.md §3 Rust). No business logic here: state lives in
// packages/core inside the "stage" webview.
//
// TODO(faz-1): IPC bridge. Connect to the daemon's Unix socket
// (TP_IPC_SOCKET, default /run/tahtapilot/sahne.sock), speak NDJSON frames
// (docs/PROTOCOL.md §8) and relay them to/from the "stage" window as Tauri
// events. Reconnect with backoff; never parse or change envelopes here.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("failed to start TahtaPilot Sahne");
}
