//! A server, its boards and its phones.

use std::{
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, SystemTime},
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{SigningKey, VerifyingKey};
use futures_util::{SinkExt as _, StreamExt as _};
use p256::ecdsa::signature::Signer as _;
use reqwest::{Method, header::HeaderMap};
use serde_json::{Value, json};
use tokio::{net::TcpStream, time::timeout};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Error, Message, client::IntoClientRequest as _, http::HeaderValue},
};

pub const LAB: &str = "a-lab-token-that-is-long-enough-for-the-server";
pub const HOOK: &str = "a-hook-secret-that-is-long-enough";
/// Anything that is to come, comes within this time.
pub const SOON: Duration = Duration::from_secs(4);
/// The shortest hold a server accepts; a question without news takes as long.
pub const HOLD: Duration = Duration::from_secs(5);

pub fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).unwrap();
    bytes
}

pub fn id() -> String {
    URL_SAFE_NO_PAD.encode(random::<16>())
}

pub fn with_json(request: reqwest::RequestBuilder, body: &Value) -> reqwest::RequestBuilder {
    request
        .header("Content-Type", "application/json")
        .body(body.to_string())
}

pub struct Server {
    pub url: String,
    pub dir: tempfile::TempDir,
    pub http: reqwest::Client,
    clients: AtomicU32,
    process: Child,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

impl Server {
    pub async fn start() -> Self {
        Self::with(&[]).await
    }

    pub async fn with(settings: &[(&str, &str)]) -> Self {
        // As in the server: development builds have no default one.
        #[cfg(not(target_os = "linux"))]
        {
            #[expect(deprecated, reason = "development builds only")]
            let provider = rustls::crypto::ring::default_provider();
            let _ = provider.install_default();
        }
        // The free port may go to the server of another test before this one
        // takes it; the server that comes too late ends.
        for _ in 0..5 {
            if let Some(server) = Self::try_with(settings).await {
                return server;
            }
        }
        panic!("the server did not start");
    }

    async fn try_with(settings: &[(&str, &str)]) -> Option<Self> {
        let http = reqwest::Client::new();
        let dir = tempfile::tempdir().unwrap();
        let port = {
            let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            free.local_addr().unwrap().port()
        };
        let program = std::env::var("TP_TEST_SERVER")
            .unwrap_or_else(|_| env!("CARGO_BIN_EXE_tahtapilot-sunucu").to_owned());
        let process = Command::new(program)
            .env("TP_LISTEN", format!("127.0.0.1:{port}"))
            .env("TP_PUBLIC_URL", "https://tahta.example")
            .env("TP_DB", dir.path().join("server.db"))
            .env("TP_WEB_DIR", dir.path())
            .env("TP_ENROLLMENT_MODE", "open")
            .env("TP_POLL_HOLD", format!("{}s", HOLD.as_secs()))
            .env("TP_LAB_TOKEN", LAB)
            .env("TP_UPDATE_HOOK_SECRET", HOOK)
            .envs(settings.iter().copied())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut server = Self {
            url: format!("http://127.0.0.1:{port}"),
            dir,
            http,
            clients: AtomicU32::new(0),
            process,
        };
        for _ in 0..200 {
            if server.ask(Method::GET, "/healthz").send().await.is_ok() {
                // Signatures from before the server's start are refused, and
                // they tell the time in whole seconds.
                tokio::time::sleep(Duration::from_millis(1100)).await;
                let ended = server.process.try_wait().unwrap().is_some();
                return (!ended).then_some(server);
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        None
    }

    /// What systemd does before it starts a new version.
    #[cfg(unix)]
    pub fn ask_to_stop(&self) {
        let kill = format!("kill -TERM {}", self.process.id());
        let asked = Command::new("sh").args(["-c", &kill]).status();
        assert!(asked.unwrap().success());
    }

    #[cfg(unix)]
    pub async fn stopped(&mut self) -> std::process::ExitStatus {
        for _ in 0..200 {
            if let Some(status) = self.process.try_wait().unwrap() {
                return status;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the server did not stop");
    }

    /// A request of a client that has not asked before: nobody runs into the
    /// limits by accident.
    pub fn ask(&self, method: Method, path: &str) -> reqwest::RequestBuilder {
        let n = self.clients.fetch_add(1, Ordering::Relaxed);
        self.http
            .request(method, format!("{}{path}", self.url))
            .header("CF-Connecting-IP", format!("10.1.{}.{}", n / 256, n % 256))
    }

    pub async fn post(&self, path: &str, body: &Value) -> Answer {
        Answer::of(with_json(self.ask(Method::POST, path), body)).await
    }

    pub async fn get(&self, path: &str) -> Answer {
        Answer::of(self.ask(Method::GET, path)).await
    }

    /// As `post`, always from the same client: it runs into the limits.
    pub async fn post_again(&self, path: &str, body: &Value) -> Answer {
        let request = self
            .http
            .post(format!("{}{path}", self.url))
            .header("CF-Connecting-IP", "192.0.2.7");
        Answer::of(with_json(request, body)).await
    }

    /// The owner's computer asks.
    pub async fn lab(&self, method: Method, path: &str, body: impl Into<Vec<u8>>) -> Answer {
        let path = format!("/v1/lab/{path}");
        let request = self.ask(method, &path).bearer_auth(LAB).body(body.into());
        Answer::of(request).await
    }

    /// Gives the board a command; returns the command's id.
    pub async fn command(&self, board: &Board<'_>, kind: &str, args: Value) -> String {
        let body = json!({ "kind": kind, "args": args }).to_string();
        let path = format!("boards/{}/commands", board.id);
        let answer = self.lab(Method::POST, &path, body).await;
        assert_eq!(answer.status, 202, "{answer:?}");
        answer.json()["id"].as_str().unwrap().to_owned()
    }

    fn database(&self) -> rusqlite::Connection {
        let db = rusqlite::Connection::open(self.dir.path().join("server.db")).unwrap();
        db.busy_timeout(Duration::from_secs(5)).unwrap();
        db
    }

    /// Changes the database behind the server's back; tests move time so.
    pub fn sql(&self, sql: &str) {
        self.database().execute_batch(sql).unwrap();
    }

    pub async fn enroll(&self) -> Board<'_> {
        self.enroll_key(SigningKey::from_bytes(&random())).await
    }

    pub async fn enroll_key(&self, key: SigningKey) -> Board<'_> {
        let answer = self.post("/v1/board/enroll", &enrollment(&key)).await;
        assert_eq!(answer.status, 200, "{answer:?}");
        let answer = answer.json();
        let server_key = URL_SAFE_NO_PAD
            .decode(answer["serverPublicKey"].as_str().unwrap())
            .unwrap();
        Board {
            server: self,
            key,
            id: answer["boardId"].as_str().unwrap().to_owned(),
            server_key: VerifyingKey::from_bytes(&server_key.try_into().unwrap()).unwrap(),
        }
    }
}

pub fn enrollment(key: &SigningKey) -> Value {
    let key = URL_SAFE_NO_PAD.encode(key.verifying_key().as_bytes());
    json!({ "activationCode": "none", "publicKey": key, "name": "3-A" })
}

#[derive(Debug)]
pub struct Answer {
    pub status: u16,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl Answer {
    pub async fn of(request: reqwest::RequestBuilder) -> Self {
        let answer = request.send().await.unwrap();
        Self {
            status: answer.status().as_u16(),
            headers: answer.headers().clone(),
            body: answer.bytes().await.unwrap().to_vec(),
        }
    }

    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body)
            .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&self.body)))
    }

    /// The status and the error code.
    pub fn refusal(&self) -> (u16, String) {
        let code = self.json()["error"].as_str().unwrap_or_default().to_owned();
        (self.status, code)
    }

    pub fn header(&self, name: &str) -> &str {
        self.headers
            .get(name)
            .map_or("", |value| value.to_str().unwrap())
    }
}

pub fn refused(status: u16, code: &str) -> (u16, String) {
    (status, code.to_owned())
}

pub struct Board<'a> {
    server: &'a Server,
    pub key: SigningKey,
    pub id: String,
    pub server_key: VerifyingKey,
}

impl Board<'_> {
    /// A signed request; a signed answer has to be signed for it.
    pub async fn call(&self, method: Method, path: &str, body: impl Into<Vec<u8>>) -> Answer {
        self.call_at(SystemTime::now(), method, path, body).await
    }

    pub async fn call_at(
        &self,
        at: SystemTime,
        method: Method,
        path: &str,
        body: impl Into<Vec<u8>>,
    ) -> Answer {
        let join = if path.contains('?') { '&' } else { '?' };
        let nonce = u64::from_le_bytes(random());
        let uri = format!("/v1/board/{path}{join}n={nonce}");
        let body = body.into();
        let (time, sig) = tp_signing::sign(&self.key, method.as_str(), &uri, at, &body);
        let request = self
            .server
            .ask(method.clone(), &uri)
            .header("X-TP-Board", &self.id)
            .header("X-TP-Time", &time)
            .header("X-TP-Sig", &sig)
            .body(body);
        let answer = Answer::of(request).await;
        if answer.headers.contains_key("X-TP-Server-Sig") {
            tp_signing::verify_response(
                &self.server_key,
                &[answer.header("X-TP-Server-Sig")],
                method.as_str(),
                &uri,
                &self.id,
                &time,
                &sig,
                answer.status,
                &answer.body,
            )
            .unwrap();
            assert_eq!(answer.header("Cache-Control"), "no-store");
        }
        answer
    }

    pub async fn post(&self, path: &str, body: &Value) -> Answer {
        self.call(Method::POST, path, body.to_string()).await
    }

    /// What is there for the board after `cursor`.
    pub async fn poll(&self, cursor: i64) -> Value {
        let path = format!("poll?cursor={cursor}&clock=1&lab=1&model=2");
        let answer = self.call(Method::GET, &path, "").await;
        assert_eq!(answer.status, 200, "{answer:?}");
        assert!(answer.headers.contains_key("X-TP-Server-Sig"));
        answer.json()
    }

    /// Reads the queue to its end: the cursor, and what came.
    pub async fn catch_up(&self, cursor: i64) -> (i64, Vec<Value>) {
        read(&self.poll(cursor).await)
    }

    /// The same as a board that can do `can`.
    pub async fn catch_up_as(&self, cursor: i64, can: &str) -> (i64, Vec<Value>) {
        let poll = format!("poll?cursor={cursor}&clock=1&lab=1&model=2&{can}");
        let answer = self.call(Method::GET, &poll, "").await;
        assert_eq!(answer.status, 200, "{answer:?}");
        read(&answer.json())
    }

    pub async fn say(&self, envelope: Value) {
        let answer = self
            .post("events", &json!({ "envelopes": [envelope] }))
            .await;
        assert_eq!(answer.status, 204, "{answer:?}");
    }
}

fn read(news: &Value) -> (i64, Vec<Value>) {
    let envelopes = news["envelopes"].as_array().unwrap().clone();
    (news["cursor"].as_i64().unwrap(), envelopes)
}

/// The types of what came; `sync` for a question for the state.
pub fn kinds(envelopes: &[Value]) -> Vec<&str> {
    envelopes
        .iter()
        .map(|e| {
            if e["kind"] == "sync" {
                "sync"
            } else {
                e["type"].as_str().unwrap()
            }
        })
        .collect()
}

pub struct Phone {
    key: p256::ecdsa::SigningKey,
    pub public: String,
}

impl Phone {
    pub fn new() -> Self {
        let key = loop {
            if let Ok(key) = p256::ecdsa::SigningKey::from_slice(&random::<32>()) {
                break key;
            }
        };
        let public = key.verifying_key().to_sec1_point(false);
        let public = URL_SAFE_NO_PAD.encode(public.as_bytes());
        Self { key, public }
    }

    pub async fn redeem(&self, server: &Server, invite: &str, name: &str) -> Answer {
        let body = json!({
            "invite": invite, "devicePublicKey": self.public, "deviceName": name,
        });
        server.post("/v1/pair/redeem", &body).await
    }

    /// Goes all the way: the QR code, the digits on the board, the phone.
    pub async fn pair(&self, server: &Server, board: &Board<'_>, name: &str) {
        let invite = board.call(Method::POST, "invite", "").await.json();
        let invite = invite["invite"].as_str().unwrap();
        let redeemed = self.redeem(server, invite, name).await.json();
        let cursor = server.queue_before(board);
        let (_, asked) = board.catch_up(cursor).await;
        let asked = asked.last().unwrap();
        assert_eq!(asked["type"], "system.approval");
        assert_eq!(asked["args"]["deviceName"], name);
        let code = asked["args"]["code"].as_str().unwrap();
        let confirm = json!({ "pairingId": redeemed["pairingId"], "code": code });
        let confirmed = server.post("/v1/pair/confirm", &confirm).await;
        assert_eq!(confirmed.json(), json!({ "status": "approved" }));
    }

    /// Opens the phone's connection and proves who it is.
    pub async fn connect(&self, server: &Server) -> Socket {
        let mut socket = Socket::open(server, None).await.unwrap();
        let challenge = socket.hear().await;
        assert_eq!(challenge["t"], "challenge");
        assert!(challenge["serverTime"].as_i64().unwrap() > 1_700_000_000_000);
        let nonce = challenge["nonce"].as_str().unwrap();
        socket.say(&self.hello(nonce)).await;
        socket
    }

    pub fn hello(&self, nonce: &str) -> Value {
        let signed = format!("tahtapilot-controller-v1\n{nonce}");
        let signature: p256::ecdsa::Signature = self.key.sign(signed.as_bytes());
        let signature = URL_SAFE_NO_PAD.encode(signature.to_bytes());
        json!({ "t": "auth", "devicePublicKey": self.public, "signature": signature })
    }

    /// Connects and hears the greeting of a board that is there.
    pub async fn take_control(&self, server: &Server, name: &str) -> Socket {
        let mut socket = self.connect(server).await;
        let ready = json!({ "t": "ready", "boardName": "3-A", "deviceName": name });
        assert_eq!(socket.hear().await, ready);
        assert_eq!(socket.hear().await, json!({ "t": "board", "online": true }));
        socket
    }
}

impl Server {
    /// The cursor after which the board's queue begins.
    pub fn queue_before(&self, board: &Board<'_>) -> i64 {
        let sql = "SELECT COALESCE((SELECT MIN(seq) - 1 FROM queue WHERE board_id = ?1),
                   (SELECT queue_seq FROM boards WHERE id = ?1))";
        let db = self.database();
        db.query_row(sql, [&board.id], |r| r.get(0)).unwrap()
    }

    /// The number of the last thing the board was told.
    pub fn queue_end(&self, board: &Board<'_>) -> i64 {
        let sql = "SELECT queue_seq FROM boards WHERE id = ?1";
        let db = self.database();
        db.query_row(sql, [&board.id], |r| r.get(0)).unwrap()
    }

    /// Takes everything out of the board's queue.
    pub fn empty(&self, board: &Board<'_>) -> i64 {
        self.sql(&format!(
            "DELETE FROM queue WHERE board_id = '{}'",
            board.id
        ));
        self.queue_before(board)
    }
}

pub struct Socket(WebSocketStream<MaybeTlsStream<TcpStream>>);

impl Socket {
    /// `Err` with the status when the server does not want it.
    pub async fn open(server: &Server, origin: Option<&str>) -> Result<Self, u16> {
        let url = server.url.replace("http", "ws") + "/v1/controller/ws";
        let mut request = url.into_client_request().unwrap();
        if let Some(origin) = origin {
            let origin = HeaderValue::from_str(origin).unwrap();
            request.headers_mut().insert("Origin", origin);
        }
        match connect_async(request).await {
            Ok((ws, _)) => Ok(Self(ws)),
            Err(Error::Http(r)) => Err(r.status().as_u16()),
            Err(e) => panic!("{e}"),
        }
    }

    pub async fn say(&mut self, message: &Value) {
        self.0
            .send(Message::text(message.to_string()))
            .await
            .unwrap();
    }

    async fn next(&mut self) -> Option<Message> {
        loop {
            match timeout(SOON, self.0.next()).await.expect("nothing came") {
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(message)) => return Some(message),
                Some(Err(_)) | None => return None,
            }
        }
    }

    pub async fn hear(&mut self) -> Value {
        match self.next().await {
            Some(Message::Text(text)) => serde_json::from_str(&text).unwrap(),
            other => panic!("{other:?}"),
        }
    }

    pub async fn picture(&mut self) -> Vec<u8> {
        match self.next().await {
            Some(Message::Binary(bytes)) => bytes.to_vec(),
            other => panic!("{other:?}"),
        }
    }

    /// The code that the server closes with.
    pub async fn ended(&mut self) -> u16 {
        match self.next().await {
            Some(Message::Close(Some(frame))) => {
                let code = frame.code.into();
                assert!(self.next().await.is_none());
                code
            }
            other => panic!("{other:?}"),
        }
    }

    /// Nothing else is on its way.
    pub async fn is_quiet(&mut self) {
        self.say(&json!({ "t": "ping" })).await;
        assert_eq!(self.hear().await, json!({ "t": "pong" }));
    }
}
