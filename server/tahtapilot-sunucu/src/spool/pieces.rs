//! A larger file comes in pieces (ADR 0057): `PUT /v1/transfer/{ticket}?piece=N`,
//! a few at a time and in any order. A piece that was lost is sent again
//! alone. The board fetches what has come while the rest is on its way
//! (`GET /v1/board/stream?id=…&from=N`).

use http_body_util::BodyExt as _;
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};

use sha2::Digest as _;
use tokio::sync::watch;

use super::{
    App, Arc, Connection, Duration, ErrorKind, File, HEAD, Incoming, Part, Path, PathBuf, Reply,
    Request, SILENT_LIMIT, Sha256, Spool, State, StatusCode, SystemTime, TICKET, disk, error,
    folder, http, json, looks_like, part, path_in, queue, said,
};

/// Every piece but the last has this size.
pub const PIECE: u64 = 1 << 20;
/// The most a board gets at once.
const MOST: u64 = 4 << 20;
/// A board that has everything so far waits so long for more.
const WAIT: Duration = Duration::from_secs(10);

/// A file of which some pieces have come.
pub(super) struct Arriving {
    pub(super) device: String,
    pub(super) file: File,
    part: Arc<Part>,
    got: Vec<bool>,
    /// How much there is without a gap from the start.
    have: watch::Sender<u64>,
    touched: SystemTime,
    told: bool,
    finishing: bool,
}

impl Arriving {
    pub(super) fn is_abandoned(&self, now: SystemTime) -> bool {
        !self.finishing && now.duration_since(self.touched).unwrap_or_default() >= TICKET
    }
}

/// A file that came in pieces and is whole.
pub(super) struct Finished {
    file: File,
    pub(super) until: SystemTime,
    /// Whether the board has been told of it.
    told: bool,
}

type Refusal = (StatusCode, &'static str);

/// What a piece is part of.
#[derive(Debug)]
pub(super) enum Place {
    In(File, Arc<Part>),
    /// The whole file is here, and whether its board knows; the answer to
    /// its last piece was lost.
    Done(File, bool),
}

/// What is to be done once a piece is in.
enum Step {
    Nothing,
    /// The board can start to fetch.
    Tell(File),
    Finish(File, Arc<Part>),
}

/// What a board can fetch.
enum Found {
    Whole(PathBuf, u64),
    Coming(PathBuf, watch::Receiver<u64>),
}

fn count(size: u64) -> usize {
    usize::try_from(size.div_ceil(PIECE)).expect("a file has few pieces")
}

impl State {
    /// A phone sends one file at a time: what it left unfinished is given up.
    pub(super) fn give_up(&mut self, device: &str) {
        self.arriving
            .retain(|_, a| a.device != device || a.finishing);
        self.films.retain(|_, f| f.device != device || f.is_whole());
    }
}

impl Spool {
    /// Where a piece belongs; the first one takes the ticket.
    pub(super) fn place(&self, token: &str) -> Result<Place, Refusal> {
        let gone = (StatusCode::GONE, "ticket_gone");
        let now = SystemTime::now();
        let mut state = self.state();
        state.sweep(&self.dir, 0, now);
        if let Some(finished) = state.finished.get(token) {
            return Ok(Place::Done(finished.file.clone(), finished.told));
        }
        if let Some(arriving) = state.arriving.get_mut(token) {
            arriving.touched = now;
            return Ok(Place::In(arriving.file.clone(), arriving.part.clone()));
        }
        let (device, ..) = state.tickets.get(token).ok_or(gone)?;
        let device = device.clone();
        if state.coming.contains_key(&device) {
            return Err((StatusCode::TOO_MANY_REQUESTS, "busy"));
        }
        let part = Arc::new(part(self));
        if let Err(e) = std::fs::File::create(&part.0) {
            eprintln!("spool: {e}");
            return Err((StatusCode::INTERNAL_SERVER_ERROR, "internal"));
        }
        state.give_up(&device);
        let (_, file, _) = state.tickets.remove(token).ok_or(gone)?;
        let arriving = Arriving {
            device,
            file: file.clone(),
            part: part.clone(),
            got: vec![false; count(file.size)],
            have: watch::Sender::new(0),
            touched: now,
            told: false,
            finishing: false,
        };
        state.arriving.insert(token.to_owned(), arriving);
        Ok(Place::In(file, part))
    }

    fn came(&self, token: &str, index: usize) -> Step {
        let mut state = self.state();
        let Some(a) = state.arriving.get_mut(token) else {
            return Step::Nothing;
        };
        a.got[index] = true;
        a.touched = SystemTime::now();
        let whole = a.got.iter().take_while(|got| **got).count();
        let have = (whole as u64 * PIECE).min(a.file.size);
        a.have.send_if_modified(|old| {
            let more = have > *old;
            *old = have;
            more
        });
        if whole == a.got.len() && !a.finishing {
            a.finishing = true;
            Step::Finish(a.file.clone(), a.part.clone())
        } else if have > 0 && !a.told {
            a.told = true;
            Step::Tell(a.file.clone())
        } else {
            Step::Nothing
        }
    }

    /// Keeps the whole file, or drops it when it is not what was announced.
    pub(super) fn finish(&self, token: &str, file: &File, part: &Path) -> std::io::Result<bool> {
        let good = hash(part).map(|hash| hash == file.sha256);
        let mut state = self.state();
        let kept = good.and_then(|good| {
            if good {
                let to = path_in(&self.dir, file);
                if let Some(dir) = to.parent() {
                    super::create_private(dir)?;
                }
                std::fs::rename(part, to)?;
                let now = SystemTime::now();
                state.files.insert(file.id.clone(), (file.clone(), now));
                let done = Finished {
                    file: file.clone(),
                    until: now + TICKET,
                    told: false,
                };
                state.finished.insert(token.to_owned(), done);
            }
            Ok(good)
        });
        state.arriving.remove(token);
        kept
    }

    pub(super) fn was_told(&self, token: &str) {
        if let Some(finished) = self.state().finished.get_mut(token) {
            finished.told = true;
        }
    }

    fn look(&self, board: &str, id: &str) -> Option<Found> {
        if let Some(path) = self.find(board, id) {
            let size = self.state().files.get(id)?.0.size;
            return Some(Found::Whole(path, size));
        }
        let state = self.state();
        let ours = |a: &&Arriving| a.file.id == id && a.file.folder() == folder(board);
        if let Some(a) = state.arriving.values().find(ours) {
            return Some(Found::Coming(a.part.0.clone(), a.have.subscribe()));
        }
        // It may have become whole between the two looks.
        let (file, _) = state.files.get(id)?;
        (file.folder() == folder(board)).then(|| Found::Whole(path_in(&self.dir, file), file.size))
    }
}

pub(super) fn hash(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let (mut hash, mut buf) = (Sha256::new(), vec![0; 1 << 16]);
    loop {
        match file.read(&mut buf)? {
            0 => return Ok(tp_protocol::hex_lower(&hash.finalize())),
            n => hash.update(&buf[..n]),
        }
    }
}

fn write_at(path: &Path, offset: u64, data: &[u8]) -> std::io::Result<()> {
    let mut file = std::fs::File::options().write(true).open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    file.write_all(data)
}

fn read_at(path: &Path, offset: u64, most: u64) -> std::io::Result<Vec<u8>> {
    let mut file = std::fs::File::open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut data = Vec::new();
    file.take(most).read_to_end(&mut data)?;
    Ok(data)
}

pub(super) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> std::io::Result<T> {
    let done = tokio::task::spawn_blocking(work).await;
    done.unwrap_or_else(|e| Err(std::io::Error::other(e)))
}

/// `PUT /v1/transfer/{ticket}?piece=N`. The same piece may come twice.
pub async fn piece(app: &Arc<App>, req: &mut Request<Incoming>, token: &str, index: &str) -> Reply {
    let place = app.spool.place(token);
    let (file, part) = match place.map_err(|(status, code)| error(status, code))? {
        Place::In(file, part) => (file, part),
        Place::Done(file, true) => return Ok(received(&file.id)),
        Place::Done(file, false) => {
            let (app, token) = (app.clone(), token.to_owned());
            return tokio::spawn(async move { tell_whole(&app, &token, file).await })
                .await
                .unwrap_or_else(|_| Err(http::internal()));
        }
    };
    let index: usize = index.parse().map_err(|_| http::bad_request())?;
    if index >= count(file.size) {
        return Err(http::bad_request());
    }
    let offset = index as u64 * PIECE;
    let want = PIECE.min(file.size - offset);
    let limit = usize::try_from(want).map_err(|_| http::bad_request())?;
    let data = body(req.body_mut(), limit).await?;
    if data.len() != limit {
        return Err(http::bad_request());
    }
    if index == 0 && !looks_like(&file.ext, &data[..data.len().min(HEAD)]) {
        app.spool.state().arriving.remove(token);
        let code = "unsupported_type";
        return Err(error(StatusCode::UNSUPPORTED_MEDIA_TYPE, code));
    }
    let to = part.clone();
    blocking(move || write_at(&to.0, offset, &data))
        .await
        .map_err(|e| disk(&e))?;
    // A phone that hangs up now must not leave the rest undone.
    let (app, token) = (app.clone(), token.to_owned());
    tokio::spawn(async move { step(&app, token, index, file.id).await })
        .await
        .unwrap_or_else(|_| Err(http::internal()))
}

/// A piece's bytes; one that stands still is given up.
pub(super) async fn body(
    from: &mut Incoming,
    limit: usize,
) -> Result<Vec<u8>, hyper::Response<http::Body>> {
    let mut data = Vec::new();
    loop {
        let frame = match tokio::time::timeout(SILENT_LIMIT, from.frame()).await {
            Ok(Some(Ok(frame))) => frame,
            Ok(None) => return Ok(data),
            Ok(Some(Err(_))) | Err(_) => return Err(http::bad_request()),
        };
        data.extend_from_slice(&frame.into_data().unwrap_or_default());
        if data.len() > limit {
            return Err(http::bad_request());
        }
    }
}

async fn tell_whole(app: &Arc<App>, token: &str, file: File) -> Reply {
    let answer = super::told(app, file).await?;
    if answer.status().is_success() {
        app.spool.was_told(token);
    }
    Ok(answer)
}

fn received(id: &str) -> hyper::Response<http::Body> {
    http::json(StatusCode::OK, &json!({ "materialId": id }))
}

async fn step(app: &Arc<App>, token: String, index: usize, id: String) -> Reply {
    match app.spool.came(&token, index) {
        Step::Nothing => Ok(received(&id)),
        Step::Tell(file) => {
            app.db(move |app, conn| {
                // Without it the board still hears of the whole file.
                let _ = begin(app, conn, &file);
                Ok(received(&file.id))
            })
            .await
        }
        Step::Finish(file, part) => {
            let (own, sent, ticket) = (app.clone(), file.clone(), token.clone());
            let good = blocking(move || own.spool.finish(&ticket, &sent, &part.0)).await;
            if !good.map_err(|e| disk(&e))? {
                return Err(error(StatusCode::UNPROCESSABLE_ENTITY, "checksum"));
            }
            tell_whole(app, &token, file).await
        }
    }
}

/// Tells the board that a file has begun to come.
fn begin(app: &App, conn: &mut Connection, file: &File) -> Result<(), queue::NotQueued> {
    let mut args = json!({
        "materialId": file.id, "ext": file.ext, "size": file.size, "sha256": file.sha256,
    });
    if let Some(duration) = file.duration {
        args["durationMs"] = duration.into();
    }
    let args = said(args, file.open);
    queue::tell(app, conn, &file.board, "system.stream", &args)
}

/// `GET /v1/board/stream?id=…&from=N`: what has come after the first `N`
/// bytes; `204` when nothing more came for a while.
pub async fn stream(app: &Arc<App>, board: &str, id: &str, from: u64) -> Reply {
    if let Some(film) = app.spool.film_of(board, id) {
        return super::film::stream(app, film, from).await;
    }
    let until = tokio::time::Instant::now() + WAIT;
    loop {
        let found = app.spool.look(board, id).ok_or_else(http::not_found)?;
        let (path, have, coming) = match found {
            Found::Whole(path, size) => (path, size, false),
            Found::Coming(path, mut have) => {
                let more = have.wait_for(|have| *have > from);
                match tokio::time::timeout_at(until, more).await {
                    Ok(Ok(have)) => (path, *have, true),
                    // It is whole now, or given up.
                    Ok(Err(_)) => continue,
                    Err(_) => return Ok(http::bytes(StatusCode::NO_CONTENT, "")),
                }
            }
        };
        if from >= have {
            return Err(http::bad_request());
        }
        let most = MOST.min(have - from);
        match blocking(move || read_at(&path, from, most)).await {
            Ok(data) => return Ok(http::bytes(StatusCode::OK, data)),
            Err(e) if coming && e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(disk(&e)),
        }
    }
}
