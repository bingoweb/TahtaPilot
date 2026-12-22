//! The board's end of the tunnel (`server/tahtapilot-sunucu/src/tunnel.rs`).
//!
//! The board keeps one signed WebSocket open to the server. When a computer
//! asks for the board (`ssh tahta`), the server sends an `open` signed with
//! its key; the board connects to its own SSH server on loopback and carries
//! its bytes in a second signed WebSocket. Nothing else is ever opened:
//! everything the MEB network could read here is SSH, encrypted end to end.
//! The MEB proxy can write into the TLS connection, so an `open` without the
//! server's signature, or one seen before, is dropped.

use std::collections::HashMap;
#[cfg(any(not(windows), test))]
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt as _, StreamExt as _};
use reqwest::header::{
    CONNECTION, SEC_WEBSOCKET_ACCEPT, SEC_WEBSOCKET_KEY, SEC_WEBSOCKET_VERSION, UPGRADE,
};
use reqwest::{Client, StatusCode};
use serde::Deserialize;
use tokio::io::{
    AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _, ReadHalf, WriteHalf,
};
#[cfg(any(not(windows), test))]
use tokio::net::TcpStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::{Role, WebSocketConfig};
use tp_signing::{HEADER_BOARD, HEADER_SIG, HEADER_TIME};

use crate::daemon::sample;
use crate::net;
use crate::transport::{LongPoll, backoff};

/// Pings keep every hop busy: the MEB network drops a WebSocket idle 10 minutes.
const PING_EVERY: Duration = Duration::from_secs(25);
/// A control connection silent this long is dead.
const SILENT_LIMIT: Duration = Duration::from_secs(90);
/// The longest wait between two connection attempts.
const RETRY_CAP: Duration = Duration::from_secs(60);
/// A connection that lived this long was a success: start the waits again.
const STABLE: Duration = Duration::from_secs(120);
/// The longest a WebSocket handshake may take before the attempt is dropped.
const CONNECT_LIMIT: Duration = Duration::from_secs(30);
/// How long a used `open` id is remembered: past this its signature is too old.
const REMEMBER: Duration = Duration::from_secs(400);
const MAX_MESSAGE: usize = 1 << 20;
/// One read from SSH; one WebSocket message.
const CHUNK: usize = 64 * 1024;

type Ws = WebSocketStream<reqwest::Upgraded>;

/// Both directions of one local connection, however it was made.
trait Local: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Local for T {}

/// Where an `open` is carried to.
#[derive(Clone)]
pub enum Target {
    /// A server on this computer's loopback (OpenSSH on Pardus). A Windows
    /// board has none: only its tests carry bytes to a port.
    #[cfg(any(not(windows), test))]
    Port(SocketAddr),
    /// The server inside this service, reached through memory: no port.
    #[cfg(windows)]
    Inside(crate::winssh::Inside),
}

impl Target {
    #[cfg_attr(
        all(windows, not(test)),
        expect(
            clippy::unused_async,
            clippy::unused_async_trait_impl,
            reason = "only the in-memory target is left"
        )
    )]
    async fn connect(&self) -> Result<Box<dyn Local>, String> {
        match self {
            #[cfg(any(not(windows), test))]
            Self::Port(addr) => {
                let tcp = tokio::time::timeout(Duration::from_secs(5), TcpStream::connect(addr))
                    .await
                    .map_err(|_| "timed out".to_owned())?
                    .map_err(|e| e.to_string())?;
                let _ = tcp.set_nodelay(true);
                Ok(Box::new(tcp))
            }
            #[cfg(windows)]
            Self::Inside(inside) => Ok(Box::new(inside.connect())),
        }
    }
}

#[derive(Deserialize)]
struct Open {
    t: String,
    id: String,
    at: i64,
    sig: String,
}

fn ws_config() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE))
}

fn pinger() -> tokio::time::Interval {
    tokio::time::interval_at(tokio::time::Instant::now() + PING_EVERY, PING_EVERY)
}

/// Keeps the control connection open for the life of the service.
pub async fn run(carrier: Arc<LongPoll>, target: Target) {
    let client = net::upgrade_client();
    let mut attempt = 0u32;
    // Kept across reconnects: a captured `open` replayed on a new control
    // connection must not open a stream either.
    let mut used: HashMap<String, Instant> = HashMap::new();
    loop {
        let started = Instant::now();
        match control(&carrier, &client, &target, &mut used).await {
            Ok(()) => tracing::info!("tunnel closed"),
            Err(e) => tracing::warn!(err = %e, "tunnel"),
        }
        if started.elapsed() > STABLE {
            attempt = 0;
        }
        tokio::time::sleep(backoff(attempt, RETRY_CAP, sample())).await;
        attempt = attempt.saturating_add(1);
    }
}

async fn control(
    carrier: &Arc<LongPoll>,
    client: &Client,
    target: &Target,
    used: &mut HashMap<String, Instant>,
) -> Result<(), String> {
    let mut ws = connect(carrier, client, "/v2/tunnel/board").await?;
    tracing::info!("tunnel open");
    let mut ping = pinger();
    let mut heard = Instant::now();
    loop {
        tokio::select! {
            got = ws.next() => match got {
                Some(Ok(Message::Text(t))) => {
                    heard = Instant::now();
                    used.retain(|_, at| at.elapsed() < REMEMBER);
                    match serde_json::from_str::<Open>(&t) {
                        Ok(o) if o.t == "open"
                            && valid_id(&o.id)
                            && carrier.tunnel_open_signed(&o.id, o.at, &o.sig)
                            && !used.contains_key(&o.id) =>
                        {
                            used.insert(o.id.clone(), Instant::now());
                            tokio::spawn(stream(carrier.clone(), client.clone(), o.id, target.clone()));
                        }
                        _ => tracing::warn!("tunnel: unsigned, repeated or unknown message"),
                    }
                }
                Some(Ok(Message::Close(_))) | None => return Ok(()),
                Some(Ok(_)) => heard = Instant::now(),
                Some(Err(e)) => return Err(e.to_string()),
            },
            _ = ping.tick() => {
                if heard.elapsed() > SILENT_LIMIT {
                    return Err("server silent".into());
                }
                ws.send(Message::Ping(Vec::new().into())).await.map_err(|e| e.to_string())?;
            }
        }
    }
}

fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Opens a signed WebSocket on the current server address; an answer that
/// never comes ends the attempt instead of the tunnel.
async fn connect(carrier: &LongPoll, client: &Client, path: &str) -> Result<Ws, String> {
    tokio::time::timeout(CONNECT_LIMIT, handshake(carrier, client, path))
        .await
        .map_err(|_| "websocket handshake timed out".to_owned())?
}

async fn handshake(carrier: &LongPoll, client: &Client, path: &str) -> Result<Ws, String> {
    let signed = carrier
        .signed_get(path)
        .ok_or_else(|| "no server address yet".to_owned())?;
    let mut nonce = [0u8; 16];
    getrandom::fill(&mut nonce).map_err(|e| e.to_string())?;
    let key = STANDARD.encode(nonce);
    let response = client
        .get(&signed.url)
        .header(CONNECTION, "Upgrade")
        .header(UPGRADE, "websocket")
        .header(SEC_WEBSOCKET_VERSION, "13")
        .header(SEC_WEBSOCKET_KEY, &key)
        .header(HEADER_BOARD, &signed.board)
        .header(HEADER_TIME, &signed.time)
        .header(HEADER_SIG, &signed.sig)
        .send()
        .await
        .map_err(|e| net::describe(&e))?;
    if response.status() != StatusCode::SWITCHING_PROTOCOLS {
        return Err(format!("HTTP {}", response.status().as_u16()));
    }
    let accepted = response
        .headers()
        .get(SEC_WEBSOCKET_ACCEPT)
        .is_some_and(|v| v.as_bytes() == derive_accept_key(key.as_bytes()).as_bytes());
    if !accepted {
        return Err("bad websocket accept".into());
    }
    let upgraded = response.upgrade().await.map_err(|e| net::describe(&e))?;
    Ok(WebSocketStream::from_raw_socket(upgraded, Role::Client, Some(ws_config())).await)
}

/// One SSH connection: the local server's bytes in a WebSocket.
async fn stream(carrier: Arc<LongPoll>, client: Client, id: String, target: Target) {
    let local = match target.connect().await {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!(err = %e, "tunnel: local server");
            return;
        }
    };
    let ws = match connect(&carrier, &client, &format!("/v2/tunnel/board/stream/{id}")).await {
        Ok(ws) => ws,
        Err(e) => {
            tracing::warn!(err = %e, "tunnel stream");
            return;
        }
    };
    tracing::info!("tunnel stream open");
    splice(local, ws).await;
    tracing::info!("tunnel stream closed");
}

/// Each direction is its own pump, so a full send one way never stops the
/// other way from draining (rsync and VS Code fill both at once).
async fn splice(local: Box<dyn Local>, ws: Ws) {
    let (mut read, mut write) = tokio::io::split(local);
    let (mut tx, mut rx) = ws.split();
    tokio::select! {
        () = up(&mut read, &mut tx) => {}
        () = down(&mut rx, &mut write) => {}
    }
    let _ = tokio::time::timeout(Duration::from_secs(5), tx.close()).await;
    let _ = write.shutdown().await;
}

/// SSH to the server, with pings; a server that takes nothing for the
/// silence limit is gone.
async fn up(read: &mut ReadHalf<Box<dyn Local>>, tx: &mut SplitSink<Ws, Message>) {
    let mut buf = vec![0u8; CHUNK];
    let mut ping = pinger();
    loop {
        let out = tokio::select! {
            n = read.read(&mut buf) => match n {
                Ok(0) | Err(_) => return,
                Ok(n) => Message::binary(buf[..n].to_vec()),
            },
            _ = ping.tick() => Message::Ping(Vec::new().into()),
        };
        if !matches!(
            tokio::time::timeout(SILENT_LIMIT, tx.send(out)).await,
            Ok(Ok(()))
        ) {
            return;
        }
    }
}

/// The server to SSH; the server pings every 25 s, so silence means it is gone.
async fn down(rx: &mut SplitStream<Ws>, write: &mut WriteHalf<Box<dyn Local>>) {
    loop {
        match tokio::time::timeout(SILENT_LIMIT, rx.next()).await {
            Ok(Some(Ok(Message::Binary(b)))) => {
                if !matches!(
                    tokio::time::timeout(SILENT_LIMIT, write.write_all(&b)).await,
                    Ok(Ok(()))
                ) {
                    return;
                }
            }
            Ok(Some(Ok(Message::Close(_)) | Err(_)) | None) | Err(_) => return,
            Ok(Some(Ok(_))) => {}
        }
    }
}

#[cfg(test)]
mod tests;
