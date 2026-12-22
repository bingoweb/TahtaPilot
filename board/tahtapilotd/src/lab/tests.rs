use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::SigningKey;

use super::*;
use crate::config::parse_server_urls;
use crate::endpoints::Endpoints;
use crate::logring::Entry;
use crate::net::testserver::{Request, signing};

fn id(short: &str) -> String {
    format!("{short:_<22}")
}

/// A server that signs a 204 for every lab post.
async fn server() -> (String, Arc<std::sync::Mutex<Vec<Request>>>) {
    signing(|_| (204, String::new(), true)).await
}

struct Rig {
    lab: Arc<Lab>,
    agent: watch::Sender<Option<String>>,
    asks: mpsc::Receiver<Input>,
    selftests: mpsc::Receiver<()>,
    _dir: tempfile::TempDir,
}

impl Rig {
    /// The next job the lab gives the agent.
    async fn ask(&mut self) -> Ask {
        match self.asks.recv().await {
            Some(Input::Lab(ask)) => ask,
            other => panic!("not a lab job: {other:?}"),
        }
    }

    fn job(&self, id: &str, kind: LabKind, part: &'static str) -> tokio::task::JoinHandle<Answer> {
        let (lab, id) = (self.lab.clone(), id.to_owned());
        tokio::spawn(async move { lab.agent_job(&id, kind, part).await })
    }

    /// Sends a one-chunk picture and its result for an agent job.
    fn picture(&self, id: &str, bytes: &[u8]) {
        self.lab.reply(Reply::Chunk {
            id: id.to_owned(),
            seq: 0,
            last: true,
            b64: STANDARD.encode(bytes),
        });
        self.lab.reply(Reply::Done {
            id: id.to_owned(),
            ok: true,
            error: None,
            data: None,
        });
    }
}

fn rig(origin: &str) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let key = SigningKey::from_bytes(&[4; 32]);
    let board = tp_protocol::sha256_hex(key.verifying_key().as_bytes());
    let carrier = Arc::new(LongPoll::new(
        Arc::new(Endpoints::new(parse_server_urls(origin).unwrap())),
        key,
        board,
        SigningKey::from_bytes(&[9; 32]).verifying_key(),
        dir.path().to_owned(),
    ));
    let ring = Arc::new(Ring::default());
    for n in 0..3 {
        ring.add(Entry {
            t: n,
            src: "daemon",
            level: "info".into(),
            msg: format!("line {n}"),
        });
    }
    let (agent, agent_rx) = watch::channel(None);
    let (ask, asks) = mpsc::channel(8);
    let (selftest, selftests) = mpsc::channel(1);
    std::fs::write(
        dir.path().join("build.json"),
        r#"{"version":"0.300","commit":"abc123"}"#,
    )
    .unwrap();
    let mut lab = Lab {
        w: Wiring {
            carrier,
            ring,
            agent: agent_rx,
            controller: watch::channel(Some(Controller {
                name: "Ayşe".into(),
                since: "2026-12-16T09:00:00Z".into(),
            }))
            .1,
            selftest,
            ask,
            state_dir: dir.path().to_owned(),
            build_path: dir.path().join("build.json"),
        },
        start: Instant::now(),
        timeout: Duration::from_millis(300),
        shared: Mutex::default(),
        office: tokio::sync::OnceCell::new(),
        commit: std::sync::OnceLock::new(),
    };
    lab.timeout = Duration::from_millis(300);
    Rig {
        lab: Arc::new(lab),
        agent,
        asks,
        selftests,
        _dir: dir,
    }
}

fn command(id: &str, kind: &str, args: Value) -> Command {
    Command {
        id: id.to_owned(),
        kind: kind.to_owned(),
        args,
    }
}

#[test]
fn ids_and_codes_follow_the_server() {
    assert!(valid_id(&id("a")));
    assert!(!valid_id("short"));
    assert!(!valid_id(&format!("{}/", "a".repeat(21))));
    assert!(valid_code("capture_failed"));
    assert!(!valid_code("Capture"));
    assert!(!valid_code(&"a".repeat(33)));
    assert_eq!(lines_arg(&json!({})), 1);
    assert_eq!(lines_arg(&json!({"lines": 9000})), 500);
    assert_eq!(
        os_name("NAME=Pardus\nPRETTY_NAME=\"Pardus 23.4\"\n"),
        "Pardus 23.4"
    );
}

#[tokio::test]
async fn local_commands_answer_without_the_agent() {
    let mut r = rig("http://127.0.0.1:9");
    let logs = r
        .lab
        .execute(&command(&id("l"), "logs", json!({"lines": 2})))
        .await;
    assert_eq!(logs.data.unwrap()["lines"].as_array().unwrap().len(), 2);
    let started = r
        .lab
        .execute(&command(&id("s"), "selftest", json!({})))
        .await;
    assert!(started.ok);
    assert!(
        r.selftests.try_recv().is_ok(),
        "the self-test was asked for"
    );
    let again = r
        .lab
        .execute(&command(&id("t"), "selftest", json!({})))
        .await;
    let queued = r
        .lab
        .execute(&command(&id("u"), "selftest", json!({})))
        .await;
    assert!(
        again.ok && queued.ok,
        "a queued run covers the next request"
    );
    let a = r.lab.execute(&command(&id("x"), "dance", json!({}))).await;
    assert_eq!(a.error, "unknown_kind");
    let a = r
        .lab
        .execute(&command(&id("shot"), "shot", json!({})))
        .await;
    assert_eq!(a.error, "shell_offline", "no agent connected");
    let info = r
        .lab
        .execute(&command(&id("i"), "info", json!({})))
        .await
        .data
        .unwrap();
    assert_eq!(info["commit"], "abc123");
    assert_eq!(info["controlled"], true);
    // The computer program picks its scripts by this.
    assert_eq!(
        info["platform"],
        if cfg!(windows) { "windows" } else { "linux" }
    );
    assert_eq!(info["shellConnected"], false);
    r.agent.send_replace(Some("0.300".into()));
    let info = r
        .lab
        .execute(&command(&id("j"), "info", json!({})))
        .await
        .data
        .unwrap();
    assert_eq!(info["shellVersion"], "0.300");
}

#[tokio::test]
async fn live_starts_and_stops() {
    let r = rig("http://127.0.0.1:9");
    let on = r.lab.live(&id("live"), &json!({"seconds": 9000}));
    assert!(on.data.unwrap()["until"].as_u64().unwrap() > 0);
    assert!(r.lab.live_is(&id("live")));
    let off = r.lab.live(&id("off"), &json!({"seconds": 0}));
    assert_eq!(off.data.unwrap()["until"], 0);
    assert!(!r.lab.live_is(&id("live")));
}

#[tokio::test]
async fn a_screenshot_is_assembled_and_uploaded() {
    let (origin, seen) = server().await;
    let mut r = rig(&origin);
    r.agent.send_replace(Some("0.300".into()));
    let lab = r.lab.clone();
    let shot = id("shot");
    let task = tokio::spawn({
        let shot = shot.clone();
        async move { lab.agent_job(&shot, LabKind::Shot, "full").await }
    });
    let ask = r.ask().await;
    assert_eq!(
        ask,
        Ask {
            id: shot.clone(),
            kind: LabKind::Shot
        }
    );
    let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3, 4];
    for (seq, part) in jpeg.chunks(4).enumerate() {
        r.lab.reply(Reply::Chunk {
            id: shot.clone(),
            seq: u32::try_from(seq).unwrap(),
            last: seq == 1,
            b64: STANDARD.encode(part),
        });
    }
    r.lab.reply(Reply::Done {
        id: shot.clone(),
        ok: true,
        error: None,
        data: Some(json!({"width": 1920, "height": 1080, "bytes": 8})),
    });
    let answer = task.await.unwrap();
    assert!(answer.ok, "{answer:?}");
    let seen = seen.lock().unwrap();
    let upload = seen.iter().find(|q| q.uri.contains("/lab/shot")).unwrap();
    assert!(
        upload
            .uri
            .starts_with(&format!("/v1/board/lab/shot?id={shot}&part=full"))
    );
    assert_eq!(upload.body, jpeg);
}

#[tokio::test]
async fn broken_or_missing_replies_fail_the_job() {
    let mut r = rig("http://127.0.0.1:9");
    r.agent.send_replace(Some("0.300".into()));
    // Out of order chunk.
    let lab = r.lab.clone();
    let task = tokio::spawn(async move { lab.agent_job(&id("a"), LabKind::Shot, "full").await });
    r.ask().await;
    r.lab.reply(Reply::Chunk {
        id: id("a"),
        seq: 1,
        last: true,
        b64: STANDARD.encode(b"xx"),
    });
    assert_eq!(task.await.unwrap().error, "bad_shot");
    // Success without bytes.
    let lab = r.lab.clone();
    let task = tokio::spawn(async move { lab.agent_job(&id("b"), LabKind::Shot, "full").await });
    r.ask().await;
    r.lab.reply(Reply::Done {
        id: id("b"),
        ok: true,
        error: None,
        data: None,
    });
    assert_eq!(task.await.unwrap().error, "bad_shot");
    // An odd error code becomes capture_failed.
    let lab = r.lab.clone();
    let task = tokio::spawn(async move { lab.agent_job(&id("c"), LabKind::Probe, "full").await });
    r.ask().await;
    r.lab.reply(Reply::Done {
        id: id("c"),
        ok: false,
        error: Some("Bad Code!".into()),
        data: None,
    });
    assert_eq!(task.await.unwrap().error, "capture_failed");
    // No answer at all.
    let lab = r.lab.clone();
    let task = tokio::spawn(async move { lab.agent_job(&id("d"), LabKind::Probe, "full").await });
    r.ask().await;
    assert_eq!(task.await.unwrap().error, "shell_timeout");
    assert!(r.lab.shared().jobs.is_empty(), "jobs are cleaned up");
}

#[tokio::test]
async fn a_repeated_command_runs_once_and_answers_twice() {
    let (origin, seen) = server().await;
    let r = rig(&origin);
    let raw: Vec<Box<RawValue>> = vec![
        RawValue::from_string(format!(
            r#"{{"id":"{}","kind":"logs","args":{{"lines":1}}}}"#,
            id("rep")
        ))
        .unwrap(),
        RawValue::from_string(r#"{"id":"bad","kind":"logs"}"#.into()).unwrap(),
    ];
    r.lab.accept(&raw);
    r.lab.accept(&raw[..1]);
    for _ in 0..50 {
        if seen
            .lock()
            .unwrap()
            .iter()
            .filter(|q| q.uri.contains("/lab/result"))
            .count()
            == 2
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let seen = seen.lock().unwrap();
    let results: Vec<_> = seen
        .iter()
        .filter(|q| q.uri.contains("/lab/result"))
        .collect();
    assert_eq!(results.len(), 2, "the stored answer was sent again");
    assert_eq!(results[0].body, results[1].body);
    let body: Value = serde_json::from_slice(&results[0].body).unwrap();
    assert_eq!(body["id"], id("rep"));
    assert!(body.get("error").is_none());
    assert_eq!(r.lab.shared().handled.len(), 1, "the bad id was never run");
}

#[test]
fn health_counts_the_vault() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.pdf"), vec![0; 10]).unwrap();
    std::fs::create_dir(dir.path().join(".part")).unwrap();
    let h = health(std::path::Path::new("/nonexistent"), dir.path());
    assert_eq!(h["vaultFiles"], 1);
    assert_eq!(h["vaultMB"], 0);
}

#[tokio::test]
async fn live_frames_go_up_under_their_command() {
    let (origin, seen) = server().await;
    let mut r = rig(&origin);
    r.agent.send_replace(Some("0.300".into()));
    let live = id("live");
    r.lab.live(&live, &json!({"seconds": 60}));
    r.lab.tick();
    r.lab.tick();
    let first = r.ask().await;
    assert_eq!(first.kind, LabKind::Frame);
    assert_eq!(first.id, format!("{live}.1"), "a frame has its own key");
    assert!(r.asks.try_recv().is_err(), "never two frames at once");
    r.picture(&first.id, b"frame-one");
    for _ in 0..50 {
        if !r.lab.shared().live.busy {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    {
        let seen = seen.lock().unwrap();
        let up = seen.iter().find(|q| q.uri.contains("/lab/shot")).unwrap();
        assert!(
            up.uri
                .starts_with(&format!("/v1/board/lab/shot?id={live}&part=live"))
        );
        assert_eq!(up.body, b"frame-one");
    }
    // A late answer to an old frame never fills the next one.
    let task = r.job(&live, LabKind::Frame, "live");
    let second = r.ask().await;
    assert_eq!(second.id, format!("{live}.2"));
    r.picture(&first.id, b"late");
    // Live stopped while the frame was taken: it is not uploaded.
    r.lab.live(&id("off"), &json!({"seconds": 0}));
    r.picture(&second.id, b"frame-two");
    assert_eq!(task.await.unwrap().error, "capture_failed");
    let uploads = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|q| q.uri.contains("/lab/shot"))
        .count();
    assert_eq!(uploads, 1);
}

#[tokio::test]
async fn losing_the_agent_fails_the_job_at_once() {
    let mut r = rig("http://127.0.0.1:9");
    r.agent.send_replace(Some("0.300".into()));
    let task = r.job(&id("gone"), LabKind::Shot, "full");
    r.ask().await;
    r.agent.send_replace(None);
    let answer = tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(answer.error, "shell_offline");
}

#[tokio::test]
async fn a_large_answer_says_so_and_a_gone_command_stops_the_post() {
    let (origin, seen) = signing(|r| {
        if r.body.windows(4).any(|w| w == b"gone") {
            (404, String::new(), false)
        } else {
            (204, String::new(), true)
        }
    })
    .await;
    let r = rig(&origin);
    let handled = Handled {
        answer: watch::channel(None).0,
        post: tokio::sync::Mutex::new(()),
    };
    let big = Answer::ok(&id("big"), json!({ "x": "a".repeat(RESULT_MAX) }));
    r.lab.post(&handled, &big).await;
    let gone = Answer::ok(&id("gone"), json!({}));
    r.lab.post(&handled, &gone).await;
    let seen = seen.lock().unwrap();
    let seen: Vec<_> = seen.iter().filter(|q| q.uri != "/healthz").collect();
    assert_eq!(seen.len(), 2, "a 404 is not retried");
    let body: Value = serde_json::from_slice(&seen[0].body).unwrap();
    assert_eq!(body["error"], "too_large");
    assert_eq!(body["id"], id("big"));
}

#[test]
fn long_lines_are_cut_from_the_oldest() {
    let lines: Vec<Value> = (0..500)
        .map(|n| json!(format!("{n:0>3}{}", "x".repeat(497))))
        .collect();
    let a = fit(&id("logs"), lines);
    let data = a.data.unwrap();
    assert_eq!(data["truncated"], true);
    let kept = data["lines"].as_array().unwrap();
    assert!(kept.last().unwrap().as_str().unwrap().starts_with("499"));
    assert!(
        serde_json::to_vec(&Answer::ok(&id("logs"), data.clone()))
            .unwrap()
            .len()
            <= LINES_MAX
    );
}

#[tokio::test]
async fn root_without_the_helper_or_a_command() {
    let dir = tempfile::tempdir().expect("dir");
    let missing = dir.path().join("none.sock");
    // Pardus: no helper installed. Windows has none to ask: it runs the command.
    let a = root(
        "r1",
        &json!({ "cmd": "Write-Output tamam", "timeoutS": 30 }),
        &missing,
    )
    .await;
    if cfg!(windows) {
        assert_eq!(a.error, "", "{a:?}");
        assert_eq!(a.data.unwrap()["stdout"].as_str().unwrap().trim(), "tamam");
    } else {
        assert_eq!(a.error, "unsupported");
    }
    let a = root("r2", &json!({ "timeoutS": 5 }), &missing).await;
    assert_eq!(a.error, "bad_args");
}

/// A fake helper that reads the request and answers `reply` (unix only).
#[cfg(unix)]
fn fake_helper(
    reply: &'static [u8],
) -> (
    tempfile::TempDir,
    std::path::PathBuf,
    tokio::task::JoinHandle<Vec<u8>>,
) {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("root.sock");
    let listener = tokio::net::UnixListener::bind(&path).expect("bind");
    let task = tokio::spawn(async move {
        let (mut s, _) = listener.accept().await.expect("accept");
        let mut request = Vec::new();
        s.read_to_end(&mut request).await.expect("read");
        s.write_all(reply).await.expect("write");
        request
    });
    (dir, path, task)
}

#[cfg(unix)]
#[tokio::test]
async fn root_passes_the_helpers_answer_on() {
    let (_dir, path, task) = fake_helper(br#"{"exit":0,"stdout":"0\n"}"#);
    let a = root("r3", &json!({ "cmd": "id -u", "timeoutS": 999 }), &path).await;
    assert!(a.ok, "{}", a.error);
    assert_eq!(a.data.as_ref().expect("data")["stdout"], "0\n");
    let request: Value = serde_json::from_slice(&task.await.expect("task")).expect("json");
    assert_eq!(request, json!({ "cmd": "id -u", "timeoutS": 300 }));
}

#[cfg(unix)]
#[tokio::test]
async fn root_names_an_empty_or_broken_answer() {
    let (_dir, path, _task) = fake_helper(b"");
    assert_eq!(
        root("r4", &json!({ "cmd": "id", "timeoutS": 5 }), &path)
            .await
            .error,
        "root_busy"
    );
    let (_dir, path, _task) = fake_helper(b"[1]");
    assert_eq!(
        root("r5", &json!({ "cmd": "id", "timeoutS": 5 }), &path)
            .await
            .error,
        "root_failed"
    );
}
