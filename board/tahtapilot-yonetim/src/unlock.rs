//! Brings a locked session back on the screen.
//!
//! lightdm locks both kinds of Pardus: a login screen with an X server of its
//! own goes over the session. That server takes seconds to start and then
//! takes the screen, also from a session that was brought back meanwhile; and
//! when it ends while it has the screen, lightdm starts another (D186).

use std::{
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

use serde_json::Value;

use crate::board::{Answer, Board, Failure, Session, session, sessions};

const TRIES: usize = 3;
/// How many seconds a login screen's X server may be there before its session.
/// What is still nobody's then was left behind by an earlier one.
const STARTS: usize = 10;
/// A login screen takes the screen at most 1.7 s after its session is there
/// (measured on a board with a hard disk).
const WATCH: Duration = Duration::from_secs(3);
const SECOND: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Seat {
    /// The session is what the screen shows.
    on: bool,
    /// Somebody else's is.
    other: bool,
    /// The login screens that are not going away already.
    logins: Vec<String>,
    /// The X servers without a session.
    empty: Vec<String>,
}

impl Seat {
    fn look(board: &impl Board, id: &str) -> Result<Self, Failure> {
        // Before the sessions: one that comes in between is then not missed.
        let servers = board.said("pgrep", &["-a", "-x", "Xorg"]);
        let mut seat = Self::default();
        let mut shown = Vec::new();
        for (class, s) in sessions(board)? {
            if s.active && class == "user" {
                *(if s.id == id {
                    &mut seat.on
                } else {
                    &mut seat.other
                }) = true;
            }
            if class == "greeter" && !s.closing {
                seat.logins.push(s.id);
            }
            shown.push(s.display);
        }
        let servers = servers
            .lines()
            .filter_map(|l| l.split(' ').find(|w| w.starts_with(':')));
        seat.empty = servers
            .filter(|d| !shown.iter().any(|s| s == d))
            .map(str::to_owned)
            .collect();
        Ok(seat)
    }

    /// Nothing came up since `before`.
    fn as_quiet_as(&self, before: &Self) -> bool {
        self.empty.iter().all(|d| before.empty.contains(d))
            && self.logins.iter().all(|l| before.logins.contains(l))
    }
}

/// `locks` counts what was locked: a later lock is the last word.
pub fn unlock(board: &impl Board, locks: &AtomicUsize) -> Answer {
    let asked = locks.load(Ordering::Relaxed);
    let session = session(board)?;
    let look = || Seat::look(board, &session.id);
    let over = |seat: &Seat| seat.other || locks.load(Ordering::Relaxed) != asked;
    for _ in 0..TRIES {
        let mut before = look()?;
        for _ in 0..STARTS {
            if before.empty.is_empty() {
                break;
            }
            board.sleep(SECOND);
            before = look()?;
        }
        // Whoever logged in meanwhile is at the board.
        if over(&before) {
            return Ok(Value::Null);
        }
        show(board, &session)?;
        board.sleep(WATCH);
        let seat = look()?;
        if over(&seat) {
            return Ok(Value::Null);
        }
        if seat.on && seat.as_quiet_as(&before) {
            end(board, &seat.logins);
            return Ok(Value::Null);
        }
    }
    Err(Failure::new("olmadi", ""))
}

fn show(board: &impl Board, session: &Session) -> Answer {
    if session.xfce {
        // Its locker covers the desktop until it is told so.
        board.run("loginctl", &["unlock-session", &session.id])?;
    }
    board
        .run("loginctl", &["activate", &session.id])
        .map(|_| Value::Null)
}

/// The login screens would stay behind, each with its X server. The session is
/// open already, so nothing here is a failure.
fn end(board: &impl Board, logins: &[String]) {
    // Without one that waits, the process below may be a login being made.
    if logins.is_empty() {
        return;
    }
    for id in logins {
        let _ = board.run("loginctl", &["terminate-session", id]);
    }
    board.sleep(SECOND);
    // The question for the password is a process of lightdm's own and would
    // keep that server. Whoever is logged in has theirs in the session.
    let unit = "/system.slice/lightdm.service";
    let question = "^lightdm --session-child";
    board.said("pkill", &["--cgroup", unit, "-f", question]);
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::{board::tests::Fake, panel};

    /// lightdm with session 7 on `:0`, as it was measured, in milliseconds.
    #[derive(Default)]
    struct Seen {
        now: u64,
        /// When a login screen's X server starts.
        starts: Option<u64>,
        /// It had the screen, and was ended since.
        ended: bool,
        took: bool,
        /// What the screen shows: `7`, `8`, `c` or nothing.
        on: &'static str,
        /// Shown over somebody who had just logged in.
        wrong: bool,
        calls: Vec<String>,
    }

    struct Lightdm {
        seen: Mutex<Seen>,
        /// From its X server to its session, and from there to the screen.
        made: u64,
        takes: u64,
        /// When session 8 logs in, and when somebody locks again.
        other: Option<u64>,
        again: Option<u64>,
        locks: AtomicUsize,
        /// An X server that an earlier release left behind.
        left: bool,
        xfce: bool,
    }

    impl Lightdm {
        /// Locked at 0.
        fn locked(made: u64, takes: u64) -> Self {
            let seen = Seen {
                starts: Some(0),
                on: "7",
                ..Seen::default()
            };
            Self {
                seen: Mutex::new(seen),
                made,
                takes,
                other: None,
                again: None,
                locks: AtomicUsize::new(1),
                left: false,
                xfce: false,
            }
        }

        fn open() -> Self {
            let board = Self::locked(1300, 600);
            board.seen.lock().unwrap().starts = None;
            board
        }

        /// 50 ms after 50 ms.
        fn pass(&self, time: u64) {
            let mut s = self.seen.lock().unwrap();
            for _ in 0..time / 50 {
                s.now += 50;
                if self.other == Some(s.now) {
                    s.on = "8";
                }
                if self.again == Some(s.now) {
                    self.locks.fetch_add(1, Ordering::Relaxed);
                    (s.starts, s.took, s.ended) = (Some(s.now), false, false);
                }
                let Some(age) = s.starts.map(|from| s.now.saturating_sub(from)) else {
                    continue;
                };
                if age == 200 {
                    s.on = "";
                }
                if age >= self.made + self.takes && !s.took {
                    (s.on, s.took) = ("c", true);
                }
            }
        }

        fn after(self, time: u64) -> Self {
            self.pass(time);
            self
        }

        fn unlock(&self) -> Answer {
            unlock(self, &self.locks)
        }

        /// What the screen shows a good while later, and how many X servers
        /// there are.
        fn later(&self) -> (&'static str, usize) {
            self.pass(20_000);
            let on = self.seen.lock().unwrap().on;
            (on, self.servers().lines().count())
        }

        fn servers(&self) -> String {
            let s = self.seen.lock().unwrap();
            let one = |n| format!("70{n} /usr/lib/xorg/Xorg :{n} -seat seat0 vt{n}\n");
            let mut all = one(0);
            if s.starts.is_some_and(|from| s.now >= from) {
                all += &one(1);
            }
            if self.left {
                all += &one(2);
            }
            all
        }

        /// Every program takes its time, so that things change between two.
        fn slow(&self, what: &str, args: &[&str]) -> String {
            let said = self.said(&format!("{what} {}", args.join(" ")));
            self.pass(100);
            said
        }

        fn said(&self, call: &str) -> String {
            if call == "pgrep -a -x Xorg" {
                return self.servers();
            }
            let mut s = self.seen.lock().unwrap();
            let login = s.starts.is_some_and(|from| s.now >= from + self.made);
            let yes = |is| if is { "yes" } else { "no" };
            match call {
                "loginctl show-seat seat0 -p Sessions --value" => {
                    let other = self.other.is_some_and(|at| s.now >= at);
                    let some = |is, id| if is { id } else { "" };
                    return format!("{} 7 {}", some(login, "c"), some(other, "8"));
                }
                "loginctl show-session c" => {
                    let state = if s.ended { "closing" } else { "online" };
                    let on = yes(s.on == "c");
                    return format!(
                        "Name=lightdm\nUser=106\nDisplay=:1\nClass=greeter\nActive={on}\nState={state}"
                    );
                }
                "loginctl show-session 7" | "loginctl show-session 8" => {
                    let id = &call[call.len() - 1..];
                    let (on, desktop) = (yes(s.on == id), if self.xfce { "xfce" } else { "" });
                    // The other one logged in on the login screen's server.
                    let display = if id == "7" { ":0" } else { ":1" };
                    return format!(
                        "Name=u{id}\nUser=100{id}\nDisplay={display}\nClass=user\nActive={on}\nState=online\nDesktop={desktop}"
                    );
                }
                "loginctl activate 7" => {
                    s.wrong |= s.on == "8";
                    s.on = "7";
                }
                "loginctl terminate-session c" if s.took && s.on != "c" => s.ended = true,
                // It has the screen or is about to: lightdm starts another.
                "loginctl terminate-session c" => {
                    (s.starts, s.took) = (Some(s.now + 200), false);
                }
                "loginctl unlock-session 7" => {}
                "pkill --cgroup /system.slice/lightdm.service -f ^lightdm --session-child" => {
                    if s.ended {
                        s.starts = None;
                    }
                }
                other => panic!("{other}"),
            }
            s.calls.push(call.to_owned());
            String::new()
        }
    }

    impl Board for Lightdm {
        fn run_for(&self, _: Duration, what: &str, args: &[&str]) -> Result<String, Failure> {
            Ok(self.slow(what, args))
        }
        fn said_for(&self, _: Duration, what: &str, args: &[&str]) -> String {
            self.slow(what, args)
        }
        fn feed(&self, _: &str, _: &[&str], _: &str) -> Result<Value, Failure> {
            unreachable!()
        }
        fn sleep(&self, time: Duration) {
            self.pass(u64::try_from(time.as_millis()).unwrap());
        }
        fn panel(&self, _: &[u8], _: Option<Duration>) -> Result<Option<panel::Reply>, Failure> {
            unreachable!()
        }
    }

    #[test]
    fn it_opens_at_any_moment_after_a_lock_and_leaves_nothing_behind() {
        for made in [1000, 2500, 6000] {
            for takes in [0, 600, 1700, 2500] {
                for asked in (0..12_000).step_by(100) {
                    let board = Lightdm::locked(made, takes);
                    // The lock is still on its way to lightdm at first.
                    board.seen.lock().unwrap().starts = Some(500);
                    let board = board.after(asked);
                    let what = format!("{made} {takes} {asked}");
                    assert_eq!(board.unlock(), Ok(Value::Null), "{what}");
                    assert_eq!(board.later(), ("7", 1), "{what}");
                }
            }
        }
    }

    #[test]
    fn nobody_who_has_just_logged_in_is_covered() {
        // Who comes within the look before it, 300 ms here, is not seen yet.
        for logs_in in (100..12_000)
            .step_by(100)
            .filter(|t| !(500..=700).contains(t))
        {
            let mut board = Lightdm::locked(1000, 600).after(4000);
            board.other = Some(4000 + logs_in);
            assert_eq!(board.unlock(), Ok(Value::Null), "{logs_in}");
            board.pass(20_000);
            assert!(!board.seen.lock().unwrap().wrong, "{logs_in}");
        }
    }

    #[test]
    fn a_later_lock_stays() {
        for later in (100..3000).step_by(100) {
            let mut board = Lightdm::open();
            board.again = Some(later);
            assert_eq!(board.unlock(), Ok(Value::Null), "{later}");
            assert_eq!(board.later().0, "c", "{later}");
        }
    }

    #[test]
    fn an_open_session_loses_nothing() {
        let board = Lightdm::open();
        assert_eq!(board.unlock(), Ok(Value::Null));
        assert_eq!(board.seen.lock().unwrap().calls, ["loginctl activate 7"]);
    }

    #[test]
    fn a_login_that_is_being_made_is_not_ended() {
        // The password was right: the login screen goes, the login comes.
        let board = Lightdm::locked(1000, 600).after(5000);
        {
            let mut seen = board.seen.lock().unwrap();
            (seen.ended, seen.on) = (true, "");
        }
        assert_eq!(board.unlock(), Ok(Value::Null));
        assert_eq!(board.seen.lock().unwrap().calls, ["loginctl activate 7"]);
    }

    #[test]
    fn the_locker_of_xfce_is_told_first() {
        let mut board = Lightdm::open();
        board.xfce = true;
        assert_eq!(board.unlock(), Ok(Value::Null));
        let calls = &board.seen.lock().unwrap().calls;
        assert_eq!(calls, &["loginctl unlock-session 7", "loginctl activate 7"]);
    }

    #[test]
    fn a_server_left_behind_holds_nothing_up() {
        let mut board = Lightdm::locked(1000, 600).after(5000);
        board.left = true;
        assert_eq!(board.unlock(), Ok(Value::Null));
        assert_eq!(board.later(), ("7", 2));
        assert!(board.seen.lock().unwrap().ended);
    }

    #[test]
    fn what_did_not_open_is_said() {
        let away = "Name=u\nUser=1000\nActive=no\nClass=user";
        let board = Fake::default()
            .on("show-seat", &["7"])
            .on("show-session 7", &[away]);
        let locks = AtomicUsize::new(0);
        assert_eq!(unlock(&board, &locks).unwrap_err().code, "olmadi");
        assert_eq!(board.called("activate 7"), TRIES);
        assert_eq!(board.called("terminate") + board.called("pkill"), 0);
    }
}
