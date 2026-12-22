//! A change that takes itself back unless it is kept: the way back is a
//! script in the service's folder and a task of the system that runs it when
//! the time is up, or at the next start. It needs neither this service nor
//! the connection. Who keeps and who takes back agree through one lock:
//! whoever comes first decides.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use super::{Failure, shell};

const WITHIN: Duration = Duration::from_secs(90);
/// Counts the changes, so that the timer of an old one leaves a new one be.
static CHANGES: Mutex<BTreeMap<String, u64>> = Mutex::new(BTreeMap::new());

fn file(dir: &Path, name: &str) -> PathBuf {
    dir.join("geri").join(format!("{name}.ps1"))
}

fn task(name: &str) -> String {
    format!("TahtaPilotGeriAl-{name}")
}

/// Whether a way back lies there, without asking whether it will be taken.
pub fn left_over(dir: &Path, name: &str) -> bool {
    file(dir, name).exists()
}

/// Whether a way back lies there that nobody will take: its task is gone (the
/// service stopped halfway). Not knowing is no.
pub async fn stale(dir: &Path, name: &str) -> bool {
    if !left_over(dir, name) {
        return false;
    }
    let ask = format!(
        "[bool](Get-ScheduledTask -TaskName '{}' -ErrorAction SilentlyContinue)",
        task(name)
    );
    matches!(shell::run(&ask, WITHIN).await.as_deref(), Ok("False"))
}

/// Whether a change still waits for its answer. A way back that nobody else
/// will take is taken at once.
pub async fn waiting(dir: &Path, name: &str) -> bool {
    if stale(dir, name).await {
        if let Err(e) = back(dir, name).await {
            tracing::warn!(err = e.detail, "a left change not taken back");
        }
        return false;
    }
    left_over(dir, name)
}

/// The way back, then the task that takes it. Nothing is to be changed when
/// this fails. The service takes it too when the time is up, by a clock that
/// nobody sets.
pub async fn lay(dir: &Path, name: &'static str, undo: &str, seconds: u32) -> Result<(), Failure> {
    let file = file(dir, name);
    let failed = |e: std::io::Error| Failure::new("program", e.to_string());
    std::fs::create_dir_all(dir.join("geri")).map_err(failed)?;
    std::fs::write(&file, script(&file, name, undo)).map_err(failed)?;
    if let Err(e) = shell::run(&register(&file, name, seconds), WITHIN).await {
        let _ = std::fs::remove_file(&file);
        return Err(e);
    }
    let change = next_change(name);
    let dir = dir.to_owned();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(u64::from(seconds) + 5)).await;
        if newest(name, change)
            && left_over(&dir, name)
            && let Err(e) = back(&dir, name).await
        {
            tracing::warn!(err = e.detail, "not taken back by the service");
        }
    });
    Ok(())
}

fn next_change(name: &str) -> u64 {
    let mut changes = CHANGES.lock().unwrap_or_else(PoisonError::into_inner);
    let count = changes.entry(name.to_owned()).or_default();
    *count += 1;
    *count
}

/// Whether no other change of this trial was laid since.
fn newest(name: &str, change: u64) -> bool {
    let changes = CHANGES.lock().unwrap_or_else(PoisonError::into_inner);
    changes.get(name) == Some(&change)
}

/// At the service's start: what it left waiting has lost its timer, and
/// nobody will say yes to it any more.
pub fn on_start(dir: &Path, name: &'static str) {
    if left_over(dir, name) {
        let dir = dir.to_owned();
        tokio::spawn(async move {
            if let Err(e) = back(&dir, name).await {
                tracing::warn!(err = e.detail, "a left change not taken back");
            }
        });
    }
}

/// Takes it back now.
pub async fn back(dir: &Path, name: &str) -> Result<(), Failure> {
    let file = file(dir, name);
    let text =
        std::fs::read_to_string(&file).map_err(|e| Failure::new("program", e.to_string()))?;
    shell::run(text.trim_start_matches('\u{feff}'), WITHIN)
        .await
        .map(drop)
}

/// The change stays: nothing is left that would take it back. `geri-dondu`
/// when it was taken back first.
pub async fn keep(dir: &Path, name: &str) -> Result<(), Failure> {
    let script = keep_script(&file(dir, name), name);
    match shell::run(&script, WITHIN).await {
        Ok(_) => Ok(()),
        Err(e) if e.detail.contains("TP:geri-dondu") => Err(Failure::new("geri-dondu", "")),
        Err(e) => Err(e),
    }
}

/// What both do first and last: hold the lock of this change, a file in the
/// service's folder that nobody else can take away. `$lock` stays empty when
/// it could not be had within a minute.
fn locked(file: &Path, what: &str) -> String {
    let lock = shell::quote(&format!("{}.lock", file.to_string_lossy()));
    format!(
        "$lock = $null\n\
         for ($i = 0; $i -lt 600 -and -not $lock; $i++) {{\n\
         try {{ $lock = [System.IO.File]::Open({lock}, 'OpenOrCreate', 'ReadWrite', 'None') }} catch {{ Start-Sleep -Milliseconds 100 }}\n\
         }}\n\
         try {{\n{what}\n}} finally {{ if ($lock) {{ $lock.Close() }} }}\n"
    )
}

/// The script of the way back: with the mark that makes Windows PowerShell
/// read it as UTF-8. It does nothing when the change was kept meanwhile, and
/// removes itself and its task at the end. A step that fails does not stop the
/// others.
fn script(file: &Path, name: &str, undo: &str) -> String {
    let quoted = shell::quote(&file.to_string_lossy());
    let task = task(name);
    let what = format!(
        "if (Test-Path -LiteralPath {quoted}) {{\n{undo}\n\
         Unregister-ScheduledTask -TaskName '{task}' -Confirm:$false -ErrorAction SilentlyContinue\n\
         Remove-Item -LiteralPath {quoted} -Force\n}}"
    );
    // Also without the lock: going back matters more.
    format!(
        "\u{feff}$ErrorActionPreference = 'Continue'\n{}",
        locked(file, &what)
    )
}

fn keep_script(file: &Path, name: &str) -> String {
    let quoted = shell::quote(&file.to_string_lossy());
    let task = task(name);
    let what = format!(
        "if (-not $lock) {{ throw 'kilit alinamadi' }}\n\
         if (-not (Test-Path -LiteralPath {quoted})) {{ throw 'TP:geri-dondu' }}\n\
         Unregister-ScheduledTask -TaskName '{task}' -Confirm:$false -ErrorAction SilentlyContinue\n\
         Remove-Item -LiteralPath {quoted} -Force"
    );
    locked(file, &what)
}

fn register(file: &Path, name: &str, seconds: u32) -> String {
    let argument = format!(
        "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File \"{}\"",
        file.display()
    );
    format!(
        "$action = New-ScheduledTaskAction -Execute \"$env:SystemRoot\\System32\\WindowsPowerShell\\v1.0\\powershell.exe\" -Argument {}\n\
         $when = @((New-ScheduledTaskTrigger -Once -At (Get-Date).AddSeconds({seconds})), (New-ScheduledTaskTrigger -AtStartup))\n\
         $how = New-ScheduledTaskSettingsSet -StartWhenAvailable -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 5)\n\
         $who = New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount -RunLevel Highest\n\
         [void](Register-ScheduledTask -TaskName '{}' -Action $action -Trigger $when -Settings $how -Principal $who -Force)\n",
        shell::quote(&argument),
        task(name),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The system's task commands, replaced: nothing is registered or taken.
    const WORLD: &str =
        "$did = @()\nfunction Unregister-ScheduledTask { $script:did += 'untask' }\n";

    async fn run(script: &str) -> Result<String, Failure> {
        let script = script.trim_start_matches('\u{feff}');
        let all = format!("{WORLD}{script}\n$did -join ' '");
        shell::run(&all, WITHIN).await
    }

    #[tokio::test]
    async fn kept_or_taken_back_whoever_comes_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = file(dir.path(), "sinama");
        std::fs::create_dir_all(dir.path().join("geri")).unwrap();
        let back = script(&path, "sinama", "$did += 'undo'");
        let keep = keep_script(&path, "sinama");
        let lay = || std::fs::write(&path, &back).unwrap();

        lay();
        assert_eq!(run(&back).await.unwrap(), "undo untask");
        assert!(!path.exists());
        // Taken back: keeping says so, a second run does nothing.
        let late = run(&keep).await.unwrap_err();
        assert!(late.detail.contains("TP:geri-dondu"), "{}", late.detail);
        assert_eq!(run(&back).await.unwrap(), "");

        lay();
        assert_eq!(run(&keep).await.unwrap(), "untask");
        assert!(!path.exists());
        assert_eq!(run(&back).await.unwrap(), "");
    }

    #[test]
    fn the_timer_of_an_older_change_leaves_a_newer_one_be() {
        let first = next_change("bir");
        assert!(newest("bir", first));
        let other = next_change("iki");
        assert!(newest("bir", first) && newest("iki", other));
        let second = next_change("bir");
        assert!(!newest("bir", first) && newest("bir", second));
    }

    #[tokio::test]
    async fn the_task_is_powershell_and_nothing_waits_at_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = file(dir.path(), "sinama");
        let text = register(&path, "sinama", 90);
        let parse = "[void][scriptblock]::Create($env:TP_SCRIPT)";
        shell::run_with(parse, &[("TP_SCRIPT", text.as_str())], WITHIN)
            .await
            .unwrap();
        assert!(!waiting(dir.path(), "sinama").await);
        // A way back left without its task is taken at once.
        std::fs::create_dir_all(dir.path().join("geri")).unwrap();
        let left = file(dir.path(), "sinama-kalan");
        std::fs::write(&left, script(&left, "sinama-kalan", "")).unwrap();
        assert!(!waiting(dir.path(), "sinama-kalan").await);
        assert!(!left.exists());
    }
}
