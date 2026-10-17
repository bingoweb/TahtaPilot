// Thin glue only (AGENTS.md §3 Rust). No business logic here: state lives in
// packages/core inside the "stage" webview.
//
// TODO(faz-1): IPC bridge. Connect to the daemon's Unix socket
// (TP_IPC_SOCKET, default /run/tahtapilot/sahne.sock), speak NDJSON frames
// (docs/PROTOCOL.md §8) and relay them to/from the "stage" window as Tauri
// events. Reconnect with backoff; never parse or change envelopes here.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "field-tests")]
mod field_tests;

#[cfg(feature = "field-tests")]
use tauri::Manager;

fn main() {
    let builder = tauri::Builder::default();
    #[cfg(feature = "field-tests")]
    let builder = builder
        .invoke_handler(tauri::generate_handler![
            field_tests::run_field_probe,
            field_tests::save_field_report,
            field_tests::field_window_snapshot,
            field_tests::quit_field_tests,
            field_tests::field_ready
        ])
        .on_window_event(|window, event| {
            if window.label() == "field-tests"
                && matches!(event, tauri::WindowEvent::CloseRequested { .. })
            {
                window.app_handle().exit(0);
            }
        });
    builder
        .run(tauri::generate_context!())
        .expect("failed to start TahtaPilot Sahne");
}
