// Thin glue only (AGENTS.md §3 Rust). No business logic here: state lives in
// packages/core inside the "stage" webview. The daemon link is ipc.rs.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "field-tests")]
mod field_tests;
mod fullscreen;
mod ipc;
#[cfg(any(unix, test))]
mod lab;
#[cfg(any(unix, test))]
mod probe;
mod link;
mod vault;

#[cfg(feature = "field-tests")]
use tauri::Manager;

#[expect(clippy::needless_pass_by_value, reason = "Tauri command arguments are extracted by value")]
#[tauri::command]
fn restart_shell(app: tauri::AppHandle) {
    app.restart();
}

fn main() {
    let builder = tauri::Builder::default().setup(|app| {
        ipc::start(app.handle());
        fullscreen::start(app.handle());
        Ok(())
    });
    #[cfg(not(feature = "field-tests"))]
    let builder = builder.invoke_handler(tauri::generate_handler![restart_shell, vault::vault_lookup, link::open_link, ipc::lab_result, ipc::lab_console]);
    #[cfg(feature = "field-tests")]
    let builder = builder
        .invoke_handler(tauri::generate_handler![
            restart_shell,
            ipc::lab_result,
            ipc::lab_console,
            vault::vault_lookup,
            link::open_link,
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
