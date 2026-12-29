//! Why a connection ended, for later: the window shows one plain sentence,
//! this file keeps what `ssh`, the tunnel and the decoder really said.

use std::{
    fs::{self, File},
    io::Write as _,
    path::PathBuf,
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
    let now = chrono::Utc::now().format("%F %T UTC");
    let text = text.trim().replace('\n', "\n  ");
    if let Ok(mut file) = file {
        let _ = writeln!(file, "{now} {text}");
    }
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
}
