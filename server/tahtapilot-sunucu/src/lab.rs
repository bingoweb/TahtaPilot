//! The lab (ADR 0014): the owner's computer looks at a board and has it do
//! things (`/v1/lab/…`, with the lab token). A command waits in the database
//! until the board asks; the board's result waits there for the computer.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime},
};

use hyper::{
    Method, Request, StatusCode,
    body::{Bytes, Incoming},
    header::{self, HeaderValue},
};
use rusqlite::{Connection, OptionalExtension as _, Row};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json, value::RawValue};
use tokio::sync::Notify;
use tp_protocol::{Envelope, Kind, PatchOp};

use crate::{
    App,
    auth::{self, Asker, Denied, done},
    board::{Report, is_id, is_jpeg},
    computers, controller, field,
    http::{self, Reply, bad_request, error, not_found, params},
    queue::{self, NotQueued},
    short, spool, token, unix_ms, unix_now,
};

/// The largest screen picture.
pub const SHOT: usize = 4 << 20;
const LIVE: usize = 200 << 10;
/// A live picture is shown for so long.
const FRESH: i64 = 30_000;
const COMMAND: usize = 8 << 10;
/// The longest a computer waits for a result in one request.
const MAX_WAIT: u64 = 30;
const ROOT_COMMAND: usize = 4096;
const ROOT_SECONDS: i64 = 300;

/// A command that a board has not answered is given to it again, so many
/// times in all.
const AGAIN_AFTER: i64 = 120;
const MAX_ATTEMPTS: i64 = 3;
/// A command that no board has fetched is no longer wanted.
const FORGOTTEN_AFTER: i64 = 600;
const AT_ONCE: usize = 8;
const SHOTS_KEPT: Duration = Duration::from_hours(24);
const COMMANDS_KEPT: i64 = 30 * 24 * 3600;

/// What the lab may ask for in the phone's place (docs/PROTOCOL.md §13).
/// Turning the board off or locking its screen stays with the teacher.
const INTENTS: [&str; 11] = [
    "file.open",
    "link.open",
    "program.act",
    "window.focus",
    "window.minimize",
    "window.close",
    "desktop.show",
    "audio.set",
    "app.launch",
    "screen.view",
    "screen.tap",
];

#[derive(Default)]
pub struct Lab {
    /// Each board's state, put together from what it sends.
    states: Mutex<HashMap<String, State>>,
    /// When each board's live picture came (Unix milliseconds).
    live: Mutex<HashMap<String, i64>>,
    /// Rings with every result.
    results: Notify,
}

impl Lab {
    /// When the board's live picture came, if it is still worth a look.
    fn live_at(&self, board: &str) -> Option<i64> {
        let live = self.live.lock().expect("no holder panics");
        let at = live.get(board).copied();
        at.filter(|at| unix_ms() - at <= FRESH)
    }
}

#[derive(Default)]
struct State {
    /// The state and its number; `None` until the next whole one.
    known: Option<(Value, i64)>,
    asked: Option<Instant>,
}

impl State {
    fn take(&mut self, envelope: &Envelope) {
        self.known = if let Some(whole) = &envelope.snapshot {
            let rev = envelope.rev.unwrap_or_default();
            serde_json::from_str(whole.get()).ok().zip(Some(rev))
        } else {
            let before = self.known.take();
            before
                .zip(envelope.rev)
                .filter(|((_, rev), next)| rev + 1 == *next)
                .and_then(|((mut state, _), rev)| {
                    for op in envelope.patch.iter().flatten() {
                        apply(&mut state, op)?;
                    }
                    // The board counts up after it has compared, so its
                    // patches never carry the number itself.
                    if let Some(state) = state.as_object_mut() {
                        state.insert("rev".to_owned(), rev.into());
                    }
                    Some((state, rev))
                })
        };
    }
}

/// One step of a JSON Patch (RFC 6902: add, replace, remove); `None` when it
/// does not fit the state.
fn apply(state: &mut Value, op: &PatchOp) -> Option<()> {
    let value = match &op.value {
        Some(raw) => Some(serde_json::from_str(raw.get()).ok()?),
        None => None,
    };
    if op.path.is_empty() {
        *state = value?;
        return Some(());
    }
    let (parent, last) = op.path.rsplit_once('/')?;
    match state.pointer_mut(parent)? {
        Value::Object(fields) => {
            let name = last.replace("~1", "/").replace("~0", "~");
            match op.op.as_str() {
                "add" => drop(fields.insert(name, value?)),
                "replace" => *fields.get_mut(&name)? = value?,
                "remove" => drop(fields.remove(&name)?),
                _ => return None,
            }
        }
        Value::Array(items) => {
            let end = items.len();
            let at = match last {
                "-" => end,
                _ => last
                    .parse()
                    .ok()
                    .filter(|n: &usize| n.to_string() == last)?,
            };
            match op.op.as_str() {
                "add" if at <= end => items.insert(at, value?),
                "replace" => *items.get_mut(at)? = value?,
                "remove" if at < end => drop(items.remove(at)),
                _ => return None,
            }
        }
        _ => return None,
    }
    Some(())
}

fn folder(app: &App) -> PathBuf {
    app.config.db.with_file_name("lab")
}

fn shot_path(app: &App, board: &str, id: &str) -> PathBuf {
    folder(app).join(board).join(format!("{id}.jpg"))
}

pub fn is_board(conn: &Connection, board: &str) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM boards WHERE id = ?1)";
    conn.query_row(sql, [board], |r| r.get(0))
}

/// A command for a board.
struct Command {
    id: String,
    board: String,
    kind: String,
    args: String,
    created: i64,
    delivered: Option<i64>,
    attempts: i64,
    done: Option<i64>,
    ok: Option<bool>,
    error: Option<String>,
    data: Option<String>,
}

impl Command {
    const COLUMNS: &str =
        "id, board_id, kind, args, created_at, delivered_at, attempts, done_at, ok, error, data";

    fn read(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            board: row.get(1)?,
            kind: row.get(2)?,
            args: row.get(3)?,
            created: row.get(4)?,
            delivered: row.get(5)?,
            attempts: row.get(6)?,
            done: row.get(7)?,
            ok: row.get(8)?,
            error: row.get(9)?,
            data: row.get(10)?,
        })
    }

    fn find(app: &App, conn: &Connection, id: &str) -> rusqlite::Result<Option<Self>> {
        let sql = format!("SELECT {} FROM lab_commands WHERE id = ?1", Self::COLUMNS);
        let mut found = conn.query_row(&sql, [id], Self::read).optional()?;
        if let Some(command) = &mut found {
            command.expire(app, conn)?;
        }
        Ok(found)
    }

    fn status(&self) -> &'static str {
        match (self.done, self.error.as_deref(), self.ok) {
            (Some(_), Some("expired"), _) => "expired",
            (Some(_), _, Some(true)) => "done",
            (Some(_), ..) => "failed",
            _ if self.delivered.is_some() => "delivered",
            _ => "queued",
        }
    }

    /// Whether no result can be expected any more.
    fn is_due(&self, now: i64) -> bool {
        let Some(delivered) = self.delivered else {
            return now - self.created > FORGOTTEN_AFTER;
        };
        let waited = now - delivered;
        match self.kind.as_str() {
            // Its own time, and a minute for the answer to arrive.
            "root" => waited >= self.root_seconds() + 60,
            "intent" => waited >= AGAIN_AFTER,
            _ => self.attempts >= MAX_ATTEMPTS && waited >= AGAIN_AFTER,
        }
    }

    fn root_seconds(&self) -> i64 {
        let args: Value = serde_json::from_str(&self.args).unwrap_or_default();
        let seconds = args["timeoutS"].as_i64();
        seconds
            .filter(|s| (1..=ROOT_SECONDS).contains(s))
            .unwrap_or(ROOT_SECONDS)
    }

    /// Ends a command that waits in vain; `true` when it did.
    fn expire(&mut self, app: &App, conn: &Connection) -> rusqlite::Result<bool> {
        let now = unix_now();
        if self.done.is_some() || !self.is_due(now) {
            return Ok(false);
        }
        conn.execute(
            "UPDATE lab_commands SET done_at = ?1, ok = 0, error = 'expired'
             WHERE id = ?2 AND done_at IS NULL",
            (now, &self.id),
        )?;
        (self.done, self.ok) = (Some(now), Some(false));
        self.error = Some("expired".to_owned());
        app.lab.results.notify_waiters();
        Ok(true)
    }
}

/// A command on its way to the board, in the answer to its question.
#[derive(Serialize)]
pub struct Order {
    id: String,
    kind: String,
    args: Box<RawValue>,
    at: i64,
}

/// The commands that the board gets now, the oldest first.
pub fn due(app: &App, conn: &Connection, board: &str) -> rusqlite::Result<Vec<Order>> {
    let sql = format!(
        "SELECT {} FROM lab_commands
         WHERE board_id = ?1 AND done_at IS NULL AND kind != 'intent' ORDER BY created_at, id",
        Command::COLUMNS
    );
    let waiting: Vec<Command> = conn
        .prepare_cached(&sql)?
        .query_map([board], Command::read)?
        .collect::<rusqlite::Result<_>>()?;
    let now = unix_now();
    let mut orders = Vec::new();
    for mut command in waiting {
        if orders.len() == AT_ONCE {
            break;
        }
        // A root command is never given twice: it may have restarted the
        // very service that would have answered.
        let again =
            command.kind != "root" && command.delivered.is_some_and(|at| now - at >= AGAIN_AFTER);
        if command.expire(app, conn)? || (command.delivered.is_some() && !again) {
            continue;
        }
        let Ok(args) = RawValue::from_string(command.args) else {
            continue;
        };
        conn.execute(
            "UPDATE lab_commands SET delivered_at = ?1, attempts = attempts + 1
             WHERE id = ?2 AND done_at IS NULL",
            (now, &command.id),
        )?;
        orders.push(Order {
            id: command.id,
            kind: command.kind,
            args,
            at: command.created,
        });
    }
    Ok(orders)
}

/// Keeps the first result of a command; `false` when the board has no such
/// command.
fn finish(
    app: &App,
    conn: &Connection,
    board: &str,
    id: &str,
    ok: bool,
    error: Option<&str>,
    data: Option<&str>,
) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM lab_commands WHERE id = ?1 AND board_id = ?2)";
    if !conn.query_row(sql, (id, board), |r| r.get(0))? {
        return Ok(false);
    }
    conn.execute(
        "UPDATE lab_commands SET done_at = ?1, ok = ?2, error = ?3, data = ?4
         WHERE id = ?5 AND done_at IS NULL",
        (unix_now(), ok, error, data, id),
    )?;
    app.lab.results.notify_waiters();
    Ok(true)
}

/// Sees all that a board says before the phone does; `true` when it was the
/// answer to the lab's own intent.
pub fn observe(
    app: &App,
    conn: &Connection,
    board: &str,
    envelope: &Envelope,
) -> rusqlite::Result<bool> {
    if !app.auth.lab_enabled() {
        return Ok(false);
    }
    if envelope.kind == Some(Kind::State) {
        let mut states = app.lab.states.lock().expect("no holder panics");
        states.entry(board.to_owned()).or_default().take(envelope);
        return Ok(false);
    }
    let ok = envelope.ok.unwrap_or_default();
    let code = envelope.code.map(tp_protocol::ErrorCode::as_str);
    let data = json!({ "ok": ok, "code": code.unwrap_or_default() }).to_string();
    let error = code.filter(|_| !ok);
    finish(app, conn, board, &envelope.id, ok, error, Some(&data))
}

/// `POST /v1/board/lab/result`
pub async fn result(app: &Arc<App>, asker: Asker, body: &Bytes) -> Reply {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Result {
        id: String,
        ok: bool,
        #[serde(default)]
        error: String,
        #[serde(default)]
        data: Option<Box<RawValue>>,
    }
    let result: Result = serde_json::from_slice(body).map_err(|_| bad_request())?;
    let code = |b: u8| b.is_ascii_lowercase() || b == b'_';
    if !is_id(&result.id) || result.error.len() > 32 || !result.error.bytes().all(code) {
        return Err(bad_request());
    }
    app.db(move |app, conn| {
        let error = Some(result.error.as_str()).filter(|e| !e.is_empty());
        let data = result.data.as_deref().map(RawValue::get);
        let known = finish(app, conn, &asker.board, &result.id, result.ok, error, data)?;
        Ok(if known {
            done(app, &asker)
        } else {
            not_found()
        })
    })
    .await
}

/// `POST /v1/board/lab/shot?id=…&part=full|live`
pub async fn shot(app: &Arc<App>, asker: Asker, body: Bytes, req: &Request<Incoming>) -> Reply {
    let one = |name| params(req.uri(), name).into_iter().next();
    let (Some(id), Some(part)) = (one("id").filter(|id| is_id(id)), one("part")) else {
        return Err(bad_request());
    };
    let live = part == "live";
    if !live && part != "full" {
        return Err(bad_request());
    }
    if live && body.len() > LIVE {
        return Err(error(StatusCode::PAYLOAD_TOO_LARGE, "bad_request"));
    }
    if !is_jpeg(&body) {
        let code = "unsupported_type";
        return Err(error(StatusCode::UNSUPPORTED_MEDIA_TYPE, code));
    }
    let (wanted, board) = (id.clone(), asker.board.clone());
    let known = app
        .db(move |app, conn| Command::find(app, conn, &wanted))
        .await?
        .is_some_and(|command| command.board == board);
    if !known {
        return Err(not_found());
    }
    let path = shot_path(app, &board, if live { "live" } else { &id });
    let written = tokio::task::spawn_blocking(move || {
        tp_signing::write_file_atomic(&path, &body, 0o600)
            .inspect_err(|e| eprintln!("{}: {e}", path.display()))
    });
    if !matches!(written.await, Ok(Ok(()))) {
        return Err(http::internal());
    }
    if live {
        let mut live = app.lab.live.lock().expect("no holder panics");
        live.insert(board, unix_ms());
    }
    Ok(done(app, &asker))
}

/// Removes old pictures and old commands.
pub fn sweep(app: &App, conn: &Connection) -> rusqlite::Result<()> {
    remove_old_shots(&folder(app), SystemTime::now());
    let sql = "DELETE FROM lab_commands WHERE created_at < ?1";
    conn.execute(sql, [unix_now() - COMMANDS_KEPT])?;
    Ok(())
}

fn remove_old_shots(folder: &Path, now: SystemTime) {
    let boards = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let shots = boards.flat_map(|board| std::fs::read_dir(board.path()).into_iter().flatten());
    for shot in shots.flatten() {
        let path = shot.path();
        let age = shot
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|at| now.duration_since(at).ok());
        if path.extension().is_some_and(|e| e == "jpg") && age > Some(SHOTS_KEPT) {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// The computer's side: the owner's with the lab token, another one that the
/// owner has let in with its signature. Such a computer's answers are signed.
pub async fn route(app: &Arc<App>, req: &mut Request<Incoming>, rest: &[&str]) -> Reply {
    if auth::is_signed(req.headers()) {
        if !app.auth.lab_enabled() {
            return Err(not_found());
        }
        let (asker, body) = auth::computer(app, req, COMMAND).await?;
        let answer = work(app, req, rest, Some(body)).await;
        let answer = answer.unwrap_or_else(|refused| refused);
        return Ok(auth::sign_whole(app, &asker, answer).await);
    }
    app.auth.lab(req.headers()).map_err(|denied| match denied {
        Denied::Disabled => not_found(),
        _ => error(StatusCode::UNAUTHORIZED, "unauthorized"),
    })?;
    match rest {
        ["computers", rest @ ..] => computers::owner(app, req, rest).await,
        _ => work(app, req, rest, None).await,
    }
}

/// `body` is there when it had to be read for its signature.
async fn work(
    app: &Arc<App>,
    req: &mut Request<Incoming>,
    rest: &[&str],
    body: Option<Bytes>,
) -> Reply {
    let method = req.method().clone();
    match (&method, rest) {
        (&Method::GET, ["boards"]) => boards(app).await,
        (&Method::GET, ["board-reports"]) => {
            Ok(http::json(StatusCode::OK, &app.reports.list(unix_ms())))
        }
        (&Method::GET, ["boards", board, "devices"]) => devices(app, board).await,
        (&Method::DELETE, ["boards", board, "devices", device]) => forget(app, board, device).await,
        (&Method::POST, ["boards", board, "commands"]) => {
            let body = match body {
                Some(body) => body,
                None => http::read(req, COMMAND).await?,
            };
            command(app, &body, board).await
        }
        (&Method::GET, ["commands", id]) => answer(app, req, id).await,
        (&Method::GET, ["shots", id]) => {
            let wanted = (*id).to_owned();
            let command = app
                .db(move |app, conn| Command::find(app, conn, &wanted))
                .await?
                .ok_or_else(not_found)?;
            picture(&shot_path(app, &command.board, &command.id)).await
        }
        (&Method::GET, ["boards", board, "live"]) => {
            let at = app.lab.live_at(board).ok_or_else(not_found)?;
            let mut r = picture(&shot_path(app, board, "live")).await?;
            r.headers_mut().insert("X-TP-Shot-At", at.into());
            Ok(r)
        }
        (&Method::GET, ["boards", board, "state"]) => state(app, board).await,
        (&Method::GET, ["boards", board, "field"]) => field::show(app, req, board).await,
        // A whole file cannot be read for its signature first.
        (&Method::POST, ["boards", board, "material"]) if body.is_none() => {
            let ext = params(req.uri(), "ext").into_iter().next();
            let ext = ext.filter(|e| spool::is_kind(e)).ok_or_else(bad_request)?;
            let wanted = (*board).to_owned();
            if !app.db(move |_, conn| is_board(conn, &wanted)).await? {
                return Err(not_found());
            }
            eprintln!("field lab material board={} ext={ext}", short(board));
            spool::from_lab(app, req, board, &ext).await
        }
        _ => Err(not_found()),
    }
}

async fn picture(path: &Path) -> Reply {
    let picture = tokio::fs::read(path).await.map_err(|_| not_found())?;
    let mut r = http::bytes(StatusCode::OK, picture);
    r.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg"));
    http::set_cache(&mut r, "no-store");
    Ok(r)
}

/// `GET /v1/lab/boards`
async fn boards(app: &Arc<App>) -> Reply {
    #[derive(Serialize)]
    struct Selftest {
        version: String,
        at: i64,
        failed: Vec<String>,
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Seen {
        board: String,
        short: String,
        name: String,
        version: String,
        polls: usize,
        last_seen_at: i64,
        online: bool,
        controlled: bool,
        selftest: Option<Selftest>,
    }
    app.db(|app, conn| {
        let mut rows = conn.prepare(
            "SELECT id, name, last_seen_at,
             EXISTS (SELECT 1 FROM leases WHERE board_id = boards.id AND ended_at IS NULL)
             FROM boards ORDER BY last_seen_at DESC",
        )?;
        let mut boards: Vec<Seen> = rows
            .query_map([], |r| {
                let board: String = r.get(0)?;
                Ok(Seen {
                    short: short(&board).to_owned(),
                    name: r.get(1)?,
                    version: String::new(),
                    polls: app.polls.of(&board),
                    last_seen_at: r.get::<_, Option<i64>>(2)?.unwrap_or_default(),
                    online: false,
                    controlled: r.get(3)?,
                    selftest: None,
                    board,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        for board in &mut boards {
            board.online = controller::is_online(app, conn, &board.board)?;
            let sql = "SELECT body, received_at FROM board_reports
                       WHERE board_id = ?1 ORDER BY id DESC LIMIT 1";
            let last: Option<(String, i64)> = conn
                .query_row(sql, [&board.board], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            let Some((body, at)) = last else { continue };
            let Ok(report) = serde_json::from_str::<Report>(&body) else {
                continue;
            };
            board.version.clone_from(&report.version);
            board.selftest = Some(Selftest {
                failed: report.failed().into_iter().map(str::to_owned).collect(),
                version: report.version,
                at,
            });
        }
        Ok(http::json(StatusCode::OK, &boards))
    })
    .await
}

/// `GET /v1/lab/boards/{board}/devices`
async fn devices(app: &Arc<App>, board: &str) -> Reply {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Device {
        id: String,
        name: String,
        approved_at: i64,
        revoked_at: Option<i64>,
        holds_lease: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        last_seen_at: Option<i64>,
    }
    let board = board.to_owned();
    app.db(move |app, conn| {
        if !is_board(conn, &board)? {
            return Ok(not_found());
        }
        let mut rows = conn.prepare(
            "SELECT id, name, approved_at, revoked_at,
             EXISTS (SELECT 1 FROM leases WHERE board_id = devices.board_id
                     AND device_id = devices.id AND ended_at IS NULL)
             FROM devices WHERE board_id = ?1 ORDER BY approved_at DESC, rowid DESC",
        )?;
        let devices: Vec<Device> = rows
            .query_map([&board], |r| {
                let id: String = r.get(0)?;
                Ok(Device {
                    name: r.get(1)?,
                    approved_at: r.get(2)?,
                    revoked_at: r.get(3)?,
                    holds_lease: r.get(4)?,
                    last_seen_at: app.phones.seen(&board, &id),
                    id,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(http::json(StatusCode::OK, &json!({ "devices": devices })))
    })
    .await
}

/// `DELETE /v1/lab/boards/{board}/devices/{device}`
async fn forget(app: &Arc<App>, board: &str, device: &str) -> Reply {
    eprintln!("field lab forget board={}", short(board));
    let (board, device) = (board.to_owned(), device.to_owned());
    app.db(move |app, conn| {
        let count = controller::revoke(app, conn, &board, Some(&device))?;
        Ok(if count == 0 {
            not_found()
        } else {
            http::bytes(StatusCode::NO_CONTENT, Bytes::new())
        })
    })
    .await
}

/// Whether a command of this kind may have these arguments.
fn is_command(kind: &str, args: &Map<String, Value>) -> bool {
    let number = |name: &str, max: i64| {
        let n = args.get(name).and_then(Value::as_i64);
        n.filter(|n| (0..=max).contains(n))
    };
    let text = |name: &str| args.get(name).and_then(Value::as_str);
    match kind {
        "shot" | "info" | "selftest" | "probe" => args.is_empty(),
        "live" => args.len() == 1 && number("seconds", 600).is_some(),
        "logs" | "journal" => args.len() == 1 && number("lines", 500) > Some(0),
        // Anything, as root: it is the owner's own board (2026-12-17).
        "root" => {
            args.len() == 2
                && number("timeoutS", ROOT_SECONDS) > Some(0)
                && text("cmd").is_some_and(|cmd| {
                    !cmd.trim().is_empty() && cmd.len() <= ROOT_COMMAND && !cmd.contains('\0')
                })
        }
        "intent" => {
            args.len() == 2
                && text("type").is_some_and(|t| INTENTS.contains(&t))
                && args.get("args").is_some_and(Value::is_object)
        }
        _ => false,
    }
}

/// `POST /v1/lab/boards/{board}/commands`
async fn command(app: &Arc<App>, body: &[u8], board: &str) -> Reply {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Wanted {
        kind: String,
        args: Box<RawValue>,
    }
    #[derive(Deserialize)]
    struct Intent {
        r#type: String,
        args: Box<RawValue>,
    }
    let wanted: Wanted = serde_json::from_slice(body).map_err(|_| bad_request())?;
    let args: Map<String, Value> =
        serde_json::from_str(wanted.args.get()).map_err(|_| bad_request())?;
    if !is_command(&wanted.kind, &args) {
        return Err(bad_request());
    }
    eprintln!(
        "field lab command board={} kind={}",
        short(board),
        wanted.kind
    );
    let board = board.to_owned();
    app.db(move |app, conn| {
        if !is_board(conn, &board)? {
            return Ok(not_found());
        }
        let (id, now) = (token(), unix_now());
        let intent: Option<Intent> = (wanted.kind == "intent")
            .then(|| serde_json::from_str(wanted.args.get()).ok())
            .flatten();
        let delivered = intent.is_some().then_some(now);
        conn.execute(
            "INSERT INTO lab_commands (id, board_id, kind, args, created_at, delivered_at, attempts)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            (
                &id,
                &board,
                &wanted.kind,
                wanted.args.get(),
                now,
                delivered,
                i64::from(delivered.is_some()),
            ),
        )?;
        let accepted = http::json(StatusCode::ACCEPTED, &json!({ "id": id }));
        let Some(intent) = intent else {
            app.bells.ring(&board);
            return Ok(accepted);
        };
        let states = app.lab.states.lock().expect("no holder panics");
        let known = states.get(&board).and_then(|s| s.known.as_ref());
        let rev = known.map_or(0, |(_, rev)| *rev);
        drop(states);
        let envelope = json!({
            "v": 1, "kind": "intent", "id": id, "baseRev": rev, "type": intent.r#type,
            "args": intent.args,
        });
        match queue::enqueue(app, conn, &board, &envelope.to_string()) {
            Ok(()) => Ok(accepted),
            Err(e) => {
                eprintln!("lab intent for {}: {e}", short(&board));
                conn.execute("DELETE FROM lab_commands WHERE id = ?1", [&id])?;
                Ok(match e {
                    NotQueued::Full => error(StatusCode::SERVICE_UNAVAILABLE, "queue_full"),
                    _ => http::internal(),
                })
            }
        }
    })
    .await
}

/// `GET /v1/lab/commands/{id}?wait=N`: a command and its result, if need be
/// after a wait for it.
async fn answer(app: &Arc<App>, req: &Request<Incoming>, id: &str) -> Reply {
    let wait = match params(req.uri(), "wait").as_slice() {
        [] => 0,
        [wait] => wait
            .parse()
            .ok()
            .filter(|n| *n <= MAX_WAIT)
            .ok_or_else(bad_request)?,
        _ => return Err(bad_request()),
    };
    let until = tokio::time::Instant::now() + Duration::from_secs(wait);
    let command = loop {
        let mut result = std::pin::pin!(app.lab.results.notified());
        // Before the look: a result that comes after it still rings.
        result.as_mut().enable();
        let wanted = id.to_owned();
        let command = app
            .db(move |app, conn| Command::find(app, conn, &wanted))
            .await?
            .ok_or_else(not_found)?;
        if command.done.is_some() {
            break command;
        }
        tokio::select! {
            () = result => {}
            () = tokio::time::sleep_until(until) => break command,
            () = app.stopped() => break command,
        }
    };
    let shot = tokio::fs::try_exists(shot_path(app, &command.board, &command.id)).await;
    let shot = shot.unwrap_or_default();
    let data = command.data.as_ref();
    Ok(http::json(
        StatusCode::OK,
        &json!({
            "id": command.id,
            "board": command.board,
            "kind": command.kind,
            "status": command.status(),
            "ok": command.ok,
            "error": command.error,
            "data": data.and_then(|data| serde_json::from_str::<Value>(data).ok()),
            "shot": shot.then(|| format!("/v1/lab/shots/{}", command.id)),
        }),
    ))
}

/// `GET /v1/lab/boards/{board}/state`
async fn state(app: &Arc<App>, board: &str) -> Reply {
    let none = || error(StatusCode::NOT_FOUND, "no_state");
    let found = {
        let mut states = app.lab.states.lock().expect("no holder panics");
        let state = states.get_mut(board);
        state.and_then(|state| state.known.clone())
    };
    if let Some((state, rev)) = found {
        let mut r = http::json(StatusCode::OK, &state);
        r.headers_mut().insert("X-TP-Rev", rev.into());
        return Ok(r);
    }
    // Asks the board for it, but not with every look.
    let board = board.to_owned();
    app.db(move |app, conn| {
        if !is_board(conn, &board)? {
            return Ok(());
        }
        let mut states = app.lab.states.lock().expect("no holder panics");
        let state = states.entry(board.clone()).or_default();
        let lately = |at: Instant| at.elapsed() < Duration::from_secs(10);
        let ask = !state.asked.is_some_and(lately);
        if ask {
            state.asked = Some(Instant::now());
        }
        drop(states);
        if ask {
            queue::ask_state(app, conn, &board);
        }
        Ok(())
    })
    .await?;
    Err(none())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn envelope(body: &Value) -> Envelope {
        tp_protocol::decode(body.to_string().as_bytes()).unwrap()
    }

    fn patched(state: Value, ops: &Value) -> Option<Value> {
        let mut board = State {
            known: Some((state, 1)),
            asked: None,
        };
        let next = json!({ "v": 1, "kind": "state", "rev": 2, "patch": ops });
        board.take(&envelope(&next));
        board.known.map(|(state, rev)| {
            assert_eq!(rev, 2);
            state
        })
    }

    #[test]
    fn a_state_is_put_together_from_its_changes() {
        let got = patched(
            json!({ "rev": 1, "a/b": { "c~d": [1, 2, 3] }, "gone": true }),
            &json!([
                { "op": "replace", "path": "/a~1b/c~0d/0", "value": 9 },
                { "op": "add", "path": "/a~1b/c~0d/-", "value": { "x": null } },
                { "op": "add", "path": "/a~1b/c~0d/1", "value": 8 },
                { "op": "remove", "path": "/a~1b/c~0d/2" },
                { "op": "remove", "path": "/gone" },
                { "op": "add", "path": "/new", "value": "ş" },
            ]),
        );
        let want = json!({ "rev": 2, "a/b": { "c~d": [9, 8, 3, { "x": null }] }, "new": "ş" });
        assert_eq!(got, Some(want));
    }

    #[test]
    fn a_change_that_does_not_fit_ends_the_state_until_the_next_whole_one() {
        for op in [
            json!({ "op": "replace", "path": "/b", "value": 1 }),
            json!({ "op": "remove", "path": "/b" }),
            json!({ "op": "add", "path": "/b/c", "value": 1 }),
            json!({ "op": "add", "path": "/list/3", "value": 1 }),
            json!({ "op": "add", "path": "/list/01", "value": 1 }),
            json!({ "op": "replace", "path": "/list/2", "value": 1 }),
            json!({ "op": "remove", "path": "/list/-" }),
            json!({ "op": "add", "path": "/a/x", "value": 1 }),
        ] {
            let state = json!({ "a": 1, "list": [1, 2] });
            assert_eq!(patched(state, &json!([op])), None, "{op}");
        }
        let mut board = State::default();
        let change = |rev| {
            let ops = json!([{ "op": "add", "path": "/a", "value": rev }]);
            envelope(&json!({ "v": 1, "kind": "state", "rev": rev, "patch": ops }))
        };
        let whole = json!({ "v": 1, "kind": "state", "rev": 5, "snapshot": { "rev": 5 } });
        board.take(&change(1));
        assert!(board.known.is_none());
        board.take(&envelope(&whole));
        board.take(&change(6));
        assert_eq!(board.known, Some((json!({ "a": 6, "rev": 6 }), 6)));
        board.take(&change(8));
        assert!(board.known.is_none());
        board.take(&envelope(&whole));
        assert!(board.known.is_some());
    }

    #[test]
    fn commands_have_their_own_arguments() {
        let ok = |kind: &str, args: Value| is_command(kind, args.as_object().unwrap());
        assert!(ok("shot", json!({})));
        assert!(ok("live", json!({ "seconds": 0 })));
        assert!(ok("journal", json!({ "lines": 500 })));
        assert!(ok("root", json!({ "cmd": "uptime", "timeoutS": 300 })));
        let open = json!({ "type": "audio.set", "args": { "muted": true } });
        assert!(ok("intent", open));
        for (kind, args) in [
            ("shot", json!({ "x": 1 })),
            ("live", json!({ "seconds": 601 })),
            ("live", json!({ "seconds": -1 })),
            ("live", json!({ "seconds": 1.5 })),
            ("logs", json!({ "lines": 0 })),
            ("logs", json!({ "lines": 1, "x": 1 })),
            ("root", json!({ "cmd": " ", "timeoutS": 1 })),
            ("root", json!({ "cmd": "a\u{0}", "timeoutS": 1 })),
            ("root", json!({ "cmd": "a", "timeoutS": 0 })),
            ("root", json!({ "cmd": "a", "timeoutS": 301 })),
            ("root", json!({ "cmd": "a".repeat(4097), "timeoutS": 1 })),
            ("intent", json!({ "type": "power.off", "args": {} })),
            ("intent", json!({ "type": "system.approval", "args": {} })),
            ("intent", json!({ "type": "audio.set", "args": [] })),
            ("format", json!({})),
        ] {
            assert!(!ok(kind, args.clone()), "{kind} {args}");
        }
    }

    fn sent(kind: &str, args: &Value, attempts: i64) -> Command {
        Command {
            id: token(),
            board: String::new(),
            kind: kind.to_owned(),
            args: args.to_string(),
            created: 0,
            delivered: (attempts > 0).then_some(1000),
            attempts,
            done: None,
            ok: None,
            error: None,
            data: None,
        }
    }

    #[test]
    fn a_command_waits_for_its_board_and_for_its_result() {
        let none = json!({});
        let unfetched = sent("shot", &none, 0);
        assert!(!unfetched.is_due(600) && unfetched.is_due(601));
        // Asked again twice before it is given up.
        assert!(!sent("shot", &none, 2).is_due(9999));
        let last = sent("shot", &none, 3);
        assert!(!last.is_due(1119) && last.is_due(1120));
        let intent = sent("intent", &none, 1);
        assert!(!intent.is_due(1119) && intent.is_due(1120));
        let root = sent("root", &json!({ "cmd": "a", "timeoutS": 240 }), 1);
        assert!(!root.is_due(1299) && root.is_due(1300));
    }

    #[test]
    fn pictures_are_kept_for_a_day() {
        let dir = tempfile::tempdir().unwrap();
        let board = dir.path().join("board");
        std::fs::create_dir(&board).unwrap();
        let (shot, other) = (board.join("a.jpg"), board.join("a.txt"));
        std::fs::write(&shot, "x").unwrap();
        std::fs::write(&other, "x").unwrap();
        let now = SystemTime::now();
        remove_old_shots(dir.path(), now + SHOTS_KEPT - Duration::from_secs(5));
        assert!(shot.exists());
        remove_old_shots(dir.path(), now + SHOTS_KEPT + Duration::from_secs(5));
        assert!(!shot.exists() && other.exists());
    }
}
