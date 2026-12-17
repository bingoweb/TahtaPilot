//! The edge forwards plain requests and upgraded connections to the origin
//! unchanged, except for the Host header.

use std::time::Duration;

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};

/// A raw HTTP/1.1 origin. Plain requests get their own request head back as
/// the body (plus the decoded size of a chunked body); an upgrade request to
/// `/refuse` gets 403; any other upgrade gets 101 and an echo of every byte.
async fn origin() -> String {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        loop {
            let (mut s, _) = l.accept().await.unwrap();
            tokio::spawn(async move {
                let head = read_until(&mut s, b"\r\n\r\n").await;
                let lower = head.to_ascii_lowercase();
                if lower.contains("upgrade: websocket") && head.starts_with("GET /refuse ") {
                    s.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 2\r\n\r\nno")
                        .await
                        .unwrap();
                } else if lower.contains("upgrade: websocket") {
                    s.write_all(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n")
                        .await
                        .unwrap();
                    let mut buf = [0u8; 1024];
                    loop {
                        let n = s.read(&mut buf).await.unwrap();
                        if n == 0 {
                            break;
                        }
                        s.write_all(&buf[..n]).await.unwrap();
                    }
                } else {
                    let body = if lower.contains("transfer-encoding: chunked") {
                        let raw = read_until(&mut s, b"0\r\n\r\n").await;
                        format!("{head}body={}", raw.matches('x').count())
                    } else {
                        head
                    };
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    );
                    s.write_all(resp.as_bytes()).await.unwrap();
                }
            });
        }
    });
    addr
}

async fn read_until(s: &mut TcpStream, end: &[u8]) -> String {
    let mut out = Vec::new();
    let mut b = [0u8; 1];
    while !out.ends_with(end) {
        if s.read(&mut b).await.unwrap() == 0 {
            break;
        }
        out.push(b[0]);
    }
    String::from_utf8(out).unwrap()
}

async fn edge(origin: &str) -> String {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap().to_string();
    let uri = format!("http://{origin}").parse().unwrap();
    tokio::spawn(tahtapilot_fly_edge::serve(l, uri));
    addr
}

async fn exchange(edge: &str, req: &[u8]) -> String {
    let mut s = TcpStream::connect(edge).await.unwrap();
    s.write_all(req).await.unwrap();
    let mut out = String::new();
    timeout(Duration::from_secs(5), s.read_to_string(&mut out))
        .await
        .unwrap()
        .unwrap();
    out
}

async fn get(edge: &str, path: &str) -> String {
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: board-facing.fly.dev\r\nCF-Connecting-IP: 203.0.113.7\r\nX-Probe: tahta\r\nConnection: close\r\n\r\n"
    );
    exchange(edge, req.as_bytes()).await
}

#[tokio::test]
async fn plain_request_keeps_path_query_and_headers_and_sets_origin_host() {
    let o = origin().await;
    let e = edge(&o).await;
    let out = get(&e, "/v1/board/poll?wait=25").await;
    assert!(out.starts_with("HTTP/1.1 200"), "{out}");
    let seen = out.split("\r\n\r\n").nth(1).unwrap().to_ascii_lowercase();
    assert!(
        seen.starts_with("get /v1/board/poll?wait=25 http/1.1"),
        "{seen}"
    );
    assert!(seen.contains(&format!("host: {o}\r\n")), "{seen}");
    assert!(!seen.contains("board-facing.fly.dev"), "{seen}");
    assert!(seen.contains("cf-connecting-ip: 203.0.113.7\r\n"), "{seen}");
    assert!(seen.contains("x-probe: tahta\r\n"), "{seen}");
}

#[tokio::test]
async fn streamed_request_body_reaches_the_origin_whole() {
    let o = origin().await;
    let e = edge(&o).await;
    let mut req = b"POST /v1/transfer/t HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n".to_vec();
    for _ in 0..40 {
        req.extend_from_slice(b"1000\r\n");
        req.extend_from_slice(&[b'x'; 0x1000]);
        req.extend_from_slice(b"\r\n");
    }
    req.extend_from_slice(b"0\r\n\r\n");
    let out = exchange(&e, &req).await;
    assert!(out.starts_with("HTTP/1.1 200"), "{out}");
    assert!(out.ends_with(&format!("body={}", 40 * 0x1000)), "{out}");
}

#[tokio::test]
async fn health_is_answered_by_the_edge() {
    let e = edge("127.0.0.1:9").await;
    let out = get(&e, tahtapilot_fly_edge::HEALTH_PATH).await;
    assert!(
        out.starts_with("HTTP/1.1 200") && out.ends_with("ok"),
        "{out}"
    );
}

#[tokio::test]
async fn unreachable_origin_is_a_bad_gateway() {
    let e = edge("127.0.0.1:9").await;
    assert!(get(&e, "/healthz").await.starts_with("HTTP/1.1 502"));
}

const UPGRADE: &str = "HTTP/1.1\r\nHost: x\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n";

#[tokio::test]
async fn upgraded_connection_carries_bytes_both_ways() {
    let o = origin().await;
    let e = edge(&o).await;
    let mut s = TcpStream::connect(&e).await.unwrap();
    s.write_all(format!("GET /v1/controller/ws {UPGRADE}").as_bytes())
        .await
        .unwrap();
    let head = timeout(Duration::from_secs(5), read_until(&mut s, b"\r\n\r\n"))
        .await
        .unwrap();
    assert!(head.starts_with("HTTP/1.1 101"), "{head}");
    for msg in [&b"merhaba"[..], &b"tahta"[..]] {
        s.write_all(msg).await.unwrap();
        let mut got = vec![0u8; msg.len()];
        timeout(Duration::from_secs(5), s.read_exact(&mut got))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(got, msg);
    }
}

#[tokio::test]
async fn refused_upgrade_returns_the_origin_answer() {
    let o = origin().await;
    let e = edge(&o).await;
    let mut s = TcpStream::connect(&e).await.unwrap();
    s.write_all(format!("GET /refuse {UPGRADE}").as_bytes())
        .await
        .unwrap();
    let head = timeout(Duration::from_secs(5), read_until(&mut s, b"\r\n\r\n"))
        .await
        .unwrap();
    assert!(head.starts_with("HTTP/1.1 403"), "{head}");
}
