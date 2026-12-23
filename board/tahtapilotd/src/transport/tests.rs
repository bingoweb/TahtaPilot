use std::assert_matches;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signer as _, SigningKey};

use super::*;
use crate::config::parse_server_urls;
use crate::net::testserver::{Reply, Request, start};

const HEALTH: &str = r#"{"ok":true,"product":"tahtapilot"}"#;

fn server_key() -> SigningKey {
    SigningKey::from_bytes(&[9; 32])
}

fn board_key() -> SigningKey {
    SigningKey::from_bytes(&[4; 32])
}

/// What the scripted server answers next: status, body, and whether to sign.
type Step = (u16, String, bool);

struct Script {
    steps: Mutex<VecDeque<Step>>,
}

/// A server that checks each board signature and answers from the script.
async fn scripted(steps: Vec<Step>) -> (String, Arc<Mutex<Vec<Request>>>) {
    let script = Arc::new(Script {
        steps: Mutex::new(steps.into()),
    });
    let board = board_key().verifying_key();
    let id = tp_protocol::sha256_hex(board.as_bytes());
    start(Arc::new(move |r: &Request| {
        if r.uri == "/healthz" {
            return Reply::json(200, HEALTH);
        }
        assert_eq!(r.header(HEADER_BOARD), Some(id.as_str()));
        let (time, sig) = (
            r.header(HEADER_TIME).unwrap(),
            r.header(HEADER_SIG).unwrap(),
        );
        // The clock test signs ten minutes ahead on purpose: check the key only.
        tp_signing::verify_signature(&board, &r.method, &r.uri, time, sig, &r.body)
            .expect("board request signature");
        let (status, body, sign) = script
            .steps
            .lock()
            .unwrap()
            .pop_front()
            .expect("scripted reply");
        let mut reply = Reply::json(status, &body);
        if sign {
            let canon = tp_protocol::response_canonical(
                &r.method,
                &r.uri,
                &id,
                time,
                sig,
                status,
                body.as_bytes(),
            );
            let s = URL_SAFE_NO_PAD.encode(server_key().sign(&canon).to_bytes());
            reply.headers.push((HEADER_SERVER_SIG.into(), s));
        }
        reply
    }))
    .await
}

fn poller(origin: &str, dir: &std::path::Path) -> LongPoll {
    let endpoints = Arc::new(Endpoints::new(parse_server_urls(origin).unwrap()));
    let key = board_key();
    let id = tp_protocol::sha256_hex(key.verifying_key().as_bytes());
    LongPoll::new(
        endpoints,
        key,
        id,
        server_key().verifying_key(),
        dir.to_owned(),
    )
}

/// A poller whose server answers the health check and then reads requests
/// without a word, as a line that died under an open connection does. The
/// receiver hears of each such request.
async fn dead_line(dir: &std::path::Path) -> (Arc<LongPoll>, tokio::sync::mpsc::Receiver<()>) {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let (asked, requests) = tokio::sync::mpsc::channel(8);
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let _ = socket.read(&mut [0; 4096]).await;
        let reply = format!(
            "HTTP/1.1 200 X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{HEALTH}",
            HEALTH.len()
        );
        socket.write_all(reply.as_bytes()).await.unwrap();
        drop(socket);
        let mut held = Vec::new();
        while let Ok((mut socket, _)) = listener.accept().await {
            let _ = socket.read(&mut [0; 4096]).await;
            let _ = asked.send(()).await;
            held.push(socket);
        }
    });
    let poll = Arc::new(poller(&origin, dir));
    poll.endpoint().await.unwrap();
    (poll, requests)
}

/// How long `work` goes on once its request has reached the silent server.
async fn silence<F>(mut requests: tokio::sync::mpsc::Receiver<()>, work: F) -> (Duration, F::Output)
where
    F: Future + Send + 'static,
    F::Output: Send,
{
    let work = tokio::spawn(work);
    requests.recv().await.unwrap();
    tokio::time::pause();
    let begun = tokio::time::Instant::now();
    let answer = work.await.unwrap();
    (begun.elapsed(), answer)
}

#[tokio::test]
async fn a_dead_line_holds_a_call_for_seconds_not_for_a_poll() {
    let dir = tempfile::tempdir().unwrap();
    let (poll, requests) = dead_line(dir.path()).await;
    let (took, answer) = silence(requests, async move {
        poll.call("POST", "/v1/board/report", None).await
    })
    .await;
    assert_matches!(answer, Err(TransportError::Network(_)));
    assert!(took <= CALL_TIMEOUT + Duration::from_secs(1), "{took:?}");
    assert_eq!(call_timeout(0), CALL_TIMEOUT);
    assert_eq!(
        call_timeout(10 * SLOW_LINE),
        CALL_TIMEOUT + Duration::from_secs(10),
        "a picture on a slow line"
    );
}

/// The board asks the server to hold a poll for 25 s: a line silent well past
/// that is dead, and what waits for the board must not wait behind it.
#[tokio::test]
async fn a_poll_gives_up_on_a_dead_line_within_a_minute() {
    let dir = tempfile::tempdir().unwrap();
    let (poll, requests) = dead_line(dir.path()).await;
    let (took, answer) = silence(requests, async move { poll.receive().await.map(|_| ()) }).await;
    assert_matches!(answer, Err(TransportError::Network(_)));
    let margin = Duration::from_secs(35)..Duration::from_secs(60);
    assert!(margin.contains(&took), "{took:?}");
}

/// The server answers events only after a slow phone has taken them.
#[tokio::test]
async fn events_wait_for_a_slow_phone() {
    let dir = tempfile::tempdir().unwrap();
    let (poll, requests) = dead_line(dir.path()).await;
    let event: serde_json::Value = serde_json::from_str(ENV).unwrap();
    let (took, answer) = silence(requests, async move { poll.send(&[event]).await }).await;
    assert_matches!(answer, Err(TransportError::Network(_)));
    assert!(took > Duration::from_secs(30), "{took:?}");
    assert!(took <= EVENTS_TIMEOUT + Duration::from_secs(1), "{took:?}");
}

const ENV: &str = r#"{"v":1,"kind":"intent","id":"01JF5V2031Q8K2N4P6R8T0V2X","baseRev":0,"type":"desktop.show","args":{}}"#;

#[tokio::test]
async fn polls_signed_with_the_model_flag_and_keeps_the_cursor() {
    let dir = tempfile::tempdir().unwrap();
    let now = unix_ms(SystemTime::now()) + 5_000;
    let (origin, seen) = scripted(vec![
        (200, format!(r#"{{"cursor":3,"envelopes":[{ENV},{{"v":9}}],"serverTime":{now},"update":7,"selftest":11,"lab":[{{"op":"x"}}]}}"#), true),
        (200, r#"{"cursor":3,"envelopes":[]}"#.into(), true),
    ])
    .await;
    let poll = poller(&origin, dir.path());
    let got = poll.receive().await.unwrap();
    assert_eq!(got.envelopes.len(), 1, "the invalid envelope is skipped");
    assert_eq!(got.envelopes[0].intent_type, "desktop.show");
    assert_eq!((got.update, got.selftest, got.lab.len()), (7, 11, 1));
    let offset = got.clock_moved.expect("first server time sets the clock");
    assert!((4_000..6_000).contains(&offset), "{offset}");
    assert_eq!(poll.last_poll().unwrap().0, "main");
    assert!(
        !dir.path().join(CURSOR_FILE).exists(),
        "saved only before the next poll"
    );
    let quiet = poll.receive().await.unwrap();
    assert!(quiet.envelopes.is_empty() && quiet.clock_moved.is_none());
    assert_eq!(
        std::fs::read_to_string(dir.path().join(CURSOR_FILE)).unwrap(),
        "{\"cursor\":3}\n"
    );
    let seen = seen.lock().unwrap();
    let polls: Vec<_> = seen.iter().filter(|r| r.uri != "/healthz").collect();
    assert!(
        polls[0]
            .uri
            .starts_with("/v1/board/poll?cursor=0&clock=1&lab=1&film=1&model=2&wait=25&n="),
        "{}",
        polls[0].uri
    );
    assert!(polls[1].uri.starts_with("/v1/board/poll?cursor=3&"));
    assert_ne!(polls[0].uri, polls[1].uri);
}

#[tokio::test]
async fn refuses_unsigned_and_rule_breaking_answers() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(CURSOR_FILE), "{\"cursor\":5}").unwrap();
    let (origin, _) = scripted(vec![
        (200, r#"{"cursor":6,"envelopes":[]}"#.into(), false),
        (200, r#"{"cursor":4,"envelopes":[]}"#.into(), true),
        (200, format!(r#"{{"cursor":5,"envelopes":[{ENV}]}}"#), true),
        (200, r#"{"cursor":6,"envelopes":[],"extra":1}"#.into(), true),
        (500, "{}".into(), true),
    ])
    .await;
    let poll = poller(&origin, dir.path());
    assert!(matches!(
        poll.receive().await,
        Err(TransportError::Signature)
    ));
    for _ in 0..3 {
        assert!(matches!(
            poll.receive().await,
            Err(TransportError::BadResponse(_))
        ));
    }
    assert!(matches!(
        poll.receive().await,
        Err(TransportError::Status(500))
    ));
}

#[tokio::test]
async fn a_signed_clock_skew_corrects_the_clock() {
    let dir = tempfile::tempdir().unwrap();
    let ahead = unix_ms(SystemTime::now()) + 600_000;
    let (origin, _) = scripted(vec![
        (
            401,
            format!(r#"{{"error":"clock_skew","serverTime":{ahead}}}"#),
            true,
        ),
        (
            401,
            format!(r#"{{"error":"clock_skew","serverTime":{ahead}}}"#),
            false,
        ),
    ])
    .await;
    let poll = poller(&origin, dir.path());
    let Err(TransportError::ClockAdjusted(Some(moved))) = poll.receive().await else {
        panic!("the correction is reported");
    };
    let offset = poll.clock_offset().unwrap();
    assert_eq!(moved, offset);
    assert!((590_000..610_000).contains(&offset), "{offset}");
    assert!(matches!(
        poll.receive().await,
        Err(TransportError::Status(401))
    ));
}

#[tokio::test]
async fn a_repeated_correction_is_not_reported_again() {
    let dir = tempfile::tempdir().unwrap();
    let ahead = unix_ms(SystemTime::now()) + 600_000;
    let skew = format!(r#"{{"error":"clock_skew","serverTime":{ahead}}}"#);
    let long = format!(
        r#"{{"error":"clock_skew","serverTime":{ahead},"pad":"{}"}}"#,
        "x".repeat(1100)
    );
    let (origin, _) = scripted(vec![
        (401, skew.clone(), true),
        (401, skew, true),
        (401, long, true),
    ])
    .await;
    let poll = poller(&origin, dir.path());
    assert!(matches!(
        poll.receive().await,
        Err(TransportError::ClockAdjusted(Some(_)))
    ));
    assert!(matches!(
        poll.receive().await,
        Err(TransportError::ClockAdjusted(None))
    ));
    assert!(
        matches!(poll.receive().await, Err(TransportError::BadResponse(_))),
        "a skew body over 1023 bytes is not read"
    );
}

#[tokio::test]
async fn bodies_over_their_limits_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let pad = "x".repeat(MAX_POLL_BODY);
    let (origin, _) = scripted(vec![
        (
            200,
            format!(r#"{{"cursor":0,"envelopes":[],"pad":"{pad}"}}"#),
            true,
        ),
        (200, "x".into(), true),
    ])
    .await;
    let poll = poller(&origin, dir.path());
    assert!(matches!(
        poll.receive().await,
        Err(TransportError::BadResponse("response body"))
    ));
    let ack = serde_json::json!({"v":1,"kind":"ack","id":"x","ok":true});
    assert!(
        matches!(
            poll.send(&[ack]).await,
            Err(TransportError::BadResponse("response body"))
        ),
        "an events answer has no body"
    );
}

#[tokio::test]
async fn a_success_clears_the_failure_count() {
    let dir = tempfile::tempdir().unwrap();
    let ok = (200, r#"{"cursor":0,"envelopes":[]}"#.to_owned(), true);
    let fail = (500, "{}".to_owned(), true);
    let (main, _) = scripted(vec![
        fail.clone(),
        fail.clone(),
        ok.clone(),
        fail.clone(),
        fail,
        ok,
    ])
    .await;
    let (other, other_seen) = scripted(vec![]).await;
    let poll = poller(&format!("{main},{other}"), dir.path());
    for want_ok in [false, false, true, false, false, true] {
        assert_eq!(poll.receive().await.is_ok(), want_ok);
    }
    assert_eq!(poll.last_poll().unwrap().0, "main");
    assert!(
        other_seen
            .lock()
            .unwrap()
            .iter()
            .all(|r| r.uri == "/healthz"),
        "never switched"
    );
}

#[tokio::test]
async fn cursor_ahead_resets_to_zero() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(CURSOR_FILE), "{\"cursor\":90}").unwrap();
    let (origin, seen) = scripted(vec![
        (409, r#"{"error":"cursor_ahead","cursor":2}"#.into(), true),
        (200, r#"{"cursor":2,"envelopes":[]}"#.into(), true),
    ])
    .await;
    let poll = poller(&origin, dir.path());
    assert!(poll.receive().await.unwrap().envelopes.is_empty());
    assert_eq!(
        std::fs::read_to_string(dir.path().join(CURSOR_FILE)).unwrap(),
        "{\"cursor\":0}\n"
    );
    assert!(cursor_ahead(br#"{"error":"cursor_ahead","cursor":0}"#));
    for other in [
        r#"{"error":"conflict","cursor":2}"#,
        r#"{"error":"cursor_ahead"}"#,
        r#"{"error":"cursor_ahead","cursor":2,"x":1}"#,
        r#"{"error":"cursor_ahead","cursor":-1}"#,
    ] {
        assert!(!cursor_ahead(other.as_bytes()), "{other}");
    }
    poll.receive().await.unwrap();
    let uris: Vec<_> = seen.lock().unwrap().iter().map(|r| r.uri.clone()).collect();
    assert!(
        uris.iter()
            .any(|u| u.starts_with("/v1/board/poll?cursor=0&"))
    );
}

#[tokio::test]
async fn a_broken_cursor_file_starts_over() {
    for bad in [
        "",
        "{\"cursor\":-1}",
        "{\"cursor\":1,\"x\":2}",
        "{\"cursor\":9007199254740992}",
        "{\"cursor\":1.5}",
    ] {
        assert_eq!(parse_cursor(bad.as_bytes()), None, "{bad}");
    }
    assert_eq!(
        parse_cursor(b"{\"cursor\":9007199254740991}\n"),
        Some(MAX_CURSOR)
    );
}

#[tokio::test]
async fn sends_events_and_checks_the_empty_signed_answer() {
    let dir = tempfile::tempdir().unwrap();
    let (origin, seen) = scripted(vec![
        (204, String::new(), true),
        (204, String::new(), false),
        (200, String::new(), true),
    ])
    .await;
    let poll = poller(&origin, dir.path());
    let ack = serde_json::json!({"v":1,"kind":"ack","id":"x","ok":true});
    poll.send(std::slice::from_ref(&ack)).await.unwrap();
    assert!(matches!(
        poll.send(std::slice::from_ref(&ack)).await,
        Err(TransportError::Signature)
    ));
    assert!(matches!(
        poll.send(std::slice::from_ref(&ack)).await,
        Err(TransportError::Status(200))
    ));
    let sent = seen
        .lock()
        .unwrap()
        .iter()
        .find(|r| r.method == "POST")
        .unwrap()
        .clone();
    assert!(sent.uri.starts_with("/v1/board/events?n="));
    assert_eq!(
        sent.body,
        br#"{"envelopes":[{"id":"x","kind":"ack","ok":true,"v":1}]}"#
    );
    assert!(matches!(
        poll.send(&[]).await,
        Err(TransportError::TooManyEvents)
    ));
    let many = vec![ack; MAX_EVENT_ENVELOPES + 1];
    assert!(matches!(
        poll.send(&many).await,
        Err(TransportError::TooManyEvents)
    ));
}

#[tokio::test]
async fn three_failures_move_to_the_next_endpoint() {
    let dir = tempfile::tempdir().unwrap();
    let (bad, _) = scripted(vec![(500, "{}".into(), true); 3]).await;
    let (good, _) = scripted(vec![(200, r#"{"cursor":0,"envelopes":[]}"#.into(), true)]).await;
    let poll = poller(&format!("{bad},{good}"), dir.path());
    for _ in 0..3 {
        assert!(matches!(
            poll.receive().await,
            Err(TransportError::Status(500))
        ));
    }
    poll.receive().await.unwrap();
    assert_eq!(poll.last_poll().unwrap().0, "fallback");
}

#[test]
fn retry_delays_grow_to_thirty_seconds() {
    assert_eq!(retry_delay(u32::MAX, 0.5), Duration::from_secs(30));
    assert_eq!(retry_delay(0, 0.5), Duration::from_secs(1));
    assert_eq!(retry_delay(3, 0.5), Duration::from_secs(8));
    assert_eq!(retry_delay(20, 0.5), Duration::from_secs(30));
    assert_eq!(retry_delay(0, 0.0), Duration::from_millis(800));
    assert_eq!(retry_delay(20, 1.0), Duration::from_secs(36));
}
