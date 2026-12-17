//! Runs one lab command as root (owner decision 2026-12-17: the lab may run
//! any command on the owner's board, no allowlist).
//!
//! `tahtapilot-root.socket` starts one instance per connection (`Accept=yes`)
//! with the connection on stdin and stdout. Only root and the `tahtapilot`
//! service user may connect (socket mode 0660 and a peer check here). The
//! request is one JSON object `{"cmd": "...", "timeoutS": n}`; the answer is
//! one JSON object with the exit status and the cut output. Every command is
//! written to the journal (stderr) before it runs.

#![cfg_attr(not(unix), allow(dead_code))]

use serde::{Deserialize, Serialize};

/// Longest command text, and the request around it.
const MAX_CMD: usize = 4096;
const MAX_REQUEST: usize = 8 << 10;
/// Longest run; the server never resends a root command and gives up on
/// its answer `timeoutS` + 60 s after delivery.
pub const MAX_SECONDS: u64 = 300;
/// The answer must fit the lab's 64 KiB result with room to spare.
const MAX_ANSWER: usize = 40 << 10;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Request {
    cmd: String,
    timeout_s: u64,
}

#[derive(Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct Answer {
    #[serde(skip_serializing_if = "Option::is_none")]
    exit: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    signal: Option<i32>,
    timed_out: bool,
    /// A background child still held stdout or stderr when the answer left;
    /// the output is what had arrived by then.
    pipe_open: bool,
    stdout: String,
    stderr: String,
    truncated: bool,
    ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn parse(raw: &[u8]) -> Result<Request, &'static str> {
    if raw.len() > MAX_REQUEST {
        return Err("request too large");
    }
    let req: Request = serde_json::from_slice(raw).map_err(|_| "bad request")?;
    if req.cmd.trim().is_empty() || req.cmd.len() > MAX_CMD || req.cmd.contains('\0') {
        return Err("bad command");
    }
    if !(1..=MAX_SECONDS).contains(&req.timeout_s) {
        return Err("bad timeout");
    }
    Ok(req)
}

/// Serialises the answer, halving the longer output until it fits.
fn encode(mut a: Answer) -> Vec<u8> {
    loop {
        let raw = serde_json::to_vec(&a).unwrap_or_default();
        if raw.len() <= MAX_ANSWER || (a.stdout.is_empty() && a.stderr.is_empty()) {
            return raw;
        }
        a.truncated = true;
        let longer = if a.stdout.len() >= a.stderr.len() {
            &mut a.stdout
        } else {
            &mut a.stderr
        };
        let half = longer.floor_char_boundary(longer.len() / 2);
        longer.truncate(half);
    }
}

#[cfg(unix)]
mod run {
    use super::{Answer, MAX_ANSWER, Request};
    use std::io::Read;
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    use std::process::{Command, Stdio};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::{Duration, Instant};

    /// What one pipe has given so far.
    #[derive(Default)]
    struct Pipe {
        kept: Vec<u8>,
        more: bool,
        closed: bool,
    }

    /// After the shell ends, how long a background child may keep a pipe open.
    const DRAIN: Duration = Duration::from_secs(2);

    pub fn command(req: &Request) -> Answer {
        let started = Instant::now();
        let deadline = started + Duration::from_secs(req.timeout_s);
        let mut child = match Command::new("/bin/bash")
            .args(["-c", &req.cmd])
            .env_clear()
            .env(
                "PATH",
                "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
            )
            .env("HOME", "/root")
            .env("LANG", "C.UTF-8")
            .env("DEBIAN_FRONTEND", "noninteractive")
            .current_dir("/")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                return Answer {
                    error: Some(format!("spawn: {e}")),
                    ..Answer::default()
                };
            }
        };
        let shared: [Arc<Mutex<Pipe>>; 2] = Default::default();
        let pipes: [Option<Box<dyn Read + Send>>; 2] = [
            child.stdout.take().map(|p| Box::new(p) as _),
            child.stderr.take().map(|p| Box::new(p) as _),
        ];
        for (pipe, into) in pipes.into_iter().zip(shared.iter().cloned()) {
            std::thread::spawn(move || {
                // Keeps reading past the cap so the command never blocks on a full pipe.
                let mut buf = [0u8; 8192];
                if let Some(mut pipe) = pipe {
                    while let Ok(n) = pipe.read(&mut buf) {
                        if n == 0 {
                            break;
                        }
                        let mut p = into.lock().unwrap_or_else(PoisonError::into_inner);
                        let room = MAX_ANSWER.saturating_sub(p.kept.len());
                        p.kept.extend_from_slice(&buf[..n.min(room)]);
                        p.more |= n > room;
                    }
                }
                into.lock().unwrap_or_else(PoisonError::into_inner).closed = true;
            });
        }
        let group = rustix::process::Pid::from_child(&child);
        let mut answer = Answer::default();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() >= deadline => {
                    answer.timed_out = true;
                    let _ =
                        rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
                    break child.wait().ok();
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Err(e) => {
                    answer.error = Some(e.to_string());
                    break None;
                }
            }
        };
        if let Some(status) = status {
            answer.exit = status.code();
            answer.signal = status.signal();
        }
        let drain_until = Instant::now() + DRAIN;
        let all_closed = || {
            shared
                .iter()
                .all(|p| p.lock().unwrap_or_else(PoisonError::into_inner).closed)
        };
        while !all_closed() && Instant::now() < drain_until {
            std::thread::sleep(Duration::from_millis(20));
        }
        for (i, p) in shared.iter().enumerate() {
            let p = p.lock().unwrap_or_else(PoisonError::into_inner);
            // A background child still holding the pipe: what arrived so far.
            answer.pipe_open |= !p.closed;
            answer.truncated |= p.more;
            let text = String::from_utf8_lossy(&p.kept).into_owned();
            if i == 0 {
                answer.stdout = text;
            } else {
                answer.stderr = text;
            }
        }
        answer.ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        answer
    }

    /// Root and the service user only (the socket's group is the service's).
    pub fn peer_allowed() -> Result<u32, String> {
        let stdin = std::io::stdin();
        let cred =
            rustix::net::sockopt::socket_peercred(&stdin).map_err(|e| format!("peer: {e}"))?;
        let uid = cred.uid.as_raw();
        let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
        if uid == 0 || super::service_uid(&passwd) == Some(uid) {
            Ok(uid)
        } else {
            Err(format!("peer uid {uid} refused"))
        }
    }
}

/// The `tahtapilot` user's uid from `/etc/passwd`.
fn service_uid(passwd: &str) -> Option<u32> {
    passwd.lines().find_map(|line| {
        let mut f = line.split(':');
        (f.next()? == "tahtapilot").then(|| f.nth(1)?.parse().ok())?
    })
}

#[cfg(unix)]
fn main() {
    use std::io::{Read, Write};
    let uid = match run::peer_allowed() {
        Ok(uid) => uid,
        Err(e) => {
            eprintln!("root command refused: {e}");
            std::process::exit(1);
        }
    };
    let mut raw = Vec::new();
    let _ = std::io::stdin()
        .take(MAX_REQUEST as u64 + 1)
        .read_to_end(&mut raw);
    let answer = match parse(&raw) {
        Ok(req) => {
            eprintln!(
                "root command uid={uid} timeout={}s: {:?}",
                req.timeout_s, req.cmd
            );
            let a = run::command(&req);
            eprintln!(
                "root command done exit={:?} signal={:?} timed_out={} ms={}",
                a.exit, a.signal, a.timed_out, a.ms
            );
            a
        }
        Err(e) => {
            eprintln!("root command refused: {e}");
            Answer {
                error: Some(e.to_owned()),
                ..Answer::default()
            }
        }
    };
    let mut out = std::io::stdout();
    let _ = out.write_all(&encode(answer));
    let _ = out.flush();
}

#[cfg(not(unix))]
fn main() {
    eprintln!("tahtapilot-root runs on the board (Linux) only");
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_the_request() {
        assert_eq!(
            parse(br#"{"cmd":"id","timeoutS":5}"#).map(|r| r.cmd),
            Ok("id".to_owned())
        );
        for bad in [
            &br#"{"cmd":"","timeoutS":5}"#[..],
            br#"{"cmd":"  ","timeoutS":5}"#,
            br#"{"cmd":"id","timeoutS":0}"#,
            br#"{"cmd":"id","timeoutS":301}"#,
            br#"{"cmd":"id"}"#,
            br#"{"cmd":"id","timeoutS":5,"x":1}"#,
            br#"{"cmd":"a\u0000b","timeoutS":5}"#,
            b"not json",
        ] {
            assert!(parse(bad).is_err(), "{}", String::from_utf8_lossy(bad));
        }
        let long = format!(r#"{{"cmd":"{}","timeoutS":5}}"#, "a".repeat(MAX_CMD + 1));
        assert!(parse(long.as_bytes()).is_err());
    }

    #[test]
    fn an_answer_always_fits() {
        let a = Answer {
            exit: Some(0),
            stdout: "\u{1}".repeat(MAX_ANSWER),
            stderr: "ş".repeat(MAX_ANSWER / 2),
            ..Answer::default()
        };
        let raw = encode(a);
        assert!(raw.len() <= MAX_ANSWER, "{}", raw.len());
        let back: serde_json::Value = serde_json::from_slice(&raw).expect("json");
        assert_eq!(back["truncated"], true);
        assert_eq!(back["exit"], 0);
    }

    #[test]
    fn finds_the_service_user() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\ntahtapilot:x:998:998::/var/lib/tahtapilot:/usr/sbin/nologin\n";
        assert_eq!(service_uid(passwd), Some(998));
        assert_eq!(service_uid("root:x:0:0::/:/bin/sh\n"), None);
    }

    #[cfg(unix)]
    #[test]
    fn runs_and_reports_a_command() {
        let a = run::command(&Request {
            cmd: "echo out; echo err >&2; exit 3".to_owned(),
            timeout_s: 10,
        });
        assert_eq!(
            (a.exit, a.stdout.as_str(), a.stderr.as_str()),
            (Some(3), "out\n", "err\n")
        );
        assert!(!a.timed_out && !a.pipe_open);
    }

    #[cfg(unix)]
    #[test]
    fn keeps_output_a_background_child_holds_open() {
        let a = run::command(&Request {
            cmd: "echo started; sleep 20 &".to_owned(),
            timeout_s: 10,
        });
        assert_eq!((a.exit, a.stdout.as_str()), (Some(0), "started\n"));
        assert!(a.pipe_open && !a.timed_out);
    }

    #[cfg(unix)]
    #[test]
    fn kills_the_whole_group_at_the_deadline() {
        let started = std::time::Instant::now();
        let a = run::command(&Request {
            cmd: "sleep 30 & sleep 30".to_owned(),
            timeout_s: 1,
        });
        assert!(a.timed_out);
        // The whole group died, so both pipes closed before the drain ended.
        assert!(!a.pipe_open, "a background sleep outlived the deadline");
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
    }
}
