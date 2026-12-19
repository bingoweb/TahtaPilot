//! Build-time trust anchor preparation. No network or user-entered key fallback.

use std::{fs, path::Path};

use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};

use crate::{Done, Failure, repo};

const SLOT: &str = "TP_SERVER_PUBKEY=";

/// The packaged public key, and whether it is a development one.
fn packaged(root: &Path) -> Result<(String, bool), Failure> {
    let content = repo::read(root, "packaging/server-pubkey.txt")?;
    let lines: Vec<&str> = content
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    match lines[..] {
        // The decoder refuses padding and loose last bits: one spelling per key.
        [key]
            if BASE64_URL_SAFE_NO_PAD
                .decode(key)
                .is_ok_and(|raw| raw.len() == 32) =>
        {
            Ok((key.to_owned(), content.contains("GELİŞTİRME")))
        }
        _ => Err(Failure::new(
            "packaging/server-pubkey.txt must contain exactly one canonical base64url 32-byte public key",
        )),
    }
}

fn environment(root: &Path) -> Result<String, Failure> {
    let (key, development) = packaged(root)?;
    let template = repo::read(root, "packaging/debian/board.env.example")?.replace("\r\n", "\n");
    if template
        .split('\n')
        .filter(|line| line.starts_with(SLOT))
        .count()
        != 1
    {
        return Err(Failure::new(
            "board.env.example must have exactly one TP_SERVER_PUBKEY slot",
        ));
    }
    let filled: Vec<String> = template
        .split('\n')
        .map(|line| {
            if line.starts_with(SLOT) {
                format!("{SLOT}{key}")
            } else {
                line.to_owned()
            }
        })
        .collect();
    let warning = if development {
        "# GELİŞTİRME: Bu açık anahtar üretim sunucusuna ait değildir.\n"
    } else {
        ""
    };
    Ok(format!("{warning}{}", filled.join("\n")))
}

pub fn check(root: &Path) -> Done {
    let (_, development) = packaged(root)?;
    println!(
        "Packaged server key validated{}.",
        if development { " (GELİŞTİRME)" } else { "" }
    );
    Ok(())
}

/// Writes the package's board.env.
pub fn prepare(root: &Path, output: &Path) -> Done {
    let content = environment(root)?;
    if let Some(folder) = output.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(output, content)?;
    #[cfg(unix)]
    fs::set_permissions(output, std::os::unix::fs::PermissionsExt::from_mode(0o644))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

    fn fixture(key_file: &str, template: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("packaging/debian")).unwrap();
        fs::write(dir.path().join("packaging/server-pubkey.txt"), key_file).unwrap();
        fs::write(
            dir.path().join("packaging/debian/board.env.example"),
            template,
        )
        .unwrap();
        dir
    }

    #[test]
    fn embeds_exactly_the_packaged_key_and_its_development_warning() {
        let dir = fixture(
            &format!("# GELİŞTİRME anahtarı\n{KEY}\n"),
            "TP_BOARD_NAME=Board\r\nTP_SERVER_PUBKEY=\r\n",
        );
        let output = dir.path().join("generated/board.env");
        assert!(prepare(dir.path(), &output).is_ok());
        let warning = "# GELİŞTİRME: Bu açık anahtar üretim sunucusuna ait değildir.";
        assert_eq!(
            fs::read_to_string(output).unwrap(),
            format!("{warning}\nTP_BOARD_NAME=Board\nTP_SERVER_PUBKEY={KEY}\n")
        );
    }

    #[test]
    fn a_wrong_key_file_stops_before_anything_is_written() {
        let short = BASE64_URL_SAFE_NO_PAD.encode([0; 31]);
        let loose_bits = format!("{}B", &KEY[1..]);
        let (padded, twice) = (format!("{KEY}="), format!("{KEY}\n{KEY}\n"));
        for key_file in [
            "",
            "# comment only\n",
            "bad-key",
            &padded,
            &loose_bits,
            &twice,
            &short,
        ] {
            let dir = fixture(key_file, "TP_SERVER_PUBKEY=\n");
            let output = dir.path().join("generated/board.env");
            assert!(
                prepare(dir.path(), &output).is_err_and(|f| f.text.contains("server-pubkey")),
                "{key_file}"
            );
            assert!(!output.exists());
        }
    }

    #[test]
    fn a_missing_key_file_and_a_second_slot_are_refused() {
        let dir = fixture(KEY, "TP_SERVER_PUBKEY=\nTP_SERVER_PUBKEY=\n");
        assert!(environment(dir.path()).is_err_and(|f| f.text.contains("TP_SERVER_PUBKEY")));
        fs::remove_file(dir.path().join("packaging/server-pubkey.txt")).unwrap();
        assert!(environment(dir.path()).is_err_and(|f| f.text.contains("server-pubkey")));
    }
}
