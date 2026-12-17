//! The computer's end of the board tunnel: joins standard input and output to
//! the board's SSH server through the Rust server (`/v2/tunnel/lab/{board}`).
//! It is the `ProxyCommand` of `ssh tahta`:
//!
//! ```text
//! Host tahta
//!     HostName tahta
//!     User root
//!     ProxyCommand tp-tunel <the board's full 64-character id>
//! ```
//!
//! The server address is `TP_SERVER` (default the Tunnel hostname); the lab
//! token is `TP_LAB_TOKEN` or `%USERPROFILE%\.tahtapilot\lab-token.txt`.

use std::{path::PathBuf, process::ExitCode, time::Duration};

use futures_util::stream::{SplitSink, SplitStream};

use futures_util::{SinkExt as _, StreamExt as _};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio_tungstenite::{
    connect_async_with_config,
    tungstenite::{
        Error, Message,
        client::IntoClientRequest as _,
        http::{HeaderValue, header::AUTHORIZATION},
        protocol::WebSocketConfig,
    },
};

const DEFAULT_SERVER: &str = "https://tahtapilot.taylansoylu.tech";
const PING_EVERY: Duration = Duration::from_secs(25);
/// The server pings every 25 s: this long without a word, it is gone.
const SILENT_LIMIT: Duration = Duration::from_secs(90);
const MAX_MESSAGE: usize = 1 << 20;
const CHUNK: usize = 64 * 1024;

fn token() -> Result<String, String> {
    if let Ok(t) = std::env::var("TP_LAB_TOKEN")
        && !t.trim().is_empty()
    {
        return Ok(t.trim().to_owned());
    }
    let home: PathBuf = std::env::home_dir().ok_or("ev klasörü bulunamadı")?;
    let path = home.join(".tahtapilot").join("lab-token.txt");
    let t =
        std::fs::read_to_string(&path).map_err(|e| format!("{} okunamadı: {e}", path.display()))?;
    Ok(t.trim().to_owned())
}

fn ws_url(server: &str, board: &str) -> String {
    let base = server.trim_end_matches('/');
    let base = base
        .strip_prefix("https://")
        .map(|rest| format!("wss://{rest}"))
        .or_else(|| {
            base.strip_prefix("http://")
                .map(|rest| format!("ws://{rest}"))
        })
        .unwrap_or_else(|| base.to_owned());
    format!("{base}/v2/tunnel/lab/{board}")
}

fn explain(e: &Error) -> String {
    match e {
        Error::Http(r) => match r.status().as_u16() {
            401 => "sunucu lab anahtarını kabul etmedi".into(),
            // The server answers 404 also when it has no lab token at all.
            404 if r
                .body()
                .as_deref()
                .is_some_and(|b| b.starts_with(b"board not connected")) =>
            {
                "tahta şu an tünele bağlı değil".into()
            }
            404 => "sunucuda tünel kapalı (lab anahtarı tanımlı değil)".into(),
            s => format!("sunucu HTTP {s} döndü"),
        },
        e => format!("bağlantı kurulamadı: {e}"),
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [board] = args.as_slice() else {
        eprintln!("kullanım: tp-tunel <tahta kimliği, en az 8 karakter>");
        return ExitCode::from(2);
    };
    if board.len() < 8 || !board.bytes().all(|b| b.is_ascii_hexdigit()) {
        eprintln!("tp-tunel: tahta kimliği en az 8 onaltılık karakter olmalı");
        return ExitCode::from(2);
    }
    let code = match run(board).await {
        Ok(true) => 0,
        Ok(false) => {
            eprintln!("tp-tunel: tahta yanıt vermedi (tahtapilotd çalışıyor mu, SSH açık mı?)");
            1
        }
        Err(e) => {
            eprintln!("tp-tunel: {e}");
            1
        }
    };
    // Tokio reads standard input on a thread that stays blocked until the
    // next line arrives; only exiting the process ends it (tokio::io::stdin).
    std::process::exit(code)
}

/// Returns whether the board said anything at all.
async fn run(board: &str) -> Result<bool, String> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let server = std::env::var("TP_SERVER")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_SERVER.to_owned());
    let mut req = ws_url(&server, board)
        .into_client_request()
        .map_err(|e| format!("adres: {e}"))?;
    let bearer = HeaderValue::from_str(&format!("Bearer {}", token()?))
        .map_err(|_| "lab anahtarı geçersiz karakter içeriyor".to_owned())?;
    req.headers_mut().insert(AUTHORIZATION, bearer);
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE));
    let (ws, _) = connect_async_with_config(req, Some(config), true)
        .await
        .map_err(|e| explain(&e))?;
    let (mut tx, mut rx) = ws.split();
    let mut heard = false;
    let result = tokio::select! {
        r = up(&mut tx) => r,
        r = down(&mut rx, &mut heard) => r,
    };
    let _ = tokio::time::timeout(Duration::from_secs(5), tx.close()).await;
    result.map(|()| heard)
}

type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// Standard input to the board, with pings. Each direction is its own pump,
/// so a full send one way never stops the other way from draining.
async fn up(tx: &mut SplitSink<Ws, Message>) -> Result<(), String> {
    let mut stdin = tokio::io::stdin();
    let mut buf = vec![0u8; CHUNK];
    let mut ping = tokio::time::interval_at(tokio::time::Instant::now() + PING_EVERY, PING_EVERY);
    loop {
        let out = tokio::select! {
            n = stdin.read(&mut buf) => match n {
                Ok(0) | Err(_) => return Ok(()),
                Ok(n) => Message::binary(buf[..n].to_vec()),
            },
            _ = ping.tick() => Message::Ping(Vec::new().into()),
        };
        match tokio::time::timeout(SILENT_LIMIT, tx.send(out)).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => return Err(e.to_string()),
            Err(_) => return Err("sunucu veri almıyor".into()),
        }
    }
}

/// The board to standard output.
async fn down(rx: &mut SplitStream<Ws>, heard: &mut bool) -> Result<(), String> {
    let mut stdout = tokio::io::stdout();
    loop {
        match tokio::time::timeout(SILENT_LIMIT, rx.next()).await {
            Ok(Some(Ok(Message::Binary(b)))) => {
                *heard = true;
                stdout.write_all(&b).await.map_err(|e| e.to_string())?;
                stdout.flush().await.map_err(|e| e.to_string())?;
            }
            Ok(Some(Ok(Message::Close(_))) | None) => return Ok(()),
            Ok(Some(Ok(_))) => {}
            Ok(Some(Err(e))) => return Err(e.to_string()),
            Err(_) => return Err("sunucu sustu".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ws_url;

    #[test]
    fn urls() {
        assert_eq!(
            ws_url("https://a.example/", "063a03a2"),
            "wss://a.example/v2/tunnel/lab/063a03a2"
        );
        assert_eq!(
            ws_url("http://127.0.0.1:8090", "063a03a2"),
            "ws://127.0.0.1:8090/v2/tunnel/lab/063a03a2"
        );
    }
}
