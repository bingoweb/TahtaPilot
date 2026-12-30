//! The board's core, state model 2 (Step 5.4b; docs/PROTOCOL.md §13): takes
//! the server's envelopes and the agent's reports, owns the state, acks the
//! phone's intents and publishes whole snapshots. One task owns everything;
//! slow work (downloads, frames, server calls) runs in its own task and
//! reports back as an [`Input`].

mod film;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::Value;
use serde_json::value::RawValue;
use sha2::{Digest as _, Sha256};
use tokio::io::AsyncWriteExt as _;
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;
use tp_protocol::agent::Arriving;
use tp_protocol::v2::{
    Approval, Controller, FailReason, Filmed, Incoming, IncomingState, Intent, IntentError,
    OpenFile, ProgramKind, Screen, Stream, parse_intent,
};
use tp_protocol::{Envelope, ErrorCode, Kind, MAX_EVENT_ENVELOPES, MAX_EVENTS_BODY, VERSION};

use crate::agent::{Event as AgentEvent, FromAgent, ToAgent};
use crate::daemon::sample;
use crate::lab::{Ask, Reply as LabReply};
use crate::state::Owner;
use crate::transport::{LongPoll, TransportError, retry_delay};
use crate::vault::{Vault, set_mode};

/// The agent must answer a `do` within this time.
pub const DO_TIMEOUT: Duration = Duration::from_secs(15);
/// Intent ids remembered so a repeated envelope is not applied twice.
const SEEN_INTENTS: usize = 256;
/// The server's frame limit.
const MAX_FRAME_BYTES: usize = 200 * 1024;
/// The agent sends live frames this long (ADR 0020 §7); the flag then ends
/// here too, a second later, so the phone never shows a live view that stopped.
const LIVE_FOR: Duration = Duration::from_secs(61);
const DOWNLOAD_ATTEMPTS: u32 = 6;
/// The server gives up on a pairing after this; so does the board.
const APPROVAL_FOR: Duration = Duration::from_mins(5);
/// Board-side server calls (pairing rejection, lease end) try this often.
const CALL_ATTEMPTS: u32 = 3;
/// Events waiting while the server is away; beyond this the oldest acks go.
/// Only one state ever waits.
const MAX_QUEUED_EVENTS: usize = 256;

/// What reaches the service loop.
#[derive(Debug)]
pub enum Input {
    Polled(Vec<Envelope>),
    Downloaded {
        material_id: String,
        result: Result<PathBuf, FailReason>,
    },
    /// So much of a video has come that it can be played to its end.
    Playable {
        material_id: String,
    },
    FrameSent {
        seq: u64,
        /// The answer's status when it was signed.
        status: Option<u16>,
    },
    Invite {
        conn: u64,
        invite: Option<(String, i64)>,
    },
    /// A lab job for the agent.
    Lab(Ask),
    /// The result of the agent's "forget phones".
    Forgotten {
        conn: u64,
        ok: bool,
    },
}

/// What the rest of the board learns from the service.
pub struct Watchers {
    /// The connected agent's version.
    pub agent: watch::Sender<Option<String>>,
    /// Who controls the board (`status.json`'s `inUse`; saved so a
    /// restart in a lesson still says in use).
    pub controller: watch::Sender<Option<Controller>>,
    /// The agent's answers to lab jobs.
    pub lab: mpsc::Sender<LabReply>,
}

/// Board-side server calls the agent can ask for.
#[derive(Debug, Clone, Copy)]
enum Call {
    Pair,
    Forget,
    Release,
    Invite,
    Shown,
}

/// What a `done` finishes.
#[derive(Debug)]
enum Reply {
    /// A phone intent: ack it.
    Ack(String),
    /// `file.open`, from the phone (`intent`) or after a download.
    Open {
        intent: Option<String>,
        material_id: String,
    },
    /// `screen.view`: the screen's live flag follows a success.
    View { intent: String, live: bool },
}

struct Pending {
    reply: Reply,
    deadline: Instant,
}

struct Link {
    conn: u64,
    out: mpsc::Sender<ToAgent>,
}

/// The pairing whose digits the screen has to show: an agent that connects (or
/// comes back) after they arrived gets them too.
struct Waiting {
    pairing_id: String,
    id: String,
    args: Value,
    until: Instant,
}

/// Their announcements follow within seconds; more never wait.
const MAX_ARRIVED: usize = 32;

struct Download {
    file: Incoming,
    /// Its end was still on its way from the phone when it began.
    stream: bool,
    /// The server has said that the whole file is there.
    announced: bool,
    /// Of a film: hears what it is once it has ended.
    end: Option<watch::Sender<Option<Incoming>>>,
    playable: bool,
}

/// A video that was opened before it was whole.
struct Early {
    material_id: String,
    whole: Option<PathBuf>,
}

/// A vault file, and where its bytes are while it is not whole.
type VaultFile = (PathBuf, Option<Arriving>);

pub struct Service {
    carrier: Arc<LongPoll>,
    vault: Arc<Vault>,
    board_name: String,
    owner: Owner,
    agent: Option<Link>,
    approval: Option<Waiting>,
    pending: HashMap<String, Pending>,
    /// Recent intent ids with their ack once sent.
    seen: VecDeque<(String, Option<Value>)>,
    events: mpsc::Sender<Value>,
    inputs: mpsc::Sender<Input>,
    /// Each goes on to its end: a video may be playing from it.
    downloads: Vec<Download>,
    /// What was sent last to be opened: only that opens by itself.
    newest: Option<String>,
    early: Option<Early>,
    /// Fetched while they came; the server's word that they are whole is due.
    arrived: VecDeque<String>,
    frame_seq: u64,
    frame_busy: bool,
    frame_next: Option<Vec<u8>>,
    /// The phone asked for live frames (`screen.view`).
    live: bool,
    live_until: Option<Instant>,
    autos: u64,
    watchers: Watchers,
    calls: Arc<[AtomicBool; 5]>,
}

impl Service {
    #[must_use]
    pub fn new(
        carrier: Arc<LongPoll>,
        vault: Vault,
        board_name: String,
        events: mpsc::Sender<Value>,
        inputs: mpsc::Sender<Input>,
        watchers: Watchers,
    ) -> Self {
        // A restart must not move rev or seq back: both start at the clock.
        let start = carrier.now_ms();
        let mut owner = Owner::new(start);
        let saved = watchers.controller.borrow().clone();
        if let Err(e) = owner.set_controller(saved) {
            tracing::warn!(err = %e, "saved controller refused");
        }
        Self {
            carrier,
            vault: Arc::new(vault),
            board_name,
            owner,
            agent: None,
            approval: None,
            pending: HashMap::new(),
            seen: VecDeque::new(),
            events,
            inputs,
            downloads: Vec::new(),
            newest: None,
            early: None,
            arrived: VecDeque::new(),
            frame_seq: start,
            frame_busy: false,
            frame_next: None,
            live: false,
            live_until: None,
            autos: 0,
            watchers,
            calls: Arc::default(),
        }
    }

    /// Runs until the input channel closes.
    pub async fn run(
        mut self,
        mut inputs: mpsc::Receiver<Input>,
        mut agent: mpsc::Receiver<AgentEvent>,
    ) {
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        self.publish().await;
        loop {
            tokio::select! {
                input = inputs.recv() => {
                    let Some(input) = input else { return };
                    self.handle(input).await;
                }
                Some(event) = agent.recv() => self.agent_event(event).await,
                _ = tick.tick() => self.expire().await,
            }
            self.publish().await;
        }
    }

    async fn handle(&mut self, input: Input) {
        match input {
            Input::Polled(envelopes) => {
                for env in envelopes {
                    self.envelope(env).await;
                }
            }
            Input::Downloaded {
                material_id,
                result,
            } => self.downloaded(material_id, result).await,
            Input::Playable { material_id } => self.playable(material_id).await,
            Input::FrameSent { seq, status } => self.frame_sent(seq, status),
            Input::Invite { conn, invite } => {
                let message = match invite {
                    Some((url, expires_at)) => ToAgent::Invite { url, expires_at },
                    None => ToAgent::InviteError {},
                };
                if self.agent.as_ref().is_some_and(|l| l.conn == conn) {
                    self.tell(message);
                }
            }
            Input::Lab(Ask { id, kind }) => self.tell(ToAgent::Lab { id, kind }),
            Input::Forgotten { conn, ok } => {
                if ok {
                    // The server rejected what was waiting.
                    self.approval = None;
                }
                if self.agent.as_ref().is_some_and(|l| l.conn == conn) {
                    self.tell(if ok {
                        ToAgent::ForgetDone {}
                    } else {
                        ToAgent::ForgetError {}
                    });
                }
            }
        }
    }

    async fn emit(&self, envelope: Value) {
        if self.events.send(envelope).await.is_err() {
            tracing::warn!("event sender gone");
        }
    }

    async fn publish(&mut self) {
        if let Some(state) = self.owner.publish() {
            self.emit(state).await;
        }
        let now = &self.owner.state().controller;
        self.watchers.controller.send_if_modified(|v| {
            let changed = v != now;
            if changed {
                v.clone_from(now);
            }
            changed
        });
    }

    async fn ack_ok(&mut self, id: &str) {
        self.publish().await;
        let ack = serde_json::json!({"v": VERSION, "kind": "ack", "id": id, "ok": true, "rev": self.owner.rev()});
        self.send_ack(id, ack).await;
    }

    async fn ack_err(&mut self, id: &str, code: ErrorCode, message: &str) {
        self.send_ack(id, Envelope::ack_error(id, code, message))
            .await;
    }

    async fn send_ack(&mut self, id: &str, ack: Value) {
        if let Some(entry) = self.seen.iter_mut().find(|(i, _)| i == id) {
            entry.1 = Some(ack.clone());
        }
        self.emit(ack).await;
    }

    fn remember(&mut self, id: &str) {
        if self.seen.len() == SEEN_INTENTS {
            self.seen.pop_front();
        }
        self.seen.push_back((id.to_owned(), None));
    }

    async fn envelope(&mut self, env: Envelope) {
        match env.kind {
            Some(Kind::Sync) => {
                let snapshot = self.owner.snapshot();
                self.emit(snapshot).await;
            }
            Some(Kind::Intent) => self.intent(env).await,
            _ => tracing::warn!("unexpected envelope from the server"),
        }
    }

    async fn intent(&mut self, env: Envelope) {
        let id = env.id.clone();
        if let Some((_, ack)) = self.seen.iter().find(|(i, _)| *i == id) {
            // Already applied: repeat its ack, or wait for the one coming.
            if let Some(ack) = ack.clone() {
                self.emit(ack).await;
            }
            return;
        }
        self.remember(&id);
        let empty = RawValue::from_string("{}".to_owned()).expect("static JSON");
        let args = env.args.as_deref().unwrap_or(&empty);
        let system = env.intent_type.starts_with("system.");
        let intent = match parse_intent(&env.intent_type, args) {
            Ok(intent) => intent,
            Err(e) if system => {
                tracing::warn!(err = %e, kind = env.intent_type, "system intent refused");
                return;
            }
            Err(IntentError::UnknownType) => {
                return self.ack_err(&id, ErrorCode::UnknownType, "").await;
            }
            Err(e @ IntentError::BadArgs(_)) => {
                return self.ack_err(&id, ErrorCode::BadArgs, &e.to_string()).await;
            }
        };
        let args: Value = serde_json::from_str(args.get()).unwrap_or(Value::Null);
        match intent {
            Intent::SystemController(controller) => {
                if let Err(e) = self.owner.set_controller(controller) {
                    tracing::warn!(err = %e, "controller refused");
                }
                self.notify(&id, &env.intent_type, args);
            }
            Intent::SystemApproval(approval) => {
                match approval {
                    Approval::Open { pairing_id, .. } => {
                        self.approval = Some(Waiting {
                            pairing_id,
                            id: id.clone(),
                            args: args.clone(),
                            until: Instant::now() + APPROVAL_FOR,
                        });
                    }
                    Approval::Close { pairing_id, .. } => {
                        self.approval.take_if(|w| w.pairing_id == pairing_id);
                    }
                }
                self.notify(&id, &env.intent_type, args);
            }
            Intent::SystemIncoming(incoming) => self.start_download(incoming),
            Intent::SystemStream(stream) => self.start_stream(stream),
            Intent::SystemFilm(film) => {
                self.start_film(film::guess(&film), None, Some(film.duration_ms));
            }
            Intent::SystemFilmed(film) => self.filmed(&film),
            Intent::LeaseEnd => self.ack_ok(&id).await,
            Intent::FileOpen { material_id } => {
                let whole = self.vault.find(&material_id).map(|path| (path, None));
                let Some(file) = whole.or_else(|| self.arriving(&material_id)) else {
                    if self.agent.is_none() {
                        return self
                            .ack_err(&id, ErrorCode::ShellOffline, "nobody is logged in")
                            .await;
                    }
                    if self.want(&material_id) {
                        return self.ack_ok(&id).await;
                    }
                    return self
                        .ack_err(&id, ErrorCode::InvalidState, "material not on the board")
                        .await;
                };
                let reply = Reply::Open {
                    intent: Some(id.clone()),
                    material_id,
                };
                self.order(&id, &env.intent_type, args, Some(file), reply)
                    .await;
            }
            Intent::ScreenView { live } => {
                let reply = Reply::View {
                    intent: id.clone(),
                    live,
                };
                self.order(&id, &env.intent_type, args, None, reply).await;
            }
            _ => {
                let reply = Reply::Ack(id.clone());
                self.order(&id, &env.intent_type, args, None, reply).await;
            }
        }
    }

    /// Hands an intent to the agent and waits for its `done`.
    async fn order(
        &mut self,
        id: &str,
        intent_type: &str,
        args: Value,
        file: Option<VaultFile>,
        reply: Reply,
    ) {
        if self.agent.is_none() {
            return self.fail(reply, ErrorCode::ShellOffline).await;
        }
        let (path, arriving) = file.unzip();
        let message = ToAgent::Do {
            id: id.to_owned(),
            intent_type: intent_type.to_owned(),
            args,
            path: path.map(|p| p.to_string_lossy().into_owned()),
            arriving: arriving.flatten(),
        };
        self.pending.insert(
            id.to_owned(),
            Pending {
                reply,
                deadline: Instant::now() + DO_TIMEOUT,
            },
        );
        self.tell(message);
    }

    /// Shows a system notice through the agent; nothing waits for it.
    fn notify(&self, id: &str, intent_type: &str, args: Value) {
        if self.agent.is_some() {
            let message = ToAgent::Do {
                id: id.to_owned(),
                intent_type: intent_type.to_owned(),
                args,
                path: None,
                arriving: None,
            };
            self.tell(message);
        }
    }

    fn tell(&self, message: ToAgent) {
        let Some(link) = &self.agent else { return };
        // Never wait on the agent: a full queue means it stopped reading,
        // and its connection closes after the write timeout.
        if let Err(e) = link.out.try_send(message) {
            tracing::warn!(err = %e, "agent message dropped");
        }
    }

    async fn fail(&mut self, reply: Reply, code: ErrorCode) {
        match reply {
            Reply::Ack(intent) | Reply::View { intent, .. } => {
                self.ack_err(&intent, code, "").await;
            }
            Reply::Open {
                intent,
                material_id,
            } => match intent {
                Some(intent) => self.ack_err(&intent, code, "").await,
                None if self.is_early(&material_id) => {
                    // It opens as every other file does: once it is whole.
                    let early = self.early.take();
                    if let Some(path) = early.and_then(|early| early.whole) {
                        Box::pin(self.open_whole(material_id, path)).await;
                    }
                }
                None if self.is_newest(&material_id) => {
                    self.set_incoming(Some(IncomingState::Failed {
                        material_id,
                        reason: FailReason::Open,
                    }));
                }
                None => {}
            },
        }
    }

    fn set_incoming(&mut self, incoming: Option<IncomingState>) {
        if let Err(e) = self.owner.set_incoming(incoming) {
            tracing::warn!(err = %e, "incoming refused");
        }
    }

    async fn expire(&mut self) {
        let now = Instant::now();
        if self.live_until.is_some_and(|until| until <= now) {
            self.set_live(false);
        }
        let late: Vec<String> = self
            .pending
            .iter()
            .filter(|(_, p)| p.deadline <= now)
            .map(|(id, _)| id.clone())
            .collect();
        for id in late {
            if let Some(p) = self.pending.remove(&id) {
                tracing::warn!(id, "agent did not answer in time");
                self.fail(p.reply, ErrorCode::Internal).await;
            }
        }
    }

    async fn agent_event(&mut self, event: AgentEvent) {
        match event {
            AgentEvent::Connected { conn, version, out } => {
                tracing::info!(conn, version, "desktop agent connected");
                if self.agent.is_some() {
                    self.agent_lost().await;
                }
                self.agent = Some(Link { conn, out });
                self.watchers.agent.send_replace(Some(version));
                let welcome = ToAgent::Welcome {
                    version: crate::status::VERSION.to_owned(),
                    board_name: self.board_name.clone(),
                    enrolled: true,
                };
                self.tell(welcome);
                if let Some(w) = &self.approval
                    && w.until > Instant::now()
                {
                    self.notify(&w.id, "system.approval", w.args.clone());
                }
            }
            AgentEvent::Closed { conn } => {
                if self.agent.as_ref().is_some_and(|l| l.conn == conn) {
                    tracing::info!(conn, "desktop agent disconnected");
                    self.agent_lost().await;
                }
            }
            AgentEvent::Message { conn, message } => {
                if self.agent.as_ref().is_some_and(|l| l.conn == conn) {
                    self.agent_message(message).await;
                }
            }
        }
    }

    /// The agent left (or a new one replaced it): what it was doing fails.
    async fn agent_lost(&mut self) {
        self.agent = None;
        self.watchers.agent.send_replace(None);
        self.owner.agent_gone();
        self.frame_next = None;
        self.live = false;
        self.live_until = None;
        let pending: Vec<Pending> = self.pending.drain().map(|(_, p)| p).collect();
        for p in pending {
            self.fail(p.reply, ErrorCode::ShellOffline).await;
        }
        // Its folder went with it: the video opens again once it is whole.
        self.early = None;
    }

    async fn agent_message(&mut self, message: FromAgent) {
        match message {
            FromAgent::Hello { .. } => tracing::warn!("second hello from the agent"),
            FromAgent::Facts { facts } => {
                if let Err(e) = self.owner.apply(facts) {
                    tracing::warn!(err = %e, "agent facts refused");
                }
            }
            FromAgent::Done {
                id,
                ok,
                error,
                kind,
            } => self.done(&id, ok, error.as_deref(), kind).await,
            FromAgent::Frame { jpeg } => self.frame(&jpeg),
            FromAgent::PairReject { pairing_id } => self.pair_reject(&pairing_id),
            FromAgent::PairShown { pairing_id } => self.pair_shown(&pairing_id),
            FromAgent::InviteRequest {} => self.invite(),
            FromAgent::ForgetRequest {} => self.forget(),
            FromAgent::ReleaseRequest {} => self.release(),
            FromAgent::LabShot { id, seq, last, b64 } => {
                self.to_lab(LabReply::Chunk { id, seq, last, b64 });
            }
            FromAgent::LabResult {
                id,
                ok,
                error,
                data,
            } => self.to_lab(LabReply::Done {
                id,
                ok,
                error,
                data,
            }),
        }
    }

    async fn done(&mut self, id: &str, ok: bool, error: Option<&str>, kind: Option<ProgramKind>) {
        let Some(p) = self.pending.remove(id) else {
            return; // a notice, or too late
        };
        if !ok {
            let code = match error {
                Some("bad_args") => ErrorCode::BadArgs,
                Some("invalid_state") => ErrorCode::InvalidState,
                _ => ErrorCode::Internal,
            };
            return self.fail(p.reply, code).await;
        }
        match p.reply {
            Reply::Ack(intent) => self.ack_ok(&intent).await,
            Reply::View { intent, live } => {
                self.set_live(live);
                self.ack_ok(&intent).await;
            }
            Reply::Open {
                intent,
                material_id,
            } => {
                let open = OpenFile {
                    material_id: material_id.clone(),
                    kind: kind.unwrap_or(ProgramKind::Other),
                };
                if let Err(e) = self.owner.set_open(Some(open)) {
                    tracing::warn!(err = %e, "open refused");
                }
                if incoming_id(self.owner.state().incoming.as_ref()) == Some(&material_id) {
                    self.set_incoming(None);
                }
                if let Some(intent) = intent {
                    self.ack_ok(&intent).await;
                }
            }
        }
    }

    /// The whole file is on the server.
    fn start_download(&mut self, file: Incoming) {
        let known = self.arrived.iter().position(|id| *id == file.material_id);
        if known.and_then(|at| self.arrived.remove(at)).is_none() {
            self.start_fetch(file, None);
        }
    }

    /// The file has only begun to come.
    fn start_stream(&mut self, stream: Stream) {
        let pace = Pace::new(stream.file.size, stream.duration_ms);
        self.start_fetch(stream.file, Some(pace));
    }

    fn start_fetch(&mut self, file: Incoming, pace: Option<Pace>) {
        let same = |d: &&mut Download| d.file.material_id == file.material_id;
        if let Some(running) = self.downloads.iter_mut().find(same) {
            // The first word about a stream's end, or the file sent once more?
            let again = pace.is_none() && (running.announced || !running.stream);
            running.announced |= pace.is_none();
            running.file.open |= again && file.open;
            if again && file.open && !self.is_newest(&file.material_id) {
                self.newest = Some(file.material_id.clone());
                self.early = None;
                let material_id = file.material_id;
                self.set_incoming(Some(IncomingState::Downloading { material_id }));
            }
            return;
        }
        self.show_coming(&file);
        let (carrier, vault, inputs) = (
            self.carrier.clone(),
            self.vault.clone(),
            self.inputs.clone(),
        );
        let (incoming, stream) = (file.clone(), pace.is_some());
        tokio::spawn(async move {
            if let Some(pace) = pace {
                follow(&carrier, &vault, &incoming, pace, &inputs).await;
            }
            // What is still missing, the check and the place in the vault.
            let result = download(&carrier, &vault, &incoming).await;
            let _ = inputs
                .send(Input::Downloaded {
                    material_id: incoming.material_id,
                    result,
                })
                .await;
        });
        self.downloads.push(Download {
            file,
            stream,
            announced: false,
            end: None,
            playable: false,
        });
    }

    /// A file that is only kept leaves what is on the screen, and what is
    /// said of it, as they are.
    fn show_coming(&mut self, file: &Incoming) {
        if !file.open {
            return;
        }
        let material_id = file.material_id.clone();
        self.newest = Some(material_id.clone());
        self.early = None;
        self.set_incoming(Some(IncomingState::Downloading { material_id }));
    }

    /// The phone turns to a file that is still on its way: it opens as soon
    /// as it can. Whether there is one.
    fn want(&mut self, material_id: &str) -> bool {
        let same = |d: &&mut Download| d.file.material_id == material_id;
        let Some(coming) = self.downloads.iter_mut().find(same) else {
            return false;
        };
        coming.file.open = true;
        let file = coming.file.clone();
        self.show_coming(&file);
        true
    }

    /// The film has ended. A service that started in between goes on from
    /// what is on the disk.
    fn filmed(&mut self, film: &Filmed) {
        let whole = film::whole(film);
        let same = |d: &&mut Download| d.file.material_id == film.material_id;
        if let Some(running) = self.downloads.iter_mut().find(same) {
            running.announced = true;
            if let Some(end) = &running.end {
                end.send_replace(Some(whole));
            }
        } else {
            self.start_film(whole.clone(), Some(whole), None);
        }
    }

    fn start_film(&mut self, file: Incoming, end: Option<Incoming>, duration_ms: Option<u64>) {
        if self
            .downloads
            .iter()
            .any(|d| d.file.material_id == file.material_id)
        {
            return;
        }
        self.show_coming(&file);
        let (carrier, vault, inputs) = (
            self.carrier.clone(),
            self.vault.clone(),
            self.inputs.clone(),
        );
        let (announced, material_id) = (end.is_some(), file.material_id.clone());
        let (tell, end) = watch::channel(end);
        tokio::spawn(async move {
            let pace = film::Pace::new(duration_ms);
            let result = film::follow(&carrier, &vault, &material_id, pace, end, &inputs).await;
            let _ = inputs
                .send(Input::Downloaded {
                    material_id,
                    result,
                })
                .await;
        });
        self.downloads.push(Download {
            file,
            stream: false,
            announced,
            end: Some(tell),
            playable: false,
        });
    }

    /// A video that is still coming, once it can be played.
    fn arriving(&self, material_id: &str) -> Option<VaultFile> {
        let same = |d: &&Download| d.file.material_id == material_id;
        let download = self.downloads.iter().find(same)?;
        let file = &download.file;
        download.playable.then(|| {
            let arriving = Arriving {
                coming: self.vault.part(material_id).to_string_lossy().into_owned(),
                size: file.size,
            };
            (self.vault.path(material_id, &file.ext), Some(arriving))
        })
    }

    fn is_early(&self, material_id: &str) -> bool {
        let early = self.early.as_ref();
        early.is_some_and(|early| early.material_id == material_id)
    }

    fn is_newest(&self, material_id: &str) -> bool {
        self.newest.as_deref() == Some(material_id)
    }

    async fn playable(&mut self, material_id: String) {
        let same = |d: &&mut Download| d.file.material_id == material_id;
        if let Some(download) = self.downloads.iter_mut().find(same) {
            download.playable = true;
        }
        let Some(file) = self.arriving(&material_id) else {
            return;
        };
        if self.agent.is_none() || !self.is_newest(&material_id) {
            return;
        }
        tracing::info!(material_id, "video plays while it comes");
        self.early = Some(Early {
            material_id: material_id.clone(),
            whole: None,
        });
        self.open_by_itself(material_id, file).await;
    }

    async fn open_whole(&mut self, material_id: String, path: PathBuf) {
        self.open_by_itself(material_id, (path, None)).await;
    }

    async fn open_by_itself(&mut self, material_id: String, file: VaultFile) {
        self.autos += 1;
        let id = format!("open-{}", self.autos);
        let args = serde_json::json!({ "materialId": material_id });
        let reply = Reply::Open {
            intent: None,
            material_id,
        };
        self.order(&id, "file.open", args, Some(file), reply).await;
    }

    async fn downloaded(&mut self, material_id: String, result: Result<PathBuf, FailReason>) {
        let same = |d: &Download| d.file.material_id == material_id;
        let Some(at) = self.downloads.iter().position(same) else {
            return;
        };
        let download = self.downloads.remove(at);
        // Else the phone may open it; another file is on the screen.
        let opens = download.file.open && self.is_newest(&material_id);
        match result {
            Ok(path) => {
                tracing::info!(material_id, "material ready");
                if download.stream && !download.announced {
                    self.arrived.push_back(material_id.clone());
                    if self.arrived.len() > MAX_ARRIVED {
                        self.arrived.pop_front();
                    }
                }
                if !opens {
                    return;
                }
                if let Some(early) = &mut self.early
                    && early.material_id == material_id
                {
                    early.whole = Some(path); // it is open already
                    return;
                }
                if self.agent.is_none() {
                    // Nothing can show it now; the phone may open it later.
                    self.set_incoming(None);
                    return;
                }
                self.open_whole(material_id, path).await;
            }
            Err(reason) => {
                tracing::warn!(material_id, ?reason, "material failed");
                if !opens {
                    return;
                }
                self.set_incoming(Some(IncomingState::Failed {
                    material_id,
                    reason,
                }));
            }
        }
    }

    fn frame(&mut self, jpeg: &str) {
        let bytes = match STANDARD.decode(jpeg) {
            Ok(b)
                if !b.is_empty()
                    && b.len() <= MAX_FRAME_BYTES
                    && b.starts_with(&[0xFF, 0xD8, 0xFF]) =>
            {
                b
            }
            _ => {
                tracing::warn!("agent frame is not a JPEG within 200 KiB");
                return;
            }
        };
        if self.frame_busy {
            self.frame_next = Some(bytes); // only the newest waits
            return;
        }
        self.send_frame(bytes);
    }

    fn send_frame(&mut self, bytes: Vec<u8>) {
        self.frame_busy = true;
        self.frame_seq += 1;
        let seq = self.frame_seq;
        let (carrier, inputs) = (self.carrier.clone(), self.inputs.clone());
        tokio::spawn(async move {
            let path = format!("/v1/board/frame?seq={seq}");
            let status = match carrier.call(&path, Some((bytes, "image/jpeg"))).await {
                Ok(a) if a.signed => Some(a.status.as_u16()),
                Ok(a) => {
                    tracing::warn!(status = a.status.as_u16(), "frame refused");
                    None
                }
                Err(e) => {
                    tracing::warn!(err = %e, "frame not sent");
                    None
                }
            };
            let _ = inputs.send(Input::FrameSent { seq, status }).await;
        });
    }

    fn frame_sent(&mut self, seq: u64, status: Option<u16>) {
        self.frame_busy = false;
        match status {
            Some(204) => {
                let at = self.carrier.now_ms();
                let screen = Screen {
                    seq,
                    at,
                    live: self.live,
                };
                if let Err(e) = self.owner.set_screen(Some(screen)) {
                    tracing::warn!(err = %e, "screen refused");
                }
            }
            // No phone watches, or the budget is spent: live frames stop.
            Some(409 | 429) => {
                self.frame_next = None;
                self.set_live(false);
                self.tell(ToAgent::LiveStop {});
            }
            _ => {}
        }
        if let Some(next) = self.frame_next.take() {
            self.send_frame(next);
        }
    }

    fn set_live(&mut self, live: bool) {
        self.live = live;
        self.live_until = live.then(|| Instant::now() + LIVE_FOR);
        if let Some(mut screen) = self.owner.state().screen.clone() {
            screen.live = live;
            if let Err(e) = self.owner.set_screen(Some(screen)) {
                tracing::warn!(err = %e, "screen refused");
            }
        }
    }

    /// Runs one board-side server call of a kind at a time: an agent that
    /// repeats a request cannot flood the server.
    fn spawn_one(&self, kind: Call, work: impl Future<Output = ()> + Send + 'static) {
        let calls = self.calls.clone();
        if calls[kind as usize].swap(true, Ordering::AcqRel) {
            tracing::warn!(?kind, "board call already running, request dropped");
            return;
        }
        tokio::spawn(async move {
            work.await;
            calls[kind as usize].store(false, Ordering::Release);
        });
    }

    fn to_lab(&self, reply: LabReply) {
        if self.watchers.lab.try_send(reply).is_err() {
            tracing::warn!("lab reply dropped");
        }
    }

    fn pair_reject(&mut self, pairing_id: &str) {
        if !valid_pairing_id(pairing_id) {
            tracing::warn!("agent pairing id malformed");
            return;
        }
        // Rejected digits never come back to an agent that connects later.
        self.approval.take_if(|w| w.pairing_id == pairing_id);
        let body = serde_json::json!({"pairingId": pairing_id, "accept": false})
            .to_string()
            .into_bytes();
        let carrier = self.carrier.clone();
        self.spawn_one(Call::Pair, async move {
            let path = "/v1/board/pairing/decide";
            match call_with_retry(&carrier, path, Some((body, "application/json"))).await {
                Some(200) => tracing::info!("pairing rejected on the board"),
                Some(404 | 409) => tracing::info!("pairing already decided or gone"),
                Some(status) => tracing::warn!(status, "pairing rejection refused"),
                None => tracing::warn!("pairing rejection not delivered"),
            }
        });
    }

    /// The digits are on the screen: the server tells the waiting phone.
    fn pair_shown(&self, pairing_id: &str) {
        if !valid_pairing_id(pairing_id) {
            tracing::warn!("agent pairing id malformed");
            return;
        }
        let body = serde_json::json!({ "pairingId": pairing_id })
            .to_string()
            .into_bytes();
        let carrier = self.carrier.clone();
        self.spawn_one(Call::Shown, async move {
            let path = "/v1/board/pairing/shown";
            match call_with_retry(&carrier, path, Some((body, "application/json"))).await {
                Some(204) => tracing::info!("pairing digits shown"),
                Some(status) => tracing::warn!(status, "pairing shown refused"),
                None => tracing::warn!("pairing shown not delivered"),
            }
        });
    }

    /// "Telefonları unut": the server revokes every paired phone.
    fn forget(&self) {
        let Some(conn) = self.agent.as_ref().map(|l| l.conn) else {
            return;
        };
        let (carrier, inputs) = (self.carrier.clone(), self.inputs.clone());
        self.spawn_one(Call::Forget, async move {
            let ok = match carrier.call("/v1/board/devices/forget", None).await {
                Ok(a) if a.signed && a.status.as_u16() == 204 => true,
                Ok(a) => {
                    tracing::warn!(status = a.status.as_u16(), "forget refused");
                    false
                }
                Err(e) => {
                    tracing::warn!(err = %e, "forget failed");
                    false
                }
            };
            let _ = inputs.send(Input::Forgotten { conn, ok }).await;
        });
    }

    /// "Denetimi bitir": the server ends the lease; the new controller
    /// arrives as `system.controller`.
    fn release(&self) {
        let carrier = self.carrier.clone();
        self.spawn_one(Call::Release, async move {
            match call_with_retry(&carrier, "/v1/board/lease/end", None).await {
                Some(204) => tracing::info!("lease ended on the board"),
                Some(status) => tracing::warn!(status, "lease end refused"),
                None => tracing::warn!("lease end not delivered"),
            }
        });
    }

    fn invite(&self) {
        let Some(conn) = self.agent.as_ref().map(|l| l.conn) else {
            return;
        };
        let (carrier, inputs) = (self.carrier.clone(), self.inputs.clone());
        self.spawn_one(Call::Invite, async move {
            let invite = match carrier.call("/v1/board/invite", None).await {
                Ok(a) if a.signed && a.status.as_u16() == 200 => parse_invite(&a.body),
                Ok(a) => {
                    tracing::warn!(status = a.status.as_u16(), "invite refused");
                    None
                }
                Err(e) => {
                    tracing::warn!(err = %e, "invite failed");
                    None
                }
            };
            let _ = inputs.send(Input::Invite { conn, invite }).await;
        });
    }
}

/// A signed POST tried up to [`CALL_ATTEMPTS`] times; the status of the
/// first signed answer or of a 4xx (the server knows its mind), `None` when
/// every attempt failed.
async fn call_with_retry(
    carrier: &LongPoll,
    path: &str,
    body: Option<(Vec<u8>, &'static str)>,
) -> Option<u16> {
    for attempt in 0..CALL_ATTEMPTS {
        if attempt > 0 {
            tokio::time::sleep(retry_delay(attempt - 1, sample())).await;
        }
        match carrier.call(path, body.clone()).await {
            Ok(a) if a.signed || a.status.is_client_error() => return Some(a.status.as_u16()),
            Ok(a) => tracing::warn!(path, status = a.status.as_u16(), "board call refused"),
            Err(e) => tracing::warn!(path, err = %e, "board call failed"),
        }
    }
    None
}

fn incoming_id(incoming: Option<&IncomingState>) -> Option<&String> {
    match incoming? {
        IncomingState::Downloading { material_id } | IncomingState::Failed { material_id, .. } => {
            Some(material_id)
        }
    }
}

fn valid_pairing_id(id: &str) -> bool {
    id.len() == 22
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The signed invite answer, or nothing when a field is missing or wrong.
fn parse_invite(body: &[u8]) -> Option<(String, i64)> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answer {
        invite: String,
        url: String,
        #[serde(rename = "expiresAt")]
        expires_at: i64,
    }
    let a: Answer = serde_json::from_slice(body).ok()?;
    let valid = valid_pairing_id(&a.invite)
        && a.expires_at > 0
        && a.url.starts_with("https://")
        && a.url.ends_with(&format!("/e/{}", a.invite));
    valid.then_some((a.url, a.expires_at))
}

enum Fetch {
    /// Worth another attempt.
    Retry(String),
    Fatal(FailReason),
}

/// Whether a video can start: what is missing has to come before it is shown.
struct Pace {
    size: u64,
    /// `None`: a file that opens only when it is whole.
    duration_ms: Option<u64>,
    /// When the first bytes were here, and how many.
    first: Option<(Instant, u64)>,
}

impl Pace {
    /// The rate is not known earlier.
    const MEASURED: Duration = Duration::from_secs(1);
    /// So much of the video is there before it starts.
    const AHEAD_MS: u64 = 4_000;
    const LEAST: u64 = 1 << 20;

    fn new(size: u64, duration_ms: Option<u64>) -> Self {
        Self {
            size,
            duration_ms,
            first: None,
        }
    }

    fn can_play(&mut self, have: u64, now: Instant) -> bool {
        let (since, from) = *self.first.get_or_insert((now, have));
        let Some(duration) = self.duration_ms else {
            return false;
        };
        let took = now.duration_since(since);
        if took < Self::MEASURED || have < Self::LEAST {
            return false;
        }
        let [size, had, new, duration, took] = [
            u128::from(self.size),
            u128::from(have),
            u128::from(have - from),
            u128::from(duration),
            took.as_millis(),
        ];
        // While it plays, a fifth less may come than so far.
        let coming = new * duration * 4 / (took * 5);
        had * duration >= u128::from(Self::AHEAD_MS) * size && had + coming >= size
    }
}

/// Fetches a file while the phone is still sending it. Whatever goes wrong
/// here, [`download`] goes on from what has come.
async fn follow(
    carrier: &LongPoll,
    vault: &Arc<Vault>,
    file: &Incoming,
    mut pace: Pace,
    inputs: &mpsc::Sender<Input>,
) {
    let id = &file.material_id;
    if vault.find(id).is_some() || prepare(vault).await.is_err() {
        return;
    }
    let part = vault.part(id);
    let mut options = tokio::fs::OpenOptions::new();
    let Ok(mut to) = options.create(true).append(true).open(&part).await else {
        return;
    };
    // The agent reads it before it is whole.
    if set_mode(&part, 0o644).is_err() {
        return;
    }
    let mut have = to.metadata().await.map_or(0, |m| m.len());
    let (mut failed, mut told) = (0, false);
    while have < file.size {
        let broken = match carrier.stream(id, have).await {
            Ok(mut response) => loop {
                let chunk = match response.chunk().await {
                    Ok(Some(chunk)) => chunk,
                    Ok(None) => break None,
                    // It is asked for again from where it broke off.
                    Err(e) => {
                        let err = TransportError::Network(crate::net::describe(&e));
                        break Some(carrier.download_failed(err).await);
                    }
                };
                have += chunk.len() as u64;
                if have > file.size
                    || to.write_all(&chunk).await.is_err()
                    || to.flush().await.is_err()
                {
                    return;
                }
                failed = 0;
                if !told && have < file.size && pace.can_play(have, Instant::now()) {
                    told = true;
                    let material_id = id.clone();
                    let _ = inputs.send(Input::Playable { material_id }).await;
                }
            },
            Err(TransportError::Status(400..=499)) => return,
            Err(e) => Some(e),
        };
        if let Some(e) = broken {
            tracing::warn!(err = %e, failed, "stream interrupted");
            failed += 1;
            if failed == DOWNLOAD_ATTEMPTS {
                return;
            }
            tokio::time::sleep(retry_delay(failed - 1, sample())).await;
        }
    }
}

async fn prepare(vault: &Arc<Vault>) -> Result<(), FailReason> {
    let v = vault.clone();
    let done = tokio::task::spawn_blocking(move || v.prepare()).await;
    done.map_err(std::io::Error::other).flatten().map_err(|e| {
        tracing::warn!(err = %e, "vault not ready");
        FailReason::Download
    })
}

/// Downloads a material into the vault: resumes `.part`, checks size and
/// SHA-256, then moves it to `<id>.<ext>` (0644).
async fn download(
    carrier: &LongPoll,
    vault: &Arc<Vault>,
    incoming: &Incoming,
) -> Result<PathBuf, FailReason> {
    let target = vault.path(&incoming.material_id, &incoming.ext);
    if vault.find(&incoming.material_id).as_ref() == Some(&target) {
        return Ok(target);
    }
    prepare(vault).await?;
    let part = vault.part(&incoming.material_id);
    for attempt in 0..DOWNLOAD_ATTEMPTS {
        match fetch(carrier, &part, incoming).await {
            Ok(()) => break,
            Err(Fetch::Fatal(reason)) => {
                let _ = tokio::fs::remove_file(&part).await;
                return Err(reason);
            }
            Err(Fetch::Retry(e)) => {
                tracing::warn!(err = e, attempt, "material download interrupted");
                if attempt + 1 == DOWNLOAD_ATTEMPTS {
                    return Err(FailReason::Download);
                }
                tokio::time::sleep(retry_delay(attempt, sample())).await;
            }
        }
    }
    let (from, to, want) = (part.clone(), target.clone(), incoming.sha256.clone());
    let finished = tokio::task::spawn_blocking(move || -> std::io::Result<bool> {
        let mut file = std::fs::File::open(&from)?;
        let mut hash = Sha256::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = std::io::Read::read(&mut file, &mut buf)?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
        }
        if tp_protocol::hex_lower(&hash.finalize()) != want {
            std::fs::remove_file(&from)?;
            return Ok(false);
        }
        set_mode(&from, 0o644)?;
        std::fs::rename(&from, &to)?;
        Ok(true)
    })
    .await;
    let result = match finished {
        Ok(Ok(true)) => Ok(target),
        Ok(Ok(false)) => Err(FailReason::Checksum),
        Ok(Err(e)) => {
            tracing::warn!(err = %e, "material not stored");
            Err(FailReason::Download)
        }
        Err(e) => {
            tracing::warn!(err = %e, "material not stored");
            Err(FailReason::Download)
        }
    };
    // The sweep follows the download and its failure is only logged.
    let v = vault.clone();
    match tokio::task::spawn_blocking(move || v.sweep(std::time::SystemTime::now())).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => tracing::warn!(err = %e, "vault sweep failed"),
        Err(e) => tracing::warn!(err = %e, "vault sweep failed"),
    }
    result
}

/// One attempt: appends to `.part` from where it ends.
async fn fetch(
    carrier: &LongPoll,
    part: &std::path::Path,
    incoming: &Incoming,
) -> Result<(), Fetch> {
    let mut have = tokio::fs::metadata(part).await.map_or(0, |m| m.len());
    if have > incoming.size {
        let _ = tokio::fs::remove_file(part).await;
        have = 0;
    }
    if have == incoming.size {
        return Ok(());
    }
    let mut response = match carrier.material(&incoming.material_id, have).await {
        Ok(r) => r,
        Err(TransportError::Status(404 | 410)) => return Err(Fetch::Fatal(FailReason::Download)),
        Err(e) => return Err(Fetch::Retry(e.to_string())),
    };
    let resumed = response.status().as_u16() == 206;
    if !resumed {
        have = 0;
        if response
            .content_length()
            .is_some_and(|n| n != incoming.size)
        {
            return Err(Fetch::Fatal(FailReason::Checksum));
        }
    }
    let mut options = tokio::fs::OpenOptions::new();
    options.create(true).write(true);
    if resumed {
        options.append(true);
    } else {
        options.truncate(true);
    }
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options
        .open(part)
        .await
        .map_err(|e| Fetch::Retry(e.to_string()))?;
    loop {
        let chunk = match response.chunk().await {
            Ok(Some(chunk)) => chunk,
            Ok(None) => break,
            Err(e) => {
                let err = TransportError::Network(crate::net::describe(&e));
                let err = carrier.download_failed(err).await;
                return Err(Fetch::Retry(err.to_string()));
            }
        };
        have += chunk.len() as u64;
        if have > incoming.size {
            return Err(Fetch::Fatal(FailReason::Checksum));
        }
        file.write_all(&chunk)
            .await
            .map_err(|e| Fetch::Retry(e.to_string()))?;
    }
    file.sync_all()
        .await
        .map_err(|e| Fetch::Retry(e.to_string()))?;
    if have < incoming.size {
        return Err(Fetch::Retry("short body".into()));
    }
    Ok(())
}

/// Delivers acks and states in order, in batches of at most 32 and 64 KiB.
/// It keeps taking new events while a batch is in flight or waits to be
/// retried, so the service never blocks on a slow or absent server; a state
/// superseded by a later one still waiting is dropped.
pub async fn send_events(carrier: Arc<LongPoll>, mut rx: mpsc::Receiver<Value>) {
    let mut queue: VecDeque<Value> = VecDeque::new();
    let mut open = true;
    let mut attempt = 0u32;
    loop {
        if queue.is_empty() {
            if !open {
                return;
            }
            match rx.recv().await {
                Some(v) => queue.push_back(v),
                None => return,
            }
        }
        while let Ok(v) = rx.try_recv() {
            queue.push_back(v);
        }
        bound(&mut queue);
        let batch = take_batch(&mut queue);
        if batch.is_empty() {
            continue;
        }
        loop {
            let sent = absorb(&mut rx, &mut open, &mut queue, carrier.send(&batch)).await;
            match sent {
                Ok(()) => {
                    attempt = 0;
                    break;
                }
                Err(TransportError::TooManyEvents) => {
                    tracing::error!("event batch over the limits, dropped");
                    break;
                }
                Err(TransportError::ClockAdjusted(_)) if attempt == 0 => attempt = 1,
                Err(e) => {
                    let delay = retry_delay(attempt, sample());
                    tracing::warn!(err = %e, delay_ms = delay.as_millis(), "events not sent");
                    attempt = attempt.saturating_add(1);
                    let sleep = tokio::time::sleep(delay);
                    absorb(&mut rx, &mut open, &mut queue, sleep).await;
                }
            }
        }
    }
}

/// Runs `work` while new events keep joining the queue.
async fn absorb<F: std::future::Future>(
    rx: &mut mpsc::Receiver<Value>,
    open: &mut bool,
    queue: &mut VecDeque<Value>,
    work: F,
) -> F::Output {
    tokio::pin!(work);
    loop {
        tokio::select! {
            out = &mut work => return out,
            next = rx.recv(), if *open => match next {
                Some(v) => {
                    queue.push_back(v);
                    bound(queue);
                }
                None => *open = false,
            },
        }
    }
}

fn is_state(v: &Value) -> bool {
    v.get("kind").and_then(Value::as_str) == Some("state")
}

/// Keeps only the newest state, at the place of the earliest one, so no ack
/// ever goes before the state it follows; acks keep their order.
fn compact(queue: &mut VecDeque<Value>) {
    let (Some(first), Some(last)) = (
        queue.iter().position(is_state),
        queue.iter().rposition(is_state),
    ) else {
        return;
    };
    queue.swap(first, last);
    let mut i = 0;
    queue.retain(|v| {
        let keep = !is_state(v) || i == first;
        i += 1;
        keep
    });
}

/// Compacts, then drops the oldest acks beyond [`MAX_QUEUED_EVENTS`].
fn bound(queue: &mut VecDeque<Value>) {
    compact(queue);
    let mut dropped = 0;
    while queue.len() > MAX_QUEUED_EVENTS {
        let Some(i) = queue.iter().position(|v| !is_state(v)) else {
            break;
        };
        queue.remove(i);
        dropped += 1;
    }
    if dropped > 0 {
        tracing::warn!(dropped, "events queue full, oldest acks dropped");
    }
}

fn take_batch(queue: &mut VecDeque<Value>) -> Vec<Value> {
    // `{"envelopes":[` + `]}` + commas.
    let mut budget = MAX_EVENTS_BODY - 16;
    let mut batch = Vec::new();
    while let Some(next) = queue.front() {
        let size = next.to_string().len() + 1;
        if size > budget || batch.len() == MAX_EVENT_ENVELOPES {
            if batch.is_empty() {
                tracing::error!(size, "event over 64 KiB, dropped");
                queue.pop_front();
                continue;
            }
            break;
        }
        budget -= size;
        batch.push(queue.pop_front().expect("front exists"));
    }
    batch
}

#[cfg(test)]
mod tests;
