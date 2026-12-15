//! The agent's work: carries out the service's `do` lines, reports the
//! facts it sees, sends screen frames and answers lab jobs
//! (docs/PROTOCOL.md §13, ADR 0020).

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Map, Value, json};
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;
use tp_protocol::agent::{FromAgent, LabKind, ToAgent};
use tp_protocol::v2::{Action, Intent, ProgramKind, parse_intent};

use crate::capture::{self, Purpose};
use crate::desk::{Desk, Screen};
use crate::kind::{self, Plan, sym};
use crate::programs::Programs;

/// A frame this long after an action shows its result (ADR 0020 §7).
pub const AFTER_ACTION: Duration = Duration::from_millis(600);
/// `screen.view {live: true}` sends a frame a second for this long.
pub const LIVE_FOR: Duration = Duration::from_secs(60);
/// A file's program has this long to show a window before `open` is
/// cleared for want of one.
pub const OPEN_GRACE: Duration = Duration::from_secs(15);
/// The window manager's time to move the focus before keys follow.
pub const FOCUS_SETTLE: Duration = Duration::from_millis(150);
/// Facts are read again this often even without a change event.
pub const REFRESH: Duration = Duration::from_secs(10);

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
}

/// Change counters the watchers bump.
pub struct Signals {
    pub desk: watch::Receiver<u64>,
    pub audio: watch::Receiver<u64>,
}

pub struct Agent<S: Screen, P: Programs> {
    screen: Arc<S>,
    programs: Arc<P>,
    out: mpsc::Sender<FromAgent>,
    sent: Sent,
    /// The kind of the file opened last and when.
    open: Option<(ProgramKind, Instant)>,
    live_until: Option<Instant>,
    frame_at: Option<Instant>,
    framing: Arc<AtomicBool>,
}

impl<S: Screen, P: Programs> Agent<S, P> {
    pub fn new(screen: Arc<S>, programs: Arc<P>, out: mpsc::Sender<FromAgent>) -> Self {
        Self {
            screen,
            programs,
            out,
            sent: Sent::default(),
            open: None,
            live_until: None,
            frame_at: None,
            framing: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Works until the service's lines end (the connection closed).
    pub async fn run(mut self, mut inbox: mpsc::Receiver<ToAgent>, mut signals: Signals) {
        self.report_desk().await;
        self.report_audio().await;
        let mut tick = tokio::time::interval(Duration::from_millis(250));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut refresh = tokio::time::interval_at(Instant::now() + REFRESH, REFRESH);
        let mut last_live = Instant::now();
        loop {
            tokio::select! {
                message = inbox.recv() => match message {
                    Some(m) => self.handle(m).await,
                    None => return,
                },
                Ok(()) = signals.desk.changed() => self.report_desk().await,
                Ok(()) = signals.audio.changed() => self.report_audio().await,
                _ = refresh.tick() => {
                    self.report_desk().await;
                    self.report_audio().await;
                }
                _ = tick.tick() => {
                    let now = Instant::now();
                    if self.frame_at.is_some_and(|at| now >= at) {
                        self.frame_at = None;
                        self.frame();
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
    }

    async fn send(&self, message: FromAgent) {
        let _ = self.out.send(message).await;
    }

    async fn handle(&mut self, message: ToAgent) {
        match message {
            ToAgent::Welcome {
                version, enrolled, ..
            } => tracing::info!(version, enrolled, "service connected"),
            ToAgent::Do {
                id,
                intent_type,
                args,
                path,
            } => {
                self.do_intent(id, &intent_type, &args, path.as_deref())
                    .await;
            }
            ToAgent::LiveStop {} => self.live_until = None,
            ToAgent::Lab { id, kind } => self.lab(id, kind),
            ToAgent::Invite { .. }
            | ToAgent::InviteError {}
            | ToAgent::ForgetDone {}
            | ToAgent::ForgetError {} => tracing::info!("board request answered"),
        }
    }

    async fn do_intent(&mut self, id: String, intent_type: &str, args: &Value, path: Option<&str>) {
        let parsed = serde_json::value::to_raw_value(args)
            .ok()
            .and_then(|raw| parse_intent(intent_type, &raw).ok());
        if parsed.as_ref().is_some_and(Intent::is_system) {
            // Notifications only (Step 5.5b); the service waits for no answer.
            tracing::info!(intent_type, "system notice");
            return;
        }
        let result = match parsed {
            Some(intent) => self.act(intent, path).await,
            None => Err(Fail::BadArgs),
        };
        let done = match result {
            Ok(kind) => {
                self.frame_at.get_or_insert(Instant::now() + AFTER_ACTION);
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
        self.on_screen(Screen::desk).await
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
        path: Option<&str>,
    ) -> Result<Option<ProgramKind>, Fail> {
        match intent {
            Intent::FileOpen { .. } => {
                let path = path.ok_or(Fail::InvalidState)?;
                let kind = self.open_file(path).await?;
                return Ok(Some(kind));
            }
            Intent::LinkOpen { url } => self.programs.open(&url).await?,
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
                self.frame_at = Some(Instant::now());
            }
            // Power needs logind and a countdown notification (Step 5.5b);
            // until then the state says it cannot be done.
            Intent::PowerOff
            | Intent::PowerReboot
            | Intent::PowerCancel
            | Intent::LeaseEnd
            | Intent::SystemController(_)
            | Intent::SystemIncoming(_)
            | Intent::SystemApproval(_) => return Err(Fail::InvalidState),
        }
        Ok(None)
    }

    async fn open_file(&mut self, path: &str) -> Result<ProgramKind, Fail> {
        let ext = Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .ok_or(Fail::InvalidState)?
            .to_ascii_lowercase();
        let program = match kind::mime_of(&ext) {
            Some(mime) => self.programs.default_for(mime).await,
            None => None,
        };
        let kind = program
            .as_deref()
            .and_then(kind::of_desktop_id)
            .unwrap_or_else(|| kind::of_extension(&ext));
        self.programs.open(path).await?;
        self.open = Some((kind, Instant::now()));
        Ok(kind)
    }

    async fn program_act(&self, action: Action) -> Result<(), Fail> {
        let desk = self.desk().await?;
        let client = desk.target().ok_or(Fail::InvalidState)?;
        let (id, kind) = (client.id, client.kind());
        if desk.active != Some(id) {
            // An overlay (Pardus Kalem) holds the focus: the program behind
            // it gets the keys.
            self.on_screen(move |s| s.activate(id)).await?;
            tokio::time::sleep(FOCUS_SETTLE).await;
        }
        match kind::plan(kind, action).ok_or(Fail::InvalidState)? {
            Plan::Keys(keys) => self.on_screen(move |s| s.keys(&keys)).await,
            Plan::CloseWindow => self.on_screen(move |s| s.close(id)).await,
            Plan::ToggleFullscreen => self.on_screen(move |s| s.toggle_fullscreen(id)).await,
            // Until MPRIS (Step 5.5b) only play/pause works, by its key.
            Plan::Mpris(Action::Toggle) => self.on_screen(|s| s.keys(&[sym::SPACE])).await,
            Plan::Mpris(_) => Err(Fail::InvalidState),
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
        let mut facts = Map::new();
        let focus = serde_json::to_value(desk.focus()).unwrap_or(Value::Null);
        if self.sent.focus.as_ref() != Some(&focus) {
            facts.insert("focus".into(), focus.clone());
            self.sent.focus = Some(focus);
        }
        let windows = serde_json::to_value(desk.windows()).unwrap_or(Value::Null);
        if self.sent.windows.as_ref() != Some(&windows) {
            facts.insert("windows".into(), windows.clone());
            self.sent.windows = Some(windows);
        }
        if let Some((kind, at)) = self.open
            && at.elapsed() >= OPEN_GRACE
            && !desk.has_kind(kind)
        {
            facts.insert("open".into(), Value::Null);
            self.open = None;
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
        let (screen, out) = (self.screen.clone(), self.out.clone());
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
                    let _ = out.send(result(false, Some("unsupported"), None)).await;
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

/// A lab error code: `^[a-z_]{1,32}$`.
fn valid_code(code: &str) -> bool {
    (1..=32).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

#[cfg(test)]
mod tests;
