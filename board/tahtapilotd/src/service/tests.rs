use std::assert_matches;
use std::sync::Mutex;

use ed25519_dalek::SigningKey;

use super::*;
use tp_protocol::agent::LabKind;
use tp_protocol::v2::Controller;

use crate::config::parse_server_urls;
use crate::endpoints::Endpoints;
use crate::net::testserver::{Reply as HttpReply, Request, signing, start};

const MATERIAL: &str = "TWF0ZXJpYWxNYXRlcmlhbA";
/// Envelope ids are 16 to 64 characters; tests name them by a short prefix.
const SUFFIX: &str = "_000000000000000";

fn i(short: &str) -> String {
    format!("{short}{SUFFIX}")
}

fn carrier(origin: &str, dir: &std::path::Path) -> Arc<LongPoll> {
    let key = SigningKey::from_bytes(&[4; 32]);
    let id = tp_protocol::sha256_hex(key.verifying_key().as_bytes());
    Arc::new(LongPoll::new(
        Arc::new(Endpoints::new(parse_server_urls(origin).unwrap())),
        key,
        id,
        SigningKey::from_bytes(&[9; 32]).verifying_key(),
        dir.to_owned(),
    ))
}

struct Rig {
    service: Service,
    events: mpsc::Receiver<Value>,
    inputs: mpsc::Receiver<Input>,
    lab: mpsc::Receiver<LabReply>,
    dir: tempfile::TempDir,
}

fn rig() -> Rig {
    rig_with(None)
}

fn rig_with(saved: Option<Controller>) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let (events_tx, events) = mpsc::channel(64);
    let (inputs_tx, inputs) = mpsc::channel(64);
    let (lab, lab_rx) = mpsc::channel(16);
    let service = Service::new(
        carrier("http://127.0.0.1:9", dir.path()),
        Vault::new(dir.path()),
        "Sınıf 3-A".into(),
        events_tx,
        inputs_tx,
        Watchers {
            agent: watch::channel(None).0,
            controller: watch::channel(saved).0,
            lab,
        },
    );
    Rig {
        service,
        events,
        inputs,
        lab: lab_rx,
        dir,
    }
}

fn intent(id: &str, kind: &str, args: &str) -> Envelope {
    let id = i(id);
    let raw = format!(
        r#"{{"v":1,"kind":"intent","id":"{id}","baseRev":0,"type":"{kind}","args":{args}}}"#
    );
    tp_protocol::decode(raw.as_bytes()).unwrap()
}

fn drain(rx: &mut mpsc::Receiver<Value>) -> Vec<Value> {
    let mut out = Vec::new();
    while let Ok(v) = rx.try_recv() {
        out.push(v);
    }
    out
}

fn acks(events: &[Value]) -> Vec<(String, bool, String)> {
    events
        .iter()
        .filter(|v| v["kind"] == "ack")
        .map(|v| {
            (
                v["id"]
                    .as_str()
                    .unwrap()
                    .trim_end_matches(SUFFIX)
                    .to_owned(),
                v["ok"].as_bool().unwrap(),
                v["code"].as_str().unwrap_or("").to_owned(),
            )
        })
        .collect()
}

async fn connect(r: &mut Rig) -> mpsc::Receiver<ToAgent> {
    let (out, rx) = mpsc::channel(16);
    r.service
        .agent_event(AgentEvent::Connected {
            conn: 1,
            version: "t".into(),
            out,
        })
        .await;
    rx
}

#[tokio::test]
async fn intents_go_to_the_agent_and_are_acked_after_the_state() {
    let mut r = rig();
    r.service.publish().await;
    let first = drain(&mut r.events);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0]["kind"], "state");

    r.service.envelope(intent("a", "desktop.show", "{}")).await;
    assert_eq!(
        acks(&drain(&mut r.events)),
        [("a".into(), false, "shell_offline".into())]
    );

    let mut agent = connect(&mut r).await;
    let Some(ToAgent::Welcome {
        version,
        board_name,
        enrolled,
    }) = agent.recv().await
    else {
        panic!("welcome first");
    };
    assert_eq!((board_name.as_str(), enrolled), ("Sınıf 3-A", true));
    assert_eq!(version, crate::status::VERSION);

    r.service.envelope(intent("b", "desktop.show", "{}")).await;
    let Some(ToAgent::Do {
        id,
        intent_type,
        path,
        ..
    }) = agent.recv().await
    else {
        panic!("no do");
    };
    assert_eq!(
        (id.trim_end_matches(SUFFIX), intent_type.as_str(), path),
        ("b", "desktop.show", None)
    );
    let facts = serde_json::json!({"focus": null, "audio": {"volume": 40, "muted": false}});
    r.service.agent_message(FromAgent::Facts { facts }).await;
    r.service.done(&i("b"), true, None, None).await;
    let out = drain(&mut r.events);
    assert_eq!(out[0]["kind"], "state", "the state goes before its ack");
    assert_eq!(out[0]["snapshot"]["audio"]["volume"], 40);
    assert_eq!(out[1]["rev"], out[0]["rev"]);
    assert_eq!(acks(&out), [("b".into(), true, String::new())]);

    r.service.envelope(intent("b", "desktop.show", "{}")).await;
    assert_eq!(
        acks(&drain(&mut r.events)),
        [("b".into(), true, String::new())],
        "a repeat gets the same ack"
    );
    assert!(agent.try_recv().is_err(), "and is not applied twice");
}

#[tokio::test]
async fn refusals_and_system_intents() {
    let mut r = rig();
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    r.service.envelope(intent("x", "audio.set", "{}")).await;
    r.service
        .envelope(intent("y", "content.page", r#"{"page":1}"#))
        .await;
    r.service
        .envelope(intent(
            "z",
            "file.open",
            &format!(r#"{{"materialId":"{MATERIAL}"}}"#),
        ))
        .await;
    assert_eq!(
        acks(&drain(&mut r.events)),
        [
            ("x".into(), false, "bad_args".into()),
            ("y".into(), false, "unknown_type".into()),
            ("z".into(), false, "invalid_state".into()),
        ]
    );
    r.service
        .envelope(intent(
            "s",
            "system.controller",
            r#"{"name":"Ayşe","since":"2026-12-16T09:00:00Z"}"#,
        ))
        .await;
    r.service
        .envelope(intent("t", "system.incoming", r#"{"materialId":"bad"}"#))
        .await;
    r.service.publish().await;
    let out = drain(&mut r.events);
    assert!(acks(&out).is_empty(), "system intents get no ack");
    assert_eq!(
        out.last().unwrap()["snapshot"]["controller"]["name"],
        "Ayşe"
    );
    let Some(ToAgent::Do { intent_type, .. }) = agent.recv().await else {
        panic!("the controller notice reaches the agent");
    };
    assert_eq!(intent_type, "system.controller");

    let sync = tp_protocol::decode(br#"{"v":1,"kind":"sync"}"#).unwrap();
    r.service.envelope(sync).await;
    let snap = drain(&mut r.events);
    assert_eq!((snap.len(), snap[0]["kind"].as_str()), (1, Some("state")));
}

#[tokio::test]
async fn the_digits_wait_for_an_agent_until_the_pairing_ends() {
    let mut r = rig();
    let pairing = "Qm9hcmRQYWlyaW5nMDAwMQ";
    let open = format!(r#"{{"pairingId":"{pairing}","deviceName":"Ayşe","code":"0427"}}"#);
    r.service
        .envelope(intent("p", "system.approval", &open))
        .await;
    let mut agent = connect(&mut r).await;
    assert_matches!(agent.recv().await, Some(ToAgent::Welcome { .. }));
    let Some(ToAgent::Do { args, .. }) = agent.recv().await else {
        panic!("the digits reach an agent that came later");
    };
    assert_eq!(args["code"], "0427");

    let close = format!(r#"{{"pairingId":"{pairing}","outcome":"approved"}}"#);
    r.service
        .envelope(intent("q", "system.approval", &close))
        .await;
    assert_matches!(agent.recv().await, Some(ToAgent::Do { .. }));
    let mut again = connect(&mut r).await;
    assert_matches!(again.recv().await, Some(ToAgent::Welcome { .. }));
    assert!(again.try_recv().is_err(), "a closed pairing is not shown");
}

#[tokio::test]
async fn rejected_digits_do_not_come_back() {
    let mut r = rig();
    let pairing = "Qm9hcmRQYWlyaW5nMDAwMQ";
    let open = format!(r#"{{"pairingId":"{pairing}","deviceName":"Ayşe","code":"0427"}}"#);
    r.service
        .envelope(intent("p", "system.approval", &open))
        .await;
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    agent.recv().await;
    r.service
        .agent_message(FromAgent::PairReject {
            pairing_id: pairing.into(),
        })
        .await;
    let mut again = connect(&mut r).await;
    assert_matches!(again.recv().await, Some(ToAgent::Welcome { .. }));
    assert!(again.try_recv().is_err());
}

#[tokio::test]
async fn shown_digits_are_told_to_the_server() {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let mut r = rig();
    r.service.carrier = carrier(&origin, r.dir.path());
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    r.service
        .agent_message(FromAgent::PairShown {
            pairing_id: "Qm9hcmRQYWlyaW5nMDAwMQ".into(),
        })
        .await;
    // The carrier asks /healthz first; the call comes after.
    loop {
        let accepted = tokio::time::timeout(Duration::from_secs(10), listener.accept());
        let (mut line, _) = accepted.await.expect("no call came").unwrap();
        let mut got = Vec::new();
        let posted = loop {
            let mut part = [0; 1024];
            let n = line.read(&mut part).await.unwrap();
            got.extend_from_slice(&part[..n]);
            let text = String::from_utf8_lossy(&got);
            if n == 0 || text.starts_with("GET ") && text.contains("\r\n\r\n") {
                break false;
            }
            if text.contains("Qm9hcmRQYWlyaW5nMDAwMQ") {
                break true;
            }
        };
        let health = r#"{"ok":true,"product":"tahtapilot","version":"1"}"#;
        let answer = if posted {
            "HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n".to_owned()
        } else {
            let n = health.len();
            format!("HTTP/1.1 200 OK\r\nContent-Length: {n}\r\nConnection: close\r\n\r\n{health}")
        };
        line.write_all(answer.as_bytes()).await.unwrap();
        if posted {
            assert!(got.starts_with(b"POST /v1/board/pairing/shown?"));
            break;
        }
    }
}

#[tokio::test]
async fn late_or_lost_agents_fail_their_work() {
    let mut r = rig();
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    r.service
        .agent_message(FromAgent::Facts {
            facts: serde_json::json!({"audio": {"volume": 10, "muted": true}}),
        })
        .await;
    r.service
        .envelope(intent("slow", "screen.lock", "{}"))
        .await;
    r.service
        .envelope(intent("gone", "desktop.show", "{}"))
        .await;
    r.service.pending.get_mut(&i("slow")).unwrap().deadline = Instant::now();
    r.service.expire().await;
    r.service.agent_event(AgentEvent::Closed { conn: 2 }).await;
    assert!(
        r.service.agent.is_some(),
        "another connection's close is ignored"
    );
    r.service.agent_event(AgentEvent::Closed { conn: 1 }).await;
    assert_eq!(
        acks(&drain(&mut r.events)),
        [
            ("slow".into(), false, "internal".into()),
            ("gone".into(), false, "shell_offline".into()),
        ]
    );
    assert_eq!(
        r.service.owner.state().audio,
        None,
        "the agent's facts leave with it"
    );
    r.service.done(&i("gone"), true, None, None).await;
    assert!(
        drain(&mut r.events).is_empty(),
        "a late done changes nothing"
    );
}

#[tokio::test]
async fn a_stored_material_opens_and_fills_open() {
    let mut r = rig();
    let path = r.service.vault.path(MATERIAL, "pdf");
    r.service.vault.prepare().unwrap();
    std::fs::write(&path, b"%PDF").unwrap();
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    r.service
        .envelope(intent(
            "o",
            "file.open",
            &format!(r#"{{"materialId":"{MATERIAL}"}}"#),
        ))
        .await;
    let Some(ToAgent::Do { path: sent, .. }) = agent.recv().await else {
        panic!("no do");
    };
    assert_eq!(sent.as_deref(), Some(path.to_string_lossy().as_ref()));
    r.service
        .done(&i("o"), true, None, Some(ProgramKind::Pdf))
        .await;
    let out = drain(&mut r.events);
    assert_eq!(out[0]["snapshot"]["open"]["kind"], "pdf");
    assert_eq!(acks(&out), [("o".into(), true, String::new())]);
}

#[test]
fn batches_keep_acks_and_only_the_newest_state() {
    let state = |rev: u64| serde_json::json!({"v":1,"kind":"state","rev":rev,"snapshot":{}});
    let ack = |id: &str| serde_json::json!({"v":1,"kind":"ack","id":id,"ok":true,"rev":1});
    let mut q: VecDeque<Value> = [state(1), ack("a"), state(2), ack("b"), state(3)].into();
    compact(&mut q);
    let kinds: Vec<_> = q
        .iter()
        .map(|v| v["id"].as_str().map_or(v["rev"].to_string(), str::to_owned))
        .collect();
    assert_eq!(
        kinds,
        ["3", "a", "b"],
        "the newest state takes the first one's place"
    );
    let mut many: VecDeque<Value> = (0..40).map(|i| ack(&i.to_string())).collect();
    assert_eq!(take_batch(&mut many).len(), MAX_EVENT_ENVELOPES);
    assert_eq!(many.len(), 8);
    let big = serde_json::json!({"v":1,"kind":"ack","id":"x".repeat(MAX_EVENTS_BODY)});
    let mut q: VecDeque<Value> = [big, ack("ok")].into();
    let batch = take_batch(&mut q);
    assert_eq!(batch.len(), 1, "an oversized envelope is dropped");
    assert_eq!(batch[0]["id"], "ok");
}

#[test]
fn an_invite_is_refused_unless_every_part_fits() {
    let id = "A".repeat(22);
    let good = format!(r#"{{"invite":"{id}","url":"https://t.example/e/{id}","expiresAt":5}}"#);
    assert_eq!(
        parse_invite(good.as_bytes()),
        Some((format!("https://t.example/e/{id}"), 5))
    );
    for bad in [
        good.replace("https", "http"),
        good.replace("\"expiresAt\":5", "\"expiresAt\":0"),
        good.replace("/e/", "/x/"),
        good.replace('}', ",\"x\":1}"),
    ] {
        assert_eq!(parse_invite(bad.as_bytes()), None, "{bad}");
    }
}

/// A material server: whole file, or the rest after a `Range`.
async fn material_server(data: Vec<u8>, fail_first: bool) -> (String, Arc<Mutex<Vec<Request>>>) {
    let calls = Arc::new(Mutex::new(0u32));
    start(Arc::new(move |r: &Request| {
        if r.uri == "/healthz" {
            return HttpReply::json(200, r#"{"ok":true,"product":"tahtapilot"}"#);
        }
        let mut n = calls.lock().unwrap();
        *n += 1;
        if fail_first && *n == 1 {
            return HttpReply::json(503, "{}");
        }
        match r.header("Range").and_then(|v| v.strip_prefix("bytes=")) {
            Some(range) => {
                let from: usize = range.trim_end_matches('-').parse().unwrap();
                HttpReply {
                    status: 206,
                    headers: vec![(
                        "Content-Range".into(),
                        format!("bytes {from}-{}/{}", data.len() - 1, data.len()),
                    )],
                    body: data[from..].to_vec(),
                }
            }
            None => HttpReply {
                status: 200,
                headers: vec![],
                body: data.clone(),
            },
        }
    }))
    .await
}

fn incoming_for(data: &[u8], ext: &str) -> Incoming {
    Incoming {
        material_id: MATERIAL.into(),
        ext: ext.into(),
        size: data.len() as u64,
        sha256: tp_protocol::hex_lower(&Sha256::digest(data)),
        open: true,
    }
}

#[tokio::test]
async fn downloads_resume_check_and_land_in_the_vault() {
    let dir = tempfile::tempdir().unwrap();
    let data: Vec<u8> = (0..50_000u32).map(|i| (i % 251) as u8).collect();
    let (origin, seen) = material_server(data.clone(), true).await;
    let carrier = carrier(&origin, dir.path());
    let vault = Arc::new(Vault::new(dir.path()));
    vault.prepare().unwrap();
    std::fs::write(vault.part(MATERIAL), &data[..1000]).unwrap();
    let path = download(&carrier, &vault, &incoming_for(&data, "pdf"))
        .await
        .unwrap();
    assert_eq!(path, vault.path(MATERIAL, "pdf"));
    assert_eq!(std::fs::read(&path).unwrap(), data);
    assert!(!vault.part(MATERIAL).exists());
    let ranges: Vec<_> = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r.uri.starts_with("/v1/board/material/"))
        .map(|r| r.header("Range").map(str::to_owned))
        .collect();
    assert_eq!(
        ranges,
        [Some("bytes=1000-".into()), Some("bytes=1000-".into())],
        "a 503, then the resume"
    );
    assert_eq!(
        download(&carrier, &vault, &incoming_for(&data, "pdf"))
            .await
            .unwrap(),
        path,
        "a stored file is not fetched again"
    );
}

#[tokio::test]
async fn a_wrong_file_fails_its_check() {
    let dir = tempfile::tempdir().unwrap();
    let data = b"not the promised bytes".to_vec();
    let (origin, _) = material_server(data.clone(), false).await;
    let carrier = carrier(&origin, dir.path());
    let vault = Arc::new(Vault::new(dir.path()));
    let mut wrong = incoming_for(&data, "docx");
    wrong.sha256 = "0".repeat(64);
    assert_eq!(
        download(&carrier, &vault, &wrong).await,
        Err(FailReason::Checksum)
    );
    assert!(!vault.part(MATERIAL).exists() && vault.find(MATERIAL).is_none());
    let mut longer = incoming_for(&data, "docx");
    longer.size += 1;
    assert_eq!(
        download(&carrier, &vault, &longer).await,
        Err(FailReason::Checksum),
        "a size mismatch"
    );
}

#[tokio::test]
async fn frames_follow_the_server_answer() {
    let mut r = rig();
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    r.service
        .envelope(intent("v", "screen.view", r#"{"live":true}"#))
        .await;
    agent.recv().await;
    r.service.done(&i("v"), true, None, None).await;
    let start = r.service.frame_seq;
    r.service.frame_busy = true;
    r.service.frame_sent(start + 1, Some(204));
    assert_eq!(
        r.service.owner.state().screen,
        Some(Screen {
            seq: start + 1,
            at: r.service.owner.state().screen.as_ref().unwrap().at,
            live: true
        })
    );
    // The agent's live window ends by itself; so does the flag the phone sees.
    r.service.live_until = Some(Instant::now());
    r.service.expire().await;
    assert!(
        !r.service.owner.state().screen.as_ref().unwrap().live,
        "live ends with the agent's window"
    );
    assert_eq!(r.service.live_until, None);
    r.service.set_live(true);
    r.service.frame_busy = true;
    r.service.frame_sent(start + 2, Some(409));
    assert!(
        !r.service.owner.state().screen.as_ref().unwrap().live,
        "no viewer: live stops"
    );
    assert_matches!(agent.recv().await, Some(ToAgent::LiveStop {}));
    assert!(!r.service.frame_busy);
    r.service.frame("not base64 at all");
    r.service.frame(&STANDARD.encode(b"PNG instead"));
    assert!(!r.service.frame_busy, "only JPEG frames are sent");
}

fn running(file: &Incoming) -> Download {
    Download {
        file: file.clone(),
        stream: false,
        announced: false,
        end: None,
        playable: false,
    }
}

/// The path and the arriving part of the agent's next `file.open`.
async fn opened(agent: &mut mpsc::Receiver<ToAgent>) -> (String, String, Option<Arriving>) {
    match agent.recv().await {
        Some(ToAgent::Do {
            id,
            path: Some(path),
            arriving,
            ..
        }) => (id, path, arriving),
        other => panic!("no open: {other:?}"),
    }
}

/// A rig whose video is on its way and can already be played.
async fn playing(r: &mut Rig, agent: &mut mpsc::Receiver<ToAgent>) -> (Incoming, String) {
    let file = incoming_for(b"data", "mp4");
    let stream = Download {
        stream: true,
        ..running(&file)
    };
    r.service.downloads.push(stream);
    r.service.newest = Some(file.material_id.clone());
    r.service.playable(file.material_id.clone()).await;
    let (job, path, arriving) = opened(agent).await;
    let whole = r.service.vault.path(MATERIAL, "mp4");
    assert_eq!(path, whole.to_string_lossy());
    let coming = r.service.vault.part(MATERIAL);
    let coming = coming.to_string_lossy().into_owned();
    assert_eq!(arriving, Some(Arriving { coming, size: 4 }));
    (file, job)
}

#[tokio::test]
async fn a_video_opens_once_and_before_it_is_whole() {
    let mut r = rig();
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    let (file, job) = playing(&mut r, &mut agent).await;
    let kind = Some(ProgramKind::Media);
    r.service.done(&job, true, None, kind).await;
    assert_eq!(
        r.service.owner.state().open.as_ref().unwrap().material_id,
        MATERIAL
    );

    // Closed on the board, the phone can open it again meanwhile.
    let open = format!(r#"{{"materialId":"{MATERIAL}"}}"#);
    r.service.envelope(intent("a", "file.open", &open)).await;
    let (again, _, arriving) = opened(&mut agent).await;
    assert!(arriving.is_some());
    r.service.done(&again, true, None, kind).await;

    // Neither its last byte nor the server's word opens it a second time.
    let path = r.service.vault.path(MATERIAL, "mp4");
    r.service.downloaded(MATERIAL.into(), Ok(path)).await;
    r.service.start_download(file.clone());
    assert!(r.service.downloads.is_empty());
    assert_matches!(agent.try_recv(), Err(mpsc::error::TryRecvError::Empty));
    // Sent once more, it opens as every file does.
    r.service.start_download(file);
    assert_eq!(r.service.downloads.len(), 1);
}

/// Another file that is sent while the first is still coming.
fn other_file() -> Incoming {
    Incoming {
        material_id: "T3RoZXJNYXRlcmlhbE1hdA".into(),
        ..incoming_for(b"other data", "png")
    }
}

#[tokio::test]
async fn a_newer_file_does_not_cut_off_a_playing_video() {
    let mut r = rig();
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    let (_, job) = playing(&mut r, &mut agent).await;
    let kind = Some(ProgramKind::Media);
    r.service.done(&job, true, None, kind).await;
    let other = other_file();
    r.service.start_download(other.clone());
    assert_eq!(r.service.downloads.len(), 2, "the video goes on coming");

    // The phone can still open the video; its end opens nothing by itself.
    let open = format!(r#"{{"materialId":"{MATERIAL}"}}"#);
    r.service.envelope(intent("a", "file.open", &open)).await;
    assert!(opened(&mut agent).await.2.is_some());
    let vault = r.service.vault.clone();
    let path = vault.path(MATERIAL, "mp4");
    r.service.downloaded(MATERIAL.into(), Ok(path)).await;
    assert_matches!(agent.try_recv(), Err(mpsc::error::TryRecvError::Empty));
    let expected = Some(IncomingState::Downloading {
        material_id: other.material_id.clone(),
    });
    assert_eq!(r.service.owner.state().incoming, expected);

    // The newer one opens as ever.
    let path = vault.path(&other.material_id, "png");
    let whole = Ok(path.clone());
    r.service.downloaded(other.material_id, whole).await;
    assert_eq!(opened(&mut agent).await.1, path.to_string_lossy());
}

/// The rest of a batch: it comes while the first file is on the screen.
#[tokio::test]
async fn a_file_that_is_only_kept_waits_for_the_phone() {
    let mut r = rig();
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    let first = other_file();
    r.service.start_download(first.clone());
    let coming = Some(IncomingState::Downloading {
        material_id: first.material_id.clone(),
    });
    let kept = Incoming {
        open: false,
        ..incoming_for(b"data", "pdf")
    };
    r.service.start_download(kept.clone());
    assert_eq!(r.service.owner.state().incoming, coming);
    let path = r.service.vault.path(MATERIAL, "pdf");
    r.service
        .downloaded(MATERIAL.into(), Ok(path.clone()))
        .await;
    assert_matches!(agent.try_recv(), Err(mpsc::error::TryRecvError::Empty));
    let picture = r.service.vault.path(&first.material_id, "png");
    r.service
        .downloaded(first.material_id.clone(), Ok(picture.clone()))
        .await;
    let (job, sent, _) = opened(&mut agent).await;
    assert_eq!(sent, picture.to_string_lossy());
    r.service
        .done(&job, true, None, Some(ProgramKind::Image))
        .await;

    // The file on the screen came once more with the batch.
    let again = Incoming {
        open: false,
        ..first.clone()
    };
    r.service.start_download(again);
    r.service
        .downloaded(first.material_id.clone(), Ok(picture))
        .await;
    // One that fails says nothing either.
    r.service.start_download(kept.clone());
    r.service
        .downloaded(MATERIAL.into(), Err(FailReason::Checksum))
        .await;
    assert_matches!(agent.try_recv(), Err(mpsc::error::TryRecvError::Empty));
    assert_eq!(r.service.owner.state().incoming, None);

    // Asked for on the phone while it is still on its way, it opens.
    let coming = Some(IncomingState::Downloading {
        material_id: MATERIAL.into(),
    });
    let open = format!(r#"{{"materialId":"{MATERIAL}"}}"#);
    for by_name in [false, true] {
        r.service.start_download(kept.clone());
        if by_name {
            r.service.envelope(intent("b", "file.open", &open)).await;
        } else {
            let again = Incoming {
                open: true,
                ..kept.clone()
            };
            r.service.start_download(again);
        }
        assert_eq!(r.service.owner.state().incoming, coming);
        r.service
            .downloaded(MATERIAL.into(), Ok(path.clone()))
            .await;
        let (job, sent, _) = opened(&mut agent).await;
        assert_eq!(sent, path.to_string_lossy());
        r.service
            .done(&job, true, None, Some(ProgramKind::Pdf))
            .await;
    }
}

#[tokio::test]
async fn a_file_on_its_way_is_not_promised_when_nobody_is_logged_in() {
    let mut r = rig();
    let kept = Incoming {
        open: false,
        ..incoming_for(b"data", "pdf")
    };
    r.service.start_download(kept);
    let open = format!(r#"{{"materialId":"{MATERIAL}"}}"#);
    r.service.envelope(intent("b", "file.open", &open)).await;
    assert_eq!(
        acks(&drain(&mut r.events)),
        [("b".into(), false, "shell_offline".into())]
    );
}

#[tokio::test]
async fn a_video_that_is_only_kept_does_not_play_while_it_comes() {
    let sha256 = "a".repeat(64);
    let stream = format!(
        r#"{{"materialId":"{MATERIAL}","ext":"mp4","size":4,"sha256":"{sha256}","durationMs":60000,"open":false}}"#
    );
    let film = format!(r#"{{"materialId":"{MATERIAL}","size":4,"durationMs":60000,"open":false}}"#);
    // The service began again after the first word of it.
    let filmed =
        format!(r#"{{"materialId":"{MATERIAL}","size":4,"sha256":"{sha256}","open":false}}"#);
    for (kind, args) in [
        ("system.stream", stream),
        ("system.film", film),
        ("system.filmed", filmed),
    ] {
        let mut r = rig();
        let mut agent = connect(&mut r).await;
        agent.recv().await;
        r.service.envelope(intent("a", kind, &args)).await;
        r.service.playable(MATERIAL.into()).await;
        assert_matches!(agent.try_recv(), Err(mpsc::error::TryRecvError::Empty));
        assert_eq!(r.service.owner.state().incoming, None, "{kind}");
        // The phone turns to it before it is whole.
        let open = format!(r#"{{"materialId":"{MATERIAL}"}}"#);
        r.service.envelope(intent("b", "file.open", &open)).await;
        assert!(opened(&mut agent).await.2.is_some(), "{kind}");
    }
}

#[tokio::test]
async fn an_older_file_that_is_sent_again_opens() {
    let mut r = rig();
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    let file = incoming_for(b"data", "pdf");
    let stream = Download {
        stream: true,
        ..running(&file)
    };
    r.service.downloads.push(stream);
    let other = other_file();
    r.service.start_download(other.clone());
    // The end of its stream is no news.
    r.service.start_download(file.clone());
    assert!(r.service.is_newest(&other.material_id));
    r.service.start_download(file);
    let expected = Some(IncomingState::Downloading {
        material_id: MATERIAL.into(),
    });
    assert_eq!(r.service.owner.state().incoming, expected);
    let path = r.service.vault.path(MATERIAL, "pdf");
    let whole = Ok(path.clone());
    r.service.downloaded(MATERIAL.into(), whole).await;
    assert_eq!(opened(&mut agent).await.1, path.to_string_lossy());
}

#[tokio::test]
async fn an_older_file_that_fails_says_nothing_about_the_newer_one() {
    let mut r = rig();
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    let (_, job) = playing(&mut r, &mut agent).await;
    let other = other_file();
    r.service.start_download(other.clone());
    let expected = Some(IncomingState::Downloading {
        material_id: other.material_id,
    });
    r.service.done(&job, false, None, None).await;
    assert_eq!(r.service.owner.state().incoming, expected);
    r.service
        .downloaded(MATERIAL.into(), Err(FailReason::Checksum))
        .await;
    assert_eq!(r.service.owner.state().incoming, expected);
}

#[tokio::test]
async fn a_video_opens_again_when_the_agent_left_while_it_came() {
    let mut r = rig();
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    let (_, job) = playing(&mut r, &mut agent).await;
    let kind = Some(ProgramKind::Media);
    r.service.done(&job, true, None, kind).await;
    r.service.agent_event(AgentEvent::Closed { conn: 1 }).await;
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    let path = r.service.vault.path(MATERIAL, "mp4");
    let whole = Ok(path.clone());
    r.service.downloaded(MATERIAL.into(), whole).await;
    let (_, sent, arriving) = opened(&mut agent).await;
    assert_eq!((sent.as_str(), arriving), (path.to_str().unwrap(), None));
}

/// Something on the way lets the headers through and cuts every body.
#[tokio::test]
async fn bodies_that_break_off_are_not_asked_for_without_a_pause() {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let dir = tempfile::tempdir().unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(0u32));
    let count = asked.clone();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut request = [0; 4096];
            let n = socket.read(&mut request).await.unwrap_or(0);
            let health = request[..n].starts_with(b"GET /healthz");
            let body = r#"{"ok":true,"product":"tahtapilot"}"#;
            let answer = if health {
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
            } else {
                *count.lock().unwrap() += 1;
                "HTTP/1.1 200 OK\r\nContent-Length: 9\r\nConnection: close\r\n\r\n".into()
            };
            let _ = socket.write_all(answer.as_bytes()).await;
        }
    });
    let carrier = carrier(&origin, dir.path());
    let vault = Arc::new(Vault::new(dir.path()));
    let file = incoming_for(b"some data", "mp4");
    let (tx, _rx) = mpsc::channel(4);
    let work = follow(&carrier, &vault, &file, Pace::new(9, None), &tx);
    let _ = tokio::time::timeout(Duration::from_secs(2), work).await;
    let asked = *asked.lock().unwrap();
    assert!((1..=6).contains(&asked), "asked {asked} times");
}

#[tokio::test]
async fn a_video_that_did_not_open_early_opens_when_it_is_whole() {
    for whole_first in [true, false] {
        let mut r = rig();
        let mut agent = connect(&mut r).await;
        agent.recv().await;
        let (_, job) = playing(&mut r, &mut agent).await;
        let path = r.service.vault.path(MATERIAL, "mp4");
        if whole_first {
            r.service
                .downloaded(MATERIAL.into(), Ok(path.clone()))
                .await;
            r.service.done(&job, false, None, None).await;
        } else {
            r.service.done(&job, false, None, None).await;
            assert_ne!(
                r.service.owner.state().incoming,
                Some(IncomingState::Failed {
                    material_id: MATERIAL.into(),
                    reason: FailReason::Open
                })
            );
            r.service
                .downloaded(MATERIAL.into(), Ok(path.clone()))
                .await;
        }
        let (_, sent, arriving) = opened(&mut agent).await;
        assert_eq!((sent.as_str(), arriving), (path.to_str().unwrap(), None));
    }
}

#[test]
fn a_video_starts_when_the_rest_comes_in_time() {
    const MB: u64 = 1 << 20;
    let start = Instant::now();
    let after = |ms| start + Duration::from_millis(ms);
    // 60 MB in 60 s: 1 MB a second is needed.
    let ready = |rate_kb: u64, ms: u64| {
        let mut pace = Pace::new(60 * MB, Some(60_000));
        pace.can_play(0, start);
        pace.can_play(rate_kb * 1024 * ms / 1000, after(ms))
    };
    assert!(!ready(4096, 900), "the rate is not known yet");
    assert!(ready(4096, 1_000));
    assert!(!ready(1200, 3_000), "less than four seconds of video");
    assert!(ready(1280, 4_000));
    // Half as fast as needed: it waits until the rest comes in time.
    assert!(!ready(512, 60_000));
    assert!(ready(512, 75_000));
    let mut whole_only = Pace::new(60 * MB, None);
    whole_only.can_play(0, start);
    assert!(!whole_only.can_play(59 * MB, after(60_000)));
}

/// A server on which a file is still coming: each request gets a little
/// more, one is refused, one has nothing new.
#[tokio::test]
async fn a_coming_file_is_followed_to_its_end() {
    let dir = tempfile::tempdir().unwrap();
    let data: Vec<u8> = (0..50_000u32).map(|i| (i % 251) as u8).collect();
    let (served, calls) = (data.clone(), Mutex::new(0u32));
    let (origin, seen) = start(Arc::new(move |r: &Request| {
        if r.uri == "/healthz" {
            return HttpReply::json(200, r#"{"ok":true,"product":"tahtapilot"}"#);
        }
        let mut n = calls.lock().unwrap();
        *n += 1;
        let from = r.uri.split("&from=").nth(1).unwrap();
        let from: usize = from.split('&').next().unwrap().parse().unwrap();
        let (status, body) = match *n {
            2 => (503, vec![]),
            3 => (204, vec![]),
            _ => (200, served[from..served.len().min(from + 20_000)].to_vec()),
        };
        HttpReply {
            status,
            headers: vec![],
            body,
        }
    }))
    .await;
    let carrier = carrier(&origin, dir.path());
    let vault = Arc::new(Vault::new(dir.path()));
    let file = incoming_for(&data, "mp4");
    let (tx, _rx) = mpsc::channel(4);
    let pace = Pace::new(file.size, None);
    follow(&carrier, &vault, &file, pace, &tx).await;
    assert_eq!(std::fs::read(vault.part(MATERIAL)).unwrap(), data);
    // Nothing is fetched twice; only the check is left.
    let path = download(&carrier, &vault, &file).await.unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), data);
    let seen = seen.lock().unwrap();
    assert!(
        !seen
            .iter()
            .any(|r| r.uri.starts_with("/v1/board/material/"))
    );
}

#[test]
fn a_film_starts_when_the_rest_comes_in_time() {
    let start = Instant::now();
    let after = |ms| start + Duration::from_millis(ms);
    // `rate`: milliseconds of film a second, of ten minutes.
    let ready = |rate: u64, ms: u64| {
        let mut pace = film::Pace::new(Some(600_000));
        pace.can_play(0, start);
        pace.can_play(rate * ms / 1000, after(ms))
    };
    assert!(!ready(9_000, 900), "the rate is not known yet");
    assert!(ready(4_000, 1_000));
    assert!(!ready(1_300, 3_000), "less than four seconds of film");
    assert!(ready(1_300, 4_000));
    // Made half as fast as it plays: it waits until the rest comes in time.
    assert!(!ready(500, 600_000));
    assert!(ready(500, 750_000));
    let mut unknown = film::Pace::new(None);
    unknown.can_play(0, start);
    assert!(!unknown.can_play(599_000, after(60_000)));
}

/// A server that has 20 kB more of a film each time it is asked, and forgets
/// what the board has.
async fn film_server(film: Vec<u8>, ms_each: u64) -> String {
    let asked = Mutex::new(0u32);
    let (origin, _) = start(Arc::new(move |r: &Request| {
        if r.uri == "/healthz" {
            return HttpReply::json(200, r#"{"ok":true,"product":"tahtapilot"}"#);
        }
        let mut n = asked.lock().unwrap();
        *n += 1;
        if *n == 3 {
            // The rate is not known earlier than after a second.
            std::thread::sleep(Duration::from_millis(1100));
        }
        let from = r.uri.split("&from=").nth(1).unwrap();
        let from: usize = from.split('&').next().unwrap().parse().unwrap();
        let to = film.len().min(from + 20_000);
        let (status, name, value) = match *n {
            2 => (503, "X-Nothing", 0),
            3 => (204, "X-Nothing", 0),
            _ if from == film.len() => (204, "X-TP-Size", from as u64),
            _ => (200, "X-TP-Ms", to as u64 * ms_each / 20_000),
        };
        let body = if status == 200 { &film[from..to] } else { &[] };
        HttpReply {
            status,
            headers: vec![(name.into(), value.to_string())],
            body: body.to_vec(),
        }
    }))
    .await;
    origin
}

#[tokio::test]
async fn a_film_is_followed_to_an_end_nobody_knew() {
    let dir = tempfile::tempdir().unwrap();
    let data: Vec<u8> = (0..50_000u32).map(|i| (i % 251) as u8).collect();
    let origin = film_server(data.clone(), 9_000).await;
    let carrier = carrier(&origin, dir.path());
    let vault = Arc::new(Vault::new(dir.path()));
    let whole = incoming_for(&data, "mkv");
    // Some of it was here before the service started again.
    vault.prepare().unwrap();
    std::fs::write(vault.part(MATERIAL), &data[..1000]).unwrap();
    let (tell, end) = watch::channel(None);
    let (tx, mut rx) = mpsc::channel(4);
    let pace = film::Pace::new(Some(22_500));
    let work = film::follow(&carrier, &vault, MATERIAL, pace, end, &tx);
    let ended = async {
        // The word about the end comes after the last bytes.
        while std::fs::metadata(vault.part(MATERIAL)).unwrap().len() < 50_000 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        tell.send_replace(Some(whole));
    };
    let (path, ()) = tokio::join!(work, ended);
    let path = path.unwrap();
    assert_eq!(path, vault.path(MATERIAL, "mkv"));
    assert_eq!(vault.find(MATERIAL).as_ref(), Some(&path));
    assert_eq!(std::fs::read(&path).unwrap(), data);
    let playable = rx.try_recv().unwrap();
    assert!(matches!(playable, Input::Playable { material_id } if material_id == MATERIAL));
    assert!(rx.try_recv().is_err(), "it starts once");
}

#[tokio::test]
async fn a_film_that_is_not_what_the_server_says_is_thrown_away() {
    let dir = tempfile::tempdir().unwrap();
    let origin = film_server(vec![7; 30_000], 9_000).await;
    let carrier = carrier(&origin, dir.path());
    let vault = Arc::new(Vault::new(dir.path()));
    let (_tell, end) = watch::channel(Some(incoming_for(&vec![8; 30_000], "mkv")));
    let (tx, _rx) = mpsc::channel(4);
    let pace = film::Pace::new(None);
    let result = film::follow(&carrier, &vault, MATERIAL, pace, end, &tx).await;
    assert_eq!(result, Err(FailReason::Checksum));
    assert!(!vault.part(MATERIAL).exists() && vault.find(MATERIAL).is_none());
}

#[tokio::test]
async fn a_film_opens_before_it_is_whole_and_hears_its_end() {
    let mut r = rig();
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    let film = format!(r#"{{"materialId":"{MATERIAL}","size":1000,"durationMs":60000}}"#);
    r.service.envelope(intent("a", "system.film", &film)).await;
    r.service.playable(MATERIAL.into()).await;
    let (_, path, arriving) = opened(&mut agent).await;
    assert_eq!(std::path::Path::new(&path).extension().unwrap(), "mkv");
    // Too small a size would end the film early.
    assert_eq!(arriving.unwrap().size, 2000);
    let sha256 = "a".repeat(64);
    let filmed = format!(r#"{{"materialId":"{MATERIAL}","size":1700,"sha256":"{sha256}"}}"#);
    r.service
        .envelope(intent("b", "system.filmed", &filmed))
        .await;
    let [running] = r.service.downloads.as_slice() else {
        panic!("one film, one download");
    };
    let end = running.end.as_ref().unwrap().borrow().clone().unwrap();
    assert_eq!((end.size, end.sha256), (1700, sha256));
}

#[tokio::test]
async fn a_finished_download_opens_on_the_agent() {
    let mut r = rig();
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    let incoming = incoming_for(b"data", "pdf");
    let id = incoming.material_id.clone();
    let path = r.service.vault.path(&id, "pdf");
    r.service.downloads.push(running(&incoming));
    r.service.newest = Some(id.clone());
    r.service.set_incoming(Some(IncomingState::Downloading {
        material_id: id.clone(),
    }));
    r.service.downloaded(id.clone(), Ok(path.clone())).await;
    let Some(ToAgent::Do {
        id: job,
        intent_type,
        path: Some(sent),
        ..
    }) = agent.recv().await
    else {
        panic!("no open");
    };
    assert_eq!(
        (intent_type.as_str(), sent),
        ("file.open", path.display().to_string())
    );
    r.service
        .done(&job, true, None, Some(ProgramKind::Pdf))
        .await;
    let state = r.service.owner.state();
    assert_eq!(state.incoming, None, "the download card leaves");
    assert_eq!(
        state.open.as_ref().map(|o| o.material_id.as_str()),
        Some(id.as_str())
    );

    // Without an agent nothing can show it: the card leaves too.
    r.service.agent_event(AgentEvent::Closed { conn: 1 }).await;
    r.service.downloads.push(running(&incoming));
    r.service.newest = Some(id.clone());
    r.service.set_incoming(Some(IncomingState::Downloading {
        material_id: id.clone(),
    }));
    r.service.downloaded(id.clone(), Ok(path)).await;
    assert_eq!(r.service.owner.state().incoming, None);
    // A result for a replaced download changes nothing.
    r.service.set_incoming(Some(IncomingState::Downloading {
        material_id: id.clone(),
    }));
    r.service
        .downloaded("other".into(), Err(FailReason::Download))
        .await;
    assert_matches!(
        r.service.owner.state().incoming,
        Some(IncomingState::Downloading { .. })
    );
}

#[tokio::test]
async fn the_same_material_is_fetched_once() {
    let mut r = rig();
    let incoming = incoming_for(b"data", "pdf");
    r.service.start_download(incoming.clone());
    r.service.start_download(incoming);
    assert_eq!(r.service.downloads.len(), 1, "not restarted");
    let other = other_file();
    r.service.start_download(other.clone());
    assert_eq!(r.service.downloads[1].file, other);
}

#[tokio::test]
async fn a_new_agent_replaces_the_old_one() {
    let mut r = rig();
    let mut old = connect(&mut r).await;
    old.recv().await;
    r.service.envelope(intent("w", "desktop.show", "{}")).await;
    assert_matches!(old.recv().await, Some(ToAgent::Do { .. }));
    drain(&mut r.events);
    let (out, mut new) = mpsc::channel(16);
    r.service
        .agent_event(AgentEvent::Connected {
            conn: 2,
            version: "t2".into(),
            out,
        })
        .await;
    assert_eq!(
        acks(&drain(&mut r.events)),
        [("w".into(), false, "shell_offline".into())],
        "the old agent's work fails"
    );
    assert!(old.recv().await.is_none(), "the old connection is let go");
    assert_matches!(new.recv().await, Some(ToAgent::Welcome { .. }));
    assert_eq!(*r.service.watchers.agent.borrow(), Some("t2".to_owned()));
    // The old connection's late messages are ignored.
    r.service
        .agent_event(AgentEvent::Message {
            conn: 1,
            message: FromAgent::InviteRequest {},
        })
        .await;
    assert!(r.inputs.try_recv().is_err());
}

#[tokio::test]
async fn only_the_newest_frame_waits() {
    let mut r = rig();
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    let jpeg = |n: u8| STANDARD.encode([0xFF, 0xD8, 0xFF, n]);
    r.service.frame_busy = true;
    r.service.frame(&jpeg(1));
    r.service.frame(&jpeg(2));
    assert_eq!(
        r.service.frame_next.as_deref(),
        Some(&[0xFF, 0xD8, 0xFF, 2][..])
    );
    r.service.frame_sent(r.service.frame_seq, Some(429));
    assert_eq!(
        r.service.frame_next, None,
        "the budget is spent: nothing waits"
    );
    assert_matches!(agent.recv().await, Some(ToAgent::LiveStop {}));
}

#[tokio::test]
async fn lab_work_and_board_requests_reach_their_owners() {
    let mut r = rig();
    let mut agent = connect(&mut r).await;
    agent.recv().await;
    r.service
        .handle(Input::Lab(Ask {
            id: "L".repeat(22),
            kind: LabKind::Shot,
        }))
        .await;
    assert_matches!(
        agent.recv().await,
        Some(ToAgent::Lab {
            kind: LabKind::Shot,
            ..
        })
    );
    r.service
        .agent_message(FromAgent::LabResult {
            id: "L".repeat(22),
            ok: false,
            error: Some("capture_failed".into()),
            data: None,
        })
        .await;
    assert_matches!(r.lab.try_recv(), Ok(LabReply::Done { ok: false, .. }));
    r.service
        .handle(Input::Forgotten { conn: 1, ok: true })
        .await;
    assert_matches!(agent.recv().await, Some(ToAgent::ForgetDone {}));
    r.service
        .handle(Input::Forgotten { conn: 9, ok: false })
        .await;
    assert!(
        agent.try_recv().is_err(),
        "an answer for another connection is dropped"
    );
}

#[tokio::test]
async fn in_use_follows_the_controller() {
    let mut r = rig();
    let watch = r.service.watchers.controller.subscribe();
    let controller = Controller {
        name: "Ayşe".into(),
        since: "2026-12-16T09:00:00Z".into(),
    };
    r.service
        .owner
        .set_controller(Some(controller.clone()))
        .unwrap();
    r.service.publish().await;
    assert_eq!(*watch.borrow(), Some(controller.clone()));
    r.service.owner.set_controller(None).unwrap();
    r.service.publish().await;
    assert_eq!(*watch.borrow(), None);
}

#[test]
fn a_restart_starts_from_the_saved_controller() {
    let controller = Controller {
        name: "Ayşe".into(),
        since: "2026-12-16T09:00:00Z".into(),
    };
    let r = rig_with(Some(controller.clone()));
    assert_eq!(r.service.owner.state().controller, Some(controller));
}

#[tokio::test]
async fn one_board_call_of_a_kind_runs_at_a_time() {
    let r = rig();
    let (gate, open) = tokio::sync::oneshot::channel::<()>();
    r.service.spawn_one(Call::Forget, async move {
        let _ = open.await;
    });
    let ran = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = ran.clone();
    r.service.spawn_one(Call::Forget, async move {
        flag.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    let other = ran.clone();
    r.service.spawn_one(Call::Release, async move {
        other.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        ran.load(std::sync::atomic::Ordering::SeqCst),
        "another kind runs"
    );
    ran.store(false, std::sync::atomic::Ordering::SeqCst);
    let flag = ran.clone();
    r.service.spawn_one(Call::Forget, async move {
        flag.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        !ran.load(std::sync::atomic::Ordering::SeqCst),
        "a second forget waits its turn"
    );
    gate.send(()).unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let flag = ran.clone();
    r.service.spawn_one(Call::Forget, async move {
        flag.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        ran.load(std::sync::atomic::Ordering::SeqCst),
        "the next forget runs"
    );
}

#[tokio::test]
async fn events_wait_out_a_failure_and_keep_their_order() {
    let calls = Arc::new(Mutex::new(0u32));
    let count = calls.clone();
    let (origin, seen) = signing(move |r| {
        assert_eq!(r.uri.split('?').next(), Some("/v1/board/events"));
        let mut n = count.lock().unwrap();
        *n += 1;
        if *n == 1 {
            (503, "{}".into(), false)
        } else {
            (204, String::new(), true)
        }
    })
    .await;
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel(8);
    let task = tokio::spawn(send_events(carrier(&origin, dir.path()), rx));
    let state = |rev: u64| serde_json::json!({"v":1,"kind":"state","rev":rev,"snapshot":{}});
    let ack = |id: &str| serde_json::json!({"v":1,"kind":"ack","id":id,"ok":true,"rev":1});
    tx.send(state(1)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    // While the first batch waits for its retry, more arrive; the channel
    // holds 8, these 40 still get in.
    for n in 0..40 {
        tx.send(ack(&n.to_string())).await.unwrap();
    }
    tx.send(state(2)).await.unwrap();
    drop(tx);
    tokio::time::timeout(Duration::from_secs(20), task)
        .await
        .unwrap()
        .unwrap();
    let seen = seen.lock().unwrap();
    let bodies: Vec<Value> = seen
        .iter()
        .filter(|q| q.uri.starts_with("/v1/board/events"))
        .map(|q| serde_json::from_slice(&q.body).unwrap())
        .collect();
    assert_eq!(bodies[0], bodies[1], "the failed batch is sent again");
    let rest: Vec<&Value> = bodies[2..]
        .iter()
        .flat_map(|b| b["envelopes"].as_array().unwrap())
        .collect();
    assert_eq!(rest.len(), 41, "nothing was lost while the server was away");
    assert_eq!(rest[0]["id"], "0");
    assert_eq!(rest[39]["id"], "39");
    assert_eq!(
        rest[40]["rev"], 2,
        "the state follows the acks it came after"
    );
}
