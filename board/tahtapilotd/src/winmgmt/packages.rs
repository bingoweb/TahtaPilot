//! Programs for a Windows board, through the system's own installer (winget)
//! and its public repository. Only the programs listed here can be
//! installed; one that is known to that repository can be taken away again,
//! except Microsoft's, which are Windows' own parts.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::io::AsyncReadExt as _;
use tokio::process::{ChildStdout, Command};

use super::{Answer, Failure, cache};
use crate::winroot::NO_WINDOW;

/// Id, name and kind; each one has an installer for all users (checked on a
/// board, 2026-12-23).
const CATALOGUE: [(&str, &str, &str); 19] = [
    ("Google.Chrome", "Google Chrome", "Tarayıcı"),
    ("Mozilla.Firefox.tr", "Firefox", "Tarayıcı"),
    (
        "TheDocumentFoundation.LibreOffice",
        "LibreOffice",
        "Ofis programları",
    ),
    ("SumatraPDF.SumatraPDF", "Sumatra PDF", "PDF okuyucu"),
    ("VideoLAN.VLC", "VLC", "Video ve ses oynatıcı"),
    ("GeoGebra.Classic", "GeoGebra", "Matematik"),
    ("MITMediaLab.Scratch.3", "Scratch", "Kodlama"),
    ("Python.Python.3.13", "Python", "Kodlama"),
    ("Stellarium.Stellarium", "Stellarium", "Gökbilim"),
    ("Google.EarthPro", "Google Earth Pro", "Coğrafya"),
    ("Zoom.Zoom", "Zoom", "Görüntülü görüşme"),
    ("OBSProject.OBSStudio", "OBS Studio", "Ekran kaydı"),
    ("KDE.Kdenlive", "Kdenlive", "Video düzenleme"),
    ("GIMP.GIMP.3", "GIMP", "Görsel düzenleme"),
    ("KDE.Krita", "Krita", "Çizim"),
    ("Inkscape.Inkscape", "Inkscape", "Vektör çizim"),
    ("BlenderFoundation.Blender", "Blender", "3B tasarım"),
    ("Notepad++.Notepad++", "Notepad++", "Metin düzenleyici"),
    ("7zip.7zip", "7-Zip", "Sıkıştırılmış dosyalar"),
];

/// How long the list of what is installed may take.
const LOOKING: Duration = Duration::from_mins(2);
/// A slow school line and a large program.
const INSTALLING: Duration = Duration::from_hours(1);
/// An uninstaller that waits for an answer nobody can give.
const REMOVING: Duration = Duration::from_mins(20);
/// How long an uninstaller that goes on by itself is waited for.
const GONE: Duration = Duration::from_mins(3);
/// What an installer left running may hold winget's output open.
const DRAIN: Duration = Duration::from_secs(2);
/// winget's codes for work that is done all the same: the newest version or
/// the program is already there, or it finishes with the next start.
const DONE: [u32; 5] = [0, 0x8A15_002B, 0x8A15_0061, 0x8A15_0109, 0x8A15_010B];
/// `winget list` found nothing.
const NONE_FOUND: i32 = 0x8A15_0014_u32.cast_signed();

/// The installation or removal that runs, or ran last. It belongs to the
/// service, not to one connection of the computer program.
static JOB: LazyLock<Slot> = LazyLock::new(Slot::default);

type Slot = Arc<Mutex<Option<Job>>>;

#[derive(Clone)]
struct Job {
    work: &'static str,
    package: String,
    state: &'static str,
    /// Why, as the computer program says it, and what winget said.
    failed: Option<(&'static str, String)>,
}

impl Job {
    fn over(&self) -> bool {
        matches!(self.state, "done" | "failed")
    }

    /// It never goes back from installing, and a job that is over stays so.
    fn advance(&mut self, state: &'static str) {
        if self.state != "installing" && !self.over() {
            self.state = state;
        }
    }

    fn told(&self) -> Value {
        json!({
            "work": self.work,
            "package": self.package,
            "state": self.state,
            "part": null,
            "why": self.failed.as_ref().map(|(why, _)| why),
            "detail": self.failed.as_ref().map(|(_, said)| said),
        })
    }
}

/// The job as the status tells it; nothing when there is none.
pub(super) fn job() -> Value {
    told(&JOB)
}

/// Whether a program is being installed or removed.
pub(super) fn busy() -> bool {
    works(&JOB)
}

fn works(slot: &Slot) -> bool {
    let job = slot.lock().unwrap_or_else(PoisonError::into_inner);
    job.as_ref().is_some_and(|job| !job.over())
}

fn told(slot: &Slot) -> Value {
    let job = slot.lock().unwrap_or_else(PoisonError::into_inner);
    job.as_ref().map_or(Value::Null, Job::told)
}

pub(super) async fn answer(what: &str, with: &Value) -> Answer {
    let package = || {
        let id = with["package"].as_str().filter(|id| is_id(id));
        id.ok_or_else(|| Failure::wrong("package"))
    };
    match what {
        "store" => cache::get("packages", Duration::from_mins(2), store()).await,
        "plan" => {
            let id = package()?;
            Ok(json!({ "goes": [id], "system": (!removable(id)).then_some(id) }))
        }
        "install" => install(&Winget::find()?, &JOB, package()?),
        "remove" => remove(Winget::find()?, &JOB, package()?, GONE).await,
        "seen" => {
            seen(&JOB);
            Ok(Value::Null)
        }
        _ => Err(Failure::new("desteklenmiyor", what)),
    }
}

/// The told job is forgotten; not one that began meanwhile.
fn seen(slot: &Slot) {
    let mut job = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if job.as_ref().is_some_and(Job::over) {
        *job = None;
    }
}

async fn store() -> Answer {
    Ok(offers(&Winget::find()?.installed().await?))
}

fn install(winget: &Winget, slot: &Slot, id: &str) -> Answer {
    if !CATALOGUE.iter().any(|(offered, ..)| *offered == id) {
        return Err(Failure::new("yok", id));
    }
    let args = [
        "install",
        "--id",
        id,
        "--exact",
        "--source",
        "winget",
        "--scope",
        "machine",
        "--silent",
        "--accept-package-agreements",
    ];
    start(slot, "install", id, winget.command(&args), INSTALLING, None)
}

async fn remove(winget: Winget, slot: &Slot, id: &str, gone_within: Duration) -> Answer {
    if !removable(id) {
        return Err(Failure::new("sistem", id));
    }
    // Looked at again: the list on the computer may be old by now.
    if !winget.installed().await?.iter().any(|(here, _)| here == id) {
        return Err(Failure::new("yok", id));
    }
    let args = [
        "uninstall",
        "--id",
        id,
        "--exact",
        "--source",
        "winget",
        "--silent",
    ];
    let command = winget.command(&args);
    let left = Some(Left {
        winget,
        id: id.to_owned(),
        within: gone_within,
    });
    start(slot, "remove", id, command, REMOVING, left)
}

/// An id can be a word of a command: never an option, never a path.
fn is_id(id: &str) -> bool {
    id.len() <= 128
        && id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+.-_".contains(&b))
}

fn removable(id: &str) -> bool {
    !id.starts_with("Microsoft.")
}

/// Whether an installed id is this offer: the repository knows some programs
/// under more than one.
fn same(installed: &str, offered: &str) -> bool {
    installed == offered
        || installed.strip_suffix(".EXE") == Some(offered)
        || (offered == "Mozilla.Firefox.tr"
            && (installed == "Mozilla.Firefox" || installed.starts_with("Mozilla.Firefox.")))
}

/// What the store page shows: the listed programs, and whatever else is
/// installed and can be taken away.
fn offers(installed: &[(String, String)]) -> Value {
    let listed = CATALOGUE.iter().map(|(id, name, kind)| {
        let here = installed.iter().find(|(here, _)| same(here, id));
        let package = here.map_or(*id, |(here, _)| here.as_str());
        json!({ "package": package, "name": name, "kind": kind, "installed": here.is_some() })
    });
    let others = installed
        .iter()
        .filter(|(here, _)| {
            removable(here) && !CATALOGUE.iter().any(|(offered, ..)| same(here, offered))
        })
        .map(|(id, name)| {
            json!({ "package": id, "name": name, "kind": "Tahtada kurulu", "installed": true })
        });
    listed.chain(others).collect()
}

/// Id and name from the table `winget list` prints: the columns start where
/// the words of its heading do, in whatever language they are.
fn table(said: &str) -> Option<Vec<(String, String)>> {
    // A spinner writes over the same line before the table.
    let lines = said
        .lines()
        .map(|l| l.trim_end().rsplit('\r').next().unwrap_or_default());
    let lines: Vec<&str> = lines.collect();
    let rule = |l: &&str| l.len() > 10 && l.bytes().all(|b| b == b'-');
    let under = lines.iter().position(rule).filter(|at| *at > 0)?;
    let heading = lines[under - 1];
    let lines = lines.into_iter().skip(under + 1);
    let at = second_word(heading)?;
    let mut found: Vec<(String, String)> = Vec::new();
    for line in lines {
        let name: String = line.chars().take(at).collect();
        let rest: String = line.chars().skip(at).collect();
        let Some(id) = rest.split_whitespace().next().filter(|id| is_id(id)) else {
            continue;
        };
        if !found.iter().any(|(known, _)| known == id) {
            found.push((id.to_owned(), name.trim().to_owned()));
        }
    }
    Some(found)
}

/// Where the second word of a line starts, counted in characters.
fn second_word(line: &str) -> Option<usize> {
    let mut chars = line.chars().enumerate();
    chars.find(|(_, c)| c.is_whitespace())?;
    chars.find(|(_, c)| !c.is_whitespace()).map(|(at, _)| at)
}

struct Winget(PathBuf);

impl Winget {
    /// The newest one Windows keeps: the service has no `PATH` to it.
    fn find() -> Result<Self, Failure> {
        let root = std::env::var_os("ProgramFiles").unwrap_or_else(|| "C:\\Program Files".into());
        std::fs::read_dir(PathBuf::from(root).join("WindowsApps"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let version = version(&e.file_name().to_string_lossy())?;
                let exe = e.path().join("winget.exe");
                exe.is_file().then_some((version, exe))
            })
            .max()
            .map(|(_, exe)| Self(exe))
            .ok_or_else(|| Failure::new("winget-yok", "winget"))
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.0);
        command
            .args(args)
            .arg("--disable-interactivity")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .creation_flags(NO_WINDOW);
        command
    }

    async fn installed(&self) -> Result<Vec<(String, String)>, Failure> {
        let run = self.command(&["list", "--source", "winget"]).output();
        let out = tokio::time::timeout(LOOKING, run)
            .await
            .map_err(|_| Failure::new("gecikti", "winget"))?
            .map_err(|e| Failure::new("program", e.to_string()))?;
        let said = String::from_utf8_lossy(&out.stdout);
        // Output without a table is not "nothing is installed".
        match (out.status.code(), table(&said)) {
            (Some(0), Some(found)) => Ok(found),
            (Some(NONE_FOUND), _) => Ok(Vec::new()),
            _ => Err(Failure::new("olmadi", last_line(&said))),
        }
    }
}

/// The version in `Microsoft.DesktopAppInstaller_1.30.310.0_x64__…`.
fn version(folder: &str) -> Option<Vec<u32>> {
    folder
        .strip_prefix("Microsoft.DesktopAppInstaller_")?
        .strip_suffix("_x64__8wekyb3d8bbwe")?
        .split('.')
        .map(|n| n.parse().ok())
        .collect()
}

fn start(
    slot: &Slot,
    work: &'static str,
    package: &str,
    command: Command,
    within: Duration,
    left: Option<Left>,
) -> Answer {
    {
        let mut job = slot.lock().unwrap_or_else(PoisonError::into_inner);
        if job.as_ref().is_some_and(|j| !j.over()) {
            return Err(Failure::new("kurulum", ""));
        }
        *job = Some(Job {
            work,
            package: package.to_owned(),
            state: "starting",
            failed: None,
        });
    }
    tracing::info!(work, package, "winget began");
    tokio::spawn(follow(Arc::clone(slot), command, within, left));
    Ok(Value::Null)
}

fn change(slot: &Slot, how: impl FnOnce(&mut Job)) {
    if let Some(job) = slot.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
        how(job);
    }
}

/// What must be gone before a removal is done.
struct Left {
    winget: Winget,
    id: String,
    within: Duration,
}

/// The uninstaller winget started may go on by itself: the program is gone
/// only when winget no longer lists it.
async fn gone(left: &Left) -> bool {
    let began = Instant::now();
    loop {
        let listed = left.winget.installed().await;
        if listed.is_ok_and(|all| all.iter().all(|(here, _)| *here != left.id)) {
            return true;
        }
        if began.elapsed() >= left.within {
            return false;
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
}

/// Runs the command to its end and keeps the job telling how far it is.
async fn follow(slot: Slot, command: Command, within: Duration, left: Option<Left>) {
    let mut failed = match run(&slot, command, within).await {
        Ok((code, said)) => {
            let code = code.map(i32::cast_unsigned);
            tracing::info!(?code, said = last_line(&said), "winget ended");
            match code {
                Some(code) if DONE.contains(&code) => None,
                Some(code) => Some((why(code), format!("{} (0x{code:08X})", last_line(&said)))),
                None => Some(("olmadi", last_line(&said))),
            }
        }
        Err(e) => {
            tracing::warn!(error = e, "winget did not end");
            Some(("olmadi", e))
        }
    };
    if failed.is_none()
        && let Some(left) = left
    {
        change(&slot, |job| job.advance("installing"));
        if !gone(&left).await {
            let said = "program hâlâ kurulu".to_owned();
            failed = Some(("kaldirma-bitmedi", said));
        }
    }
    change(&slot, |job| {
        job.state = if failed.is_some() { "failed" } else { "done" };
        job.failed = failed;
    });
    cache::forget("packages");
    cache::forget("programs");
}

/// The exit code and the end of what was said. Past `within` everything the
/// command started is ended with it.
async fn run(
    slot: &Slot,
    mut command: Command,
    within: Duration,
) -> Result<(Option<i32>, String), String> {
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let contained = crate::winroot::contain(&child);
    let said = Arc::new(Mutex::new(Vec::new()));
    let reading = child
        .stdout
        .take()
        .map(|out| tokio::spawn(read(out, Arc::clone(slot), Arc::clone(&said))));
    let status = tokio::time::timeout(within, child.wait()).await;
    let Ok(status) = status else {
        drop(contained);
        let _ = child.kill().await;
        if let Some(reading) = reading {
            reading.abort();
        }
        return Err("süresinde bitmedi".to_owned());
    };
    // What an installer or uninstaller left to finish goes on by itself.
    if let Some(job) = contained {
        let _ = job.set_extended_limit_info(&win32job::ExtendedLimitInfo::new());
    }
    if let Some(mut reading) = reading
        && tokio::time::timeout(DRAIN, &mut reading).await.is_err()
    {
        reading.abort();
    }
    let status = status.map_err(|e| e.to_string())?;
    let said = said.lock().unwrap_or_else(PoisonError::into_inner);
    Ok((status.code(), String::from_utf8_lossy(&said).into_owned()))
}

async fn read(mut out: ChildStdout, slot: Slot, said: Arc<Mutex<Vec<u8>>>) {
    let mut some = [0; 4096];
    while let Ok(n @ 1..) = out.read(&mut some).await {
        let state = {
            let mut said = said.lock().unwrap_or_else(PoisonError::into_inner);
            said.extend_from_slice(&some[..n]);
            // Only the end of it matters.
            if said.len() > 16_384 {
                let cut = said.len() - 8192;
                said.drain(..cut);
            }
            step(&String::from_utf8_lossy(&said))
        };
        change(&slot, |job| job.advance(state));
    }
}

/// The codes winget has a name for that a person can act on.
fn why(code: u32) -> &'static str {
    match code {
        // The last two are Windows' own: no name found, no connection.
        0x8A15_0008 | 0x8A15_0107 | 0x8007_2EE7 | 0x8007_2EFD => "program-indirilemedi",
        0x8A15_0105 => "dolu",
        0x8A15_0102 => "kurulum",
        0x8A15_0101 | 0x8A15_0103 | 0x8A15_0111 => "program-acik",
        0x8A15_010A => "yeniden-baslat",
        _ => "olmadi",
    }
}

fn last_line(said: &str) -> String {
    said.rsplit(['\r', '\n'])
        .map(str::trim)
        .find(|l| l.len() > 3)
        .unwrap_or("winget")
        .chars()
        .take(300)
        .collect()
}

/// Where winget is, by what it has written so far. Its output here has
/// lines only, no progress bar, so there is no part to tell.
fn step(said: &str) -> &'static str {
    let begun = [
        "Successfully verified",
        "Starting package install",
        "Starting package uninstall",
    ];
    if begun.iter().any(|words| said.contains(words)) {
        "installing"
    } else if said.contains("Downloading ") {
        "downloading"
    } else {
        "starting"
    }
}

#[cfg(test)]
mod tests;
