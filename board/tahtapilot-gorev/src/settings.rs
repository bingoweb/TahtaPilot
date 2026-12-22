//! The settings of the tasks as Pardus keeps them: their rules are shared
//! (`tp_plan`), the timers are systemd's.

use std::path::Path;

use tp_plan::tasks::{Days, Settings};

use crate::{Board, write};

/// The panel's program ids are desktop entries.
pub fn program(id: &str) -> bool {
    id.contains(".desktop")
}

pub fn read(home: &Path) -> Settings {
    Settings::read(home, program)
}

/// What a dashboard sends; see [`Settings::given`].
pub fn given(raw: &[u8], home: &Path) -> Result<Settings, String> {
    Settings::given(raw, &read(home), program)
}

/// Writes the settings down and gives systemd the new times; on a failure
/// the old settings stay, so that nobody reads of a time that never comes.
pub fn apply(new: &Settings, board: &impl Board, home: &Path, units: &Path) -> Result<(), String> {
    let old = read(home);
    // First: a timer that is started again may run its task at once.
    write(&home.join("settings.json"), new)?;
    let done = schedule(new, board, units);
    if done.is_err() {
        write(&home.join("settings.json"), &old)?;
    }
    done
}

fn schedule(new: &Settings, board: &impl Board, units: &Path) -> Result<(), String> {
    let (c, p, o) = (&new.clean, &new.prepare, &new.off);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Fake;

    #[test]
    fn systemd_learns_the_times() {
        let dir = tempfile::tempdir().unwrap();
        let (home, units) = (dir.path().join("home"), dir.path().join("units"));
        let mut s = Settings::default();
        s.clean.on = true;
        s.prepare.on = true;
        s.clean.on = false;
        let board = Fake::default();
        apply(&s, &board, &home, &units).unwrap();
        assert_eq!(read(&home), s);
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
        let mut all = s.clone();
        all.clean.on = true;
        assert!(apply(&all, &broken, &home, &units).is_err());
        assert_eq!(read(&home), s);
    }
}
