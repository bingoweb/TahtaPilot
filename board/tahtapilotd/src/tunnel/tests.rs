use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::SystemTime;

use ed25519_dalek::SigningKey;
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};

use super::*;
use crate::config::parse_server_urls;
use crate::endpoints::Endpoints;

const HEALTH: &str = r#"{"ok":true,"product":"tahtapilot"}"#;

#[test]
fn ids_are_32_hex() {
    assert!(valid_id(&"0a".repeat(16)));
    assert!(!valid_id("../../etc"));
    assert!(!valid_id(&"0".repeat(31)));
}

/// A local server that upper-cases what it reads: the board's "SSH server".
async fn upper_server() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let (mut s, _) = listener.accept().await.unwrap();
            tokio::spawn(async move {
                let mut buf = [0u8; 1024];
                while let Ok(n) = s.read(&mut buf).await {
                    if n == 0 {
                        break;
                    }
                    let up = buf[..n].to_ascii_uppercase();
                    if s.write_all(&up).await.is_err() {
                        break;
                    }
                }
            });
        }
    });
    addr
}

/// The key `an_open_reaches_the_local_server` gives the board for the server.
const SERVER: [u8; 32] = [9; 32];

/// The server's side: `/healthz`, then the control WebSocket that sends an
/// unsigned `open`, a signed one and the signed one again and then closes;
/// the board's next control connection gets the signed one once more. Only
/// one stream should follow; reports what came back on it and counts the
/// streams and control connections the board opened.
async fn tunnel_server(
    key: SigningKey,
    done: mpsc::Sender<Vec<u8>>,
) -> (String, Arc<AtomicUsize>, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let id = "0123456789abcdef0123456789abcdef";
    let forged = "fedcba9876543210fedcba9876543210";
    let board = tp_protocol::sha256_hex(key.verifying_key().as_bytes());
    let streams = Arc::new(AtomicUsize::new(0));
    let counted = streams.clone();
    let controls = Arc::new(AtomicUsize::new(0));
    let reconnects = controls.clone();
    let server = SigningKey::from_bytes(&SERVER);
    let (at, sig) = tp_signing::sign_tunnel_open(&server, &board, id, SystemTime::now());
    let open = format!(r#"{{"t":"open","id":"{id}","at":{at},"sig":"{sig}"}}"#);
    tokio::spawn(async move {
        loop {
            let (mut s, _) = listener.accept().await.unwrap();
            let mut head = [0u8; 16];
            let n = s.peek(&mut head).await.unwrap();
            if head[..n].starts_with(b"GET /healthz") {
                let mut req = [0u8; 2048];
                let _ = s.read(&mut req).await;
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{HEALTH}",
                    HEALTH.len()
                );
                let _ = s.write_all(reply.as_bytes()).await;
                continue;
            }
            let key = key.clone();
            let done = done.clone();
            let board = board.clone();
            let counted = counted.clone();
            let reconnects = reconnects.clone();
            let open = open.clone();
            tokio::spawn(async move {
                let mut path = String::new();
                let check = |req: &Request, resp: Response| {
                    let h = |n: &str| req.headers().get(n).unwrap().to_str().unwrap();
                    let uri = req.uri().to_string();
                    tp_signing::verify_signature(
                        &key.verifying_key(),
                        "GET",
                        &uri,
                        h(HEADER_TIME),
                        h(HEADER_SIG),
                        b"",
                    )
                    .expect("signed tunnel request");
                    path = uri;
                    Ok(resp)
                };
                let mut ws = tokio_tungstenite::accept_hdr_async(s, check).await.unwrap();
                if path.starts_with("/v2/tunnel/board?") {
                    if reconnects.fetch_add(1, Ordering::SeqCst) > 0 {
                        // The replay on a new control connection.
                        ws.send(Message::text(open)).await.unwrap();
                        while let Some(Ok(_)) = ws.next().await {}
                        return;
                    }
                    let server = SigningKey::from_bytes(&SERVER);
                    let (at, _) =
                        tp_signing::sign_tunnel_open(&server, &board, forged, SystemTime::now());
                    let wrong = SigningKey::from_bytes(&[1; 32]);
                    let (_, bad) =
                        tp_signing::sign_tunnel_open(&wrong, &board, forged, SystemTime::now());
                    let unsigned =
                        format!(r#"{{"t":"open","id":"{forged}","at":{at},"sig":"{bad}"}}"#);
                    ws.send(Message::text(unsigned)).await.unwrap();
                    ws.send(Message::text(open.clone())).await.unwrap();
                    ws.send(Message::text(open)).await.unwrap();
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    let _ = ws.close(None).await;
                } else {
                    counted.fetch_add(1, Ordering::SeqCst);
                    assert!(path.starts_with(&format!("/v2/tunnel/board/stream/{id}?n=")));
                    ws.send(Message::binary(b"merhaba".to_vec())).await.unwrap();
                    while let Some(Ok(m)) = ws.next().await {
                        if let Message::Binary(b) = m {
                            done.send(b.to_vec()).await.unwrap();
                            break;
                        }
                    }
                }
            });
        }
    });
    (origin, streams, controls)
}

#[tokio::test]
async fn an_open_reaches_the_local_server() {
    let key = SigningKey::from_bytes(&[4; 32]);
    let (done, mut got) = mpsc::channel(1);
    let (origin, streams, controls) = tunnel_server(key.clone(), done).await;
    let endpoints = Arc::new(Endpoints::new(parse_server_urls(&origin).unwrap()));
    endpoints.select().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let carrier = Arc::new(LongPoll::new(
        endpoints,
        key.clone(),
        tp_protocol::sha256_hex(key.verifying_key().as_bytes()),
        SigningKey::from_bytes(&SERVER).verifying_key(),
        dir.path().to_owned(),
    ));
    let target = upper_server().await;
    tokio::spawn(run(carrier, Target::Port(target)));
    let back = tokio::time::timeout(Duration::from_secs(10), got.recv())
        .await
        .expect("the stream answered")
        .unwrap();
    assert_eq!(back, b"MERHABA");
    // The forged `open` and the repeated ones, also after the board
    // reconnected, opened nothing.
    for _ in 0..100 {
        if controls.load(Ordering::SeqCst) >= 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        controls.load(Ordering::SeqCst) >= 2,
        "the board reconnected"
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(streams.load(Ordering::SeqCst), 1);
}
