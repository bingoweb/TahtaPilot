//! Files on their way from a phone to its board (docs/PROTOCOL.md §10). The
//! phone gets an address for one file, sends the file there
//! (`PUT /v1/transfer/{ticket}`), and the board fetches it. The server keeps
//! it for a school day, so that the same file need not be sent twice.

use std::{
    collections::HashMap,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, SystemTime},
};

use http_body_util::BodyExt as _;
use hyper::{Request, StatusCode, body::Incoming, header};
use rusqlite::Connection;
use serde_json::json;
use sha2::{Digest as _, Sha256};
use tokio::{fs, io::AsyncWriteExt as _};

use crate::{
    App,
    board::is_id,
    http::{self, Reply, error},
    queue::{self, NotQueued},
    token,
};

mod film;
mod pieces;

pub use pieces::stream;

/// 90 MB: Cloudflare takes at most 100 in one request.
pub const MAX_FILE: u64 = 90 << 20;
const MAX_BOARD: u64 = 300 << 20;
const MAX_TOTAL: u64 = 1 << 30;
const KEPT: Duration = Duration::from_hours(8);
/// A younger file is never removed to make room for another.
const SAFE: Duration = Duration::from_mins(15);
const TICKET: Duration = Duration::from_mins(5);
/// A sender that brings nothing for so long is given up.
const SILENT_LIMIT: Duration = Duration::from_mins(1);
/// What a file shows of its kind is in its first bytes.
const HEAD: usize = 512;

const KINDS: [&str; 24] = [
    "pdf", "docx", "doc", "odt", "rtf", "txt", "pptx", "ppt", "ppsx", "odp", "xlsx", "xls", "ods",
    "jpg", "png", "webp", "gif", "mp4", "webm", "mov", "mp3", "m4a", "wav", "ogg",
];

pub fn is_kind(ext: &str) -> bool {
    KINDS.contains(&ext)
}

/// A file for a board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub board: String,
    pub id: String,
    pub ext: String,
    pub size: u64,
    pub sha256: String,
    /// Of a video that can be played while it comes.
    pub duration: Option<u64>,
}

impl File {
    /// `None` when no such file may be sent.
    pub fn new(board: &str, ext: &str, size: u64, sha256: &str) -> Option<Self> {
        let hash = sha256.len() == 64
            && sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        (is_kind(ext) && (1..=MAX_FILE).contains(&size) && hash).then(|| Self {
            board: board.to_owned(),
            id: token(),
            ext: ext.to_owned(),
            size,
            sha256: sha256.to_owned(),
            duration: None,
        })
    }

    fn folder(&self) -> &str {
        folder(&self.board)
    }
}

/// The board's folder has only the start of its id as a name.
fn folder(board: &str) -> &str {
    board.get(..16).unwrap_or(board)
}

#[derive(Debug)]
pub enum Offer {
    /// The server still has this very file.
    Kept(File),
    /// The file may be sent to this ticket's address.
    Ticket { token: String, id: String },
}

pub struct Spool {
    dir: PathBuf,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    files: HashMap<String, (File, SystemTime)>,
    /// By ticket: who may send, what, and until when.
    tickets: HashMap<String, (String, File, SystemTime)>,
    /// By device: the file it is sending at the moment.
    coming: HashMap<String, File>,
    /// By ticket: what comes in pieces.
    arriving: HashMap<String, pieces::Arriving>,
    /// By ticket: what came in pieces, for a last answer that was lost.
    finished: HashMap<String, pieces::Finished>,
    /// By ticket: films made while they are sent.
    films: HashMap<String, Arc<film::Film>>,
}

impl State {
    /// How much there is, or will be: of everyone, and of one board.
    fn taken(&self, board: &str) -> (u64, u64) {
        let files = self.files.values().map(|(file, _)| file);
        let tickets = self.tickets.values().map(|(_, file, _)| file);
        let passing: u64 = self.films.values().map(|film| film.held()).sum();
        files
            .chain(tickets)
            .chain(self.coming.values())
            .chain(self.arriving.values().map(|a| &a.file))
            .fold((passing, 0), |(all, own), file| {
                let ours = file.folder() == folder(board);
                (all + file.size, own + if ours { file.size } else { 0 })
            })
    }

    fn remove(&mut self, dir: &Path, id: &str) {
        let Some((file, _)) = self.files.get(id) else {
            return;
        };
        match std::fs::remove_file(path_in(dir, file)) {
            Err(e) if e.kind() != ErrorKind::NotFound => eprintln!("spool {id}: {e}"),
            _ => drop(self.files.remove(id)),
        }
    }

    /// Removes what is too old, then the oldest until `room` more fits.
    fn sweep(&mut self, dir: &Path, room: u64, now: SystemTime) {
        self.tickets.retain(|_, (_, _, until)| now < *until);
        self.arriving.retain(|_, a| !a.is_abandoned(now));
        self.finished.retain(|_, f| now < f.until);
        self.films.retain(|_, f| !f.is_over(now));
        let mut by_age: Vec<(SystemTime, String)> = self
            .files
            .iter()
            .map(|(id, (_, since))| (*since, id.clone()))
            .collect();
        by_age.sort_unstable();
        for (since, id) in by_age {
            let age = now.duration_since(since).unwrap_or_default();
            if age >= KEPT || (age >= SAFE && self.taken("").0 + room > MAX_TOTAL) {
                self.remove(dir, &id);
            }
        }
    }

    /// Whether `file` fits into its board's share, for which that board's
    /// oldest files are removed, but no fresh one, and none at all when it
    /// would not fit even so.
    fn fits_its_board(&mut self, dir: &Path, file: &File, now: SystemTime) -> bool {
        let (mut all, mut own) = self.taken(&file.board);
        for (kept, since) in self.files.values() {
            if now.duration_since(*since).unwrap_or_default() >= SAFE {
                all -= kept.size;
                if kept.folder() == file.folder() {
                    own -= kept.size;
                }
            }
        }
        if own + file.size > MAX_BOARD || all + file.size > MAX_TOTAL {
            return false;
        }
        while self.taken(&file.board).1 + file.size > MAX_BOARD {
            let old = self.files.iter().filter(|(_, (kept, since))| {
                kept.folder() == file.folder()
                    && now.duration_since(*since).unwrap_or_default() >= SAFE
            });
            let Some(id) = old.min_by_key(|(_, (_, since))| *since).map(|(id, _)| id) else {
                return false;
            };
            let id = id.clone();
            self.remove(dir, &id);
            if self.files.contains_key(&id) {
                return false;
            }
        }
        true
    }
}

fn path_in(dir: &Path, file: &File) -> PathBuf {
    dir.join(file.folder())
        .join(format!("{}.{}", file.id, file.ext))
}

impl Spool {
    /// Finds again what a server before this one has kept.
    pub fn open(dir: PathBuf) -> std::io::Result<Self> {
        create_private(&dir)?;
        let mut state = State::default();
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if Path::new(&name).extension().is_some_and(|e| e == "part") {
                let _ = std::fs::remove_file(entry.path());
            } else if entry.file_type()?.is_dir() && name.len() == 16 {
                for (file, since) in kept(&entry.path(), &name)? {
                    state.files.insert(file.id.clone(), (file, since));
                }
            }
        }
        state.sweep(&dir, 0, SystemTime::now());
        Ok(Self {
            dir,
            state: Mutex::new(state),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("no holder panics")
    }

    pub fn sweep(&self) {
        self.state().sweep(&self.dir, 0, SystemTime::now());
    }

    /// `None` when there is no room for the file.
    pub fn offer(&self, device: &str, file: File) -> Option<Offer> {
        self.offer_at(device, file, SystemTime::now())
    }

    fn offer_at(&self, device: &str, file: File, now: SystemTime) -> Option<Offer> {
        let mut state = self.state();
        state.sweep(&self.dir, 0, now);
        let same = state.files.values().find(|(kept, _)| {
            kept.folder() == file.folder() && kept.ext == file.ext && kept.sha256 == file.sha256
        });
        if let Some((same, _)) = same {
            let same = same.clone();
            return Some(Offer::Kept(File {
                board: file.board,
                ..same
            }));
        }
        if !state.fits_its_board(&self.dir, &file, now) {
            return None;
        }
        state.sweep(&self.dir, file.size, now);
        if state.taken("").0 + file.size > MAX_TOTAL {
            return None;
        }
        let (token, id) = (token(), file.id.clone());
        let ticket = (device.to_owned(), file, now + TICKET);
        state.tickets.insert(token.clone(), ticket);
        Some(Offer::Ticket { token, id })
    }

    /// Takes a ticket; `Err` says why not.
    fn start(&self, token: &str) -> Result<Coming<'_>, (StatusCode, &'static str)> {
        let gone = (StatusCode::GONE, "ticket_gone");
        let mut state = self.state();
        state.sweep(&self.dir, 0, SystemTime::now());
        let (device, ..) = state.tickets.get(token).ok_or(gone)?;
        if state.coming.contains_key(device) {
            return Err((StatusCode::TOO_MANY_REQUESTS, "busy"));
        }
        let (device, file, _) = state.tickets.remove(token).ok_or(gone)?;
        state.give_up(&device);
        state.coming.insert(device.clone(), file.clone());
        drop(state);
        Ok(Coming {
            spool: self,
            device,
            file,
        })
    }

    /// Where a board's file is, as long as it is kept.
    pub fn find(&self, board: &str, id: &str) -> Option<PathBuf> {
        let state = self.state();
        let (file, since) = state.files.get(id)?;
        let young = since.elapsed().unwrap_or_default() < KEPT;
        (young && file.folder() == folder(board)).then(|| path_in(&self.dir, file))
    }
}

fn create_private(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    std::fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    Ok(())
}

/// The files in one board's folder.
fn kept(dir: &Path, board: &str) -> std::io::Result<Vec<(File, SystemTime)>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let (Ok(name), meta) = (entry.file_name().into_string(), entry.metadata()?) else {
            continue;
        };
        let Some((id, ext)) = name.split_once('.') else {
            continue;
        };
        if !meta.is_file() || !is_id(id) || !is_kind(ext) {
            continue;
        }
        let file = File {
            board: board.to_owned(),
            id: id.to_owned(),
            ext: ext.to_owned(),
            size: meta.len(),
            sha256: pieces::hash(&entry.path())?,
            duration: None,
        };
        found.push((file, meta.modified()?));
    }
    Ok(found)
}

/// A file that a device is sending; the device may send the next one when
/// this is dropped.
struct Coming<'a> {
    spool: &'a Spool,
    device: String,
    file: File,
}

impl Coming<'_> {
    /// Keeps the file that has come into `part`.
    fn keep(&self, part: &Path) -> std::io::Result<()> {
        let mut state = self.spool.state();
        let to = path_in(&self.spool.dir, &self.file);
        if let Some(dir) = to.parent() {
            create_private(dir)?;
        }
        std::fs::rename(part, to)?;
        state.coming.remove(&self.device);
        let kept = (self.file.clone(), SystemTime::now());
        state.files.insert(self.file.id.clone(), kept);
        Ok(())
    }
}

impl Drop for Coming<'_> {
    fn drop(&mut self) {
        let mut state = self.spool.state();
        let coming = state.coming.get(&self.device);
        if coming.is_some_and(|file| file.id == self.file.id) {
            state.coming.remove(&self.device);
        }
    }
}

/// A file that has not come whole; it is removed unless it was kept.
#[derive(Debug)]
struct Part(PathBuf);

impl Drop for Part {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Why a file did not come.
enum Cut {
    /// The sender stopped, or the network.
    Short,
    TooBig,
    /// Its first bytes are of another kind than its name.
    Kind,
    Disk(std::io::Error),
}

impl From<std::io::Error> for Cut {
    fn from(e: std::io::Error) -> Self {
        Self::Disk(e)
    }
}

/// Writes a request's body into `part`; returns its size and its SHA-256.
async fn receive(
    body: &mut Incoming,
    part: &Part,
    ext: &str,
    max: u64,
) -> Result<(u64, String), Cut> {
    let mut file = fs::File::create(&part.0).await?;
    let (mut head, mut hash, mut size) = (Vec::with_capacity(HEAD), Sha256::new(), 0);
    loop {
        let frame = tokio::time::timeout(SILENT_LIMIT, body.frame()).await;
        let data = match frame {
            Ok(Some(Ok(frame))) => frame.into_data().unwrap_or_default(),
            Ok(None) => break,
            Ok(Some(Err(_))) | Err(_) => return Err(Cut::Short),
        };
        size += data.len() as u64;
        if size > max {
            return Err(Cut::TooBig);
        }
        if head.len() < HEAD {
            head.extend(data.iter().take(HEAD - head.len()));
            if head.len() == HEAD && !looks_like(ext, &head) {
                return Err(Cut::Kind);
            }
        }
        hash.update(&data);
        file.write_all(&data).await?;
    }
    if head.len() < HEAD && size > 0 && !looks_like(ext, &head) {
        return Err(Cut::Kind);
    }
    // Without it a last write that failed would stay unnoticed.
    file.flush().await?;
    Ok((size, tp_protocol::hex_lower(&hash.finalize())))
}

fn part(spool: &Spool) -> Part {
    Part(spool.dir.join(format!("{}.part", token())))
}

fn disk(e: &std::io::Error) -> hyper::Response<http::Body> {
    eprintln!("spool: {e}");
    http::internal()
}

/// `PUT /v1/transfer/{ticket}`: the phone sends its file.
pub async fn transfer(app: &Arc<App>, req: &mut Request<Incoming>, ticket: &str) -> Reply {
    if let Some(film) = app.spool.film_at(ticket) {
        return film::piece(app, req, ticket, film).await;
    }
    match http::params(req.uri(), "piece").as_slice() {
        [] => {}
        [index] => return pieces::piece(app, req, ticket, index).await,
        _ => return Err(http::bad_request()),
    }
    let coming = app
        .spool
        .start(ticket)
        .map_err(|(status, code)| error(status, code))?;
    let file = &coming.file;
    let length = http::one(req.headers(), header::CONTENT_LENGTH.as_str());
    if length.and_then(|l| l.parse().ok()) != Some(file.size) {
        return Err(http::bad_request());
    }
    let part = part(&app.spool);
    let checksum = || error(StatusCode::UNPROCESSABLE_ENTITY, "checksum");
    let got = receive(req.body_mut(), &part, &file.ext, file.size).await;
    let (size, sha256) = got.map_err(|cut| match cut {
        Cut::Kind => error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_type"),
        Cut::Short | Cut::TooBig => checksum(),
        Cut::Disk(e) => disk(&e),
    })?;
    if size != file.size || sha256 != file.sha256 {
        return Err(checksum());
    }
    coming.keep(&part.0).map_err(|e| disk(&e))?;
    told(app, file.clone()).await
}

/// The same for a file from the lab: it comes without an announcement.
pub async fn from_lab(
    app: &Arc<App>,
    req: &mut Request<Incoming>,
    board: &str,
    ext: &str,
) -> Reply {
    let part = part(&app.spool);
    let got = receive(req.body_mut(), &part, ext, MAX_FILE).await;
    let (size, sha256) = got.map_err(|cut| match cut {
        Cut::Kind => error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_type"),
        Cut::TooBig => error(StatusCode::PAYLOAD_TOO_LARGE, "bad_request"),
        Cut::Short => http::bad_request(),
        Cut::Disk(e) => disk(&e),
    })?;
    let file = File::new(board, ext, size, &sha256).ok_or_else(http::bad_request)?;
    let full = || error(StatusCode::INSUFFICIENT_STORAGE, "spool_full");
    // A sender of its own each time: two files may come at once.
    match app.spool.offer(&token(), file).ok_or_else(full)? {
        Offer::Kept(file) => told(app, file).await,
        Offer::Ticket { token, .. } => {
            let coming = app
                .spool
                .start(&token)
                .map_err(|(status, code)| error(status, code))?;
            coming.keep(&part.0).map_err(|e| disk(&e))?;
            told(app, coming.file.clone()).await
        }
    }
}

/// Tells the board of the file, then the sender.
async fn told(app: &Arc<App>, file: File) -> Reply {
    app.db(move |app, conn| {
        Ok(match announce(app, conn, &file) {
            Ok(()) => http::json(StatusCode::CREATED, &json!({ "materialId": file.id })),
            Err(_) => http::internal(),
        })
    })
    .await
}

pub fn announce(app: &App, conn: &mut Connection, file: &File) -> Result<(), NotQueued> {
    let incoming = json!({
        "materialId": file.id, "ext": file.ext, "size": file.size, "sha256": file.sha256,
    });
    queue::tell(app, conn, &file.board, "system.incoming", &incoming)
}

/// Whether a file that begins like this can be what its name says.
fn looks_like(ext: &str, head: &[u8]) -> bool {
    let at = |from: usize, want: &[u8]| head.get(from..).is_some_and(|h| h.starts_with(want));
    match ext {
        "pdf" => at(0, b"%PDF-"),
        "jpg" => at(0, &[0xff, 0xd8, 0xff]),
        "png" => at(0, b"\x89PNG\r\n\x1a\n"),
        "webp" => at(0, b"RIFF") && at(8, b"WEBP"),
        "gif" => at(0, b"GIF87a") || at(0, b"GIF89a"),
        "docx" | "pptx" | "ppsx" | "xlsx" | "odt" | "odp" | "ods" => at(0, b"PK\x03\x04"),
        "doc" | "ppt" | "xls" => at(0, &[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]),
        "rtf" => at(0, b"{\\rtf"),
        "txt" => {
            // The end of `head` may have cut the last character in half.
            let text = std::str::from_utf8(head);
            !head.contains(&0)
                && text.map_or_else(|e| head.len() == HEAD && e.error_len().is_none(), |_| true)
        }
        "mp4" | "m4a" => at(4, b"ftyp"),
        "mov" => [b"ftyp", b"moov", b"mdat", b"wide", b"free", b"skip"]
            .iter()
            .any(|kind| at(4, *kind)),
        "webm" => at(0, &[0x1a, 0x45, 0xdf, 0xa3]),
        "mp3" => at(0, b"ID3") || matches!(head, [0xff, second, ..] if second & 0xe0 == 0xe0),
        "wav" => at(0, b"RIFF") && at(8, b"WAVE"),
        "ogg" => at(0, b"OggS"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(board: &str, size: u64, hash: char) -> File {
        File::new(board, "pdf", size, &hash.to_string().repeat(64)).unwrap()
    }

    fn ticket(spool: &Spool, device: &str, file: File, now: SystemTime) -> Option<String> {
        match spool.offer_at(device, file, now)? {
            Offer::Ticket { token, .. } => Some(token),
            Offer::Kept(_) => None,
        }
    }

    /// Sends a file of `size` that takes no room on this disk.
    fn bring(spool: &Spool, file: File) -> String {
        let id = file.id.clone();
        let token = ticket(spool, &id, file, SystemTime::now()).unwrap();
        let coming = spool.start(&token).unwrap();
        let part = part(spool);
        std::fs::write(&part.0, "x").unwrap();
        coming.keep(&part.0).unwrap();
        id
    }

    const BOARD: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn only_lesson_files_of_a_fair_size_are_taken() {
        let hash = "a".repeat(64);
        assert!(File::new(BOARD, "pdf", MAX_FILE, &hash).is_some());
        for (ext, size, hash) in [
            ("pdf", 0, hash.as_str()),
            ("pdf", MAX_FILE + 1, &hash),
            ("exe", 1, &hash),
            ("PDF", 1, &hash),
            ("pdf", 1, &"A".repeat(64)),
            ("pdf", 1, "a"),
        ] {
            assert_eq!(File::new(BOARD, ext, size, hash), None, "{ext} {size}");
        }
    }

    #[test]
    fn a_ticket_is_for_one_file_and_for_five_minutes() {
        let dir = tempfile::tempdir().unwrap();
        let spool = Spool::open(dir.path().into()).unwrap();
        let now = SystemTime::now();
        let late = ticket(&spool, "a", file(BOARD, 1, 'a'), now - TICKET).unwrap();
        assert_eq!(spool.start(&late).err().unwrap().1, "ticket_gone");
        let first = ticket(&spool, "a", file(BOARD, 1, 'a'), now).unwrap();
        let second = ticket(&spool, "a", file(BOARD, 1, 'b'), now).unwrap();
        let coming = spool.start(&first).unwrap();
        assert_eq!(spool.start(&first).err().unwrap().1, "ticket_gone");
        assert_eq!(spool.start(&second).err().unwrap().1, "busy");
        drop(coming);
        assert!(spool.start(&second).is_ok());
    }

    #[test]
    fn the_same_file_is_not_sent_twice_and_outlives_the_server() {
        let dir = tempfile::tempdir().unwrap();
        let spool = Spool::open(dir.path().into()).unwrap();
        let hash = tp_protocol::sha256_hex(b"x");
        let sent = File::new(BOARD, "pdf", 1, &hash).unwrap();
        let id = bring(&spool, sent.clone());
        std::fs::write(dir.path().join("left.part"), "half").unwrap();
        drop(spool);
        let spool = Spool::open(dir.path().into()).unwrap();
        assert!(!dir.path().join("left.part").exists());
        let again = File::new(BOARD, "pdf", 1, &hash).unwrap();
        let Some(Offer::Kept(kept)) = spool.offer("b", again) else {
            panic!("asked for the file again");
        };
        assert_eq!(kept, sent);
        assert!(spool.find(BOARD, &id).unwrap().exists());
        // Another board neither has it nor may fetch it.
        let other = "f".repeat(64);
        assert_eq!(spool.find(&other, &id), None);
        let theirs = File::new(&other, "pdf", 1, &hash).unwrap();
        std::assert_matches!(spool.offer("b", theirs), Some(Offer::Ticket { .. }));
    }

    #[test]
    fn what_comes_in_pieces_takes_room_until_it_is_given_up() {
        let dir = tempfile::tempdir().unwrap();
        let spool = Spool::open(dir.path().into()).unwrap();
        let now = SystemTime::now();
        let token = ticket(&spool, "a", file(BOARD, MAX_FILE, 'a'), now).unwrap();
        assert!(spool.place(&token).is_ok());
        let parts = || std::fs::read_dir(dir.path()).unwrap().count();
        let mut state = spool.state();
        assert_eq!(state.taken(BOARD), (MAX_FILE, MAX_FILE));
        state.sweep(&spool.dir, 0, now + TICKET - Duration::from_secs(5));
        assert_eq!((state.arriving.len(), parts()), (1, 1));
        state.sweep(&spool.dir, 0, now + TICKET + Duration::from_secs(5));
        assert_eq!((state.taken(BOARD), parts()), ((0, 0), 0));
    }

    #[test]
    fn the_last_piece_again_tells_a_board_that_was_not_told() {
        let dir = tempfile::tempdir().unwrap();
        let spool = Spool::open(dir.path().into()).unwrap();
        let sent = File::new(BOARD, "pdf", 1, &tp_protocol::sha256_hex(b"x")).unwrap();
        let token = ticket(&spool, "a", sent.clone(), SystemTime::now()).unwrap();
        let Ok(pieces::Place::In(_, part)) = spool.place(&token) else {
            panic!("no place");
        };
        std::fs::write(&part.0, "x").unwrap();
        assert!(spool.finish(&token, &sent, &part.0).unwrap());
        std::assert_matches!(spool.place(&token), Ok(pieces::Place::Done(_, false)));
        spool.was_told(&token);
        std::assert_matches!(spool.place(&token), Ok(pieces::Place::Done(_, true)));
    }

    #[test]
    fn a_school_day_later_the_file_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        let spool = Spool::open(dir.path().into()).unwrap();
        let id = bring(&spool, file(BOARD, 1, 'a'));
        let path = spool.find(BOARD, &id).unwrap();
        let mut state = spool.state();
        let now = SystemTime::now();
        state.sweep(&spool.dir, 0, now + KEPT - Duration::from_secs(5));
        assert!(path.exists());
        state.sweep(&spool.dir, 0, now + KEPT);
        assert!(!path.exists() && state.files.is_empty());
    }

    #[test]
    fn one_board_cannot_fill_the_server() {
        let dir = tempfile::tempdir().unwrap();
        let spool = Spool::open(dir.path().into()).unwrap();
        let now = SystemTime::now();
        // Tickets count from the moment they are given.
        for hash in ['a', 'b', 'c'] {
            assert!(ticket(&spool, "a", file(BOARD, MAX_FILE, hash), now).is_some());
        }
        let left = MAX_BOARD - 3 * MAX_FILE;
        assert!(ticket(&spool, "a", file(BOARD, left + 1, 'd'), now).is_none());
        assert!(ticket(&spool, "a", file(BOARD, left, 'd'), now).is_some());
    }

    #[test]
    fn a_board_that_is_full_loses_its_own_oldest_file() {
        let dir = tempfile::tempdir().unwrap();
        let spool = Spool::open(dir.path().into()).unwrap();
        let other = BOARD.chars().rev().collect::<String>();
        let elsewhere = bring(&spool, file(&other, MAX_FILE, 'a'));
        let ids = ['a', 'b', 'c'].map(|hash| bring(&spool, file(BOARD, MAX_FILE, hash)));
        let now = SystemTime::now();
        // Its files are fresh: the board may still be fetching them.
        assert!(ticket(&spool, "a", file(BOARD, MAX_FILE, 'd'), now).is_none());
        assert_eq!(spool.state().files.len(), 4);
        let later = now + SAFE;
        assert!(ticket(&spool, "a", file(BOARD, MAX_FILE, 'd'), later).is_some());
        let state = spool.state();
        assert_eq!(state.files.len(), 3);
        assert!(!state.files.contains_key(&ids[0]));
        assert!(state.files.contains_key(&elsewhere));
    }

    #[test]
    fn no_file_is_lost_for_one_that_still_does_not_fit() {
        let dir = tempfile::tempdir().unwrap();
        let spool = Spool::open(dir.path().into()).unwrap();
        let old = bring(&spool, file(BOARD, 20 << 20, 'a'));
        for hash in ['b', 'c', 'd'] {
            bring(&spool, file(BOARD, MAX_FILE, hash));
        }
        let now = SystemTime::now();
        let long_ago = now.checked_sub(SAFE).unwrap();
        spool.state().files.get_mut(&old).unwrap().1 = long_ago;
        assert!(ticket(&spool, "a", file(BOARD, MAX_FILE, 'e'), now).is_none());
        assert_eq!(spool.state().files.len(), 4);
    }

    #[test]
    fn the_oldest_files_make_room_but_never_fresh_ones() {
        let dir = tempfile::tempdir().unwrap();
        let spool = Spool::open(dir.path().into()).unwrap();
        let mut ids = Vec::new();
        for n in 0..11_u64 {
            let board = format!("{n:064x}").chars().rev().collect::<String>();
            ids.push(bring(&spool, file(&board, MAX_FILE, 'a')));
        }
        let now = SystemTime::now();
        assert!(ticket(&spool, "a", file(BOARD, MAX_FILE, 'b'), now).is_none());
        assert_eq!(spool.state().files.len(), 11);
        let later = now + SAFE;
        assert!(ticket(&spool, "a", file(BOARD, MAX_FILE, 'b'), later).is_some());
        let state = spool.state();
        assert_eq!(state.files.len(), 10);
        assert!(!state.files.contains_key(&ids[0]));
    }

    #[test]
    fn files_are_what_their_name_says() {
        let half = [vec![b'a'; HEAD - 1], vec![0xc4]].concat();
        for (ext, head) in [
            ("pdf", b"%PDF-1.7".as_slice()),
            ("png", b"\x89PNG\r\n\x1a\n"),
            ("webp", b"RIFF1234WEBP"),
            ("docx", b"PK\x03\x04"),
            ("rtf", b"{\\rtf1"),
            ("txt", "ığüşöç".as_bytes()),
            ("txt", &half),
            ("mp4", b"1234ftypisom"),
            ("mov", b"1234wide"),
            ("mp3", &[0xff, 0xfb]),
            ("mp3", b"ID3"),
        ] {
            assert!(looks_like(ext, head), "{ext}");
        }
        for (ext, head) in [
            ("pdf", b"MZ".as_slice()),
            ("wav", b"RIFF1234WEBP"),
            ("txt", b"a\0b"),
            ("txt", &[b'a', 0xc4]),
            ("txt", &[b'a', 0xff, b'b']),
            ("mp3", &[0xff]),
            ("mp4", b"1234"),
            ("exe", b"MZ"),
        ] {
            assert!(!looks_like(ext, head), "{ext}");
        }
        assert!(KINDS.iter().all(|kind| !looks_like(kind, b"\0\0")));
    }
}
