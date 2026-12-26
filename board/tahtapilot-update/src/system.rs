//! Pardus system upgrades, one package at a time, never during a lesson
//! (once Go `update/system.go`).

use std::path::Path;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::updater::{APT_CONF, APT_WAIT, Updater, lock_holder, rfc3339};

const UPGRADED_PAUSE: Duration = Duration::from_hours(24);
const ATTEMPT_PAUSE: Duration = Duration::from_hours(6);
const MIN_FREE: u64 = 2 << 30;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SystemState {
    last_attempt: String,
    last_upgrade: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SystemStatus<'a> {
    at: &'a str,
    result: &'a str,
    reboot_required: bool,
    remaining: usize,
}

fn parse_time(value: &str) -> Option<SystemTime> {
    value.parse::<jiff::Timestamp>().ok().map(|t| {
        SystemTime::UNIX_EPOCH + Duration::from_secs(u64::try_from(t.as_second()).unwrap_or(0))
    })
}

/// The package names of `apt-get -s upgrade`'s `Inst` lines.
///
/// # Errors
/// An `Inst` line without a valid package name.
pub fn plan_names(plan: &str) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for line in plan.lines().filter(|l| l.starts_with("Inst ")) {
        let rest = &line["Inst ".len()..];
        let end = rest.find([' ', ':']).unwrap_or(rest.len());
        let name = &rest[..end];
        let valid = end < rest.len()
            && name
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            && name.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'+' | b'.' | b'-')
            });
        if !valid {
            return Err(format!("invalid system package plan: {line:?}"));
        }
        names.push(name.to_owned());
    }
    Ok(names)
}

impl Updater<'_> {
    fn read_system_state(&self) -> SystemState {
        match std::fs::read(&self.paths.system_state) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => SystemState::default(),
            Ok(raw) => serde_json::from_slice(&raw).unwrap_or_else(|e| {
                tracing::warn!(err = %e, "system update state unreadable, starting fresh");
                SystemState::default()
            }),
            Err(e) => {
                tracing::warn!(err = %e, "system update state unreadable, starting fresh");
                SystemState::default()
            }
        }
    }

    fn save_system_state(&self, state: &SystemState) -> Result<(), String> {
        let mut raw = serde_json::to_vec(state).map_err(|e| e.to_string())?;
        raw.push(b'\n');
        tp_signing::write_file_atomic(&self.paths.system_state, &raw, 0o600)
            .map_err(|e| format!("system update state: {e}"))
    }

    /// The file the service's self-test reads.
    fn write_system_status(&self, at: &str, result: &str, remaining: usize) -> Result<(), String> {
        let status = SystemStatus {
            at,
            result,
            reboot_required: self.paths.reboot_required.exists(),
            remaining,
        };
        let mut raw = serde_json::to_vec(&status).map_err(|e| e.to_string())?;
        raw.push(b'\n');
        tp_signing::write_file_atomic(&self.paths.system_status, &raw, 0o644)
            .map_err(|e| format!("system update status: {e}"))
    }

    /// Downloads the Pardus upgrades and installs them one by one, pausing as
    /// soon as the board is in use; at most once a day, retried after 6 h.
    /// A package that fails does not hold back the others: while one cannot
    /// be configured apt reports every install as failed, but still does it.
    ///
    /// # Errors
    /// The failed step; the status file says "failed".
    pub fn system_round(
        &self,
        free_bytes: &dyn Fn(&Path) -> std::io::Result<u64>,
    ) -> Result<(), String> {
        if self.in_use() {
            return Ok(());
        }
        let now = self.clock.now();
        let mut state = self.read_system_state();
        // A time still to come was written by a clock that was ahead.
        let past = |text: &str| parse_time(text).filter(|t| *t <= now);
        let last_upgrade = past(&state.last_upgrade);
        let since = |t: SystemTime| now.duration_since(t).unwrap_or(Duration::ZERO);
        if last_upgrade.is_some_and(|t| since(t) < UPGRADED_PAUSE) {
            return Ok(());
        }
        let last_attempt = past(&state.last_attempt);
        if let Some(attempt) = last_attempt
            && since(attempt) < ATTEMPT_PAUSE
            && last_upgrade.is_none_or(|upgrade| attempt > upgrade)
        {
            return Ok(());
        }
        let at = rfc3339(now);
        state.last_attempt.clone_from(&at);
        let fail = |e: String, remaining: usize| -> String {
            match self.write_system_status(&at, "failed", remaining) {
                Ok(()) => e,
                Err(w) => format!("{e}; {w}"),
            }
        };
        self.save_system_state(&state).map_err(|e| fail(e, 0))?;
        let available = free_bytes(Path::new("/")).map_err(|e| fail(e.to_string(), 0))?;
        if available < MIN_FREE {
            return self.write_system_status(&at, "low-disk", 0);
        }
        // The first word of what went wrong; the rest mostly repeats it.
        let mut failure = self.runner.repair("dpkg", &["--configure", "-a"]).err();
        self.runner
            .run("apt-get", &[&APT_WAIT[..], &["update"]].concat())
            .map_err(|e| fail(e, 0))?;
        let download = [
            &APT_WAIT[..],
            &[
                "-o",
                "Acquire::http::Dl-Limit=2048",
                "-y",
                "--download-only",
                "upgrade",
                "--with-new-pkgs",
            ],
        ]
        .concat();
        self.runner
            .run("apt-get", &download)
            .map_err(|e| fail(e, 0))?;
        let plan = || {
            self.runner
                .run("apt-get", &["-s", "upgrade", "--with-new-pkgs"])
                .and_then(|plan| plan_names(&plan))
        };
        let names = plan().map_err(|e| fail(e, 0))?;
        let mut failed = 0;
        for (i, name) in names.iter().enumerate() {
            if self.in_use() {
                if let Some(e) = failure {
                    let left = plan().map_or(names.len() - i + failed, |left| left.len());
                    return Err(fail(e, left));
                }
                let remaining = names.len() - i;
                state.last_attempt.clear();
                self.save_system_state(&state)
                    .map_err(|e| fail(e, remaining))?;
                return self.write_system_status(&at, "paused-in-use", remaining);
            }
            let args = [
                &["-o", "DPkg::Lock::Timeout=600"][..],
                &APT_CONF[..],
                &["-y", "install", "--only-upgrade", "--no-remove", name],
            ]
            .concat();
            if let Err(e) = self.runner.run("apt-get", &args) {
                failed += 1;
                failure.get_or_insert(format!("{name}: {e}"));
                // apt names the holder also when it got the lock in the end and dpkg failed.
                if lock_holder(&e).is_some() && !e.contains("dpkg returned an error code") {
                    // Each of the others would wait ten minutes for it too.
                    failed = names.len() - i;
                    break;
                }
            }
        }
        if let Some(e) = failure {
            let left = plan().map_or(failed, |left| left.len());
            // Nothing left and nothing broken: only the first repair failed.
            if left > 0 || self.runner.run("dpkg", &["--configure", "-a"]).is_err() {
                // What could not be installed stays, so it is not fetched again.
                let _ = self.runner.run("apt-get", &["autoclean"]);
                return Err(fail(e, left));
            }
        }
        self.runner
            .run("apt-get", &["clean"])
            .map_err(|e| fail(e, 0))?;
        state.last_upgrade.clone_from(&at);
        self.save_system_state(&state).map_err(|e| fail(e, 0))?;
        self.write_system_status(&at, "upgraded", 0)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;
    use crate::updater::tests::{Fixture, write_status};

    const PLAN: &str = "NOTE: This is only a simulation!\nInst libc6 [2.36-9] (2.36-9+deb12u14 Debian:12.13/stable [amd64])\nInst firefox-esr:amd64 [1] (2)\nConf libc6 (2.36-9+deb12u14)\n";

    #[expect(clippy::unnecessary_wraps, reason = "the free-space callback's type")]
    fn plenty(_: &Path) -> std::io::Result<u64> {
        Ok(10 << 30)
    }

    fn status(f: &Fixture) -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(&f.paths.system_status).expect("status"))
            .expect("json")
    }

    #[test]
    fn plan_names_match_go() {
        assert_eq!(plan_names(PLAN).expect("plan"), ["libc6", "firefox-esr"]);
        assert!(plan_names("Inst Bad [1]\n").is_err());
        assert!(plan_names("Inst ../x [1]\n").is_err());
        assert!(plan_names("Inst x\n").is_err());
    }

    #[test]
    fn installs_package_by_package() {
        let f = Fixture::new();
        f.runner
            .reply("apt-get -s upgrade --with-new-pkgs", Ok(PLAN));
        f.updater().system_round(&plenty).expect("round");
        let calls = f.runner.calls();
        let installs: Vec<_> = calls
            .iter()
            .filter(|c| c.contains("--only-upgrade"))
            .collect();
        assert_eq!(installs.len(), 2);
        assert!(installs[0].ends_with("-y install --only-upgrade --no-remove libc6"));
        assert!(installs[0].contains("--force-confold"));
        assert_eq!(
            calls.first().map(String::as_str),
            Some("dpkg --configure -a")
        );
        assert_eq!(calls.last().map(String::as_str), Some("apt-get clean"));
        assert_eq!(status(&f)["result"], "upgraded");
        // Within a day nothing runs again.
        let before = f.runner.calls().len();
        f.updater().system_round(&plenty).expect("round");
        assert_eq!(f.runner.calls().len(), before);
    }

    #[test]
    fn pauses_when_the_board_is_in_use() {
        let f = Fixture::new();
        write_status(&f, "0.250", true);
        f.updater().system_round(&plenty).expect("round");
        assert_eq!(
            f.runner.calls(),
            Vec::<String>::new(),
            "nothing during a lesson"
        );
        // In use from the second package on.
        let f = Fixture::new();
        let status_path = f.paths.status.clone();
        let now = f.now_secs();
        f.runner
            .reply("apt-get -s upgrade --with-new-pkgs", Ok(PLAN));
        f.runner.on_call("--no-remove libc6", move || {
            std::fs::create_dir_all(status_path.parent().expect("dir")).expect("dir");
            std::fs::write(
                &status_path,
                format!(r#"{{"version":"0.250","at":{now},"inUse":true}}"#),
            )
            .expect("status");
        });
        f.updater().system_round(&plenty).expect("round");
        let got = status(&f);
        assert_eq!(
            (got["result"].as_str(), got["remaining"].as_u64()),
            (Some("paused-in-use"), Some(1))
        );
        let state: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&f.paths.system_state).expect("state"))
                .expect("json");
        assert_eq!(
            state["lastAttempt"], "",
            "a paused round may run again at once"
        );
    }

    #[test]
    fn stops_on_low_disk_and_on_a_failed_command() {
        let f = Fixture::new();
        f.updater().system_round(&|_| Ok(1 << 30)).expect("round");
        assert_eq!(status(&f)["result"], "low-disk");
        assert_eq!(f.runner.calls(), Vec::<String>::new());

        let f = Fixture::new();
        f.runner
            .reply("apt-get -s upgrade --with-new-pkgs", Ok(PLAN));
        f.runner.reply("--no-remove libc6", Err("broken"));
        assert!(f.updater().system_round(&plenty).is_err());
        let got = status(&f);
        assert_eq!(
            (got["result"].as_str(), got["remaining"].as_u64()),
            (Some("failed"), Some(2))
        );
        // The next try waits six hours.
        let before = f.runner.calls().len();
        assert!(f.updater().system_round(&plenty).is_ok());
        assert_eq!(f.runner.calls().len(), before);
        f.advance(ATTEMPT_PAUSE + Duration::from_secs(1));
        let _ = f.updater().system_round(&plenty);
        assert!(f.runner.calls().len() > before);
    }

    /// Measured with apt 2.6: while a package cannot be configured, `dpkg
    /// --configure -a` and every install fail, but the installs are done.
    #[test]
    fn one_broken_package_does_not_hold_back_the_others() {
        let f = Fixture::new();
        f.runner
            .reply("apt-get -s upgrade --with-new-pkgs", Ok(PLAN));
        f.runner.reply("dpkg --configure -a", Err("aaa: postinst"));
        f.runner.reply("--no-remove", Err("aaa: postinst"));
        // What is left once libc6 and firefox-esr are in.
        let replies = Rc::clone(&f.runner.replies);
        f.runner.on_call("--no-remove firefox-esr", move || {
            let done = ("apt-get -s upgrade".to_owned(), Ok(String::new()));
            replies.borrow_mut().push(done);
        });
        let err = f.updater().system_round(&plenty).expect_err("aaa");
        assert!(err.contains("aaa: postinst"), "{err}");
        let got = status(&f);
        assert_eq!(
            (got["result"].as_str(), got["remaining"].as_u64()),
            (Some("failed"), Some(0))
        );
        let calls = f.runner.calls();
        assert!(calls.iter().any(|c| c.ends_with("--no-remove libc6")));
        // What could not be installed is not fetched again.
        assert!(calls.iter().any(|c| c == "apt-get autoclean"));
        assert!(!calls.iter().any(|c| c == "apt-get clean"));
    }

    #[test]
    fn a_program_that_holds_the_lock_ends_the_round() {
        let f = Fixture::new();
        f.runner
            .reply("apt-get -s upgrade --with-new-pkgs", Ok(PLAN));
        let busy = "E: Could not get lock. It is held by process 12 (synaptic)";
        f.runner.reply("--no-remove libc6", Err(busy));
        assert!(f.updater().system_round(&plenty).is_err());
        assert!(!f.runner.calls().iter().any(|c| c.contains("firefox-esr")));
        assert_eq!(status(&f)["remaining"], 2);
    }

    #[test]
    fn a_lock_that_was_let_go_does_not_end_the_round() {
        let f = Fixture::new();
        f.runner
            .reply("apt-get -s upgrade --with-new-pkgs", Ok(PLAN));
        let waited = "Waiting for cache lock: It is held by process 12 (synaptic)... E: Sub-process /usr/bin/dpkg returned an error code (1)";
        f.runner.reply("--no-remove libc6", Err(waited));
        assert!(f.updater().system_round(&plenty).is_err());
        assert!(f.runner.calls().iter().any(|c| c.contains("firefox-esr")));
    }

    #[test]
    fn a_first_repair_that_failed_does_not_count_when_all_is_well() {
        let f = Fixture::new();
        f.runner
            .reply("apt-get -s upgrade --with-new-pkgs", Ok(PLAN));
        f.runner.reply("dpkg --configure -a", Err("locked"));
        let replies = Rc::clone(&f.runner.replies);
        f.runner.on_call("--no-remove firefox-esr", move || {
            for part in ["dpkg --configure -a", "apt-get -s upgrade"] {
                let well = (part.to_owned(), Ok(String::new()));
                replies.borrow_mut().push(well);
            }
        });
        f.updater().system_round(&plenty).expect("round");
        assert_eq!(status(&f)["result"], "upgraded");
    }

    #[test]
    fn a_lesson_is_not_told_of_packages_that_are_in() {
        let f = Fixture::new();
        let status_path = f.paths.status.clone();
        let now = f.now_secs();
        f.runner
            .reply("apt-get -s upgrade --with-new-pkgs", Ok(PLAN));
        f.runner.reply("--no-remove", Err("aaa: postinst"));
        let replies = Rc::clone(&f.runner.replies);
        f.runner.on_call("--no-remove libc6", move || {
            let left = "Inst firefox-esr:amd64 [1] (2)\n".to_owned();
            replies
                .borrow_mut()
                .push(("apt-get -s upgrade".to_owned(), Ok(left)));
            std::fs::create_dir_all(status_path.parent().expect("dir")).expect("dir");
            let raw = format!(r#"{{"version":"0.250","at":{now},"inUse":true}}"#);
            std::fs::write(&status_path, raw).expect("status");
        });
        assert!(f.updater().system_round(&plenty).is_err());
        assert_eq!(status(&f)["remaining"], 1);
    }

    #[test]
    fn a_failure_before_a_lesson_is_told_and_waits_six_hours() {
        let f = Fixture::new();
        let status_path = f.paths.status.clone();
        let now = f.now_secs();
        f.runner
            .reply("apt-get -s upgrade --with-new-pkgs", Ok(PLAN));
        f.runner.reply("--no-remove libc6", Err("broken"));
        f.runner.on_call("--no-remove libc6", move || {
            std::fs::create_dir_all(status_path.parent().expect("dir")).expect("dir");
            let raw = format!(r#"{{"version":"0.250","at":{now},"inUse":true}}"#);
            std::fs::write(&status_path, raw).expect("status");
        });
        let err = f.updater().system_round(&plenty).expect_err("libc6");
        assert!(err.contains("broken"), "{err}");
        assert_eq!(status(&f)["result"], "failed");
        assert_eq!(status(&f)["remaining"], 2);
        let state = std::fs::read_to_string(&f.paths.system_state).expect("state");
        let state: serde_json::Value = serde_json::from_str(&state).expect("json");
        assert_ne!(state["lastAttempt"], "");
    }

    #[test]
    fn a_clock_that_was_ahead_does_not_stop_the_updates() {
        let f = Fixture::new();
        std::fs::create_dir_all(f.paths.system_state.parent().expect("dir")).expect("dir");
        std::fs::write(
            &f.paths.system_state,
            r#"{"lastUpgrade":"2099-01-01T00:00:00Z","lastAttempt":"2099-01-01T00:00:00Z"}"#,
        )
        .expect("state");
        f.updater().system_round(&plenty).expect("round");
        assert_eq!(status(&f)["result"], "upgraded");
    }

    #[test]
    fn unreadable_state_starts_fresh_and_stays_apart() {
        let f = Fixture::new();
        std::fs::create_dir_all(f.paths.system_state.parent().expect("dir")).expect("dir");
        std::fs::write(&f.paths.system_state, "{").expect("state");
        std::fs::write(&f.paths.state, r#"{"lastResult":"installed"}"#).expect("release state");
        f.updater().system_round(&plenty).expect("round");
        assert_eq!(status(&f)["result"], "upgraded");
        assert_eq!(
            std::fs::read_to_string(&f.paths.state).expect("release state"),
            r#"{"lastResult":"installed"}"#
        );
    }
}
