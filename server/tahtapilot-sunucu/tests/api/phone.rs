//! The phone in control, its files and its view of the board.

use std::time::{Duration, SystemTime};

use reqwest::{Method, header::RANGE};
use serde_json::{Value, json};

use crate::world::{Answer, Board, Phone, Server, Socket, id, kinds, refused};

/// A board with a phone in control, and nothing left to say.
async fn class(server: &Server) -> (Board<'_>, Phone, Socket) {
    let board = server.enroll().await;
    let phone = Phone::new();
    phone.pair(server, &board, "Ayşe").await;
    let socket = phone.take_control(server, "Ayşe").await;
    server.empty(&board);
    (board, phone, socket)
}

fn intent(id: &str, kind: &str) -> Value {
    json!({
        "t": "intent",
        "env": { "v": 1, "kind": "intent", "id": id, "baseRev": 0, "type": kind, "args": {} },
    })
}

fn no(id: &str, code: &str) -> Value {
    json!({
        "t": "out",
        "env": { "v": 1, "kind": "ack", "id": id, "ok": false, "code": code },
    })
}

#[tokio::test]
async fn a_phone_has_to_prove_who_it_is() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let phone = Phone::new();
    // Nobody let this one in.
    assert_eq!(phone.connect(&server).await.ended().await, 4401);
    phone.pair(&server, &board, "Ayşe").await;
    let mut socket = Socket::open(&server, None).await.unwrap();
    socket.hear().await;
    socket.say(&phone.hello("another nonce")).await;
    assert_eq!(socket.ended().await, 4401);
    let mut socket = Socket::open(&server, None).await.unwrap();
    socket.hear().await;
    socket.say(&json!({ "t": "ping" })).await;
    assert_eq!(socket.ended().await, 4401);
    phone.take_control(&server, "Ayşe").await;
}

#[tokio::test]
async fn another_site_cannot_open_the_connection() {
    let server = Server::start().await;
    let other = Socket::open(&server, Some("https://example.com")).await;
    assert_eq!(other.err(), Some(403));
    let own = server.url.clone();
    assert!(Socket::open(&server, Some(&own)).await.is_ok());
    let answer = server.get("/v1/controller/ws").await;
    assert_eq!(answer.status, 426);
}

#[tokio::test]
async fn a_wish_goes_to_the_board_and_its_answer_comes_back() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let phone = Phone::new();
    phone.pair(&server, &board, "Ayşe").await;
    server.empty(&board);
    let mut socket = phone.take_control(&server, "Ayşe").await;
    // The board hears who is in control and sends its state.
    let before = server.queue_before(&board);
    let (cursor, told) = board.catch_up(before).await;
    assert_eq!(kinds(&told), ["system.controller", "sync"]);
    assert_eq!(told[0]["args"]["name"], "Ayşe");
    let since = told[0]["args"]["since"].as_str().unwrap();
    assert!(since.ends_with('Z') && since.len() == 20, "{since}");

    let wish = id();
    socket.say(&intent(&wish, "audio.set")).await;
    let (_, got) = board.catch_up(cursor).await;
    assert_eq!(got[0]["id"], wish);
    assert_eq!(got[0]["type"], "audio.set");
    assert_eq!(got[0]["lease"].as_str().unwrap().len(), 22);
    let ack = json!({ "v": 1, "kind": "ack", "id": wish, "ok": true, "rev": 7 });
    board.say(ack.clone()).await;
    assert_eq!(socket.hear().await, json!({ "t": "out", "env": ack }));
    // Once is enough, and nobody waits for this other one.
    board.say(ack.clone()).await;
    let mut unknown = ack;
    unknown["id"] = id().into();
    board.say(unknown).await;
    socket.is_quiet().await;
    let state = json!({ "v": 1, "kind": "state", "rev": 1, "snapshot": { "x": [1, 2.5] } });
    board.say(state.clone()).await;
    assert_eq!(socket.hear().await, json!({ "t": "out", "env": state }));
}

#[tokio::test]
async fn some_things_are_not_for_phones() {
    let server = Server::start().await;
    let (board, _, mut socket) = class(&server).await;
    for kind in ["system.controller", "approval.decide"] {
        let wish = id();
        socket.say(&intent(&wish, kind)).await;
        assert_eq!(socket.hear().await, no(&wish, "forbidden"));
    }
    // What makes no sense is passed over.
    for nonsense in [
        json!({ "t": "intent" }),
        json!({ "t": "intent", "env": { "v": 1 } }),
        json!({ "t": "?" }),
        json!([1]),
    ] {
        socket.say(&nonsense).await;
    }
    socket.is_quiet().await;
    // A board that is away cannot do anything.
    server.sql("UPDATE boards SET last_seen_at = last_seen_at - 70");
    let wish = id();
    socket.say(&intent(&wish, "audio.set")).await;
    assert_eq!(socket.hear().await, no(&wish, "shell_offline"));
    // The end of control still reaches it, as the server's own notice.
    let wish = id();
    socket.say(&intent(&wish, "lease.end")).await;
    assert_eq!(socket.hear().await, no(&wish, "shell_offline"));
    let (_, told) = board.catch_up(server.queue_before(&board)).await;
    assert_eq!(kinds(&told), ["system.controller"]);
    assert_eq!(told[0]["args"], json!({ "name": null }));
}

/// A wish sent again over a new connection is as old as the press.
#[tokio::test]
async fn a_wish_sent_again_keeps_its_age() {
    let server = Server::start().await;
    let (board, _, mut socket) = class(&server).await;
    let cursor = server.empty(&board);
    for (kind, waited) in [("desktop.show", 12), ("screen.lock", 3)] {
        let mut wish = intent(&id(), kind);
        wish["waited"] = json!(waited);
        socket.say(&wish).await;
    }
    socket.is_quiet().await;
    let (_, got) = board.catch_up(cursor).await;
    assert_eq!(kinds(&got), ["screen.lock"]);
}

#[tokio::test]
async fn the_newest_phone_is_in_control() {
    let server = Server::start().await;
    let (board, _, mut first) = class(&server).await;
    let other = Phone::new();
    other.pair(&server, &board, "Can").await;
    let mut second = other.take_control(&server, "Can").await;
    assert_eq!(first.hear().await, json!({ "t": "replaced" }));
    assert_eq!(first.ended().await, 4409);
    second.is_quiet().await;
    let state = json!({ "v": 1, "kind": "state", "rev": 1, "snapshot": {} });
    board.say(state.clone()).await;
    assert_eq!(second.hear().await["env"], state);
}

#[tokio::test]
async fn control_ends_at_the_board_and_at_the_phone() {
    let server = Server::start().await;
    let (board, phone, mut socket) = class(&server).await;
    let ended = board.call(Method::POST, "lease/end", "").await;
    assert_eq!(ended.status, 204);
    let (_, told) = board.catch_up(server.queue_before(&board)).await;
    assert_eq!(told[0]["args"], json!({ "name": null }));
    // The phone learns of it with the next thing it says.
    socket.say(&json!({ "t": "ping" })).await;
    assert_eq!(socket.hear().await, json!({ "t": "ended" }));
    assert_eq!(socket.ended().await, 4410);
    // Ending nothing is fine too.
    let again = board.call(Method::POST, "lease/end", "").await;
    assert_eq!(again.status, 204);

    let mut socket = phone.take_control(&server, "Ayşe").await;
    let cursor = server.empty(&board);
    socket.say(&intent(&id(), "lease.end")).await;
    let (_, got) = board.catch_up(cursor).await;
    assert_eq!(kinds(&got), ["lease.end"]);
    socket.say(&json!({ "t": "ping" })).await;
    assert_eq!(socket.ended().await, 1000);
}

#[tokio::test]
async fn a_phone_still_hears_why_its_lease_ended_after_a_day() {
    let server = Server::start().await;
    let (_, _, mut socket) = class(&server).await;
    server.sql("UPDATE leases SET ended_at = unixepoch() - 86400, end_reason = 'board' WHERE ended_at IS NULL");
    socket.say(&json!({ "t": "ping" })).await;
    assert_eq!(socket.hear().await, json!({ "t": "ended" }));
    assert_eq!(socket.ended().await, 4410);
}

#[tokio::test]
async fn a_phone_that_slept_gets_its_board_back() {
    let server = Server::start().await;
    let (board, _, mut socket) = class(&server).await;
    let sleeps = "UPDATE leases SET ended_at = 1, end_reason = 'timeout' WHERE ended_at IS NULL";
    server.sql(sleeps);
    socket.is_quiet().await;
    let (_, told) = board.catch_up(server.queue_before(&board)).await;
    assert_eq!(told[0]["args"]["name"], "Ayşe");
    server.empty(&board);
    let wish = id();
    server.sql(sleeps);
    socket.say(&intent(&wish, "audio.set")).await;
    let (_, got) = board.catch_up(server.queue_before(&board)).await;
    assert_eq!(kinds(&got), ["system.controller", "audio.set"]);
    let lease = got[1]["lease"].as_str().unwrap();
    // Not when somebody else has the board meanwhile.
    server.sql(&format!(
        "{sleeps};
         INSERT INTO leases (id, board_id, device_id, granted_at, last_heartbeat_at)
         SELECT 'another', board_id, device_id, granted_at, last_heartbeat_at
         FROM leases WHERE id = '{lease}'"
    ));
    socket.say(&json!({ "t": "ping" })).await;
    assert_eq!(socket.hear().await, json!({ "t": "replaced" }));
    assert_eq!(socket.ended().await, 4409);
}

#[tokio::test]
async fn a_silent_phone_loses_the_board() {
    let server = Server::start().await;
    let (board, _, _socket) = class(&server).await;
    server.sql("UPDATE leases SET last_heartbeat_at = last_heartbeat_at - 130");
    let mut cursor = server.queue_before(&board);
    for _ in 0..5 {
        let (next, told) = board.catch_up(cursor).await;
        if told.iter().any(|e| e["args"] == json!({ "name": null })) {
            return;
        }
        cursor = next;
    }
    panic!("the board was not told");
}

fn upload(name: &str, body: &[u8]) -> Value {
    let sha256 = tp_protocol::sha256_hex(body);
    json!({ "t": "upload", "ext": name, "size": body.len(), "sha256": sha256 })
}

async fn put(server: &Server, url: &Value, body: &[u8]) -> Answer {
    let request = server.ask(Method::PUT, url.as_str().unwrap());
    Answer::of(request.body(body.to_vec())).await
}

#[tokio::test]
async fn a_file_goes_from_the_phone_to_the_board() {
    let server = Server::start().await;
    let (board, _, mut socket) = class(&server).await;
    let mut pdf = b"%PDF-1.7\n".to_vec();
    pdf.extend((0..2_000_000_u32).map(|n| u8::try_from(n % 251).unwrap()));
    socket.say(&upload("pdf", &pdf)).await;
    let ticket = socket.hear().await;
    assert_eq!(ticket["t"], "upload-ticket");
    let file = ticket["materialId"].as_str().unwrap();
    let sent = put(&server, &ticket["url"], &pdf).await;
    assert_eq!(
        (sent.status, &sent.json()["materialId"]),
        (201, &json!(file))
    );
    let incoming = json!({
        "materialId": file, "ext": "pdf", "size": pdf.len(),
        "sha256": tp_protocol::sha256_hex(&pdf),
    });
    let (_, told) = board.catch_up(server.queue_before(&board)).await;
    assert_eq!(kinds(&told), ["system.incoming"]);
    assert_eq!(told[0]["args"], incoming);

    let path = format!("material/{file}");
    let got = board.call(Method::GET, &path, "").await;
    assert_eq!((got.status, got.body == pdf), (200, true));
    assert_eq!(got.header("Content-Type"), "application/octet-stream");
    assert_eq!(got.header("Cache-Control"), "no-store");
    let other = server.enroll().await;
    let answer = other.call(Method::GET, &path, "").await;
    assert_eq!(answer.refusal(), refused(404, "not_found"));

    // An address is good for one file, and the same file comes only once.
    let again = put(&server, &ticket["url"], &pdf).await;
    assert_eq!(again.refusal(), refused(410, "ticket_gone"));
    socket.say(&upload("pdf", &pdf)).await;
    let kept = json!({ "t": "upload-dedup", "materialId": file });
    assert_eq!(socket.hear().await, kept);
    let (_, told) = board.catch_up(server.queue_before(&board)).await;
    assert_eq!(told.last().unwrap()["args"], incoming);
}

/// What the board gets of a file that is still coming.
async fn stream(board: &Board<'_>, file: &Value, from: usize) -> Answer {
    let path = format!("stream?id={}&from={from}", file.as_str().unwrap());
    board.call(Method::GET, &path, "").await
}

const PIECE: usize = 1 << 20;
const FILM_PIECE: usize = 512 << 10;

/// A video of three pieces, the last one short.
fn video() -> Vec<u8> {
    let mut mp4 = b"\0\0\0\x20ftypisom".to_vec();
    mp4.extend((0..2_500_000_u32).map(|n| u8::try_from(n % 251).unwrap()));
    mp4
}

async fn piece(server: &Server, url: &Value, whole: &[u8], n: usize) -> Answer {
    let url = json!(format!("{}?piece={n}", url.as_str().unwrap()));
    put(server, &url, whole.chunks(PIECE).nth(n).unwrap()).await
}

#[tokio::test]
async fn a_board_gets_a_video_while_it_is_still_coming() {
    let server = Server::start().await;
    let (board, _, mut socket) = class(&server).await;
    let mp4 = video();
    let mut wish = upload("mp4", &mp4);
    wish["durationMs"] = 60_000.into();
    socket.say(&wish).await;
    let ticket = socket.hear().await;
    let (url, file) = (&ticket["url"], &ticket["materialId"]);

    // The pieces come in any order; the board hears of the file once its
    // beginning is there.
    assert_eq!(piece(&server, url, &mp4, 1).await.status, 200);
    let before = server.queue_before(&board);
    assert_eq!(piece(&server, url, &mp4, 0).await.status, 200);
    let mut args = json!({
        "materialId": file, "ext": "mp4", "size": mp4.len(),
        "sha256": tp_protocol::sha256_hex(&mp4), "durationMs": 60_000,
    });
    let (cursor, told) = board.catch_up(before).await;
    assert_eq!(kinds(&told), ["system.stream"]);
    assert_eq!(told[0]["args"], args);
    let got = stream(&board, file, 5).await;
    assert_eq!((got.status, got.body == mp4[5..2 * PIECE]), (200, true));
    let answer = stream(&server.enroll().await, file, 0).await;
    assert_eq!(answer.refusal(), refused(404, "not_found"));

    // The same piece may come again. The board waits for what is missing.
    assert_eq!(piece(&server, url, &mp4, 1).await.status, 200);
    let (rest, sent) = tokio::join!(stream(&board, file, 2 * PIECE), async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        piece(&server, url, &mp4, 2).await
    });
    assert_eq!(sent.status, 201, "{sent:?}");
    assert_eq!((rest.status, rest.body == mp4[2 * PIECE..]), (200, true));

    // A board that does not know streams hears of the whole file as ever.
    let (_, told) = board.catch_up(cursor).await;
    assert_eq!(kinds(&told), ["system.incoming"]);
    args.as_object_mut().unwrap().remove("durationMs");
    assert_eq!(told[0]["args"], args);
    let path = format!("material/{}", file.as_str().unwrap());
    let got = board.call(Method::GET, &path, "").await;
    assert_eq!((got.status, got.body == mp4), (200, true));
    // The answer to the last piece was lost: the phone asks once more.
    let again = piece(&server, url, &mp4, 2).await;
    assert_eq!((again.status, &again.json()["materialId"]), (200, file));
}

fn film() -> Value {
    json!({ "t": "film", "size": 9_000_000, "durationMs": 60_000 })
}

/// The board's question tells that it knows films.
async fn ask_for_films(server: &Server, board: &Board<'_>) {
    let news = server.queue_before(board) - 1;
    board.catch_up_as(news, "film=1").await;
}

#[tokio::test]
async fn a_board_gets_a_film_whose_size_nobody_knows_yet() {
    let server = Server::start().await;
    let (board, _, mut socket) = class(&server).await;
    let mut mkv = vec![0x1a, 0x45, 0xdf, 0xa3];
    mkv.extend((0..1_200_000_u32).map(|n| u8::try_from(n % 251).unwrap()));

    // Only a board that asked for films gets one.
    let refusal = json!({ "t": "upload-error", "code": "unsupported" });
    socket.say(&film()).await;
    assert_eq!(socket.hear().await, refusal);
    ask_for_films(&server, &board).await;
    socket.say(&film()).await;
    let ticket = socket.hear().await;
    assert_eq!(ticket["t"], "upload-ticket", "{ticket}");
    let url = ticket["url"].as_str().unwrap();
    let file = &ticket["materialId"];
    let send = async |n: usize, more: &str| {
        let url = json!(format!("{url}?piece={n}{more}"));
        put(&server, &url, mkv.chunks(FILM_PIECE).nth(n).unwrap()).await
    };

    let before = server.queue_before(&board);
    assert_eq!(send(1, "&ms=40000").await.status, 200);
    let short = send(2, "&ms=60000").await;
    assert_eq!(short.refusal(), refused(400, "bad_request"));
    assert_eq!(send(0, "&ms=20000").await.status, 200);
    let (cursor, told) = board.catch_up(before).await;
    assert_eq!(kinds(&told), ["system.film"]);
    let begun = json!({ "materialId": file, "size": 9_000_000, "durationMs": 60_000 });
    assert_eq!(told[0]["args"], begun);

    let got = stream(&board, file, 7).await;
    let two = &mkv[7..2 * FILM_PIECE];
    assert_eq!((got.status, got.body == two), (200, true));
    assert_eq!(got.header("X-TP-Ms"), "40000");
    let answer = stream(&server.enroll().await, file, 0).await;
    assert_eq!(answer.refusal(), refused(404, "not_found"));

    // The board waits for the end, which tells what the film is.
    let (rest, last) = tokio::join!(stream(&board, file, 2 * FILM_PIECE), async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        send(2, "&ms=60000&last=1").await
    });
    let third = &mkv[2 * FILM_PIECE..];
    assert_eq!((rest.status, rest.body == third), (200, true));
    let whole = json!({
        "materialId": file, "size": mkv.len(), "sha256": tp_protocol::sha256_hex(&mkv),
    });
    assert_eq!((last.status, last.json()), (201, whole.clone()));
    let (cursor, told) = board.catch_up(cursor).await;
    assert_eq!(kinds(&told), ["system.filmed"]);
    assert_eq!(told[0]["args"], whole);
    let end = stream(&board, file, mkv.len()).await;
    assert_eq!(end.status, 204);
    assert_eq!(end.header("X-TP-Size"), mkv.len().to_string());

    // What the board has is not dropped any more.
    let put_to = async |more: &str| put(&server, &json!(format!("{url}?{more}")), b"").await;
    assert_eq!(put_to("room=1").await.status, 200);
    assert_eq!(put_to("drop=1").await.status, 204);

    // The answer to the last piece was lost; the board hears nothing twice.
    let again = send(2, "&ms=60000&last=1").await;
    assert_eq!((again.status, again.json()), (201, whole));
    assert_eq!(server.queue_end(&board), cursor);
    // The board's later questions did not speak of films.
    socket.say(&film()).await;
    assert_eq!(socket.hear().await, refusal);
}

/// The phone sends several files: only the first is to open.
#[tokio::test]
async fn a_board_that_keeps_files_hears_which_ones_stay_closed() {
    const KEEPS: &str = "film=1&keep=1";
    let server = Server::start().await;
    let (board, _, mut socket) = class(&server).await;
    let pdf = b"%PDF-1.7 second".to_vec();
    let mut wish = upload("pdf", &pdf);
    wish["open"] = false.into();
    let closed =
        |told: &[Value]| -> Vec<Value> { told.iter().map(|t| t["args"]["open"].clone()).collect() };

    // A board from before knows no such field and would refuse the file.
    ask_for_films(&server, &board).await;
    let before = server.queue_before(&board);
    socket.say(&wish).await;
    let ticket = socket.hear().await;
    assert_eq!(ticket.get("open"), None, "the phone hears that it opens");
    assert_eq!(put(&server, &ticket["url"], &pdf).await.status, 201);
    let (cursor, told) = board.catch_up_as(before, KEEPS).await;
    assert_eq!(kinds(&told), ["system.incoming"]);
    assert_eq!(closed(&told), [Value::Null]);

    socket.say(&wish).await;
    let same = socket.hear().await;
    assert_eq!(
        (&same["t"], &same["open"]),
        (&"upload-dedup".into(), &false.into())
    );
    // Gone back to such a release before it asked again: the file opens.
    let (_, told) = board.catch_up_as(cursor, "film=1").await;
    assert_eq!(kinds(&told), ["system.incoming"]);
    assert_eq!(told[0]["args"]["materialId"], same["materialId"]);
    assert_eq!(told[0]["args"].get("open"), None);
    let (cursor, told) = board.catch_up_as(cursor, KEEPS).await;
    assert_eq!(closed(&told), [false]);
    // Sent alone it opens, whatever was said of it before.
    socket.say(&upload("pdf", &pdf)).await;
    let same = socket.hear().await;
    assert_eq!(
        (&same["t"], same.get("open")),
        (&"upload-dedup".into(), None)
    );
    let (cursor, told) = board.catch_up_as(cursor, KEEPS).await;
    assert_eq!(closed(&told), [Value::Null]);

    let mp4 = video();
    let mut wish = upload("mp4", &mp4);
    wish["open"] = false.into();
    socket.say(&wish).await;
    let ticket = socket.hear().await;
    assert_eq!(ticket["open"], false);
    for n in 0..3 {
        piece(&server, &ticket["url"], &mp4, n).await;
    }
    let (cursor, told) = board.catch_up_as(cursor, KEEPS).await;
    assert_eq!(kinds(&told), ["system.stream", "system.incoming"]);
    assert_eq!(closed(&told), [false, false]);

    let mut wish = film();
    wish["open"] = false.into();
    socket.say(&wish).await;
    let ticket = socket.hear().await;
    assert_eq!(ticket["open"], false);
    let url = ticket["url"].as_str().unwrap();
    let last = json!(format!("{url}?piece=0&ms=1000&last=1"));
    let sent = put(&server, &last, &[0x1a, 0x45, 0xdf, 0xa3]).await;
    assert_eq!(sent.status, 201);
    assert_eq!(sent.json().get("open"), None, "the phone knows");
    let (_, told) = board.catch_up_as(cursor, KEEPS).await;
    assert_eq!(kinds(&told), ["system.film", "system.filmed"]);
    assert_eq!(closed(&told), [false, false]);
}

#[tokio::test]
async fn a_film_the_phone_gives_up_is_gone_for_the_board() {
    let server = Server::start().await;
    let (board, _, mut socket) = class(&server).await;
    ask_for_films(&server, &board).await;
    socket.say(&film()).await;
    let ticket = socket.hear().await;
    let (url, file) = (ticket["url"].as_str().unwrap(), &ticket["materialId"]);
    let mut piece = vec![0; FILM_PIECE];
    piece[..4].copy_from_slice(&[0x1a, 0x45, 0xdf, 0xa3]);
    let first = json!(format!("{url}?piece=0&ms=1000"));
    assert_eq!(put(&server, &first, &piece).await.status, 200);
    assert_eq!(stream(&board, file, 0).await.status, 200);

    // A board that begins again cannot have the film any more.
    let second = json!(format!("{url}?piece=1&ms=2000"));
    assert_eq!(put(&server, &second, &piece).await.status, 200);
    assert_eq!(stream(&board, file, FILM_PIECE).await.status, 200);
    let again = stream(&board, file, 0).await;
    assert_eq!(again.refusal(), refused(400, "bad_request"));
    assert_eq!(put(&server, &second, &piece).await.status, 410);

    socket.say(&film()).await;
    let ticket = socket.hear().await;
    let url = ticket["url"].as_str().unwrap();
    let first = json!(format!("{url}?piece=0&ms=1000"));
    assert_eq!(put(&server, &first, &piece).await.status, 200);
    let drop = json!(format!("{url}?drop=1"));
    assert_eq!(put(&server, &drop, b"").await.status, 204);
    let gone = stream(&board, &ticket["materialId"], 0).await;
    assert_eq!(gone.refusal(), refused(404, "not_found"));
    assert_eq!(put(&server, &first, &piece).await.status, 410);
}

#[tokio::test]
async fn pieces_that_are_not_the_announced_file_are_dropped() {
    let server = Server::start().await;
    let (board, _, mut socket) = class(&server).await;
    let mp4 = video();
    // Not a video at all.
    socket.say(&upload("mp4", &mp4)).await;
    let ticket = socket.hear().await;
    let other = vec![b'x'; mp4.len()];
    let answer = piece(&server, &ticket["url"], &other, 0).await;
    assert_eq!(answer.refusal(), refused(415, "unsupported_type"));
    let answer = piece(&server, &ticket["url"], &mp4, 0).await;
    assert_eq!(answer.refusal(), refused(410, "ticket_gone"));

    // Pieces of the wrong size or number, then one with another content.
    socket.say(&upload("mp4", &mp4)).await;
    let ticket = socket.hear().await;
    let url = ticket["url"].as_str().unwrap();
    for (n, size) in [("0", 5), ("3", PIECE), ("-1", PIECE), ("x", PIECE)] {
        let url = json!(format!("{url}?piece={n}"));
        let answer = put(&server, &url, &mp4[..size]).await;
        assert_eq!(answer.refusal(), refused(400, "bad_request"), "{n}");
    }
    for n in [0, 1] {
        assert_eq!(piece(&server, &ticket["url"], &mp4, n).await.status, 200);
    }
    let answer = piece(&server, &ticket["url"], &other, 2).await;
    assert_eq!(answer.refusal(), refused(422, "checksum"));
    let answer = stream(&board, &ticket["materialId"], 0).await;
    assert_eq!(answer.refusal(), refused(404, "not_found"));
}

#[tokio::test]
async fn a_phone_that_begins_again_gives_up_what_it_left() {
    let server = Server::start().await;
    let (board, _, mut socket) = class(&server).await;
    let mp4 = video();
    socket.say(&upload("mp4", &mp4)).await;
    let left = socket.hear().await;
    assert_eq!(piece(&server, &left["url"], &mp4, 0).await.status, 200);
    socket.say(&upload("mp4", &mp4)).await;
    let ticket = socket.hear().await;
    for (n, want) in [(0, 200), (1, 200), (2, 201)] {
        assert_eq!(piece(&server, &ticket["url"], &mp4, n).await.status, want);
    }
    let answer = piece(&server, &left["url"], &mp4, 1).await;
    assert_eq!(answer.refusal(), refused(410, "ticket_gone"));
    let answer = stream(&board, &left["materialId"], 0).await;
    assert_eq!(answer.refusal(), refused(404, "not_found"));
}

#[tokio::test]
async fn a_board_can_go_on_with_half_a_file() {
    let server = Server::start().await;
    let (board, _, mut socket) = class(&server).await;
    let text = "yarın sınav var ".repeat(100);
    socket.say(&upload("txt", text.as_bytes())).await;
    let ticket = socket.hear().await;
    put(&server, &ticket["url"], text.as_bytes()).await;
    let uri = format!(
        "/v1/board/material/{}?n=1",
        ticket["materialId"].as_str().unwrap()
    );
    let now = SystemTime::now();
    let (time, sig) = tp_signing::sign(&board.key, "GET", &uri, now, b"");
    let request = server
        .ask(Method::GET, &uri)
        .header("X-TP-Board", &board.id)
        .header("X-TP-Time", time)
        .header("X-TP-Sig", sig)
        .header(RANGE, "bytes=1000-");
    let rest = Answer::of(request).await;
    assert_eq!(rest.status, 206);
    assert_eq!(rest.body, text.as_bytes()[1000..]);
}

#[tokio::test]
async fn a_file_has_to_be_what_was_announced() {
    let server = Server::start().await;
    let (board, _, mut socket) = class(&server).await;
    let pdf = b"%PDF-1.7 a lesson";
    for (announced, sent, want) in [
        (
            pdf.as_slice(),
            b"%PDF-1.7 b lesson".as_slice(),
            refused(422, "checksum"),
        ),
        (pdf, b"%PDF-1.7", refused(400, "bad_request")),
        (
            b"MZ program",
            b"MZ program",
            refused(415, "unsupported_type"),
        ),
    ] {
        socket.say(&upload("pdf", announced)).await;
        let ticket = socket.hear().await;
        assert_eq!(put(&server, &ticket["url"], sent).await.refusal(), want);
    }
    for (name, value) in [
        ("ext", json!("exe")),
        ("size", json!(0)),
        ("size", json!(90 * 1024 * 1024 + 1)),
        ("sha256", json!("short")),
    ] {
        let mut wrong = upload("pdf", pdf);
        wrong[name] = value;
        socket.say(&wrong).await;
        let refusal = json!({ "t": "upload-error", "code": "bad_request" });
        assert_eq!(socket.hear().await, refusal, "{wrong}");
    }
    // Nothing of all this stays, and nothing reached the board.
    let spool = std::fs::read_dir(server.dir.path().join("spool")).unwrap();
    assert_eq!(spool.count(), 0);
    board.call(Method::POST, "lease/end", "").await;
    socket.say(&upload("pdf", pdf)).await;
    let refusal = json!({ "t": "upload-error", "code": "lease_invalid" });
    assert_eq!(socket.hear().await, refusal);
    let (_, told) = board.catch_up(server.queue_before(&board)).await;
    assert_eq!(kinds(&told), ["system.controller"]);
}

#[tokio::test]
async fn the_phone_in_control_sees_the_board() {
    let server = Server::start().await;
    let board = server.enroll().await;
    let picture = b"\xff\xd8\xff a picture".to_vec();
    let show = |path: &'static str, body: &[u8]| board.call(Method::POST, path, body.to_vec());
    let nobody = refused(409, "no_viewer");
    assert_eq!(show("frame?seq=1", &picture).await.refusal(), nobody);

    let phone = Phone::new();
    phone.pair(&server, &board, "Ayşe").await;
    let mut socket = phone.take_control(&server, "Ayşe").await;
    assert_eq!(show("frame?seq=258", &picture).await.status, 204);
    let got = socket.picture().await;
    assert_eq!(got[..8], [0, 0, 0, 0, 0, 0, 1, 2]);
    assert_eq!(got[8..], picture);
    for path in [
        "frame",
        "frame?seq=0",
        "frame?seq=01",
        "frame?seq=9007199254740992",
    ] {
        let answer = show(path, &picture).await;
        assert_eq!(answer.refusal(), refused(400, "bad_request"), "{path}");
    }
    let answer = show("frame?seq=3", b"GIF89a").await;
    assert_eq!(answer.refusal(), refused(415, "unsupported_type"));
    let big = [picture.clone(), vec![0; 200 << 10]].concat();
    assert_eq!(show("frame?seq=3", &big).await.status, 413);
    drop(socket);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(show("frame?seq=4", &picture).await.refusal(), nobody);
}

#[tokio::test]
async fn pictures_do_not_flood_the_server() {
    let server = Server::start().await;
    let board = server.enroll().await;
    for n in 0..70 {
        let answer = board.call(Method::POST, "frame?seq=0", "").await;
        if n < 60 {
            assert_eq!(answer.status, 400);
        } else if answer.status == 429 {
            assert_eq!(answer.refusal().1, "rate_limited");
            assert!(["1", "2"].contains(&answer.header("Retry-After")));
            return;
        }
    }
    panic!("no limit");
}

#[tokio::test]
async fn the_phone_hears_when_the_board_goes_and_comes() {
    let server = Server::start().await;
    let (board, _, mut socket) = class(&server).await;
    server.sql("UPDATE boards SET last_seen_at = last_seen_at - 70");
    for online in [false, true] {
        // The server looks every ten seconds.
        tokio::time::sleep(Duration::from_secs(8)).await;
        let told = json!({ "t": "board", "online": online });
        assert_eq!(socket.hear().await, told);
        board.call(Method::POST, "lease/end", "").await;
    }
}
