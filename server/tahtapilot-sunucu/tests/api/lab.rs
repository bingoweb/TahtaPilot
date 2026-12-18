//! The owner's computer.

use std::time::{Duration, Instant};

use reqwest::Method;
use serde_json::{Value, json};

use crate::world::{Answer, Board, LAB, Phone, SOON, Server, id, kinds, refused};

const JPEG: &[u8] = b"\xff\xd8\xff a picture";

async fn command(server: &Server, id: &str) -> Value {
    let answer = server.lab(Method::GET, &format!("commands/{id}"), "").await;
    assert_eq!(answer.status, 200, "{answer:?}");
    answer.json()
}

/// The commands that the board gets with its next question.
async fn orders(server: &Server, board: &Board<'_>) -> Vec<Value> {
    let news = board.poll(server.queue_before(board)).await;
    news["lab"].as_array().cloned().unwrap_or_default()
}

#[tokio::test]
async fn the_lab_opens_with_its_token() {
    let server = Server::start().await;
    let path = "/v1/lab/boards";
    let unauthorized = refused(401, "unauthorized");
    assert_eq!(server.get(path).await.refusal(), unauthorized);
    let wrong = server.ask(Method::GET, path).bearer_auth("wrong");
    assert_eq!(Answer::of(wrong).await.refusal(), unauthorized);
    let basic = server.ask(Method::GET, path);
    let basic = basic.header("Authorization", format!("Basic {LAB}"));
    assert_eq!(Answer::of(basic).await.refusal(), unauthorized);
    assert_eq!(
        server.lab(Method::GET, "boards", "").await.json(),
        json!([])
    );
    let closed = Server::with(&[("TP_LAB_TOKEN", "")]).await;
    assert_eq!(closed.lab(Method::GET, "boards", "").await.status, 404);
}

#[tokio::test]
async fn a_command_and_its_result() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let path = format!("boards/{}/commands", board.id);
    let root = json!({ "kind": "root", "args": { "cmd": "uptime", "timeoutS": 10 } });

    // The board's open question brings it.
    let (news, given) = tokio::join!(board.poll(0), async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        server.lab(Method::POST, &path, root.to_string()).await
    });
    assert_eq!(given.status, 202);
    let id = given.json()["id"].as_str().unwrap().to_owned();
    let order = &news["lab"][0];
    assert_eq!((&order["id"], &order["kind"]), (&json!(id), &json!("root")));
    assert_eq!(order["args"], root["args"]);
    assert!(order["at"].as_i64().unwrap() > 1_700_000_000);
    assert_eq!(command(&server, &id).await["status"], "delivered");

    // The computer waits for the result.
    let since = Instant::now();
    let question = format!("commands/{id}?wait=30");
    let data = json!({ "code": 0, "stdout": "ığüş" });
    let (result, ()) = tokio::join!(server.lab(Method::GET, &question, ""), async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let body = json!({ "id": id, "ok": true, "data": data });
        assert_eq!(board.post("lab/result", &body).await.status, 204);
    });
    assert!(since.elapsed() < SOON);
    let want = json!({
        "id": id, "board": board.id, "kind": "root", "status": "done",
        "ok": true, "error": null, "data": data, "shot": null,
    });
    assert_eq!(result.json(), want);
    // The first result stays.
    let body = json!({ "id": id, "ok": false, "error": "late" });
    assert_eq!(board.post("lab/result", &body).await.status, 204);
    assert_eq!(command(&server, &id).await, want);
}

#[tokio::test]
async fn a_result_belongs_to_its_board() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let other = server.enroll().await;
    let shot = server.command(&board, "shot", json!({})).await;
    let body = json!({ "id": shot, "ok": false, "error": "capture_failed" });
    let answer = other.post("lab/result", &body).await;
    assert_eq!(answer.refusal(), refused(404, "not_found"));
    for (name, value) in [
        ("id", json!("short")),
        ("ok", json!(null)),
        ("error", json!("Not A Code")),
        ("x", json!(1)),
    ] {
        let mut wrong = body.clone();
        wrong[name] = value;
        let answer = board.post("lab/result", &wrong).await;
        assert_eq!(answer.refusal(), refused(400, "bad_request"), "{wrong}");
    }
    assert_eq!(board.post("lab/result", &body).await.status, 204);
    let failed = command(&server, &shot).await;
    assert_eq!(failed["status"], "failed");
    assert_eq!(failed["error"], "capture_failed");
    assert_eq!(failed["data"], json!(null));
}

#[tokio::test]
async fn only_known_commands_are_given() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let path = format!("boards/{}/commands", board.id);
    for body in [
        json!({ "kind": "shot" }),
        json!({ "kind": "shot", "args": { "x": 1 } }),
        json!({ "kind": "live", "args": { "seconds": 601 } }),
        json!({ "kind": "logs", "args": { "lines": 0 } }),
        json!({ "kind": "root", "args": { "cmd": "", "timeoutS": 1 } }),
        json!({ "kind": "intent", "args": { "type": "power.off", "args": {} } }),
        json!({ "kind": "shot", "args": {}, "x": 1 }),
        json!({ "kind": "x", "args": {} }),
    ] {
        let answer = server.lab(Method::POST, &path, body.to_string()).await;
        assert_eq!(answer.refusal(), refused(400, "bad_request"), "{body}");
    }
    let nobody = format!("boards/{}/commands", "0".repeat(64));
    let shot = json!({ "kind": "shot", "args": {} }).to_string();
    let answer = server.lab(Method::POST, &nobody, shot).await;
    assert_eq!(answer.refusal(), refused(404, "not_found"));
    let unknown = format!("commands/{}", id());
    let answer = server.lab(Method::GET, &unknown, "").await;
    assert_eq!(answer.refusal(), refused(404, "not_found"));
    let answer = server
        .lab(Method::GET, &format!("{unknown}?wait=31"), "")
        .await;
    assert_eq!(answer.refusal(), refused(400, "bad_request"));
}

#[tokio::test]
async fn a_lost_command_is_given_again_but_never_a_root_command() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let shot = server.command(&board, "shot", json!({})).await;
    let args = json!({ "cmd": "reboot", "timeoutS": 100 });
    let root = server.command(&board, "root", args).await;
    let later = || server.sql("UPDATE lab_commands SET delivered_at = delivered_at - 121");
    assert_eq!(orders(&server, &board).await.len(), 2);
    for _ in 0..2 {
        later();
        let again = orders(&server, &board).await;
        assert_eq!(again.len(), 1);
        assert_eq!(again[0]["id"], shot);
    }
    // Root's own time and a minute are over.
    assert_eq!(command(&server, &root).await["status"], "expired");
    assert_eq!(command(&server, &shot).await["status"], "delivered");
    later();
    assert_eq!(command(&server, &shot).await["error"], "expired");

    let never = server.command(&board, "info", json!({})).await;
    server.sql("UPDATE lab_commands SET created_at = created_at - 602");
    assert_eq!(command(&server, &never).await["status"], "expired");
}

#[tokio::test]
async fn eight_commands_at_once() {
    let server = Server::start().await;
    let board = server.enroll().await;
    for _ in 0..9 {
        server.command(&board, "info", json!({})).await;
    }
    assert_eq!(orders(&server, &board).await.len(), 8);
    assert_eq!(orders(&server, &board).await.len(), 1);
    // A board that does not ask for them gets none.
    server.command(&board, "info", json!({})).await;
    let news = board.call(Method::GET, "poll?cursor=0&model=2", "").await;
    assert!(news.json().get("lab").is_none());
}

#[tokio::test]
async fn pictures_of_the_board() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let shot = server.command(&board, "shot", json!({})).await;
    let send = |part: &str, body: &[u8]| {
        let path = format!("lab/shot?id={shot}&part={part}");
        let body = body.to_vec();
        let board = &board;
        async move { board.call(Method::POST, &path, body).await }
    };
    assert_eq!(send("half", JPEG).await.status, 400);
    assert_eq!(send("full", b"PNG").await.status, 415);
    let other = server.enroll().await;
    let path = format!("lab/shot?id={shot}&part=full");
    assert_eq!(other.call(Method::POST, &path, JPEG).await.status, 404);

    let seen = format!("shots/{shot}");
    assert_eq!(server.lab(Method::GET, &seen, "").await.status, 404);
    assert_eq!(send("full", JPEG).await.status, 204);
    let got = server.lab(Method::GET, &seen, "").await;
    assert_eq!((got.status, got.body.as_slice()), (200, JPEG));
    assert_eq!(got.header("Content-Type"), "image/jpeg");
    assert_eq!(got.header("Cache-Control"), "no-store");
    let shown = command(&server, &shot).await;
    assert_eq!(shown["shot"], format!("/v1/lab/shots/{shot}"));

    let live = format!("boards/{}/live", board.id);
    assert_eq!(server.lab(Method::GET, &live, "").await.status, 404);
    let big = [JPEG, &vec![0; 200 << 10]].concat();
    assert_eq!(send("live", &big).await.status, 413);
    assert_eq!(send("live", JPEG).await.status, 204);
    let got = server.lab(Method::GET, &live, "").await;
    assert_eq!((got.status, got.body.as_slice()), (200, JPEG));
    let at: i64 = got.header("X-TP-Shot-At").parse().unwrap();
    assert!(at > 1_700_000_000_000);
}

#[tokio::test]
async fn the_state_is_kept_together() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let path = format!("boards/{}/state", board.id);
    let none = refused(404, "no_state");
    for _ in 0..2 {
        let answer = server.lab(Method::GET, &path, "").await;
        assert_eq!(answer.refusal(), none);
    }
    // The board is asked, but not with every look.
    let (_, asked) = board.catch_up(0).await;
    assert_eq!(kinds(&asked), ["sync"]);
    let whole = json!({ "v": 1, "kind": "state", "rev": 4, "snapshot": { "rev": 4, "a": [1] } });
    board.say(whole).await;
    let change = json!([{ "op": "add", "path": "/a/-", "value": { "b": 2 } }]);
    board
        .say(json!({ "v": 1, "kind": "state", "rev": 5, "patch": change }))
        .await;
    let answer = server.lab(Method::GET, &path, "").await;
    assert_eq!(answer.json(), json!({ "rev": 5, "a": [1, { "b": 2 }] }));
    assert_eq!(answer.header("X-TP-Rev"), "5");

    // The lab's wishes are based on it.
    let intent = json!({ "type": "link.open", "args": { "url": "https://eba.gov.tr" } });
    let wish = server.command(&board, "intent", intent).await;
    assert_eq!(command(&server, &wish).await["status"], "delivered");
    let (_, got) = board.catch_up(1).await;
    assert_eq!(got[0]["baseRev"], 5);
    let ack = json!({ "v": 1, "kind": "ack", "id": wish, "ok": false, "code": "bad_args" });
    board.say(ack).await;
    let answered = command(&server, &wish).await;
    assert_eq!(answered["error"], "bad_args");
    assert_eq!(answered["data"], json!({ "ok": false, "code": "bad_args" }));

    board
        .say(json!({ "v": 1, "kind": "state", "rev": 9, "patch": change }))
        .await;
    let answer = server.lab(Method::GET, &path, "").await;
    assert_eq!(answer.refusal(), none);
}

#[tokio::test]
async fn a_file_from_the_computer() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let path = format!("boards/{}/material?ext=", board.id);
    let send = |ext: &str, body: &str| {
        let (path, body) = (format!("{path}{ext}"), body.to_owned());
        let server = &server;
        async move { server.lab(Method::POST, &path, body).await }
    };
    let first = send("txt", "merhaba").await;
    assert_eq!(first.status, 201);
    let file = first.json()["materialId"].as_str().unwrap().to_owned();
    // The same file once more is the same file.
    assert_eq!(send("txt", "merhaba").await.json()["materialId"], file);
    let (_, told) = board.catch_up(0).await;
    assert_eq!(kinds(&told), ["system.incoming", "system.incoming"]);
    let path = format!("material/{file}");
    let got = board.call(Method::GET, &path, "").await;
    assert_eq!(got.body, b"merhaba");
    assert_eq!(send("exe", "MZ").await.status, 400);
    assert_eq!(send("pdf", "MZ").await.status, 415);
    assert_eq!(send("txt", "").await.status, 400);
}

#[tokio::test]
async fn the_boards_and_their_phones() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let boards = || async { server.lab(Method::GET, "boards", "").await.json() };
    let seen = &boards().await[0];
    assert_eq!(seen["board"], board.id);
    assert_eq!(seen["short"], board.id[..8]);
    assert_eq!((&seen["name"], &seen["polls"]), (&json!("3-A"), &json!(0)));
    assert_eq!(seen["online"], false);
    assert_eq!(seen["selftest"], json!(null));
    let phone = Phone::new();
    phone.pair(&server, &board, "Ayşe").await;
    let socket = phone.take_control(&server, "Ayşe").await;
    let cursor = server.empty(&board);
    let (_, seen) = tokio::join!(board.poll(cursor), async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        boards().await
    });
    assert_eq!(
        (&seen[0]["online"], &seen[0]["polls"]),
        (&json!(true), &json!(1))
    );
    assert_eq!(seen[0]["controlled"], true);

    let path = format!("boards/{}/devices", board.id);
    let devices = || async {
        let devices = server.lab(Method::GET, &path, "").await.json();
        devices["devices"][0].clone()
    };
    let device = devices().await;
    assert_eq!(
        (&device["name"], &device["holdsLease"]),
        (&json!("Ayşe"), &json!(true))
    );
    assert_eq!(device["revokedAt"], json!(null));
    assert!(device["lastSeenAt"].as_i64() > Some(0));
    drop(socket);

    let device = format!("{path}/{}", device["id"].as_str().unwrap());
    let removed = server.lab(Method::DELETE, &device, "").await;
    assert_eq!((removed.status, removed.body.len()), (204, 0));
    let again = server.lab(Method::DELETE, &device, "").await;
    assert_eq!(again.refusal(), refused(404, "not_found"));
    let gone = devices().await;
    assert!(gone["revokedAt"].as_i64() > Some(0));
    assert_eq!(gone["holdsLease"], false);
    assert_eq!(phone.connect(&server).await.ended().await, 4401);
}

#[tokio::test]
async fn what_the_classroom_is_like() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let phone = Phone::new();
    phone.pair(&server, &board, "Ayşe").await;
    for _ in 0..2 {
        let mut socket = phone.take_control(&server, "Ayşe").await;
        let wish = id();
        let envelope = json!({
            "v": 1, "kind": "intent", "id": wish, "baseRev": 0, "type": "audio.set", "args": {},
        });
        let cursor = server.empty(&board);
        socket.say(&json!({ "t": "intent", "env": envelope })).await;
        // The answer has to come after the wish.
        let (_, got) = board.catch_up(cursor).await;
        assert_eq!(got[0]["id"], wish);
        board
            .say(json!({ "v": 1, "kind": "ack", "id": wish, "ok": true, "rev": 1 }))
            .await;
        socket.hear().await;
        drop(socket);
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    let path = format!("boards/{}/field", board.id);
    let field = server.lab(Method::GET, &path, "").await.json();
    assert_eq!(field["board"], board.id);
    assert_eq!(
        field["to"].as_i64().unwrap() - field["from"].as_i64().unwrap(),
        86_400_000
    );
    assert_eq!(field["acks"]["count"], 2);
    assert_eq!(field["acks"]["byType"]["audio.set"]["count"], 2);
    assert_eq!(field["phoneReady"]["count"], 2);
    assert_eq!(field["phoneGaps"]["count"], 1);
    let none = json!({ "count": 0, "longestS": 0, "last": [] });
    assert_eq!(field["boardGaps"], none);
    assert_eq!(field["selftests"], json!([]));
    for hours in ["0", "169", "x", "1&hours=1"] {
        let path = format!("{path}?hours={hours}");
        let answer = server.lab(Method::GET, &path, "").await;
        assert_eq!(answer.refusal(), refused(400, "bad_hours"), "{hours}");
    }
}
