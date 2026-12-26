//! Runs a program of the board's, for no longer than it was given.

use std::{
    io::{self, Read, Write as _},
    os::{
        fd::{AsFd as _, OwnedFd},
        unix::process::CommandExt as _,
    },
    process::{Child, Command, Output, Stdio},
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    process::{Pid, PidfdFlags, Signal, kill_process_group, pidfd_open},
};

/// To end by itself, once it was told to.
const GRACE: Duration = Duration::from_millis(500);
/// A pipe that takes anything takes this much.
const PIECE: usize = 4096;

/// What does not even end by force: it is stuck in the kernel.
static STUCK: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Every program that runs now, each with a group of its own.
static RUNNING: Mutex<Vec<Pid>> = Mutex::new(Vec::new());

fn held<T>(all: &'static Mutex<Vec<T>>) -> MutexGuard<'static, Vec<T>> {
    all.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ends what is still running: nobody waits for its answer any more.
pub fn leave() {
    for signal in [Signal::TERM, Signal::KILL] {
        for group in &*held(&RUNNING) {
            let _ = kill_process_group(*group, signal);
        }
        if signal == Signal::TERM && !held(&RUNNING).is_empty() {
            thread::sleep(GRACE);
        }
    }
}

/// Nothing when it took longer than `limit`: it is ended then, with all it
/// started. One that is stuck since an earlier time is not begun again, or
/// they would pile up.
pub fn run(command: &mut Command, input: &str, limit: Duration) -> io::Result<Option<Output>> {
    let until = Instant::now() + limit;
    let what = format!("{command:?}");
    if held(&STUCK).contains(&what) {
        return Ok(None);
    }
    let mut child = command
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let group = Pid::from_child(&child);
    held(&RUNNING).push(group);
    let said = pidfd_open(group, PidfdFlags::empty())
        .map_err(io::Error::from)
        .and_then(|ended| listen(&mut child, &ended, input.as_bytes(), until));
    if !matches!(said, Ok(Some(_))) {
        end(child, group, what);
    }
    said
}

fn listen(
    child: &mut Child,
    ended: &OwnedFd,
    mut input: &[u8],
    until: Instant,
) -> io::Result<Option<Output>> {
    let (mut to, mut out, mut err) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let mut status = None;
    while status.is_none() || out.is_some() || err.is_some() {
        if input.is_empty() {
            to = None;
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            // Something it left behind holds its output open: it is over.
            break;
        }
        let ready = {
            let at = |fd, flags| PollFd::from_borrowed_fd(fd, flags);
            let all = [
                status.is_none().then(|| at(ended.as_fd(), PollFlags::IN)),
                out.as_ref().map(|f| at(f.as_fd(), PollFlags::IN)),
                err.as_ref().map(|f| at(f.as_fd(), PollFlags::IN)),
                to.as_ref().map(|f| at(f.as_fd(), PollFlags::OUT)),
            ];
            let mut open: Vec<PollFd<'_>> = all.iter().flatten().cloned().collect();
            let left = Timespec::try_from(left).ok();
            match poll(&mut open, left.as_ref()) {
                Err(rustix::io::Errno::INTR) => continue,
                Err(_) => break,
                Ok(_) => {}
            }
            let mut open = open.iter();
            all.map(|one| one.is_some() && open.next().is_some_and(|f| !f.revents().is_empty()))
        };
        if ready[0] {
            // From here on its number may be another's.
            let mut all = held(&RUNNING);
            status = Some(child.wait()?);
            all.retain(|p| *p != Pid::from_child(child));
        }
        if ready[1] {
            more(&mut out, &mut stdout);
        }
        if ready[2] {
            more(&mut err, &mut stderr);
        }
        if ready[3]
            && let Some(pipe) = &mut to
        {
            // One that does not read it has ended for a reason of its own.
            let took = pipe.write(&input[..input.len().min(PIECE)]);
            input = &input[took.unwrap_or(input.len())..];
        }
    }
    Ok(status.map(|status| Output {
        status,
        stdout,
        stderr,
    }))
}

fn more(from: &mut Option<impl Read>, to: &mut Vec<u8>) {
    let mut piece = [0; 16 * 1024];
    match from.as_mut().map(|f| f.read(&mut piece)) {
        Some(Ok(n @ 1..)) => to.extend(&piece[..n]),
        Some(Err(e)) if e.kind() == io::ErrorKind::Interrupted => {}
        _ => *from = None,
    }
}

/// One that hangs in the kernel, on a disk that was pulled out, ends when it
/// can; nobody waits for it.
fn end(mut child: Child, group: Pid, what: String) {
    let _ = kill_process_group(group, Signal::TERM);
    thread::spawn(move || {
        thread::sleep(GRACE);
        // Not waited for yet, so the number is still its own.
        let _ = kill_process_group(group, Signal::KILL);
        held(&RUNNING).retain(|p| *p != group);
        held(&STUCK).push(what.clone());
        let _ = child.wait();
        let mut stuck = held(&STUCK);
        if let Some(at) = stuck.iter().position(|w| *w == what) {
            stuck.swap_remove(at);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(script: &str, input: &str, limit: Duration) -> Option<Output> {
        run(Command::new("sh").args(["-c", script]), input, limit).unwrap()
    }

    const LONG: Duration = Duration::from_secs(20);
    const SHORT: Duration = Duration::from_millis(300);

    #[test]
    fn it_says_all_and_reads_all() {
        let much = "ş".repeat(300_000);
        let out = sh("tee /dev/stderr; exit 3", &much, LONG).unwrap();
        assert_eq!(out.status.code(), Some(3));
        assert_eq!(out.stdout, much.as_bytes());
        assert_eq!(out.stderr, much.as_bytes());
        // It need not read any of it.
        assert!(sh("exit 0", &much, LONG).unwrap().status.success());
    }

    #[test]
    fn one_that_hangs_is_ended_with_its_children() {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("child");
        let from = Instant::now();
        // Neither listens to being told.
        let script = format!(
            "trap '' TERM; (trap '' TERM; exec sleep 300) & echo $! >{}; wait; sleep 300",
            at.display()
        );
        assert!(sh(&script, "", SHORT).is_none());
        assert!(from.elapsed() < Duration::from_secs(5));
        let child = std::fs::read_to_string(&at).unwrap();
        let state = || std::fs::read_to_string(format!("/proc/{}/stat", child.trim()));
        while state().is_ok_and(|s| !s.contains(") Z ")) {
            assert!(from.elapsed() < Duration::from_secs(10), "still there");
            thread::sleep(Duration::from_millis(50));
        }
    }

    #[test]
    fn one_that_is_stuck_is_not_begun_again() {
        let mut command = Command::new("true");
        let what = format!("{command:?}");
        held(&STUCK).push(what.clone());
        assert!(run(&mut command, "", LONG).unwrap().is_none());
        held(&STUCK).retain(|w| *w != what);
        assert!(run(&mut command, "", LONG).unwrap().is_some());
    }

    #[test]
    fn what_it_leaves_behind_is_not_waited_for() {
        let from = Instant::now();
        let out = sh("echo a; sleep 5 & exit 0", "", SHORT * 3).unwrap();
        assert!(out.status.success());
        assert_eq!(out.stdout, b"a\n");
        assert!(from.elapsed() < Duration::from_secs(4));
    }
}
