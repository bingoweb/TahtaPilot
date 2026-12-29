//! The lab's `root` command on a Windows board (owner decision 2026-12-17: any
//! command, no allowlist; ADR 0041). The service already runs as `LocalSystem`,
//! so there is no helper process to ask: the command runs here, in
//! PowerShell, and the answer has the shape `tahtapilot-root` gives on Pardus.
//! Every command is written to the log before it runs, whole, and its end
//! after it.

use std::os::windows::process::CommandExt as _;
use std::path::{Component, Path, PathBuf, Prefix};
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::AsyncReadExt as _;
use tokio::process::Command;

/// Longest command text and request, as on Pardus.
const MAX_CMD: usize = 4096;
const MAX_REQUEST: usize = 8 << 10;
/// Each output is cut here, and the whole answer is cut again until it fits
/// the lab's 64 KiB result with room to spare (`tahtapilot-root` `MAX_ANSWER`).
const MAX_OUTPUT: usize = 20 << 10;
const MAX_ANSWER: usize = 40 << 10;
/// `CREATE_NO_WINDOW`: nothing flashes on the classroom screen.
pub const NO_WINDOW: u32 = 0x0800_0000;
/// After the command ends, how long a background child may keep a pipe open.
const DRAIN: Duration = Duration::from_secs(2);
/// UTF-8 in and out, no progress bars in the output.
const PREAMBLE: &str = "$ErrorActionPreference='Continue';$ProgressPreference='SilentlyContinue';\
    [Console]::OutputEncoding=[System.Text.Encoding]::UTF8;$OutputEncoding=[System.Text.Encoding]::UTF8;";

/// A path on a drive of this computer, written as the system writes it: never a
/// network share, never a device such as a pipe (the service would reach out as
/// itself to them).
pub fn on_a_drive(path: &Path) -> bool {
    let mut parts = path.components();
    matches!(
        parts.next(),
        Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_))
    ) && matches!(parts.next(), Some(Component::RootDir))
        && !parts.any(|c| matches!(c, Component::ParentDir))
}

/// The folder of the Start menu everybody has.
pub fn start_menu() -> Option<PathBuf> {
    let data = PathBuf::from(std::env::var_os("ProgramData")?);
    Some(data.join(r"Microsoft\Windows\Start Menu\Programs"))
}

/// Where the command's script file is made: a folder only the system and
/// the administrators can use (the state folder, set once at start).
static SCRIPT_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// The folder for script files; before it is set (tests) the system's.
pub fn set_script_dir(dir: &std::path::Path) {
    let _ = SCRIPT_DIR.set(dir.to_owned());
}

/// The command as a script file, which is removed when this is dropped.
/// `-EncodedCommand` would have been simpler, but then PowerShell wraps
/// every error in CLIXML on stderr. The file is UTF-8 with a byte order mark,
/// named by 128 random bits and made new, so nobody can have placed it.
struct ScriptFile(PathBuf);

impl ScriptFile {
    fn write(cmd: &str) -> std::io::Result<Self> {
        use std::io::Write as _;
        let mut name = [0u8; 16];
        getrandom::fill(&mut name).map_err(|e| std::io::Error::other(e.to_string()))?;
        let dir = SCRIPT_DIR.get().cloned().unwrap_or_else(std::env::temp_dir);
        let path = dir.join(format!("root-{}.ps1", tp_protocol::hex_lower(&name)));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        // Dropping removes it, also when writing fails half way.
        let script = Self(path);
        // A last statement that failed is a failed command, as with -Command.
        write!(
            file,
            "\u{feff}{PREAMBLE}\n{cmd}\n;if (-not $?) {{ exit 1 }}\n"
        )?;
        Ok(script)
    }
}

impl Drop for ScriptFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A program of Windows itself, by its full path: a service running as
/// `LocalSystem` must not look for it on a `PATH` a user can write to.
#[must_use]
pub fn system32(relative: &str) -> PathBuf {
    windows().join("System32").join(relative)
}

/// The folder Windows is in.
#[must_use]
pub fn windows() -> PathBuf {
    std::env::var_os("SystemRoot")
        .filter(|r| !r.is_empty())
        .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
}

/// Windows PowerShell, by its full path and without a window. Its scripts call
/// `netsh.exe` and its like by name, so Windows' own folder is looked in first.
#[must_use]
pub fn powershell() -> std::process::Command {
    let mut path = system32("").into_os_string();
    if let Some(rest) = std::env::var_os("PATH") {
        path.push(";");
        path.push(rest);
    }
    let mut command =
        std::process::Command::new(system32(r"WindowsPowerShell\v1.0\powershell.exe"));
    command
        .env("PATH", path)
        // A parent PowerShell 7 hands down its module path, which Windows PowerShell 5.1 cannot load.
        .env_remove("PSModulePath")
        .creation_flags(NO_WINDOW);
    command
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Request {
    cmd: String,
    timeout_s: u64,
}

/// One command. The request is `{"cmd": "...", "timeoutS": n}`; the answer is
/// the JSON object `tahtapilot-root` answers with.
///
/// # Errors
/// Never: a command that cannot run is an `error` in the answer.
pub async fn run(request: &str) -> std::io::Result<Vec<u8>> {
    Ok(encode(answer(request).await))
}

/// The answer as `tahtapilot-root` writes it: the longer output is halved
/// until the whole fits, and a cut answer says `truncated`.
fn encode(mut answer: Value) -> Vec<u8> {
    loop {
        let raw = serde_json::to_vec(&answer).unwrap_or_default();
        let (out, err) = (text(&answer, "stdout").len(), text(&answer, "stderr").len());
        if raw.len() <= MAX_ANSWER || (out == 0 && err == 0) {
            return raw;
        }
        answer["truncated"] = true.into();
        let longer = if out >= err { "stdout" } else { "stderr" };
        let mut kept = text(&answer, longer).to_owned();
        let half = kept.floor_char_boundary(kept.len() / 2);
        kept.truncate(half);
        answer[longer] = kept.into();
    }
}

fn text<'a>(answer: &'a Value, key: &str) -> &'a str {
    answer[key].as_str().unwrap_or_default()
}

/// What an answer holds when nothing ran.
fn refused(why: &str) -> Value {
    json!({
        "timedOut": false, "pipeOpen": false, "stdout": "", "stderr": "",
        "truncated": false, "ms": 0, "error": why,
    })
}

async fn answer(request: &str) -> Value {
    let request = match parse(request) {
        Ok(r) => r,
        Err(why) => {
            tracing::warn!(why, "root command refused");
            return refused(why);
        }
    };
    tracing::info!(timeout_s = request.timeout_s, cmd = ?request.cmd, "root command");
    let answer = command(&request).await;
    tracing::info!(
        exit = ?answer.get("exit"),
        timed_out = %answer["timedOut"],
        ms = %answer["ms"],
        "root command done"
    );
    answer
}

fn parse(raw: &str) -> Result<Request, &'static str> {
    if raw.len() > MAX_REQUEST {
        return Err("request too large");
    }
    let request: Request = serde_json::from_str(raw).map_err(|_| "bad request")?;
    if request.cmd.trim().is_empty() || request.cmd.len() > MAX_CMD || request.cmd.contains('\0') {
        return Err("bad command");
    }
    if !(1..=super::lab::ROOT_MAX_SECONDS).contains(&request.timeout_s) {
        return Err("bad timeout");
    }
    Ok(request)
}

/// Reads a pipe to its end, keeping the first [`MAX_OUTPUT`] bytes; it goes on
/// reading past that so the command never blocks on a full pipe.
async fn keep(mut pipe: impl tokio::io::AsyncRead + Unpin) -> (Vec<u8>, bool) {
    let (mut kept, mut cut) = (Vec::new(), false);
    let mut buf = [0u8; 8192];
    while let Ok(n) = pipe.read(&mut buf).await {
        if n == 0 {
            break;
        }
        let room = MAX_OUTPUT.saturating_sub(kept.len());
        kept.extend_from_slice(&buf[..n.min(room)]);
        cut |= n > room;
    }
    (kept, cut)
}

/// A job object that ends every process in it when it is closed: what a
/// process group's kill is on Pardus. `taskkill /T` misses children whose
/// parent has already gone. The child joins a moment after it starts; what it
/// starts in those microseconds is the one thing this does not reach.
pub(crate) fn contain(child: &tokio::process::Child) -> Option<win32job::Job> {
    let job = win32job::Job::create().ok()?;
    let mut limits = job.query_extended_limit_info().ok()?;
    limits.limit_kill_on_job_close();
    job.set_extended_limit_info(&limits).ok()?;
    let handle = child.raw_handle()?;
    job.assign_process(handle as isize).ok()?;
    Some(job)
}

async fn command(request: &Request) -> Value {
    let started = Instant::now();
    let script = match ScriptFile::write(&request.cmd) {
        Ok(script) => script,
        Err(e) => return refused(&format!("script file: {e}")),
    };
    let mut child = match Command::from(powershell())
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script.0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
    {
        Ok(child) => child,
        Err(e) => return refused(&format!("spawn: {e}")),
    };
    let job = contain(&child);
    if job.is_none() {
        tracing::warn!("root command is not in a job object: children may outlive it");
    }
    let out = tokio::spawn(keep(child.stdout.take().expect("stdout is piped")));
    let err = tokio::spawn(keep(child.stderr.take().expect("stderr is piped")));
    let limit = Duration::from_secs(request.timeout_s);
    let (status, timed_out) = if let Ok(status) = tokio::time::timeout(limit, child.wait()).await {
        (status.ok(), false)
    } else {
        // The whole tree goes with the job; without one only the shell does.
        drop(job);
        let _ = child.kill().await;
        (None, true)
    };
    let (out, err) = tokio::join!(
        tokio::time::timeout(DRAIN, out),
        tokio::time::timeout(DRAIN, err)
    );
    let pipe_open = out.is_err() || err.is_err();
    let (stdout, cut_out) = out.ok().and_then(Result::ok).unwrap_or_default();
    let (stderr, cut_err) = err.ok().and_then(Result::ok).unwrap_or_default();
    let mut answer = json!({
        "timedOut": timed_out,
        "pipeOpen": pipe_open,
        "stdout": String::from_utf8_lossy(&stdout),
        "stderr": String::from_utf8_lossy(&stderr),
        "truncated": cut_out || cut_err,
        "ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    });
    if let Some(code) = status.and_then(|s| s.code()) {
        answer["exit"] = code.into();
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn ask(cmd: &str, seconds: u64) -> Value {
        let request = json!({ "cmd": cmd, "timeoutS": seconds }).to_string();
        serde_json::from_slice(&run(&request).await.unwrap()).unwrap()
    }

    #[tokio::test]
    async fn runs_a_command_and_reports_its_output_and_exit_code() {
        let a = ask(
            "Write-Output 'merhaba şğı'; [Console]::Error.WriteLine('uyarı'); exit 7",
            30,
        )
        .await;
        assert_eq!(a["exit"], 7, "{a}");
        assert_eq!(a["stdout"].as_str().unwrap().trim(), "merhaba şğı");
        assert_eq!(a["stderr"].as_str().unwrap().trim(), "uyarı");
        assert_eq!(a["timedOut"], false);
        assert_eq!(a["truncated"], false);
    }

    #[tokio::test]
    async fn an_error_record_is_plain_text_not_clixml() {
        let a = ask("Get-Item C:\\bu-yok-hic", 30).await;
        let err = a["stderr"].as_str().unwrap();
        assert!(!err.contains("CLIXML"), "{err}");
        assert!(err.contains("bu-yok-hic"), "{err}");
        assert_eq!(a["exit"], 1, "{a}");
    }

    #[tokio::test]
    async fn runs_as_the_account_the_service_runs_as() {
        let a = ask(
            "[Security.Principal.WindowsIdentity]::GetCurrent().Name",
            30,
        )
        .await;
        let own = std::env::var("USERNAME").unwrap().to_lowercase();
        let said = a["stdout"].as_str().unwrap().trim().to_lowercase();
        assert_eq!(said.rsplit('\\').next(), Some(own.as_str()), "{a}");
    }

    #[tokio::test]
    async fn a_long_output_is_cut_and_says_so() {
        let a = ask("'x' * 100000", 30).await;
        assert_eq!(a["truncated"], true, "{a}");
        assert!(a["stdout"].as_str().unwrap().len() <= MAX_OUTPUT);
    }

    #[test]
    fn an_answer_that_grows_when_escaped_is_cut_until_it_fits() {
        // Control bytes become six characters each in JSON.
        let loud = "\u{1}".repeat(MAX_OUTPUT);
        let raw = encode(json!({ "stdout": loud, "stderr": loud, "truncated": false }));
        assert!(raw.len() <= MAX_ANSWER, "{}", raw.len());
        let a: Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(a["truncated"], true);
    }

    #[tokio::test]
    async fn the_deadline_kills_the_command_and_its_children() {
        let started = Instant::now();
        // `cmd /c start` leaves a child whose parent is gone at once.
        let a = ask(
            "Start-Process -FilePath ping -ArgumentList '-n','60','127.0.0.1' -WindowStyle Hidden; \
             Start-Process cmd -ArgumentList '/c','start','/b','ping','-n','60','127.0.0.1' -WindowStyle Hidden; \
             Start-Sleep 120",
            2,
        )
        .await;
        assert_eq!(a["timedOut"], true, "{a}");
        assert!(a.get("exit").is_none(), "{a}");
        assert_eq!(a["pipeOpen"], false, "a child outlived the command: {a}");
        assert!(started.elapsed() < Duration::from_secs(20));
    }

    #[tokio::test]
    async fn a_bad_request_is_refused_without_running() {
        for bad in [
            "not json".to_owned(),
            json!({ "cmd": "", "timeoutS": 5 }).to_string(),
            json!({ "cmd": "x", "timeoutS": 0 }).to_string(),
            json!({ "cmd": "x", "timeoutS": 9999 }).to_string(),
            json!({ "cmd": "x", "timeoutS": 5, "extra": 1 }).to_string(),
            json!({ "cmd": "a\0b", "timeoutS": 5 }).to_string(),
        ] {
            let a: Value = serde_json::from_slice(&run(&bad).await.unwrap()).unwrap();
            assert!(a["error"].is_string(), "{bad}: {a}");
            // The same shape as every other answer.
            for key in [
                "stdout",
                "stderr",
                "pipeOpen",
                "truncated",
                "ms",
                "timedOut",
            ] {
                assert!(a.get(key).is_some(), "{key} missing: {a}");
            }
        }
    }

    #[test]
    fn windows_programs_come_by_their_full_path() {
        let p = system32("icacls.exe");
        assert!(p.is_absolute(), "{}", p.display());
        assert!(p.is_file(), "{}", p.display());
    }

    /// The scripts call `netsh.exe` and its like by name.
    #[test]
    fn a_script_looks_for_programs_in_windows_first() {
        let command = powershell();
        let path = command.get_envs().find(|(name, _)| *name == "PATH");
        let path = path.and_then(|(_, value)| value).unwrap();
        let first = std::env::split_paths(path).next().unwrap();
        assert_eq!(first, windows().join("System32"));
    }

    /// The service is SYSTEM: a program it starts by its bare name is looked
    /// for on a `PATH` that others may be able to write to.
    #[test]
    fn no_program_is_started_by_its_bare_name() {
        fn look(dir: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    look(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("tests.rs")
                {
                    let text = std::fs::read_to_string(&path).unwrap();
                    // What the tests start is not what the service starts.
                    let code = text.split("mod tests {").next().unwrap_or_default();
                    for line in code.lines() {
                        let bare = ["Command::new(\"", "CommandBuilder::new(\"", "program: \""];
                        if bare.iter().any(|b| line.contains(b)) {
                            found.push(format!("{}: {}", path.display(), line.trim()));
                        }
                    }
                }
            }
        }
        let mut found = Vec::new();
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        look(&src, &mut found);
        assert_eq!(found, [""; 0]);
    }
}
