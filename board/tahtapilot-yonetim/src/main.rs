//! The board's side of the management dashboard (ADR 0025). The owner's
//! computer starts it as root through `ssh tahta`; it talks on its standard
//! input and output, opens no port and ends with the connection.
//!
//! In: one request a line, `{"id":7,"do":"files.list","with":{"path":"/"}}`.
//! Out: `{"id":7,"ok":…}` or `{"id":7,"error":"izin","detail":"…"}`, and what
//! the board tells by itself: `{"tell":"status","data":…}`.
//!
//! `screen` is another job: systemd starts it for each connection to the
//! remote desktop socket (`live.rs`).

#[cfg(unix)]
mod advanced;
#[cfg(unix)]
mod bluetooth;
#[cfg(unix)]
mod board;
#[cfg(unix)]
mod check;
#[cfg(unix)]
mod contents;
#[cfg(unix)]
mod disks;
#[cfg(unix)]
mod events;
#[cfg(unix)]
mod files;
#[cfg(unix)]
mod health;
#[cfg(unix)]
mod live;
#[cfg(unix)]
mod login;
#[cfg(unix)]
mod logs;
#[cfg(unix)]
mod look;
#[cfg(unix)]
mod net;
#[cfg(unix)]
mod packages;
#[cfg(unix)]
mod panel;
#[cfg(unix)]
mod printers;
#[cfg(unix)]
mod processes;
#[cfg(unix)]
mod requests;
#[cfg(unix)]
mod run;
#[cfg(unix)]
mod scenes;
#[cfg(unix)]
mod screen;
#[cfg(unix)]
mod services;
#[cfg(unix)]
mod show;
#[cfg(unix)]
mod sound;
#[cfg(unix)]
mod sources;
#[cfg(unix)]
mod startup;
#[cfg(unix)]
mod status;
#[cfg(unix)]
mod system;
#[cfg(unix)]
mod term;
#[cfg(unix)]
mod timers;
#[cfg(unix)]
mod trash;
#[cfg(unix)]
mod unlock;
#[cfg(unix)]
mod users;
#[cfg(unix)]
mod wake;
#[cfg(unix)]
mod wall;
#[cfg(unix)]
mod web;
#[cfg(unix)]
mod xfce;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        [] => run(),
        #[cfg(unix)]
        ["screen"] => live::serve(),
        _ => {
            eprintln!("kullanım: tahtapilot-yonetim [screen] (istekler standart girişten okunur)");
            ExitCode::from(2)
        }
    }
}

#[cfg(unix)]
fn run() -> ExitCode {
    requests::serve();
    ExitCode::SUCCESS
}

#[cfg(not(unix))]
fn run() -> ExitCode {
    eprintln!("tahtapilot-yonetim yalnızca tahtada çalışır");
    ExitCode::from(2)
}
