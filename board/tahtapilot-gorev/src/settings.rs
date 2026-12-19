//! When the tasks run and what the morning one does.

use std::{path::Path, time::Duration};

use jiff::{
    ZonedDateTime,
    civil::{Time, Weekday},
};
use serde::{Deserialize, Serialize};

use crate::{Board, write};

/// A board switched on later than this is in a lesson already.
const LATE: i64 = 2 * 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Days {
    All,
    Weekdays,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clean {
    pub on: bool,
    pub at: String,
    pub days: Days,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prepare {
    pub on: bool,
    pub at: String,
    pub days: Days,
    /// Percent; nothing leaves it as it is.
    pub volume: Option<u8>,
    /// Ids of desktop entries, in the order they open.
    pub programs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub clean: Clean,
    pub prepare: Prepare,
    /// Switching the board off; settings from before it say nothing of it.
    #[serde(default = "never_off")]
    pub off: Clean,
    /// Unix seconds; a time that had passed by then is not made up for.
    #[serde(default)]
    pub changed: i64,
}

fn never_off() -> Clean {
    Clean {
        on: false,
        at: "18:00".to_owned(),
        days: Days::All,
    }
}

impl Default for Settings {
    /// Nothing happens on a board until its owner asks for it.
    fn default() -> Self {
        Self {
            clean: Clean {
                on: false,
                at: "02:00".to_owned(),
                days: Days::All,
            },
            prepare: Prepare {
                on: false,
                at: "08:15".to_owned(),
                days: Days::Weekdays,
                volume: None,
                programs: Vec::new(),
            },
            off: never_off(),
            changed: 0,
        }
    }
}

/// `HH:MM`.
fn time(at: &str) -> Option<Time> {
    let (hour, minute) = at.split_once(':')?;
    let digits = |s: &str| s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(hour) || !digits(minute) {
        return None;
    }
    Time::new(hour.parse().ok()?, minute.parse().ok()?, 0, 0).ok()
}

impl Settings {
    pub fn read(home: &Path) -> Self {
        std::fs::read(home.join("settings.json"))
            .ok()
            .and_then(|raw| Self::parse(&raw).ok())
            .unwrap_or_default()
    }

    pub fn parse(raw: &[u8]) -> Result<Self, String> {
        let new: Self = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
        for at in [&new.clean.at, &new.prepare.at, &new.off.at] {
            time(at).ok_or_else(|| format!("not a time: {at:?}"))?;
        }
        if new.prepare.volume.is_some_and(|v| v > 100) {
            return Err("the volume is a percentage".to_owned());
        }
        let programs = &new.prepare.programs;
        let wrong = |id: &String| !id.contains(".desktop") || id.len() > 200;
        if programs.len() > 10 || programs.iter().any(wrong) {
            return Err("wrong programs".to_owned());
        }
        Ok(new)
    }

    /// What a dashboard sends. One from before the switching off says nothing
    /// of it; then it stays as it is.
    pub fn given(raw: &[u8], home: &Path) -> Result<Self, String> {
        let mut new = Self::parse(raw)?;
        let said: serde_json::Value = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
        if said.get("off").is_none() {
            new.off = Self::read(home).off;
        }
        Ok(new)
    }

    /// Writes the settings down and gives systemd the new times; on a failure
    /// the old settings stay, so that nobody reads of a time that never comes.
    pub fn apply(&self, board: &impl Board, home: &Path, units: &Path) -> Result<(), String> {
        let old = Self::read(home);
        // First: a timer that is started again may run its task at once.
        write(&home.join("settings.json"), self)?;
        let done = self.schedule(board, units);
        if done.is_err() {
            write(&home.join("settings.json"), &old)?;
        }
        done
    }

    fn schedule(&self, board: &impl Board, units: &Path) -> Result<(), String> {
        let (c, p, o) = (&self.clean, &self.prepare, &self.off);
        let timers = [
            ("temizlik", c.on, c.days, &c.at, ""),
            // The empty line before takes this one of the package away too.
            ("hazirlik", p.on, p.days, &p.at, "OnBootSec=1min\n"),
            ("kapanma", o.on, o.days, &o.at, ""),
        ];
        for (name, _, days, at, boot) in timers {
            let days = match days {
                Days::All => "",
                Days::Weekdays => "Mon..Fri ",
            };
            let path = units.join(format!("tahtapilot-{name}.timer.d/zaman.conf"));
            let text = format!("[Timer]\nOnCalendar=\nOnCalendar={days}*-*-* {at}:00\n{boot}");
            tp_signing::write_file_atomic(&path, text.as_bytes(), 0o644)
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
        board.run("systemctl", &["daemon-reload"])?;
        for (name, on, ..) in timers {
            let timer = format!("tahtapilot-{name}.timer");
            if on {
                board.run("systemctl", &["enable", &timer])?;
                board.run("systemctl", &["restart", &timer])?;
            } else {
                board.run("systemctl", &["disable", "--now", &timer])?;
            }
        }
        Ok(())
    }

    /// systemd makes up for a night the board was off. It also does so right
    /// after a new time was set that has passed already; that one does not
    /// count.
    pub fn clean_due(&self, now: &ZonedDateTime) -> bool {
        let begins = begin(&self.clean.at, now).map(|begin| {
            if begin <= *now {
                begin.timestamp().as_second()
            } else {
                begin.timestamp().as_second() - 24 * 3600
            }
        });
        self.clean.on && begins.is_some_and(|begins| self.changed < begins)
    }

    /// Between its time and two hours later, once: how long it has until
    /// then. `last` is when it ran.
    pub fn prepare_due(&self, now: &ZonedDateTime, last: i64) -> Option<Duration> {
        let p = &self.prepare;
        self.left(p.on, p.days, &p.at, now, last)
    }

    /// The same for switching off: a board in use then is given two hours.
    pub fn off_due(&self, now: &ZonedDateTime, last: i64) -> Option<Duration> {
        let o = &self.off;
        self.left(o.on, o.days, &o.at, now, last)
    }

    fn left(
        &self,
        on: bool,
        days: Days,
        at: &str,
        now: &ZonedDateTime,
        last: i64,
    ) -> Option<Duration> {
        let weekend = matches!(now.weekday(), Weekday::Saturday | Weekday::Sunday);
        if !on || (days == Days::Weekdays && weekend) {
            return None;
        }
        let begins = begin(at, now)?.timestamp().as_second();
        let now = now.timestamp().as_second();
        let left = (begins + LATE).checked_sub(now)?;
        (begins <= now && self.changed < begins && last < begins)
            .then(|| u64::try_from(left).ok().map(Duration::from_secs))?
    }
}

/// This time on the day of `now`.
fn begin(at: &str, now: &ZonedDateTime) -> Option<ZonedDateTime> {
    let zone = now.time_zone().clone();
    let at = now.date().to_datetime(time(at)?);
    at.to_zoned_datetime(zone).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Fake;

    fn at(text: &str) -> ZonedDateTime {
        format!("{text}:00+03:00[+03:00]").parse().unwrap()
    }

    fn on() -> Settings {
        let mut s = Settings::default();
        s.clean.on = true;
        s.prepare.on = true;
        s
    }

    #[test]
    fn the_morning_comes_once_and_only_in_time() {
        let mut s = on();
        // A Monday.
        let time = at("2026-12-21T08:16");
        let second = time.timestamp().as_second();
        assert_eq!(s.prepare_due(&time, 0), Some(Duration::from_mins(119)));
        assert!(s.prepare_due(&time, 0).is_some());
        assert_eq!(s.prepare_due(&time, second - 10), None);
        assert!(s.prepare_due(&time, second - 86_400).is_some());
        assert_eq!(s.prepare_due(&at("2026-12-21T08:14"), 0), None);
        // Switched on at 08:47, and in the afternoon.
        assert!(s.prepare_due(&at("2026-12-21T08:47"), 0).is_some());
        assert_eq!(s.prepare_due(&at("2026-12-21T13:00"), 0), None);
        let sunday = at("2026-12-20T08:20");
        assert_eq!(s.prepare_due(&sunday, 0), None);
        s.prepare.days = Days::All;
        assert!(s.prepare_due(&sunday, 0).is_some());
        // Set at 08:20 for 08:15: from tomorrow on.
        s.changed = sunday.timestamp().as_second();
        assert_eq!(s.prepare_due(&sunday, 0), None);
        assert!(!s.clean_due(&sunday));
        assert!(s.prepare_due(&time, 0).is_some() && s.clean_due(&time));
        // A night the board was off is made up for, also after midnight.
        s.changed = at("2026-12-19T12:00").timestamp().as_second();
        assert!(s.clean_due(&at("2026-12-21T01:00")));
        assert!(!s.clean_due(&at("2026-12-20T01:00")));
        s.prepare.on = false;
        assert_eq!(s.prepare_due(&time, 0), None);
    }

    #[test]
    fn switching_off_has_a_time_of_its_own() {
        let mut s = Settings::default();
        assert_eq!(s.off_due(&at("2026-12-21T18:01"), 0), None);
        s.off.on = true;
        assert!(s.off_due(&at("2026-12-21T18:01"), 0).is_some());
        assert_eq!(s.off_due(&at("2026-12-21T17:59"), 0), None);
        assert_eq!(s.off_due(&at("2026-12-21T20:01"), 0), None);
        // Settings written before the board knew of it.
        let old = r#"{"clean":{"on":true,"at":"02:00","days":"all"},"prepare":{"on":false,
            "at":"08:15","days":"all","volume":null,"programs":[]},"changed":5}"#;
        let old = Settings::parse(old.as_bytes()).unwrap();
        assert!(old.clean.on && !old.off.on);
        // A dashboard from before it does not turn it off.
        let home = tempfile::tempdir().unwrap();
        crate::write(&home.path().join("settings.json"), &s).unwrap();
        let mut sent = serde_json::to_value(&old).unwrap();
        let given = |sent: &serde_json::Value| {
            Settings::given(sent.to_string().as_bytes(), home.path()).unwrap()
        };
        assert!(!given(&sent).off.on);
        sent.as_object_mut().unwrap().remove("off");
        assert!(given(&sent).off.on && given(&sent).clean.on);
    }

    #[test]
    fn wrong_settings_are_refused() {
        let good = serde_json::to_string(&on()).unwrap();
        assert_eq!(Settings::parse(good.as_bytes()).unwrap(), on());
        for (from, to) in [
            ("02:00", "24:00"),
            ("02:00", "2:00"),
            ("02:00", "+2:00"),
            ("02:00", "02:00 x"),
            ("\"volume\":null", "\"volume\":101"),
            ("\"programs\":[]", "\"programs\":[\"x\"]"),
            ("weekdays", "sundays"),
        ] {
            let bad = good.replace(from, to);
            assert_ne!(bad, good);
            assert!(Settings::parse(bad.as_bytes()).is_err(), "{bad}");
        }
    }

    #[test]
    fn systemd_learns_the_times() {
        let dir = tempfile::tempdir().unwrap();
        let (home, units) = (dir.path().join("home"), dir.path().join("units"));
        let mut s = on();
        s.clean.on = false;
        let board = Fake::default();
        s.apply(&board, &home, &units).unwrap();
        assert_eq!(Settings::read(&home), s);
        let timer = |name: &str| {
            std::fs::read_to_string(units.join(format!("tahtapilot-{name}.timer.d/zaman.conf")))
                .unwrap()
        };
        assert_eq!(
            timer("hazirlik"),
            "[Timer]\nOnCalendar=\nOnCalendar=Mon..Fri *-*-* 08:15:00\nOnBootSec=1min\n"
        );
        assert_eq!(
            timer("temizlik"),
            "[Timer]\nOnCalendar=\nOnCalendar=*-*-* 02:00:00\n"
        );
        assert_eq!(
            *board.calls.borrow(),
            [
                "systemctl daemon-reload",
                "systemctl disable --now tahtapilot-temizlik.timer",
                "systemctl enable tahtapilot-hazirlik.timer",
                "systemctl restart tahtapilot-hazirlik.timer",
                "systemctl disable --now tahtapilot-kapanma.timer",
            ]
        );
        // Nothing is told to be set that is not.
        let broken = Fake::default().on("enable", &["!no"]);
        assert!(on().apply(&broken, &home, &units).is_err());
        assert_eq!(Settings::read(&home), s);
    }
}
