//! The board switched off in the evening. Nobody loses their work: it waits
//! while somebody uses the board, and says so a minute before.

use std::time::Duration;

use jiff::ZonedDateTime;
use serde_json::{Value, json};
use tp_plan::tasks::Settings;

use crate::{
    Board,
    prepare::{self, FRESH, QUIET},
};

const ASK_EVERY: Duration = Duration::from_mins(1);
const WARNING: Duration = Duration::from_mins(1);

/// Another time or other days: the timer comes again for those. The board may
/// have slept while it waited: then that evening is over.
pub fn still(new: &Settings, begun: &Settings, now: &ZonedDateTime, last: i64) -> bool {
    new.off == begun.off && new.off_due(now, last).is_some()
}

/// Says `done` when the board may be switched off. `wait` is how long a board
/// in use is waited for.
pub fn run(board: &impl Board, still: impl Fn() -> bool, wait: Duration) -> Value {
    let mut waited = Duration::ZERO;
    loop {
        if !still() {
            return json!({ "result": "off" });
        }
        // Nobody is left without a warning.
        if free(board) == Ok(true) && warn(board).is_ok() {
            board.sleep(WARNING);
            waited += WARNING;
            // A touch in that minute is the answer.
            if still() && free(board) == Ok(true) {
                return json!({ "result": "done" });
            }
        }
        if waited >= wait {
            return json!({ "result": "in-use" });
        }
        board.sleep(ASK_EVERY);
        waited += ASK_EVERY;
    }
}

/// An error means that it is not known; then the board stays on.
fn free(board: &impl Board) -> Result<bool, String> {
    if prepare::phone_in_use(board)? || installing(board)? {
        return Ok(false);
    }
    // Nobody is logged in: nothing is open.
    let Some(session) = prepare::session(board)? else {
        return Ok(true);
    };
    Ok(session.age >= FRESH
        && !prepare::playing(board, &session)?
        && prepare::untouched(board, &session)? >= QUIET)
}

/// An installation cut short leaves half a program.
fn installing(board: &impl Board) -> Result<bool, String> {
    let units = [
        "tahtapilot-is",
        "tahtapilot-update.service",
        "tahtapilot-system-update.service",
        "tahtapilot-temizlik.service",
        "apt-daily-upgrade.service",
    ];
    let args = [&["show", "-p", "ActiveState", "--value"], &units[..]].concat();
    let said = board.run("systemctl", &args)?;
    let idle = |l: &&str| ["inactive", "failed"].contains(l);
    if said.split_whitespace().filter(idle).count() != units.len() {
        return Ok(true);
    }
    // Whoever else installs holds dpkg's own locks: Pardus' software centre,
    // or somebody at a terminal.
    let files = ["/var/lib/dpkg/lock-frontend", "/var/lib/dpkg/lock"];
    let files = board.run("stat", &[&["-c", ":%i "], &files[..]].concat())?;
    let held = board.run("cat", &["/proc/locks"])?;
    Ok(files
        .lines()
        .any(|f| held.contains(&format!("{} ", f.trim()))))
}

fn warn(board: &impl Board) -> Result<(), String> {
    let Some(session) = prepare::session(board)? else {
        return Ok(());
    };
    prepare::as_user(
        board,
        &session,
        &[
            "env",
            "DISPLAY=:0",
            "notify-send",
            "-u",
            "critical",
            "-t",
            "60000",
            "Tahta bir dakika sonra kapanacak",
            "Kullanmayı sürdürmek için ekrana dokunun.",
        ],
    )
    .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        prepare::tests::{ABOUT, board, said},
        tests::Fake,
    };

    const WAIT: Duration = Duration::from_hours(2);
    const QUIET_UNITS: &str = "inactive\n\ninactive\n\nfailed\n\ninactive\n\ninactive";

    fn evening(idle: &[u64]) -> Fake {
        let idle: Vec<String> = idle.iter().map(|ms| said(&json!(ms))).collect();
        let idle: Vec<&str> = idle.iter().map(String::as_str).collect();
        quiet(board())
            .on("/proc/uptime", &["90000.10 1.0"])
            .on("get_idletime", &idle)
    }

    #[test]
    fn a_night_asleep_ends_the_evening() {
        let mut begun = Settings::default();
        begun.off.on = true;
        let at = |text: &str| -> ZonedDateTime { format!("{text}+03:00[+03:00]").parse().unwrap() };
        assert!(still(&begun, &begun, &at("2026-12-21T19:00:00"), 0));
        assert!(!still(&begun, &begun, &at("2026-12-22T08:00:00"), 0));
        let mut other = begun.clone();
        other.off.at = "18:30".to_owned();
        assert!(!still(&other, &begun, &at("2026-12-21T19:00:00"), 0));
    }

    /// No phone, no installation.
    fn quiet(board: Fake) -> Fake {
        board
            .on("ActiveState", &[QUIET_UNITS])
            .on("status.json", &[r#"{"at":990,"inUse":false}"#])
            .on("date +%s", &["1000"])
            .on("stat -c", &[":422\n:421"])
            .on(
                "/proc/locks",
                &["1: FLOCK ADVISORY WRITE 9 103:02:4220 0 EOF"],
            )
    }

    /// Like an evening nobody is there, but for one answer.
    fn but(part: &'static str, answer: &str) -> Fake {
        let one = Fake::default().on(part, &[answer]);
        let idle = said(&json!(3_600_000));
        quiet(one)
            .on("ActiveSession", &["c3"])
            .on("show-seat", &["c3 7"])
            .on("show-session c3", &["Class=greeter\nType=x11"])
            .on("show-session 7", &[ABOUT])
            .on("/proc/uptime", &["90000.10 1.0"])
            .on("get_idletime", &[&idle])
    }

    #[test]
    fn an_idle_board_is_warned_and_switched_off() {
        let board = evening(&[3_600_000]);
        assert_eq!(run(&board, || true, WAIT)["result"], "done");
        assert_eq!(board.called("notify-send"), 1);
        assert_eq!(*board.slept.borrow(), WARNING);
        // The caller does it, after it has written the result down.
        assert_eq!(board.called("poweroff"), 0);
    }

    #[test]
    fn a_touch_puts_it_off() {
        let board = evening(&[3_600_000, 5_000, 3_600_000]);
        assert_eq!(run(&board, || true, WAIT)["result"], "done");
        assert_eq!(board.called("notify-send"), 2);
        let busy = evening(&[5_000]);
        assert_eq!(run(&busy, || true, WAIT)["result"], "in-use");
        assert_eq!(*busy.slept.borrow(), WAIT);
        assert_eq!(busy.called("notify-send"), 0);
    }

    #[test]
    fn an_installation_is_not_cut_short() {
        for said in ["inactive activating inactive inactive inactive", "!no", ""] {
            let busy = but("ActiveState", said);
            assert_eq!(run(&busy, || true, WAIT)["result"], "in-use", "{said}");
        }
        let nobody = quiet(Fake::default())
            .on("show-seat", &["c1"])
            .on("show-session c1", &["Class=greeter\nType=x11"]);
        assert_eq!(run(&nobody, || true, WAIT)["result"], "done");
        assert_eq!(run(&nobody, || false, WAIT)["result"], "off");
    }

    #[test]
    fn not_knowing_keeps_the_board_on() {
        assert_eq!(
            run(&but("no such call", ""), || true, WAIT)["result"],
            "done"
        );
        for (part, said) in [
            ("status.json", r#"{"at":990,"inUse":true}"#),
            ("status.json", "!no"),
            ("short sinks", "42 alsa_output.usb PipeWire RUNNING"),
            ("short sinks", "!no"),
            ("ActiveSession", "!no"),
            ("show-seat", "!no"),
            ("show-session 7", "!no"),
            ("show-session 7", "Class=user\nType=wayland"),
            ("/proc/uptime", "300.0 1.0"),
            ("get_idletime", "!no"),
            ("/proc/locks", "1: POSIX ADVISORY WRITE 9 103:02:422 0 EOF"),
            ("/proc/locks", "!no"),
            ("stat -c", "!no"),
            ("notify-send", "!no"),
        ] {
            let busy = but(part, said);
            assert_eq!(
                run(&busy, || true, WAIT)["result"],
                "in-use",
                "{part} {said}"
            );
        }
    }
}
