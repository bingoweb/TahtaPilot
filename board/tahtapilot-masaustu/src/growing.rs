//! Files that are still arriving, shown as whole ones (ADR 0057). The board's
//! default player opens a video from a small read-only FUSE folder in the
//! session; reading past what has come waits until it comes. Nothing listens
//! on a port, and the player is still the one Pardus has for the file.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::os::unix::fs::{FileExt as _, MetadataExt as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, UNIX_EPOCH};

use fuser::{
    BackgroundSession, Config, Errno, FileAttr, FileHandle, FileType, Filesystem, FopenFlags,
    Generation, INodeNo, LockOwner, MountOption, OpenFlags, ReplyAttr, ReplyData, ReplyDirectory,
    ReplyEmpty, ReplyEntry, ReplyOpen, Request, RequestId,
};

/// A file that has not grown for so long will not: its reader gets the end.
const PATIENCE: Duration = Duration::from_mins(2);
/// How often a waiting reader looks again.
const LOOK: Duration = Duration::from_millis(40);
/// Players look at the end of a file before they play its start (VLC reads the
/// last byte of a video; measured 2026-12-23). So much of the end is answered
/// with zeros while it is still more than `FAR` away; nobody watches it yet.
const END: u64 = 64 << 10;
const FAR: u64 = 256 << 10;
/// Nothing about a growing file may be remembered.
const TTL: Duration = Duration::ZERO;

/// One file on its way to the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Growing {
    /// Where its bytes come in.
    pub coming: PathBuf,
    /// Where it is once it is whole; its name is the one the player sees.
    pub whole: PathBuf,
    /// Its size, or the best guess until it is whole.
    pub size: u64,
}

impl Growing {
    fn name(&self) -> &OsStr {
        self.whole.file_name().unwrap_or_default()
    }

    fn open(&self) -> io::Result<File> {
        File::open(&self.coming).or_else(|_| File::open(&self.whole))
    }

    /// Whether nothing more will come: it is whole, or given up.
    fn ended(&self) -> bool {
        matches!(std::fs::exists(&self.coming), Ok(false))
    }

    fn attr(&self, ino: INodeNo) -> FileAttr {
        let ended = self.ended();
        let meta = self.open().and_then(|f| f.metadata()).ok();
        let have = meta.as_ref().map_or(0, std::fs::Metadata::len);
        let mtime = meta.and_then(|m| m.modified().ok()).unwrap_or(UNIX_EPOCH);
        let size = if ended { have } else { self.size.max(have) };
        attr(ino, FileType::RegularFile, 0o444, size, mtime)
    }
}

fn attr(
    ino: INodeNo,
    kind: FileType,
    perm: u16,
    size: u64,
    mtime: std::time::SystemTime,
) -> FileAttr {
    // The session's own user: only that user can look into the folder.
    let (uid, gid) = std::fs::metadata("/proc/self").map_or((0, 0), |m| (m.uid(), m.gid()));
    FileAttr {
        ino,
        size,
        blocks: size.div_ceil(512),
        atime: mtime,
        mtime,
        ctime: mtime,
        crtime: mtime,
        kind,
        perm,
        nlink: 1,
        uid,
        gid,
        rdev: 0,
        blksize: 1 << 16,
        flags: 0,
    }
}

#[derive(Default)]
struct Files {
    /// By inode number.
    known: HashMap<u64, Growing>,
    open: HashMap<u64, (Growing, Arc<File>)>,
    last: u64,
}

impl Files {
    fn next(&mut self) -> u64 {
        self.last += 1;
        // 1 is the folder.
        self.last + 1
    }
}

type Shared<T> = Arc<Mutex<T>>;

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The folder in the session with the files that are arriving.
pub struct Folder {
    dir: PathBuf,
    files: Shared<Files>,
    _session: BackgroundSession,
}

impl Folder {
    /// # Errors
    /// The folder cannot be made or FUSE is not there; files then open once
    /// they are whole.
    pub fn mount(dir: &Path) -> io::Result<Self> {
        // An agent that was killed leaves its folder behind, dead.
        let _ = std::process::Command::new("fusermount3")
            .args(["-u", "-z", "-q"])
            .arg(dir)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        std::fs::create_dir_all(dir)?;
        let files = Shared::<Files>::default();
        let mut config = Config::default();
        config.mount_options = vec![
            MountOption::RO,
            MountOption::NoDev,
            MountOption::NoSuid,
            MountOption::NoExec,
            MountOption::FSName("tahtapilot".into()),
        ];
        let reader = Reader {
            files: Arc::clone(&files),
            interrupted: Shared::default(),
        };
        Ok(Self {
            dir: dir.to_owned(),
            files,
            _session: fuser::spawn_mount(reader, dir, &config)?,
        })
    }

    /// Puts a file into the folder; the path a program can open.
    #[must_use]
    pub fn add(&self, file: Growing) -> PathBuf {
        let path = self.dir.join(file.name());
        let mut files = lock(&self.files);
        // The older ones stay: a player may still hold one and ask about it.
        if !files.known.values().any(|known| *known == file) {
            let ino = files.next();
            files.known.insert(ino, file);
        }
        path
    }
}

struct Reader {
    files: Shared<Files>,
    interrupted: Shared<HashSet<u64>>,
}

/// Reads at `offset`, waiting for bytes that have not come yet; empty at the
/// end of the file, `None` when the program stopped waiting.
fn read(
    file: &Growing,
    data: &File,
    offset: u64,
    buf: &mut [u8],
    stopped: impl Fn() -> bool,
) -> io::Result<Option<usize>> {
    let (mut have, mut grew) = (0, Instant::now());
    loop {
        // Asked before the read: what came in between is not missed.
        let ended = file.ended();
        let n = data.read_at(buf, offset)?;
        if n > 0 || ended || offset >= file.size {
            return Ok(Some(n));
        }
        if stopped() {
            return Ok(None);
        }
        let now = data.metadata()?.len();
        if offset + END >= file.size && offset > now + FAR {
            let rest = usize::try_from(file.size - offset).unwrap_or(0);
            let n = rest.min(buf.len());
            buf[..n].fill(0);
            return Ok(Some(n));
        }
        if now != have {
            (have, grew) = (now, Instant::now());
        } else if grew.elapsed() > PATIENCE {
            return Ok(Some(0));
        }
        std::thread::sleep(LOOK);
    }
}

impl Filesystem for Reader {
    fn lookup(&self, _: &Request, parent: INodeNo, name: &OsStr, reply: ReplyEntry) {
        let files = lock(&self.files);
        let found = files.known.iter().find(|(_, file)| file.name() == name);
        match found {
            Some((ino, file)) if parent == INodeNo::ROOT => {
                reply.entry(&TTL, &file.attr(INodeNo(*ino)), Generation(0));
            }
            _ => reply.error(Errno::ENOENT),
        }
    }

    fn getattr(&self, _: &Request, ino: INodeNo, fh: Option<FileHandle>, reply: ReplyAttr) {
        if ino == INodeNo::ROOT {
            return reply.attr(&TTL, &attr(ino, FileType::Directory, 0o500, 0, UNIX_EPOCH));
        }
        let files = lock(&self.files);
        let held = fh
            .and_then(|fh| files.open.get(&fh.0))
            .map(|(file, _)| file);
        match held.or_else(|| files.known.get(&ino.0)) {
            Some(file) => reply.attr(&TTL, &file.attr(ino)),
            None => reply.error(Errno::ENOENT),
        }
    }

    fn open(&self, _: &Request, ino: INodeNo, _: OpenFlags, _: bool, reply: ReplyOpen) {
        let mut files = lock(&self.files);
        let Some(file) = files.known.get(&ino.0).cloned() else {
            return reply.error(Errno::ENOENT);
        };
        match file.open() {
            Ok(data) => {
                let fh = files.next();
                files.open.insert(fh, (file, Arc::new(data)));
                // Direct: the kernel neither remembers the size nor reads ahead.
                reply.opened(FileHandle(fh), FopenFlags::FOPEN_DIRECT_IO);
            }
            Err(_) => reply.error(Errno::EIO),
        }
    }

    fn read(
        &self,
        req: &Request,
        _: INodeNo,
        fh: FileHandle,
        offset: u64,
        size: u32,
        _: OpenFlags,
        _: Option<LockOwner>,
        reply: ReplyData,
    ) {
        let Some((file, data)) = lock(&self.files).open.get(&fh.0).cloned() else {
            return reply.error(Errno::EBADF);
        };
        let mut buf = vec![0; usize::try_from(size).unwrap_or(0)];
        if let Ok(n @ 1..) = data.read_at(&mut buf, offset) {
            return reply.data(&buf[..n]);
        }
        // It waits on a thread of its own: others go on reading, and an
        // interrupt gets through.
        let (id, interrupted) = (req.request_id().0, Arc::clone(&self.interrupted));
        std::thread::spawn(move || {
            let stopped = || lock(&interrupted).contains(&id);
            let got = read(&file, &data, offset, &mut buf, stopped);
            lock(&interrupted).remove(&id);
            match got {
                Ok(Some(n)) => reply.data(&buf[..n]),
                Ok(None) => reply.error(Errno::EINTR),
                Err(_) => reply.error(Errno::EIO),
            }
        });
    }

    fn interrupt(&self, _: &Request, id: RequestId) -> Result<(), Errno> {
        lock(&self.interrupted).insert(id.0);
        Ok(())
    }

    fn release(
        &self,
        _: &Request,
        _: INodeNo,
        fh: FileHandle,
        _: OpenFlags,
        _: Option<LockOwner>,
        _: bool,
        reply: ReplyEmpty,
    ) {
        lock(&self.files).open.remove(&fh.0);
        reply.ok();
    }

    fn readdir(
        &self,
        _: &Request,
        _: INodeNo,
        _: FileHandle,
        offset: u64,
        mut reply: ReplyDirectory,
    ) {
        let files = lock(&self.files);
        let entries = files.known.iter().enumerate();
        for (i, (ino, file)) in entries.skip(usize::try_from(offset).unwrap_or(usize::MAX)) {
            let next = i as u64 + 1;
            if reply.add(INodeNo(*ino), next, FileType::RegularFile, file.name()) {
                break;
            }
        }
        reply.ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: u64 = 1 << 20;

    fn growing(dir: &Path) -> Growing {
        let file = Growing {
            coming: dir.join("part"),
            whole: dir.join("film.mp4"),
            size: SIZE,
        };
        std::fs::write(&file.coming, b"abc").unwrap();
        file
    }

    fn at(file: &Growing, data: &File, offset: u64) -> Option<Vec<u8>> {
        let mut buf = [1; 8];
        let n = read(file, data, offset, &mut buf, || false).unwrap()?;
        Some(buf[..n].to_vec())
    }

    #[test]
    fn a_read_waits_for_what_has_not_come() {
        use std::io::Write as _;
        let dir = tempfile::tempdir().unwrap();
        let file = growing(dir.path());
        let data = file.open().unwrap();
        assert_eq!(at(&file, &data, 1).unwrap(), b"bc");
        std::thread::scope(|scope| {
            let reader = scope.spawn(|| at(&file, &data, 3));
            std::thread::sleep(LOOK * 3);
            assert!(!reader.is_finished());
            let mut more = File::options().append(true).open(&file.coming).unwrap();
            more.write_all(b"de").unwrap();
            assert_eq!(reader.join().unwrap().unwrap(), b"de");
        });
        // The program closed the file meanwhile.
        assert_eq!(read(&file, &data, 5, &mut [0; 8], || true).unwrap(), None);
    }

    #[test]
    fn a_look_at_the_far_end_does_not_wait() {
        let dir = tempfile::tempdir().unwrap();
        let file = growing(dir.path());
        let data = file.open().unwrap();
        assert_eq!(at(&file, &data, SIZE - 1).unwrap(), [0]);
        assert_eq!(at(&file, &data, SIZE - 100).unwrap(), [0; 8]);
        assert_eq!(at(&file, &data, SIZE).unwrap(), b"");
        // Close to what has come, the player is really there: it waits.
        let near = File::options().write(true).open(&file.coming).unwrap();
        near.set_len(SIZE - 100).unwrap();
        let stop = || true;
        let got = read(&file, &data, SIZE - 100, &mut [0; 8], stop).unwrap();
        assert_eq!(got, None);
    }

    #[test]
    fn a_whole_file_ends_where_it_ends() {
        let dir = tempfile::tempdir().unwrap();
        let file = growing(dir.path());
        let data = file.open().unwrap();
        assert_eq!(file.attr(INodeNo(2)).size, SIZE);
        std::fs::rename(&file.coming, &file.whole).unwrap();
        assert_eq!(at(&file, &data, 0).unwrap(), b"abc");
        assert_eq!(at(&file, &data, 3).unwrap(), b"");
        assert_eq!(file.attr(INodeNo(2)).size, 3);
        assert!(file.open().is_ok());
    }
}
