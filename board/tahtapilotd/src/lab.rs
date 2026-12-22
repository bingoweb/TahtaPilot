//! The remote lab (ADR 0014, PROTOCOL §11; Go: `lab.go`, `lab_linux.go`):
//! commands arrive in the poll's `lab` field and each answer goes to
//! `POST /v1/board/lab/result`; screenshots go to `/v1/board/lab/shot`.
//! Model 2 has no stage, so `press` and `reload` answer `unsupported`;
//! `shot`, `live` frames and `probe` are the desktop agent's work.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use serde_json::{Map, Value, json};
use tokio::sync::{mpsc, oneshot, watch};
use tp_protocol::v2::Controller;

use crate::daemon::sample;
use crate::logring::Ring;
use crate::service::Input;
use crate::status::VERSION;
use crate::transport::{LongPoll, retry_delay};

use tp_protocol::agent::{
    LabKind, MAX_CHUNK_CHARS as CHUNK_MAX_CHARS, MAX_FRAME_BYTES as FRAME_MAX,
    MAX_SHOT_BYTES as FULL_MAX,
};
const RESULT_MAX: usize = 64 << 10;
/// `logs` and `journal` answers are cut from the oldest line to this size.
const LINES_MAX: usize = 48 << 10;
const AGENT_TIMEOUT: Duration = Duration::from_secs(20);
const LIVE_EVERY: Duration = Duration::from_secs(3);
const LIVE_MAX_SECONDS: u64 = 600;
const KEEP_HANDLED: usize = 64;

/// A lab command id: 22 URL-safe characters, as the server makes them.
#[must_use]
pub fn valid_id(id: &str) -> bool {
    id.len() == 22
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn valid_code(code: &str) -> bool {
    (1..=32).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

#[derive(Debug, Deserialize)]
struct Command {
    id: String,
    kind: String,
    #[serde(default)]
    args: Value,
}

/// One answer, as the server stores it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Answer {
    pub id: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl Answer {
    fn ok(id: &str, data: Value) -> Self {
        Self {
            id: id.to_owned(),
            ok: true,
            error: String::new(),
            data: Some(data),
        }
    }

    fn fail(id: &str, code: &str) -> Self {
        Self {
            id: id.to_owned(),
            ok: false,
            error: code.to_owned(),
            data: None,
        }
    }
}

/// A job for the desktop agent: `shot`, `frame` or `probe`. A frame's id is
/// its live command's id with a sequence number, so a late answer to an old
/// frame never lands in a new one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    pub id: String,
    pub kind: LabKind,
}

/// The agent's answer to an [`Ask`]: screenshot chunks, then a result.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Chunk {
        id: String,
        seq: u32,
        last: bool,
        b64: String,
    },
    Done {
        id: String,
        ok: bool,
        error: Option<String>,
        data: Option<Value>,
    },
}

/// What the lab reads from the rest of the service.
pub struct Wiring {
    pub carrier: Arc<LongPoll>,
    pub ring: Arc<Ring>,
    /// The connected agent's version, `None` while none is connected.
    pub agent: watch::Receiver<Option<String>>,
    pub controller: watch::Receiver<Option<Controller>>,
    /// Asks for a self-test outside the server's requests.
    pub selftest: mpsc::Sender<()>,
    /// The service, which passes `Input::Lab` to the agent.
    pub ask: mpsc::Sender<Input>,
    pub state_dir: PathBuf,
    pub build_path: PathBuf,
}

struct Job {
    /// The lab command this job answers.
    command: String,
    kind: LabKind,
    seq: u32,
    last: bool,
    bytes: Vec<u8>,
    done: Option<oneshot::Sender<Answer>>,
}

struct Handled {
    answer: watch::Sender<Option<Answer>>,
    post: tokio::sync::Mutex<()>,
}

#[derive(Default)]
struct Live {
    until: Option<Instant>,
    id: String,
    busy: bool,
}

#[derive(Default)]
struct Shared {
    handled: HashMap<String, Arc<Handled>>,
    order: VecDeque<String>,
    jobs: HashMap<String, Job>,
    live: Live,
    frames: u64,
}

pub struct Lab {
    w: Wiring,
    start: Instant,
    timeout: Duration,
    shared: Mutex<Shared>,
    office: tokio::sync::OnceCell<String>,
    commit: std::sync::OnceLock<String>,
}

impl Lab {
    #[must_use]
    pub fn new(w: Wiring) -> Arc<Self> {
        Arc::new(Self {
            w,
            start: Instant::now(),
            timeout: AGENT_TIMEOUT,
            shared: Mutex::default(),
            office: tokio::sync::OnceCell::new(),
            commit: std::sync::OnceLock::new(),
        })
    }

    fn shared(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.shared.lock().expect("lab lock")
    }

    /// Takes polled commands and the agent's replies until both close.
    pub async fn run(
        self: Arc<Self>,
        mut commands: mpsc::Receiver<Vec<Box<RawValue>>>,
        mut replies: mpsc::Receiver<Reply>,
    ) {
        let mut live = tokio::time::interval(LIVE_EVERY);
        live.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                batch = commands.recv() => match batch {
                    Some(batch) => self.accept(&batch),
                    None => return,
                },
                Some(reply) = replies.recv() => self.reply(reply),
                _ = live.tick() => self.tick(),
            }
        }
    }

    fn accept(self: &Arc<Self>, batch: &[Box<RawValue>]) {
        for raw in batch {
            match serde_json::from_str::<Command>(raw.get()) {
                Ok(cmd) if valid_id(&cmd.id) => self.submit(cmd),
                _ => tracing::warn!("lab command rejected"),
            }
        }
    }

    /// Runs a new command once; a repeated id sends the stored answer again
    /// once it is ready.
    fn submit(self: &Arc<Self>, cmd: Command) {
        let mut shared = self.shared();
        if let Some(handled) = shared.handled.get(&cmd.id).cloned() {
            drop(shared);
            let lab = self.clone();
            tokio::spawn(async move {
                let mut rx = handled.answer.subscribe();
                let ready = rx.wait_for(Option::is_some).await.map(|a| a.clone());
                if let Ok(Some(answer)) = ready {
                    lab.post(&handled, &answer).await;
                }
            });
            return;
        }
        let handled = Arc::new(Handled {
            answer: watch::channel(None).0,
            post: tokio::sync::Mutex::new(()),
        });
        shared.handled.insert(cmd.id.clone(), handled.clone());
        shared.order.push_back(cmd.id.clone());
        // The oldest answered ones go first; a command still running stays,
        // so its resend never starts it a second time.
        let s = &mut *shared;
        while s.order.len() > KEEP_HANDLED {
            let Some(pos) = s.order.iter().position(|old| {
                s.handled
                    .get(old)
                    .is_none_or(|h| h.answer.borrow().is_some())
            }) else {
                break;
            };
            if let Some(old) = s.order.remove(pos) {
                s.handled.remove(&old);
            }
        }
        drop(shared);
        let lab = self.clone();
        tokio::spawn(async move {
            let answer = lab.execute(&cmd).await;
            handled.answer.send_replace(Some(answer.clone()));
            lab.post(&handled, &answer).await;
        });
    }

    async fn post(&self, handled: &Handled, answer: &Answer) {
        let _one_at_a_time = handled.post.lock().await;
        let body = match serde_json::to_vec(answer) {
            Ok(body) if body.len() <= RESULT_MAX => body,
            _ => {
                tracing::warn!(id = answer.id, "lab result over 64 KiB");
                let small = Answer::fail(&answer.id, "too_large");
                serde_json::to_vec(&small).expect("a small answer serialises")
            }
        };
        for attempt in 0..3 {
            if attempt > 0 {
                tokio::time::sleep(retry_delay(attempt - 1, sample())).await;
            }
            match self
                .w
                .carrier
                .call(
                    "POST",
                    "/v1/board/lab/result",
                    Some((body.clone(), "application/json")),
                )
                .await
            {
                Ok(a) if a.signed && a.status.as_u16() == 204 => return,
                // The server no longer knows the command.
                Ok(a) if a.status.as_u16() == 404 => return,
                Ok(a) => tracing::warn!(status = a.status.as_u16(), "lab result refused"),
                Err(e) => tracing::warn!(err = %e, "lab result post failed"),
            }
        }
    }

    async fn execute(self: &Arc<Self>, cmd: &Command) -> Answer {
        let id = cmd.id.as_str();
        match cmd.kind.as_str() {
            "info" => Answer::ok(id, self.info().await),
            "logs" => {
                let lines = self.w.ring.latest(lines_arg(&cmd.args));
                fit(id, lines.iter().map(|l| json!(l)).collect())
            }
            "journal" => journal(id, lines_arg(&cmd.args)).await,
            "root" => root(id, &cmd.args, std::path::Path::new(ROOT_SOCKET)).await,
            "selftest" => match self.w.selftest.try_send(()) {
                // Full: a run is already queued and covers this one.
                Ok(()) | Err(mpsc::error::TrySendError::Full(())) => {
                    Answer::ok(id, json!({ "started": true }))
                }
                Err(mpsc::error::TrySendError::Closed(())) => Answer::fail(id, "unsupported"),
            },
            "live" => self.live(id, &cmd.args),
            "shot" => self.agent_job(id, LabKind::Shot, "full").await,
            "probe" => self.agent_job(id, LabKind::Probe, "full").await,
            _ => Answer::fail(id, "unknown_kind"),
        }
    }

    fn live(&self, id: &str, args: &Value) -> Answer {
        let seconds = args
            .get("seconds")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            .min(LIVE_MAX_SECONDS);
        let mut shared = self.shared();
        if seconds == 0 {
            shared.live.until = None;
            shared.live.id.clear();
            return Answer::ok(id, json!({ "until": 0 }));
        }
        shared.live.until = Some(Instant::now() + Duration::from_secs(seconds));
        id.clone_into(&mut shared.live.id);
        let until = self.w.carrier.now_ms().saturating_add(seconds * 1000);
        Answer::ok(id, json!({ "until": until }))
    }

    /// Every three seconds while live: one frame, never two at once.
    fn tick(self: &Arc<Self>) {
        let id = {
            let mut shared = self.shared();
            let live = &mut shared.live;
            match live.until {
                Some(until) if Instant::now() < until => {}
                Some(_) => {
                    *live = Live::default();
                    return;
                }
                None => return,
            }
            if live.busy {
                return;
            }
            live.busy = true;
            live.id.clone()
        };
        let lab = self.clone();
        tokio::spawn(async move {
            let _ = lab.agent_job(&id, LabKind::Frame, "live").await;
            lab.shared().live.busy = false;
        });
    }

    /// Asks the agent and waits up to 20 s; screenshots are then uploaded.
    /// Losing the agent fails the job at once with `shell_offline`.
    async fn agent_job(&self, id: &str, kind: LabKind, part: &str) -> Answer {
        let mut agent = self.w.agent.clone();
        if agent.borrow_and_update().is_none() {
            return Answer::fail(id, "shell_offline");
        }
        let (done, wait) = oneshot::channel();
        let key = {
            let mut shared = self.shared();
            let key = if kind == LabKind::Frame {
                shared.frames += 1;
                format!("{id}.{}", shared.frames)
            } else {
                id.to_owned()
            };
            let job = Job {
                command: id.to_owned(),
                kind,
                seq: 0,
                last: false,
                bytes: Vec::new(),
                done: Some(done),
            };
            shared.jobs.insert(key.clone(), job);
            key
        };
        let ask = Input::Lab(Ask {
            id: key.clone(),
            kind,
        });
        let answer = if self.w.ask.try_send(ask).is_err() {
            Answer::fail(id, "shell_offline")
        } else {
            tokio::select! {
                answer = wait => answer.unwrap_or_else(|_| Answer::fail(id, "shell_timeout")),
                () = tokio::time::sleep(self.timeout) => Answer::fail(id, "shell_timeout"),
                _ = agent.wait_for(Option::is_none) => Answer::fail(id, "shell_offline"),
            }
        };
        let job = self.shared().jobs.remove(&key);
        if !answer.ok || kind == LabKind::Probe {
            return answer;
        }
        let bytes = job.map_or_else(Vec::new, |j| j.bytes);
        if part == "live" && !self.live_is(id) {
            return Answer::fail(id, "capture_failed");
        }
        let path = format!("/v1/board/lab/shot?id={id}&part={part}");
        match self
            .w
            .carrier
            .call("POST", &path, Some((bytes, "image/jpeg")))
            .await
        {
            Ok(a) if a.signed && a.status.as_u16() == 204 => answer,
            Ok(a) => {
                tracing::warn!(part, status = a.status.as_u16(), "lab shot upload refused");
                Answer::fail(id, "upload_failed")
            }
            Err(e) => {
                tracing::warn!(part, err = %e, "lab shot upload failed");
                Answer::fail(id, "upload_failed")
            }
        }
    }

    fn live_is(&self, id: &str) -> bool {
        let shared = self.shared();
        shared.live.id == id && shared.live.until.is_some_and(|u| Instant::now() < u)
    }

    /// Applies one agent reply to its job; a broken chunk fails the job.
    fn reply(&self, reply: Reply) {
        let mut shared = self.shared();
        match reply {
            Reply::Chunk { id, seq, last, b64 } => {
                let Some(job) = open_job(&mut shared.jobs, &id) else {
                    return;
                };
                let limit = if job.kind == LabKind::Frame {
                    FRAME_MAX
                } else {
                    FULL_MAX
                };
                let chunk = (b64.len() <= CHUNK_MAX_CHARS && seq == job.seq && !job.last)
                    .then(|| base64::engine::general_purpose::STANDARD.decode(&b64).ok())
                    .flatten()
                    .filter(|c| job.bytes.len() + c.len() <= limit);
                if let Some(chunk) = chunk {
                    job.bytes.extend_from_slice(&chunk);
                    job.seq += 1;
                    job.last = last;
                } else {
                    let answer = Answer::fail(&job.command, "bad_shot");
                    finish(job, answer);
                }
            }
            Reply::Done {
                id,
                ok,
                error,
                data,
            } => {
                let Some(job) = open_job(&mut shared.jobs, &id) else {
                    return;
                };
                let command = job.command.as_str();
                let answer = if !ok {
                    let code = error.filter(|c| valid_code(c));
                    Answer::fail(command, code.as_deref().unwrap_or("capture_failed"))
                } else if job.kind != LabKind::Probe && (!job.last || job.bytes.is_empty()) {
                    Answer::fail(command, "bad_shot")
                } else {
                    Answer::ok(command, data.unwrap_or_else(|| Value::Object(Map::new())))
                };
                finish(job, answer);
            }
        }
    }

    async fn info(&self) -> Value {
        let mut data = Map::new();
        data.insert("version".into(), VERSION.into());
        // What the computer program asks first: the lab's `root` is a shell
        // here and PowerShell on a Windows board (ADR 0041).
        let platform = if cfg!(windows) { "windows" } else { "linux" };
        data.insert("platform".into(), platform.into());
        data.insert("uptimeS".into(), self.start.elapsed().as_secs().into());
        let (endpoint, last) = self.w.carrier.last_poll().unwrap_or(("", 0));
        data.insert("endpoint".into(), endpoint.into());
        data.insert("lastPollMs".into(), last.into());
        let agent = self.w.agent.borrow().clone();
        data.insert("shellConnected".into(), agent.is_some().into());
        data.insert("shellVersion".into(), agent.unwrap_or_default().into());
        data.insert("screen".into(), "".into());
        data.insert("office".into(), self.office().await.into());
        let controlled = self.w.controller.borrow().is_some();
        data.insert("controlled".into(), controlled.into());
        let vault = self.w.state_dir.join("vault");
        let build = self.w.build_path.clone();
        let cached = self.commit.get().cloned();
        let (commit, system) = tokio::task::spawn_blocking(move || {
            (
                cached.unwrap_or_else(|| build_commit(&build)),
                system_facts(&vault),
            )
        })
        .await
        .unwrap_or_default();
        let commit = self.commit.get_or_init(|| commit).clone();
        data.insert("commit".into(), commit.into());
        data.extend(system);
        Value::Object(data)
    }

    async fn office(&self) -> String {
        self.office
            .get_or_init(|| async {
                let out = run("soffice", &["--version"], Duration::from_secs(10)).await;
                out.and_then(|o| o.lines().next().map(|l| l.trim().to_owned()))
                    .unwrap_or_default()
            })
            .await
            .clone()
    }
}

/// The release's commit from `build.json` (at most 4 KiB).
fn build_commit(path: &std::path::Path) -> String {
    #[derive(Deserialize)]
    struct Build {
        #[serde(default)]
        commit: String,
    }
    let read = || -> Option<String> {
        let mut raw = Vec::new();
        std::io::Read::read_to_end(
            &mut std::io::Read::take(std::fs::File::open(path).ok()?, 4096),
            &mut raw,
        )
        .ok()?;
        Some(serde_json::from_slice::<Build>(&raw).ok()?.commit)
    };
    read().unwrap_or_default()
}

/// The job an agent reply belongs to, while it still waits.
fn open_job<'a>(jobs: &'a mut HashMap<String, Job>, id: &str) -> Option<&'a mut Job> {
    jobs.get_mut(id).filter(|j| j.done.is_some())
}

fn finish(job: &mut Job, answer: Answer) {
    if let Some(done) = job.done.take() {
        let _ = done.send(answer);
    }
}

fn lines_arg(args: &Value) -> usize {
    let n = args.get("lines").and_then(Value::as_u64).unwrap_or(1);
    usize::try_from(n.clamp(1, 500)).unwrap_or(500)
}

/// A program with a clean environment, no input, killed when dropped.
fn command(program: &str, args: &[&str]) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(program);
    cmd.args(args)
        .env_clear()
        .env("LC_ALL", "C")
        .env("PATH", "/usr/bin:/bin")
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
    cmd
}

/// A program's standard output when it succeeds in time.
async fn run(program: &str, args: &[&str], limit: Duration) -> Option<String> {
    let out = tokio::time::timeout(limit, command(program, args).output())
        .await
        .ok()?
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The service's units in this boot's journal.
async fn journal(id: &str, lines: usize) -> Answer {
    let n = format!("--lines={lines}");
    let args = [
        "--unit=tahtapilotd.service",
        "--unit=tahtapilot-update.service",
        "--unit=tahtapilot-system-update.service",
        "--unit=tahtapilot-root@*.service",
        "--boot",
        "--no-pager",
        "--output=short-iso",
        n.as_str(),
    ];
    let limit = Duration::from_secs(10);
    let out = match tokio::time::timeout(limit, command("journalctl", &args).output()).await {
        Err(_) => return Answer::fail(id, "journal_timeout"),
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => {
            return Answer::fail(id, "unsupported");
        }
        Ok(Err(_)) => return Answer::fail(id, "journal_failed"),
        Ok(Ok(out)) => out,
    };
    if !out.status.success() {
        return Answer::fail(id, "journal_failed");
    }
    let text = String::from_utf8_lossy(&out.stdout);
    fit(id, text.lines().map(Value::from).collect())
}

/// The helper's longest run (`tahtapilot-root` `MAX_SECONDS`).
pub(crate) const ROOT_MAX_SECONDS: u64 = 300;
/// Where `tahtapilot-root.socket` listens (packaging/debian).
const ROOT_SOCKET: &str = "/run/tahtapilot-root.sock";

/// One command as root through `tahtapilot-root` (owner decision
/// 2026-12-17: the lab runs any command on the owner's board). The helper
/// checks, runs and logs it; its JSON answer is passed on as it is.
async fn root(id: &str, args: &Value, socket: &std::path::Path) -> Answer {
    let Some(cmd) = args.get("cmd").and_then(Value::as_str) else {
        return Answer::fail(id, "bad_args");
    };
    let seconds = args
        .get("timeoutS")
        .and_then(Value::as_u64)
        .unwrap_or(60)
        .clamp(1, ROOT_MAX_SECONDS);
    let request = json!({ "cmd": cmd, "timeoutS": seconds }).to_string();
    let limit = Duration::from_secs(seconds + 15);
    match tokio::time::timeout(limit, root_call(socket, request)).await {
        Err(_) => Answer::fail(id, "root_timeout"),
        Ok(Err(e))
            if matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
            ) =>
        {
            tracing::warn!(err = %e, "root helper not installed");
            Answer::fail(id, "unsupported")
        }
        Ok(Err(e)) => {
            tracing::warn!(err = %e, "root helper failed");
            Answer::fail(id, "root_failed")
        }
        // Closed without a word: over the socket's MaxConnections, or refused.
        Ok(Ok(raw)) if raw.is_empty() => {
            tracing::warn!("root helper closed without an answer");
            Answer::fail(id, "root_busy")
        }
        Ok(Ok(raw)) => match serde_json::from_slice::<Value>(&raw) {
            Ok(data) if data.is_object() => Answer::ok(id, data),
            _ => {
                tracing::warn!(bytes = raw.len(), "root helper answer unreadable");
                Answer::fail(id, "root_failed")
            }
        },
    }
}

#[cfg(unix)]
async fn root_call(socket: &std::path::Path, request: String) -> std::io::Result<Vec<u8>> {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let mut stream = tokio::net::UnixStream::connect(socket).await?;
    stream.write_all(request.as_bytes()).await?;
    stream.shutdown().await?;
    let mut out = Vec::new();
    stream.take(RESULT_MAX as u64).read_to_end(&mut out).await?;
    Ok(out)
}

/// A Windows board has no helper: the service is `LocalSystem` already.
#[cfg(windows)]
async fn root_call(_: &std::path::Path, request: String) -> std::io::Result<Vec<u8>> {
    crate::winroot::run(&request).await
}

/// `{lines}` cut from the oldest line until the answer fits [`LINES_MAX`];
/// a cut answer says `truncated`.
fn fit(id: &str, lines: Vec<Value>) -> Answer {
    let mut lines: VecDeque<Value> = lines.into();
    let mut truncated = false;
    loop {
        let answer = Answer::ok(id, lines_data(&lines, truncated));
        if lines.is_empty() || serde_json::to_vec(&answer).map_or(0, |b| b.len()) <= LINES_MAX {
            return answer;
        }
        truncated = true;
        lines.pop_front();
    }
}

fn lines_data(lines: &VecDeque<Value>, truncated: bool) -> Value {
    let mut data = json!({ "lines": lines });
    if truncated {
        data["truncated"] = true.into();
    }
    data
}

/// OS name, memory, disk, load and the service's own health (Linux only;
/// elsewhere only what exists).
fn system_facts(vault: &std::path::Path) -> Map<String, Value> {
    let mut data = Map::new();
    data.insert("os".into(), os_name(&read("/etc/os-release")).into());
    let meminfo = read("/proc/meminfo");
    for (key, name) in [
        ("MemTotal:", "memTotalMB"),
        ("MemAvailable:", "memAvailableMB"),
    ] {
        if let Some(kb) = meminfo.lines().find_map(|l| {
            let mut f = l.split_whitespace();
            (f.next() == Some(key)).then(|| f.next()?.parse::<i64>().ok())?
        }) {
            data.insert(name.into(), (kb / 1024).into());
        }
    }
    if let Some(mb) = disk_free_mb() {
        data.insert("diskFreeMB".into(), mb.into());
    }
    let health = health(std::path::Path::new("/proc"), vault);
    if !health.is_empty() {
        data.insert("health".into(), Value::Object(health));
    }
    if let Some(load) = read("/proc/loadavg")
        .split_whitespace()
        .next()
        .and_then(|v| v.parse::<f64>().ok())
    {
        data.insert("load1".into(), load.into());
    }
    data
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn os_name(release: &str) -> String {
    release
        .lines()
        .find_map(|l| l.strip_prefix("PRETTY_NAME="))
        .map_or_else(String::new, |v| {
            v.strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(v)
                .to_owned()
        })
}

#[cfg(unix)]
fn disk_free_mb() -> Option<u64> {
    let st = rustix::fs::statvfs("/").ok()?;
    Some(st.f_bavail.saturating_mul(st.f_frsize) >> 20)
}

#[cfg(not(unix))]
fn disk_free_mb() -> Option<u64> {
    None
}

/// The service's resident memory and open files, and the vault's size.
fn health(proc: &std::path::Path, vault: &std::path::Path) -> Map<String, Value> {
    let mut health = Map::new();
    let status = std::fs::read_to_string(proc.join("self/status")).unwrap_or_default();
    if let Some(kb) = status.lines().find_map(|l| {
        l.strip_prefix("VmRSS:")?
            .split_whitespace()
            .next()?
            .parse::<i64>()
            .ok()
    }) {
        health.insert("daemonRssMB".into(), (kb / 1024).into());
    }
    if let Ok(entries) = std::fs::read_dir(vault) {
        let (mut count, mut total, mut sized) = (0i64, 0u64, true);
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if !kind.is_file() {
                continue;
            }
            count += 1;
            match entry.metadata() {
                Ok(m) => total += m.len(),
                Err(_) => sized = false,
            }
        }
        health.insert("vaultFiles".into(), count.into());
        if sized {
            health.insert("vaultMB".into(), (total >> 20).into());
        }
    }
    if let Ok(fds) = std::fs::read_dir(proc.join("self/fd")) {
        health.insert("openFds".into(), fds.count().into());
    }
    health
}

#[cfg(test)]
mod tests;
