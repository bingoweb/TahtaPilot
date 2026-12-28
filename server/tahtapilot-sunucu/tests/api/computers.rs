//! A computer beside the owner's own.

use std::time::{Duration, SystemTime};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{SigningKey, VerifyingKey};
use futures_util::StreamExt as _;
use reqwest::Method;
use serde_json::{Value, json};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Error, client::IntoClientRequest as _, http::HeaderValue},
};

use crate::world::{Answer, LAB, Server, random, refused};

struct Computer<'a> {
    server: &'a Server,
    key: SigningKey,
    id: String,
    server_key: VerifyingKey,
}

impl<'a> Computer<'a> {
    async fn new(server: &'a Server) -> Self {
        let key = SigningKey::from_bytes(&random());
        // The server's key, as a board learns it.
        let board = server
            .post(
                "/v1/board/enroll",
                &crate::world::enrollment(&SigningKey::from_bytes(&random())),
            )
            .await
            .json();
        let server_key = tp_signing::decode_public_key(board["serverPublicKey"].as_str().unwrap());
        Self {
            server,
            id: tp_protocol::sha256_hex(key.verifying_key().as_bytes()),
            key,
            server_key: server_key.unwrap(),
        }
    }

    fn headers(
        &self,
        at: SystemTime,
        method: &str,
        uri: &str,
        body: &[u8],
    ) -> [(String, String); 3] {
        let (time, sig) = tp_signing::sign(&self.key, method, uri, at, body);
        [
            ("X-TP-Board".into(), self.id.clone()),
            ("X-TP-Time".into(), time),
            ("X-TP-Sig".into(), sig),
        ]
    }

    async fn call_at(&self, at: SystemTime, method: Method, path: &str, body: &str) -> Answer {
        let join = if path.contains('?') { '&' } else { '?' };
        let uri = format!("{path}{join}n={}", u64::from_le_bytes(random()));
        let signed = self.headers(at, method.as_str(), &uri, body.as_bytes());
        let mut request = self.server.ask(method.clone(), &uri).body(body.to_owned());
        for (name, value) in &signed {
            request = request.header(name, value);
        }
        let answer = Answer::of(request).await;
        if answer.headers.contains_key("X-TP-Server-Sig") {
            tp_signing::verify_response(
                &self.server_key,
                &[answer.header("X-TP-Server-Sig")],
                method.as_str(),
                &uri,
                &self.id,
                &signed[1].1,
                &signed[2].1,
                answer.status,
                &answer.body,
            )
            .unwrap();
        }
        answer
    }

    async fn call(&self, method: Method, path: &str, body: &str) -> Answer {
        self.call_at(SystemTime::now(), method, path, body).await
    }

    async fn hello(&self) -> Answer {
        self.hello_at(SystemTime::now()).await
    }

    async fn hello_at(&self, at: SystemTime) -> Answer {
        let key = URL_SAFE_NO_PAD.encode(self.key.verifying_key().as_bytes());
        let body = json!({ "publicKey": key, "name": "Okul" }).to_string();
        self.call_at(at, Method::POST, "/v1/computer/hello", &body)
            .await
    }

    async fn let_in(&self, boards: Value) -> u16 {
        let body = json!({ "boards": boards }).to_string();
        let path = format!("computers/{}", self.id);
        self.server.lab(Method::PUT, &path, body).await.status
    }

    /// The status the tunnel refuses with; 0 when it opens.
    async fn tunnel(&self, board: &str) -> u16 {
        let uri = format!("/v2/tunnel/lab/{board}?n={}", u64::from_le_bytes(random()));
        let url = self.server.url.replace("http", "ws") + &uri;
        let mut request = url.into_client_request().unwrap();
        for (name, value) in self.headers(SystemTime::now(), "GET", &uri, b"") {
            let name: tokio_tungstenite::tungstenite::http::HeaderName = name.parse().unwrap();
            request
                .headers_mut()
                .insert(name, HeaderValue::from_str(&value).unwrap());
        }
        match connect_async(request).await {
            Ok((mut ws, _)) => {
                let _ = tokio::time::timeout(Duration::from_millis(50), ws.next()).await;
                0
            }
            Err(Error::Http(r)) => r.status().as_u16(),
            Err(e) => panic!("{e}"),
        }
    }
}

#[tokio::test]
async fn a_computer_works_only_while_the_owner_lets_it() {
    let server = Server::start().await;
    let computer = Computer::new(&server).await;
    let board = server.enroll().await;
    let boards = || computer.call(Method::GET, "/v1/lab/boards", "");

    assert_eq!(boards().await.refusal(), refused(401, "unauthorized"));
    let waiting = json!({ "status": "waiting" });
    for _ in 0..2 {
        let hello = computer.hello().await;
        assert!(hello.headers.contains_key("X-TP-Server-Sig"));
        assert_eq!(hello.json(), waiting);
    }
    // Waiting is not enough, for the tunnel neither.
    assert_eq!(boards().await.status, 401);
    assert_eq!(computer.tunnel(&board.id).await, 401);

    let list = server.lab(Method::GET, "computers", "").await.json();
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(
        (&list[0]["id"], &list[0]["name"]),
        (&json!(computer.id), &json!("Okul"))
    );
    assert_eq!(list[0]["approvedAt"], Value::Null);

    let known = json!([{ "id": board.id, "name": "3-A" }]);
    assert_eq!(computer.let_in(known.clone()).await, 204);
    let ready = json!({ "status": "ready", "boards": known });
    assert_eq!(computer.hello().await.json(), ready);
    let seen = boards().await;
    assert!(seen.headers.contains_key("X-TP-Server-Sig"));
    assert!(
        seen.json()
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["board"] == board.id)
    );
    // Let in, but this board has no tunnel open.
    assert_eq!(computer.tunnel(&board.id).await, 404);

    let path = format!("computers/{}", computer.id);
    assert_eq!(server.lab(Method::DELETE, &path, "").await.status, 204);
    assert_eq!(boards().await.status, 401);
    assert_eq!(computer.tunnel(&board.id).await, 401);
}

#[tokio::test]
async fn it_gives_commands_and_every_answer_is_signed() {
    let server = Server::start().await;
    let computer = Computer::new(&server).await;
    let board = server.enroll().await;
    computer.hello().await;
    computer.let_in(json!([])).await;
    let path = format!("/v1/lab/boards/{}/commands", board.id);
    let root = json!({ "kind": "root", "args": { "cmd": "uptime", "timeoutS": 10 } });
    let given = computer.call(Method::POST, &path, &root.to_string()).await;
    assert_eq!(given.status, 202, "{given:?}");
    assert!(given.headers.contains_key("X-TP-Server-Sig"));
    let missing = computer
        .call(Method::GET, "/v1/lab/commands/none", "")
        .await;
    assert_eq!(missing.status, 404);
    assert!(missing.headers.contains_key("X-TP-Server-Sig"));
    // A file is too large to be read for its signature first.
    let file = format!("/v1/lab/boards/{}/material?ext=pdf", board.id);
    assert_eq!(computer.call(Method::POST, &file, "x").await.status, 404);
}

#[tokio::test]
async fn it_never_lets_others_in() {
    let server = Server::start().await;
    let (computer, other) = (Computer::new(&server).await, Computer::new(&server).await);
    computer.hello().await;
    other.hello().await;
    computer.let_in(json!([])).await;
    let body = json!({ "boards": [] }).to_string();
    let path = format!("/v1/lab/computers/{}", other.id);
    assert_eq!(computer.call(Method::PUT, &path, &body).await.status, 404);
    assert_eq!(computer.call(Method::DELETE, &path, "").await.status, 404);
    assert_eq!(
        computer
            .call(Method::GET, "/v1/lab/computers", "")
            .await
            .status,
        404
    );
    assert_eq!(other.hello().await.json(), json!({ "status": "waiting" }));
}

#[tokio::test]
async fn a_changed_or_repeated_request_is_refused() {
    let server = Server::start().await;
    let computer = Computer::new(&server).await;
    let board = server.enroll().await;
    computer.hello().await;
    computer.let_in(json!([])).await;
    let uri = format!("/v1/lab/boards/{}/commands?n=1", board.id);
    let body = json!({ "kind": "info", "args": {} }).to_string();
    let signed = computer.headers(SystemTime::now(), "POST", &uri, body.as_bytes());
    let send = |body: String| {
        let mut request = server.ask(Method::POST, &uri).body(body);
        for (name, value) in &signed {
            request = request.header(name, value);
        }
        Answer::of(request)
    };
    let other = json!({ "kind": "selftest", "args": {} }).to_string();
    assert_eq!(send(other).await.status, 401);
    assert_eq!(send(body.clone()).await.status, 202);
    assert_eq!(send(body).await.status, 401);
    // The token is not for such a request, nor the signature for the token's.
    let both = server
        .ask(Method::GET, "/v1/lab/computers")
        .bearer_auth(LAB);
    let both = both.header("X-TP-Board", &computer.id);
    assert_eq!(Answer::of(both).await.status, 401);
}

#[tokio::test]
async fn a_hello_must_be_its_own_and_on_time() {
    let server = Server::start().await;
    let computer = Computer::new(&server).await;
    let late = SystemTime::now() + Duration::from_secs(600);
    let late = computer.hello_at(late).await;
    assert_eq!(late.refusal(), refused(401, "clock_skew"));
    assert!(late.headers.contains_key("X-TP-Server-Sig"));
    // Somebody else's key in the body.
    let key = SigningKey::from_bytes(&random());
    let key = URL_SAFE_NO_PAD.encode(key.verifying_key().as_bytes());
    let body = json!({ "publicKey": key, "name": "Okul" }).to_string();
    let answer = computer
        .call(Method::POST, "/v1/computer/hello", &body)
        .await;
    assert_eq!(answer.status, 401);
    assert_eq!(
        server.lab(Method::GET, "computers", "").await.json(),
        json!([])
    );
}

#[tokio::test]
async fn only_so_many_strangers_wait() {
    let server = Server::start().await;
    let first = Computer::new(&server).await;
    first.hello().await;
    server.sql(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 4999)
         INSERT INTO computers (id, public_key, name, asked_at)
         SELECT 'x' || i, randomblob(32), 'x', unixepoch() FROM n",
    );
    let late = Computer::new(&server).await;
    assert_eq!(late.hello().await.refusal(), refused(503, "computers_full"));
    // Those that nobody let in are forgotten after a day.
    server.sql("UPDATE computers SET asked_at = asked_at - 90000 WHERE id LIKE 'x%'");
    assert_eq!(late.hello().await.json(), json!({ "status": "waiting" }));
    assert_eq!(first.hello().await.json(), json!({ "status": "waiting" }));
}
