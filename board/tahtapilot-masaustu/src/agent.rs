//! The agent's work: carries out the service's `do` lines, reports the
//! facts it sees, sends screen frames and answers lab jobs
//! (docs/PROTOCOL.md §13, ADR 0020).

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;
use tp_protocol::agent::{Arriving, FromAgent, LabKind, ToAgent};
use tp_protocol::v2::{
    Action, Approval, Intent, Outcome, PendingPower, Power, PowerAction, ProgramKind, parse_intent,
};

use crate::bus::{Bus, BusEvent, Menu, NO_PLAYER, Note, clean};
use crate::capture::{self, Purpose};
use crate::desk::{Client, Desk, Screen, WindowRole};
use crate::kind::{self, Plan, sym};
use crate::poster::{self, Page, Picture};
use crate::programs::Programs;

/// A frame this long after an action shows its result (ADR 0020 §7).
pub const AFTER_ACTION: Duration = Duration::from_millis(600);
/// `screen.view {live: true}` sends a frame a second for this long.
pub const LIVE_FOR: Duration = Duration::from_secs(60);
/// A file's program has this long to show a window before `open` is
/// cleared for want of one.
pub const OPEN_GRACE: Duration = Duration::from_secs(15);
/// A program without a window for this long is closed. Writer and a
/// slideshow take theirs away for a moment when they fill the screen.
pub const GONE_AFTER: Duration = Duration::from_secs(2);
/// What a phone's action brings to the screen this late still gets a frame.
pub const RESULT_FOR: Duration = Duration::from_secs(20);
/// A program that has just shown its window has drawn its file by then.
pub const DRAWN_AFTER: Duration = Duration::from_secs(3);
/// The player's time to jump before its position is read.
pub const MEDIA_SETTLE: Duration = Duration::from_millis(500);
/// The window manager's time to move the focus before keys follow.
pub const FOCUS_SETTLE: Duration = Duration::from_millis(150);
/// `LibreOffice` takes its window away and shows a new one about 0.1 s after
/// the fullscreen keys; a state set before that is lost (measured 2026-12-23).
pub const REMAP_SETTLE: Duration = Duration::from_millis(500);
/// Facts are read again this often even without a change event.
pub const REFRESH: Duration = Duration::from_secs(10);
/// A pairing notification closes by itself after the pairing's lifetime.
pub const APPROVAL_FOR: Duration = Duration::from_mins(5);
/// The countdown before a shutdown or reboot (ADR 0020 §5).
pub const COUNTDOWN: Duration = Duration::from_secs(30);
/// "Telefonla bağlan" keeps the QR up this long; an invite lasts 5 minutes
/// (ADR 0052), so a code scanned at the end still has time for its name.
pub const QR_FOR: Duration = Duration::from_mins(3);
/// An invite that did not come is asked for again this soon after an error.
pub const INVITE_RETRY: Duration = Duration::from_secs(5);
/// And after no answer at all.
pub const INVITE_PATIENCE: Duration = Duration::from_secs(20);
/// The countdown notification shows the seconds left this often; it also
/// comes back if it was dismissed or lost.
pub const COUNTDOWN_STEP: Duration = Duration::from_secs(5);

/// Why a `do` failed; the service passes `bad_args` and `invalid_state` to
/// the phone and counts anything else as `internal`.
#[derive(Debug, PartialEq, Eq)]
enum Fail {
    BadArgs,
    InvalidState,
    Other(String),
}

impl Fail {
    fn code(&self) -> &str {
        match self {
            Self::BadArgs => "bad_args",
            Self::InvalidState => "invalid_state",
            Self::Other(e) => e,
        }
    }
}

impl From<String> for Fail {
    fn from(e: String) -> Self {
        Self::Other(e)
    }
}

/// The parts of the facts last sent; `None` until sent once.
#[derive(Default)]
struct Sent {
    focus: Option<Value>,
    windows: Option<Value>,
    audio: Option<Value>,
    media: Option<Value>,
    power: Option<Value>,
}

/// What a notification on the screen is for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Role {
    /// A phone wants to pair; "Reddet" drops it.
    Approval {
        pairing: String,
        device: String,
        until: Instant,
    },
    /// Who controls the board; "Denetimi bitir" ends the lease.
    Controller,
    /// "Telefonlar unutulsun mu?" with "Unut" and "Vazgeç".
    Forget,
    /// The shutdown countdown with "İptal".
    Power,
    /// The greeting with "QR'ı göster".
    Greeting,
}

/// A shutdown or reboot counting down.
struct Pending {
    action: PowerAction,
    deadline: Instant,
    /// When it runs, epoch ms, for the phone.
    at: u64,
    note: Option<u32>,
    /// When the notification shows the seconds left again.
    next_note: Instant,
}

/// The pairing window on the screen (ADR 0052).
struct Window {
    page: Page,
    /// The number of what it shows now.
    drawing: u64,
    /// The pairing whose digits the code page shows.
    pairing: Option<String>,
    until: Instant,
    /// When to ask for the invite again, while none has come.
    ask_again: Option<Instant>,
}

/// The file opened last.
struct OpenFile {
    kind: ProgramKind,
    at: Instant,
    /// Its program has had a window.
    seen: bool,
    /// Since when it has none.
    gone: Option<Instant>,
}

impl OpenFile {
    fn new(kind: ProgramKind) -> Self {
        Self {
            kind,
            at: Instant::now(),
            seen: false,
            gone: None,
        }
    }
}

/// The file that `ONLYOFFICE` was given last.
struct Office {
    kind: ProgramKind,
    at: Instant,
    /// Its window has been there.
    seen: bool,
}

/// Its first start on a slow board took 13 seconds; after this long without a
/// window none will come.
const OFFICE_STARTS: Duration = Duration::from_secs(90);

/// A vault file, and where its bytes are while it is not whole.
type VaultFile<'a> = (&'a str, Option<Arriving>);

/// A sent file's or link's new window, to be brought to the front and over
/// the whole screen: programs open as small as they were left (Evince on a
/// tenth of a 4K board, measured 2026-12-23).
struct Expected {
    /// `None`: a program this agent does not know.
    kind: Option<ProgramKind>,
    /// The windows that were there before.
    before: HashSet<u32>,
    until: Instant,
}

/// Change counters the watchers bump.
pub struct Signals {
    pub desk: watch::Receiver<u64>,
    pub audio: watch::Receiver<u64>,
    pub media: watch::Receiver<u64>,
    /// Notification buttons and menu shortcuts; outlives each connection.
    pub events: mpsc::Receiver<BusEvent>,
}

pub struct Agent<S: Screen, P: Programs, B: Bus> {
    screen: Arc<S>,
    programs: Arc<P>,
    bus: Arc<B>,
    out: mpsc::Sender<FromAgent>,
    notes: HashMap<u32, Role>,
    pending: Option<Pending>,
    window: Option<Window>,
    /// Greet once a session, on the first enrolled welcome; shared by the
    /// session's connections.
    greet: Option<Arc<AtomicBool>>,
    probing: Arc<AtomicBool>,
    sent: Sent,
    open: Option<OpenFile>,
    office: Option<Office>,
    expected: Option<Expected>,
    /// When the phone last did something.
    acted: Option<Instant>,
    media_at: Option<Instant>,
    live_until: Option<Instant>,
    /// The next frame, and the last one asked for: what happens between the
    /// two is on the last.
    frame_at: Option<Instant>,
    frame_last: Option<Instant>,
    framing: Arc<AtomicBool>,
}

impl<S: Screen, P: Programs, B: Bus> Agent<S, P, B> {
    pub fn new(
        screen: Arc<S>,
        programs: Arc<P>,
        bus: Arc<B>,
        out: mpsc::Sender<FromAgent>,
    ) -> Self {
        Self {
            screen,
            programs,
            bus,
            out,
            notes: HashMap::new(),
            pending: None,
            window: None,
            greet: None,
            probing: Arc::new(AtomicBool::new(false)),
            sent: Sent::default(),
            open: None,
            office: None,
            expected: None,
            acted: None,
            media_at: None,
            live_until: None,
            frame_at: None,
            frame_last: None,
            framing: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Shows the greeting with "QR'ı göster" when the service welcomes an
    /// enrolled board (the first connection of a session).
    #[must_use]
    pub fn greeting(mut self, pending: Arc<AtomicBool>) -> Self {
        self.greet = Some(pending);
        self
    }

    /// Works until the service's lines end (the connection closed).
    pub async fn run(mut self, mut inbox: mpsc::Receiver<ToAgent>, signals: &mut Signals) {
        self.report_desk().await;
        self.report_audio().await;
        self.report_media().await;
        self.report_power().await;
        let mut tick = tokio::time::interval(Duration::from_millis(250));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut refresh = tokio::time::interval_at(Instant::now() + REFRESH, REFRESH);
        let mut last_live = Instant::now();
        loop {
            tokio::select! {
                message = inbox.recv() => match message {
                    Some(m) => self.handle(m).await,
                    None => break,
                },
                Some(event) = signals.events.recv() => self.on_event(event).await,
                Ok(()) = signals.desk.changed() => self.report_desk().await,
                Ok(()) = signals.audio.changed() => self.report_audio().await,
                Ok(()) = signals.media.changed() => self.report_media().await,
                _ = refresh.tick() => {
                    self.report_desk().await;
                    self.report_audio().await;
                    self.report_media().await;
                    self.report_power().await;
                }
                _ = tick.tick() => {
                    let now = Instant::now();
                    self.timers(now).await;
                    self.due_frame(now);
                    if self.media_at.take_if(|at| now >= *at).is_some() {
                        self.report_media().await;
                    }
                    let gone = self.open.as_ref().and_then(|o| o.gone);
                    if gone.is_some_and(|since| now >= since + GONE_AFTER) {
                        self.report_desk().await;
                    }
                    match self.live_until {
                        Some(until) if now >= until => self.live_until = None,
                        Some(_) if now - last_live >= Duration::from_secs(1) => {
                            last_live = now;
                            self.frame();
                        }
                        _ => {}
                    }
                }
            }
        }
        // Without the service no countdown runs and no button works.
        self.close_window().await;
        for note in std::mem::take(&mut self.notes).into_keys() {
            self.bus.close(note).await;
        }
    }

    /// The deadlines of the countdown, the pairing notifications and window.
    async fn timers(&mut self, now: Instant) {
        if self.pending.as_ref().is_some_and(|p| now >= p.deadline) {
            self.run_power().await;
        } else if self.pending.as_ref().is_some_and(|p| now >= p.next_note) {
            self.countdown_note(now).await;
        }
        let expired: Vec<u32> = self
            .notes
            .iter()
            .filter(|(_, r)| matches!(r, Role::Approval { until, .. } if now >= *until))
            .map(|(id, _)| *id)
            .collect();
        for note in expired {
            self.close_note(note).await;
        }
        let Some(window) = &mut self.window else {
            return;
        };
        if now >= window.until {
            let page = window.page;
            self.close_window().await;
            let note = match page {
                Page::Qr => Note::info(
                    "Bağlantı kodunun süresi doldu",
                    "Yeni kod için menüden “Telefonla bağlan”a dokunun.",
                ),
                Page::Preparing => Note::info(
                    "Bağlantı kodu alınamadı",
                    "İnternet bağlantısını denetleyip yeniden deneyin.",
                ),
                // The pairing's notification expires with it.
                Page::Code(_) => return,
            };
            self.show(note, None).await;
        } else if window.ask_again.is_some_and(|at| now >= at) {
            window.ask_again = Some(now + INVITE_PATIENCE);
            self.send(FromAgent::InviteRequest {}).await;
        }
    }

    async fn close_window(&mut self) {
        if self.window.take().is_some()
            && let Err(e) = self
                .on_screen(|s| {
                    s.close_pairing();
                    Ok(())
                })
                .await
        {
            tracing::warn!(err = e.code(), "pairing window not closed");
        }
    }

    /// Draws `picture` in the pairing window; the drawing's number.
    async fn paint(&self, picture: Result<Picture, String>) -> Option<u64> {
        let shown = match picture {
            Ok(picture) => self
                .on_screen(move |s| s.show_pairing(picture))
                .await
                .map_err(|e| e.code().to_owned()),
            Err(e) => Err(e),
        };
        shown
            .inspect_err(|e| tracing::warn!(err = e, "pairing window not shown"))
            .ok()
    }

    async fn close_note(&mut self, note: u32) {
        self.notes.remove(&note);
        self.bus.close(note).await;
    }

    /// Shows a notification for `role`; a failure only reaches the log.
    async fn show(&mut self, note: Note, role: Option<Role>) -> Option<u32> {
        match self.bus.notify(note).await {
            Ok(id) => {
                if let Some(role) = role {
                    self.notes.insert(id, role);
                }
                Some(id)
            }
            Err(e) => {
                tracing::warn!(err = e, "notification not shown");
                None
            }
        }
    }

    fn note_of(&self, role: &Role) -> Option<u32> {
        self.notes
            .iter()
            .find(|(_, r)| std::mem::discriminant(*r) == std::mem::discriminant(role))
            .map(|(id, _)| *id)
    }

    async fn on_event(&mut self, event: BusEvent) {
        match event {
            BusEvent::Action { note, key } => {
                let Some(role) = self.notes.get(&note).cloned() else {
                    return;
                };
                match (role, key.as_str()) {
                    (Role::Approval { pairing, .. }, "reject") => self.reject(pairing).await,
                    (Role::Controller, "release") => {
                        self.close_note(note).await;
                        self.send(FromAgent::ReleaseRequest {}).await;
                    }
                    (Role::Forget, "forget") => {
                        self.close_note(note).await;
                        self.send(FromAgent::ForgetRequest {}).await;
                    }
                    (Role::Forget, "keep") => self.close_note(note).await,
                    (Role::Power, "cancel") => self.cancel_power().await,
                    (Role::Greeting, "qr") => {
                        self.close_note(note).await;
                        self.show_qr().await;
                    }
                    _ => {}
                }
            }
            BusEvent::Closed { note } => {
                // Dismissing the countdown is not "İptal": it runs on.
                if let Some(p) = &mut self.pending
                    && p.note == Some(note)
                {
                    p.note = None;
                }
                self.notes.remove(&note);
            }
            BusEvent::Menu(Menu::Connect) => self.show_qr().await,
            BusEvent::Menu(Menu::Forget) => {
                if let Some(old) = self.note_of(&Role::Forget) {
                    self.close_note(old).await;
                }
                let note = Note {
                    replaces: 0,
                    summary: "Telefonlar unutulsun mu?".into(),
                    body: "Bu tahtaya bağlı bütün telefonlar unutulur; onları yeniden \
                           eşleştirmeniz gerekir."
                        .into(),
                    actions: vec![("forget", "Unut"), ("keep", "Vazgeç")],
                    urgent: false,
                    timeout: Some(Duration::from_secs(30)),
                };
                self.show(note, Some(Role::Forget)).await;
            }
            BusEvent::Menu(Menu::Release) => self.send(FromAgent::ReleaseRequest {}).await,
            // Closing it rejects nothing: the notification still has the digits.
            BusEvent::WindowClosed(drawing) => {
                self.window.take_if(|w| w.drawing == drawing);
            }
            BusEvent::WindowReject(drawing) => {
                let pairing = self
                    .window
                    .as_ref()
                    .filter(|w| w.drawing == drawing)
                    .and_then(|w| w.pairing.clone());
                if let Some(pairing) = pairing {
                    self.reject(pairing).await;
                }
            }
        }
    }

    /// "Reddet", on the window or the notification: both go.
    async fn reject(&mut self, pairing: String) {
        if self
            .window
            .as_ref()
            .is_some_and(|w| w.pairing.as_ref() == Some(&pairing))
        {
            self.close_window().await;
        }
        if let Some(note) = self.approval_note(&pairing) {
            self.close_note(note).await;
        }
        self.send(FromAgent::PairReject {
            pairing_id: pairing,
        })
        .await;
    }

    /// "Telefonla bağlan": the window opens at once and the invite fills it.
    /// A second press brings it to the front and gives it more time.
    async fn show_qr(&mut self) {
        let now = Instant::now();
        match &mut self.window {
            Some(window) if !matches!(window.page, Page::Code(_)) => {
                window.until = now + QR_FOR;
                window.ask_again = Some(now + INVITE_PATIENCE);
                let raised = self.on_screen(|s| {
                    s.raise_pairing();
                    Ok(())
                });
                if let Err(e) = raised.await {
                    tracing::warn!(err = e.code(), "pairing window not raised");
                }
            }
            _ => {
                let Some(drawing) = self.paint(poster::preparing()).await else {
                    self.close_window().await;
                    self.not_shown().await;
                    return;
                };
                self.window = Some(Window {
                    drawing,
                    page: Page::Preparing,
                    pairing: None,
                    until: now + QR_FOR,
                    ask_again: Some(now + INVITE_PATIENCE),
                });
            }
        }
        self.send(FromAgent::InviteRequest {}).await;
    }

    async fn not_shown(&mut self) {
        let note = Note::info(
            "Bağlantı kodu gösterilemedi",
            "Menüden “Telefonla bağlan”ı yeniden deneyin.",
        );
        self.show(note, None).await;
    }

    async fn invite(&mut self, url: &str) {
        // Not asked for, closed meanwhile, or a phone is already typing.
        if !self
            .window
            .as_ref()
            .is_some_and(|w| !matches!(w.page, Page::Code(_)))
        {
            return;
        }
        let url = url.to_owned();
        let picture = tokio::task::spawn_blocking(move || poster::qr(&url))
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
        if let Some(drawing) = self.paint(picture).await {
            if let Some(window) = &mut self.window {
                window.drawing = drawing;
                window.page = Page::Qr;
                window.ask_again = None;
            }
        } else {
            self.close_window().await;
            self.not_shown().await;
        }
    }

    /// The digits, where the teacher looks, and in a notification that stays.
    /// Once one of them is up, the service tells the phone.
    async fn approve(&mut self, pairing: String, device: &str, code: &str) {
        let device = clean(device);
        let picture = poster::code(code);
        let page = picture.as_ref().map(|p| p.page).ok();
        let drawing = self.paint(picture).await;
        let painted = drawing.is_some();
        if let (Some(drawing), Some(page)) = (drawing, page) {
            self.window = Some(Window {
                drawing,
                page,
                pairing: Some(pairing.clone()),
                until: Instant::now() + APPROVAL_FOR,
                ask_again: None,
            });
        }
        let old = self.approval_note(&pairing);
        let note = Note {
            replaces: old.unwrap_or(0),
            summary: "Telefon bağlanmak istiyor".into(),
            body: format!("‘{device}’ bağlanmak istiyor. Telefona şu kodu girin: {code}"),
            actions: vec![("reject", "Reddet")],
            urgent: true,
            timeout: Some(APPROVAL_FOR),
        };
        if let Some(old) = old {
            self.notes.remove(&old);
        }
        let role = Role::Approval {
            pairing: pairing.clone(),
            device,
            until: Instant::now() + APPROVAL_FOR,
        };
        let noted = self.show(note, Some(role)).await.is_some();
        if painted || noted {
            self.send(FromAgent::PairShown {
                pairing_id: pairing,
            })
            .await;
        }
    }

    async fn decided(&mut self, pairing: &str, outcome: Outcome) {
        // A known phone needs no digits: its approval takes the QR.
        let ours = self.window.as_ref().is_some_and(|w| match &w.pairing {
            Some(shown) => shown == pairing,
            None => outcome == Outcome::Approved,
        });
        if ours {
            self.close_window().await;
        }
        let note = self.approval_note(pairing);
        let device = match note.and_then(|n| self.notes.get(&n)) {
            Some(Role::Approval { device, .. }) => format!("‘{device}’"),
            _ => "Telefon".into(),
        };
        if let Some(note) = note {
            self.close_note(note).await;
        }
        if outcome == Outcome::Approved && (ours || note.is_some()) {
            let body = format!("{device} artık bu tahtayı yönetebilir.");
            self.show(Note::info("Telefon bağlandı", &body), None).await;
        }
    }

    /// `system.*`: notifications only; the service waits for no answer.
    async fn system(&mut self, intent: Intent) {
        match intent {
            Intent::SystemController(Some(c)) => {
                let note = Note {
                    replaces: self.note_of(&Role::Controller).unwrap_or(0),
                    summary: "Tahta telefondan yönetiliyor".into(),
                    body: format!("‘{}’ bu tahtayı yönetiyor.", clean(&c.name)),
                    actions: vec![("release", "Denetimi bitir")],
                    urgent: false,
                    timeout: Some(Duration::from_secs(10)),
                };
                if let Some(old) = self.note_of(&Role::Controller) {
                    self.notes.remove(&old);
                }
                self.show(note, Some(Role::Controller)).await;
            }
            Intent::SystemController(None) => {
                if let Some(note) = self.note_of(&Role::Controller) {
                    self.close_note(note).await;
                }
            }
            Intent::SystemApproval(Approval::Open {
                pairing_id,
                device_name,
                code,
            }) => self.approve(pairing_id, &device_name, &code).await,
            Intent::SystemApproval(Approval::Close {
                pairing_id,
                outcome,
            }) => self.decided(&pairing_id, outcome).await,
            // The service shows the download in the state.
            _ => {}
        }
    }

    fn approval_note(&self, pairing_id: &str) -> Option<u32> {
        self.notes
            .iter()
            .find(|(_, r)| matches!(r, Role::Approval { pairing, .. } if pairing == pairing_id))
            .map(|(id, _)| *id)
    }

    /// Starts the countdown; the board shows it with "İptal".
    async fn power(&mut self, action: PowerAction) -> Result<(), Fail> {
        if self.pending.is_some() || !self.bus.rights().await.allows(action) {
            return Err(Fail::InvalidState);
        }
        let now = Instant::now();
        // Nobody at the board would see it coming: no notification, no
        // shutdown.
        let note = self
            .bus
            .notify(countdown(action, COUNTDOWN, 0))
            .await
            .map_err(|_| Fail::Other("notify_failed".into()))?;
        self.notes.insert(note, Role::Power);
        self.pending = Some(Pending {
            action,
            deadline: now + COUNTDOWN,
            at: epoch_ms() + u64::try_from(COUNTDOWN.as_millis()).unwrap_or(u64::MAX),
            note: Some(note),
            next_note: now + COUNTDOWN_STEP,
        });
        self.report_power().await;
        Ok(())
    }

    /// Shows the seconds left, replacing the last notification (or anew if
    /// it was dismissed).
    async fn countdown_note(&mut self, now: Instant) {
        let Some(p) = &mut self.pending else {
            return;
        };
        p.next_note = now + COUNTDOWN_STEP;
        let (action, old, left) = (p.action, p.note, p.deadline.saturating_duration_since(now));
        let note = countdown(action, left, old.unwrap_or(0));
        let id = self.bus.notify(note).await.ok();
        if let Some(old) = old {
            self.notes.remove(&old);
        }
        if let Some(id) = id {
            self.notes.insert(id, Role::Power);
        }
        if let Some(p) = &mut self.pending {
            p.note = id;
        }
    }

    async fn cancel_power(&mut self) {
        if let Some(p) = self.pending.take() {
            if let Some(note) = p.note {
                self.close_note(note).await;
            }
            self.report_power().await;
        }
    }

    async fn run_power(&mut self) {
        let Some(p) = self.pending.take() else {
            return;
        };
        if let Some(note) = p.note {
            self.close_note(note).await;
        }
        self.report_power().await;
        if let Err(e) = self.bus.power(p.action).await {
            tracing::warn!(err = e, "power action failed");
            self.show(
                match p.action {
                    PowerAction::Off => Note::info(
                        "Tahta kapatılamadı",
                        "Tahtayı kendi düğmesiyle kapatabilirsiniz.",
                    ),
                    PowerAction::Reboot => Note::info(
                        "Tahta yeniden başlatılamadı",
                        "Tahtayı kendi düğmesiyle kapatıp açabilirsiniz.",
                    ),
                },
                None,
            )
            .await;
        }
    }

    async fn send(&self, message: FromAgent) {
        let _ = self.out.send(message).await;
    }

    async fn handle(&mut self, message: ToAgent) {
        match message {
            ToAgent::Welcome {
                version, enrolled, ..
            } => {
                tracing::info!(version, enrolled, "service connected");
                if enrolled
                    && self
                        .greet
                        .as_ref()
                        .is_some_and(|g| g.swap(false, Ordering::AcqRel))
                {
                    let note = Note {
                        actions: vec![("qr", "QR’ı göster")],
                        ..Note::info(
                            "TahtaPilot hazır",
                            "Tahtayı telefonla yönetmek için “QR’ı göster”e dokunun ve kodu okutun.",
                        )
                    };
                    self.show(note, Some(Role::Greeting)).await;
                }
            }
            ToAgent::Do {
                id,
                intent_type,
                args,
                path,
                arriving,
            } => {
                let file = path.as_deref().map(|path| (path, arriving));
                self.do_intent(id, &intent_type, &args, file).await;
            }
            ToAgent::LiveStop {} => self.live_until = None,
            ToAgent::Lab { id, kind } => self.lab(id, kind),
            ToAgent::Invite { url, .. } => self.invite(&url).await,
            // A QR already up stays good; else the window says it waits and
            // asks again, until its time is up.
            ToAgent::InviteError {} => {
                if let Some(window) = &mut self.window
                    && window.page == Page::Preparing
                {
                    window.ask_again = Some(Instant::now() + INVITE_RETRY);
                }
            }
            ToAgent::ForgetDone {} => {
                // The server dropped the QR codes and what waited for digits.
                self.close_window().await;
                let waiting: Vec<u32> = self
                    .notes
                    .iter()
                    .filter(|(_, role)| matches!(role, Role::Approval { .. }))
                    .map(|(id, _)| *id)
                    .collect();
                for note in waiting {
                    self.close_note(note).await;
                }
                let note = Note::info(
                    "Telefonlar unutuldu",
                    "Bu tahtaya bağlı telefonlar artık tanınmıyor.",
                );
                self.show(note, None).await;
            }
            ToAgent::ForgetError {} => {
                let note = Note::info(
                    "Telefonlar unutulamadı",
                    "İnternet bağlantısını denetleyip yeniden deneyin.",
                );
                self.show(note, None).await;
            }
        }
    }

    async fn do_intent(
        &mut self,
        id: String,
        intent_type: &str,
        args: &Value,
        file: Option<VaultFile<'_>>,
    ) {
        let parsed = serde_json::value::to_raw_value(args)
            .ok()
            .and_then(|raw| parse_intent(intent_type, &raw).ok());
        if let Some(intent) = parsed.clone().filter(Intent::is_system) {
            self.system(intent).await;
            return;
        }
        // Looking changes nothing: its own picture is all it needs.
        let looks = matches!(parsed, Some(Intent::ScreenView { .. }));
        let result = match parsed {
            Some(intent) => self.act(intent, file).await,
            None => Err(Fail::BadArgs),
        };
        let done = match result {
            Ok(kind) => {
                if !looks {
                    let now = Instant::now();
                    self.acted = Some(now);
                    self.ask_frame(now + AFTER_ACTION);
                }
                FromAgent::Done {
                    id,
                    ok: true,
                    error: None,
                    kind,
                }
            }
            Err(fail) => {
                tracing::warn!(intent_type, err = fail.code(), "intent failed");
                FromAgent::Done {
                    id,
                    ok: false,
                    error: Some(fail.code().to_owned()),
                    kind: None,
                }
            }
        };
        self.send(done).await;
    }

    /// Runs a blocking screen call off the runtime.
    async fn on_screen<T: Send + 'static>(
        &self,
        call: impl FnOnce(&S) -> Result<T, String> + Send + 'static,
    ) -> Result<T, Fail> {
        let screen = self.screen.clone();
        tokio::task::spawn_blocking(move || call(&screen))
            .await
            .map_err(|e| Fail::Other(e.to_string()))?
            .map_err(Fail::Other)
    }

    async fn desk(&self) -> Result<Desk, Fail> {
        let mut desk = self.on_screen(Screen::desk).await?;
        let shows = self.office.as_ref().map(|o| o.kind);
        for office in desk.clients.iter_mut().filter(|c| c.is_onlyoffice()) {
            office.shows = shows;
        }
        Ok(desk)
    }

    /// Checks that `id` is a listed window: the phone touches no other.
    async fn listed(&self, id: u32) -> Result<(), Fail> {
        match self.desk().await?.listed(id) {
            Some(_) => Ok(()),
            None => Err(Fail::InvalidState),
        }
    }

    async fn act(
        &mut self,
        intent: Intent,
        file: Option<VaultFile<'_>>,
    ) -> Result<Option<ProgramKind>, Fail> {
        match intent {
            Intent::FileOpen { .. } => {
                let (path, arriving) = file.ok_or(Fail::InvalidState)?;
                let kind = self.open_file(path, arriving).await?;
                return Ok(Some(kind));
            }
            Intent::LinkOpen { url } => {
                self.expect(Some(ProgramKind::Browser)).await;
                self.programs.open(&url).await?;
            }
            Intent::ProgramAct { action } => self.program_act(action).await?,
            Intent::WindowFocus { id } => {
                self.listed(id).await?;
                self.on_screen(move |s| s.activate(id)).await?;
            }
            Intent::WindowMinimize { id } => {
                self.listed(id).await?;
                self.on_screen(move |s| s.minimize(id)).await?;
            }
            Intent::WindowClose { id } => {
                self.listed(id).await?;
                self.on_screen(move |s| s.close(id)).await?;
            }
            Intent::DesktopShow => self.on_screen(Screen::show_desktop).await?,
            Intent::AudioSet { volume, muted } => {
                if let Some(v) = volume {
                    self.programs.set_volume(v).await?;
                }
                if let Some(m) = muted {
                    self.programs.set_muted(m).await?;
                }
                self.report_audio().await;
            }
            Intent::ScreenLock => self.programs.lock().await?,
            Intent::AppLaunch { app } => {
                let desktop = self
                    .programs
                    .find_app(app)
                    .await
                    .ok_or(Fail::InvalidState)?;
                self.programs.launch(&desktop).await?;
            }
            Intent::ScreenView { live } => {
                self.live_until = live.then(|| Instant::now() + LIVE_FOR);
                // The frame goes at once, not after the action delay.
                self.ask_frame(Instant::now());
            }
            Intent::ScreenTap { x, y } => {
                if !self.on_screen(move |s| s.tap(x, y)).await? {
                    return Err(Fail::InvalidState);
                }
            }
            Intent::PowerOff => self.power(PowerAction::Off).await?,
            Intent::PowerReboot => self.power(PowerAction::Reboot).await?,
            Intent::PowerCancel => self.cancel_power().await,
            Intent::LeaseEnd
            | Intent::SystemController(_)
            | Intent::SystemIncoming(_)
            | Intent::SystemStream(_)
            | Intent::SystemFilm(_)
            | Intent::SystemFilmed(_)
            | Intent::SystemApproval(_) => return Err(Fail::InvalidState),
        }
        Ok(None)
    }

    async fn open_file(
        &mut self,
        path: &str,
        arriving: Option<Arriving>,
    ) -> Result<ProgramKind, Fail> {
        let ext = Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .ok_or(Fail::InvalidState)?
            .to_ascii_lowercase();
        let program = match kind::mime_of(&ext) {
            Some(mime) => self.programs.default_for(mime).await,
            None => None,
        };
        let onlyoffice = program.as_deref().is_some_and(kind::is_onlyoffice);
        let known = if onlyoffice {
            Some(kind::in_onlyoffice(&ext))
        } else {
            program.as_deref().and_then(kind::of_desktop_id)
        };
        let kind = known.unwrap_or_else(|| kind::of_extension(&ext));
        let path = match arriving {
            None => path.to_owned(),
            Some(Arriving { coming, size }) => {
                let (coming, whole) = (Path::new(&coming), Path::new(path));
                let path = self.programs.arriving(coming, whole, size).await?;
                path.to_string_lossy().into_owned()
            }
        };
        self.expect(known).await;
        self.programs.open(&path).await?;
        if onlyoffice {
            self.office = Some(Office {
                kind,
                at: Instant::now(),
                seen: false,
            });
        }
        self.open = Some(OpenFile::new(kind));
        Ok(kind)
    }

    /// The next new window of `kind` is to fill the screen.
    async fn expect(&mut self, kind: Option<ProgramKind>) {
        self.expected = self.desk().await.ok().map(|desk| Expected {
            kind,
            before: desk.clients.iter().map(|c| c.id).collect(),
            until: Instant::now() + OPEN_GRACE,
        });
    }

    /// Shows the expected window as large as the screen once it is there.
    async fn show_expected(&mut self, desk: &Desk) {
        self.expected.take_if(|e| Instant::now() >= e.until);
        let Some(expected) = &self.expected else {
            return;
        };
        let window = desk.clients.iter().rfind(|c| {
            c.role == WindowRole::Program
                && !c.overlay()
                && !expected.before.contains(&c.id)
                && expected.kind.is_none_or(|kind| c.kind() == kind)
        });
        let Some(id) = window.map(|c| c.id) else {
            return;
        };
        let active = desk.active == Some(id);
        self.expected = None;
        let shown = self.on_screen(move |s| {
            s.maximize(id)?;
            if active { Ok(()) } else { s.activate(id) }
        });
        if let Err(e) = shown.await {
            tracing::warn!(err = e.code(), "new window not brought to the front");
        }
        let now = Instant::now();
        self.ask_frame(now + AFTER_ACTION);
        self.ask_frame(now + DRAWN_AFTER);
    }

    async fn program_act(&mut self, action: Action) -> Result<(), Fail> {
        let desk = self.desk().await?;
        let client = desk.target().ok_or(Fail::InvalidState)?;
        let (id, full) = (client.id, client.fullscreen);
        if desk.active != Some(id) {
            // An overlay (Pardus Kalem) holds the focus: the program behind
            // it gets the keys.
            self.on_screen(move |s| s.activate(id)).await?;
            tokio::time::sleep(FOCUS_SETTLE).await;
        }
        let plan = client.plan(action).ok_or(Fail::InvalidState)?;
        if client.kind() == ProgramKind::Media {
            self.media_at = Some(Instant::now() + MEDIA_SETTLE);
        }
        match plan {
            Plan::Keys(keys) => self.on_screen(move |s| s.keys(&keys)).await,
            Plan::CloseWindow => self.on_screen(move |s| s.close(id)).await,
            Plan::Fullscreen(keys) => {
                if !keys.is_empty() {
                    self.on_screen(move |s| s.keys(&keys)).await?;
                    tokio::time::sleep(REMAP_SETTLE).await;
                }
                self.on_screen(move |s| s.set_fullscreen(id, !full)).await?;
                // A second quick press must read the new state.
                tokio::time::sleep(FOCUS_SETTLE).await;
                Ok(())
            }
            Plan::Mpris(action) => match self.bus.media_act(action, client.pid).await {
                Ok(()) => Ok(()),
                // A player without MPRIS still pauses with its key.
                Err(e) if e == NO_PLAYER && action == Action::Toggle => {
                    self.on_screen(|s| s.keys(&[sym::SPACE])).await
                }
                Err(e) if e == NO_PLAYER => Err(Fail::InvalidState),
                Err(e) => Err(Fail::Other(e)),
            },
        }
    }

    /// Sends the window parts of the facts that changed since last sent.
    async fn report_desk(&mut self) {
        let desk = match self.desk().await {
            Ok(d) => d,
            Err(e) => {
                tracing::warn!(err = e.code(), "desktop not readable");
                return;
            }
        };
        self.show_expected(&desk).await;
        if desk.clients.iter().any(Client::is_onlyoffice) {
            if let Some(office) = &mut self.office {
                office.seen = true;
            }
        } else {
            // What is opened on the board itself next can be anything.
            self.office
                .take_if(|office| office.seen || office.at.elapsed() > OFFICE_STARTS);
        }
        let mut facts = Map::new();
        let focus = serde_json::to_value(desk.focus()).unwrap_or(Value::Null);
        if self.sent.focus.as_ref() != Some(&focus) {
            facts.insert("focus".into(), focus.clone());
            self.sent.focus = Some(focus);
            // What a phone's action brought up, however late it came.
            if self.acted.is_some_and(|at| at.elapsed() < RESULT_FOR) {
                self.ask_frame(Instant::now() + AFTER_ACTION);
            }
        }
        let windows = serde_json::to_value(desk.windows()).unwrap_or(Value::Null);
        if self.sent.windows.as_ref() != Some(&windows) {
            facts.insert("windows".into(), windows.clone());
            self.sent.windows = Some(windows);
        }
        if let Some(open) = &mut self.open {
            if desk.has_kind(open.kind) {
                open.seen = true;
                open.gone = None;
            } else if open.seen || open.at.elapsed() >= OPEN_GRACE {
                let since = *open.gone.get_or_insert_with(Instant::now);
                if since.elapsed() >= GONE_AFTER {
                    facts.insert("open".into(), Value::Null);
                    self.open = None;
                }
            }
        }
        if !facts.is_empty() {
            self.send(FromAgent::Facts {
                facts: Value::Object(facts),
            })
            .await;
        }
    }

    async fn report_audio(&mut self) {
        let audio = serde_json::to_value(self.programs.audio().await).unwrap_or(Value::Null);
        if self.sent.audio.as_ref() != Some(&audio) {
            self.sent.audio = Some(audio.clone());
            self.send(FromAgent::Facts {
                facts: json!({ "audio": audio }),
            })
            .await;
        }
    }

    async fn report_media(&mut self) {
        let Ok(desk) = self.desk().await else {
            return;
        };
        let media = self.bus.media(desk.media_pid()).await;
        let media = serde_json::to_value(media).unwrap_or(Value::Null);
        if self.sent.media.as_ref() != Some(&media) {
            self.sent.media = Some(media.clone());
            self.send(FromAgent::Facts {
                facts: json!({ "media": media }),
            })
            .await;
        }
    }

    async fn report_power(&mut self) {
        let rights = self.bus.rights().await;
        let power = Power {
            can_power_off: rights.power_off,
            can_reboot: rights.reboot,
            pending: self.pending.as_ref().map(|p| PendingPower {
                action: p.action,
                at: p.at,
            }),
        };
        let power = serde_json::to_value(power).unwrap_or(Value::Null);
        if self.sent.power.as_ref() != Some(&power) {
            self.sent.power = Some(power.clone());
            self.send(FromAgent::Facts {
                facts: json!({ "power": power }),
            })
            .await;
        }
    }

    fn ask_frame(&mut self, at: Instant) {
        self.frame_at = Some(self.frame_at.map_or(at, |first| first.min(at)));
        self.frame_last = Some(self.frame_last.map_or(at, |last| last.max(at)));
    }

    /// Takes the frame that is due; one that finds another in flight waits.
    fn due_frame(&mut self, now: Instant) {
        if self.frame_at.is_none_or(|at| now < at) || self.framing.load(Ordering::Acquire) {
            return;
        }
        self.frame_last.take_if(|last| now >= *last);
        self.frame_at = self.frame_last;
        self.frame();
    }

    /// One phone frame, never two at once.
    fn frame(&self) {
        if self.framing.swap(true, Ordering::AcqRel) {
            return;
        }
        let (screen, out, framing) = (self.screen.clone(), self.out.clone(), self.framing.clone());
        tokio::spawn(async move {
            let shot = tokio::task::spawn_blocking(move || screen.capture(Purpose::Frame)).await;
            match shot {
                Ok(Ok(jpeg)) => {
                    let _ = out
                        .send(FromAgent::Frame {
                            jpeg: capture::base64(&jpeg.bytes),
                        })
                        .await;
                }
                Ok(Err(e)) => tracing::warn!(err = e, "frame not captured"),
                Err(e) => tracing::warn!(err = %e, "frame task failed"),
            }
            framing.store(false, Ordering::Release);
        });
    }

    /// A lab job, on its own task: chunks, then the result.
    fn lab(&self, id: String, kind: LabKind) {
        let (screen, out, probing) = (self.screen.clone(), self.out.clone(), self.probing.clone());
        tokio::spawn(async move {
            let result =
                |ok: bool, error: Option<&str>, data: Option<Value>| FromAgent::LabResult {
                    id: id.clone(),
                    ok,
                    error: error.map(str::to_owned),
                    data,
                };
            let purpose = match kind {
                LabKind::Shot => Purpose::Shot,
                LabKind::Frame => Purpose::Frame,
                LabKind::Probe => {
                    // One probe at a time: it can take 15 s of commands.
                    let message = if probing.swap(true, Ordering::AcqRel) {
                        result(false, Some("busy"), None)
                    } else {
                        let r = probe().await;
                        probing.store(false, Ordering::Release);
                        match r {
                            Ok(data) => result(true, None, Some(data)),
                            Err(code) => result(false, Some(code), None),
                        }
                    };
                    let _ = out.send(message).await;
                    return;
                }
            };
            let shot = tokio::task::spawn_blocking(move || screen.capture(purpose)).await;
            let jpeg = match shot {
                Ok(Ok(jpeg)) => jpeg,
                Ok(Err(e)) => {
                    let code = if valid_code(&e) {
                        e.as_str()
                    } else {
                        "capture_failed"
                    };
                    let _ = out.send(result(false, Some(code), None)).await;
                    return;
                }
                Err(_) => {
                    let _ = out.send(result(false, Some("capture_failed"), None)).await;
                    return;
                }
            };
            let parts = capture::chunks(&jpeg.bytes);
            let last = parts.len().saturating_sub(1);
            for (seq, b64) in parts.into_iter().enumerate() {
                let message = FromAgent::LabShot {
                    id: id.clone(),
                    seq: u32::try_from(seq).unwrap_or(u32::MAX),
                    last: seq == last,
                    b64,
                };
                if out.send(message).await.is_err() {
                    return;
                }
            }
            let data = json!({
                "width": jpeg.width,
                "height": jpeg.height,
                "bytes": jpeg.bytes.len(),
            });
            let _ = out.send(result(true, None, Some(data))).await;
        });
    }
}

/// The countdown notification with the whole seconds left.
fn countdown(action: PowerAction, left: Duration, replaces: u32) -> Note {
    let secs = left.as_millis().div_ceil(1000);
    let (summary, body) = match action {
        PowerAction::Off => (
            "Tahta kapanıyor",
            format!(
                "Telefondan istendi. Tahta {secs} saniye sonra kapanacak; durdurmak için “İptal”e dokunun."
            ),
        ),
        PowerAction::Reboot => (
            "Tahta yeniden başlıyor",
            format!(
                "Telefondan istendi. Tahta {secs} saniye sonra yeniden başlayacak; durdurmak için \
                 “İptal”e dokunun."
            ),
        ),
    };
    Note {
        replaces,
        summary: summary.into(),
        body,
        actions: vec![("cancel", "İptal")],
        urgent: true,
        timeout: None,
    }
}

/// The desktop facts of Step 5.1, off the runtime.
#[cfg(unix)]
async fn probe() -> Result<Value, &'static str> {
    tokio::task::spawn_blocking(crate::probe::collect)
        .await
        .unwrap_or(Err("probe_failed"))
}

#[cfg(not(unix))]
#[expect(clippy::unused_async, reason = "the same call as on unix")]
async fn probe() -> Result<Value, &'static str> {
    Err("unsupported")
}

fn epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// A lab error code: `^[a-z_]{1,32}$`.
fn valid_code(code: &str) -> bool {
    (1..=32).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

#[cfg(test)]
mod tests;
