//! `tahta-ekran`: the classroom board's screen in a window on the owner's
//! computer, with its mouse, keyboard and clipboard.
//!
//! The picture comes from the board's x11vnc (`tahtapilot-vnc.socket`)
//! through `ssh tahta`, so the program needs the same `Host tahta` entry in
//! `~/.ssh/config` as the command line (`infra/vps/README.md`) and knows no
//! address, key or password itself. Nothing listens on this computer.
//!
//! `TP_EKRAN_COMMAND` replaces the ssh command, split at spaces: any program
//! that speaks RFB on its standard input and output.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod keys;
mod link;
mod log;
mod paint;
mod rfb;
mod tight;
mod view;

use std::process::ExitCode;

const ON_THE_BOARD: &str = "nc -N -U /run/tahtapilot-vnc.sock";

fn command() -> Vec<String> {
    if let Ok(own) = std::env::var("TP_EKRAN_COMMAND") {
        return own.split_whitespace().map(str::to_owned).collect();
    }
    let args = [
        "-T",
        "-oBatchMode=yes",
        // A dead tunnel shows within half a minute.
        "-oServerAliveInterval=10",
        "-oServerAliveCountMax=2",
        "tahta",
        ON_THE_BOARD,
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
    match app::run(command()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // A window program has no console to say it on.
            log::write(&format!("stopped: {e}"));
            ExitCode::FAILURE
        }
    }
}
