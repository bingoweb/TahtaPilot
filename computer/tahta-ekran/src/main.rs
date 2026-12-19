//! `tahta-ekran`: the classroom board on the owner's computer: its screen with
//! mouse, keyboard and clipboard, and the dashboard that manages it.
//!
//! The picture comes from the board's x11vnc (`tahtapilot-vnc.socket`)
//! through `ssh tahta`, so the program needs the same `Host tahta` entry in
//! `~/.ssh/config` as the command line (`infra/vps/README.md`) and knows no
//! address, key or password itself. Nothing listens on this computer.
//!
//! `TP_EKRAN_COMMAND` replaces the ssh command, split at spaces: any program
//! that speaks RFB on its standard input and output. `TP_EKRAN_SHELL` replaces
//! the ssh command of everything else: it gets a shell command as its last
//! argument. `TP_EKRAN_QUIET` opens the window without the keyboard, for trials.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod agent;
mod app;
mod bar;
mod carry;
mod desk;
mod feed;
mod files;
mod keys;
mod link;
mod log;
mod mp4;
mod pack;
mod paint;
mod record;
mod rfb;
mod sound;
mod tight;
mod video;
mod view;

use std::process::ExitCode;

const ON_THE_BOARD: &str = "nc -N -U /run/tahtapilot-vnc.sock";

/// The program that speaks RFB with the board.
fn command() -> Vec<String> {
    own("TP_EKRAN_COMMAND").unwrap_or_else(|| {
        let mut command = ssh_to_board();
        command.push(ON_THE_BOARD.to_owned());
        command
    })
}

/// Runs its last argument, still to be added, on the board.
fn shell() -> Vec<String> {
    own("TP_EKRAN_SHELL").unwrap_or_else(ssh_to_board)
}

fn own(name: &str) -> Option<Vec<String>> {
    let own = std::env::var(name).ok()?;
    Some(own.split_whitespace().map(str::to_owned).collect())
}

fn ssh_to_board() -> Vec<String> {
    let args = [
        "-T",
        "-oBatchMode=yes",
        "-oConnectTimeout=40",
        // A dead tunnel shows within half a minute.
        "-oServerAliveInterval=10",
        "-oServerAliveCountMax=2",
        "tahta",
    ];
    std::iter::once(ssh())
        .chain(args.map(str::to_owned))
        .collect()
}

/// Windows' own OpenSSH, whatever else is first on the PATH.
fn ssh() -> String {
    std::env::var_os("SystemRoot")
        .map(|root| std::path::Path::new(&root).join("System32/OpenSSH/ssh.exe"))
        .filter(|p| p.is_file())
        .and_then(|p| p.into_os_string().into_string().ok())
        .unwrap_or_else(|| "ssh".to_owned())
}

fn main() -> ExitCode {
    match app::run(command(), shell()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // A window program has no console to say it on.
            log::write(&format!("stopped: {e}"));
            ExitCode::FAILURE
        }
    }
}
