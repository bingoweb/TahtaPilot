//! What a board asks of the server (`/v1/board/…`, docs/PROTOCOL.md §7).

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, atomic::Ordering},
    time::{Duration, Instant, UNIX_EPOCH},
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Bytes, Incoming},
    header::{self, HeaderValue},
};
use rusqlite::{Connection, OptionalExtension as _};
use serde::{Deserialize, Serialize};
use serde_json::{json, value::RawValue};
use tp_protocol::{Envelope, Kind, MAX_CURSOR, MAX_EVENT_ENVELOPES, MAX_POLL_ENVELOPES, decode};

use crate::{
    App,
    auth::{self, Asker, done, signed},
    controller, field,
    http::{self, Body, Reply, bad_request, error, params},
    lab, pages, pairing, short, spool, unix_ms, unix_now,
};

const BODY: usize = 64 << 10;
/// One screen picture of the live view (ADR 0020 §7).
const FRAME: usize = 200 << 10;
/// The largest sequence number that is still exact in JavaScript.
const MAX_FRAME: i64 = (1 << 53) - 1;
/// A sync or a goodbye older than this is of no use to the board.
const STALE: i64 = 60;
/// The phone tells the teacher after 10 s that the board did not answer: what
/// they pressed must not happen later, on its own. Ages are in whole seconds,
/// so up to one more passes, and the board needs a moment too.
const WISH: i64 = 8;
/// A tap means a place on a picture that is a few seconds old already.
const TAP: i64 = 3;
const REPORTS_KEPT: i64 = 50;

pub async fn route(app: &Arc<App>, req: &mut Request<Incoming>, rest: &[&str]) -> Reply {
    let (post, get) = (req.method() == Method::POST, req.method() == Method::GET);
    match *rest {
        ["enroll"] if post => enroll(app, req).await,
        ["invite"] if post => pairing::invite(app, &asked(app, req).await?).await,
        ["poll"] if get => {
            let (asker, _) = auth::board(app, req, BODY).await?;
            poll(app, &asker, req).await
        }
        ["events"] if post => {
            let (asker, body) = auth::board(app, req, BODY).await?;
            events(app, asker, &body).await
        }
        ["report"] if post => {
            let (asker, body) = auth::board(app, req, 16 << 10).await?;
            report(app, asker, &body).await
        }
        ["pairing", "decide"] if post => {
            let (asker, body) = auth::board(app, req, BODY).await?;
            pairing::decide(app, asker, &body).await
        }
        ["pairing", "shown"] if post => {
            let (asker, body) = auth::board(app, req, BODY).await?;
            pairing::shown(app, asker, &body).await
        }
        ["lease", "end"] if post => {
            let asker = asked(app, req).await?;
            app.db(move |app, conn| {
                controller::end_board_lease(app, conn, &asker.board)?;
                Ok(done(app, &asker))
            })
            .await
        }
        ["devices", "forget"] if post => {
            let asker = asked(app, req).await?;
            app.db(move |app, conn| {
                let count = controller::revoke(app, conn, &asker.board, None)?;
                eprintln!("devices forgotten count={count}");
                Ok(done(app, &asker))
            })
            .await
        }
        ["material", id] if get => {
            let (asker, _) = auth::board(app, req, BODY).await?;
            material(app, &asker, id, req).await
        }
        ["stream"] if get => {
            let (asker, _) = auth::board(app, req, BODY).await?;
            let (ids, from) = (params(req.uri(), "id"), params(req.uri(), "from"));
            let ([id], [from]) = (ids.as_slice(), from.as_slice()) else {
                return Err(bad_request());
            };
            let from = number(from, 0, i64::MAX).ok_or_else(bad_request)?;
            spool::stream(app, &asker.board, id, from.unsigned_abs()).await
        }
        ["frame"] if post => {
            let (asker, body) = auth::board(app, req, FRAME).await?;
            frame(app, asker, body, req).await
        }
        ["lab", "result"] if post => {
            let (asker, body) = auth::board(app, req, BODY).await?;
            lab::result(app, asker, &body).await
        }
        ["lab", "shot"] if post => {
            let (asker, body) = auth::board(app, req, lab::SHOT).await?;
            lab::shot(app, asker, body, req).await
        }
        _ => Err(http::not_found()),
    }
}

/// A signed request that carries no body.
async fn asked(app: &Arc<App>, req: &mut Request<Incoming>) -> Result<Asker, Response<Body>> {
    let (asker, body) = auth::board(app, req, BODY).await?;
    if body.is_empty() {
        Ok(asker)
    } else {
        Err(bad_request())
    }
}

async fn enroll(app: &Arc<App>, req: &mut Request<Incoming>) -> Reply {
    let config = &app.config;
    if !config.open_enrollment && config.activation_code.is_empty() {
        let code = "enrollment_disabled";
        return Err(error(StatusCode::SERVICE_UNAVAILABLE, code));
    }
    if !app.limits.enroll.allow(req.headers()) {
        return Err(http::rate_limited());
    }
    let kind = http::one(req.headers(), "content-type").unwrap_or_default();
    let kind = kind.split(';').next().unwrap_or_default().trim();
    if !kind.eq_ignore_ascii_case("application/json") {
        return Err(error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "bad_request"));
    }
    let body = http::read(req, tp_protocol::MAX_ENROLLMENT_BYTES).await?;
    let wanted = tp_protocol::decode_enrollment_request(&body)
        .ok()
        .filter(|w| !w.name.trim().is_empty())
        .ok_or_else(bad_request)?;
    // Digests of equal length: the comparison tells nothing of the code.
    let digest = |code: &str| tp_protocol::sha256_hex(code.as_bytes());
    if !config.open_enrollment && digest(&wanted.activation_code) != digest(&config.activation_code)
    {
        return Err(error(StatusCode::UNAUTHORIZED, "unauthorized"));
    }
    let key = URL_SAFE_NO_PAD
        .decode(&wanted.public_key)
        .map_err(|_| bad_request())?;
    app.db(move |app, conn| {
        let tx = conn.transaction()?;
        let sql = "SELECT id FROM boards WHERE public_key = ?1";
        let known: Option<String> = tx.query_row(sql, [&key], |r| r.get(0)).optional()?;
        let board = if let Some(board) = known {
            board
        } else {
            let count: i64 = tx.query_row("SELECT COUNT(*) FROM boards", [], |r| r.get(0))?;
            if count >= app.config.max_boards {
                return Ok(error(StatusCode::SERVICE_UNAVAILABLE, "enrollment_full"));
            }
            let board = tp_protocol::sha256_hex(&key);
            tx.execute(
                "INSERT INTO boards (id, public_key, name, enrolled_at) VALUES (?1, ?2, ?3, ?4)",
                (&board, &key, &wanted.name, unix_now()),
            )?;
            board
        };
        tx.commit()?;
        let server = URL_SAFE_NO_PAD.encode(app.signer.verifying_key().as_bytes());
        let answer = json!({ "boardId": board, "serverPublicKey": server });
        Ok(http::json(StatusCode::OK, &answer))
    })
    .await
}

/// How many questions a board has open at the moment.
#[derive(Default)]
pub struct Polls(Mutex<HashMap<String, usize>>);

impl Polls {
    pub fn of(&self, board: &str) -> usize {
        let polls = self.0.lock().expect("no holder panics");
        polls.get(board).copied().unwrap_or_default()
    }
}

/// What a board of its release can do, as its last question said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Can {
    /// Take a film while the phone is still making it.
    pub film: bool,
    /// Keep a file without opening it.
    pub keep: bool,
}

#[derive(Default)]
pub struct Abilities(Mutex<HashMap<String, Can>>);

impl Abilities {
    /// `None` when the board has not asked anything since the server started.
    pub fn of(&self, board: &str) -> Option<Can> {
        self.0.lock().expect("no holder panics").get(board).copied()
    }

    fn note(&self, board: &str, can: Can) {
        let mut boards = self.0.lock().expect("no holder panics");
        if let Some(known) = boards.get_mut(board) {
            *known = can;
        } else {
            boards.insert(board.to_owned(), can);
        }
    }
}

/// Counts one open question until it is answered or the board hangs up.
struct Open<'a> {
    polls: &'a Polls,
    board: &'a str,
}

impl<'a> Open<'a> {
    fn new(polls: &'a Polls, board: &'a str) -> Self {
        let mut open = polls.0.lock().expect("no holder panics");
        let n = open.entry(board.to_owned()).or_default();
        *n += 1;
        if *n > 1 {
            eprintln!("field board parallel polls board={} n={n}", short(board));
        }
        Self { polls, board }
    }
}

impl Drop for Open<'_> {
    fn drop(&mut self) {
        let mut open = self.polls.0.lock().expect("no holder panics");
        if let Some(n) = open.get_mut(self.board) {
            *n -= 1;
            if *n == 0 {
                open.remove(self.board);
            }
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct News {
    cursor: i64,
    envelopes: Vec<Box<RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    update: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    server_time: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    selftest: Option<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    lab: Vec<lab::Order>,
}

/// `GET /v1/board/poll`: waits until there is something for the board.
async fn poll(app: &Arc<App>, asker: &Asker, req: &Request<Incoming>) -> Reply {
    let _open = Open::new(&app.polls, &asker.board);
    let bad = || error(StatusCode::BAD_REQUEST, "bad_cursor");
    let uri = req.uri();
    let flag = |name| match params(uri, name).as_slice() {
        [] => Ok(false),
        [one] if one == "1" => Ok(true),
        _ => Err(bad()),
    };
    let (clock, lab) = (flag("clock")?, flag("lab")? && app.auth.lab_enabled());
    let can = Can {
        film: flag("film")?,
        keep: flag("keep")?,
    };
    app.abilities.note(&asker.board, can);
    // Only boards of state model 2 are left (ADR 0020 §8).
    if params(uri, "model") != ["2"] {
        return Err(bad());
    }
    let cursor = match params(uri, "cursor").as_slice() {
        [text] => number(text, 0, MAX_CURSOR).ok_or_else(bad)?,
        _ => return Err(bad()),
    };

    // A board that gives up on a silent line sooner than the hold says how
    // long it waits.
    let hold = match params(uri, "wait").as_slice() {
        [] => app.config.poll_hold,
        [text] => {
            let wait = number(text, 1, 110).ok_or_else(bad)?;
            app.config
                .poll_hold
                .min(Duration::from_secs(wait.unsigned_abs()))
        }
        _ => return Err(bad()),
    };

    let bell = app.bells.of(&asker.board);
    let mut rung = std::pin::pin!(bell.notified());
    // Before the first look: what comes after it still rings.
    rung.as_mut().enable();
    let mut news = look(app, asker, cursor, lab, can.keep).await?;
    if news.envelopes.is_empty() && news.lab.is_empty() {
        tokio::select! {
            () = rung => {}
            () = tokio::time::sleep(hold) => {}
            () = app.stopped() => {}
        }
        news = look(app, asker, cursor, lab, can.keep).await?;
    }
    news.update = match app.update_signal.load(Ordering::Relaxed) {
        0 => None,
        at => Some(at),
    };
    if clock {
        news.server_time = Some(unix_ms());
        news.selftest = std::fs::metadata(app.config.db.with_file_name("selftest-request"))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
            .map(|at| at.as_secs());
    }
    Ok(signed(app, asker, StatusCode::OK, &news))
}

/// A number written the one right way.
fn number(text: &str, min: i64, max: i64) -> Option<i64> {
    let n: i64 = text.parse().ok()?;
    ((min..=max).contains(&n) && n.to_string() == text).then_some(n)
}

/// What is there for the board after `cursor`; what it has had is deleted.
async fn look(
    app: &Arc<App>,
    asker: &Asker,
    cursor: i64,
    lab: bool,
    keep: bool,
) -> Result<News, Response<Body>> {
    let asker = asker.clone();
    app.db(move |app, conn| {
        let board = &asker.board;
        let sql = "SELECT queue_seq FROM boards WHERE id = ?1";
        let head: i64 = conn.query_row(sql, [board], |r| r.get(0))?;
        if cursor > head {
            let ahead = json!({ "error": "cursor_ahead", "cursor": head });
            return Ok(Err(signed(app, &asker, StatusCode::CONFLICT, &ahead)));
        }
        let sql = "DELETE FROM queue WHERE board_id = ?1 AND seq <= ?2";
        conn.execute(sql, (board, cursor))?;
        let mut news = queued(conn, board, cursor, keep)?;
        if lab {
            news.lab = lab::due(app, conn, board)?;
        }
        Ok(Ok(news))
    })
    .await?
}

fn queued(conn: &Connection, board: &str, cursor: i64, keep: bool) -> rusqlite::Result<News> {
    let mut news = News {
        cursor,
        envelopes: Vec::new(),
        update: None,
        server_time: None,
        selftest: None,
        lab: Vec::new(),
    };
    let mut rows = conn.prepare_cached(
        "SELECT seq, envelope, created_at FROM queue
         WHERE board_id = ?1 AND seq > ?2 ORDER BY seq",
    )?;
    let mut rows = rows.query((board, cursor))?;
    let now = unix_now();
    // What is left out does not count: a new wish may wait behind many old ones.
    while news.envelopes.len() < MAX_POLL_ENVELOPES
        && let Some(row) = rows.next()?
    {
        news.cursor = row.get(0)?;
        let raw: Vec<u8> = row.get(1)?;
        let envelope = decode(&raw).ok();
        let Some((envelope, raw)) = envelope.zip(raw_json(raw)) else {
            eprintln!("queue envelope {} of {} skipped", news.cursor, short(board));
            continue;
        };
        let lasts = match envelope.kind {
            Some(Kind::Intent) if envelope.intent_type.starts_with("system.") => i64::MAX,
            Some(Kind::Intent) if envelope.intent_type == "screen.tap" => TAP,
            Some(Kind::Intent) if envelope.intent_type != "lease.end" => WISH,
            Some(Kind::Intent | Kind::Sync) => STALE,
            _ => i64::MAX,
        };
        let age = now - row.get::<_, i64>(2)?;
        // Digits whose pairing ran out while the board was away stay away.
        let over = age > pairing::PAIRING && asks_for_digits(&envelope);
        if !over && age <= lasts {
            let opened = if keep { None } else { opened(&envelope, &raw) };
            news.envelopes.push(opened.unwrap_or(raw));
        }
    }
    Ok(news)
}

/// The message of a file that was to stay closed, for a board that has gone
/// back to a release that would refuse it: there the file opens.
fn opened(envelope: &Envelope, raw: &RawValue) -> Option<Box<RawValue>> {
    const OF_FILES: [&str; 4] = [
        "system.incoming",
        "system.stream",
        "system.film",
        "system.filmed",
    ];
    if !OF_FILES.contains(&envelope.intent_type.as_str()) {
        return None;
    }
    let mut message: serde_json::Value = serde_json::from_str(raw.get()).ok()?;
    message["args"].as_object_mut()?.remove("open")?;
    serde_json::value::to_raw_value(&message).ok()
}

fn asks_for_digits(envelope: &Envelope) -> bool {
    envelope.intent_type == "system.approval"
        && envelope
            .args
            .as_deref()
            .and_then(|args| serde_json::from_str::<serde_json::Value>(args.get()).ok())
            .is_some_and(|args| args.get("code").is_some())
}

fn raw_json(raw: Vec<u8>) -> Option<Box<RawValue>> {
    RawValue::from_string(String::from_utf8(raw).ok()?).ok()
}

/// `POST /v1/board/events`: the board's answers and its state.
async fn events(app: &Arc<App>, asker: Asker, body: &Bytes) -> Reply {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Events {
        envelopes: Vec<Box<RawValue>>,
    }
    let bad = || error(StatusCode::BAD_REQUEST, "bad_envelope");
    let events: Events = serde_json::from_slice(body).map_err(|_| bad())?;
    if !(1..=MAX_EVENT_ENVELOPES).contains(&events.envelopes.len()) {
        return Err(bad());
    }
    let mut read = Vec::with_capacity(events.envelopes.len());
    for raw in events.envelopes {
        let envelope = decode(raw.get().as_bytes()).map_err(|_| bad())?;
        if !matches!(envelope.kind, Some(Kind::Ack | Kind::State)) {
            return Err(bad());
        }
        read.push((envelope, raw));
    }
    app.db(move |app, conn| {
        for (envelope, raw) in &read {
            if !lab::observe(app, conn, &asker.board, envelope)? {
                controller::publish(app, conn, &asker.board, envelope, raw)?;
            }
        }
        Ok(done(app, &asker))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    name: String,
    state: String,
    #[serde(default)]
    detail: String,
}

/// A board's self-test.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub version: String,
    commit: String,
    checks: Vec<Check>,
    at: i64,
}

impl Report {
    const CHECKS: [&str; 9] = [
        "version", "server", "clock", "shell", "office", "media", "vault", "stage", "system",
    ];

    fn valid(&self) -> bool {
        let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
        tp_protocol::release::is_release(&self.version)
            && self.commit.len() == 40
            && self.commit.bytes().all(hex)
            && (1..=Self::CHECKS.len()).contains(&self.checks.len())
            && self.at > 0
            && self.checks.iter().all(|c| {
                Self::CHECKS.contains(&c.name.as_str())
                    && ["passed", "failed"].contains(&c.state.as_str())
                    && c.detail.chars().count() <= 120
            })
    }

    pub fn failed(&self) -> Vec<&str> {
        let failed = self.checks.iter().filter(|c| c.state != "passed");
        failed.map(|c| c.name.as_str()).collect()
    }
}

/// `POST /v1/board/report`
async fn report(app: &Arc<App>, asker: Asker, body: &Bytes) -> Reply {
    let text = std::str::from_utf8(body)
        .map_err(|_| bad_request())?
        .to_owned();
    let report: Report = serde_json::from_str(&text).map_err(|_| bad_request())?;
    if !report.valid() {
        return Err(bad_request());
    }
    app.db(move |app, conn| {
        let board = &asker.board;
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO board_reports (board_id, received_at, body) VALUES (?1, ?2, ?3)",
            (board, unix_now(), &text),
        )?;
        tx.execute(
            "DELETE FROM board_reports WHERE board_id = ?1 AND id NOT IN
             (SELECT id FROM board_reports WHERE board_id = ?1 ORDER BY id DESC LIMIT ?2)",
            (board, REPORTS_KEPT),
        )?;
        tx.commit()?;
        let failed = report.failed().join(",");
        let (who, version) = (short(board), &report.version);
        eprintln!("field selftest board={who} version={version} failed={failed}");
        field::record(
            app,
            board,
            "selftest",
            i64::from(failed.is_empty()),
            &failed,
        );
        Ok(done(app, &asker))
    })
    .await
}

/// `GET /v1/board/material/{id}`: a file a phone has sent.
async fn material(app: &Arc<App>, asker: &Asker, id: &str, req: &Request<Incoming>) -> Reply {
    let path = app
        .spool
        .find(&asker.board, id)
        .ok_or_else(http::not_found)?;
    let mut r = pages::send(&path, req).await;
    if r.status() == StatusCode::NOT_FOUND {
        return Err(http::not_found());
    }
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    http::set_cache(&mut r, "no-store");
    Ok(r)
}

/// So many live pictures at once, and one more every so often.
const FRAMES: u32 = 60;
const FRAME_EVERY: Duration = Duration::from_secs(2);

/// Each board's allowance of live pictures: the moment it will be full again.
#[derive(Default)]
pub struct Frames(Mutex<HashMap<String, Instant>>);

impl Frames {
    /// Takes one picture from the allowance, or says how long to wait.
    fn take(&self, board: &str, now: Instant) -> Result<(), Duration> {
        let mut full = self.0.lock().expect("no holder panics");
        full.retain(|_, at| *at > now);
        let at = full.get(board).copied().unwrap_or(now) + FRAME_EVERY;
        let wait = at.duration_since(now).saturating_sub(FRAMES * FRAME_EVERY);
        if !wait.is_zero() {
            return Err(wait);
        }
        full.insert(board.to_owned(), at);
        Ok(())
    }
}

/// `POST /v1/board/frame?seq=N`: one picture of the live view, passed on to
/// the phone in control as 8 bytes of `seq` and the JPEG. Nothing is kept.
/// `409 no_viewer` tells the board to stop.
async fn frame(app: &Arc<App>, asker: Asker, body: Bytes, req: &Request<Incoming>) -> Reply {
    if let Err(wait) = app.frames.take(&asker.board, Instant::now()) {
        let limited = json!({ "error": "rate_limited" });
        let mut r = signed(app, &asker, StatusCode::TOO_MANY_REQUESTS, &limited);
        let seconds = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
        r.headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
        return Err(r);
    }
    let seq = match params(req.uri(), "seq").as_slice() {
        [text] => number(text, 1, MAX_FRAME).ok_or_else(bad_request)?,
        _ => return Err(bad_request()),
    };
    if !is_jpeg(&body) {
        let code = "unsupported_type";
        return Err(error(StatusCode::UNSUPPORTED_MEDIA_TYPE, code));
    }
    let mut message = Vec::with_capacity(8 + body.len());
    message.extend_from_slice(&seq.to_be_bytes());
    message.extend_from_slice(&body);
    app.db(move |app, conn| {
        if controller::show(app, conn, &asker.board, message.into())? {
            return Ok(done(app, &asker));
        }
        let nobody = json!({ "error": "no_viewer" });
        Ok(signed(app, &asker, StatusCode::CONFLICT, &nobody))
    })
    .await
}

pub fn is_jpeg(body: &[u8]) -> bool {
    body.starts_with(&[0xff, 0xd8, 0xff])
}

/// The form of every id that `token` makes.
pub fn is_id(id: &str) -> bool {
    id.len() == 22
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_that_has_not_asked_yet_is_unknown() {
        let boards = Abilities::default();
        assert_eq!(boards.of("a"), None);
        let [new, old] = [true, false].map(|film| Can { film, keep: film });
        boards.note("a", new);
        boards.note("b", old);
        assert_eq!((boards.of("a"), boards.of("b")), (Some(new), Some(old)));
        boards.note("a", old);
        assert_eq!(boards.of("a"), Some(old));
    }

    #[test]
    fn ids_have_the_form_that_boards_and_phones_accept() {
        assert!(is_id(&crate::token()));
        for id in [
            "",
            "short",
            "A23456789012345678901/",
            "A2345678901234567890123",
        ] {
            assert!(!is_id(id), "{id}");
        }
    }

    #[test]
    fn the_live_view_has_sixty_pictures_and_one_more_every_two_seconds() {
        let frames = Frames::default();
        let now = Instant::now();
        for _ in 0..FRAMES {
            assert_eq!(frames.take("a", now), Ok(()));
        }
        assert_eq!(frames.take("a", now), Err(FRAME_EVERY));
        assert_eq!(frames.take("b", now), Ok(()));
        let half = now + Duration::from_secs(1);
        assert_eq!(frames.take("a", half), Err(Duration::from_secs(1)));
        let later = now + FRAME_EVERY;
        assert_eq!(frames.take("a", later), Ok(()));
        assert!(frames.take("a", later).is_err());
        // Two quiet minutes fill it up, never above sixty.
        let much_later = now + Duration::from_hours(1);
        for _ in 0..FRAMES {
            assert_eq!(frames.take("a", much_later), Ok(()));
        }
        assert!(frames.take("a", much_later).is_err());
    }

    #[test]
    fn numbers_have_one_spelling() {
        assert_eq!(number("0", 0, 9), Some(0));
        for text in ["", "+1", "01", "-1", "10", " 1", "1.0"] {
            assert_eq!(number(text, 0, 9), None, "{text:?}");
        }
    }
}
