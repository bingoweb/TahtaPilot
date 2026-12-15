#![expect(
    clippy::unused_async_trait_impl,
    clippy::unnecessary_wraps,
    reason = "the fakes answer at once and never fail"
)]

use std::assert_matches;
use std::path::PathBuf;
use std::sync::Mutex;

use tp_protocol::v2::Audio;

use super::*;
use crate::capture::Jpeg;
use crate::desk::Client;

#[derive(Default)]
struct FakeScreen {
    desk: Mutex<Desk>,
    calls: Mutex<Vec<String>>,
}

impl FakeScreen {
    fn call(&self, c: String) -> Result<(), String> {
        self.calls.lock().unwrap().push(c);
        Ok(())
    }
}

impl Screen for FakeScreen {
    fn desk(&self) -> Result<Desk, String> {
        Ok(self.desk.lock().unwrap().clone())
    }
    fn activate(&self, id: u32) -> Result<(), String> {
        self.call(format!("activate {id}"))
    }
    fn minimize(&self, id: u32) -> Result<(), String> {
        self.call(format!("minimize {id}"))
    }
    fn close(&self, id: u32) -> Result<(), String> {
        self.call(format!("close {id}"))
    }
    fn show_desktop(&self) -> Result<(), String> {
        self.call("desktop".into())
    }
    fn toggle_fullscreen(&self, id: u32) -> Result<(), String> {
        self.call(format!("fullscreen {id}"))
    }
    fn keys(&self, keysyms: &[u32]) -> Result<(), String> {
        self.call(format!("keys {keysyms:x?}"))
    }
    fn capture(&self, purpose: Purpose) -> Result<Jpeg, String> {
        let size = match purpose {
            Purpose::Frame => 10,
            Purpose::Shot => 100_000,
        };
        Ok(Jpeg {
            bytes: vec![0xFF; size],
            width: 960,
            height: 540,
        })
    }
}

#[derive(Default)]
struct FakePrograms {
    calls: Mutex<Vec<String>>,
    volume: Mutex<u8>,
}

impl FakePrograms {
    fn call(&self, c: String) {
        self.calls.lock().unwrap().push(c);
    }
}

impl Programs for FakePrograms {
    async fn open(&self, target: &str) -> Result<(), String> {
        self.call(format!("open {target}"));
        Ok(())
    }
    async fn default_for(&self, mime: &str) -> Option<String> {
        (mime == "application/pdf").then(|| "org.gnome.Evince.desktop".into())
    }
    async fn launch(&self, desktop: &Path) -> Result<(), String> {
        self.call(format!("launch {}", desktop.display()));
        Ok(())
    }
    async fn find_app(&self, id: &str) -> Option<PathBuf> {
        (id == "vlc").then(|| PathBuf::from("/usr/share/applications/vlc.desktop"))
    }
    async fn audio(&self) -> Option<Audio> {
        Some(Audio {
            volume: *self.volume.lock().unwrap(),
            muted: false,
        })
    }
    async fn set_volume(&self, percent: u8) -> Result<(), String> {
        *self.volume.lock().unwrap() = percent;
        Ok(())
    }
    async fn set_muted(&self, muted: bool) -> Result<(), String> {
        self.call(format!("muted {muted}"));
        Ok(())
    }
    async fn lock(&self) -> Result<(), String> {
        self.call("lock".into());
        Ok(())
    }
}

fn client(id: u32, class: &str) -> Client {
    Client {
        id,
        instance: class.to_lowercase(),
        class: class.into(),
        listed: true,
        minimized: false,
        fullscreen: false,
    }
}

struct Rig {
    screen: Arc<FakeScreen>,
    programs: Arc<FakePrograms>,
    agent: Agent<FakeScreen, FakePrograms>,
    out: mpsc::Receiver<FromAgent>,
}

fn rig() -> Rig {
    let screen = Arc::new(FakeScreen::default());
    *screen.desk.lock().unwrap() = Desk {
        clients: vec![client(0x10, "Evince"), client(0x20, "Google-chrome")],
        active: Some(0x10),
    };
    let programs = Arc::new(FakePrograms::default());
    let (tx, out) = mpsc::channel(256);
    let agent = Agent::new(screen.clone(), programs.clone(), tx);
    Rig {
        screen,
        programs,
        agent,
        out,
    }
}

async fn done(
    r: &mut Rig,
    id: &str,
    intent_type: &str,
    args: Value,
    path: Option<&str>,
) -> FromAgent {
    r.agent.do_intent(id.into(), intent_type, &args, path).await;
    r.out.recv().await.unwrap()
}

fn failed(message: &FromAgent) -> Option<&str> {
    match message {
        FromAgent::Done {
            ok: false, error, ..
        } => error.as_deref(),
        _ => None,
    }
}

#[tokio::test]
async fn a_file_opens_in_its_default_program() {
    let mut r = rig();
    let m = done(
        &mut r,
        "a",
        "file.open",
        json!({"materialId": "M".repeat(22)}),
        Some("/var/lib/tahtapilot/vault/x.pdf"),
    )
    .await;
    assert_matches!(
        m,
        FromAgent::Done {
            ok: true,
            kind: Some(ProgramKind::Pdf),
            ..
        },
        "{m:?}"
    );
    assert_eq!(
        r.programs.calls.lock().unwrap().as_slice(),
        ["open /var/lib/tahtapilot/vault/x.pdf"]
    );
    let m = done(
        &mut r,
        "b",
        "file.open",
        json!({"materialId": "M".repeat(22)}),
        Some("/v/y.pptx"),
    )
    .await;
    assert_matches!(
        m,
        FromAgent::Done {
            ok: true,
            kind: Some(ProgramKind::Slides),
            ..
        },
        "no default program: the extension decides"
    );
    let m = done(
        &mut r,
        "c",
        "file.open",
        json!({"materialId": "M".repeat(22)}),
        None,
    )
    .await;
    assert_eq!(failed(&m), Some("invalid_state"));
}

#[tokio::test]
async fn program_actions_follow_the_active_window() {
    let mut r = rig();
    done(&mut r, "a", "program.act", json!({"action": "next"}), None).await;
    done(&mut r, "b", "program.act", json!({"action": "close"}), None).await;
    r.screen.desk.lock().unwrap().active = Some(0x20);
    done(
        &mut r,
        "c",
        "program.act",
        json!({"action": "fullscreen"}),
        None,
    )
    .await;
    assert_eq!(
        r.screen.calls.lock().unwrap().as_slice(),
        [
            format!("keys {:x?}", [sym::PAGE_DOWN]),
            "close 16".into(),
            format!("keys {:x?}", [sym::F11]),
        ]
    );
    let m = done(&mut r, "d", "program.act", json!({"action": "play"}), None).await;
    assert_eq!(failed(&m), Some("invalid_state"), "a browser cannot play");
    r.screen.desk.lock().unwrap().active = None;
    let m = done(&mut r, "e", "program.act", json!({"action": "next"}), None).await;
    assert_eq!(failed(&m), Some("invalid_state"), "no active window");
}

#[tokio::test]
async fn only_listed_windows_are_touched() {
    let mut r = rig();
    let m = done(&mut r, "a", "window.close", json!({"id": "20"}), None).await;
    assert_matches!(m, FromAgent::Done { ok: true, .. });
    let m = done(&mut r, "b", "window.close", json!({"id": "99"}), None).await;
    assert_eq!(failed(&m), Some("invalid_state"));
    done(&mut r, "c", "window.minimize", json!({"id": "10"}), None).await;
    done(&mut r, "d", "window.focus", json!({"id": "10"}), None).await;
    done(&mut r, "e", "desktop.show", json!({}), None).await;
    assert_eq!(
        r.screen.calls.lock().unwrap().as_slice(),
        ["close 32", "minimize 16", "activate 16", "desktop"]
    );
    let m = done(&mut r, "f", "window.close", json!({"id": "ZZ"}), None).await;
    assert_eq!(failed(&m), Some("bad_args"));
}

#[tokio::test]
async fn audio_launch_and_lock() {
    let mut r = rig();
    let m = done(
        &mut r,
        "a",
        "audio.set",
        json!({"volume": 40, "muted": true}),
        None,
    )
    .await;
    assert_matches!(&m, FromAgent::Facts { facts } if facts["audio"]["volume"] == 40,
        "the new volume is reported first: {m:?}");
    assert_matches!(r.out.recv().await, Some(FromAgent::Done { ok: true, .. }));
    let m = done(&mut r, "b", "app.launch", json!({"app": "vlc"}), None).await;
    assert_matches!(m, FromAgent::Done { ok: true, .. });
    let m = done(&mut r, "c", "app.launch", json!({"app": "nemo"}), None).await;
    assert_eq!(failed(&m), Some("invalid_state"), "not installed");
    done(&mut r, "d", "screen.lock", json!({}), None).await;
    assert_eq!(
        r.programs.calls.lock().unwrap().as_slice(),
        [
            "muted true",
            "launch /usr/share/applications/vlc.desktop",
            "lock"
        ]
    );
}

#[tokio::test]
async fn system_notices_get_no_answer() {
    let mut r = rig();
    r.agent
        .do_intent(
            "s".into(),
            "system.controller",
            &json!({"name": "Ayşe", "since": "2026-12-16T09:00:00Z"}),
            None,
        )
        .await;
    assert!(r.out.try_recv().is_err());
}

#[tokio::test]
async fn facts_are_sent_only_when_they_change() {
    let mut r = rig();
    r.agent.report_desk().await;
    let Some(FromAgent::Facts { facts }) = r.out.recv().await else {
        panic!("first report")
    };
    assert_eq!(facts["focus"]["kind"], "pdf");
    assert_eq!(facts["windows"].as_array().unwrap().len(), 2);
    r.agent.report_desk().await;
    assert!(r.out.try_recv().is_err(), "nothing changed");
    r.screen.desk.lock().unwrap().active = Some(0x20);
    r.agent.report_desk().await;
    let Some(FromAgent::Facts { facts }) = r.out.recv().await else {
        panic!("focus moved")
    };
    assert_eq!(facts["focus"]["kind"], "browser");
    assert!(facts.get("windows").is_none());
}

#[tokio::test]
async fn open_clears_when_its_program_is_gone() {
    let mut r = rig();
    r.agent.report_desk().await;
    r.out.recv().await;
    r.agent.open = Some((ProgramKind::Slides, Instant::now() - OPEN_GRACE));
    r.agent.report_desk().await;
    let Some(FromAgent::Facts { facts }) = r.out.recv().await else {
        panic!("open cleared")
    };
    assert_eq!(facts, json!({"open": null}));
    r.agent.open = Some((ProgramKind::Pdf, Instant::now() - OPEN_GRACE));
    r.agent.report_desk().await;
    assert!(r.out.try_recv().is_err(), "the PDF window is still there");
}

#[tokio::test]
async fn frames_and_lab_shots() {
    let mut r = rig();
    done(&mut r, "a", "screen.view", json!({"live": false}), None).await;
    assert!(
        r.agent.frame_at.is_some_and(|t| t <= Instant::now()),
        "the view frame is due at once"
    );
    r.agent.frame();
    let Some(FromAgent::Frame { jpeg }) = r.out.recv().await else {
        panic!("a frame")
    };
    assert_eq!(jpeg, capture::base64(&[0xFF; 10]));
    r.agent.lab("L".repeat(22), LabKind::Shot);
    let mut seqs = Vec::new();
    loop {
        match r.out.recv().await.unwrap() {
            FromAgent::LabShot { seq, last, .. } => {
                seqs.push(seq);
                assert_eq!(last, seq == 2);
            }
            FromAgent::LabResult { ok, data, .. } => {
                assert!(ok);
                assert_eq!(data.unwrap()["bytes"], 100_000);
                break;
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(seqs, [0, 1, 2]);
    r.agent.lab("P".repeat(22), LabKind::Probe);
    assert_matches!(
        r.out.recv().await,
        Some(FromAgent::LabResult { ok: false, error: Some(e), .. }) if e == "unsupported"
    );
}

#[tokio::test]
async fn media_toggles_by_key_and_an_overlay_gives_way() {
    let mut r = rig();
    r.screen
        .desk
        .lock()
        .unwrap()
        .clients
        .push(client(0x30, "Celluloid"));
    r.screen.desk.lock().unwrap().active = Some(0x30);
    done(
        &mut r,
        "a",
        "program.act",
        json!({"action": "toggle"}),
        None,
    )
    .await;
    r.screen
        .desk
        .lock()
        .unwrap()
        .clients
        .push(client(0x40, "Pardus-pen"));
    r.screen.desk.lock().unwrap().active = Some(0x40);
    done(
        &mut r,
        "b",
        "program.act",
        json!({"action": "toggle"}),
        None,
    )
    .await;
    assert_eq!(
        r.screen.calls.lock().unwrap().as_slice(),
        [
            format!("keys {:x?}", [sym::SPACE]),
            "activate 48".into(),
            format!("keys {:x?}", [sym::SPACE]),
        ]
    );
    let m = done(&mut r, "c", "power.off", json!({}), None).await;
    assert_eq!(failed(&m), Some("invalid_state"), "no power before 5.5b");
}

#[tokio::test]
async fn one_frame_at_a_time() {
    let mut r = rig();
    r.agent.frame();
    r.agent.frame();
    assert_matches!(r.out.recv().await, Some(FromAgent::Frame { .. }));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(
        r.out.try_recv().is_err(),
        "the second call found one in flight"
    );
    r.agent.frame();
    assert_matches!(r.out.recv().await, Some(FromAgent::Frame { .. }));
}

/// The loop: a frame follows an action, live sends one a second until
/// `live-stop`, and the loop ends with the connection.
#[tokio::test]
async fn the_loop_sends_frames_after_actions_and_while_live() {
    let r = rig();
    let mut out = r.out;
    let (inbox, inbox_rx) = mpsc::channel(8);
    let (_desk, desk) = watch::channel(0);
    let (_audio, audio) = watch::channel(0);
    let task = tokio::spawn(r.agent.run(inbox_rx, Signals { desk, audio }));
    let do_line = |id: &str, t: &str, args: Value| ToAgent::Do {
        id: id.into(),
        intent_type: t.into(),
        args,
        path: None,
    };
    // The first facts.
    assert_matches!(out.recv().await, Some(FromAgent::Facts { .. }));
    assert_matches!(out.recv().await, Some(FromAgent::Facts { .. }));
    inbox
        .send(do_line("a", "program.act", json!({"action": "next"})))
        .await
        .unwrap();
    assert_matches!(out.recv().await, Some(FromAgent::Done { ok: true, .. }));
    let begun = Instant::now();
    assert_matches!(out.recv().await, Some(FromAgent::Frame { .. }));
    assert!(begun.elapsed() >= AFTER_ACTION / 2);
    inbox
        .send(do_line("b", "screen.view", json!({"live": true})))
        .await
        .unwrap();
    assert_matches!(out.recv().await, Some(FromAgent::Done { ok: true, .. }));
    for _ in 0..3 {
        assert_matches!(
            tokio::time::timeout(Duration::from_secs(2), out.recv()).await,
            Ok(Some(FromAgent::Frame { .. }))
        );
    }
    inbox.send(ToAgent::LiveStop {}).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    while out.try_recv().is_ok() {}
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(out.try_recv().is_err(), "live stopped");
    drop(inbox);
    tokio::time::timeout(Duration::from_secs(1), task)
        .await
        .unwrap()
        .unwrap();
}
