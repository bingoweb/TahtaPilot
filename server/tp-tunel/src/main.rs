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
//! The owner's computer comes with the lab token, any other with its own key
//! (`tp-computer`); such a computer also tries the server's other
//! addresses. `TP_SERVER` replaces the addresses.

use std::{process::ExitCode, time::Duration};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use futures_util::{
    SinkExt as _, StreamExt as _,
    stream::{FuturesUnordered, SplitSink, SplitStream},
};
use reqwest::{
    Client, StatusCode, Upgraded,
    header::{CONNECTION, SEC_WEBSOCKET_ACCEPT, SEC_WEBSOCKET_KEY, SEC_WEBSOCKET_VERSION, UPGRADE},
};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{
        Message,
        handshake::derive_accept_key,
        protocol::{Role, WebSocketConfig},
    },
};
use tp_computer::{Access, HEADER_BOARD, HEADER_SIG, HEADER_TIME};

/// The next address is tried beside one that has not answered so long.
const NEXT_AFTER: Duration = Duration::from_secs(2);
const CONNECT_LIMIT: Duration = Duration::from_secs(30);
const PING_EVERY: Duration = Duration::from_secs(25);
/// The server pings every 25 s: this long without a word, it is gone.
const SILENT_LIMIT: Duration = Duration::from_secs(90);
const MAX_MESSAGE: usize = 1 << 20;
const CHUNK: usize = 64 * 1024;

/// Why an address did not open the tunnel.
enum No {
    /// The server's own word: no other address says anything else.
    Final(String),
    /// Something on the way, or no server there.
    Next(String),
}

/// What an answer other than the tunnel means. Only the server's own words
/// count: a filter on the way answers with a page of its own.
fn explain(status: u16, body: &str) -> No {
    match (status, body.trim()) {
        (401, "unauthorized") => No::Final("sunucu lab anahtarını kabul etmedi".into()),
        (401, "clock skew") => No::Final("bu bilgisayarın saati yanlış".into()),
        (404, "board not connected") => No::Final("tahta şu an tünele bağlı değil".into()),
        // The server answers 404 also when it has no lab token at all.
        (404, "not found") => {
            No::Final("sunucuda tünel kapalı (lab anahtarı tanımlı değil)".into())
        }
        (status, _) => No::Next(format!("sunucu HTTP {status} döndü")),
    }
}

/// The error with its causes, without the address.
fn describe(e: reqwest::Error) -> String {
    let e = e.without_url();
    let causes: Vec<String> =
        std::iter::successors(Some(&e as &dyn std::error::Error), |e| e.source())
            .map(ToString::to_string)
            .collect();
    format!("bağlantı kurulamadı: {}", causes.join(": "))
}

fn next(e: reqwest::Error) -> No {
    No::Next(describe(e))
}

/// Opens the tunnel at one address.
async fn open(client: &Client, access: &Access, server: &str, board: &str) -> Result<Ws, No> {
    let server = server.trim_end_matches('/');
    let path = format!("/v2/tunnel/lab/{board}");
    let mut nonce = [0u8; 16];
    getrandom::fill(&mut nonce).map_err(|e| No::Final(e.to_string()))?;
    let key = STANDARD.encode(nonce);
    let request = match access {
        Access::Token(token) => client.get(format!("{server}{path}")).bearer_auth(token),
        Access::Own(own) => {
            let signed = own.sign("GET", &path, b"").map_err(No::Final)?;
            client
                .get(format!("{server}{}", signed.uri))
                .header(HEADER_BOARD, &own.id)
                .header(HEADER_TIME, signed.time)
                .header(HEADER_SIG, signed.sig)
        }
    };
    let response = request
        .header(CONNECTION, "Upgrade")
        .header(UPGRADE, "websocket")
        .header(SEC_WEBSOCKET_VERSION, "13")
        .header(SEC_WEBSOCKET_KEY, &key)
        .send()
        .await
        .map_err(next)?;
    let status = response.status();
    if status != StatusCode::SWITCHING_PROTOCOLS {
        let body = response.text().await.unwrap_or_default();
        return Err(explain(status.as_u16(), &body));
    }
    let accepted = response
        .headers()
        .get(SEC_WEBSOCKET_ACCEPT)
        .is_some_and(|v| v.as_bytes() == derive_accept_key(key.as_bytes()).as_bytes());
    if !accepted {
        return Err(No::Next(
            "bağlantı kurulamadı: WebSocket yanıtı bozuk".into(),
        ));
    }
    let upgraded = response.upgrade().await.map_err(next)?;
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE));
    Ok(WebSocketStream::from_raw_socket(upgraded, Role::Client, Some(config)).await)
}

/// The first address that opens the tunnel; a later one starts when those
/// before it have failed or are slow.
async fn first(access: &Access, servers: &[String], board: &str) -> Result<Ws, String> {
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(describe)?;
    let mut left = servers.iter();
    let mut tries = FuturesUnordered::new();
    // The first reason is told: the server's own name, not the last entry.
    let mut why: Option<String> = None;
    loop {
        if tries.is_empty() {
            let Some(server) = left.next() else {
                return Err(why.unwrap_or_default());
            };
            tries.push(open(&client, access, server, board));
        }
        let more = left.len() > 0;
        tokio::select! {
            Some(done) = tries.next() => match done {
                Ok(ws) => return Ok(ws),
                Err(No::Final(e)) => return Err(e),
                Err(No::Next(e)) => { why.get_or_insert(e); }
            },
            () = tokio::time::sleep(NEXT_AFTER), if more => {
                tries.extend(left.next().map(|server| open(&client, access, server, board)));
            }
        }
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
    let env = |name| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
    let home = std::env::home_dir();
    let access = Access::find(env("TP_LAB_TOKEN"), home.as_deref())?
        .ok_or("bu bilgisayarın lab anahtarı yok")?;
    let servers = access.servers(env("TP_SERVER"));
    let ws = tokio::time::timeout(CONNECT_LIMIT, first(&access, &servers, board))
        .await
        .map_err(|_| "bağlantı kurulamadı: süre doldu")??;
    let (mut tx, mut rx) = ws.split();
    let mut heard = false;
    let result = tokio::select! {
        r = up(&mut tx) => r,
        r = down(&mut rx, &mut heard) => r,
    };
    let _ = tokio::time::timeout(Duration::from_secs(5), tx.close()).await;
    result.map(|()| heard)
}

type Ws = WebSocketStream<Upgraded>;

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
    use std::time::Instant;

    use tokio::net::TcpListener;
    use tp_computer::Own;

    use super::*;

    /// Answers every request with `answer`; an empty one never answers.
    async fn server(answer: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let mut open = Vec::new();
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut head = [0; 4096];
                let n = stream.read(&mut head).await.unwrap();
                let head = String::from_utf8_lossy(&head[..n]).into_owned();
                let key = head.lines().find_map(|l| {
                    let (name, value) = l.split_once(": ")?;
                    name.eq_ignore_ascii_case("sec-websocket-key")
                        .then_some(value)
                });
                let accept = derive_accept_key(key.unwrap().as_bytes());
                let said = answer.replace("@ACCEPT@", &accept);
                stream.write_all(said.as_bytes()).await.unwrap();
                open.push(stream);
            }
        });
        url
    }

    const TUNNEL: &str = "HTTP/1.1 101 x\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Accept: @ACCEPT@\r\n\r\n";
    const FILTER: &str = "HTTP/1.1 403 x\r\nContent-Length: 6\r\n\r\n<html>";
    const OFF: &str = "HTTP/1.1 404 x\r\nContent-Length: 19\r\n\r\nboard not connected";

    #[tokio::test]
    async fn a_computer_of_its_own_key_signs_what_it_asks() {
        let home = tempfile::tempdir().unwrap();
        let own = Own::load_or_create(home.path()).unwrap();
        let (id, key) = (own.id.clone(), own.public_key());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut head = [0; 4096];
            let n = stream.read(&mut head).await.unwrap();
            stream.write_all(OFF.as_bytes()).await.unwrap();
            String::from_utf8_lossy(&head[..n]).into_owned()
        });
        let access = Access::Own(Box::new(own));
        assert!(first(&access, &[url], "063a03a2").await.is_err());
        let head = asked.await.unwrap();
        let header = |name: &str| {
            let of = |l: &str| {
                let (n, value) = l.split_once(": ")?;
                n.eq_ignore_ascii_case(name).then(|| value.to_owned())
            };
            head.lines().find_map(of).unwrap_or_default()
        };
        assert_eq!(header(HEADER_BOARD), id);
        assert_eq!(header("Authorization"), "");
        let uri = head.split(' ').nth(1).unwrap();
        assert!(uri.starts_with("/v2/tunnel/lab/063a03a2?n="));
        let (time, sig) = (header(HEADER_TIME), header(HEADER_SIG));
        let key = tp_computer::decode_public_key(&key).unwrap();
        let now = std::time::SystemTime::now();
        assert!(tp_signing::verify(&key, "GET", uri, &time, &sig, b"", now).is_ok());
    }

    async fn tried(answers: &[&'static str]) -> Result<(), String> {
        let mut servers = Vec::new();
        for answer in answers {
            servers.push(server(answer).await);
        }
        let access = Access::Token("t".into());
        first(&access, &servers, "063a03a2").await.map(drop)
    }

    #[tokio::test]
    async fn a_filter_or_silence_on_the_way_leads_to_the_next_address() {
        assert_eq!(tried(&[TUNNEL]).await, Ok(()));
        assert_eq!(tried(&[FILTER, TUNNEL]).await, Ok(()));
        let since = Instant::now();
        assert_eq!(tried(&["", TUNNEL]).await, Ok(()));
        assert!(since.elapsed() < NEXT_AFTER * 2);
        let filtered = tried(&[FILTER, FILTER]).await.unwrap_err();
        assert_eq!(filtered, "sunucu HTTP 403 döndü");
    }

    #[tokio::test]
    async fn the_servers_own_no_is_the_last_word() {
        let said = tried(&[OFF, TUNNEL]).await.unwrap_err();
        assert_eq!(said, "tahta şu an tünele bağlı değil");
    }
}
