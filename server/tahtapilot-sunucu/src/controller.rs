//! The phone in control (`GET /v1/controller/ws`, docs/PROTOCOL.md §9): one
//! WebSocket for each phone, and one phone in control of each board.
//!
//! Everything that changes who is in control, or speaks to the phone in
//! control, runs while the database connection is held. So the board's
//! answers, its pictures and a change of hands never overtake each other.

use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use futures_util::{SinkExt as _, StreamExt as _, stream::SplitSink};
use hyper::{
    Request, StatusCode,
    body::{Bytes, Incoming},
    header,
};
use p256::ecdsa::signature::Verifier as _;
use rusqlite::{Connection, OptionalExtension as _};
use serde::Deserialize;
use serde_json::{Value, json, value::RawValue};
use tokio::{
    sync::{Notify, mpsc, watch},
    time::{interval_at, timeout},
};
use tokio_tungstenite::tungstenite::{
    Message,
    protocol::{CloseFrame, frame::coding::CloseCode},
};
use tp_protocol::{Envelope, ErrorCode, Kind, decode};

use crate::{
    App, field,
    http::{Reply, error},
    pairing::phone_key,
    queue::{self, NotQueued},
    short, spool, token, unix_ms, unix_now,
    ws::{self, Ws},
};

/// What a phone says is never longer.
const MAX_HEARD: usize = 16 << 10;
const HELLO_LIMIT: Duration = Duration::from_secs(10);
/// A phone says something at least every 30 seconds.
const SILENT_LIMIT: Duration = Duration::from_secs(70);
/// How long the phone's network may take for one message.
const WRITE_LIMIT: Duration = Duration::from_secs(8);
const GOODBYE_LIMIT: Duration = Duration::from_secs(5);
const ONLINE_EVERY: Duration = Duration::from_secs(10);
/// Messages that wait for a slow phone; with more it has to come again.
const WAITING: usize = 64;
/// A phone this long without a sign of life is no longer in control.
const LEASE: i64 = 120;
/// How long an answer of the board still finds its phone.
const ANSWER: Duration = Duration::from_mins(2);

const UNAUTHORIZED: End = End(4401, "unauthorized");
const REPLACED: End = End(4409, "replaced");
const ENDED: End = End(4410, "ended by board");
const DONE: End = End(1000, "");
const INTERNAL: End = End(1011, "internal");

/// Why a connection is closed.
#[derive(Clone, Copy)]
struct End(u16, &'static str);

impl From<End> for Message {
    fn from(End(code, reason): End) -> Self {
        Self::Close(Some(CloseFrame {
            code: CloseCode::from(code),
            reason: reason.into(),
        }))
    }
}

enum Out {
    Say(String),
    End(End),
}

/// A connected phone.
pub struct Phone {
    board: String,
    device: String,
    /// What this phone holds its board by; a new one after a long silence.
    lease: Mutex<String>,
    out: mpsc::Sender<Out>,
    /// Only the newest picture waits for a slow phone.
    picture: watch::Sender<Bytes>,
    /// Too much waited for the phone: its connection is given up.
    stuck: Notify,
}

impl Phone {
    fn lease(&self) -> String {
        self.lease.lock().expect("no holder panics").clone()
    }

    fn put(&self, out: Out) {
        if let Err(mpsc::error::TrySendError::Full(_)) = self.out.try_send(out) {
            self.stuck.notify_one();
        }
    }

    fn say(&self, message: &Value) {
        self.put(Out::Say(message.to_string()));
    }

    fn end(&self, end: End) {
        self.put(Out::End(end));
    }

    /// The server's own "no" to something the phone asked of its board.
    fn refuse(&self, id: &str, code: ErrorCode) {
        let code = code.as_str();
        let no = json!({ "v": 1, "kind": "ack", "id": id, "ok": false, "code": code });
        self.say(&json!({ "t": "out", "env": no }));
    }
}

struct Asked {
    phone: Arc<Phone>,
    at: Instant,
    kind: String,
}

/// The phones that are connected.
#[derive(Default)]
pub struct Phones(Mutex<State>);

#[derive(Default)]
struct State {
    /// The phone in control of each board.
    active: HashMap<String, Arc<Phone>>,
    /// By board and intent: which phone waits for the board's answer.
    asked: HashMap<(String, String), Asked>,
    /// When a phone was last connected (Unix milliseconds).
    gone: HashMap<String, i64>,
}

impl Phones {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().expect("no holder panics")
    }

    fn active(&self, board: &str) -> Option<Arc<Phone>> {
        self.state().active.get(board).cloned()
    }

    fn attach(&self, phone: &Arc<Phone>) {
        let active = Arc::clone(phone);
        let before = self.state().active.insert(phone.board.clone(), active);
        if let Some(before) = before.filter(|before| !Arc::ptr_eq(before, phone)) {
            before.say(&json!({ "t": "replaced" }));
            before.end(REPLACED);
        }
    }

    fn detach(&self, phone: &Arc<Phone>) {
        let mut state = self.state();
        let active = state.active.get(&phone.board);
        if active.is_some_and(|active| Arc::ptr_eq(active, phone)) {
            state.active.remove(&phone.board);
        }
        state.gone.insert(phone.device.clone(), unix_ms());
    }

    /// Ends the connection of one of the board's phones, or of all.
    fn forget(&self, board: &str, device: Option<&str>) {
        let ours = |phone: &Phone| {
            phone.board == board && device.is_none_or(|device| phone.device == device)
        };
        let mut state = self.state();
        state.asked.retain(|_, asked| !ours(&asked.phone));
        if state.active.get(board).is_some_and(|phone| ours(phone))
            && let Some(phone) = state.active.remove(board)
        {
            phone.end(UNAUTHORIZED);
        }
    }

    /// When a device was last here, in Unix seconds.
    pub fn seen(&self, board: &str, device: &str) -> Option<i64> {
        let state = self.state();
        if state.active.get(board).is_some_and(|p| p.device == device) {
            return Some(unix_now());
        }
        state.gone.get(device).map(|ms| ms / 1000)
    }

    fn track(&self, phone: &Arc<Phone>, envelope: &Envelope) {
        let mut state = self.state();
        state.asked.retain(|_, asked| asked.at.elapsed() < ANSWER);
        state.asked.insert(
            (phone.board.clone(), envelope.id.clone()),
            Asked {
                phone: Arc::clone(phone),
                at: Instant::now(),
                kind: envelope.intent_type.clone(),
            },
        );
    }

    fn answered(&self, board: &str, id: &str) -> Option<Asked> {
        let key = (board.to_owned(), id.to_owned());
        let asked = self.state().asked.remove(&key)?;
        (asked.at.elapsed() < ANSWER).then_some(asked)
    }
}

/// `GET /v1/controller/ws`
pub fn connect(app: &Arc<App>, req: &mut Request<Incoming>) -> Reply {
    if !ws::has_token(req, header::UPGRADE, "websocket") {
        let code = "websocket upgrade required";
        return Err(error(StatusCode::UPGRADE_REQUIRED, code));
    }
    if !ws::same_origin(req) {
        return Err(error(StatusCode::FORBIDDEN, "forbidden"));
    }
    let (answer, on) = ws::accept(req)?;
    let app = Arc::clone(app);
    tokio::spawn(async move {
        if let Some(ws) = ws::open(on, MAX_HEARD).await {
            talk(&app, ws).await;
        }
    });
    Ok(answer)
}

/// The next text of a phone that has not been let in yet.
async fn first_text(ws: &mut Ws) -> Option<String> {
    loop {
        match ws.next().await?.ok()? {
            Message::Text(text) => return Some(text.to_string()),
            Message::Ping(_) | Message::Pong(_) => {}
            _ => return None,
        }
    }
}

async fn goodbye(mut ws: Ws, end: End) {
    let close = async {
        let _ = ws.send(end.into()).await;
        while let Some(Ok(_)) = ws.next().await {}
    };
    let _ = timeout(GOODBYE_LIMIT, close).await;
}

/// The phone's key, when it has signed this connection's `nonce` with it.
fn proven(nonce: &str, hello: &str) -> Option<Vec<u8>> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Hello {
        t: String,
        device_public_key: String,
        signature: String,
    }
    let hello: Hello = serde_json::from_str(hello).ok()?;
    let key = URL_SAFE_NO_PAD.decode(&hello.device_public_key).ok()?;
    let signature = URL_SAFE_NO_PAD.decode(&hello.signature).ok()?;
    let signature = p256::ecdsa::Signature::from_slice(&signature).ok()?;
    let signed = format!("tahtapilot-controller-v1\n{nonce}");
    phone_key(&key)?
        .verify(signed.as_bytes(), &signature)
        .ok()?;
    (hello.t == "auth").then_some(key)
}

/// Takes the phone off the list when its connection is over.
struct Connected<'a> {
    app: &'a App,
    phone: Arc<Phone>,
}

impl Drop for Connected<'_> {
    fn drop(&mut self) {
        self.app.phones.detach(&self.phone);
    }
}

async fn talk(app: &Arc<App>, mut ws: Ws) {
    let since = Instant::now();
    let mut nonce = [0; 32];
    getrandom::fill(&mut nonce).expect("the system has randomness");
    let nonce = URL_SAFE_NO_PAD.encode(nonce);
    let challenge = json!({ "t": "challenge", "nonce": nonce, "serverTime": unix_ms() });
    let hello = async {
        ws.send(Message::text(challenge.to_string())).await.ok()?;
        first_text(&mut ws).await
    };
    let hello = timeout(HELLO_LIMIT, hello).await.ok().flatten();
    let Some(key) = hello.and_then(|hello| proven(&nonce, &hello)) else {
        return goodbye(ws, UNAUTHORIZED).await;
    };

    let (out, mut waiting) = mpsc::channel(WAITING);
    let (picture, mut pictures) = watch::channel(Bytes::new());
    let joined = app
        .db(move |app, conn| join(app, conn, &key, out, picture, since))
        .await;
    let (phone, mut online) = match joined {
        Ok(Some(joined)) => joined,
        Ok(None) => return goodbye(ws, UNAUTHORIZED).await,
        Err(_) => return goodbye(ws, INTERNAL).await,
    };
    let connected = Connected { app, phone };
    let phone = &connected.phone;

    let (mut to, mut from) = ws.split();
    let mut writer = std::pin::pin!(write(&mut to, &mut waiting, &mut pictures));
    let mut watch = interval_at(tokio::time::Instant::now() + ONLINE_EVERY, ONLINE_EVERY);
    let mut heard = Instant::now();
    loop {
        tokio::select! {
            got = from.next() => match got {
                Some(Ok(Message::Text(text))) => {
                    heard = Instant::now();
                    if let Ok(message) = serde_json::from_str(&text) {
                        let phone = Arc::clone(phone);
                        let _ = app.db(move |app, conn| hear(app, conn, &phone, message)).await;
                    }
                }
                // After `Close` the next read sends the answer to it.
                Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Close(_))) => {}
                _ => return,
            },
            () = &mut writer => break,
            () = phone.stuck.notified() => return,
            _ = watch.tick() => {
                if heard.elapsed() > SILENT_LIMIT {
                    return;
                }
                let board = phone.board.clone();
                let now = app.db(move |app, conn| is_online(app, conn, &board)).await;
                if let Ok(now) = now && now != online {
                    online = now;
                    phone.say(&json!({ "t": "board", "online": online }));
                }
            }
        }
    }
    // The phone has been told the end; it closes its side.
    let closed = async { while let Some(Ok(_)) = from.next().await {} };
    let _ = timeout(GOODBYE_LIMIT, closed).await;
}

/// Sends what waits for the phone, until the end or a network that takes
/// nothing more.
async fn write(
    to: &mut SplitSink<Ws, Message>,
    waiting: &mut mpsc::Receiver<Out>,
    pictures: &mut watch::Receiver<Bytes>,
) {
    loop {
        let (message, last) = tokio::select! {
            biased;
            out = waiting.recv() => match out {
                Some(Out::Say(text)) => (Message::text(text), false),
                Some(Out::End(end)) => (end.into(), true),
                None => return,
            },
            Ok(()) = pictures.changed() => {
                (Message::Binary(pictures.borrow_and_update().clone()), false)
            }
        };
        let sent = timeout(WRITE_LIMIT, to.send(message)).await;
        if last || !matches!(sent, Ok(Ok(()))) {
            return;
        }
    }
}

/// Puts an approved phone in control of its board.
fn join(
    app: &App,
    conn: &mut Connection,
    key: &[u8],
    out: mpsc::Sender<Out>,
    picture: watch::Sender<Bytes>,
    since: Instant,
) -> rusqlite::Result<Option<(Arc<Phone>, bool)>> {
    let found: Option<[String; 4]> = conn
        .query_row(
            "SELECT devices.id, devices.board_id, devices.name, boards.name
             FROM devices JOIN boards ON boards.id = devices.board_id
             WHERE devices.public_key = ?1 AND devices.revoked_at IS NULL
             ORDER BY devices.approved_at DESC, devices.rowid DESC LIMIT 1",
            [key],
            |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?]),
        )
        .optional()?;
    let Some([device, board, device_name, board_name]) = found else {
        return Ok(None);
    };
    let Some(lease) = grant(app, conn, &board, &device)? else {
        return Ok(None);
    };
    let phone = Arc::new(Phone {
        board,
        device,
        lease: Mutex::new(lease),
        out,
        picture,
        stuck: Notify::new(),
    });
    let board = &phone.board;
    let online = is_online(app, conn, board)?;
    app.phones.attach(&phone);
    phone.say(&json!({ "t": "ready", "boardName": board_name, "deviceName": device_name }));
    let ms = i64::try_from(since.elapsed().as_millis()).unwrap_or(i64::MAX);
    eprintln!("field phone ready board={} ms={ms}", short(board));
    field::record(app, board, "phone_ready", ms, "");
    let gone = app.phones.state().gone.remove(&phone.device);
    if let Some(gap) = gone.map(|at| unix_ms() - at).filter(|gap| *gap < 3_600_000) {
        eprintln!("field phone gap board={} ms={gap}", short(board));
        field::record(app, board, "phone_gap", gap, "");
    }
    queue::ask_state(app, conn, board);
    phone.say(&json!({ "t": "board", "online": online }));
    Ok(Some((phone, online)))
}

/// Gives the board to a device, taking it from whoever had it; `None` for a
/// device that is not approved.
fn grant(
    app: &App,
    conn: &mut Connection,
    board: &str,
    device: &str,
) -> rusqlite::Result<Option<String>> {
    let tx = conn.transaction()?;
    let sql = "SELECT name FROM devices WHERE id = ?1 AND board_id = ?2 AND revoked_at IS NULL";
    let name: Option<String> = tx
        .query_row(sql, (device, board), |r| r.get(0))
        .optional()?;
    let Some(name) = name else { return Ok(None) };
    let (lease, now) = (token(), unix_now());
    tx.execute(
        "UPDATE leases SET ended_at = ?1, end_reason = 'replaced'
         WHERE board_id = ?2 AND ended_at IS NULL",
        (now, board),
    )?;
    tx.execute(
        "INSERT INTO leases (id, board_id, device_id, granted_at, last_heartbeat_at)
         VALUES (?1, ?2, ?3, ?4, ?4)",
        (&lease, board, device, now),
    )?;
    tx.commit()?;
    let since = jiff::Timestamp::from_second(now).unwrap_or_default();
    let who = json!({ "name": name, "since": since.to_string() });
    let _ = queue::tell(app, conn, board, "system.controller", &who);
    Ok(Some(lease))
}

/// The board shows that nobody is in control.
fn tell_nobody(app: &App, conn: &mut Connection, board: &str) {
    let nobody = json!({ "name": null });
    let _ = queue::tell(app, conn, board, "system.controller", &nobody);
}

pub fn prune(conn: &Connection, now: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM leases WHERE ended_at < ?1", [now - 30 * 86400])?;
    Ok(())
}

fn end_lease(
    app: &App,
    conn: &mut Connection,
    lease: &str,
    reason: &str,
) -> rusqlite::Result<bool> {
    let sql = "UPDATE leases SET ended_at = ?1, end_reason = ?2
               WHERE id = ?3 AND ended_at IS NULL RETURNING board_id";
    let board: Option<String> = conn
        .query_row(sql, (unix_now(), reason, lease), |r| r.get(0))
        .optional()?;
    if let Some(board) = &board
        && reason != "phone"
    {
        tell_nobody(app, conn, board);
    }
    Ok(board.is_some())
}

/// The board's own "Kumandayı bitir".
pub fn end_board_lease(app: &App, conn: &mut Connection, board: &str) -> rusqlite::Result<()> {
    let sql = "SELECT id FROM leases WHERE board_id = ?1 AND ended_at IS NULL";
    let lease: Option<String> = conn.query_row(sql, [board], |r| r.get(0)).optional()?;
    if let Some(lease) = lease {
        end_lease(app, conn, &lease, "board")?;
    }
    Ok(())
}

/// Takes the board from phones that have fallen silent.
pub fn sweep(app: &App, conn: &mut Connection) -> rusqlite::Result<()> {
    let silent: Vec<String> = conn
        .prepare("SELECT id FROM leases WHERE ended_at IS NULL AND last_heartbeat_at < ?1")?
        .query_map([unix_now() - LEASE], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for lease in silent {
        end_lease(app, conn, &lease, "timeout")?;
    }
    Ok(())
}

/// Forgets one phone of a board, or all of them; says how many.
pub fn revoke(
    app: &App,
    conn: &mut Connection,
    board: &str,
    device: Option<&str>,
) -> rusqlite::Result<usize> {
    let now = unix_now();
    let tx = conn.transaction()?;
    let count = tx.execute(
        "UPDATE devices SET revoked_at = ?1
         WHERE board_id = ?2 AND revoked_at IS NULL AND (?3 IS NULL OR id = ?3)",
        (now, board, device),
    )?;
    if device.is_some() && count == 0 {
        return Ok(0);
    }
    let ended = tx.execute(
        "UPDATE leases SET ended_at = ?1, end_reason = 'board'
         WHERE board_id = ?2 AND ended_at IS NULL AND (?3 IS NULL OR device_id = ?3)",
        (now, board, device),
    )?;
    if device.is_none() {
        let sql = "UPDATE pairings SET status = 'rejected'
                   WHERE board_id = ?1 AND status = 'pending_approval'";
        tx.execute(sql, [board])?;
        let sql = "DELETE FROM invites WHERE board_id = ?1 AND used_at IS NULL";
        tx.execute(sql, [board])?;
    }
    tx.commit()?;
    app.phones.forget(board, device);
    if device.is_none() || ended > 0 {
        tell_nobody(app, conn, board);
    }
    Ok(count)
}

fn holds(conn: &Connection, phone: &Phone) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM leases
               WHERE board_id = ?1 AND id = ?2 AND ended_at IS NULL)";
    conn.query_row(sql, (&phone.board, phone.lease()), |r| r.get(0))
}

/// Whether the board has asked for something lately.
pub fn is_online(app: &App, conn: &Connection, board: &str) -> rusqlite::Result<bool> {
    let sql = "SELECT last_seen_at FROM boards WHERE id = ?1";
    let last: Option<i64> = conn.query_row(sql, [board], |r| r.get(0))?;
    let hold = i64::try_from(app.config.poll_hold.as_secs()).unwrap_or(i64::MAX);
    Ok(last.is_some_and(|last| unix_now() - last <= (hold + 40).max(60)))
}

/// No lesson video is longer.
const DAY_MS: u64 = 86_400_000;

/// One message of the phone.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Heard {
    t: String,
    env: Option<Box<RawValue>>,
    /// Seconds since the teacher pressed, for an intent sent again.
    waited: u32,
    ext: String,
    size: u64,
    sha256: String,
    #[serde(rename = "durationMs")]
    duration: Option<u64>,
    /// `false`: the file is to wait on the board.
    open: Option<bool>,
}

fn hear(
    app: &App,
    conn: &mut Connection,
    phone: &Arc<Phone>,
    heard: Heard,
) -> rusqlite::Result<()> {
    match heard.t.as_str() {
        "ping" => {
            let sql = "UPDATE leases SET last_heartbeat_at = ?1 WHERE id = ?2 AND ended_at IS NULL";
            let held = conn.execute(sql, (unix_now(), phone.lease()))? > 0;
            if held || restore(app, conn, phone)? {
                phone.say(&json!({ "t": "pong" }));
            }
        }
        "sync" => queue::ask_state(app, conn, &phone.board),
        "intent" => {
            if let Some(raw) = heard.env {
                intent(app, conn, phone, &raw, heard.waited)?;
            }
        }
        "upload" => upload(app, conn, phone, &heard)?,
        "film" => film(app, conn, phone, &heard)?,
        _ => {}
    }
    Ok(())
}

/// A phone that slept gets its board back if nobody else has it; otherwise
/// it hears how its control ended.
fn restore(app: &App, conn: &mut Connection, phone: &Arc<Phone>) -> rusqlite::Result<bool> {
    let sql = "SELECT end_reason FROM leases WHERE id = ?1";
    let reason: Option<Option<String>> = conn
        .query_row(sql, [phone.lease()], |r| r.get(0))
        .optional()?;
    match reason.flatten().as_deref() {
        Some("timeout") => {
            let sql = "SELECT EXISTS (SELECT 1 FROM leases
                       WHERE board_id = ?1 AND ended_at IS NULL)";
            let taken: bool = conn.query_row(sql, [&phone.board], |r| r.get(0))?;
            if !taken && let Some(lease) = grant(app, conn, &phone.board, &phone.device)? {
                *phone.lease.lock().expect("no holder panics") = lease;
                app.phones.attach(phone);
                return Ok(true);
            }
            phone.say(&json!({ "t": "replaced" }));
            phone.end(REPLACED);
        }
        Some("board") => {
            phone.say(&json!({ "t": "ended" }));
            phone.end(ENDED);
        }
        Some("phone") => phone.end(DONE),
        _ => {
            phone.say(&json!({ "t": "replaced" }));
            phone.end(REPLACED);
        }
    }
    Ok(false)
}

/// What the phone wants of its board goes into the board's queue under the
/// phone's lease.
fn intent(
    app: &App,
    conn: &mut Connection,
    phone: &Arc<Phone>,
    raw: &RawValue,
    waited: u32,
) -> rusqlite::Result<()> {
    let Ok(envelope) = decode(raw.get().as_bytes()) else {
        return Ok(());
    };
    if envelope.kind != Some(Kind::Intent) {
        return Ok(());
    }
    let (id, kind) = (&envelope.id, envelope.intent_type.as_str());
    if kind.starts_with("system.") || kind == "approval.decide" {
        phone.refuse(id, ErrorCode::Forbidden);
        return Ok(());
    }
    if !holds(conn, phone)? && !restore(app, conn, phone)? {
        return Ok(());
    }
    let lease = phone.lease();
    let ends = kind == "lease.end" && end_lease(app, conn, &lease, "phone")?;
    if !is_online(app, conn, &phone.board)? {
        // This intent will not reach the board, so the board would go on
        // showing the phone's name: the server's own notice waits for it.
        if ends {
            tell_nobody(app, conn, &phone.board);
        }
        phone.refuse(id, ErrorCode::ShellOffline);
        return Ok(());
    }
    let Some(envelope_under_lease) = with_lease(raw, &lease) else {
        return Ok(());
    };
    app.phones.track(phone, &envelope);
    let board = &phone.board;
    if let Err(e) = queue::enqueue_waited(app, conn, board, &envelope_under_lease, waited) {
        eprintln!("{kind} for {}: {e}", short(&phone.board));
        app.phones.answered(&phone.board, id);
        phone.refuse(
            id,
            match e {
                NotQueued::Full => ErrorCode::ShellOffline,
                _ => ErrorCode::Internal,
            },
        );
    }
    Ok(())
}

/// The same envelope, its other fields to the letter.
fn with_lease(raw: &RawValue, lease: &str) -> Option<String> {
    let mut fields: BTreeMap<String, Box<RawValue>> = serde_json::from_str(raw.get()).ok()?;
    let lease = serde_json::value::to_raw_value(lease).ok()?;
    fields.insert("lease".to_owned(), lease);
    serde_json::to_string(&fields).ok()
}

/// Whether the file opens by itself. A board that cannot keep one closed
/// would refuse it: there it opens, as every file did.
fn opens(app: &App, phone: &Phone, heard: &Heard) -> bool {
    let keeps = app.abilities.of(&phone.board).is_some_and(|can| can.keep);
    heard.open.unwrap_or(true) || !keeps
}

/// The phone wants to send a file: it gets an address for it, or hears that
/// the server still has the very same file.
fn upload(app: &App, conn: &mut Connection, phone: &Phone, heard: &Heard) -> rusqlite::Result<()> {
    let refuse = |code: &str| phone.say(&json!({ "t": "upload-error", "code": code }));
    if !holds(conn, phone)? {
        refuse("lease_invalid");
        return Ok(());
    }
    let file = spool::File::new(&phone.board, &heard.ext, heard.size, &heard.sha256);
    let Some(mut file) = file else {
        refuse("bad_request");
        return Ok(());
    };
    file.duration = heard.duration.filter(|ms| (1..=DAY_MS).contains(ms));
    let open = opens(app, phone, heard);
    file.open = open;
    let say = |offer: Value| phone.say(&spool::said(offer, open));
    match app.spool.offer(&phone.device, file) {
        Some(spool::Offer::Ticket { token, id }) => {
            let url = format!("/v1/transfer/{token}");
            say(json!({ "t": "upload-ticket", "url": url, "materialId": id }));
        }
        Some(spool::Offer::Kept(file)) => match spool::announce(app, conn, &file) {
            Ok(()) => say(json!({ "t": "upload-dedup", "materialId": file.id })),
            Err(_) => refuse("internal"),
        },
        None => refuse("spool_full"),
    }
    Ok(())
}

/// The phone asks where to send a film whose size only its end tells.
fn film(app: &App, conn: &Connection, phone: &Phone, heard: &Heard) -> rusqlite::Result<()> {
    let refuse = |code: &str| phone.say(&json!({ "t": "upload-error", "code": code }));
    if !holds(conn, phone)? {
        refuse("lease_invalid");
        return Ok(());
    }
    match app.abilities.of(&phone.board).map(|can| can.film) {
        // The phone tries again soon.
        None => refuse("board_unknown"),
        // The phone sends the file as it is.
        Some(false) => refuse("unsupported"),
        Some(true) => {
            let ms = heard.duration.unwrap_or_default();
            let open = opens(app, phone, heard);
            let film = app
                .spool
                .film(&phone.device, &phone.board, heard.size, ms, open);
            match film {
                Some((token, id)) => {
                    let url = format!("/v1/transfer/{token}");
                    let offer = json!({ "t": "upload-ticket", "url": url, "materialId": id });
                    phone.say(&spool::said(offer, open));
                }
                None => refuse("spool_full"),
            }
        }
    }
    Ok(())
}

/// Passes on what a board says: its answers to the phone that asked, its
/// state to the phone in control.
pub fn publish(
    app: &App,
    conn: &Connection,
    board: &str,
    envelope: &Envelope,
    raw: &RawValue,
) -> rusqlite::Result<()> {
    let phone = if envelope.kind == Some(Kind::Ack) {
        let Some(asked) = app.phones.answered(board, &envelope.id) else {
            return Ok(());
        };
        let ms = i64::try_from(asked.at.elapsed().as_millis()).unwrap_or(i64::MAX);
        let (ok, kind) = (envelope.ok.unwrap_or_default(), asked.kind);
        eprintln!(
            "field ack board={} type={kind} ms={ms} ok={ok}",
            short(board)
        );
        field::record(app, board, "ack", ms, &kind);
        asked.phone
    } else {
        match app.phones.active(board) {
            Some(phone) if holds(conn, &phone)? => phone,
            _ => return Ok(()),
        }
    };
    phone.put(Out::Say(format!(r#"{{"t":"out","env":{}}}"#, raw.get())));
    Ok(())
}

/// Hands a picture of the board's screen to the phone in control; `false`
/// when nobody is looking.
pub fn show(app: &App, conn: &Connection, board: &str, picture: Bytes) -> rusqlite::Result<bool> {
    match app.phones.active(board) {
        Some(phone) if holds(conn, &phone)? => Ok(phone.picture.send(picture).is_ok()),
        _ => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_keeps_running_and_recent_leases() {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::store::open(&dir.path().join("test.db")).unwrap();
        conn.execute("INSERT INTO boards (id, public_key, name, enrolled_at) VALUES ('b', x'01', 'board', 0)", []).unwrap();
        conn.execute("INSERT INTO devices (id, board_id, public_key, name, approved_at, revoked_at) VALUES ('d', 'b', x'02', 'phone', 0, 1)", []).unwrap();
        let now = 5_000_000_i64;
        let cutoff = now - 30 * 86400;
        for (id, ended) in [
            ("old", Some(cutoff - 1)),
            ("edge", Some(cutoff)),
            ("new", Some(cutoff + 1)),
            ("running", None),
        ] {
            conn.execute("INSERT INTO leases (id, board_id, device_id, granted_at, last_heartbeat_at, ended_at) VALUES (?1, 'b', 'd', 0, 0, ?2)", (id, ended)).unwrap();
        }
        prune(&conn, now).unwrap();
        assert_eq!(
            conn.query_row("SELECT count(*) FROM leases", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            3
        );
        assert_eq!(
            conn.query_row(
                "SELECT count(*) FROM leases WHERE id = 'running' AND ended_at IS NULL",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            1
        );
        assert_eq!(
            conn.query_row("SELECT count(*) FROM devices WHERE id = 'd'", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
    }

    #[test]
    fn the_lease_is_the_servers_and_the_rest_is_untouched() {
        let raw = r#"{"v":1,"kind":"intent","id":"a","lease":"mine","baseRev":0,"type":"audio.set","args":{"x":1.50,"n":12345678901234567890123}}"#;
        let raw: Box<RawValue> = serde_json::from_str(raw).unwrap();
        let got = with_lease(&raw, "theirs").unwrap();
        assert!(got.contains(r#""lease":"theirs""#) && !got.contains("mine"));
        assert!(got.contains(r#""args":{"x":1.50,"n":12345678901234567890123}"#));
    }
}
