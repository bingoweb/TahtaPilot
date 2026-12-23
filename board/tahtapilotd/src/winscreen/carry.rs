//! Files between the owner's computer and a Windows board (the counterpart
//! of the shell commands a Pardus board gets). The helper in the session of
//! the user at the console reads and writes them, as that user: what lands on
//! the desktop is theirs, and nothing is written where they could not write.
//! The service only carries the bytes between the SSH channel and the helper.
//!
//! Over the helper's second pipe: a JSON line, then for `take` a tar stream
//! that ends with `.tp-tamam`, answered by `ok` and the names; for `give` the
//! paths, answered by `ok <size>` and a tar stream followed by `done` or
//! `partly`. A pipe cannot be closed one way, so both streams go in frames: a
//! length and that many bytes, ended by a length of 0.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use tokio::io::{
    AsyncBufRead, AsyncBufReadExt as _, AsyncRead, AsyncReadExt as _, AsyncWrite,
    AsyncWriteExt as _, BufReader, WriteHalf,
};
use tokio_util::io::SyncIoBridge;

use super::control::NO_WINDOW;
use crate::winmgmt::local_path;

/// The last entry of a whole stream, as the computer writes it.
const COMPLETE: &str = ".tp-tamam";
/// How many paths one request may name, and how long one may be.
const PATHS: usize = 1000;
const PATH: u64 = 4096;
const FRAME: usize = 64 * 1024;
/// What a name may not have on Windows.
const FORBIDDEN: [char; 9] = ['<', '>', ':', '"', '|', '?', '*', '\\', '/'];
/// How old a folder of our own is before it is taken as left behind.
const STALE: Duration = Duration::from_hours(1);

// ---------------------------------------------------------------- the service

/// What the computer asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Way {
    /// Files of the computer into this folder, else onto the desktop.
    Take(Option<String>),
    /// Files of the board to the computer.
    Give,
}

/// What the computer is told at the end: the exit status and what goes to
/// standard error.
#[derive(Debug, PartialEq, Eq)]
pub struct Ended {
    pub code: u32,
    pub said: String,
}

impl Ended {
    fn well(said: &str) -> Self {
        Self {
            code: 0,
            said: said.to_owned(),
        }
    }

    pub fn failed(said: &str) -> Self {
        Self {
            code: 3,
            said: format!("{said}\n"),
        }
    }
}

/// Carries one transfer between the computer (`channel`) and the helper. The
/// way back to the computer is returned: dropping it closes the channel, so it
/// is kept until the computer was told the end. Dropping this future closes
/// the helper's pipe, whatever it was waiting for.
pub async fn bridge<C, H>(way: Way, channel: C, helper: H) -> (Ended, WriteHalf<C>)
where
    C: AsyncRead + AsyncWrite,
    H: AsyncRead + AsyncWrite,
{
    let (from_computer, mut to_computer) = tokio::io::split(channel);
    let (from_helper, to_helper) = tokio::io::split(helper);
    let done = match way {
        Way::Take(to) => {
            take_across(to, from_computer, &mut to_computer, from_helper, to_helper).await
        }
        Way::Give => give_across(from_computer, &mut to_computer, from_helper, to_helper).await,
    };
    let ended = done.unwrap_or_else(|e| Ended::failed(&format!("tar: {e}")));
    (ended, to_computer)
}

async fn take_across<CR, CW, HR, HW>(
    to: Option<String>,
    mut from_computer: CR,
    to_computer: &mut CW,
    from_helper: HR,
    mut to_helper: HW,
) -> io::Result<Ended>
where
    CR: AsyncRead + Unpin,
    CW: AsyncWrite + Unpin,
    HR: AsyncRead + Unpin,
    HW: AsyncWrite + Unpin,
{
    let request = json!({ "do": "take", "to": to }).to_string() + "\n";
    to_helper.write_all(request.as_bytes()).await?;
    // The helper answers when it has the whole stream, or as soon as it
    // cannot go on; either way the rest is not waited for.
    let pump = async move {
        let mut buffer = vec![0; FRAME];
        loop {
            // A connection that broke ends the stream, like one that is done.
            let n = from_computer.read(&mut buffer).await.unwrap_or(0);
            let length = u32::try_from(n).unwrap_or(0);
            if to_helper.write_u32(length).await.is_err()
                || to_helper.write_all(&buffer[..n]).await.is_err()
                || n == 0
            {
                break;
            }
        }
        let _ = to_helper.flush().await;
    };
    let answered = async {
        let mut from_helper = BufReader::new(from_helper);
        if let Err(said) = answer(&mut from_helper).await {
            return Ok(Err(said));
        }
        let mut names = Vec::new();
        from_helper
            .take(PATH * PATHS as u64)
            .read_to_end(&mut names)
            .await?;
        io::Result::Ok(Ok(names))
    };
    tokio::pin!(answered);
    let answered = tokio::select! {
        done = &mut answered => done,
        () = pump => answered.await,
    };
    Ok(match answered? {
        Ok(names) => {
            to_computer.write_all(&names).await?;
            to_computer.flush().await?;
            Ended::well("")
        }
        Err(said) => Ended::failed(&said),
    })
}

async fn give_across<CR, CW, HR, HW>(
    from_computer: CR,
    to_computer: &mut CW,
    from_helper: HR,
    mut to_helper: HW,
) -> io::Result<Ended>
where
    CR: AsyncRead + Unpin,
    CW: AsyncWrite + Unpin,
    HR: AsyncRead + Unpin,
    HW: AsyncWrite + Unpin,
{
    let mut asked = String::new();
    from_computer
        .take(PATH * PATHS as u64)
        .read_to_string(&mut asked)
        .await?;
    let paths: Vec<&str> = asked.lines().filter(|l| !l.is_empty()).collect();
    if paths.is_empty() || paths.len() > PATHS {
        return Ok(Ended::failed("tp:yok"));
    }
    let mut request = json!({ "do": "give", "count": paths.len() }).to_string() + "\n";
    for path in &paths {
        request.push_str(path);
        request.push('\n');
    }
    to_helper.write_all(request.as_bytes()).await?;
    to_helper.flush().await?;
    let mut from_helper = BufReader::new(from_helper);
    let size = match answer(&mut from_helper).await {
        Ok(size) => size,
        Err(said) => return Ok(Ended::failed(&said)),
    };
    to_computer
        .write_all(format!("{size}\n").as_bytes())
        .await?;
    let mut buffer = vec![0; FRAME];
    loop {
        let mut left = from_helper.read_u32().await? as usize;
        if left == 0 {
            break;
        }
        while left > 0 {
            let most = left.min(buffer.len());
            let n = from_helper.read(&mut buffer[..most]).await?;
            if n == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            to_computer.write_all(&buffer[..n]).await?;
            left -= n;
        }
    }
    to_computer.flush().await?;
    let mut last = String::new();
    (&mut from_helper).take(PATH).read_line(&mut last).await?;
    Ok(match last.trim_end() {
        "done" => Ended::well(""),
        // The word the computer looks for when something was left out.
        "partly" => Ended::well("tar: bazı dosyalar okunamadı\n"),
        _ => Ended::failed("tar: kesildi"),
    })
}

/// The helper's first line: what follows `ok`, or what went wrong.
async fn answer<R: AsyncBufRead + Unpin>(from: &mut R) -> Result<String, String> {
    let mut line = String::new();
    let read = from.take(PATH).read_line(&mut line).await;
    let line = line.trim_end();
    match (read, line.strip_prefix("ok")) {
        (Ok(_), Some(rest)) => Ok(rest.trim().to_owned()),
        (Ok(_), None) if !line.is_empty() => Err(line.to_owned()),
        _ => Err("tar: yardımcı yanıt vermedi".to_owned()),
    }
}

// ---------------------------------------------------------------- the helper

/// What went wrong, as the computer words it.
fn told(e: &io::Error) -> String {
    if e.kind() == io::ErrorKind::StorageFull {
        "tar: No space left on device".to_owned()
    } else {
        format!("tar: {e}").replace(['\r', '\n'], " ")
    }
}

/// `take`: unpacks the computer's stream into the folder or the desktop.
pub async fn take<R, W>(request: &Value, from: R, mut to: W)
where
    R: AsyncRead + Unpin + Send + 'static,
    W: AsyncWrite + Unpin,
{
    let folder = match request["to"].as_str() {
        Some(path) => local_path(path)
            .ok_or("tp:klasor")
            .and_then(|p| match fs::metadata(&p) {
                Ok(about) if about.is_dir() => Ok(p),
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err("tp:okunamadi"),
                _ => Err("tp:klasor"),
            }),
        None => desktop().await.ok_or("tar: masaüstü bulunamadı"),
    };
    let said = match folder {
        Ok(folder) => {
            let from = Unframed::new(SyncIoBridge::new(from));
            match tokio::task::spawn_blocking(move || unpack(from, &folder)).await {
                Ok(Ok(names)) => {
                    let mut said = "ok\n".to_owned();
                    for name in names {
                        said.push_str(&name);
                        said.push('\n');
                    }
                    said
                }
                Ok(Err(e)) => told(&e) + "\n",
                Err(_) => "tar: yardımcı durdu\n".to_owned(),
            }
        }
        Err(why) => format!("{why}\n"),
    };
    let _ = to.write_all(said.as_bytes()).await;
    let _ = to.flush().await;
    let _ = to.shutdown().await;
}

/// The folder of the user's desktop, wherever it was moved to.
async fn desktop() -> Option<PathBuf> {
    let root = std::env::var_os("SystemRoot")?;
    let program = Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; [Environment]::GetFolderPath('Desktop')";
    let out = tokio::time::timeout(
        Duration::from_secs(20),
        tokio::process::Command::new(program)
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .stdin(std::process::Stdio::null())
            .creation_flags(NO_WINDOW)
            .kill_on_drop(true)
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    let folder = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    (out.status.success() && folder.is_dir()).then_some(folder)
}

/// The computer's stream out of the service's frames.
struct Unframed<R> {
    from: R,
    left: usize,
    ended: bool,
}

impl<R> Unframed<R> {
    fn new(from: R) -> Self {
        Self {
            from,
            left: 0,
            ended: false,
        }
    }
}

impl<R: Read> Read for Unframed<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.ended || buffer.is_empty() {
            return Ok(0);
        }
        if self.left == 0 {
            let mut length = [0; 4];
            self.from.read_exact(&mut length)?;
            self.left = u32::from_be_bytes(length) as usize;
            if self.left == 0 {
                self.ended = true;
                return Ok(0);
            }
        }
        let most = self.left.min(buffer.len());
        let n = self.from.read(&mut buffer[..most])?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.left -= n;
        Ok(n)
    }
}

/// A folder of our own that goes away with this value.
struct Staging(PathBuf);

impl Staging {
    fn new(into: &Path) -> io::Result<Self> {
        sweep(into);
        let pid = std::process::id();
        for n in 0..1000 {
            let dir = into.join(format!(".tahtapilot-{pid}-{n}"));
            match fs::create_dir(&dir) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                made => {
                    made?;
                    hide(&dir);
                    return Ok(Self(dir));
                }
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }
}

/// A dot hides nothing on Windows. If this fails the folder is only seen.
fn hide(dir: &Path) {
    let Some(root) = std::env::var_os("SystemRoot") else {
        return;
    };
    let _ = std::process::Command::new(Path::new(&root).join(r"System32\attrib.exe"))
        .arg("+h")
        .arg(dir)
        .creation_flags(NO_WINDOW)
        .status();
}

/// Removes what a helper that was stopped in the middle left behind.
fn sweep(into: &Path) {
    let Ok(inside) = fs::read_dir(into) else {
        return;
    };
    let own = std::process::id().to_string();
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    for entry in inside.flatten() {
        let name = entry.file_name();
        let Some((pid, n)) = name
            .to_str()
            .and_then(|n| n.strip_prefix(".tahtapilot-"))
            .and_then(|n| n.split_once('-'))
        else {
            continue;
        };
        if !digits(pid) || !digits(n) || pid == own || running(pid) {
            continue;
        }
        // A link is not a folder here, so nothing behind one is removed.
        let old = entry
            .metadata()
            .ok()
            .filter(fs::Metadata::is_dir)
            .and_then(|about| about.modified().ok())
            .and_then(|at| at.elapsed().ok())
            .is_some_and(|age| age > STALE);
        if old {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wrong(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_owned())
}

/// The parts of an entry's name, none of which leads out of its folder.
fn parts(name: &str) -> io::Result<Vec<&str>> {
    let parts: Vec<&str> = name.split('/').filter(|p| !p.is_empty()).collect();
    let fine = |p: &&str| {
        *p != "."
            && *p != ".."
            && !p.contains(FORBIDDEN)
            && !p.contains('\0')
            && !p.ends_with(['.', ' '])
    };
    (!parts.is_empty() && parts.iter().all(fine))
        .then_some(parts)
        .ok_or_else(|| wrong("ad geçersiz"))
}

/// Unpacks into a folder of our own beside them, then gives each thing at the
/// top its name, or a free one: nothing of the board is replaced.
fn unpack(from: impl Read, into: &Path) -> io::Result<Vec<String>> {
    let staging = Staging::new(into)?;
    let mut tar = tar::Archive::new(from);
    let mut top: Vec<String> = Vec::new();
    let mut complete = false;
    for entry in tar.entries()? {
        let mut entry = entry?;
        let name = String::from_utf8(entry.path_bytes().into_owned())
            .map_err(|_| wrong("ad okunamadı"))?;
        if name == COMPLETE {
            complete = true;
            break;
        }
        let parts = parts(&name)?;
        // Each thing at the top gets a folder of its own, so that two whose
        // names differ only in case, or not at all, stay two.
        let i = match top.iter().rposition(|t| t == parts[0]) {
            Some(i) if parts.len() > 1 => i,
            _ => {
                top.push(parts[0].to_owned());
                top.len() - 1
            }
        };
        let own = staging.0.join(i.to_string());
        let to = parts.iter().fold(own, |dir, p| dir.join(p));
        match entry.header().entry_type() {
            tar::EntryType::Directory => fs::create_dir_all(&to)?,
            tar::EntryType::Regular | tar::EntryType::Continuous => {
                fs::create_dir_all(to.parent().unwrap_or(&staging.0))?;
                let modified = entry.header().mtime().unwrap_or(0);
                let mut file = File::create_new(&to)?;
                io::copy(&mut entry, &mut file)?;
                let modified = Duration::from_secs(modified);
                if let Some(time) = SystemTime::UNIX_EPOCH.checked_add(modified) {
                    let _ = file.set_modified(time);
                }
            }
            _ => {}
        }
    }
    if !complete {
        return Err(wrong("yarım kaldı"));
    }
    // What is left of the stream is taken, so that the computer can finish
    // writing it.
    io::copy(&mut tar.into_inner(), &mut io::sink())?;
    top.iter()
        .enumerate()
        .map(|(i, name)| place(&staging.0.join(i.to_string()).join(name), into, name))
        .collect()
}

/// `ödev.pdf` → `ödev (2).pdf`; a folder has no ending.
fn numbered(name: &str, n: u32, folder: bool) -> String {
    match name.rfind('.') {
        Some(dot) if dot > 0 && !folder => format!("{} ({n}){}", &name[..dot], &name[dot..]),
        _ => format!("{name} ({n})"),
    }
}

/// Moves `from` into `into` under `name`, or the first free one after it.
fn place(from: &Path, into: &Path, name: &str) -> io::Result<String> {
    let folder = from.is_dir();
    for n in 1..1000 {
        let free = if n == 1 {
            name.to_owned()
        } else {
            numbered(name, n, folder)
        };
        let to = into.join(&free);
        // A rename of a file replaces what it finds, so it may only find our
        // own empty one; a folder is never put over another.
        if folder {
            if fs::symlink_metadata(&to).is_ok() {
                continue;
            }
            match rename(from, &to) {
                Ok(()) => return Ok(free),
                Err(_) if fs::symlink_metadata(&to).is_ok() => {}
                Err(e) => return Err(e),
            }
        } else {
            match File::create_new(&to) {
                Ok(_) => {}
                Err(_) if fs::symlink_metadata(&to).is_ok() => continue,
                Err(e) => return Err(e),
            }
            return rename(from, &to).map(|()| free).inspect_err(|_| {
                let _ = fs::remove_file(&to);
            });
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

/// Another user's helper may be in the middle of one large file, which does
/// not change the time of the folder around it.
fn running(pid: &str) -> bool {
    let Ok(pid) = pid.parse() else {
        return false;
    };
    let pid = sysinfo::Pid::from_u32(pid);
    let Ok(mut system) = sysinfo::System::new() else {
        return true;
    };
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    system.process(pid).is_some()
}

/// A virus scanner may hold what was just written for a moment.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..5 {
        match fs::rename(from, to) {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                std::thread::sleep(Duration::from_millis(200));
            }
            done => return done,
        }
    }
    fs::rename(from, to)
}

/// Whether what was chosen can be read at all, by this user, now.
fn readable(path: &Path) -> io::Result<()> {
    if fs::metadata(path)?.is_dir() {
        fs::read_dir(path).map(drop)
    } else {
        File::open(path).map(drop)
    }
}

/// One thing to send.
struct Item {
    path: PathBuf,
    name: String,
    folder: bool,
    size: u64,
}

/// The name the computer looks for: the path as it wrote it, without the
/// drive's colon (tar takes no absolute path).
fn entry_name(shown: &str) -> String {
    shown.trim_end_matches('/').replacen(':', "", 1)
}

fn walk(path: &Path, name: &str, items: &mut Vec<Item>, left_out: &mut bool) {
    // What was chosen is followed; a link inside it could lead back.
    let Ok(about) = fs::metadata(path) else {
        *left_out = true;
        return;
    };
    let folder = about.is_dir();
    items.push(Item {
        path: path.to_owned(),
        name: name.to_owned(),
        folder,
        size: if folder { 0 } else { about.len() },
    });
    if !folder {
        return;
    }
    let Ok(inside) = fs::read_dir(path) else {
        *left_out = true;
        return;
    };
    let mut inside: Vec<_> = inside.filter_map(Result::ok).collect();
    inside.sort_by_key(fs::DirEntry::file_name);
    for entry in inside {
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_symlink()) && path.is_dir() {
            *left_out = true;
            continue;
        }
        let part = path
            .file_name()
            .map_or_else(Default::default, OsStr::to_string_lossy);
        walk(&path, &format!("{name}/{part}"), items, left_out);
    }
}

/// What is written to it goes on in frames of a length and that many bytes.
struct Framed<W>(W);

impl<W: Write> Write for Framed<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.is_empty() {
            return Ok(0);
        }
        let n = bytes.len().min(FRAME);
        let length = u32::try_from(n).map_err(io::Error::other)?;
        self.0.write_all(&length.to_be_bytes())?;
        self.0.write_all(&bytes[..n])?;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

/// Writes the answer of `give` for these paths.
fn pack(paths: &[String], to: &mut impl Write) -> io::Result<()> {
    let mut items = Vec::new();
    let mut left_out = false;
    for shown in paths {
        let Some(path) = local_path(shown) else {
            return writeln!(to, "tp:yok");
        };
        // Said before any byte: the computer then keeps nothing of it.
        match readable(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => return writeln!(to, "tp:yok"),
            Err(_) => return writeln!(to, "tp:okunamadi"),
        }
        walk(&path, &entry_name(shown), &mut items, &mut left_out);
    }
    let total: u64 = items.iter().map(|i| i.size).sum();
    writeln!(to, "ok {total}")?;
    let mut tar = tar::Builder::new(io::BufWriter::with_capacity(FRAME, Framed(&mut *to)));
    for item in items {
        let mut header = tar::Header::new_gnu();
        header.set_mode(if item.folder { 0o755 } else { 0o644 });
        let modified = fs::metadata(&item.path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok());
        header.set_mtime(modified.map_or(0, |since| since.as_secs()));
        header.set_size(item.size);
        if item.folder {
            header.set_entry_type(tar::EntryType::Directory);
            tar.append_data(&mut header, &item.name, io::empty())?;
            continue;
        }
        header.set_entry_type(tar::EntryType::Regular);
        let Ok(file) = File::open(&item.path) else {
            left_out = true;
            continue;
        };
        // Exactly as many bytes as the header says: a file that grows is cut
        // there, one that shrinks or fails is filled up and told of.
        let mut read = Counted(file.take(item.size), 0);
        let filled = (&mut read).chain(io::repeat(0)).take(item.size);
        tar.append_data(&mut header, &item.name, filled)?;
        left_out |= read.1 < item.size;
    }
    tar.into_inner()?.flush()?;
    to.write_all(&0_u32.to_be_bytes())?;
    writeln!(to, "{}", if left_out { "partly" } else { "done" })?;
    to.flush()
}

/// How many bytes came; a failing file ends like a short one.
struct Counted<R>(R, u64);

impl<R: Read> Read for Counted<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let n = self.0.read(buffer).unwrap_or(0);
        self.1 += n as u64;
        Ok(n)
    }
}

/// `give`: reads the paths and sends what they name.
pub async fn give<R, W>(request: &Value, mut from: R, to: W)
where
    R: AsyncBufRead + Unpin + Send + 'static,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let count = request["count"].as_u64().unwrap_or(0);
    let count = usize::try_from(count).unwrap_or(0).min(PATHS);
    let mut paths = Vec::with_capacity(count);
    for _ in 0..count {
        let mut line = String::new();
        let read = (&mut from).take(PATH).read_line(&mut line).await;
        if !matches!(read, Ok(n) if n > 0) {
            return;
        }
        paths.push(line.trim_end_matches('\n').to_owned());
    }
    let mut to = SyncIoBridge::new(to);
    let _ = tokio::task::spawn_blocking(move || {
        let sent = pack(&paths, &mut to);
        let _ = to.shutdown();
        sent
    })
    .await;
}

#[cfg(test)]
mod tests;
