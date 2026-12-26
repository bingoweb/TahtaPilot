//! Why a connection ended, for later: the window shows one plain sentence,
//! this file keeps what `ssh`, the tunnel and the decoder really said.

use std::{
    fs::{self, File},
    io::Write as _,
    path::PathBuf,
    time::SystemTime,
};

const LIMIT: u64 = 256 * 1024;

/// `%LOCALAPPDATA%\TahtaPilot\tahta-ekran.log`, elsewhere the temporary folder.
pub fn path() -> PathBuf {
    // What the tests provoke must not push out what really happened.
    if cfg!(test) {
        return std::env::temp_dir()
            .join("tahta-ekran-test-log")
            .join("tahta-ekran.log");
    }
    std::env::var_os("LOCALAPPDATA")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join("TahtaPilot")
        .join("tahta-ekran.log")
}

/// Adds a line; a full file starts again. A log that cannot be written must
/// not stop the program.
pub fn write(text: &str) {
    let path = path();
    let _ = path.parent().map(fs::create_dir_all);
    let full = fs::metadata(&path).is_ok_and(|m| m.len() > LIMIT);
    let file = if full {
        File::create(&path)
    } else {
        File::options().create(true).append(true).open(&path)
    };
    let seconds = SystemTime::UNIX_EPOCH
        .elapsed()
        .map_or(0, |since| since.as_secs());
    let text = text.trim().replace('\n', "\n  ");
    if let Ok(mut file) = file {
        let _ = writeln!(file, "{} {text}", utc(seconds));
    }
}

/// `2026-12-18 05:34:42 UTC`, by the usual count of days from 1 March.
fn utc(seconds: u64) -> String {
    let (days, time) = (seconds / 86_400 + 719_468, seconds % 86_400);
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let date = day - (153 * month + 2) / 5 + 1;
    let (month, next) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    format!(
        "{}-{month:02}-{date:02} {:02}:{:02}:{:02} UTC",
        era * 400 + year + next,
        time / 3600,
        time / 60 % 60,
        time % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tests_write_elsewhere() {
        let own = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        let own = own.unwrap_or_else(std::env::temp_dir).join("TahtaPilot");
        assert!(!path().starts_with(own), "{}", path().display());
    }

    #[test]
    fn dates_are_readable() {
        assert_eq!(utc(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(utc(951_782_400), "2000-02-29 00:00:00 UTC");
        assert_eq!(utc(1_798_675_199), "2026-12-30 23:59:59 UTC");
        assert_eq!(utc(1_798_761_600), "2027-01-01 00:00:00 UTC");
    }
}
