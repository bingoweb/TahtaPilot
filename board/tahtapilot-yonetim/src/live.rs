//! The board's live screen for the owner's computer: one `x11vnc` for each
//! connection, speaking RFB on the socket systemd accepted.
//!
//! Every login has its own X server, and only one of them is on the screen;
//! the picture of the others is black. So the one on the screen is shown, and
//! when another takes its place this connection ends: the computer's program
//! opens a new one by itself within seconds, and that shows the new one.

use std::{
    io,
    os::fd::OwnedFd,
    path::Path,
    process::{Child, Command, ExitCode, ExitStatus},
    time::Duration,
};

use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    io::retry_on_intr,
    process::{Pid, PidfdFlags, Signal, kill_process, pidfd_open},
};

use crate::board::{self, Board, Real};

/// Where `LightDM` keeps root's authority for each X server it started.
const AUTHORITY: &str = "/var/run/lightdm/root";
/// Two short questions to logind each time.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// For letting go of held keys and giving the key repeat back.
const FAREWELL: Duration = Duration::from_secs(3);

/// The X server on the screen, when it is one of `LightDM`'s: a program of a
/// login may name another one to logind, and the owner's keys do not go there.
fn on_screen(board: &impl Board, authority: &Path) -> Option<String> {
    board::display(board).filter(|display| authority.join(display).exists())
}

pub fn serve() -> ExitCode {
    let look = || on_screen(&Real, Path::new(AUTHORITY));
    let shown = look().unwrap_or_else(|| board::FIRST_DISPLAY.to_owned());
    let mut command = Command::new("/usr/bin/x11vnc");
    command.args(arguments(&shown));
    let moved = || look().is_some_and(|now| now != shown);
    match follow(&mut command, moved, LOOK_EVERY) {
        Ok(None) => {
            eprintln!("{shown} is no longer on the screen");
            ExitCode::SUCCESS
        }
        Ok(Some(ended)) if ended.success() => ExitCode::SUCCESS,
        Ok(Some(ended)) => {
            eprintln!("x11vnc: {ended}");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("x11vnc: {e}");
            ExitCode::FAILURE
        }
    }
}

/// It shows the X server with the authority `LightDM` keeps for root, so it
/// works on the login screen and in any session, and it ends with the viewer.
/// - `-safer`: programs on the board's desktop cannot steer this root
///   `x11vnc` through X properties (remote control, reverse connect).
/// - `-clear_keys`: a key held when the connection breaks (Ctrl, Shift) does
///   not stay down on the board.
/// - `-timeout`: a connection that ends before the RFB greeting leaves
///   instead of keeping one of the socket's two places for good.
/// - `-noprimary`: text only selected on the board does not replace what is
///   copied on the viewer's computer.
/// - `-scale`: ETAP boards are 16:9, 4K or 1080p. Through the server tunnel
///   (about 200 KB/s) a full 4K frame took 18 s with Tight JPEG, 1080p takes
///   4 s, and later changes arrive in 0.2 s (measured 2026-12-18).
fn arguments(display: &str) -> Vec<String> {
    let authority = format!("{AUTHORITY}/{display}");
    let first = ["-inetd", "-safer", "-display", display, "-auth", &authority];
    let rest = "-nopw -noxrecord -nobell -clear_keys -timeout 15 -noprimary -scale 1920x1080";
    let all = first.into_iter().chain(rest.split(' '));
    all.map(str::to_owned).collect()
}

/// Runs it until it ends by itself or `moved` says that the screen shows
/// something else; then it is ended, and there is no status.
fn follow(
    command: &mut Command,
    moved: impl Fn() -> bool,
    every: Duration,
) -> io::Result<Option<ExitStatus>> {
    let mut child = command.spawn()?;
    let pid = Pid::from_child(&child);
    let end = pidfd_open(pid, PidfdFlags::empty())?;
    loop {
        if let Some(ended) = within(&mut child, &end, every)? {
            return Ok(Some(ended));
        }
        if moved() {
            break;
        }
    }
    // Asked, not forced: it has the keys and the key repeat to put back.
    let _ = kill_process(pid, Signal::TERM);
    if within(&mut child, &end, FAREWELL)?.is_none() {
        child.kill()?;
        child.wait()?;
    }
    Ok(None)
}

/// Its status, if it ends in this time.
fn within(child: &mut Child, end: &OwnedFd, time: Duration) -> io::Result<Option<ExitStatus>> {
    let time = Timespec::try_from(time).ok();
    let mut one = [PollFd::new(end, PollFlags::IN)];
    retry_on_intr(|| poll(&mut one, time.as_ref()))?;
    child.try_wait()
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, fs, time::Instant};

    use super::*;
    use crate::board::tests::Fake;

    const SOON: Duration = Duration::from_millis(20);

    fn shell(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn the_viewer_leaving_ends_it() {
        let ended = follow(&mut shell("exit 3"), || false, SOON).unwrap();
        assert_eq!(ended.unwrap().code(), Some(3));
    }

    #[test]
    fn another_login_on_the_screen_ends_it_politely() {
        let dir = tempfile::tempdir().unwrap();
        let (ready, put_back) = (dir.path().join("ready"), dir.path().join("back"));
        let script = format!(
            "trap 'echo > {}; exit 2' TERM; echo > {}; while :; do sleep 0.05; done",
            put_back.display(),
            ready.display()
        );
        let asked = Cell::new(0);
        // The same login for a while, then another.
        let moved = || {
            asked.set(asked.get() + 1);
            asked.get() > 2 && ready.exists()
        };
        let began = Instant::now();
        assert!(follow(&mut shell(&script), moved, SOON).unwrap().is_none());
        assert!(asked.get() > 2);
        assert!(fs::exists(&put_back).unwrap());
        assert!(began.elapsed() < FAREWELL);
    }

    #[test]
    fn one_that_does_not_listen_is_ended_by_force() {
        let began = Instant::now();
        let mut deaf = shell("trap '' TERM; while :; do sleep 0.05; done");
        let ended = follow(&mut deaf, || true, SOON.saturating_mul(10)).unwrap();
        assert!(ended.is_none());
        assert!(began.elapsed() >= FAREWELL);
        assert!(began.elapsed() < FAREWELL + Duration::from_secs(5));
    }

    #[test]
    fn only_an_x_server_of_the_login_program_is_shown() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(":1"), "").unwrap();
        let shown = |its: &str| {
            let board = Fake::default()
                .on("-p ActiveSession", &["4"])
                .on("show-session 4 -p Display", &[its]);
            on_screen(&board, dir.path())
        };
        assert_eq!(shown(":1").as_deref(), Some(":1"));
        assert_eq!(shown(":5"), None);
    }

    #[test]
    fn the_x_server_on_the_screen_is_the_one_shown() {
        let all = arguments(":1").join(" ");
        assert!(all.starts_with("-inetd -safer -display :1 -auth /var/run/lightdm/root/:1 "));
        assert!(!all.contains(":0"));
        // What keeps the desktop's programs, and other computers, out.
        assert!(!all.contains("-listen") && !all.contains("-rfbport"));
    }
}
