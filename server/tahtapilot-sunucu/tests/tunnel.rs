//! The Rust server end to end: a fake Go origin, a fake board on the tunnel
//! and a computer reaching the board through it.

use std::{
    convert::Infallible,
    net::SocketAddr,
    time::{Duration, SystemTime},
};

use ed25519_dalek::{SigningKey, VerifyingKey};
use futures_util::{SinkExt as _, StreamExt as _};
use http_body_util::Full;
use hyper::{Response, body::Bytes, server::conn::http1, service::service_fn};
use hyper_util::rt::TokioIo;
use tahtapilot_sunucu::{Config, HEALTH_PATH, serve};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, client::IntoClientRequest as _, http::HeaderValue},
};

const TOKEN: &str = "lab-secret";

type Client = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Fixture {
    addr: SocketAddr,
    key: SigningKey,
    board: String,
    server: VerifyingKey,
    _dir: tempfile::TempDir,
}

/// A second enrolled board.
const OTHER_KEY: [u8; 32] = [5; 32];

fn other_board() -> String {
    "cd".repeat(32)
}

async fn origin() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let (s, _) = listener.accept().await.unwrap();
            tokio::spawn(async move {
                let svc = service_fn(|req: hyper::Request<hyper::body::Incoming>| async move {
                    let host = req
                        .headers()
                        .get(hyper::header::HOST)
                        .and_then(|h| h.to_str().ok())
                        .unwrap_or_default()
                        .to_owned();
                    let body = format!("go {} host={host}", req.uri());
                    Ok::<_, Infallible>(Response::new(Full::new(Bytes::from(body))))
                });
                let _ = http1::Builder::new()
                    .serve_connection(TokioIo::new(s), svc)
                    .await;
            });
        }
    });
    format!("http://{addr}")
}

async fn start() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("server.db");
    let key = SigningKey::from_bytes(&[7u8; 32]);
    let board = "ab".repeat(32);
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         CREATE TABLE boards (id TEXT PRIMARY KEY NOT NULL, public_key BLOB NOT NULL UNIQUE,
            name TEXT NOT NULL, enrolled_at INTEGER NOT NULL, last_seen_at INTEGER);",
    )
    .unwrap();
    for (id, k) in [
        (board.clone(), key.clone()),
        (other_board(), SigningKey::from_bytes(&OTHER_KEY)),
    ] {
        conn.execute(
            "INSERT INTO boards (id, public_key, name, enrolled_at) VALUES (?1, ?2, 'Tahta', 0)",
            rusqlite::params![id, k.verifying_key().as_bytes().to_vec()],
        )
        .unwrap();
    }
    drop(conn);
    let server_key = dir.path().join("server_key.json");
    let identity = tp_signing::Identity::generate(SystemTime::now()).unwrap();
    identity.save(&server_key).unwrap();
    let config = Config {
        origin: origin().await.parse().unwrap(),
        db,
        server_key,
        web: dir.path().join("web"),
        releases: String::new(),
        lab_token: TOKEN.into(),
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(serve(listener, config));
    // The server refuses signatures made before it started (D2), to the second.
    tokio::time::sleep(Duration::from_millis(1100)).await;
    Fixture {
        addr,
        key,
        board,
        server: identity.public(),
        _dir: dir,
    }
}

fn nonce() -> String {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).unwrap();
    u64::from_le_bytes(b).to_string()
}

async fn board_ws(f: &Fixture, path: &str) -> Result<Client, u16> {
    let uri = format!("{path}?n={}", nonce());
    signed_ws(f, &uri).await
}

async fn signed_ws(f: &Fixture, uri: &str) -> Result<Client, u16> {
    let (time, sig) = tp_signing::sign(&f.key, "GET", uri, SystemTime::now(), b"");
    connect(signed_request(f, uri, &time, &sig)).await
}

fn signed_request(
    f: &Fixture,
    uri: &str,
    time: &str,
    sig: &str,
) -> tokio_tungstenite::tungstenite::handshake::client::Request {
    let mut req = format!("ws://{}{uri}", f.addr)
        .into_client_request()
        .unwrap();
    let h = req.headers_mut();
    h.insert("X-TP-Board", HeaderValue::from_str(&f.board).unwrap());
    h.insert("X-TP-Time", HeaderValue::from_str(time).unwrap());
    h.insert("X-TP-Sig", HeaderValue::from_str(sig).unwrap());
    req
}

async fn connect(
    req: tokio_tungstenite::tungstenite::handshake::client::Request,
) -> Result<Client, u16> {
    match connect_async(req).await {
        Ok((ws, _)) => Ok(ws),
        Err(tokio_tungstenite::tungstenite::Error::Http(r)) => Err(r.status().as_u16()),
        Err(e) => panic!("connect: {e}"),
    }
}

async fn lab_ws(f: &Fixture, board: &str, token: &str) -> Result<Client, u16> {
    let mut req = format!("ws://{}/v2/tunnel/lab/{board}", f.addr)
        .into_client_request()
        .unwrap();
    req.headers_mut().insert(
        "Authorization",
        HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
    );
    connect(req).await
}

/// The id of a signed `open`, checked as the board checks it.
fn opened(f: &Fixture, t: &str) -> String {
    let v: serde_json::Value = serde_json::from_str(t).unwrap();
    assert_eq!(v["t"], "open");
    let id = v["id"].as_str().unwrap().to_owned();
    tp_signing::verify_tunnel_open(
        &f.server,
        &f.board,
        &id,
        v["at"].as_i64().unwrap(),
        v["sig"].as_str().unwrap(),
        SystemTime::now(),
    )
    .unwrap();
    id
}

fn copy(f: &Fixture) -> Fixture {
    Fixture {
        addr: f.addr,
        key: f.key.clone(),
        board: f.board.clone(),
        server: f.server,
        _dir: tempfile::tempdir().unwrap(),
    }
}

/// A board that answers every `open` with a stream echoing in upper case.
fn run_board(f: &Fixture, mut control: Client) {
    let f = copy(f);
    tokio::spawn(async move {
        while let Some(Ok(m)) = control.next().await {
            let Message::Text(t) = m else { continue };
            let id = opened(&f, &t);
            let mut s = board_ws(&f, &format!("/v2/tunnel/board/stream/{id}"))
                .await
                .unwrap();
            tokio::spawn(async move {
                while let Some(Ok(m)) = s.next().await {
                    if let Message::Binary(b) = m {
                        let up = b.to_ascii_uppercase();
                        s.send(Message::binary(up)).await.unwrap();
                    }
                }
            });
        }
    });
}

/// The next data message, pings skipped.
async fn binary(ws: &mut Client) -> Message {
    loop {
        let m = ws.next().await.unwrap().unwrap();
        if m.is_binary() {
            return m;
        }
    }
}

async fn wait_connected(f: &Fixture) {
    for _ in 0..50 {
        let body = get(f, "/v2/tunnel/boards", Some(TOKEN)).await.1;
        if body.contains(&f.board) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("board never listed");
}

async fn get(f: &Fixture, path: &str, token: Option<&str>) -> (u16, String) {
    let mut s = TcpStream::connect(f.addr).await.unwrap();
    let auth = token.map_or(String::new(), |t| format!("Authorization: Bearer {t}\r\n"));
    let req = format!("GET {path} HTTP/1.1\r\nHost: x\r\n{auth}Connection: close\r\n\r\n");
    tokio::io::AsyncWriteExt::write_all(&mut s, req.as_bytes())
        .await
        .unwrap();
    let mut out = String::new();
    tokio::io::AsyncReadExt::read_to_string(&mut s, &mut out)
        .await
        .unwrap();
    let status = out[9..12].parse().unwrap();
    (status, out)
}

#[tokio::test]
async fn computer_reaches_the_board_through_the_tunnel() {
    let f = start().await;
    let control = board_ws(&f, "/v2/tunnel/board").await.unwrap();
    run_board(&f, control);
    wait_connected(&f).await;

    let mut lab = lab_ws(&f, &f.board[..8], TOKEN).await.unwrap();
    lab.send(Message::binary(b"merhaba".to_vec()))
        .await
        .unwrap();
    let got = binary(&mut lab).await;
    assert_eq!(got, Message::binary(b"MERHABA".to_vec()));
    // A second stream at the same time works too.
    let mut lab2 = lab_ws(&f, &f.board, TOKEN).await.unwrap();
    lab2.send(Message::binary(vec![b'x'; 300_000]))
        .await
        .unwrap();
    let got = binary(&mut lab2).await;
    assert_eq!(got, Message::binary(vec![b'X'; 300_000]));
    lab.send(Message::binary(b"ok".to_vec())).await.unwrap();
    assert_eq!(binary(&mut lab).await, Message::binary(b"OK".to_vec()));
}

#[tokio::test]
async fn refusals() {
    let f = start().await;
    // Wrong token, no token, an unknown board, a board that is not connected.
    assert_eq!(lab_ws(&f, &f.board, "wrong").await.err(), Some(401));
    assert_eq!(get(&f, "/v2/tunnel/boards", None).await.0, 401);
    assert_eq!(lab_ws(&f, &f.board, TOKEN).await.err(), Some(404));
    assert_eq!(lab_ws(&f, "abab", TOKEN).await.err(), Some(404));
    // An unsigned board request, and a replayed signed one.
    let mut req = format!("ws://{}/v2/tunnel/board", f.addr)
        .into_client_request()
        .unwrap();
    req.headers_mut()
        .insert("X-TP-Board", HeaderValue::from_str(&f.board).unwrap());
    assert_eq!(connect(req).await.err(), Some(401));
    let uri = format!("/v2/tunnel/board?n={}", nonce());
    let (time, sig) = tp_signing::sign(&f.key, "GET", &uri, SystemTime::now(), b"");
    let first = connect(signed_request(&f, &uri, &time, &sig))
        .await
        .unwrap();
    drop(first);
    let again = signed_request(&f, &uri, &time, &sig);
    assert_eq!(connect(again).await.err(), Some(401));
    // A stream nobody asked for.
    let id = "0".repeat(32);
    assert_eq!(
        board_ws(&f, &format!("/v2/tunnel/board/stream/{id}"))
            .await
            .err(),
        Some(404)
    );
}

#[tokio::test]
async fn everything_else_goes_to_go() {
    let f = start().await;
    let (status, body) = get(&f, "/v1/board/poll?cursor=3", None).await;
    assert_eq!(status, 200);
    // The phone's Host reaches Go unchanged: Go checks Origin against it.
    assert!(
        body.ends_with("go /v1/board/poll?cursor=3 host=x"),
        "{body}"
    );
    let (status, body) = get(&f, HEALTH_PATH, None).await;
    assert_eq!(status, 200);
    let json = &body[body.find("\r\n\r\n").unwrap() + 4..];
    let v: serde_json::Value = serde_json::from_str(json).unwrap();
    assert_eq!(v["product"], "tahtapilot-sunucu");
    assert_eq!(v["version"], tahtapilot_sunucu::VERSION);
}

#[tokio::test]
async fn a_stream_belongs_to_its_board() {
    let f = start().await;
    let mut control = board_ws(&f, "/v2/tunnel/board").await.unwrap();
    wait_connected(&f).await;
    let lab = tokio::spawn({
        let (addr, board) = (f.addr, f.board.clone());
        async move {
            let f = Fixture {
                addr,
                key: SigningKey::from_bytes(&[0; 32]),
                board,
                server: SigningKey::from_bytes(&[0; 32]).verifying_key(),
                _dir: tempfile::tempdir().unwrap(),
            };
            lab_ws(&f, &f.board, TOKEN).await
        }
    });
    let id = loop {
        if let Some(Ok(Message::Text(t))) = control.next().await {
            break opened(&f, &t);
        }
    };
    // Another enrolled board cannot take this board's stream.
    let other = Fixture {
        addr: f.addr,
        key: SigningKey::from_bytes(&OTHER_KEY),
        board: other_board(),
        server: f.server,
        _dir: tempfile::tempdir().unwrap(),
    };
    let path = format!("/v2/tunnel/board/stream/{id}");
    assert_eq!(board_ws(&other, &path).await.err(), Some(404));
    // The right board still can.
    let mut s = board_ws(&f, &path).await.unwrap();
    let mut lab = lab.await.unwrap().unwrap();
    lab.send(Message::binary(b"a".to_vec())).await.unwrap();
    assert_eq!(binary(&mut s).await, Message::binary(b"a".to_vec()));
}

#[tokio::test]
async fn a_newer_control_connection_replaces_the_older() {
    let f = start().await;
    let old = board_ws(&f, "/v2/tunnel/board").await.unwrap();
    wait_connected(&f).await;
    let new = board_ws(&f, "/v2/tunnel/board").await.unwrap();
    run_board(&f, new);
    // The older one ending must not take the newer one's place with it.
    drop(old);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let mut lab = lab_ws(&f, &f.board, TOKEN).await.unwrap();
    lab.send(Message::binary(b"yeni".to_vec())).await.unwrap();
    assert_eq!(binary(&mut lab).await, Message::binary(b"YENI".to_vec()));
}

#[tokio::test]
async fn signatures_from_before_the_start_are_refused() {
    let f = start().await;
    let uri = format!("/v2/tunnel/board?n={}", nonce());
    let before = SystemTime::now() - Duration::from_secs(5);
    let (time, sig) = tp_signing::sign(&f.key, "GET", &uri, before, b"");
    assert_eq!(
        connect(signed_request(&f, &uri, &time, &sig)).await.err(),
        Some(401)
    );
}
