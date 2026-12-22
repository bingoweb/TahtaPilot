//! When the tasks run and what the morning one does.

use std::{path::Path, time::Duration};

use jiff::{
    ToSpan as _, ZonedDateTime,
    civil::{Time, Weekday},
};
use serde::{Deserialize, Serialize};

/// A board switched on later than this is in a lesson already.
const LATE: i64 = 2 * 3600;
/// Programs the morning may open.
const PROGRAMS: usize = 10;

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
    /// The programs' ids as the board lists them, in the order they open.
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

/// Whether a program's id is one the board itself could have listed.
pub type IsProgram = fn(&str) -> bool;

impl Settings {
    /// The kept settings, or the ones of a board nobody has set up.
    pub fn read(home: &Path, program: IsProgram) -> Self {
        std::fs::read(home.join("settings.json"))
            .ok()
            .and_then(|raw| Self::parse(&raw, program).ok())
            .unwrap_or_default()
    }

    /// # Errors
    /// What is wrong, in words.
    pub fn parse(raw: &[u8], program: IsProgram) -> Result<Self, String> {
        let new: Self = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
        for at in [&new.clean.at, &new.prepare.at, &new.off.at] {
            time(at).ok_or_else(|| format!("not a time: {at:?}"))?;
        }
        if new.prepare.volume.is_some_and(|v| v > 100) {
            return Err("the volume is a percentage".to_owned());
        }
        let programs = &new.prepare.programs;
        let wrong = |id: &String| !program(id) || id.len() > 200;
        if programs.len() > PROGRAMS || programs.iter().any(wrong) {
            return Err("wrong programs".to_owned());
        }
        Ok(new)
    }

    /// What a dashboard sends. One from before the switching off says nothing
    /// of it; then it stays as it is in `old`.
    ///
    /// # Errors
    /// What is wrong, in words.
    pub fn given(raw: &[u8], old: &Self, program: IsProgram) -> Result<Self, String> {
        let mut new = Self::parse(raw, program)?;
        let said: serde_json::Value = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
        if said.get("off").is_none() {
            new.off = old.off.clone();
        }
        Ok(new)
    }

    /// Whether the cleaning of last night is still to be done. A night the
    /// board was off is made up for; a time that had passed already when it
    /// was set does not count.
    #[must_use]
    pub fn clean_due(&self, now: &ZonedDateTime) -> bool {
        self.clean_began(now)
            .is_some_and(|began| self.changed < began.timestamp().as_second())
    }

    /// As [`Self::clean_due`] where nothing else counts the nights: only a
    /// night of the chosen days, and only once.
    #[must_use]
    pub fn clean_pending(&self, now: &ZonedDateTime, last: i64) -> bool {
        self.clean_began(now).is_some_and(|began| {
            let second = began.timestamp().as_second();
            allowed(self.clean.days, &began) && self.changed < second && last < second
        })
    }

    /// The latest time the cleaning was to begin, when it is switched on.
    fn clean_began(&self, now: &ZonedDateTime) -> Option<ZonedDateTime> {
        let begins = begin(&self.clean.at, now)?;
        let begins = if begins <= *now {
            begins
        } else {
            begins.checked_sub(1.day()).ok()?
        };
        self.clean.on.then_some(begins)
    }

    /// Between its time and two hours later, once: how long it has until
    /// then. `last` is when it ran.
    #[must_use]
    pub fn prepare_due(&self, now: &ZonedDateTime, last: i64) -> Option<Duration> {
        let p = &self.prepare;
        self.left(p.on, p.days, &p.at, now, last)
    }

    /// The same for switching off: a board in use then is given two hours.
    #[must_use]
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
        if !on || !allowed(days, now) {
            return None;
        }
        let begins = begin(at, now)?.timestamp().as_second();
        let now = now.timestamp().as_second();
        let left = (begins + LATE).checked_sub(now)?;
        (begins <= now && self.changed < begins && last < begins)
            .then(|| u64::try_from(left).ok().map(Duration::from_secs))?
    }
}

fn allowed(days: Days, on: &ZonedDateTime) -> bool {
    let weekend = matches!(on.weekday(), Weekday::Saturday | Weekday::Sunday);
    days == Days::All || !weekend
}

/// This time on the day of `now`.
fn begin(at: &str, now: &ZonedDateTime) -> Option<ZonedDateTime> {
    let zone = now.time_zone().clone();
    let at = now.date().to_datetime(time(at)?);
    at.to_zoned_datetime(zone).ok()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn any(id: &str) -> bool {
        id.contains(".desktop")
    }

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
    fn a_cleaning_is_done_once_and_on_its_days() {
        let mut s = on();
        let morning = at("2026-12-21T09:00");
        assert!(s.clean_pending(&morning, 0));
        let done = at("2026-12-21T02:00").timestamp().as_second();
        assert!(!s.clean_pending(&morning, done));
        assert!(s.clean_pending(&at("2026-12-22T02:01"), done));
        s.clean.days = Days::Weekdays;
        // Sunday's night is none; Monday's is.
        assert!(!s.clean_pending(&at("2026-12-20T09:00"), 0));
        assert!(s.clean_pending(&morning, 0));
        s.clean.on = false;
        assert!(!s.clean_pending(&morning, 0));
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
        let old = Settings::parse(old.as_bytes(), any).unwrap();
        assert!(old.clean.on && !old.off.on);
        // A dashboard from before it does not turn it off.
        let mut sent = serde_json::to_value(&old).unwrap();
        let given = |sent: &serde_json::Value| {
            Settings::given(sent.to_string().as_bytes(), &s, any).unwrap()
        };
        assert!(!given(&sent).off.on);
        sent.as_object_mut().unwrap().remove("off");
        assert!(given(&sent).off.on && given(&sent).clean.on);
    }

    #[test]
    fn wrong_settings_are_refused() {
        let good = serde_json::to_string(&on()).unwrap();
        assert_eq!(Settings::parse(good.as_bytes(), any).unwrap(), on());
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
            assert!(Settings::parse(bad.as_bytes(), any).is_err(), "{bad}");
        }
        let programs = json!(vec!["a.desktop"; PROGRAMS + 1]).to_string();
        let many = good.replace("\"programs\":[]", &format!("\"programs\":{programs}"));
        assert!(Settings::parse(many.as_bytes(), any).is_err());
    }
}
