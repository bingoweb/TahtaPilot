//! A phone meets its board.

use reqwest::Method;
use serde_json::{Value, json};

use crate::world::{Answer, Board, Phone, Server, id, kinds, refused, with_json};

async fn invite(board: &Board<'_>) -> String {
    let answer = board.call(Method::POST, "invite", "").await;
    assert_eq!(answer.status, 200);
    let answer = answer.json();
    let invite = answer["invite"].as_str().unwrap().to_owned();
    assert_eq!(answer["url"], format!("https://tahta.example/e/{invite}"));
    invite
}

/// Redeems a fresh invite: the pairing's id and the digits on the board.
async fn begin(server: &Server, board: &Board<'_>, phone: &Phone) -> (String, String) {
    server.empty(board);
    let invite = invite(board).await;
    let redeemed = phone.redeem(server, &invite, "Ayşe").await;
    assert_eq!(redeemed.status, 200, "{redeemed:?}");
    let redeemed = redeemed.json();
    assert_eq!(redeemed["status"], "pending_approval");
    assert_eq!(redeemed["confirm"], "code");
    let (_, asked) = board.catch_up(server.queue_before(board)).await;
    let code = asked[0]["args"]["code"].as_str().unwrap();
    let pairing = redeemed["pairingId"].as_str().unwrap();
    assert_eq!(asked[0]["args"]["pairingId"], pairing);
    (pairing.to_owned(), code.to_owned())
}

async fn confirm(server: &Server, pairing: &str, code: &str) -> Answer {
    let body = json!({ "pairingId": pairing, "code": code });
    server.post("/v1/pair/confirm", &body).await
}

async fn status(server: &Server, pairing: &str) -> Value {
    let answer = server.get(&format!("/v1/pair/status/{pairing}")).await;
    answer.json()["status"].clone()
}

fn another(code: &str) -> String {
    format!("{:04}", (code.parse::<u32>().unwrap() + 1) % 10_000)
}

#[tokio::test]
async fn the_digits_on_the_board_let_a_phone_in() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let phone = Phone::new();
    let (pairing, code) = begin(&server, &board, &phone).await;
    assert_eq!(status(&server, &pairing).await, "pending_approval");
    let wrong = confirm(&server, &pairing, &another(&code)).await;
    assert_eq!(wrong.status, 403);
    assert_eq!(wrong.json(), json!({ "error": "wrong_code", "left": 2 }));
    let right = confirm(&server, &pairing, &code).await;
    assert_eq!(right.json(), json!({ "status": "approved" }));
    assert_eq!(status(&server, &pairing).await, "approved");
    let again = confirm(&server, &pairing, &code).await;
    let decided = json!({ "error": "already_decided", "status": "approved" });
    assert_eq!((again.status, again.json()), (409, decided));
    // The digits leave the board's screen.
    let (_, told) = board.catch_up(server.queue_before(&board)).await;
    let closed = json!({ "pairingId": pairing, "outcome": "approved" });
    assert_eq!(told.last().unwrap()["args"], closed);

    // A phone that the board knows needs no digits.
    let token = invite(&board).await;
    let redeemed = phone.redeem(&server, &token, "Ayşe").await.json();
    assert_eq!(redeemed["status"], "approved");
    assert!(redeemed.get("confirm").is_none());
}

#[tokio::test]
async fn three_wrong_tries_end_it() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let (pairing, code) = begin(&server, &board, &Phone::new()).await;
    for left in [2, 1, 0] {
        let wrong = confirm(&server, &pairing, &another(&code)).await;
        assert_eq!(wrong.json()["left"], left);
    }
    let late = confirm(&server, &pairing, &code).await;
    assert_eq!(late.refusal(), refused(409, "already_decided"));
    assert_eq!(status(&server, &pairing).await, "rejected");
    let (_, told) = board.catch_up(server.queue_before(&board)).await;
    assert_eq!(told.last().unwrap()["args"]["outcome"], "rejected");
}

#[tokio::test]
async fn the_board_can_only_say_no() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let other = server.enroll().await;
    let (pairing, _) = begin(&server, &board, &Phone::new()).await;
    let decide = |accept: bool| json!({ "pairingId": pairing, "accept": accept });
    let answer = other.post("pairing/decide", &decide(false)).await;
    assert_eq!(answer.refusal(), refused(404, "not_found"));
    let answer = board.post("pairing/decide", &decide(true)).await;
    assert_eq!(answer.refusal(), refused(409, "code_required"));
    let answer = board.post("pairing/decide", &decide(false)).await;
    assert_eq!(answer.json(), json!({ "status": "rejected" }));
    let answer = board.post("pairing/decide", &decide(false)).await;
    assert_eq!(answer.refusal(), refused(409, "already_decided"));
}

#[tokio::test]
async fn everything_has_its_time() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let phone = Phone::new();
    let gone = refused(410, "invite_gone");
    // A new QR code leaves the one before good: the camera may still be on it.
    let first = invite(&board).await;
    let second = invite(&board).await;
    assert_eq!(phone.redeem(&server, &first, "a").await.status, 200);
    // Each is good for one phone.
    let answer = Phone::new().redeem(&server, &first, "b").await;
    assert_eq!(answer.refusal(), gone);
    // A teacher who is slow to type has five minutes, not one.
    server.sql("UPDATE invites SET expires_at = expires_at - 240");
    assert_eq!(phone.redeem(&server, &second, "a").await.status, 200);
    let old = invite(&board).await;
    server.sql("UPDATE invites SET expires_at = expires_at - 302");
    let answer = phone.redeem(&server, &old, "a").await;
    assert_eq!(answer.refusal(), gone);

    let (pairing, code) = begin(&server, &board, &phone).await;
    server.sql("UPDATE pairings SET created_at = created_at - 302");
    assert_eq!(status(&server, &pairing).await, "expired");
    let answer = confirm(&server, &pairing, &code).await;
    assert_eq!(answer.refusal(), refused(409, "expired"));
}

#[tokio::test]
async fn digits_of_a_pairing_that_ran_out_never_reach_the_board() {
    let server = Server::start().await;
    let board = server.enroll().await;
    server.empty(&board);
    let token = invite(&board).await;
    assert_eq!(
        Phone::new().redeem(&server, &token, "Ayşe").await.status,
        200
    );
    server.sql("UPDATE queue SET created_at = created_at - 302");
    let (_, told) = board.catch_up(server.queue_before(&board)).await;
    assert!(told.is_empty(), "{told:?}");
}

#[tokio::test]
async fn once_a_phone_is_in_the_other_qr_codes_open_nothing() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let phone = Phone::new();
    let spare = invite(&board).await;
    let (pairing, code) = begin(&server, &board, &phone).await;
    assert_eq!(confirm(&server, &pairing, &code).await.status, 200);
    let answer = Phone::new().redeem(&server, &spare, "Ali").await;
    assert_eq!(answer.refusal(), refused(410, "invite_gone"));
    // The same for a phone the board already knows.
    let spare = invite(&board).await;
    let used = invite(&board).await;
    assert_eq!(
        phone.redeem(&server, &used, "Ayşe").await.json()["status"],
        "approved"
    );
    let answer = Phone::new().redeem(&server, &spare, "Ali").await;
    assert_eq!(answer.refusal(), refused(410, "invite_gone"));
}

#[tokio::test]
async fn a_lost_answer_is_given_again_to_the_same_phone() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let phone = Phone::new();
    server.empty(&board);
    let token = invite(&board).await;
    let first = phone.redeem(&server, &token, "Ayşe").await.json();
    let again = phone.redeem(&server, &token, "Ayşe").await.json();
    assert_eq!(again, first);
    let (_, told) = board.catch_up(server.queue_before(&board)).await;
    assert_eq!(told.len(), 1, "the board is asked once");
    // Another phone gets nothing from a used code.
    let other = Phone::new().redeem(&server, &token, "Ali").await;
    assert_eq!(other.refusal(), refused(410, "invite_gone"));
}

#[tokio::test]
async fn the_phone_learns_that_the_board_shows_the_digits() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let other = server.enroll().await;
    let (pairing, _) = begin(&server, &board, &Phone::new()).await;
    let status = format!("/v1/pair/status/{pairing}");
    assert_eq!(server.get(&status).await.json()["shown"], false);
    let body = json!({ "pairingId": pairing });
    let answer = other.post("pairing/shown", &body).await;
    assert_eq!(answer.refusal(), refused(404, "not_found"));
    assert_eq!(board.post("pairing/shown", &body).await.status, 204);
    assert_eq!(server.get(&status).await.json()["shown"], true);
}

#[tokio::test]
async fn a_known_phone_takes_the_qr_off_the_board() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let phone = Phone::new();
    phone.pair(&server, &board, "Ayşe").await;
    server.empty(&board);
    let token = invite(&board).await;
    let redeemed = phone.redeem(&server, &token, "Ayşe").await.json();
    let (_, told) = board.catch_up(server.queue_before(&board)).await;
    let closed = json!({ "pairingId": redeemed["pairingId"], "outcome": "approved" });
    assert_eq!(told.last().unwrap()["args"], closed);
}

#[tokio::test]
async fn nonsense_is_refused() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let token = invite(&board).await;
    let phone = Phone::new();
    let good = json!({ "invite": token, "devicePublicKey": phone.public, "deviceName": "a" });
    for (name, value) in [
        ("invite", json!("short")),
        ("devicePublicKey", json!("BAAA")),
        ("devicePublicKey", json!(format!("B{}", "A".repeat(86)))),
        ("deviceName", json!("")),
        ("deviceName", json!("a\nb")),
        ("deviceName", json!("\u{200b}")),
        ("deviceName", json!("a".repeat(41))),
        ("x", json!(1)),
    ] {
        let mut wrong = good.clone();
        wrong[name] = value;
        let answer = server.post("/v1/pair/redeem", &wrong).await;
        assert_eq!(answer.refusal(), refused(400, "bad_request"), "{wrong}");
    }
    assert_eq!(server.post("/v1/pair/redeem", &good).await.status, 200);
    let answer = confirm(&server, &id(), "1234").await;
    assert_eq!(answer.refusal(), refused(404, "not_found"));
    let answer = confirm(&server, &id(), "12a4").await;
    assert_eq!(answer.refusal(), refused(400, "bad_request"));
    let answer = server.get(&format!("/v1/pair/status/{}", id())).await;
    assert_eq!(answer.refusal(), refused(404, "not_found"));
}

#[tokio::test]
async fn one_client_has_five_tries_a_minute() {
    let server = Server::start().await;
    for (path, body) in [
        ("redeem", json!({})),
        ("confirm", json!({ "pairingId": id(), "code": "1234" })),
    ] {
        for n in 0..6 {
            let request = server
                .http
                .post(format!("{}/v1/pair/{path}", server.url))
                .header("CF-Connecting-IP", "192.0.2.7");
            let limited = Answer::of(with_json(request, &body)).await.status == 429;
            assert_eq!(limited, n == 5, "{path}");
        }
    }
}

#[tokio::test]
async fn a_forgotten_phone_has_to_begin_again() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let (phone, other) = (Phone::new(), Phone::new());
    phone.pair(&server, &board, "Ayşe").await;
    let (waiting, _) = begin(&server, &board, &other).await;
    let mut socket = phone.take_control(&server, "Ayşe").await;
    server.empty(&board);
    let forgotten = board.call(Method::POST, "devices/forget", "").await;
    assert_eq!(forgotten.status, 204);
    assert_eq!(socket.ended().await, 4401);
    assert_eq!(status(&server, &waiting).await, "rejected");
    let (_, told) = board.catch_up(server.queue_before(&board)).await;
    assert_eq!(kinds(&told), ["system.controller"]);
    assert_eq!(told[0]["args"], json!({ "name": null }));
    assert_eq!(phone.connect(&server).await.ended().await, 4401);
    // With new digits it is the same phone as before.
    phone.pair(&server, &board, "Ayşe 2").await;
    phone.take_control(&server, "Ayşe 2").await;
    let path = format!("boards/{}/devices", board.id);
    let devices = server.lab(Method::GET, &path, "").await.json();
    assert_eq!(devices["devices"].as_array().unwrap().len(), 1);
}
