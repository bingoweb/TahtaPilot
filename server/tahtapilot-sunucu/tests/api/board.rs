//! What a board asks of the server.

use std::time::{Duration, Instant, SystemTime};

use ed25519_dalek::SigningKey;
use hmac::{Hmac, KeyInit as _, Mac as _};
use reqwest::Method;
use serde_json::json;

use crate::world::{
    Answer, HOLD, HOOK, Phone, SOON, Server, enrollment, id, kinds, random, refused,
};

#[tokio::test]
async fn a_board_is_known_by_its_key() {
    let server = Server::start().await;
    let key = SigningKey::from_bytes(&random());
    let board = server.enroll_key(key.clone()).await;
    assert_eq!(
        board.id,
        tp_protocol::sha256_hex(key.verifying_key().as_bytes())
    );
    assert_eq!(server.enroll_key(key.clone()).await.id, board.id);

    for (name, value) in [
        ("name", json!(" ")),
        ("publicKey", json!("short")),
        ("extra", json!(1)),
    ] {
        let mut wrong = enrollment(&key);
        wrong[name] = value;
        let answer = server.post("/v1/board/enroll", &wrong).await;
        assert_eq!(answer.refusal(), refused(400, "bad_request"), "{name}");
    }
    let text = server
        .ask(Method::POST, "/v1/board/enroll")
        .body(enrollment(&key).to_string());
    assert_eq!(
        Answer::of(text).await.refusal(),
        refused(415, "bad_request")
    );
}

#[tokio::test]
async fn a_server_may_ask_for_a_code_and_count_its_boards() {
    let settings = [
        ("TP_ENROLLMENT_MODE", "code"),
        ("TP_ACTIVATION_CODE", "okul"),
    ];
    let server = Server::with(&settings).await;
    let mut asks = enrollment(&SigningKey::from_bytes(&random()));
    let path = "/v1/board/enroll";
    for wrong in ["", "Okul"] {
        asks["activationCode"] = wrong.into();
        let answer = server.post(path, &asks).await;
        assert_ne!(answer.status, 200);
    }
    asks["activationCode"] = "okul".into();
    assert_eq!(server.post(path, &asks).await.status, 200);

    let small = Server::with(&[("TP_MAX_BOARDS", "1")]).await;
    let board = small.enroll().await;
    let answer = small.post(path, &asks).await;
    assert_eq!(answer.refusal(), refused(503, "enrollment_full"));
    // The one that is in may come again.
    assert_eq!(small.enroll_key(board.key.clone()).await.id, board.id);

    let closed = Server::with(&[("TP_ENROLLMENT_MODE", "code")]).await;
    let answer = closed.post(path, &asks).await;
    assert_eq!(answer.refusal(), refused(503, "enrollment_disabled"));
}

#[tokio::test]
async fn one_client_may_enroll_five_times_a_minute() {
    let server = Server::start().await;
    let body = enrollment(&SigningKey::from_bytes(&random()));
    for n in 0..6 {
        let answer = server.post_again("/v1/board/enroll", &body).await;
        assert_eq!(answer.status, if n < 5 { 200 } else { 429 });
    }
}

#[tokio::test]
async fn only_the_boards_own_fresh_signature_counts() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let unauthorized = refused(401, "unauthorized");

    // Another key under this board's name.
    let mut liar = server.enroll().await;
    liar.id.clone_from(&board.id);
    let answer = liar.call(Method::POST, "invite", "").await;
    assert_eq!(answer.refusal(), unauthorized);
    // A board that nobody knows, and no signature at all.
    let mut stranger = server.enroll().await;
    stranger.id = "0".repeat(64);
    let answer = stranger.call(Method::POST, "invite", "").await;
    assert_eq!(answer.refusal(), unauthorized);
    let answer = server.get("/v1/board/poll?cursor=0&model=2").await;
    assert_eq!(answer.refusal(), unauthorized);

    // The same signed request twice, and another body under it.
    let uri = "/v1/board/events?n=1";
    let envelope = json!({ "v": 1, "kind": "ack", "id": id(), "ok": true, "rev": 1 });
    let body = json!({ "envelopes": [envelope] }).to_string();
    let now = SystemTime::now();
    let (time, sig) = tp_signing::sign(&board.key, "POST", uri, now, body.as_bytes());
    let send = |body: &str| {
        let request = server
            .ask(Method::POST, uri)
            .header("X-TP-Board", &board.id)
            .header("X-TP-Time", &time)
            .header("X-TP-Sig", &sig)
            .body(body.to_owned());
        Answer::of(request)
    };
    assert_eq!(send(&body.replace("true", "false")).await.status, 401);
    assert_eq!(send(&body).await.status, 204);
    assert_eq!(send(&body).await.refusal(), unauthorized);
}

#[tokio::test]
async fn a_board_with_a_wrong_clock_hears_the_time() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let late = SystemTime::now() + Duration::from_secs(200);
    let answer = board.call_at(late, Method::POST, "invite", "").await;
    assert_eq!(answer.refusal(), refused(401, "clock_skew"));
    assert!(answer.headers.contains_key("X-TP-Server-Sig"));
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let now = i64::try_from(now.unwrap().as_millis()).unwrap();
    let told = answer.json()["serverTime"].as_i64().unwrap();
    assert!((now - told).abs() < 5000, "{told}");
    let near = SystemTime::now() + Duration::from_secs(170);
    let answer = board.call_at(near, Method::POST, "invite", "").await;
    assert_eq!(answer.status, 200);
}

#[tokio::test]
async fn a_body_has_its_limit() {
    let server = Server::start().await;
    let board = server.enroll().await;
    for (path, limit) in [("events", 64 << 10), ("report", 16 << 10)] {
        let answer = board.call(Method::POST, path, vec![b' '; limit + 1]).await;
        assert_eq!(answer.status, 413, "{path}");
        let answer = board.call(Method::POST, path, vec![b' '; limit]).await;
        assert_eq!(answer.status, 400, "{path}");
    }
}

#[tokio::test]
async fn a_question_waits_for_news() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let since = Instant::now();
    let news = board.poll(0).await;
    assert!(since.elapsed() >= HOLD, "{:?}", since.elapsed());
    // A board may ask for a shorter hold.
    let since = Instant::now();
    let path = format!("poll?cursor={}&model=2&wait=1", server.queue_before(&board));
    assert_eq!(board.call(Method::GET, &path, "").await.status, 200);
    assert!(since.elapsed() < HOLD, "{:?}", since.elapsed());
    assert_eq!(news["cursor"], 0);
    assert_eq!(news["envelopes"], json!([]));
    assert!(news["serverTime"].as_i64().unwrap() > 1_700_000_000_000);
    for absent in ["update", "selftest", "lab"] {
        assert!(news.get(absent).is_none(), "{absent}");
    }

    let since = Instant::now();
    let (news, _) = tokio::join!(board.poll(0), async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let path = format!("boards/{}/state", board.id);
        server.lab(Method::GET, &path, "").await
    });
    assert!(since.elapsed() < SOON);
    assert_eq!(news["cursor"], 1);
    assert_eq!(news["envelopes"], json!([{ "v": 1, "kind": "sync" }]));
}

/// An update restarts the server: the board's open question gets its answer.
#[cfg(unix)]
#[tokio::test]
async fn a_server_that_stops_answers_first() {
    let mut server = Server::start().await;
    let board = server.enroll().await;
    let since = Instant::now();
    let (news, ()) = tokio::join!(board.poll(0), async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        server.ask_to_stop();
    });
    assert!(since.elapsed() < SOON, "{:?}", since.elapsed());
    assert_eq!(news["envelopes"], json!([]));
    assert!(server.stopped().await.success());
}

#[tokio::test]
async fn the_queue_keeps_what_the_board_has_not_confirmed() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let intent = json!({ "type": "audio.set", "args": { "volume": 40 } });
    let first = server.command(&board, "intent", intent.clone()).await;
    let second = server.command(&board, "intent", intent).await;
    for _ in 0..2 {
        let news = board.poll(0).await;
        assert_eq!(news["cursor"], 2);
        let got = news["envelopes"].as_array().unwrap();
        assert_eq!(
            (&got[0]["id"], &got[1]["id"]),
            (&json!(first), &json!(second))
        );
        assert_eq!(got[0]["args"], json!({ "volume": 40 }));
    }
    let (cursor, left) = board.catch_up(1).await;
    assert_eq!((cursor, left.len()), (2, 1));
    // What was confirmed is gone for good.
    let (_, left) = board.catch_up(0).await;
    assert_eq!(left[0]["id"], second);

    // A board that has lost count hears where it stands.
    let answer = board.call(Method::GET, "poll?cursor=3&model=2", "").await;
    assert_eq!(answer.status, 409);
    assert!(answer.headers.contains_key("X-TP-Server-Sig"));
    let told = json!({ "error": "cursor_ahead", "cursor": 2 });
    assert_eq!(answer.json(), told);
}

#[tokio::test]
async fn old_wishes_are_not_carried_out_late() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let intent = json!({ "type": "desktop.show", "args": {} });
    server.command(&board, "intent", intent.clone()).await;
    server
        .lab(Method::GET, &format!("boards/{}/state", board.id), "")
        .await;
    let invite = board.call(Method::POST, "invite", "").await.json();
    let phone = Phone::new();
    phone
        .redeem(&server, invite["invite"].as_str().unwrap(), "Telefon")
        .await;
    // The phone has given up on the first wish by now.
    server.sql("UPDATE queue SET created_at = created_at - 12");
    server.command(&board, "intent", intent).await;
    let (cursor, left) = board.catch_up(0).await;
    assert_eq!(cursor, 4);
    assert_eq!(kinds(&left), ["sync", "system.approval", "desktop.show"]);
    // The server's own notices have no age.
    server.sql("UPDATE queue SET created_at = created_at - 50");
    let (_, left) = board.catch_up(0).await;
    assert_eq!(kinds(&left), ["system.approval"]);
}

#[tokio::test]
async fn a_tap_waits_less_than_other_wishes() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let tap = json!({ "type": "screen.tap", "args": { "x": 5000, "y": 5000 } });
    let show = json!({ "type": "desktop.show", "args": {} });
    for intent in [&tap, &show] {
        server.command(&board, "intent", intent.clone()).await;
    }
    server.sql("UPDATE queue SET created_at = created_at - 5");
    server.command(&board, "intent", tap).await;
    let (_, left) = board.catch_up(0).await;
    assert_eq!(kinds(&left), ["desktop.show", "screen.tap"]);
}

#[tokio::test]
async fn a_pile_of_old_wishes_does_not_hold_up_a_new_one() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let intent = json!({ "type": "desktop.show", "args": {} });
    for _ in 0..70 {
        server.command(&board, "intent", intent.clone()).await;
    }
    server.sql("UPDATE queue SET created_at = created_at - 12");
    server.command(&board, "intent", intent).await;
    let (cursor, left) = board.catch_up(0).await;
    assert_eq!(cursor, 71);
    assert_eq!(kinds(&left), ["desktop.show"]);
}

#[tokio::test]
async fn a_question_is_asked_in_one_way() {
    let server = Server::start().await;
    let board = server.enroll().await;
    for query in [
        "",
        "cursor=0",
        "cursor=0&model=1",
        "cursor=0&model=2&model=2",
        "cursor=-1&model=2",
        "cursor=01&model=2",
        "cursor=0&cursor=0&model=2",
        "cursor=0&model=2&lab=2",
        "cursor=0&model=2&clock=true",
        "cursor=0&model=2&wait=0",
        "cursor=0&model=2&wait=111",
    ] {
        let path = format!("poll?{query}");
        let answer = board.call(Method::GET, &path, "").await;
        assert_eq!(answer.refusal(), refused(400, "bad_cursor"), "{query}");
    }
}

#[tokio::test]
async fn boards_say_only_answers_and_states() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let ack = json!({ "v": 1, "kind": "ack", "id": id(), "ok": true, "rev": 1 });
    for body in [
        json!({ "envelopes": [] }),
        json!({ "envelopes": [{ "v": 1, "kind": "sync" }] }),
        json!({ "envelopes": [{ "v": 2, "kind": "ack", "id": id(), "ok": true, "rev": 1 }] }),
        json!({ "envelopes": [ack], "x": 1 }),
        json!({ "envelopes": vec![ack.clone(); 65] }),
        json!([]),
    ] {
        let answer = board.post("events", &body).await;
        assert_eq!(answer.refusal(), refused(400, "bad_envelope"), "{body}");
    }
}

#[tokio::test]
async fn github_wakes_the_boards() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let tell = |event: &'static str, body: String, secret: &str| {
        let mut mac = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(body.as_bytes());
        let signature = tp_protocol::hex_lower(&mac.finalize().into_bytes());
        let request = server
            .ask(Method::POST, "/v1/update/hook")
            .header("X-Hub-Signature-256", format!("sha256={signature}"))
            .header("X-GitHub-Event", event)
            .body(body);
        Answer::of(request)
    };
    let news = json!({ "action": "published", "release": { "tag_name": "v0.999" } });
    let news = news.to_string();
    let answer = tell("release", news.clone(), "wrong").await;
    assert_eq!(answer.refusal(), refused(401, "bad_signature"));
    assert_eq!(tell("ping", "{}".to_owned(), HOOK).await.status, 204);

    let since = Instant::now();
    let (woken, answer) = tokio::join!(board.poll(0), async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        tell("release", news.clone(), HOOK).await
    });
    assert_eq!(answer.status, 204);
    assert!(since.elapsed() < SOON);
    let first = woken["update"].as_i64().unwrap();
    // Each release counts, also for a board that asks later.
    tell("release", news, HOOK).await;
    server.command(&board, "info", json!({})).await;
    assert!(board.poll(0).await["update"].as_i64().unwrap() > first);

    let deaf = Server::with(&[("TP_UPDATE_HOOK_SECRET", "")]).await;
    let answer = deaf.post("/v1/update/hook", &json!({})).await;
    assert_eq!(answer.status, 404);
}

#[tokio::test]
async fn a_self_test_can_be_asked_for_and_is_kept() {
    let server = Server::start().await;
    let board = server.enroll().await;
    std::fs::write(server.dir.path().join("selftest-request"), "").unwrap();
    server.command(&board, "info", json!({})).await;
    let asked = board.poll(0).await["selftest"].as_i64().unwrap();
    assert!(asked > 1_700_000_000);

    let mut report = json!({
        "version": "0.361", "commit": "a".repeat(40), "at": 1,
        "checks": [{ "name": "clock", "state": "passed" },
                   { "name": "office", "state": "failed", "detail": "ses yok" }],
    });
    assert_eq!(board.post("report", &report).await.status, 204);
    for (name, value) in [
        ("version", json!("1")),
        ("commit", json!("a")),
        ("at", json!(0)),
        ("checks", json!([])),
        ("checks", json!([{ "name": "x", "state": "passed" }])),
        ("checks", json!([{ "name": "clock", "state": "maybe" }])),
        ("extra", json!(1)),
    ] {
        let mut wrong = report.clone();
        wrong[name] = value;
        let answer = board.post("report", &wrong).await;
        assert_eq!(answer.refusal(), refused(400, "bad_request"), "{wrong}");
    }
    report["version"] = json!("0.48.2");
    assert_eq!(board.post("report", &report).await.status, 204);
    let boards = server.lab(Method::GET, "boards", "").await.json();
    assert_eq!(boards[0]["version"], "0.48.2");
    assert_eq!(boards[0]["selftest"]["failed"], json!(["office"]));
}

#[tokio::test]
async fn health_names_the_product() {
    let server = Server::start().await;
    let answer = server.get("/healthz").await;
    let health = answer.json();
    assert_eq!(
        (answer.status, &health["ok"], &health["product"]),
        (200, &json!(true), &json!("tahtapilot"))
    );
    let time = health["time"].as_str().unwrap();
    assert!(time.ends_with('Z') && time.len() == 20, "{time}");
    for path in ["/v1/nothing", "/v1", "/v2/nothing"] {
        assert_eq!(server.get(path).await.status, 404, "{path}");
    }
}
