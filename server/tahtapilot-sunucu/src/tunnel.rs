//! The board tunnel.
//!
//! - `GET /v2/tunnel/board` (board, signed): the board's control WebSocket.
//!   The server sends `{"t":"open","id":…,"at":…,"sig":…}` on it when a
//!   computer asks for the board, signed with the server key the board
//!   already trusts (the MEB proxy can write into this TLS connection, so
//!   the board acts only on a signed `open`); nothing else travels on it.
//! - `GET /v2/tunnel/board/stream/{id}` (board, signed): the board answers an
//!   `open` with this WebSocket, carrying the bytes of its local SSH server.
//! - `GET /v2/tunnel/lab/{board}` (lab token or a let-in computer): the computer's WebSocket;
//!   `{board}` is the id or a unique prefix of a connected board.
//! - `GET /v2/tunnel/boards` (the same): the connected boards.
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
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Bytes, Incoming},
};
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio_tungstenite::tungstenite::Message;

use crate::{
    App,
    auth::{self, Denied},
    http::{self, Body, Reply, plain},
    short,
    ws::{Ws, accept, open},
};

/// How long a computer waits for the board to answer an `open`.
const OPEN_WAIT: Duration = Duration::from_secs(20);
/// Pings keep every hop busy: the MEB network drops a WebSocket idle 10 minutes.
const PING_EVERY: Duration = Duration::from_secs(25);
/// A control connection silent this long is dead.
const SILENT_LIMIT: Duration = Duration::from_secs(90);
/// SSH packets are at most 256 KiB; a WebSocket message here never is more.
const MAX_MESSAGE: usize = 1 << 20;

struct Board {
    generation: u64,
    tx: mpsc::Sender<Message>,
}

struct Pending {
    board: String,
    tx: oneshot::Sender<Ws>,
}

pub struct Hub {
    boards: Mutex<HashMap<String, Board>>,
    pending: Mutex<HashMap<String, Pending>>,
    generation: AtomicU64,
    /// Computers whose access has just been taken away.
    removed: broadcast::Sender<String>,
}

impl Default for Hub {
    fn default() -> Self {
        Self {
            boards: Mutex::default(),
            pending: Mutex::default(),
            generation: AtomicU64::default(),
            removed: broadcast::Sender::new(16),
        }
    }
}

impl Hub {
    /// Ends the computer's open streams.
    pub fn end(&self, computer: String) {
        let _ = self.removed.send(computer);
    }
}

/// Until the computer's access is taken away; never for the owner's own.
async fn put_out(computer: Option<String>, mut removed: broadcast::Receiver<String>) {
    let Some(computer) = computer else {
        return std::future::pending().await;
    };
    // Too many at once to have heard them all: it may have been among them.
    while removed.recv().await.is_ok_and(|id| id != computer) {}
}

fn denied(d: Denied) -> Response<Body> {
    match d {
        Denied::Unauthorized | Denied::Skew => plain(StatusCode::UNAUTHORIZED, "unauthorized"),
        Denied::Disabled => plain(StatusCode::NOT_FOUND, "not found"),
        Denied::Busy => plain(StatusCode::SERVICE_UNAVAILABLE, "busy"),
        Denied::Internal => plain(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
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

pub async fn handle(app: &Arc<App>, req: &mut Request<Incoming>, rest: &[&str]) -> Reply {
    if req.method() != Method::GET {
        let no = "method not allowed";
        return Err(plain(StatusCode::METHOD_NOT_ALLOWED, no));
    }
    match rest {
        ["board"] => control(app, req).await,
        ["board", "stream", id] => stream(app, req, id).await,
        ["lab", board] => lab(app, req, board).await,
        ["boards"] => boards(app, req).await,
        _ => Err(plain(StatusCode::NOT_FOUND, "not found")),
    }
}

async fn control(app: &Arc<App>, req: &mut Request<Incoming>) -> Reply {
    let board = auth::tunnel(app, req).await.map_err(denied)?;
    let (answer, on) = accept(req)?;
    let app = app.clone();
    tokio::spawn(async move {
        let Some(mut ws) = open(on, MAX_MESSAGE).await else {
            return;
        };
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
    Ok(answer)
}

async fn stream(app: &Arc<App>, req: &mut Request<Incoming>, id: &str) -> Reply {
    let board = auth::tunnel(app, req).await.map_err(denied)?;
    let known = app
        .hub
        .pending
        .lock()
        .is_ok_and(|p| p.get(id).is_some_and(|p| p.board == board));
    if !known {
        return Err(plain(StatusCode::NOT_FOUND, "no such stream"));
    }
    let (answer, on) = accept(req)?;
    let (app, id) = (app.clone(), id.to_owned());
    tokio::spawn(async move {
        let Some(ws) = open(on, MAX_MESSAGE).await else {
            return;
        };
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
    Ok(answer)
}

async fn lab(app: &Arc<App>, req: &mut Request<Incoming>, wanted: &str) -> Reply {
    // Listens first: a removal between the check and the stream counts too.
    let removed = app.hub.removed.subscribe();
    let computer = auth::tunnel_lab(app, req).await.map_err(|d| match d {
        Denied::Skew => plain(StatusCode::UNAUTHORIZED, "clock skew"),
        d => denied(d),
    })?;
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
        return Err(plain(StatusCode::NOT_FOUND, "board not connected"));
    };
    let (answer, on) = accept(req)?;
    let (app, board, control) = (app.clone(), board.clone(), control.clone());
    tokio::spawn(async move {
        let Some(mut lab) = open(on, MAX_MESSAGE).await else {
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
            splice(lab, board_side, put_out(computer, removed)).await;
            eprintln!("tunnel stream to {} closed", short(&board));
        } else {
            eprintln!("tunnel board {} did not answer", short(&board));
            let _ = lab.close(None).await;
        }
    });
    Ok(answer)
}

async fn boards(app: &Arc<App>, req: &Request<Incoming>) -> Reply {
    auth::tunnel_lab(app, req).await.map_err(denied)?;
    let mut ids: Vec<String> = app
        .hub
        .boards
        .lock()
        .map_or_else(|_| Vec::new(), |b| b.keys().cloned().collect());
    ids.sort();
    Ok(http::json(
        StatusCode::OK,
        &serde_json::json!({ "boards": ids }),
    ))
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

/// Passes binary messages both ways until either side or `stop` ends. Each direction
/// is its own pump, so a full send one way never stops the other way from
/// draining (rsync and VS Code fill both at once).
async fn splice(a: Ws, b: Ws, stop: impl Future<Output = ()>) {
    let (mut a_tx, mut a_rx) = a.split();
    let (mut b_tx, mut b_rx) = b.split();
    tokio::select! {
        () = pump(&mut a_rx, &mut b_tx) => {}
        () = pump(&mut b_rx, &mut a_tx) => {}
        () = stop => {}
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
