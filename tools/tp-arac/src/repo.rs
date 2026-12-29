//! The repository: where it is, its files, and git.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::Failure;

const SKIP_DIRS: [&str; 5] = ["node_modules", ".git", "dist", "target", "var"];

/// The repository around the current folder.
pub fn root() -> Result<PathBuf, Failure> {
    let here = std::env::current_dir()?;
    here.ancestors()
        .find(|dir| dir.join("pnpm-workspace.yaml").is_file())
        .map(Path::to_path_buf)
        .ok_or_else(|| {
            Failure::new("TahtaPilot deposunun içinde çalıştırın (pnpm-workspace.yaml bulunamadı)")
        })
}

/// Every file except build output, downloads and other checkouts (a worktree
/// inside the repository), as `a/b/c`.
pub fn files(root: &Path) -> io::Result<Vec<String>> {
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) -> io::Result<()> {
        let mut names = fs::read_dir(dir)?
            .map(|entry| entry.map(|e| e.file_name().to_string_lossy().into_owned()))
            .collect::<io::Result<Vec<_>>>()?;
        names.sort_unstable();
        for name in names {
            if SKIP_DIRS.contains(&name.as_str()) {
                continue;
            }
            let path = dir.join(&name);
            if fs::metadata(&path)?.is_dir() {
                if !path.join(".git").exists() {
                    walk(&path, &format!("{prefix}{name}/"), out)?;
                }
            } else {
                out.push(format!("{prefix}{name}"));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(root, "", &mut out)?;
    Ok(out)
}

pub fn read(root: &Path, file: &str) -> Result<String, Failure> {
    let bytes = fs::read(root.join(file)).map_err(|e| Failure::new(format!("{file}: {e}")))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// What git prints.
pub fn git(root: &Path, args: &[&str]) -> Result<String, Failure> {
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .output()?;
    if !out.status.success() {
        return Err(Failure::new(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Does this git command succeed?
pub fn git_works(root: &Path, args: &[&str]) -> Result<bool, Failure> {
    let status = Command::new("git")
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    Ok(status.success())
}

pub fn contains_c2pa(bytes: &[u8]) -> bool {
    bytes.windows(4).any(|w| w.eq_ignore_ascii_case(b"c2pa"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_checkouts_inside_the_repository_are_not_its_files() {
        let dir = tempfile::tempdir().unwrap();
        for file in [
            "board/a.rs",
            ".claude/settings.json",
            ".claude/worktrees/b/.git",
            ".claude/worktrees/b/board/a.rs",
            "node_modules/c.js",
        ] {
            let file = dir.path().join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "").unwrap();
        }
        assert_eq!(
            files(dir.path()).unwrap(),
            [".claude/settings.json", "board/a.rs"]
        );
    }
}
