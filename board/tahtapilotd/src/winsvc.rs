//! The board service on a Windows board (ADR 0041): the Windows service
//! wrapper around the same loop Pardus runs under systemd.
//!
//! `tahtapilotd service install` registers it (automatic start, `LocalSystem`,
//! restarted when it fails) and starts it; `service uninstall` removes it;
//! `service run` is what the service manager starts. The folder
//! `C:\ProgramData\TahtaPilot` holds the board's private key and the settings,
//! so before a byte is written there it must belong to the system or the
//! administrators and be open to nobody else.

use std::cell::Cell;
use std::ffi::OsString;
use std::io::Write;
use std::os::windows::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Notify;
use windows_service::service::{
    ServiceAccess, ServiceAction, ServiceActionType, ServiceControl, ServiceControlAccept,
    ServiceErrorControl, ServiceExitCode, ServiceFailureActions, ServiceFailureResetPeriod,
    ServiceInfo, ServiceStartType, ServiceState, ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
use windows_service::{define_windows_service, service_dispatcher};

use crate::config::{Config, environment, windows_folder};
use crate::logring::Ring;
use crate::winroot::system32;

/// The name `sc` and the service manager know it by.
const NAME: &str = "TahtaPilot";
const DISPLAY_NAME: &str = "TahtaPilot tahta hizmeti";
const DESCRIPTION: &str = "Tahtayı TahtaPilot sunucusuna bağlar; bilgisayardaki Tahta ekranı bu hizmet üzerinden tahtayı yönetir.";
/// The log is cut at this size, while the service runs too: the old one is
/// kept once as `.old`.
const LOG_LIMIT: u64 = 5 << 20;
/// The SIDs, not the names: the names change with the system's language.
const SYSTEM_SID: &str = "S-1-5-18";
const ADMINISTRATORS_SID: &str = "S-1-5-32-544";
/// `FILE_ATTRIBUTE_REPARSE_POINT`: a junction or a link.
const REPARSE_POINT: u32 = 0x400;

/// What a failed start reports as the service's own exit code, so the event
/// log says more than "file not found".
#[derive(Clone, Copy)]
enum Failure {
    MissingProgramData = 11,
    FolderOwner = 12,
    FolderAccess = 13,
    LogFile = 14,
    Settings = 15,
    CustomFolder = 16,
    PermissionQuery = 17,
    ResetPermissions = 18,
    GrantPermissions = 19,
    /// The service loop ended with an error; the log says why.
    Loop = 2,
}

/// What `tahtapilotd service <what>` does.
pub fn command(what: Option<&str>) -> ExitCode {
    let result = match what {
        Some("run") => return run_as_service(),
        Some("install") => install(),
        Some("uninstall") => uninstall(),
        _ => Err("usage: tahtapilotd service run|install|uninstall".to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn manager(access: ServiceManagerAccess) -> Result<ServiceManager, String> {
    ServiceManager::local_computer(None::<&str>, access)
        .map_err(|e| format!("service manager (administrator rights are needed): {e}"))
}

/// Installs or brings up to date, and starts. Everything that can be refused
/// is checked first, so a failed install leaves nothing half done; a second
/// one repairs the first.
fn install() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("own path: {e}"))?;
    let cfg = Config::load(environment()?)?;
    secure_state_dir(&cfg.state_dir)?;
    if let Some(folder) = windows_folder()
        && folder != cfg.state_dir
    {
        secure_state_dir(&folder)?;
    }
    let info = ServiceInfo {
        name: NAME.into(),
        display_name: DISPLAY_NAME.into(),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: exe,
        launch_arguments: vec!["service".into(), "run".into()],
        dependencies: Vec::new(),
        // LocalSystem: the lab's root commands and the management program run
        // as the board's owner (decision 2026-12-17).
        account_name: None,
        account_password: None,
    };
    let manager = manager(ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE)?;
    let access = ServiceAccess::CHANGE_CONFIG | ServiceAccess::START | ServiceAccess::QUERY_STATUS;
    let service = if let Ok(service) = manager.open_service(NAME, access) {
        service
            .change_config(&info)
            .map_err(|e| format!("change service: {e}"))?;
        service
    } else {
        manager
            .create_service(&info, access)
            .map_err(|e| format!("create service: {e}"))?
    };
    service
        .set_description(DESCRIPTION)
        .map_err(|e| format!("set description: {e}"))?;
    // A crash or a stop from outside is answered with a start after five
    // seconds, three times; a day without a failure starts the count again.
    let restart = ServiceAction {
        action_type: ServiceActionType::Restart,
        delay: Duration::from_secs(5),
    };
    service
        .update_failure_actions(ServiceFailureActions {
            reset_period: ServiceFailureResetPeriod::After(Duration::from_hours(24)),
            reboot_msg: None,
            command: None,
            actions: Some(vec![restart.clone(), restart.clone(), restart]),
        })
        .map_err(|e| format!("failure actions: {e}"))?;
    service
        .set_failure_actions_on_non_crash_failures(true)
        .map_err(|e| format!("failure actions: {e}"))?;
    if service
        .query_status()
        .is_ok_and(|s| s.current_state == ServiceState::Stopped)
    {
        service
            .start::<&str>(&[])
            .map_err(|e| format!("start service: {e}"))?;
    }
    println!("{NAME}: installed and started");
    Ok(())
}

fn uninstall() -> Result<(), String> {
    let manager = manager(ServiceManagerAccess::CONNECT)?;
    let access = ServiceAccess::STOP | ServiceAccess::DELETE | ServiceAccess::QUERY_STATUS;
    let service = manager
        .open_service(NAME, access)
        .map_err(|e| format!("open service: {e}"))?;
    if service
        .query_status()
        .is_ok_and(|s| s.current_state != ServiceState::Stopped)
    {
        // Already stopping is fine; delete marks it for removal either way.
        let _ = service.stop();
    }
    service
        .delete()
        .map_err(|e| format!("delete service: {e}"))?;
    if let Err(e) = crate::winmgmt::leave() {
        eprintln!("{NAME}: some of what was laid on Windows stays: {e}");
    }
    println!("{NAME}: removed (the state folder is kept)");
    Ok(())
}

fn folder_failure(message: &str) -> Failure {
    if message.contains("belongs to") || message.contains("link or not a folder") {
        Failure::FolderOwner
    } else if message.starts_with("PowerShell:") {
        Failure::PermissionQuery
    } else if message.starts_with("icacls could not reset") {
        Failure::ResetPermissions
    } else if message.starts_with("icacls could not restrict") {
        Failure::GrantPermissions
    } else {
        Failure::FolderAccess
    }
}

/// The folder is used only if it is the system's or the administrators':
/// anyone else who made it first would keep the right to read and change its
/// permissions, and with them the board's key.
pub fn secure_state_dir(dir: &Path) -> Result<(), String> {
    secure_dir(dir, &[SYSTEM_SID, ADMINISTRATORS_SID])
}

/// `secure_state_dir` for a list of owners that may be trusted.
fn secure_dir(dir: &Path, owners: &[&str]) -> Result<(), String> {
    match std::fs::symlink_metadata(dir) {
        Ok(meta) => {
            if meta.file_attributes() & REPARSE_POINT != 0 || !meta.is_dir() {
                return Err(format!(
                    "{} is a link or not a folder: remove it and start again",
                    dir.display()
                ));
            }
            let owner = powershell(&format!(
                "(Get-Acl -LiteralPath {}).GetOwner([Security.Principal.SecurityIdentifier]).Value",
                quoted(dir)
            ))?;
            if !owners.contains(&owner.as_str()) {
                return Err(format!(
                    "{} belongs to {owner}, not to the system or the administrators: \
                     remove it so that the installer can make it",
                    dir.display()
                ));
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Made here, so it is ours; no key is written before the next step.
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("state folder {}: {e}", dir.display()))?;
        }
        Err(e) => return Err(format!("state folder {}: {e}", dir.display())),
    }
    // An installed service should not reopen permissions on every boot.
    // Check all existing entries, including hidden files, before skipping repair.
    if already_restricted(dir)? {
        return Ok(());
    }
    let children = std::fs::read_dir(dir)
        .and_then(|entries| {
            entries
                .map(|item| item.map(|e| e.path()))
                .collect::<std::io::Result<Vec<_>>>()
        })
        .map_err(|e| format!("state folder {}: {e}", dir.display()))?;
    // A folder an elevated process makes can carry an explicit entry for that account (the token's
    // default permissions); a reset drops every explicit entry, so only the two grants below remain.
    let reset = Command::new(system32("icacls.exe"))
        .arg(dir)
        .args(["/reset", "/Q"])
        .output()
        .map_err(|e| format!("icacls: {e}"))?;
    if !reset.status.success() {
        return Err(format!(
            "icacls could not reset {}: {}",
            dir.display(),
            String::from_utf8_lossy(&reset.stdout).trim()
        ));
    }
    let out = Command::new(system32("icacls.exe"))
        .arg(dir)
        .args(["/inheritance:r", "/Q", "/grant:r"])
        .arg(format!("*{SYSTEM_SID}:(OI)(CI)F"))
        .arg(format!("*{ADMINISTRATORS_SID}:(OI)(CI)F"))
        .output()
        .map_err(|e| format!("icacls: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "icacls could not restrict {}: {}",
            dir.display(),
            String::from_utf8_lossy(&out.stdout).trim()
        ));
    }
    // OI/CI are directory flags. Applying inheritance:r recursively can
    // leave existing files with an empty DACL even when icacls returns 0.
    // Reset children only after the root grants are verified.
    let who = who_may(dir)?;
    if who != [SYSTEM_SID, ADMINISTRATORS_SID] {
        return Err(format!(
            "{} is still open to {}",
            dir.display(),
            who.join(", ")
        ));
    }
    for child in children {
        let mut command = Command::new(system32("icacls.exe"));
        command.arg(&child).arg("/reset");
        if child.is_dir() {
            command.arg("/T");
        }
        let reset = command
            .arg("/Q")
            .output()
            .map_err(|e| format!("icacls: {e}"))?;
        if !reset.status.success() {
            return Err(format!(
                "icacls could not reset children of {}",
                dir.display()
            ));
        }
    }
    // What is left is what was asked for, or nothing starts.
    let who = who_may(dir)?;
    if who == [SYSTEM_SID, ADMINISTRATORS_SID] {
        Ok(())
    } else {
        Err(format!(
            "{} is still open to {}: remove it so that the installer can make it",
            dir.display(),
            who.join(", ")
        ))
    }
}

/// Read SIDs directly, without account-name lookups on a disconnected network.
fn already_restricted(dir: &Path) -> Result<bool, String> {
    let script = r"
        $ErrorActionPreference='Stop'
        $sid=[Security.Principal.SecurityIdentifier]
        $trusted=@('S-1-5-18','S-1-5-32-544')
        function Test-PrivateTree($item) {
            if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw 'Reparse point'}
            $acl=Get-Acl -LiteralPath $item.FullName
            $ok=$trusted -contains $acl.GetOwner($sid).Value
            $rules=$acl.GetAccessRules($true,$true,$sid)
            if ($rules.Count -ne 2) {$ok=$false}
            foreach ($id in $trusted) {
                $r=@($rules | Where-Object {$_.IdentityReference.Value -eq $id})
                if ($r.Count -ne 1 -or $r[0].AccessControlType -ne 'Allow' -or
                    $r[0].FileSystemRights -ne 'FullControl' -or
                    $r[0].PropagationFlags -ne 'None') {$ok=$false}
                if ($item.PSIsContainer -and [int]$r[0].InheritanceFlags -ne 3) {$ok=$false}
            }
            if ($item.PSIsContainer) {
                foreach ($child in (Get-ChildItem -LiteralPath $item.FullName -Force)) {
                    if (!(Test-PrivateTree $child)) {$ok=$false}
                }
            }
            return $ok
        }
        Test-PrivateTree (Get-Item -Force -LiteralPath __DIR__)
    ";
    Ok(powershell(&script.replace("__DIR__", &quoted(dir)))? == "True")
}

/// The SIDs in a folder's permissions, sorted.
fn who_may(dir: &Path) -> Result<Vec<String>, String> {
    let all = powershell(&format!(
        "(Get-Acl -LiteralPath {}).GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier]) | ForEach-Object {{ \
         $_.IdentityReference.Value }} \
         | Sort-Object -Unique",
        quoted(dir)
    ))?;
    Ok(all
        .lines()
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty())
        .collect())
}

/// A path as a PowerShell string.
fn quoted(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "''"))
}

fn powershell(script: &str) -> Result<String, String> {
    let out = Command::new(system32(r"WindowsPowerShell\v1.0\powershell.exe"))
        // A parent PowerShell 7 hands down its module path, which Windows PowerShell 5.1 cannot load.
        .env_remove("PSModulePath")
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            script,
        ])
        .output()
        .map_err(|e| format!("PowerShell: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(format!(
            "PowerShell: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// A log file that is cut while the service runs: when the next line would
/// pass the limit the file becomes `.old` (the one before it is lost) and a
/// new one starts.
struct RotatingLog {
    path: PathBuf,
    file: std::fs::File,
    written: u64,
    limit: u64,
}

impl RotatingLog {
    fn open(path: PathBuf, limit: u64) -> std::io::Result<Self> {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;
        let written = file.metadata()?.len();
        Ok(Self {
            path,
            file,
            written,
            limit,
        })
    }

    fn rotate(&mut self) -> std::io::Result<()> {
        let mut old = self.path.clone().into_os_string();
        old.push(".old");
        // The open handle must not hold the file when it is renamed.
        self.file = std::fs::File::open("NUL")?;
        let _ = std::fs::rename(&self.path, old);
        self.file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        self.written = 0;
        Ok(())
    }
}

impl Write for RotatingLog {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.written > 0 && self.written + buf.len() as u64 > self.limit {
            self.rotate()?;
        }
        let n = self.file.write(buf)?;
        self.written += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

fn run_as_service() -> ExitCode {
    match service_dispatcher::start(NAME, ffi_service_main) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!(
                "tahtapilotd service run is for the service manager ({e}); \
                 run `tahtapilotd` itself to try the board in a console"
            );
            ExitCode::FAILURE
        }
    }
}

define_windows_service!(ffi_service_main, service_main);

fn service_main(_arguments: Vec<OsString>) {
    let stop = Arc::new(Notify::new());
    let handler_stop = stop.clone();
    let Ok(status) = service_control_handler::register(NAME, move |control| match control {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            handler_stop.notify_one();
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    }) else {
        note_failure("service control handler", "the service manager refused it");
        return;
    };
    let checkpoint = Cell::new(0_u32);
    let report = |state: ServiceState, exit: ServiceExitCode, hint: Duration| {
        let accepted = if state == ServiceState::Running {
            ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN
        } else {
            ServiceControlAccept::empty()
        };
        let _ = status.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: state,
            controls_accepted: accepted,
            exit_code: exit,
            checkpoint: if state == ServiceState::StartPending {
                checkpoint.get()
            } else {
                0
            },
            wait_hint: hint,
            process_id: None,
        });
    };
    report(
        ServiceState::StartPending,
        ServiceExitCode::Win32(0),
        START_HINT,
    );
    // Securing the folder starts PowerShell and `icacls` several times, which
    // on a slow machine can pass the manager's patience; each step says it is
    // still working.
    let progress = || {
        checkpoint.set(checkpoint.get() + 1);
        report(
            ServiceState::StartPending,
            ServiceExitCode::Win32(0),
            START_HINT,
        );
    };
    let exit = match serve(&stop, &progress, || {
        report(
            ServiceState::Running,
            ServiceExitCode::Win32(0),
            Duration::ZERO,
        );
    }) {
        Ok(()) => ServiceExitCode::Win32(0),
        Err(failure) => ServiceExitCode::ServiceSpecific(failure as u32),
    };
    report(ServiceState::Stopped, exit, Duration::ZERO);
}

/// How long the manager may wait for the next sign of life while starting.
const START_HINT: Duration = Duration::from_secs(30);
/// The event log text is cut at this many characters.
const EVENT_LIMIT: usize = 900;

/// The arguments of `eventcreate.exe` for an error of source `TahtaPilot` in
/// the Application log (id 100 for every failure: the text says which).
fn event_args(stage: &str, message: &str) -> Vec<OsString> {
    let text: String = format!("{stage}: {message}")
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(EVENT_LIMIT)
        .collect();
    let mut args: Vec<OsString> = Vec::new();
    for part in ["/T", "ERROR", "/ID", "100", "/L", "APPLICATION"] {
        args.push(part.into());
    }
    args.extend(["/SO".into(), NAME.into(), "/D".into(), text.into()]);
    args
}

/// Adds one line, `time stage: message`, to a file that nothing else owns:
/// the place a failure goes when the board's own log cannot be opened yet.
fn append_note(path: &Path, stage: &str, message: &str) {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let one_line: String = message
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "{seconds} {stage}: {one_line}");
    }
}

/// Names a failure everywhere it can be read: the board's log (once it is
/// open), `tahtapilot-hizmet.log` in the system's temporary folder (a service
/// has no console, and its own folder may be the very trouble), and the
/// Windows event log (source `TahtaPilot`, Application). Every part is best
/// effort: a failure to report must not hide the failure.
fn record_failure(stage: &str, message: &str) {
    tracing::error!(stage, "{message}");
    append_note(
        &std::env::temp_dir().join("tahtapilot-hizmet.log"),
        stage,
        message,
    );
    let _ = Command::new(system32("eventcreate.exe"))
        .args(event_args(stage, message))
        .output();
}

pub fn note_failure(stage: &str, message: &str) {
    record_failure(stage, message);
    crate::diagnose::from_note(stage, message);
}

/// As [`note_failure`], with the fixed report stage and code named by the
/// caller instead of classified from the message (enrolment retries).
pub fn note_failure_code(stage: crate::diagnose::Stage, code: &'static str, message: &str) {
    record_failure(stage.as_str(), message);
    crate::diagnose::report(stage, code);
}

/// Runs the board until the service manager asks it to stop. Every failure
/// is named by [`note_failure`]: the event log would only learn a number.
fn serve(stop: &Arc<Notify>, progress: &dyn Fn(), running: impl FnOnce()) -> Result<(), Failure> {
    let ring = Arc::new(Ring::default());
    // The log lives in the fixed folder, so that a wrong setting still has a
    // place to say what is wrong.
    let Some(folder) = windows_folder() else {
        note_failure("state folder", "the ProgramData variable is not set");
        return Err(Failure::MissingProgramData);
    };
    progress();
    secure_state_dir(&folder).map_err(|e| {
        note_failure("state folder", &e);
        folder_failure(&e)
    })?;
    progress();
    let log = RotatingLog::open(folder.join("tahtapilot.log"), LOG_LIMIT).map_err(|e| {
        note_failure("log file", &format!("{}: {e}", folder.display()));
        Failure::LogFile
    })?;
    crate::init_logging(&ring, Some(Box::new(log)));
    tracing::info!(
        version = crate::status::VERSION,
        folder = %folder.display(),
        "board service starting"
    );
    let cfg = environment().and_then(Config::load).map_err(|e| {
        note_failure("settings", &e);
        Failure::Settings
    })?;
    tracing::info!(
        servers = cfg.server_urls.len(),
        state_dir = %cfg.state_dir.display(),
        "board settings read"
    );
    if cfg.state_dir != folder {
        secure_state_dir(&cfg.state_dir).map_err(|e| {
            note_failure("state folder", &e);
            Failure::CustomFolder
        })?;
    }
    progress();
    let runtime = crate::runtime().map_err(|_| {
        note_failure("runtime", "the asynchronous runtime did not start");
        Failure::Loop
    })?;
    running();
    let stop = stop.clone();
    runtime
        .block_on(crate::daemon::run_until(cfg, ring, async move {
            stop.notified().await;
        }))
        .map_err(|e| {
            note_failure("service loop", &e);
            Failure::Loop
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The current user's SID, as the tests run as a user and own what they make.
    fn me() -> String {
        powershell("[Security.Principal.WindowsIdentity]::GetCurrent().User.Value").unwrap()
    }

    fn elevated() -> bool {
        powershell("([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)").unwrap() == "True"
    }

    /// Gives a folder back to its owner so that it can be deleted.
    fn release(dir: &Path) {
        let _ = Command::new(system32("icacls.exe"))
            .arg(dir)
            .args(["/reset", "/T", "/C", "/Q"])
            .output();
    }

    #[test]
    fn folder_failures_have_distinct_service_codes() {
        for (message, code) in [
            ("x belongs to another account", 12),
            ("x is a link or not a folder", 12),
            ("state folder unavailable", 13),
            ("PowerShell: failed", 17),
            ("icacls could not reset folder", 18),
            ("icacls could not restrict folder", 19),
        ] {
            assert_eq!(folder_failure(message) as u32, code);
        }
    }

    #[test]
    fn the_state_folder_is_for_the_system_and_administrators_only() {
        let parent = tempfile::tempdir().expect("dir");
        let dir = parent.path().join("TahtaPilot");
        // Made by this test, so its owner is this user: trusted for the test only.
        std::fs::create_dir(&dir).unwrap();
        let done = secure_dir(&dir, &[&me(), ADMINISTRATORS_SID]);
        let verified = already_restricted(&dir);
        let done_again = secure_dir(&dir, &[&me(), ADMINISTRATORS_SID]);
        let who = who_may(&dir);
        release(&dir);
        done.expect("restricted");
        if elevated() {
            done_again.expect("restricted again");
        } else {
            assert!(done_again.unwrap_err().contains("PowerShell:"));
        }
        if [SYSTEM_SID, ADMINISTRATORS_SID].contains(&me().as_str()) {
            assert!(verified.expect("read permissions"));
        }
        assert_eq!(who.unwrap(), [SYSTEM_SID, ADMINISTRATORS_SID]);
    }

    #[test]
    fn repairs_legacy_empty_file_acl_and_preserves_contents() {
        let parent = tempfile::tempdir().unwrap();
        let dir = parent.path().join("TahtaPilot");
        std::fs::create_dir_all(dir.join("nested")).unwrap();
        let files = ["board.env", "tahtapilot.log", "nested/receipt"];
        for file in files {
            std::fs::write(dir.join(file), b"keep").unwrap();
        }
        let legacy = Command::new(system32("icacls.exe"))
            .arg(&dir)
            .args(["/inheritance:r", "/T", "/C", "/Q", "/grant:r"])
            .arg(format!("*{SYSTEM_SID}:(OI)(CI)F"))
            .arg(format!("*{ADMINISTRATORS_SID}:(OI)(CI)F"))
            .output()
            .unwrap();
        assert!(legacy.status.success());
        let owner = me();
        let fixed = secure_dir(&dir, &[&owner, ADMINISTRATORS_SID]);
        let readable = files.map(|file| std::fs::read(dir.join(file)));
        let verified = already_restricted(&dir);
        release(&dir);
        if elevated() {
            fixed.expect("legacy repair");
        } else {
            assert!(fixed.unwrap_err().contains("PowerShell:"));
        }
        if owner == SYSTEM_SID {
            assert!(verified.unwrap());
            for data in readable {
                assert_eq!(data.unwrap(), b"keep");
            }
        }
        for file in files {
            assert_eq!(std::fs::read(dir.join(file)).unwrap(), b"keep");
        }
    }

    #[test]
    fn a_preexisting_child_is_restricted_with_the_folder() {
        let parent = tempfile::tempdir().expect("dir");
        let dir = parent.path().join("TahtaPilot");
        std::fs::create_dir(&dir).unwrap();
        let child = dir.join("guncelle.log");
        std::fs::write(&child, b"old line\n").unwrap();
        let done = secure_dir(&dir, &[&me(), ADMINISTRATORS_SID]);
        let who = who_may(&dir);
        // Validate the actual file ACL, including under a SYSTEM test runner.
        let file_acl = who_may(&child);
        let read = std::fs::read(&child);
        let current = me();
        release(&dir);
        assert_eq!(who.unwrap(), [SYSTEM_SID, ADMINISTRATORS_SID]);
        let elevated = current == SYSTEM_SID
            || powershell("([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)").unwrap() == "True";
        if elevated {
            done.expect("restricted");
            assert_eq!(read.unwrap(), b"old line\n");
        } else {
            if let Err(error) = done {
                assert!(
                    error.starts_with("icacls could not reset children"),
                    "{error}"
                );
            }
            assert_eq!(
                read.unwrap_err().kind(),
                std::io::ErrorKind::PermissionDenied
            );
        }
        if elevated {
            assert_eq!(file_acl.unwrap(), [SYSTEM_SID, ADMINISTRATORS_SID]);
        }
        assert_eq!(std::fs::read(&child).unwrap(), b"old line\n");
    }

    #[test]
    fn a_folder_made_first_by_someone_else_is_refused() {
        let parent = tempfile::tempdir().expect("dir");
        let dir = parent.path().join("TahtaPilot");
        std::fs::create_dir(&dir).unwrap();
        let before = who_may(&dir).unwrap();
        // Whoever made it is not among the trusted owners (a build machine's
        // administrator would be, so the list is the test's own).
        let err = secure_dir(&dir, &["S-1-5-1"]).unwrap_err();
        assert!(err.contains("belongs to"), "{err}");
        // Nothing was changed on the way to refusing.
        assert_eq!(who_may(&dir).unwrap(), before);
    }

    #[test]
    fn a_missing_folder_is_made_and_restricted() {
        let parent = tempfile::tempdir().expect("dir");
        let dir = parent.path().join("a").join("TahtaPilot");
        let done = secure_dir(&dir, &[&me(), ADMINISTRATORS_SID]);
        let who = who_may(&dir);
        release(&parent.path().join("a"));
        done.expect("made and restricted");
        assert_eq!(who.unwrap(), [SYSTEM_SID, ADMINISTRATORS_SID]);
    }

    #[test]
    fn a_junction_in_place_of_the_folder_is_refused() {
        let parent = tempfile::tempdir().expect("dir");
        let target = parent.path().join("elsewhere");
        std::fs::create_dir(&target).unwrap();
        let before = who_may(&target).unwrap();
        let link = parent.path().join("TahtaPilot");
        let made = Command::new(system32("cmd.exe"))
            .arg("/c")
            .arg("mklink")
            .arg("/J")
            .arg(&link)
            .arg(&target)
            .output()
            .expect("cmd runs");
        assert!(made.status.success(), "{made:?}");
        let err = secure_dir(&link, &[&me(), ADMINISTRATORS_SID]).unwrap_err();
        assert!(err.contains("link"), "{err}");
        // The target was not touched.
        assert_eq!(who_may(&target).unwrap(), before);
    }

    #[test]
    fn the_log_is_cut_while_it_runs() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("tahtapilot.log");
        let mut log = RotatingLog::open(path.clone(), 100).expect("opens");
        for n in 0..20 {
            writeln!(log, "satır {n:02} {}", "x".repeat(20)).unwrap();
        }
        log.flush().unwrap();
        assert!(dir.path().join("tahtapilot.log.old").is_file());
        let now = std::fs::metadata(&path).unwrap().len();
        assert!((1..=100).contains(&now), "{now}");
        // The newest line is in the new file.
        assert!(std::fs::read_to_string(&path).unwrap().contains("satır 19"));
    }

    #[test]
    fn a_failure_is_named_in_the_fallback_log() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("tahtapilot-hizmet.log");
        append_note(
            &path,
            "state folder",
            "the folder is still open to S-1-5-11",
        );
        append_note(&path, "settings", "TP_SERVER_PUBKEY must be a key");
        // One line per failure, even when the message has several.
        append_note(&path, "x", "one\ntwo");
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{text}");
        assert!(
            lines[0].contains("state folder") && lines[0].contains("S-1-5-11"),
            "{text}"
        );
        assert!(lines[1].contains("settings"), "{text}");
        assert!(lines[2].contains("one two"), "{text}");
    }

    #[test]
    fn the_event_log_entry_names_the_source_and_the_stage_and_is_cut_short() {
        let args = event_args("settings", &"é".repeat(5000));
        let text: Vec<String> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        for expected in ["/SO", "TahtaPilot", "/L", "APPLICATION", "/T", "ERROR"] {
            assert!(text.iter().any(|a| a == expected), "{expected}: {text:?}");
        }
        let body = text.last().unwrap();
        assert!(body.starts_with("settings: "), "{body}");
        assert!(
            body.chars().count() <= EVENT_LIMIT,
            "{}",
            body.chars().count()
        );
    }

    #[test]
    fn only_the_service_manager_may_start_it() {
        assert_ne!(command(Some("bogus")), ExitCode::SUCCESS);
        assert_ne!(command(None), ExitCode::SUCCESS);
    }
}
