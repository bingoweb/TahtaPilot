//! Who may be the desktop agent: the user of seat0's active, local X11
//! session (Go: `ActiveSessionPolicy`), read from `loginctl` with `LC_ALL=C`.
#![cfg_attr(
    not(unix),
    allow(dead_code, reason = "the agent socket exists on Unix only")
)]

use std::collections::HashMap;
use std::time::Duration;

pub const LOGINCTL: &str = "/usr/bin/loginctl";
const TIMEOUT: Duration = Duration::from_secs(2);
const MAX_OUTPUT: usize = 4096;

/// The active session's uid.
///
/// # Errors
/// No active local X11 session, or `loginctl` failed or answered oddly.
pub async fn active_uid() -> Result<u32, String> {
    tokio::time::timeout(TIMEOUT, async {
        let seat = run(&["show-seat", "seat0", "--property=ActiveSession"]).await?;
        let id = session_id(&seat)?;
        let session = run(&[
            "show-session",
            &id,
            "--property=User",
            "--property=Type",
            "--property=Class",
            "--property=Active",
            "--property=Remote",
            "--property=State",
        ])
        .await?;
        session_uid(&session)
    })
    .await
    .map_err(|_| "loginctl timed out".to_owned())?
}

async fn run(args: &[&str]) -> Result<String, String> {
    let out = tokio::process::Command::new(LOGINCTL)
        .arg("--no-pager")
        .args(args)
        .env_clear()
        .env("LC_ALL", "C")
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|e| format!("loginctl: {e}"))?;
    if !out.status.success() {
        return Err(format!("loginctl {}: {}", args[0], out.status));
    }
    if out.stdout.len() > MAX_OUTPUT {
        return Err("loginctl: output too large".into());
    }
    String::from_utf8(out.stdout).map_err(|_| "loginctl: output not UTF-8".into())
}

/// `ActiveSession=<id>`; empty output or value means no session.
fn session_id(out: &str) -> Result<String, String> {
    if out.trim().is_empty() {
        return Err("no active local graphical session on seat0".into());
    }
    let props = properties(out, &["ActiveSession"])?;
    let id = &props["ActiveSession"];
    if id.is_empty() {
        return Err("no active local graphical session on seat0".into());
    }
    if id.len() > 64 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("loginctl: invalid session id".into());
    }
    Ok(id.clone())
}

fn session_uid(out: &str) -> Result<u32, String> {
    let s = properties(out, &["User", "Type", "Class", "Active", "Remote", "State"])?;
    let local_x11 = s["Type"] == "x11"
        && s["Class"] == "user"
        && s["Active"] == "yes"
        && s["Remote"] == "no"
        && s["State"] == "active";
    if !local_x11 {
        return Err("no active local graphical session on seat0".into());
    }
    let user = &s["User"];
    match user.parse::<u32>() {
        Ok(uid) if uid.to_string() == *user => Ok(uid),
        _ => Err("loginctl: invalid session user".into()),
    }
}

/// Exactly the wanted `key=value` lines, each once.
fn properties(out: &str, keys: &[&str]) -> Result<HashMap<String, String>, String> {
    let mut got = HashMap::new();
    for line in out.trim_end_matches('\n').split('\n') {
        let Some((k, v)) = line.split_once('=') else {
            return Err("loginctl: unexpected output line".into());
        };
        if !keys.contains(&k) {
            return Err("loginctl: unexpected output line".into());
        }
        if got.insert(k.to_owned(), v.to_owned()).is_some() {
            return Err(format!("loginctl: duplicate property {k}"));
        }
    }
    if let Some(k) = keys.iter().find(|k| !got.contains_key(**k)) {
        return Err(format!("loginctl: missing property {k}"));
    }
    Ok(got)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCAL: &str = "User=1000\nType=x11\nClass=user\nActive=yes\nRemote=no\nState=active\n";

    #[test]
    fn reads_the_active_local_session() {
        assert_eq!(session_id("ActiveSession=c2\n").unwrap(), "c2");
        assert_eq!(session_uid(LOCAL).unwrap(), 1000);
    }

    #[test]
    fn refuses_other_sessions_and_odd_output() {
        for bad in [
            "",
            "ActiveSession=\n",
            "ActiveSession=../1\n",
            "Active=yes\n",
        ] {
            assert!(session_id(bad).is_err(), "{bad:?}");
        }
        for (from, to) in [
            ("Type=x11", "Type=wayland"),
            ("Class=user", "Class=greeter"),
            ("Active=yes", "Active=no"),
            ("Remote=no", "Remote=yes"),
            ("State=active", "State=online"),
            ("User=1000", "User=01000"),
            ("User=1000", "User=-1"),
            ("State=active\n", "State=active\nState=active\n"),
            ("State=active\n", "State=active\nName=x\n"),
            ("User=1000\n", ""),
        ] {
            let out = LOCAL.replacen(from, to, 1);
            assert!(session_uid(&out).is_err(), "{out:?}");
        }
    }
}
