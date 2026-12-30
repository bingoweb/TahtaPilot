#![expect(
    clippy::unused_async_trait_impl,
    clippy::unnecessary_wraps,
    reason = "the fakes answer at once"
)]

use std::assert_matches;
use std::path::PathBuf;
use std::sync::Mutex;

use tp_protocol::v2::{Audio, Media, MediaStatus};

use super::*;
use crate::bus::Rights;
use crate::capture::Jpeg;

#[derive(Default)]
struct FakeScreen {
    desk: Mutex<Desk>,
    calls: Mutex<Vec<String>>,
    /// What the pairing window showed and when it went.
    window: Mutex<Vec<String>>,
    /// The window cannot be drawn.
    blind: Mutex<bool>,
    /// The number of the last drawing.
    drawing: Mutex<u64>,
    /// A finger is on the board.
    touched: Mutex<bool>,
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
    fn set_fullscreen(&self, id: u32, on: bool) -> Result<(), String> {
        self.call(format!("fullscreen {id} {on}"))
    }
    fn maximize(&self, id: u32) -> Result<(), String> {
        self.call(format!("maximize {id}"))
    }
    fn show_pairing(&self, picture: Picture) -> Result<u64, String> {
        if *self.blind.lock().unwrap() {
            return Err("unsupported_visual".into());
        }
        let page = match picture.page {
            Page::Preparing => "preparing".into(),
            Page::Qr => "qr".into(),
            Page::Code(d) => format!("code {}", String::from_utf8_lossy(&d)),
        };
        self.window.lock().unwrap().push(page);
        let mut drawing = self.drawing.lock().unwrap();
        *drawing += 1;
        Ok(*drawing)
    }
    fn raise_pairing(&self) {
        self.window.lock().unwrap().push("raised".into());
    }
    fn close_pairing(&self) {
        self.window.lock().unwrap().push("closed".into());
    }
    fn keys(&self, keysyms: &[u32]) -> Result<(), String> {
        self.call(format!("keys {keysyms:x?}"))
    }
    fn tap(&self, x: u16, y: u16) -> Result<bool, String> {
        if *self.touched.lock().unwrap() {
            return Ok(false);
        }
        self.call(format!("tap {x} {y}")).map(|()| true)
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
    /// Office files open in `ONLYOFFICE`.
    onlyoffice: Mutex<bool>,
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
    async fn arriving(&self, coming: &Path, whole: &Path, size: u64) -> Result<PathBuf, String> {
        if size == 0 {
            return Err("fuse: not there".into());
        }
        self.call(format!("{size} bytes in {}", coming.display()));
        let name = whole.file_name().unwrap().display();
        Ok(format!("/run/coming/{name}").into())
    }
    async fn default_for(&self, mime: &str) -> Option<String> {
        if *self.onlyoffice.lock().unwrap() && mime.contains("officedocument") {
            return Some("onlyoffice-desktopeditors.desktop".into());
        }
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

#[derive(Default)]
struct FakeBus {
    calls: Mutex<Vec<String>>,
    notes: Mutex<Vec<Note>>,
    next: Mutex<u32>,
    media: Mutex<Option<Media>>,
    player: Mutex<bool>,
    rights: Mutex<Rights>,
    mute: Mutex<bool>,
}

impl FakeBus {
    fn call(&self, c: String) {
        self.calls.lock().unwrap().push(c);
    }
    fn last_note(&self) -> Note {
        self.notes.lock().unwrap().last().cloned().unwrap()
    }
}

impl Bus for FakeBus {
    async fn notify(&self, note: Note) -> Result<u32, String> {
        if *self.mute.lock().unwrap() {
            return Err("no server".into());
        }
        let mut next = self.next.lock().unwrap();
        *next += 1;
        self.call(format!("notify {} {}", *next, note.summary));
        self.notes.lock().unwrap().push(note);
        Ok(*next)
    }
    async fn close(&self, note: u32) {
        self.call(format!("close {note}"));
    }
    async fn media(&self, pid: Option<u32>) -> Option<Media> {
        pid.and(self.media.lock().unwrap().clone())
    }
    async fn media_act(&self, action: Action, pid: Option<u32>) -> Result<(), String> {
        if !*self.player.lock().unwrap() {
            return Err(NO_PLAYER.into());
        }
        self.call(format!("media {action:?} {pid:?}"));
        Ok(())
    }
    async fn rights(&self) -> Rights {
        *self.rights.lock().unwrap()
    }
    async fn power(&self, action: PowerAction) -> Result<(), String> {
        self.call(format!("power {action:?}"));
        Ok(())
    }
}

fn client(id: u32, class: &str) -> Client {
    Client {
        id,
        instance: class.to_lowercase(),
        class: class.into(),
        role: WindowRole::Program,
        minimized: false,
        fullscreen: false,
        pid: Some(id + 1000),
        shows: None,
    }
}

struct Rig {
    screen: Arc<FakeScreen>,
    programs: Arc<FakePrograms>,
    bus: Arc<FakeBus>,
    agent: Agent<FakeScreen, FakePrograms, FakeBus>,
    out: mpsc::Receiver<FromAgent>,
}

fn rig() -> Rig {
    let screen = Arc::new(FakeScreen::default());
    *screen.desk.lock().unwrap() = Desk {
        clients: vec![client(0x10, "Evince"), client(0x20, "Google-chrome")],
        active: Some(0x10),
        ..Desk::default()
    };
    let programs = Arc::new(FakePrograms::default());
    let bus = Arc::new(FakeBus::default());
    let (tx, out) = mpsc::channel(256);
    let agent = Agent::new(screen.clone(), programs.clone(), bus.clone(), tx);
    Rig {
        screen,
        programs,
        bus,
        agent,
        out,
    }
}

/// What the loop listens to: the desk's sender, and the others, which keep it open.
fn signals() -> (Signals, watch::Sender<u64>, impl Sized) {
    let (moved, desk) = watch::channel(0);
    let (played, audio) = watch::channel(0);
    let (shown, media) = watch::channel(0);
    let (pressed, events) = mpsc::channel(8);
    let signals = Signals {
        desk,
        audio,
        media,
        events,
    };
    (signals, moved, (played, shown, pressed))
}

async fn done(
    r: &mut Rig,
    id: &str,
    intent_type: &str,
    args: Value,
    path: Option<&str>,
) -> FromAgent {
    r.agent
        .do_intent(id.into(), intent_type, &args, path.map(|path| (path, None)))
        .await;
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
async fn a_video_opens_while_it_is_still_coming() {
    let mut r = rig();
    for (size, want) in [(7, true), (0, false)] {
        let coming = "/v/.part/x".into();
        let message = ToAgent::Do {
            id: "a".into(),
            intent_type: "file.open".into(),
            args: json!({"materialId": "M".repeat(22)}),
            path: Some("/v/x.mp4".into()),
            arriving: Some(Arriving { coming, size }),
        };
        r.agent.handle(message).await;
        let answer = r.out.recv().await.unwrap();
        assert_matches!(answer, FromAgent::Done { ok, .. } if ok == want);
    }
    assert_eq!(
        r.programs.calls.lock().unwrap().as_slice(),
        ["7 bytes in /v/.part/x", "open /run/coming/x.mp4"]
    );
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
async fn a_tap_on_the_picture_clicks_unless_somebody_touches_the_board() {
    let mut r = rig();
    let place = json!({"x": 4200, "y": 9999});
    let m = done(&mut r, "a", "screen.tap", place.clone(), None).await;
    assert_matches!(m, FromAgent::Done { ok: true, .. });
    assert!(r.agent.frame_at.is_some(), "the phone sees what came of it");
    *r.screen.touched.lock().unwrap() = true;
    let m = done(&mut r, "b", "screen.tap", place, None).await;
    assert_eq!(failed(&m), Some("invalid_state"));
    assert_eq!(*r.screen.calls.lock().unwrap(), ["tap 4200 9999"]);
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

/// `ONLYOFFICE` as it calls itself on the board.
fn onlyoffice(id: u32) -> Client {
    Client {
        instance: "DesktopEditors".into(),
        ..client(id, "ONLYOFFICE")
    }
}

#[tokio::test]
async fn an_onlyoffice_window_is_what_was_sent_to_it() {
    let mut r = rig();
    *r.programs.onlyoffice.lock().unwrap() = true;
    let show = |r: &Rig, clients: Vec<Client>| {
        let mut desk = r.screen.desk.lock().unwrap();
        desk.active = clients.last().map(|c| c.id);
        desk.clients = clients;
    };
    let args = || json!({"materialId": "M".repeat(22)});
    let kind = async |r: &mut Rig| {
        r.agent.sent = Sent::default();
        r.agent.report_desk().await;
        match r.out.recv().await {
            Some(FromAgent::Facts { facts }) => facts["focus"]["kind"].clone(),
            other => panic!("no facts: {other:?}"),
        }
    };

    show(&r, vec![onlyoffice(0x40)]);
    assert_eq!(kind(&mut r).await, "slides", "opened on the board");
    for (file, want) in [
        ("/v/a.docx", ProgramKind::Document),
        ("/v/b.xlsx", ProgramKind::Sheet),
        ("/v/c.pptx", ProgramKind::Slides),
        ("/v/a.docx", ProgramKind::Document),
    ] {
        let m = done(&mut r, "a", "file.open", args(), Some(file)).await;
        assert_matches!(m, FromAgent::Done { ok: true, kind: Some(k), .. } if k == want);
        assert_eq!(kind(&mut r).await, json!(want), "{file}");
    }

    let calls = |r: &Rig| std::mem::take(&mut *r.screen.calls.lock().unwrap());
    calls(&r);
    for action in ["zoomIn", "fullscreen"] {
        let m = done(&mut r, "z", "program.act", json!({"action": action}), None).await;
        assert_eq!(failed(&m), None, "{action}");
    }
    let zoom = [kind::sym::CONTROL, kind::sym::KP_ADD];
    let want = [format!("keys {zoom:x?}"), "fullscreen 64 true".into()];
    assert_eq!(calls(&r), want, "no keys that write into the document");

    // A PDF beside it opens in its own program and changes nothing here.
    done(&mut r, "a", "file.open", args(), Some("/v/x.pdf")).await;
    assert_eq!(kind(&mut r).await, "document");

    show(&r, vec![client(0x10, "Evince")]);
    assert_eq!(kind(&mut r).await, "pdf");
    show(&r, vec![client(0x10, "Evince"), onlyoffice(0x41)]);
    assert_eq!(kind(&mut r).await, "slides", "closed, then opened by hand");
}

#[tokio::test]
async fn a_document_fills_the_screen_in_a_new_onlyoffice_window() {
    let mut r = rig();
    *r.programs.onlyoffice.lock().unwrap() = true;
    let open = json!({"materialId": "M".repeat(22)});
    done(&mut r, "a", "file.open", open, Some("/v/a.docx")).await;
    // Its window is not there yet: what was sent is not forgotten, but not
    // for ever.
    r.agent.report_desk().await;
    let sent = r.agent.office.take();
    r.agent.office = Some(Office {
        kind: ProgramKind::Document,
        at: Instant::now() - OFFICE_STARTS,
        seen: false,
    });
    r.agent.report_desk().await;
    assert!(r.agent.office.is_none());
    r.agent.office = sent;
    r.screen.desk.lock().unwrap().clients.push(onlyoffice(0x40));
    r.agent.report_desk().await;
    assert_eq!(
        *r.screen.calls.lock().unwrap(),
        ["maximize 64", "activate 64"]
    );
}

#[tokio::test]
async fn open_clears_when_its_program_is_gone() {
    let mut r = rig();
    r.agent.report_desk().await;
    r.out.recv().await;
    let long_ago = |kind| OpenFile {
        at: Instant::now() - OPEN_GRACE,
        ..OpenFile::new(kind)
    };
    r.agent.open = Some(long_ago(ProgramKind::Slides));
    r.agent.report_desk().await;
    assert!(r.out.try_recv().is_err(), "a moment without a window");
    r.agent.open.as_mut().unwrap().gone = Some(Instant::now() - GONE_AFTER);
    r.agent.report_desk().await;
    let Some(FromAgent::Facts { facts }) = r.out.recv().await else {
        panic!("open cleared")
    };
    assert_eq!(facts, json!({"open": null}));
    r.agent.open = Some(long_ago(ProgramKind::Pdf));
    r.agent.report_desk().await;
    assert!(r.out.try_recv().is_err(), "the PDF window is still there");
    // Closed soon after it opened: no need to wait for a window any more.
    r.agent.open.as_mut().unwrap().at = Instant::now();
    r.screen.desk.lock().unwrap().clients.remove(0);
    r.agent.report_desk().await;
    let open = r.agent.open.as_mut().unwrap();
    assert!(open.gone.is_some(), "its window went away");
    open.gone = Some(Instant::now() - GONE_AFTER);
    r.agent.report_desk().await;
    assert!(r.agent.open.is_none());
}

#[tokio::test]
async fn a_sent_file_fills_the_screen_and_comes_to_the_front() {
    let mut r = rig();
    let open = json!({"materialId": "M".repeat(22)});
    done(&mut r, "a", "file.open", open.clone(), Some("/v/x.pdf")).await;
    r.agent.report_desk().await;
    assert!(
        r.screen.calls.lock().unwrap().is_empty(),
        "the PDF that was open before stays as it is"
    );
    let push = |r: &Rig, id, class| {
        let mut desk = r.screen.desk.lock().unwrap();
        desk.clients.push(client(id, class));
    };
    push(&r, 0x30, "Pardus-pen");
    push(&r, 0x31, "Evince");
    r.agent.report_desk().await;
    let calls = || r.screen.calls.lock().unwrap().clone();
    assert_eq!(calls(), ["maximize 49", "activate 49"]);
    r.agent.report_desk().await;
    assert_eq!(calls().len(), 2, "once: the teacher may make it smaller");
    // The program of a text file is not known: its window is the new one.
    done(&mut r, "b", "file.open", open, Some("/v/x.txt")).await;
    push(&r, 0x3e, "Pardus-pen");
    push(&r, 0x3f, "Zenity");
    let last = |r: &Rig| r.screen.desk.lock().unwrap().clients.len() - 1;
    r.screen.desk.lock().unwrap().clients[5].role = WindowRole::Dialog;
    assert_eq!(last(&r), 5);
    r.agent.report_desk().await;
    assert_eq!(
        r.screen.calls.lock().unwrap().len(),
        2,
        "neither the pen nor a question"
    );
    push(&r, 0x40, "Xed");
    r.screen.desk.lock().unwrap().active = Some(0x40);
    r.agent.report_desk().await;
    let calls = r.screen.calls.lock().unwrap().clone();
    assert_eq!(calls[2..], ["maximize 64"], "already in front");
    let link = json!({"url": "https://www.eba.gov.tr/"});
    done(&mut r, "c", "link.open", link, None).await;
    push(&r, 0x50, "Google-chrome");
    r.agent.report_desk().await;
    let calls = r.screen.calls.lock().unwrap().clone();
    assert_eq!(calls[3..], ["maximize 80", "activate 80"]);
}

#[tokio::test]
async fn writer_and_unknown_programs_fill_the_screen_through_the_window_manager() {
    let mut r = rig();
    let act = json!({"action": "fullscreen"});
    {
        let mut desk = r.screen.desk.lock().unwrap();
        desk.clients.push(client(0x30, "libreoffice-writer"));
        desk.active = Some(0x30);
    }
    let begun = Instant::now();
    done(&mut r, "a", "program.act", act.clone(), None).await;
    assert!(
        begun.elapsed() >= REMAP_SETTLE,
        "its window comes back first"
    );
    r.screen.desk.lock().unwrap().clients[2].fullscreen = true;
    done(&mut r, "b", "program.act", act.clone(), None).await;
    r.screen.desk.lock().unwrap().clients[2] = client(0x30, "gnome-calculator");
    done(&mut r, "c", "program.act", act, None).await;
    let keys = format!("keys {:x?}", [sym::CONTROL, sym::SHIFT, sym::J]);
    assert_eq!(
        r.screen.calls.lock().unwrap().as_slice(),
        [
            keys.as_str(),
            "fullscreen 48 true",
            &keys,
            "fullscreen 48 false",
            "fullscreen 48 true"
        ]
    );
}

/// Quick presses share a frame, and the last press has its own.
#[tokio::test]
async fn the_last_press_is_on_a_frame() {
    let mut r = rig();
    let next = json!({"action": "next"});
    done(&mut r, "a", "program.act", next.clone(), None).await;
    let first = r.agent.frame_at.unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;
    done(&mut r, "b", "program.act", next, None).await;
    let last = r.agent.frame_last.unwrap();
    assert_eq!(r.agent.frame_at, Some(first));
    assert!(last > first);
    r.agent.due_frame(first);
    assert_eq!(
        r.agent.frame_at,
        Some(last),
        "the second press is not on it"
    );
    r.agent.due_frame(last);
    assert_eq!(r.agent.frame_at, Some(last), "one is still in flight");
    assert_matches!(r.out.recv().await, Some(FromAgent::Frame { .. }));
    while r.agent.framing.load(Ordering::Acquire) {
        tokio::task::yield_now().await;
    }
    r.agent.due_frame(last);
    assert_eq!((r.agent.frame_at, r.agent.frame_last), (None, None));
    assert_matches!(r.out.recv().await, Some(FromAgent::Frame { .. }));
}

#[tokio::test]
async fn a_program_that_comes_up_late_is_on_a_frame() {
    let mut r = rig();
    r.agent.report_desk().await;
    assert_eq!(r.agent.frame_at, None, "nobody asked");
    done(&mut r, "a", "app.launch", json!({"app": "vlc"}), None).await;
    (r.agent.frame_at, r.agent.frame_last) = (None, None);
    r.screen.desk.lock().unwrap().active = Some(0x20);
    r.agent.report_desk().await;
    assert!(r.agent.frame_at.is_some());
}

#[tokio::test]
async fn frames_and_lab_shots() {
    let mut r = rig();
    done(&mut r, "a", "screen.view", json!({"live": false}), None).await;
    assert!(
        r.agent.frame_at.is_some_and(|t| t <= Instant::now()),
        "the view frame is due at once"
    );
    assert_eq!(
        r.agent.frame_last, r.agent.frame_at,
        "and it is the only one"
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
    let probe = r.out.recv().await;
    if cfg!(unix) {
        assert_matches!(probe, Some(FromAgent::LabResult { ok: true, data: Some(d), .. })
            if d["session"].is_object());
    } else {
        assert_matches!(probe, Some(FromAgent::LabResult { ok: false, error: Some(e), .. })
            if e == "unsupported");
    }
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
    *r.bus.player.lock().unwrap() = true;
    done(&mut r, "c", "program.act", json!({"action": "next"}), None).await;
    assert_eq!(
        r.bus.calls.lock().unwrap().as_slice(),
        ["media Next Some(1048)"],
        "the player of the media window"
    );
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

/// What the loop does by itself: the player's place soon after a jump, and
/// `open` cleared once the program has been away for a while.
#[tokio::test]
async fn the_loop_follows_the_film_and_the_open_file() {
    let r = rig();
    {
        let mut desk = r.screen.desk.lock().unwrap();
        desk.clients.push(client(0x30, "Celluloid"));
        desk.active = Some(0x30);
    }
    let film = |at| {
        Some(Media {
            status: MediaStatus::Playing,
            position_ms: Some(at),
            length_ms: Some(90_000),
        })
    };
    *r.bus.media.lock().unwrap() = film(1000);
    let (bus, screen, mut out, mut agent) = (r.bus, r.screen, r.out, r.agent);
    agent.open = Some(OpenFile::new(ProgramKind::Media));
    let (inbox, inbox_rx) = mpsc::channel(8);
    let (mut signals, moved, _others) = signals();
    tokio::spawn(async move { agent.run(inbox_rx, &mut signals).await });
    let mut fact = async |name: &str| {
        let wait = async {
            loop {
                if let Some(FromAgent::Facts { facts }) = out.recv().await
                    && let Some(value) = facts.get(name)
                {
                    return value.clone();
                }
            }
        };
        // Well under the ten seconds of the regular reading.
        tokio::time::timeout(Duration::from_secs(5), wait)
            .await
            .unwrap_or_else(|_| panic!("no {name}"))
    };
    assert_eq!(fact("media").await["positionMs"], 1000);
    *bus.media.lock().unwrap() = film(11_000);
    let jump = ToAgent::Do {
        id: "a".into(),
        intent_type: "program.act".into(),
        args: json!({"action": "seekForward"}),
        path: None,
        arriving: None,
    };
    inbox.send(jump).await.unwrap();
    assert_eq!(fact("media").await["positionMs"], 11_000);
    screen.desk.lock().unwrap().clients.pop();
    moved.send_replace(1);
    assert_eq!(fact("open").await, Value::Null);
}

/// The loop: a frame follows an action, live sends one a second until
/// `live-stop`, and the loop ends with the connection.
#[tokio::test]
async fn the_loop_sends_frames_after_actions_and_while_live() {
    let r = rig();
    let mut out = r.out;
    let (inbox, inbox_rx) = mpsc::channel(8);
    let (mut signals, _moved, _others) = signals();
    let agent = r.agent;
    let task = tokio::spawn(async move { agent.run(inbox_rx, &mut signals).await });
    let do_line = |id: &str, t: &str, args: Value| ToAgent::Do {
        id: id.into(),
        intent_type: t.into(),
        args,
        path: None,
        arriving: None,
    };
    // The first facts: windows, audio, media, power.
    for _ in 0..4 {
        assert_matches!(out.recv().await, Some(FromAgent::Facts { .. }));
    }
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

async fn system(r: &mut Rig, t: &str, args: Value) {
    r.agent.do_intent("s".into(), t, &args, None).await;
}

#[tokio::test]
async fn pairing_shows_the_code_and_reddet_rejects() {
    let mut r = rig();
    let pairing = "P".repeat(22);
    system(
        &mut r,
        "system.approval",
        json!({"pairingId": pairing, "deviceName": "Ayşe <b>", "code": "4821"}),
    )
    .await;
    assert_matches!(r.out.try_recv(), Ok(FromAgent::PairShown { pairing_id }) if pairing_id == pairing);
    assert!(r.out.try_recv().is_err(), "system notices get no answer");
    assert_eq!(window(&r), ["code 4821"]);
    let note = r.bus.last_note();
    assert_eq!(
        note.body,
        "‘Ayşe <b>’ bağlanmak istiyor. Telefona şu kodu girin: 4821"
    );
    assert_eq!((note.actions[0], note.urgent), (("reject", "Reddet"), true));
    r.agent
        .on_event(BusEvent::Action {
            note: 1,
            key: "reject".into(),
        })
        .await;
    assert_matches!(r.out.recv().await, Some(FromAgent::PairReject { pairing_id }) if pairing_id == pairing);
    assert!(r.agent.notes.is_empty());
    assert_eq!(window(&r), ["code 4821", "closed"]);
    // An approval closes that pairing's notification and says so.
    system(
        &mut r,
        "system.approval",
        json!({"pairingId": pairing, "deviceName": "Ali", "code": "1111"}),
    )
    .await;
    system(
        &mut r,
        "system.approval",
        json!({"pairingId": pairing, "outcome": "approved"}),
    )
    .await;
    assert_eq!(
        r.bus.calls.lock().unwrap().as_slice(),
        [
            "notify 1 Telefon bağlanmak istiyor",
            "close 1",
            "notify 2 Telefon bağlanmak istiyor",
            "close 2",
            "notify 3 Telefon bağlandı",
        ]
    );
    assert_eq!(
        r.bus.last_note().body,
        "‘Ali’ artık bu tahtayı yönetebilir."
    );
    assert_eq!(window(&r), ["code 4821", "closed", "code 1111", "closed"]);
}

#[tokio::test]
async fn a_pairing_notification_closes_after_five_minutes() {
    let mut r = rig();
    system(
        &mut r,
        "system.approval",
        json!({"pairingId": "P".repeat(22), "deviceName": "Ali", "code": "1111"}),
    )
    .await;
    r.agent.timers(Instant::now() + APPROVAL_FOR).await;
    assert_eq!(r.bus.calls.lock().unwrap().last().unwrap(), "close 1");
    assert!(r.agent.notes.is_empty());
}

#[tokio::test]
async fn the_controller_badge_ends_the_lease() {
    let mut r = rig();
    system(
        &mut r,
        "system.controller",
        json!({"name": "Ayşe", "since": "2026-12-16T09:00:00Z"}),
    )
    .await;
    system(
        &mut r,
        "system.controller",
        json!({"name": "Can", "since": "2026-12-16T09:05:00Z"}),
    )
    .await;
    let note = r.bus.last_note();
    assert_eq!(
        (note.replaces, note.body.as_str()),
        (1, "‘Can’ bu tahtayı yönetiyor.")
    );
    r.agent
        .on_event(BusEvent::Action {
            note: 2,
            key: "release".into(),
        })
        .await;
    assert_matches!(r.out.recv().await, Some(FromAgent::ReleaseRequest {}));
    system(&mut r, "system.controller", json!({"name": null})).await;
    r.agent.on_event(BusEvent::Menu(Menu::Release)).await;
    assert_matches!(r.out.recv().await, Some(FromAgent::ReleaseRequest {}));
}

#[tokio::test]
async fn forgetting_asks_first() {
    let mut r = rig();
    r.agent.on_event(BusEvent::Menu(Menu::Forget)).await;
    assert!(r.out.try_recv().is_err(), "nothing before the answer");
    assert!(
        r.bus.last_note().body.contains("eşleştirmeniz gerekir"),
        "the teacher is addressed with siz"
    );
    r.agent
        .on_event(BusEvent::Action {
            note: 1,
            key: "keep".into(),
        })
        .await;
    assert!(r.out.try_recv().is_err(), "Vazgeç");
    r.agent.on_event(BusEvent::Menu(Menu::Forget)).await;
    r.agent
        .on_event(BusEvent::Action {
            note: 2,
            key: "forget".into(),
        })
        .await;
    assert_matches!(r.out.recv().await, Some(FromAgent::ForgetRequest {}));
    r.agent.handle(ToAgent::ForgetDone {}).await;
    assert_eq!(r.bus.last_note().summary, "Telefonlar unutuldu");
    // A press on a notification of an earlier connection does nothing.
    r.agent
        .on_event(BusEvent::Action {
            note: 77,
            key: "forget".into(),
        })
        .await;
    assert!(r.out.try_recv().is_err());
}

fn window(r: &Rig) -> Vec<String> {
    r.screen.window.lock().unwrap().clone()
}

/// The number of what the window shows now.
fn drawing(r: &Rig) -> u64 {
    *r.screen.drawing.lock().unwrap()
}

fn invite(n: u8) -> ToAgent {
    ToAgent::Invite {
        url: format!("https://tahtapilot.example/i/{n}"),
        expires_at: 1,
    }
}

async fn connect_press(r: &mut Rig) {
    r.agent.on_event(BusEvent::Menu(Menu::Connect)).await;
    assert_matches!(r.out.try_recv(), Ok(FromAgent::InviteRequest {}));
}

#[tokio::test]
async fn the_window_opens_at_once_and_waits_for_its_code() {
    let mut r = rig();
    connect_press(&mut r).await;
    assert_eq!(window(&r), ["preparing"]);
    // No answer: it says so and asks again, until its time is up.
    r.agent.handle(ToAgent::InviteError {}).await;
    r.agent.timers(Instant::now() + INVITE_RETRY).await;
    assert_matches!(r.out.try_recv(), Ok(FromAgent::InviteRequest {}));
    r.agent.handle(invite(1)).await;
    assert_eq!(window(&r), ["preparing", "qr"]);
    // An error for a second code leaves the first one up.
    connect_press(&mut r).await;
    assert_eq!(window(&r).last().unwrap(), "raised");
    r.agent.handle(ToAgent::InviteError {}).await;
    r.agent.timers(Instant::now() + INVITE_PATIENCE).await;
    assert_matches!(r.out.try_recv(), Ok(FromAgent::InviteRequest {}));
    r.agent.timers(Instant::now() + QR_FOR).await;
    assert_eq!(window(&r).last().unwrap(), "closed");
    assert_eq!(r.bus.last_note().summary, "Bağlantı kodunun süresi doldu");
    r.agent.handle(invite(2)).await;
    assert_eq!(window(&r).len(), 4, "an unasked invite is dropped");
}

#[tokio::test]
async fn a_code_that_never_comes_is_said_plainly() {
    let mut r = rig();
    connect_press(&mut r).await;
    r.agent.handle(ToAgent::InviteError {}).await;
    r.agent.timers(Instant::now() + QR_FOR).await;
    assert_eq!(window(&r), ["preparing", "closed"]);
    assert_eq!(r.bus.last_note().summary, "Bağlantı kodu alınamadı");
}

#[tokio::test]
async fn a_window_closed_by_hand_opens_again() {
    let mut r = rig();
    for _ in 0..2 {
        connect_press(&mut r).await;
        r.agent.handle(invite(1)).await;
        let closed = BusEvent::WindowClosed(drawing(&r));
        r.agent.on_event(closed).await;
        r.agent.handle(invite(2)).await;
    }
    assert_eq!(window(&r), ["preparing", "qr", "preparing", "qr"]);
    assert!(r.out.try_recv().is_err(), "closing rejects nothing");
}

#[tokio::test]
async fn reddet_on_the_window_rejects_the_pairing() {
    let mut r = rig();
    let pairing = "P".repeat(22);
    system(
        &mut r,
        "system.approval",
        json!({"pairingId": pairing, "deviceName": "Ali", "code": "0427"}),
    )
    .await;
    assert_matches!(r.out.try_recv(), Ok(FromAgent::PairShown { .. }));
    let tapped = BusEvent::WindowReject(drawing(&r));
    r.agent.on_event(tapped).await;
    assert_matches!(r.out.try_recv(), Ok(FromAgent::PairReject { pairing_id }) if pairing_id == pairing);
    assert_eq!(window(&r), ["code 0427", "closed"]);
    assert!(r.agent.notes.is_empty());
}

#[tokio::test]
async fn the_phone_hears_shown_only_when_the_code_is_up() {
    let mut r = rig();
    *r.screen.blind.lock().unwrap() = true;
    *r.bus.mute.lock().unwrap() = true;
    let args = json!({"pairingId": "P".repeat(22), "deviceName": "Ali", "code": "1111"});
    system(&mut r, "system.approval", args.clone()).await;
    assert!(r.out.try_recv().is_err(), "nobody saw it");
    *r.bus.mute.lock().unwrap() = false;
    system(&mut r, "system.approval", args).await;
    assert_matches!(r.out.try_recv(), Ok(FromAgent::PairShown { .. }));
}

#[tokio::test]
async fn a_known_phone_takes_the_qr() {
    let mut r = rig();
    connect_press(&mut r).await;
    r.agent.handle(invite(1)).await;
    // Another pairing's end leaves the QR alone.
    let close = |outcome: &str| json!({"pairingId": "K".repeat(22), "outcome": outcome});
    system(&mut r, "system.approval", close("expired")).await;
    assert_eq!(window(&r), ["preparing", "qr"]);
    system(&mut r, "system.approval", close("approved")).await;
    assert_eq!(window(&r), ["preparing", "qr", "closed"]);
    assert_eq!(
        r.bus.last_note().body,
        "Telefon artık bu tahtayı yönetebilir."
    );
}

#[tokio::test]
async fn what_was_done_to_an_older_page_is_ignored() {
    let mut r = rig();
    connect_press(&mut r).await;
    r.agent.handle(invite(1)).await;
    let old = drawing(&r);
    let args = json!({"pairingId": "P".repeat(22), "deviceName": "Ali", "code": "1111"});
    system(&mut r, "system.approval", args).await;
    assert_matches!(r.out.try_recv(), Ok(FromAgent::PairShown { .. }));
    // The QR was closed, or "Reddet" tapped, just before the digits came.
    r.agent.on_event(BusEvent::WindowClosed(old)).await;
    r.agent.on_event(BusEvent::WindowReject(old)).await;
    assert!(r.out.try_recv().is_err());
    let tapped = BusEvent::WindowReject(drawing(&r));
    r.agent.on_event(tapped).await;
    assert_matches!(r.out.try_recv(), Ok(FromAgent::PairReject { .. }));
}

#[tokio::test]
async fn forgetting_the_phones_takes_the_digits_away() {
    let mut r = rig();
    let args = json!({"pairingId": "P".repeat(22), "deviceName": "Ali", "code": "1111"});
    system(&mut r, "system.approval", args).await;
    r.agent.handle(ToAgent::ForgetDone {}).await;
    assert_eq!(window(&r), ["code 1111", "closed"]);
    assert_eq!(r.agent.notes.len(), 0);
}

#[tokio::test]
async fn the_greeting_offers_the_qr_once() {
    let mut r = rig();
    r.agent = r.agent.greeting(Arc::new(AtomicBool::new(true)));
    let welcome = |enrolled| ToAgent::Welcome {
        version: "1".into(),
        board_name: "5-A".into(),
        enrolled,
    };
    r.agent.handle(welcome(false)).await;
    assert!(r.bus.notes.lock().unwrap().is_empty(), "not enrolled yet");
    r.agent.handle(welcome(true)).await;
    r.agent.handle(welcome(true)).await;
    assert_eq!(r.bus.notes.lock().unwrap().len(), 1);
    assert_eq!(r.bus.last_note().actions, [("qr", "QR’ı göster")]);
    r.agent
        .on_event(BusEvent::Action {
            note: 1,
            key: "qr".into(),
        })
        .await;
    assert_matches!(r.out.recv().await, Some(FromAgent::InviteRequest {}));
}

#[tokio::test]
async fn power_counts_down_and_can_be_cancelled() {
    let mut r = rig();
    let m = done(&mut r, "a", "power.off", json!({}), None).await;
    assert_eq!(
        failed(&m),
        Some("invalid_state"),
        "logind does not allow it"
    );
    *r.bus.rights.lock().unwrap() = Rights {
        power_off: true,
        reboot: true,
    };
    r.agent.report_power().await;
    assert_matches!(r.out.recv().await, Some(FromAgent::Facts { facts })
        if facts["power"] == json!({"canPowerOff": true, "canReboot": true, "pending": null}));
    r.agent
        .do_intent("b".into(), "power.reboot", &json!({}), None)
        .await;
    let Some(FromAgent::Facts { facts }) = r.out.recv().await else {
        panic!("pending")
    };
    assert_eq!(facts["power"]["pending"]["action"], "reboot");
    let at = facts["power"]["pending"]["at"].as_u64().unwrap();
    assert!(at > epoch_ms() + 25_000 && at <= epoch_ms() + 30_000);
    assert_matches!(r.out.recv().await, Some(FromAgent::Done { ok: true, .. }));
    let note = r.bus.last_note();
    assert_eq!((note.actions[0], note.timeout), (("cancel", "İptal"), None));
    let m = done(&mut r, "c", "power.off", json!({}), None).await;
    assert_eq!(failed(&m), Some("invalid_state"), "one countdown at a time");
    // "İptal" on the board stops it.
    r.agent
        .on_event(BusEvent::Action {
            note: 1,
            key: "cancel".into(),
        })
        .await;
    assert_matches!(r.out.recv().await, Some(FromAgent::Facts { facts })
        if facts["power"]["pending"].is_null());
    // The phone's power.cancel too; then the countdown runs out.
    done(&mut r, "d", "power.off", json!({}), None).await;
    r.out.recv().await;
    done(&mut r, "e", "power.cancel", json!({}), None).await;
    done(&mut r, "f", "power.off", json!({}), None).await;
    // Dismissing the notification is not "İptal".
    r.agent.on_event(BusEvent::Closed { note: 3 }).await;
    r.agent.timers(Instant::now() + COUNTDOWN).await;
    assert_eq!(
        r.bus.calls.lock().unwrap().as_slice(),
        [
            "notify 1 Tahta yeniden başlıyor",
            "close 1",
            "notify 2 Tahta kapanıyor",
            "close 2",
            "notify 3 Tahta kapanıyor",
            "power Off",
        ]
    );
}

#[tokio::test]
async fn media_facts_follow_the_player() {
    let mut r = rig();
    r.agent.report_media().await;
    assert_matches!(r.out.recv().await, Some(FromAgent::Facts { facts }) if facts == json!({"media": null}));
    r.screen
        .desk
        .lock()
        .unwrap()
        .clients
        .push(client(0x30, "Celluloid"));
    *r.bus.media.lock().unwrap() = Some(Media {
        status: MediaStatus::Playing,
        position_ms: Some(1000),
        length_ms: Some(60_000),
    });
    r.agent.report_media().await;
    assert_matches!(r.out.recv().await, Some(FromAgent::Facts { facts })
        if facts == json!({"media": {"status": "playing", "positionMs": 1000, "lengthMs": 60000}}));
    r.agent.report_media().await;
    assert!(r.out.try_recv().is_err());
}

#[tokio::test]
async fn leaving_closes_every_notification() {
    let r = rig();
    let mut agent = r.agent;
    agent
        .do_intent(
            "s".into(),
            "system.controller",
            &json!({"name": "Ayşe", "since": "2026-12-16T09:00:00Z"}),
            None,
        )
        .await;
    let (inbox, inbox_rx) = mpsc::channel(1);
    drop(inbox);
    let (mut signals, _moved, _others) = signals();
    agent.run(inbox_rx, &mut signals).await;
    assert_eq!(r.bus.calls.lock().unwrap().last().unwrap(), "close 1");
}

#[tokio::test]
async fn another_pairing_keeps_its_notification() {
    let mut r = rig();
    let (a, b) = ("A".repeat(22), "B".repeat(22));
    for (id, name) in [(&a, "Ali\n\u{202E}"), (&b, "Can")] {
        system(
            &mut r,
            "system.approval",
            json!({"pairingId": id, "deviceName": name, "code": "1234"}),
        )
        .await;
    }
    assert_eq!(
        r.bus.notes.lock().unwrap()[0].body,
        "‘Ali’ bağlanmak istiyor. Telefona şu kodu girin: 1234",
        "no control or direction characters"
    );
    system(
        &mut r,
        "system.approval",
        json!({"pairingId": a, "outcome": "rejected"}),
    )
    .await;
    assert_matches!(r.agent.notes.get(&2), Some(Role::Approval { pairing, .. }) if *pairing == b);
    assert_eq!(r.agent.notes.len(), 1);
}

#[tokio::test]
async fn no_countdown_without_a_notification() {
    let mut r = rig();
    *r.bus.rights.lock().unwrap() = Rights {
        power_off: true,
        reboot: true,
    };
    *r.bus.mute.lock().unwrap() = true;
    let m = done(&mut r, "a", "power.off", json!({}), None).await;
    assert_eq!(failed(&m), Some("notify_failed"));
    assert!(r.agent.pending.is_none());
}

#[tokio::test]
async fn the_countdown_shows_the_seconds_and_returns_when_dismissed() {
    let mut r = rig();
    *r.bus.rights.lock().unwrap() = Rights {
        power_off: true,
        reboot: true,
    };
    done(&mut r, "a", "power.off", json!({}), None).await;
    assert!(r.bus.last_note().body.contains("30 saniye"));
    let start = Instant::now();
    r.agent.timers(start + COUNTDOWN_STEP).await;
    let note = r.bus.last_note();
    assert_eq!(note.replaces, 1);
    assert!(note.body.contains("25 saniye"), "{}", note.body);
    r.agent.on_event(BusEvent::Closed { note: 2 }).await;
    r.agent.timers(start + 2 * COUNTDOWN_STEP).await;
    assert_eq!(
        r.bus.last_note().replaces,
        0,
        "a dismissed countdown comes back"
    );
    assert!(r.bus.last_note().body.contains("20 saniye"));
}

#[tokio::test]
async fn a_lost_connection_stops_the_countdown() {
    let r = rig();
    *r.bus.rights.lock().unwrap() = Rights {
        power_off: true,
        reboot: true,
    };
    let mut agent = r.agent;
    agent
        .do_intent("a".into(), "power.reboot", &json!({}), None)
        .await;
    let (inbox, inbox_rx) = mpsc::channel(1);
    drop(inbox);
    let (mut signals, _moved, _others) = signals();
    agent.run(inbox_rx, &mut signals).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    let calls = r.bus.calls.lock().unwrap().clone();
    assert_eq!(calls.last().unwrap(), "close 1");
    assert!(!calls.iter().any(|c| c.starts_with("power")));
}
