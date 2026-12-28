//! `tahta-ekran`: the classroom board on the owner's computer: its screen with
//! mouse, keyboard and clipboard, and the dashboard that manages it.
//!
//! The picture comes from the board's x11vnc (`tahtapilot-vnc.socket`)
//! through `ssh tahta`, so the program needs the same `Host tahta` entry in
//! `~/.ssh/config` as the command line (`infra/vps/README.md`) and knows no
//! address, key or password itself. Nothing listens on this computer. Other
//! boards are in a list of their own (`boards.rs`); `--board <id>` opens the
//! window for one of them.
//!
//! `TP_EKRAN_COMMAND` replaces the ssh command, split at spaces: any program
//! that speaks RFB on its standard input and output. `TP_EKRAN_SHELL` replaces
//! the ssh command of everything else: it gets a shell command as its last
//! argument. `TP_EKRAN_QUIET` opens the window without the keyboard, for trials.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod agent;
mod app;
mod bar;
mod boards;
mod carry;
mod desk;
mod feed;
mod files;
#[cfg_attr(
    not(windows),
    expect(dead_code, reason = "only Windows asks with a dialog")
)]
mod join;
mod keys;
mod link;
mod log;
mod mp4;
mod others;
mod pack;
mod paint;
mod record;
mod rfb;
mod sound;
mod tight;
mod video;
mod view;
mod wake;

use std::process::ExitCode;

use boards::{Board, Boards};

const ON_THE_BOARD: &str = "nc -N -U /run/tahtapilot-vnc.sock";

#[cfg(windows)]
const UNKNOWN: &str = "Seçilen tahta bu bilgisayarın tahta listesinde bulunamadı. Programı yeniden açıp tahtayı listeden seçin.";

/// The program that speaks RFB with the board.
fn command(to: &[String]) -> Vec<String> {
    own("TP_EKRAN_COMMAND").unwrap_or_else(|| {
        let mut command = to.to_vec();
        command.push(ON_THE_BOARD.to_owned());
        command
    })
}

/// Runs its last argument, still to be added, on the board.
fn shell(to: &[String]) -> Vec<String> {
    own("TP_EKRAN_SHELL").unwrap_or_else(|| to.to_vec())
}

fn own(name: &str) -> Option<Vec<String>> {
    let own = std::env::var(name).ok()?;
    Some(own.split_whitespace().map(str::to_owned).collect())
}

/// `ssh` with its options; the board is still to be added.
fn ssh_to() -> Vec<String> {
    let args = [
        "-T",
        "-oBatchMode=yes",
        "-oConnectTimeout=40",
        // A dead tunnel shows within half a minute.
        "-oServerAliveInterval=10",
        "-oServerAliveCountMax=2",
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

/// The id after `--board`.
fn asked(mut args: impl Iterator<Item = String>) -> Option<String> {
    args.find(|a| a == "--board")?;
    args.next()
}

/// Opens the window anew for another board: nothing of the last one stays.
fn open_for(board: &Board) -> std::io::Result<()> {
    std::process::Command::new(std::env::current_exe()?)
        .args(["--board", &board.id])
        .spawn()
        .map(drop)
}

fn main() -> ExitCode {
    #[cfg(windows)]
    if let Some(home) = std::env::home_dir()
        && join::is_new(&home)
        && !join::wait(&home)
    {
        return ExitCode::SUCCESS;
    }
    let boards = Boards::load();
    let asked = asked(std::env::args().skip(1));
    let Some(board) = boards.choose(asked.as_deref()) else {
        log::write(&format!("not in the list of boards: {asked:?}"));
        #[cfg(windows)]
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("TahtaPilot")
            .set_description(UNKNOWN)
            .show();
        return ExitCode::FAILURE;
    };
    join::introduce(&boards, &board.id, &ssh_to());
    #[cfg(windows)]
    join::keep(boards.home());
    let mut to = ssh_to();
    to.extend(board.target(boards.home()));
    match app::run(command(&to), shell(&to), ssh_to(), boards, board) {
        Ok(None) => ExitCode::SUCCESS,
        Ok(Some(next)) => match open_for(&next) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                log::write(&format!("the next board's window: {e}"));
                ExitCode::FAILURE
            }
        },
        Err(e) => {
            // A window program has no console to say it on.
            log::write(&format!("stopped: {e}"));
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_board_is_named_on_the_command_line() {
        let asked = |args: &[&str]| asked(args.iter().map(|&a| a.to_owned()));
        assert_eq!(asked(&["--board", "a"]).as_deref(), Some("a"));
        assert_eq!(asked(&["--board"]), None);
        assert_eq!(asked(&[]), None);
    }
}
