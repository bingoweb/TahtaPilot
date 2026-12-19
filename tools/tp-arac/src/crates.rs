//! tp-protocol, tp-signing and tp-update are built by two workspaces (board/
//! and server/, ADR 0023), so they cannot inherit from board/Cargo.toml. This
//! step keeps their package values and dependency versions equal to the board
//! workspace's, so a version bump there cannot leave a second copy behind.

use std::{path::Path, sync::LazyLock};

use regex::Regex;

use crate::{Done, Failure, repo};

/// `name = value` lines of one `[section]`, values as written.
fn section(text: &str, name: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        let line = line.trim_end();
        if let Some(head) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            inside = head == name;
        } else if inside
            && let Some((key, value)) = line.split_once('=')
            && let key = key.trim_end()
            && !key.is_empty()
            && key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            out.push((key.to_owned(), value.trim().to_owned()));
        }
    }
    out
}

fn value<'a>(section: &'a [(String, String)], key: &str) -> Option<&'a str> {
    section
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

/// The version of a dependency value: `"1.2"` or `{ version = "1.2", ... }`.
fn version(raw: &str) -> Option<String> {
    static VERSION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"^"([^"]+)"$|version\s*=\s*"([^"]+)""#).expect("a fixed pattern")
    });
    let found = VERSION.captures(raw)?;
    found.get(1).or(found.get(2)).map(|m| m.as_str().to_owned())
}

fn compare(name: &str, manifest: &str, board: &str, problems: &mut Vec<String>) {
    let shown = |v: Option<&str>| v.unwrap_or("yok").to_owned();
    let package = section(board, "workspace.package");
    let own = section(manifest, "package");
    for key in ["version", "edition", "rust-version", "license"] {
        let (have, want) = (value(&own, key), value(&package, key));
        if have != want {
            problems.push(format!(
                "{name}: {key} {} != workspace {}",
                shown(have),
                shown(want)
            ));
        }
    }
    let shared = section(board, "workspace.dependencies");
    for (dependency, raw) in section(manifest, "dependencies") {
        // Absent from the workspace: only this crate uses it, one version.
        let Some(want) = value(&shared, &dependency).filter(|_| !raw.contains("path =")) else {
            continue;
        };
        let (have, want) = (version(&raw), version(want));
        if have != want {
            let (have, want) = (shown(have.as_deref()), shown(want.as_deref()));
            problems.push(format!("{name}: {dependency} {have} != workspace {want}"));
        }
    }
}

pub fn run(root: &Path) -> Done {
    let board = repo::read(root, "board/Cargo.toml")?;
    let mut problems = Vec::new();
    for name in ["tp-protocol", "tp-signing", "tp-update"] {
        compare(
            name,
            &repo::read(root, &format!("board/crates/{name}/Cargo.toml"))?,
            &board,
            &mut problems,
        );
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(Failure::new(problems.join("\n")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOARD: &str = "[workspace.package]\nversion = \"0.0.0\"\nedition = \"2024\"\nrust-version = \"1.100\"\nlicense = \"X\"\n\
        [workspace.dependencies]\nserde = { version = \"1.2\", features = [\"a\"] }\nurl = \"2.5\"\n";

    fn found(dependencies: &str, edition: &str) -> Vec<String> {
        let manifest = format!(
            "[package]\r\nversion = \"0.0.0\"\r\nedition = \"{edition}\"\r\nrust-version = \"1.100\"\r\nlicense = \"X\"\r\n\
             [dependencies]\r\n{dependencies}\r\n"
        );
        let mut problems = Vec::new();
        compare("a", &manifest, BOARD, &mut problems);
        problems
    }

    #[test]
    fn equal_versions_pass_in_either_spelling() {
        assert_eq!(
            found(
                "serde = \"1.2\"\r\nurl = { version = \"2.5\" }\r\nown = \"9\"",
                "2024"
            ),
            [""; 0]
        );
        assert_eq!(found("url = { path = \"../url\" }", "2024"), [""; 0]);
    }

    #[test]
    fn a_second_version_is_named() {
        assert_eq!(
            found("serde = { version = \"1.1\" }", "2024"),
            ["a: serde 1.1 != workspace 1.2"]
        );
        assert_eq!(
            found("", "2021"),
            ["a: edition \"2021\" != workspace \"2024\""]
        );
    }
}
