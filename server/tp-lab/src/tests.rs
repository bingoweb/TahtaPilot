//! Whole commands against a small server that answers like the lab.

use std::{
    io::{BufRead as _, BufReader, Read as _},
    net::{SocketAddr, TcpListener, TcpStream},
    path::Path,
    sync::{Arc, Mutex},
};

use super::*;

const ID: &str = "ABCDEFGHIJKLMNOPQRSTUV";
const JPEG: [u8; 7] = [0xff, 0xd8, 0xff, 0xe0, 1, 2, 3];

fn board_a() -> String {
    "a".repeat(64)
}

struct Request {
    /// `GET /v1/lab/boards`
    line: String,
    body: Vec<u8>,
}

impl Request {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_default()
    }
}

type Reply = (u16, Vec<u8>);

fn reply(status: u16, body: &Value) -> Reply {
    (status, body.to_string().into_bytes())
}

fn boards() -> Reply {
    let (a, b, c) = (board_a(), "b".repeat(64), "c".repeat(64));
    reply(
        200,
        &json!([
            { "board": c, "short": "cccccccc", "online": false, "lastSeenAt": 400 },
            { "board": a, "short": "aaaaaaaa", "name": "Room", "version": "0.025", "polls": 1, "online": true, "lastSeenAt": 300 },
            { "board": b, "short": "bbbbbbbb", "online": true, "lastSeenAt": 200 },
        ]),
    )
}

/// The server's answer to a command, with `more` over the usual one.
fn answer(kind: &str, more: Value) -> Reply {
    let mut body = json!({
        "id": ID, "board": board_a(), "kind": kind, "status": "done", "ok": true, "error": null,
        "data": { "version": "0.025" }, "shot": null,
    });
    if let (Some(body), Value::Object(more)) = (body.as_object_mut(), more) {
        body.extend(more);
    }
    reply(200, &body)
}

struct FakeLab {
    lab: Lab,
    dir: tempfile::TempDir,
    seen: Arc<Mutex<Vec<String>>>,
}

fn serve(stream: TcpStream, handler: &impl Fn(&Request) -> Reply, seen: &Mutex<Vec<String>>) {
    let mut reader = BufReader::new(stream);
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        if reader.read_line(&mut head).unwrap_or(0) == 0 {
            return;
        }
    }
    let lower = head.to_ascii_lowercase();
    let header = |name: &str| {
        lower
            .lines()
            .find_map(|l| l.strip_prefix(name))
            .map(|v| v.trim().to_owned())
    };
    let length = header("content-length:").map_or(0, |v| v.parse().unwrap());
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let (line, _) = head.split_once(" HTTP/").unwrap();
    let line = line.to_owned();
    let request = Request { line, body };
    let (status, body) = if header("authorization:").as_deref() == Some("bearer test-token") {
        handler(&request)
    } else {
        (401, Vec::new())
    };
    seen.lock().unwrap().push(request.line);
    let mut stream = reader.into_inner();
    let head = format!(
        "HTTP/1.1 {status} x\r\nContent-Length: {}\r\nX-TP-Shot-At: 5\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&body);
}

impl FakeLab {
    fn new(handler: impl Fn(&Request) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
        let server = format!("http://{}/", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                serve(stream, &handler, &log);
            }
        });
        let dir = tempfile::tempdir().unwrap();
        let mut lab = Lab::new(
            &server,
            Access::Token("test-token".to_owned()),
            dir.path().to_owned(),
        )
        .unwrap();
        lab.home = Some(dir.path().to_owned());
        Self { lab, dir, seen }
    }

    /// A board that answers every command with `data` and is in `state`.
    fn answering(data: Value, state: Value) -> Self {
        Self::new(move |r| match r.line.as_str() {
            "GET /v1/lab/boards" => boards(),
            l if l.starts_with("POST ") && l.ends_with("/commands") => {
                reply(202, &json!({ "id": ID }))
            }
            l if l.contains("/commands/") => answer(
                "info",
                json!({ "data": data, "shot": format!("/v1/lab/shots/{ID}") }),
            ),
            l if l.contains("/shots/") || l.ends_with("/live") => (200, JPEG.to_vec()),
            l if l.contains("/material?") => reply(201, &json!({ "materialId": ID })),
            l if l.ends_with("/state") && state.is_null() => {
                reply(404, &json!({ "error": "no_state" }))
            }
            l if l.ends_with("/state") => reply(200, &state),
            _ => (404, Vec::new()),
        })
    }

    fn run(&self, args: &[&str]) -> (Done<u8>, String) {
        let cli = Cli::try_parse_from(["tp-lab"].iter().chain(args)).unwrap();
        let mut out = Vec::new();
        let done = execute(&self.lab, cli, &mut out);
        (done, String::from_utf8(out).unwrap())
    }

    fn seen(&self, part: &str) -> usize {
        let seen = self.seen.lock().unwrap();
        seen.iter().filter(|l| l.contains(part)).count()
    }

    /// Runs a scenario with `steps`; the result and the report.
    fn scenario(&self, steps: &Value) -> (Done<u8>, String) {
        let scenario = json!({ "name": "deneme", "steps": steps });
        std::fs::write(self.dir.path().join("scenario.json"), scenario.to_string()).unwrap();
        let folder = self.dir.path().join("out");
        let (done, _) = self.run(&["run", "scenario.json", "-o", folder.to_str().unwrap()]);
        let report = std::fs::read_to_string(folder.join("report.md")).unwrap();
        (done, report)
    }
}

#[test]
fn only_hello_makes_a_key() {
    let home = tempfile::tempdir().unwrap();
    let boards = access(None, Some(home.path()), &Command::Boards);
    assert_eq!(boards.err(), Some(Failure::NoToken));
    assert_eq!(Failure::NoToken.exit_code(), 2);
    let hello = Command::Computer(Computer::Hello {
        name: "Okul".into(),
    });
    assert!(matches!(
        access(None, Some(home.path()), &hello),
        Ok(Access::Own(_))
    ));
    let found = access(None, Some(home.path()), &Command::Boards);
    assert!(matches!(found, Ok(Access::Own(_))));
}

#[test]
fn a_computer_is_let_in_by_its_code() {
    let home = tempfile::tempdir().unwrap();
    let own = Own::load_or_create(home.path()).unwrap();
    let (id, key) = (own.id.clone(), own.public_key());
    let given = Arc::new(Mutex::new(Value::Null));
    let kept = Arc::clone(&given);
    let lab = FakeLab::new(move |r| match r.line.split_once(' ') {
        Some(("GET", "/v1/lab/computers")) => reply(
            200,
            &json!([{ "id": id, "publicKey": key, "name": "Okul", "askedAt": 1_798_000_000,
                      "approvedAt": null, "lastSeenAt": null }]),
        ),
        Some(("PUT", path)) if path.ends_with(&id) => {
            *kept.lock().unwrap() = r.json();
            (204, Vec::new())
        }
        _ => (404, Vec::new()),
    });
    let (_, list) = lab.run(&["computer", "list"]);
    assert!(
        list.starts_with(&own.code()) && list.contains("onay=-"),
        "{list}"
    );
    assert!(lab.run(&["computer", "add", "AAAAA-AAAAA"]).0.is_err());
    assert_eq!(*given.lock().unwrap(), Value::Null);
    let add = || lab.run(&["computer", "add", &own.code().to_lowercase()]).0;
    // Without a board the other computer would have nothing to show.
    assert!(add().is_err());
    assert_eq!(*given.lock().unwrap(), Value::Null);
    let list = json!([{ "id": board_a(), "name": "Benim" }]);
    let path = lab.dir.path().join(".tahtapilot/tahtalar.json");
    save(&path, list.to_string().as_bytes()).unwrap();
    assert_eq!(add(), Ok(0));
    assert_eq!(given.lock().unwrap()["boards"], list);
}

#[test]
fn another_computer_is_not_told_this_ones_ssh_names() {
    let home = tempfile::tempdir().unwrap();
    assert_eq!(managed(Some(home.path())), Ok(json!([])));
    let list = json!([
        { "id": board_a(), "name": "Benim", "host": "tahta" },
        { "id": "", "name": "Eski", "host": "tahta" },
    ]);
    let path = home.path().join(".tahtapilot/tahtalar.json");
    save(&path, list.to_string().as_bytes()).unwrap();
    let told = json!([{ "id": board_a(), "name": "Benim" }]);
    assert_eq!(managed(Some(home.path())), Ok(told));
}

#[test]
fn an_unsigned_answer_is_not_believed() {
    let home = tempfile::tempdir().unwrap();
    let own = Own::load_or_create(home.path()).unwrap();
    let access = Access::Own(Box::new(own));
    let lab = Lab::new(&open_server(), access, PathBuf::new()).unwrap();
    let why = "lab response not signed by the server".to_owned();
    assert_eq!(lab.boards(), Err(Failure::Other(why)));
}

/// Says yes to everybody, as somebody on the way could.
fn open_server() -> String {
    let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
    let server = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while line != "\r\n" {
                line.clear();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
            }
            let _ = stream
                .write_all(b"HTTP/1.1 200 x\r\nContent-Length: 2\r\nConnection: close\r\n\r\n[]");
        }
    });
    server
}

#[test]
fn a_page_of_another_is_not_our_server() {
    let filter = open_server();
    assert!(client::reachable(&[filter.clone(), filter.clone()]).is_err());
    // A single address is taken as it is.
    assert_eq!(client::reachable(std::slice::from_ref(&filter)), Ok(filter));
}

#[test]
fn the_server_address_must_be_plain() {
    let new = |url| Lab::new(url, Access::Token(String::new()), PathBuf::new()).is_ok();
    assert!(new("https://example.test/"));
    for bad in [
        "ftp://example.test",
        "example.test",
        "https://user:secret@example.test",
        "https://example.test/?a=1",
    ] {
        assert!(!new(bad), "{bad}");
    }
}

#[test]
fn the_board_seen_last_is_chosen() {
    let f = FakeLab::answering(json!({ "version": "0.025" }), json!({}));
    let (done, out) = f.run(&["info"]);
    assert_eq!((done, out.as_str()), (Ok(0), "{\"version\":\"0.025\"}\n"));
    assert_eq!(f.seen(&format!("POST /v1/lab/boards/{}/", board_a())), 1);
    assert!(f.run(&["--board", "bbbbbbbb", "info"]).0.is_ok());
    assert_eq!(
        f.seen(&format!("POST /v1/lab/boards/{}/", "b".repeat(64))),
        1
    );
    let e = f.run(&["info", "--board", "dddddddd"]).0.unwrap_err();
    assert_eq!(e.to_string(), "board not found");
    assert!(f.run(&["info", "--board", "bbb"]).0.is_err());
    let (_, out) = f.run(&["boards"]);
    let row = "aaaaaaaa Room online=true version=0.025 polls=1\n";
    assert!(out.contains(row), "{out}");

    let asleep = FakeLab::new(|_| reply(200, &json!([{ "board": board_a() }])));
    let (done, _) = asleep.run(&["info"]);
    assert_eq!(done.unwrap_err().exit_code(), 3);
}

#[test]
fn root_ends_like_its_command() {
    let f = FakeLab::new(|r| match r.line.as_str() {
        "GET /v1/lab/boards" => boards(),
        l if l.ends_with("/commands") => {
            let want = json!({ "cmd": "ps -ef --json | grep -c x", "timeoutS": 120 });
            assert_eq!(r.json(), json!({ "kind": "root", "args": want }));
            reply(202, &json!({ "id": ID }))
        }
        _ => answer(
            "root",
            json!({ "data": { "exit": 3, "timedOut": false, "stdout": "out\n", "stderr": "err\n", "truncated": true, "ms": 5 } }),
        ),
    });
    let command = ["ps", "-ef", "--json", "|", "grep", "-c", "x"];
    for start in [
        &["root", "--timeout", "120", "--"][..],
        &["root", "--timeout", "120"],
    ] {
        let (done, out) = f.run(&[start, &command].concat());
        assert_eq!(done, Ok(3));
        assert_eq!(out, "out\nerr\n[çıktı kısaltıldı]\n");
    }
    for bad in [&["root"][..], &["root", "--timeout", "301", "id"]] {
        assert!(Cli::try_parse_from(["tp-lab"].iter().chain(bad)).is_err());
    }
}

#[test]
fn startup_reports_are_listed() {
    let f = FakeLab::new(|r| match r.line.as_str() {
        "GET /v1/lab/board-reports" => reply(
            200,
            &json!([
                {"receivedAt": 1_766_330_000_000_i64, "trusted": false, "report": {
                    "platform": "windows", "version": "0.48.22", "stage": "enrollment",
                    "code": "enrollment-retry", "settingsFile": false, "identityFile": true,
                    "receiptFile": false, "packagedDefaults": true}}
            ]),
        ),
        _ => (404, Vec::new()),
    });
    let (done, text) = f.run(&["reports"]);
    assert_eq!(done.unwrap(), 0);
    assert!(
        text.contains("0.48.22 enrollment/enrollment-retry"),
        "{text}"
    );
    assert!(text.contains("packagedDefaults=true"), "{text}");
    let (done, raw) = f.run(&["reports", "--json"]);
    assert_eq!(done.unwrap(), 0);
    assert!(raw.contains("\"trusted\":false"), "{raw}");
}

#[test]
fn answers_are_printed_for_reading() {
    let f = FakeLab::new(|r| match r.line.as_str() {
        "GET /v1/lab/boards" => boards(),
        l if l.ends_with("/commands") => {
            let kind = r.json()["kind"].as_str().unwrap().to_owned();
            // The kind travels in the id, so the answer can follow it.
            reply(202, &json!({ "id": format!("{kind:_<22}") }))
        }
        l => match l.rsplit('/').next().unwrap().split('_').next().unwrap() {
            "probe" => answer("probe", json!({ "data": { "b": 1, "a": [2] } })),
            "journal" => answer(
                "journal",
                json!({ "data": { "lines": ["bir \"iki\"", "üç"] } }),
            ),
            "logs" => answer("logs", json!({ "data": { "lines": [{ "msg": "x" }] } })),
            "intent" => answer("intent", json!({ "data": null })),
            _ => answer(
                "selftest",
                json!({ "status": "expired", "ok": null, "error": "timeout" }),
            ),
        },
    });
    let out = |args: &[&str]| f.run(args).1;
    let probe = "{\n  \"a\": [\n    2\n  ],\n  \"b\": 1\n}\n";
    assert_eq!(out(&["probe"]), probe);
    assert!(out(&["probe", "--json"]).contains("\"kind\":\"probe\""));
    assert_eq!(out(&["journal", "--lines", "5"]), "bir \"iki\"\nüç\n");
    assert_eq!(out(&["logs"]), "{\"msg\":\"x\"}\n");
    assert_eq!(out(&["intent", "screen.view", r#"{"live":false}"#]), "ok\n");
    let e = f.run(&["selftest"]).0.unwrap_err();
    assert_eq!((e.to_string().as_str(), e.exit_code()), ("timeout", 1));
    for bad in [&["logs", "--lines", "501"][..], &["intent", "a", "[]"]] {
        assert!(Cli::try_parse_from(["tp-lab"].iter().chain(bad)).is_err());
    }
}

#[test]
fn a_silent_board_is_named() {
    let f = FakeLab::new(|_| {
        sleep(Duration::from_millis(300));
        answer("info", json!({ "status": "queued" }))
    });
    let e = f.lab.wait(ID, Duration::from_millis(100)).unwrap_err();
    assert_eq!(e.to_string(), "board did not answer within 100ms");
}

#[test]
fn a_command_waits_through_the_queue() {
    let asked = Mutex::new(0);
    let f = FakeLab::new(move |_| {
        let mut asked = asked.lock().unwrap();
        *asked += 1;
        let status = ["queued", "delivered", "done"][*asked - 1];
        answer("info", json!({ "status": status }))
    });
    assert!(f.lab.wait(ID, Duration::from_secs(10)).is_ok());
    assert_eq!(f.seen("/commands/"), 3);
}

#[test]
fn pictures_and_files_go_both_ways() {
    let f = FakeLab::answering(json!({}), json!({}));
    let file = f.dir.path().join("new/shot.jpg");
    let (done, out) = f.run(&["shot", "-o", file.to_str().unwrap()]);
    assert_eq!((done, out.trim()), (Ok(0), file.to_str().unwrap()));
    assert_eq!(std::fs::read(&file).unwrap(), JPEG);
    let (_, out) = f.run(&["shot"]);
    let named = Path::new(out.trim());
    let stem = named.file_stem().unwrap().to_str().unwrap();
    assert!(stem.starts_with("aaaaaaaa-2"), "{stem}");
    assert_eq!(named.extension().unwrap(), "jpg");

    let (done, out) = f.run(&["send", file.to_str().unwrap()]);
    assert_eq!((done, out.trim()), (Ok(0), ID));
    assert_eq!(f.seen("/material?ext=jpg"), 1);
    assert!(f.run(&["send", "missing.pdf"]).0.is_err());

    // The same picture twice is saved once, and the board is told to stop.
    let before = f.seen("POST ");
    let (done, out) = f.run(&["live", "--seconds", "1"]);
    assert_eq!((done, out.lines().count()), (Ok(0), 1));
    assert!(out.trim().ends_with("001.jpg"), "{out}");
    assert_eq!(f.seen("POST "), before + 2);
}

#[test]
fn the_field_summary_reads_in_turkish() {
    let body = json!({
        "board": board_a(), "from": 0, "to": 1_760_000_000_000_i64,
        "acks": { "count": 20, "p50": 100, "p95": 190, "max": 200, "byType": {} },
        "boardGaps": { "count": 1, "longestS": 42, "last": [{ "at": 1_760_000_000_000_i64, "s": 42 }] },
        "phoneReady": { "count": 20, "p50": 200, "p95": 380, "max": 400 },
        "selftests": [{ "at": 1, "ok": false, "failed": ["office", "media"] }],
    });
    let text = body.to_string();
    let f = FakeLab::new(move |r| match r.line.as_str() {
        "GET /v1/lab/boards" => boards(),
        l if l.ends_with("/field?hours=48") => reply(200, &body),
        _ => (404, Vec::new()),
    });
    let (_, out) = f.run(&["field", "--hours", "48"]);
    let want = "Onay: 20 adet, p50 100 ms, p95 190 ms, en çok 200 ms\n\
        Kopma: 1 kez, en uzun 42 sn\n\
        Telefon hazır: p95 380 ms\n\
        Öz sınama: 1 kez, son: kaldı (office,media)\n\
        2025-10-09 11:53 TRT  42 sn\n";
    assert_eq!(out, want);
    assert_eq!(f.run(&["field", "--hours", "48", "--json"]).1.trim(), text);
    let e = f.run(&["field"]).0.unwrap_err();
    assert_eq!(e.to_string(), "lab HTTP 404");
}

#[test]
fn a_scenario_writes_its_report() {
    let state = json!({ "scene": { "kind": "idle" }, "open": { "materialId": ID }, "focus": null });
    let f = FakeLab::answering(json!({ "version": "0.030" }), state);
    let (done, report) = f.scenario(&json!([
        { "do": "info" },
        { "do": "shot", "name": "görüntü" },
        { "do": "send", "generate": "pdf", "unique": true, "padToBytes": 5000 },
        { "do": "until", "path": "open.materialId", "equals": "$sent", "timeoutMs": 2000, "maxMs": 2000 },
        { "do": "expect", "path": "scene.kind", "equals": "idle" },
        { "do": "until", "path": "focus", "equals": null },
    ]));
    assert_eq!(done, Ok(0));
    for want in [
        "- Sürüm: 0.030",
        "| 6 | until | geçti |",
        "- 02-görüntü.jpg",
    ] {
        assert!(report.contains(want), "{want}: {report}");
    }
    assert!(f.dir.path().join("out/02-görüntü.jpg").is_file());
    assert_eq!(f.seen("/material?ext=pdf"), 1);
}

#[test]
fn a_failed_step_ends_the_scenario() {
    let logs = json!({ "lines": [{ "msg": "son kayıt" }] });
    let f = FakeLab::answering(logs, json!({ "scene": { "kind": "idle" } }));
    let (done, report) = f.scenario(&json!([
        { "do": "expect", "path": "scene.kind", "equals": "attention" },
        { "do": "send", "generate": "pdf" },
    ]));
    assert_eq!(done, Err(Failure::Other("expect_failed".to_owned())));
    assert!(
        report.contains("| 1 | expect | kaldı: expect_failed |"),
        "{report}"
    );
    assert!(
        report.contains("son kayıt") && !report.contains("| 2 |"),
        "{report}"
    );
    assert_eq!(f.seen("/material"), 0);
}

#[test]
fn waiting_for_a_state_ends_in_time() {
    let silent = FakeLab::answering(json!({}), Value::Null);
    let begun = Instant::now();
    let until = json!([{ "do": "until", "path": "scene.kind", "equals": "idle", "timeoutMs": 60 }]);
    assert_eq!(
        silent.scenario(&until).0.unwrap_err().to_string(),
        "timeout"
    );
    assert!(begun.elapsed() < Duration::from_secs(5));

    let slow = FakeLab::new(|r| {
        if r.line.ends_with("/state") {
            sleep(Duration::from_millis(50));
        }
        if r.line.ends_with("/boards") {
            return boards();
        }
        reply(200, &json!({ "scene": { "kind": "idle" } }))
    });
    let late = json!([{ "do": "until", "path": "scene.kind", "equals": "idle", "maxMs": 10 }]);
    let e = slow.scenario(&late).0.unwrap_err();
    assert_eq!(e.to_string(), "maxMs exceeded");
}

#[test]
fn a_repeat_counts_its_misses_and_goes_on() {
    for misses in [1, 2] {
        let asked = Mutex::new(0);
        let f = FakeLab::new(move |r| match r.line.as_str() {
            "GET /v1/lab/boards" => boards(),
            l if l.ends_with("/commands") => reply(202, &json!({ "id": ID })),
            l if l.ends_with("/state") => {
                let mut asked = asked.lock().unwrap();
                *asked += 1;
                if *asked <= misses {
                    reply(500, &json!({ "error": "test_failure" }))
                } else {
                    reply(200, &json!({ "scene": { "kind": "idle" } }))
                }
            }
            _ => answer("info", json!({})),
        });
        let until = json!([{ "do": "until", "path": "scene.kind", "equals": "idle" }]);
        let (done, report) = f.scenario(&json!([
            { "do": "repeat", "name": "deneme", "times": 3, "minPass": 2, "steps": until },
            { "do": "repeat", "name": "sonraki", "times": 1, "minPass": 1, "steps": until },
        ]));
        assert_eq!(done.is_ok(), misses == 1);
        assert_eq!(f.seen("/state"), 4);
        let row = format!("| deneme | {}/3 | 2 |", 3 - misses);
        assert!(report.contains(&row), "{report}");
        assert!(report.contains("| sonraki | 1/1 | 1 |"), "{report}");
    }
}
