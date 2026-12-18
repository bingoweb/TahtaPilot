//! The board tunnel.
//!
//! - `GET /v2/tunnel/board` (board, signed): the board's control WebSocket.
//!   The server sends `{"t":"open","id":…,"at":…,"sig":…}` on it when a
//!   computer asks for the board, signed with the server key the board
//!   already trusts (the MEB proxy can write into this TLS connection, so
//!   the board acts only on a signed `open`); nothing else travels on it.
//! - `GET /v2/tunnel/board/stream/{id}` (board, signed): the board answers an
//!   `open` with this WebSocket, carrying the bytes of its local SSH server.
//! - `GET /v2/tunnel/lab/{board}` (lab token): the computer's WebSocket;
//!   `{board}` is the id or a unique prefix of a connected board.
//! - `GET /v2/tunnel/boards` (lab token): the connected boards.
//!
//! The board connects only to its own SSH server, so everything the MEB
//! network could read in these `WebSocket`s is SSH, encrypted end to end and
//! checked against the board's host key; other services (remote desktop)
//! travel inside SSH.

use std::{
    collections::HashMap,
    fmt::Write as _,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

use futures_util::{
    SinkExt as _, StreamExt as _,
    stream::{SplitSink, SplitStream},
};
use http_body_util::{BodyExt as _, Empty, Full};
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Bytes, Incoming},
    header::{self, HeaderValue},
    upgrade::{OnUpgrade, Upgraded},
};
use hyper_util::rt::TokioIo;
use tahtapilot_fly_edge::{Body, text};
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{
        Message,
        handshake::derive_accept_key,
        protocol::{Role, WebSocketConfig},
    },
};

use crate::{App, auth::Denied};

pub const PREFIX: &str = "/v2/tunnel/";
/// How long a computer waits for the board to answer an `open`.
const OPEN_WAIT: Duration = Duration::from_secs(20);
/// Pings keep every hop busy: the MEB network drops a WebSocket idle 10 minutes.
const PING_EVERY: Duration = Duration::from_secs(25);
/// A control connection silent this long is dead.
const SILENT_LIMIT: Duration = Duration::from_secs(90);
/// SSH packets are at most 256 KiB; a WebSocket message here never is more.
const MAX_MESSAGE: usize = 1 << 20;

type Ws = WebSocketStream<TokioIo<Upgraded>>;

struct Board {
    generation: u64,
    tx: mpsc::Sender<Message>,
}

struct Pending {
    board: String,
    tx: oneshot::Sender<Ws>,
}

#[derive(Default)]
pub struct Hub {
    boards: Mutex<HashMap<String, Board>>,
    pending: Mutex<HashMap<String, Pending>>,
    generation: AtomicU64,
}

fn ws_config() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE))
}

pub fn json(status: StatusCode, body: String) -> Response<Body> {
    let mut r = Response::new(
        Full::new(Bytes::from(body))
            .map_err(|never| match never {})
            .boxed_unsync(),
    );
    *r.status_mut() = status;
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    r
}

fn denied(d: Denied) -> Response<Body> {
    match d {
        Denied::Unauthorized => text(StatusCode::UNAUTHORIZED, "unauthorized"),
        Denied::Disabled => text(StatusCode::NOT_FOUND, "not found"),
        Denied::Busy => text(StatusCode::SERVICE_UNAVAILABLE, "busy"),
        Denied::Internal => text(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    }
}

fn has_token(req: &Request<Incoming>, name: header::HeaderName, token: &str) -> bool {
    req.headers().get_all(name).iter().any(|v| {
        v.to_str()
            .is_ok_and(|v| v.split(',').any(|t| t.trim().eq_ignore_ascii_case(token)))
    })
}

/// Checks a WebSocket handshake; returns the 101 answer and the upgrade.
fn accept(req: &mut Request<Incoming>) -> Result<(Response<Body>, OnUpgrade), Response<Body>> {
    let key = req
        .headers()
        .get(header::SEC_WEBSOCKET_KEY)
        .map(|k| derive_accept_key(k.as_bytes()));
    let version = req.headers().get(header::SEC_WEBSOCKET_VERSION);
    let (Some(key), true, true, true) = (
        key,
        version.is_some_and(|v| v == "13"),
        has_token(req, header::CONNECTION, "upgrade"),
        has_token(req, header::UPGRADE, "websocket"),
    ) else {
        return Err(text(StatusCode::BAD_REQUEST, "websocket expected"));
    };
    let on = hyper::upgrade::on(req);
    let mut r = Response::new(Empty::new().map_err(|never| match never {}).boxed_unsync());
    *r.status_mut() = StatusCode::SWITCHING_PROTOCOLS;
    let h = r.headers_mut();
    h.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
    h.insert(header::CONNECTION, HeaderValue::from_static("Upgrade"));
    let accept =
        HeaderValue::from_str(&key).map_err(|_| text(StatusCode::BAD_REQUEST, "bad key"))?;
    h.insert(header::SEC_WEBSOCKET_ACCEPT, accept);
    Ok((r, on))
}

async fn open(on: OnUpgrade) -> Option<Ws> {
    match on.await {
        Ok(up) => Some(
            WebSocketStream::from_raw_socket(TokioIo::new(up), Role::Server, Some(ws_config()))
                .await,
        ),
        Err(e) => {
            eprintln!("tunnel upgrade: {e}");
            None
        }
    }
}

fn pinger() -> tokio::time::Interval {
    tokio::time::interval_at(tokio::time::Instant::now() + PING_EVERY, PING_EVERY)
}

fn random_id() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("the system has randomness");
    b.iter().fold(String::with_capacity(32), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

fn short(board: &str) -> &str {
    board.get(..8).unwrap_or(board)
}

pub async fn handle(app: &Arc<App>, mut req: Request<Incoming>) -> Response<Body> {
    if req.method() != Method::GET {
        return text(StatusCode::METHOD_NOT_ALLOWED, "method not allowed");
    }
    let rest = req.uri().path()[PREFIX.len()..].to_owned();
    let parts: Vec<&str> = rest.split('/').collect();
    match parts.as_slice() {
        ["board"] => control(app, &mut req).await,
        ["board", "stream", id] => stream(app, &mut req, id).await,
        ["lab", board] => lab(app, &mut req, board),
        ["boards"] => boards(app, &req),
        _ => text(StatusCode::NOT_FOUND, "not found"),
    }
}

async fn board_auth(app: &App, req: &Request<Incoming>) -> Result<String, Response<Body>> {
    let uri = req.uri().path_and_query().map_or("", |p| p.as_str());
    app.auth
        .board(req.headers(), req.method().as_str(), uri)
        .await
        .map_err(denied)
}

async fn control(app: &Arc<App>, req: &mut Request<Incoming>) -> Response<Body> {
    let board = match board_auth(app, req).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    let (answer, on) = match accept(req) {
        Ok(x) => x,
        Err(r) => return r,
    };
    let app = app.clone();
    tokio::spawn(async move {
        let Some(mut ws) = open(on).await else { return };
        let generation = app.hub.generation.fetch_add(1, Ordering::Relaxed);
        let (tx, mut rx) = mpsc::channel(16);
        if let Ok(mut boards) = app.hub.boards.lock() {
            // A newer connection replaces an older one; the older loop ends
            // when its sender is dropped here.
            boards.insert(board.clone(), Board { generation, tx });
        }
        eprintln!("tunnel board {} connected", short(&board));
        let mut ping = pinger();
        let mut heard = Instant::now();
        loop {
            tokio::select! {
                out = rx.recv() => match out {
                    Some(m) => if ws.send(m).await.is_err() { break },
                    None => break,
                },
                got = ws.next() => match got {
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                    Some(Ok(_)) => heard = Instant::now(),
                },
                _ = ping.tick() => {
                    if heard.elapsed() > SILENT_LIMIT
                        || ws.send(Message::Ping(Bytes::new())).await.is_err()
                    {
                        break;
                    }
                }
            }
        }
        let _ = ws.close(None).await;
        if let Ok(mut boards) = app.hub.boards.lock()
            && boards
                .get(&board)
                .is_some_and(|b| b.generation == generation)
        {
            boards.remove(&board);
        }
        eprintln!("tunnel board {} gone", short(&board));
    });
    answer
}

async fn stream(app: &Arc<App>, req: &mut Request<Incoming>, id: &str) -> Response<Body> {
    let board = match board_auth(app, req).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    let known = app
        .hub
        .pending
        .lock()
        .is_ok_and(|p| p.get(id).is_some_and(|p| p.board == board));
    if !known {
        return text(StatusCode::NOT_FOUND, "no such stream");
    }
    let (answer, on) = match accept(req) {
        Ok(x) => x,
        Err(r) => return r,
    };
    let (app, id) = (app.clone(), id.to_owned());
    tokio::spawn(async move {
        let Some(ws) = open(on).await else { return };
        let waiting = app.hub.pending.lock().ok().and_then(|mut p| p.remove(&id));
        if let Some(p) = waiting {
            if let Err(mut ws) = p.tx.send(ws) {
                let _ = ws.close(None).await;
            }
        } else {
            let mut ws = ws;
            let _ = ws.close(None).await;
        }
    });
    answer
}

fn lab(app: &Arc<App>, req: &mut Request<Incoming>, wanted: &str) -> Response<Body> {
    if let Err(d) = app.auth.lab(req.headers()) {
        return denied(d);
    }
    let found: Vec<(String, mpsc::Sender<Message>)> = app.hub.boards.lock().map_or_else(
        |_| Vec::new(),
        |boards| {
            boards
                .iter()
                .filter(|(id, _)| wanted.len() >= 8 && id.starts_with(wanted))
                .map(|(id, b)| (id.clone(), b.tx.clone()))
                .collect()
        },
    );
    let [(board, control)] = found.as_slice() else {
        return text(StatusCode::NOT_FOUND, "board not connected");
    };
    let (answer, on) = match accept(req) {
        Ok(x) => x,
        Err(r) => return r,
    };
    let (app, board, control) = (app.clone(), board.clone(), control.clone());
    tokio::spawn(async move {
        let Some(mut lab) = open(on).await else {
            return;
        };
        let id = random_id();
        let (at, sig) = tp_signing::sign_tunnel_open(&app.signer, &board, &id, SystemTime::now());
        let (tx, rx) = oneshot::channel();
        if let Ok(mut p) = app.hub.pending.lock() {
            p.insert(
                id.clone(),
                Pending {
                    board: board.clone(),
                    tx,
                },
            );
        }
        let ask = serde_json::json!({ "t": "open", "id": id, "at": at, "sig": sig });
        let sent = tokio::time::timeout(OPEN_WAIT, control.send(Message::text(ask.to_string())))
            .await
            .is_ok_and(|r| r.is_ok());
        // A replaced control connection must not live on through this sender.
        drop(control);
        let answered = if sent {
            tokio::time::timeout(OPEN_WAIT, rx)
                .await
                .ok()
                .and_then(Result::ok)
        } else {
            None
        };
        if let Ok(mut p) = app.hub.pending.lock() {
            p.remove(&id);
        }
        if let Some(board_side) = answered {
            eprintln!("tunnel stream to {} open", short(&board));
            splice(lab, board_side).await;
            eprintln!("tunnel stream to {} closed", short(&board));
        } else {
            eprintln!("tunnel board {} did not answer", short(&board));
            let _ = lab.close(None).await;
        }
    });
    answer
}

fn boards(app: &Arc<App>, req: &Request<Incoming>) -> Response<Body> {
    if let Err(d) = app.auth.lab(req.headers()) {
        return denied(d);
    }
    let mut ids: Vec<String> = app
        .hub
        .boards
        .lock()
        .map_or_else(|_| Vec::new(), |b| b.keys().cloned().collect());
    ids.sort();
    let body = serde_json::json!({ "boards": ids }).to_string();
    json(StatusCode::OK, body)
}

enum Step {
    Pass(Message),
    Skip,
    End,
}

fn step(got: Option<Result<Message, tokio_tungstenite::tungstenite::Error>>) -> Step {
    match got {
        Some(Ok(m @ Message::Binary(_))) => Step::Pass(m),
        Some(Ok(Message::Text(_) | Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => {
            Step::Skip
        }
        Some(Ok(Message::Close(_)) | Err(_)) | None => Step::End,
    }
}

/// Passes binary messages both ways until either side ends. Each direction
/// is its own pump, so a full send one way never stops the other way from
/// draining (rsync and VS Code fill both at once).
async fn splice(a: Ws, b: Ws) {
    let (mut a_tx, mut a_rx) = a.split();
    let (mut b_tx, mut b_rx) = b.split();
    tokio::select! {
        () = pump(&mut a_rx, &mut b_tx) => {}
        () = pump(&mut b_rx, &mut a_tx) => {}
    }
    let close = async { tokio::join!(a_tx.close(), b_tx.close()) };
    let _ = tokio::time::timeout(Duration::from_secs(5), close).await;
}

/// One direction: `from`'s data to `to`, with pings to `to`. Ends when `from`
/// ends or stays silent (its peer pings every 25 s), or when `to` takes no
/// message for the silence limit.
async fn pump(from: &mut SplitStream<Ws>, to: &mut SplitSink<Ws, Message>) {
    let mut ping = pinger();
    let mut heard = Instant::now();
    loop {
        let out = tokio::select! {
            got = from.next() => {
                heard = Instant::now();
                match step(got) {
                    Step::Pass(m) => m,
                    Step::Skip => continue,
                    Step::End => return,
                }
            }
            _ = ping.tick() => {
                if heard.elapsed() > SILENT_LIMIT {
                    return;
                }
                Message::Ping(Bytes::new())
            }
        };
        if !matches!(
            tokio::time::timeout(SILENT_LIMIT, to.send(out)).await,
            Ok(Ok(()))
        ) {
            return;
        }
    }
}
