//! A film the phone makes smaller while it sends it (ADR 0058). Nobody knows
//! its size before its end, so it has no announced SHA-256: the server counts
//! both while the pieces come (`PUT /v1/transfer/{ticket}?piece=N&ms=M`, the
//! last one with `&last=1`). The board fetches it at the same time, and what
//! the board has is deleted here, so a long film needs little room.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

use hyper::{Request, StatusCode, body::Incoming, header::HeaderValue};
use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use tokio::sync::watch;
use tp_protocol::v2::{MAX_DURATION_MS, MAX_FILM_BYTES};

use super::{
    HEAD, MAX_BOARD, MAX_TOTAL, SAFE, Spool, TICKET, disk, folder, looks_like, pieces, said,
};
use crate::{
    App,
    http::{self, Reply, error},
    queue::{self, NotQueued},
    token,
};

/// Every piece but the last has this size: small, for a quick start.
pub const PIECE: usize = 512 << 10;
/// The most pieces a board gets at once.
const AT_ONCE: usize = 4;
/// A board that has everything so far waits so long for more.
const WAIT: Duration = Duration::from_secs(10);
/// A board that has not asked for so long is told of the film again: its
/// service may have started anew.
const UNASKED: Duration = Duration::from_secs(30);
/// The film's time that the answer reaches.
const MS: &str = "x-tp-ms";
/// The size of a film that has ended.
const SIZE: &str = "x-tp-size";

/// How far the film is here without a gap.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Reach {
    bytes: u64,
    ms: u64,
    ended: bool,
}

struct Piece {
    len: u64,
    /// Everything before this time is in this piece or an earlier one.
    ms: u64,
}

struct Coming {
    /// Those whose bytes are here.
    pieces: BTreeMap<usize, Piece>,
    /// The first one that has not come.
    next: usize,
    /// The number of the last one, once it is known.
    last: Option<usize>,
    hash: Sha256,
    sha256: Option<String>,
    told_end: bool,
    /// When the board was told of the film, or asked for it.
    heard: Option<Instant>,
}

pub(super) struct Film {
    pub(super) device: String,
    board: String,
    id: String,
    /// The phone's guess.
    size: u64,
    duration: u64,
    /// Whether the board opens it by itself.
    open: bool,
    /// The pieces' files begin like this.
    stem: PathBuf,
    /// Bytes on the disk.
    held: AtomicU64,
    /// Unix seconds of the last sign of the phone or the board.
    touched: AtomicU64,
    whole: AtomicBool,
    coming: Mutex<Coming>,
    reach: watch::Sender<Reach>,
}

impl Drop for Film {
    fn drop(&mut self) {
        let pieces = std::mem::take(&mut self.coming().pieces);
        let paths: Vec<PathBuf> = pieces.into_keys().map(|n| self.path(n)).collect();
        let remove = move || {
            for path in paths {
                let _ = std::fs::remove_file(path);
            }
        };
        // There may be hundreds, and others wait for the spool meanwhile.
        match tokio::runtime::Handle::try_current() {
            Ok(runtime) => drop(runtime.spawn_blocking(remove)),
            Err(_) => remove(),
        }
    }
}

/// What a piece that came changed.
struct Came {
    /// The whole film's size and SHA-256.
    whole: Option<(u64, String)>,
}

impl Film {
    fn new(dir: &Path, device: &str, board: &str, size: u64, duration: u64, open: bool) -> Self {
        Self {
            device: device.to_owned(),
            board: board.to_owned(),
            id: token(),
            size,
            duration,
            open,
            stem: dir.join(token()),
            held: AtomicU64::new(0),
            touched: AtomicU64::new(seconds(SystemTime::now())),
            whole: AtomicBool::new(false),
            coming: Mutex::new(Coming {
                pieces: BTreeMap::new(),
                next: 0,
                last: None,
                hash: Sha256::new(),
                sha256: None,
                told_end: false,
                heard: None,
            }),
            reach: watch::Sender::default(),
        }
    }

    fn coming(&self) -> MutexGuard<'_, Coming> {
        self.coming.lock().expect("no holder panics")
    }

    /// `.part`: a server that starts again removes what is left of it.
    fn path(&self, n: usize) -> PathBuf {
        let mut name = self.stem.clone().into_os_string();
        name.push(format!("-{n}.part"));
        name.into()
    }

    pub(super) fn held(&self) -> u64 {
        self.held.load(Ordering::Relaxed)
    }

    pub(super) fn is_whole(&self) -> bool {
        self.whole.load(Ordering::Relaxed)
    }

    fn touch(&self) {
        let now = seconds(SystemTime::now());
        self.touched.store(now, Ordering::Relaxed);
    }

    /// Whether the board has to be told of the film now.
    fn is_unheard(&self) -> bool {
        let mut coming = self.coming();
        let unheard = coming.next > 0
            && !coming.told_end
            && coming.heard.is_none_or(|at| at.elapsed() >= UNASKED);
        if unheard {
            coming.heard = Some(Instant::now());
        }
        unheard
    }

    pub(super) fn is_over(&self, now: SystemTime) -> bool {
        // The board fetches a whole film at once, or it is not there.
        let kept = if self.is_whole() { SAFE } else { TICKET };
        seconds(now).saturating_sub(self.touched.load(Ordering::Relaxed)) >= kept.as_secs()
    }

    /// Keeps a piece; the same one may come twice.
    fn keep(&self, n: usize, ms: u64, last: bool, data: &[u8]) -> std::io::Result<Came> {
        let mut coming = self.coming();
        self.touch();
        let fits = coming.last.is_none_or(|end| n <= end);
        if fits && n >= coming.next && !coming.pieces.contains_key(&n) {
            if let Err(e) = std::fs::write(self.path(n), data) {
                let _ = std::fs::remove_file(self.path(n));
                return Err(e);
            }
            let len = data.len() as u64;
            self.held.fetch_add(len, Ordering::Relaxed);
            coming.pieces.insert(n, Piece { len, ms });
            if last {
                coming.last = Some(n);
            }
        }
        // Also for one that came before: a disk error may have stopped here.
        self.advance(&mut coming, n, data)?;
        let size = self.reach.borrow().bytes;
        let whole = coming.sha256.clone().map(|sha256| (size, sha256));
        Ok(Came { whole })
    }

    /// Counts in every piece that now follows without a gap.
    fn advance(&self, coming: &mut Coming, came: usize, data: &[u8]) -> std::io::Result<()> {
        let mut reach = *self.reach.borrow();
        let mut failed = Ok(());
        while let Some(piece) = coming.pieces.get(&coming.next) {
            if coming.next == came {
                coming.hash.update(data);
            } else {
                match std::fs::read(self.path(coming.next)) {
                    Ok(data) => coming.hash.update(data),
                    Err(e) => {
                        failed = Err(e);
                        break;
                    }
                }
            }
            reach.bytes += piece.len;
            reach.ms = reach.ms.max(piece.ms);
            reach.ended = coming.last == Some(coming.next);
            coming.next += 1;
        }
        if reach.ended && coming.sha256.is_none() {
            let hash = std::mem::take(&mut coming.hash).finalize();
            coming.sha256 = Some(tp_protocol::hex_lower(&hash));
            self.whole.store(true, Ordering::Relaxed);
        }
        self.reach.send_if_modified(|old| {
            let more = *old != reach;
            *old = reach;
            more
        });
        failed
    }

    /// What there is from `from` on, and the time it reaches. The board has
    /// everything before `from` on its disk: that is deleted here. `None`
    /// when `from` is not a place the board can be at.
    fn read(&self, from: u64) -> std::io::Result<Option<(Vec<u8>, u64)>> {
        let mut coming = self.coming();
        self.touch();
        let reach = *self.reach.borrow();
        let first = if reach.ended && from == reach.bytes {
            coming.next
        } else {
            usize::try_from(from / PIECE as u64).unwrap_or(usize::MAX)
        };
        let done: Vec<usize> = coming.pieces.range(..first).map(|(n, _)| *n).collect();
        for n in done {
            std::fs::remove_file(self.path(n))?;
            if let Some(piece) = coming.pieces.remove(&n) {
                self.held.fetch_sub(piece.len, Ordering::Relaxed);
            }
        }
        let (mut data, mut ms) = (Vec::new(), 0);
        for n in first..coming.next.min(first.saturating_add(AT_ONCE)) {
            let Some(piece) = coming.pieces.get(&n) else {
                return Ok(None);
            };
            data.extend(std::fs::read(self.path(n))?);
            ms = piece.ms;
        }
        let skip = usize::try_from(from % PIECE as u64).unwrap_or(0);
        if skip >= data.len() {
            return Ok(None);
        }
        data.drain(..skip);
        Ok(Some((data, ms)))
    }

    fn begin(&self) -> Value {
        let begun = json!({
            "materialId": self.id, "size": self.size, "durationMs": self.duration,
        });
        said(begun, self.open)
    }
}

fn seconds(at: SystemTime) -> u64 {
    let since = at.duration_since(SystemTime::UNIX_EPOCH);
    since.unwrap_or_default().as_secs()
}

impl Spool {
    /// Gives the phone an address for a film; `None` when that is no film or
    /// there is no room.
    pub fn film(
        &self,
        device: &str,
        board: &str,
        size: u64,
        ms: u64,
        open: bool,
    ) -> Option<(String, String)> {
        let fair = (1..=MAX_FILM_BYTES).contains(&size) && (1..=MAX_DURATION_MS).contains(&ms);
        if !fair {
            return None;
        }
        let film = Film::new(&self.dir, device, board, size, ms, open);
        let (ticket, id) = (token(), film.id.clone());
        let mut state = self.state();
        state.give_up(device);
        state.sweep(&self.dir, 0, SystemTime::now());
        if state.taken("").0 > MAX_TOTAL {
            return None;
        }
        state.films.insert(ticket.clone(), Arc::new(film));
        Some((ticket, id))
    }

    /// Whether `more` bytes of a film for `board` fit, once older files have
    /// made room. Of one board's films only so much waits here; then the
    /// phone waits.
    fn has_room(&self, board: &str, more: u64) -> bool {
        let mut state = self.state();
        state.sweep(&self.dir, more, SystemTime::now());
        let ours = |f: &&Arc<Film>| folder(&f.board) == folder(board);
        let waiting: u64 = state.films.values().filter(ours).map(|f| f.held()).sum();
        waiting + more <= MAX_BOARD && state.taken("").0 + more <= MAX_TOTAL
    }

    /// The phone does not go on with a film.
    fn forget_film(&self, ticket: &str) {
        let film = self.state().films.remove(ticket);
        drop(film);
    }

    pub(super) fn film_at(&self, ticket: &str) -> Option<Arc<Film>> {
        self.state().films.get(ticket).cloned()
    }

    pub(super) fn film_of(&self, board: &str, id: &str) -> Option<Arc<Film>> {
        let state = self.state();
        let ours = |f: &&Arc<Film>| f.id == id && folder(&f.board) == folder(board);
        state.films.values().find(ours).cloned()
    }
}

fn number(req: &Request<Incoming>, name: &str) -> Result<u64, hyper::Response<http::Body>> {
    match http::params(req.uri(), name).as_slice() {
        [one] => one.parse().map_err(|_| http::bad_request()),
        _ => Err(http::bad_request()),
    }
}

/// `PUT /v1/transfer/{ticket}?piece=N&ms=M[&last=1]`; `?room=1` only asks
/// whether another piece fits, `?drop=1` gives the film up.
pub(super) async fn piece(
    app: &Arc<App>,
    req: &mut Request<Incoming>,
    ticket: &str,
    film: Arc<Film>,
) -> Reply {
    let asks = |name: &str| !http::params(req.uri(), name).is_empty();
    if asks("drop") {
        if !film.is_whole() {
            app.spool.forget_film(ticket);
        }
        return Ok(http::bytes(StatusCode::NO_CONTENT, ""));
    }
    if asks("room") {
        return room(app, film, PIECE as u64).await;
    }
    let n = usize::try_from(number(req, "piece")?).map_err(|_| http::bad_request())?;
    let ms = number(req, "ms")?.min(film.duration);
    let last = !http::params(req.uri(), "last").is_empty();
    let data = pieces::body(req.body_mut(), PIECE).await?;
    if data.is_empty() || (!last && data.len() != PIECE) {
        return Err(http::bad_request());
    }
    if n == 0 && !looks_like("webm", &data[..data.len().min(HEAD)]) {
        let code = "unsupported_type";
        return Err(error(StatusCode::UNSUPPORTED_MEDIA_TYPE, code));
    }
    if n as u64 >= MAX_FILM_BYTES / PIECE as u64 {
        return Err(error(StatusCode::PAYLOAD_TOO_LARGE, "too_large"));
    }
    room(app, film.clone(), data.len() as u64).await?;
    // A phone that hangs up now must not leave the rest undone.
    let app = app.clone();
    tokio::spawn(async move {
        let keeper = film.clone();
        let came = pieces::blocking(move || keeper.keep(n, ms, last, &data)).await;
        let came = came.map_err(|e| disk(&e))?;
        begin(&app, film.clone()).await?;
        app.db(move |app, conn| Ok(answer(app, conn, &film, &came)))
            .await
    })
    .await
    .unwrap_or_else(|_| Err(http::internal()))
}

/// Refuses when the board is slower than the phone, which asks again soon.
async fn room(app: &Arc<App>, film: Arc<Film>, len: u64) -> Reply {
    if app.spool.has_room(&film.board, len) {
        return Ok(http::json(
            StatusCode::OK,
            &json!({ "materialId": film.id }),
        ));
    }
    film.touch();
    begin(app, film).await?;
    Err(error(StatusCode::TOO_MANY_REQUESTS, "board_behind"))
}

/// Tells the board of the film if it does not know of it, as far as one can see.
async fn begin(app: &Arc<App>, film: Arc<Film>) -> Reply {
    let nothing = || http::bytes(StatusCode::NO_CONTENT, "");
    if !film.is_unheard() {
        return Ok(nothing());
    }
    app.db(move |app, conn| {
        if let Err(e) = tell(app, conn, &film, "system.film", &film.begin()) {
            eprintln!("film {}: {e}", film.id);
            film.coming().heard = None;
        }
        Ok(nothing())
    })
    .await
}

fn answer(
    app: &App,
    conn: &mut Connection,
    film: &Film,
    came: &Came,
) -> hyper::Response<http::Body> {
    let Some((size, sha256)) = &came.whole else {
        return http::json(StatusCode::OK, &json!({ "materialId": film.id }));
    };
    let whole = json!({ "materialId": film.id, "size": size, "sha256": sha256 });
    let known = std::mem::replace(&mut film.coming().told_end, true);
    let news = said(whole.clone(), film.open);
    if !known && let Err(e) = tell(app, conn, film, "system.filmed", &news) {
        eprintln!("film {}: {e}", film.id);
        film.coming().told_end = false;
        return http::internal();
    }
    http::json(StatusCode::CREATED, &whole)
}

fn tell(
    app: &App,
    conn: &mut Connection,
    film: &Film,
    kind: &str,
    args: &Value,
) -> Result<(), NotQueued> {
    queue::tell(app, conn, &film.board, kind, args)
}

fn with(
    mut r: hyper::Response<http::Body>,
    name: &'static str,
    n: u64,
) -> hyper::Response<http::Body> {
    r.headers_mut().insert(name, HeaderValue::from(n));
    r
}

/// `GET /v1/board/stream?id=…&from=N` for a film: the next pieces and the
/// time they reach; `204` when nothing more came for a while, and with the
/// film's size when the board has all of it.
pub(super) async fn stream(app: &Arc<App>, film: Arc<Film>, from: u64) -> Reply {
    let nothing = || http::bytes(StatusCode::NO_CONTENT, "");
    film.coming().heard = Some(Instant::now());
    let mut reach = film.reach.subscribe();
    let more = reach.wait_for(|r| r.bytes > from || r.ended);
    let there = match tokio::time::timeout(WAIT, more).await {
        Ok(Ok(there)) => *there,
        Ok(Err(_)) | Err(_) => return Ok(nothing()),
    };
    let reader = film.clone();
    match pieces::blocking(move || reader.read(from)).await {
        Ok(Some((data, ms))) => Ok(with(http::bytes(StatusCode::OK, data), MS, ms)),
        Ok(None) if from == there.bytes => Ok(with(nothing(), SIZE, there.bytes)),
        Ok(None) => {
            if from == 0 {
                // The board gave the film up and begins again, but its first
                // part is gone from here: the phone has to make it anew.
                app.spool
                    .state()
                    .films
                    .retain(|_, f| !Arc::ptr_eq(f, &film));
            }
            Err(http::bad_request())
        }
        Err(e) => Err(disk(&e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spool::tests::{BOARD, empty};

    fn files(dir: &Path) -> usize {
        std::fs::read_dir(dir).unwrap().count()
    }

    #[test]
    fn a_film_is_counted_in_order_and_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let film = Film::new(dir.path(), "phone", BOARD, 1, 9_000, true);
        let whole: Vec<u8> = (0_u8..251).cycle().take(PIECE * 2 + 100).collect();
        let part = |n: usize| whole.chunks(PIECE).nth(n).unwrap();
        // The last piece overtakes the others.
        let came = film.keep(2, 9_000, true, part(2)).unwrap();
        assert!(came.whole.is_none() && !film.is_unheard());
        film.keep(0, 4_000, false, part(0)).unwrap();
        assert!(film.is_unheard() && !film.is_unheard());
        // The board's service has started anew and does not know of it.
        film.coming().heard = Instant::now().checked_sub(UNASKED);
        assert!(film.is_unheard() && !film.is_unheard());
        film.keep(0, 4_000, false, part(0)).unwrap();
        let (data, ms) = film.read(10).unwrap().unwrap();
        assert_eq!((data == whole[10..PIECE], ms), (true, 4_000));
        let came = film.keep(1, 8_000, false, part(1)).unwrap();
        let sha256 = tp_protocol::sha256_hex(&whole);
        assert_eq!(came.whole, Some((whole.len() as u64, sha256)));
        assert_eq!(film.held(), whole.len() as u64);

        // What the board has is deleted; it cannot be asked for again.
        let (data, ms) = film.read(PIECE as u64 + 1).unwrap().unwrap();
        assert_eq!((data == whole[PIECE + 1..], ms), (true, 9_000));
        assert_eq!((files(dir.path()), film.held()), (2, PIECE as u64 + 100));
        assert!(film.read(0).unwrap().is_none());
        // A piece that comes again takes no room.
        assert!(film.keep(0, 4_000, false, part(0)).unwrap().whole.is_some());
        assert_eq!(files(dir.path()), 2);
        assert!(film.read(whole.len() as u64).unwrap().is_none());
        assert_eq!((files(dir.path()), film.held()), (0, 0));
    }

    #[test]
    fn a_film_left_behind_is_given_up() {
        let (dir, spool) = empty();
        assert!(
            spool
                .film("phone", BOARD, MAX_FILM_BYTES + 1, 1, true)
                .is_none()
        );
        assert!(spool.film("phone", BOARD, 1, 0, true).is_none());
        let (first, id) = spool.film("phone", BOARD, 1, 1, true).unwrap();
        assert!(spool.film_of(BOARD, &id).is_some());
        assert!(spool.film_of("another board's id", &id).is_none());
        let film = spool.film_at(&first).unwrap();
        film.keep(0, 1, false, &vec![0; PIECE]).unwrap();
        drop(film);
        // The same phone begins again.
        let (second, _) = spool.film("phone", BOARD, 1, 1, true).unwrap();
        assert!(spool.film_at(&first).is_none());
        assert_eq!(files(dir.path()), 0);
        let film = spool.film_at(&second).unwrap();
        let now = SystemTime::now();
        assert!(!film.is_over(now) && film.is_over(now + TICKET));
        film.keep(0, 1, true, b"x").unwrap();
        assert!(!film.is_over(now + TICKET) && film.is_over(now + SAFE * 2));
    }

    #[test]
    fn a_board_that_fetches_nothing_holds_only_so_much() {
        let (_dir, spool) = empty();
        let (first, _) = spool.film("phone", BOARD, 1, 1, true).unwrap();
        let film = spool.film_at(&first).unwrap();
        film.keep(0, 1, true, b"x").unwrap();
        film.held.store(MAX_BOARD - 10, Ordering::Relaxed);
        // A whole film stays when the same phone sends another, and counts.
        spool.film("phone", BOARD, 1, 1, true).unwrap();
        assert!(spool.has_room(BOARD, 10) && !spool.has_room(BOARD, 11));
        assert!(spool.has_room(&BOARD.replace('0', "f"), 11));
        spool.forget_film(&first);
        assert!(spool.has_room(BOARD, 11));
    }

    #[test]
    fn a_disk_error_is_made_good_by_the_next_try() {
        let dir = tempfile::tempdir().unwrap();
        let film = Film::new(dir.path(), "phone", BOARD, 1, 9_000, true);
        let part = vec![7; PIECE];
        film.keep(1, 2, true, b"end").unwrap();
        let (path, away) = (film.path(1), dir.path().join("away"));
        std::fs::rename(&path, &away).unwrap();
        assert!(film.keep(0, 1, false, &part).is_err());
        std::fs::rename(&away, &path).unwrap();
        let whole = [part.as_slice(), b"end"].concat();
        let came = film.keep(0, 1, false, &part).unwrap();
        assert_eq!(
            came.whole,
            Some((whole.len() as u64, tp_protocol::sha256_hex(&whole)))
        );
    }
}
