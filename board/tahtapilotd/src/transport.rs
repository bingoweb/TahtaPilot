//! Signed requests to the server (ADR 0004 long-poll; Go: `board.LongPoll`).
//! Every request is signed with the board key and carries a random nonce;
//! every answer the board acts on must carry the server's signature over that
//! exact request. The cursor file (`poll_cursor.json`) is the Go service's.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{SigningKey, VerifyingKey};
use reqwest::{Client, Response, StatusCode, Url};
use serde::Deserialize;
use serde_json::value::RawValue;
use tp_protocol::{
    Envelope, HEADER_SERVER_SIG, MAX_CURSOR, MAX_EVENT_ENVELOPES, MAX_EVENTS_BODY, MAX_POLL_BODY,
    MAX_POLL_ENVELOPES,
};
use tp_signing::{HEADER_BOARD, HEADER_SIG, HEADER_TIME, write_file_atomic};

use crate::config::endpoint_url;
use crate::endpoints::Endpoints;
use crate::net;

/// How long the board asks the server to hold a poll (`wait=`).
const POLL_WAIT: u64 = 25;
/// The wait plus a slow line. A line that died under an open poll is given up
/// on in under a minute, so a pairing's digits are not stuck behind it.
pub const POLL_REQUEST_TIMEOUT: Duration = Duration::from_secs(POLL_WAIT + 20);
/// Every other call is answered at once. A line that died under the open
/// connection must not hold the board's facts back for a whole poll.
const CALL_TIMEOUT: Duration = Duration::from_secs(15);
/// Events are answered after the server has passed them on, and a phone on a
/// slow line makes it wait several seconds for each.
const EVENTS_TIMEOUT: Duration = Duration::from_secs(40);
/// A picture gets a second more for every this many bytes (a slow line).
const SLOW_LINE: usize = 32 * 1024;
pub const CURSOR_FILE: &str = "poll_cursor.json";
/// The state model this service speaks (ADR 0020).
pub const STATE_MODEL: &str = "2";
/// The largest answer to a signed call other than a poll.
pub const MAX_CALL_BODY: usize = 4096;
/// A signed `401 clock_skew` body is shorter than this.
const MAX_SKEW_BODY: usize = 1023;

#[derive(Debug)]
pub enum TransportError {
    NoEndpoint(String),
    Network(String),
    /// An answer the protocol does not allow, with its HTTP status.
    Status(u16),
    BadResponse(&'static str),
    Signature,
    /// The server said our clock was off; it is corrected, retry. Carries the
    /// new offset in ms when it moved by a second or more.
    ClockAdjusted(Option<i64>),
    TooManyEvents,
    Disk(std::io::Error),
}

impl std::fmt::Display for TransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoEndpoint(e) => write!(f, "no healthy server endpoint: {e}"),
            Self::Network(e) => write!(f, "network: {e}"),
            Self::Status(s) => write!(f, "unexpected server status (HTTP {s})"),
            Self::BadResponse(what) => write!(f, "unexpected server response: {what}"),
            Self::Signature => f.write_str("server response signature invalid"),
            Self::ClockAdjusted(_) => f.write_str("board clock adjusted from server"),
            Self::TooManyEvents => f.write_str("too many events in one request"),
            Self::Disk(e) => write!(f, "state file: {e}"),
        }
    }
}

impl std::error::Error for TransportError {}

/// What one poll brought besides envelopes.
#[derive(Debug, Default)]
pub struct Polled {
    pub envelopes: Vec<Envelope>,
    /// Update signal (release number), 0 when none.
    pub update: i64,
    /// A requested self-test (its request time), 0 when none.
    pub selftest: i64,
    /// Lab commands, raw.
    pub lab: Vec<Box<RawValue>>,
    /// The new clock offset in milliseconds when it moved by a second or more.
    pub clock_moved: Option<i64>,
}

/// An answer to a signed call. `signed` is false only for a 4xx the server
/// sends unsigned (a refused request, `not_found`); act on nothing else.
#[derive(Debug)]
pub struct Answer {
    pub status: StatusCode,
    pub signed: bool,
    pub body: Vec<u8>,
}

#[derive(Default)]
struct PollState {
    loaded: bool,
    cursor: i64,
    persisted: i64,
    failures: u32,
    offset_ms: i64,
    clock_known: bool,
    last_main: Option<bool>,
    last_poll_ms: u64,
}

pub struct LongPoll {
    endpoints: Arc<Endpoints>,
    key: SigningKey,
    board_id: String,
    server_key: VerifyingKey,
    state_dir: PathBuf,
    client: Client,
    downloads: Client,
    receive: tokio::sync::Mutex<()>,
    state: Mutex<PollState>,
}

fn call_timeout(body: usize) -> Duration {
    CALL_TIMEOUT + Duration::from_secs((body / SLOW_LINE) as u64)
}

/// A signed request: its signed URI and header values.
struct Signed {
    uri: String,
    time: String,
    sig: String,
}

/// See [`LongPoll::signed_get`].
pub struct SignedGet {
    pub url: String,
    pub board: String,
    pub time: String,
    pub sig: String,
}

/// One signed request to make.
struct Call<'a> {
    method: &'static str,
    /// Path and query, without the nonce.
    path: &'a str,
    body: Option<(Vec<u8>, &'static str)>,
    limit: usize,
    /// Every answer must be signed (polls and events).
    signed_only: bool,
    timeout: Duration,
}

impl LongPoll {
    #[must_use]
    pub fn new(
        endpoints: Arc<Endpoints>,
        key: SigningKey,
        board_id: String,
        server_key: VerifyingKey,
        state_dir: PathBuf,
    ) -> Self {
        Self {
            endpoints,
            key,
            board_id,
            server_key,
            state_dir,
            client: net::client(POLL_REQUEST_TIMEOUT),
            downloads: net::download_client(),
            receive: tokio::sync::Mutex::new(()),
            state: Mutex::new(PollState::default()),
        }
    }

    /// A signed `GET` made outside this carrier (the tunnel's WebSockets):
    /// the full URL on the current server address and its header values.
    /// `None` while no server address has been chosen.
    #[must_use]
    pub fn signed_get(&self, path: &str) -> Option<SignedGet> {
        let origin = self.endpoints.current()?;
        let signed = self.sign("GET", path, b"");
        Some(SignedGet {
            url: endpoint_url(&origin, &signed.uri),
            board: self.board_id.clone(),
            time: signed.time,
            sig: signed.sig,
        })
    }

    /// Whether a tunnel `open` carries the server's signature for this board,
    /// made within the clock skew of the server-corrected time.
    #[must_use]
    pub fn tunnel_open_signed(&self, id: &str, at: i64, sig: &str) -> bool {
        tp_signing::verify_tunnel_open(&self.server_key, &self.board_id, id, at, sig, self.now())
            .is_ok()
    }

    fn state(&self) -> std::sync::MutexGuard<'_, PollState> {
        self.state.lock().expect("poll state lock")
    }

    /// The server-corrected time.
    #[must_use]
    pub fn now(&self) -> SystemTime {
        let offset = self.state().offset_ms;
        let step = Duration::from_millis(offset.unsigned_abs());
        let base = SystemTime::now();
        if offset >= 0 {
            base + step
        } else {
            base - step
        }
    }

    /// The server-corrected time in Unix milliseconds.
    #[must_use]
    pub fn now_ms(&self) -> u64 {
        u64::try_from(unix_ms(self.now())).unwrap_or(0)
    }

    /// The clock offset in milliseconds, once the server has told it.
    #[must_use]
    pub fn clock_offset(&self) -> Option<i64> {
        let s = self.state();
        s.clock_known.then_some(s.offset_ms)
    }

    /// The last verified poll: `"main"` or `"fallback"`, and its duration.
    #[must_use]
    pub fn last_poll(&self) -> Option<(&'static str, u64)> {
        let s = self.state();
        s.last_main
            .map(|main| (if main { "main" } else { "fallback" }, s.last_poll_ms))
    }

    fn adjust_clock(&self, server_ms: i64) -> Option<i64> {
        if server_ms <= 0 {
            return None;
        }
        let next = server_ms.saturating_sub(unix_ms(SystemTime::now()));
        let mut s = self.state();
        let (old, known) = (s.offset_ms, s.clock_known);
        s.offset_ms = next;
        s.clock_known = true;
        (!known || next.abs_diff(old) >= 1000).then_some(next)
    }

    async fn load_cursor(&self) -> Result<(), TransportError> {
        if self.state().loaded {
            return Ok(());
        }
        let path = self.state_dir.join(CURSOR_FILE);
        let cursor = match tokio::fs::read(&path).await {
            Ok(data) => parse_cursor(&data).unwrap_or_else(|| {
                tracing::warn!("poll cursor reset");
                0
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0,
            Err(e) => return Err(TransportError::Disk(e)),
        };
        let mut s = self.state();
        s.cursor = cursor;
        s.persisted = cursor;
        s.loaded = true;
        Ok(())
    }

    /// Writes the cursor (atomic, fsynced) off the runtime thread.
    async fn save_cursor(&self, cursor: i64) -> Result<(), TransportError> {
        let path = self.state_dir.join(CURSOR_FILE);
        let data = format!("{{\"cursor\":{cursor}}}\n");
        tokio::task::spawn_blocking(move || write_file_atomic(&path, data.as_bytes(), 0o600))
            .await
            .map_err(|e| TransportError::Disk(std::io::Error::other(e)))?
            .map_err(TransportError::Disk)?;
        let mut s = self.state();
        s.cursor = cursor;
        s.persisted = cursor;
        Ok(())
    }

    async fn endpoint(&self) -> Result<Url, TransportError> {
        if let Some(url) = self.endpoints.current() {
            return Ok(url);
        }
        self.endpoints
            .select()
            .await
            .map_err(|e| TransportError::NoEndpoint(e.0))
    }

    /// Counts a failure; after three in a row the next endpoint is tried.
    async fn failed(&self, url: &Url, err: TransportError) -> TransportError {
        let skip = {
            let mut s = self.state();
            s.failures += 1;
            let skip = s.failures >= 3;
            if skip {
                s.failures = 0;
            }
            skip
        };
        if skip && let Err(e) = self.endpoints.skip(url).await {
            tracing::warn!(err = %e, "no other server endpoint");
        }
        err
    }

    fn succeeded(&self) {
        self.state().failures = 0;
    }

    fn sign(&self, method: &str, path: &str, body: &[u8]) -> Signed {
        let uri = with_nonce(path);
        let (time, sig) = tp_signing::sign(&self.key, method, &uri, self.now(), body);
        Signed { uri, time, sig }
    }

    fn verify(
        &self,
        method: &str,
        signed: &Signed,
        response: &Response,
        body: &[u8],
    ) -> Result<(), TransportError> {
        let values: Vec<&str> = response
            .headers()
            .get_all(HEADER_SERVER_SIG)
            .iter()
            .map(|v| v.to_str().unwrap_or(""))
            .collect();
        tp_signing::verify_response(
            &self.server_key,
            &values,
            method,
            &signed.uri,
            &self.board_id,
            &signed.time,
            &signed.sig,
            response.status().as_u16(),
            body,
        )
        .map_err(|_| TransportError::Signature)
    }

    fn build(
        &self,
        client: &Client,
        url: &Url,
        method: &str,
        signed: &Signed,
        body: Option<(Vec<u8>, &'static str)>,
    ) -> reqwest::RequestBuilder {
        let target = endpoint_url(url, &signed.uri);
        let request = match body {
            Some((body, content_type)) => client
                .post(target)
                .header("Content-Type", content_type)
                .body(body),
            None if method == "POST" => client.post(target),
            None => client.get(target),
        };
        request
            .header(HEADER_BOARD, &self.board_id)
            .header(HEADER_TIME, &signed.time)
            .header(HEADER_SIG, &signed.sig)
    }

    /// Sends one signed call and returns its verified answer, whatever its
    /// status. A signed `401 clock_skew` corrects the clock instead. Network,
    /// size and signature failures count toward the endpoint switch.
    async fn exchange(&self, call: Call<'_>) -> Result<(Url, Answer), TransportError> {
        let url = self.endpoint().await?;
        let body_bytes = call.body.as_ref().map_or(&[][..], |(b, _)| b.as_slice());
        let signed = self.sign(call.method, call.path, body_bytes);
        let request = self
            .build(&self.client, &url, call.method, &signed, call.body)
            .timeout(call.timeout);
        let mut response = match request.send().await {
            Ok(r) => r,
            Err(e) => {
                let err = TransportError::Network(net::describe(&e));
                return Err(self.failed(&url, err).await);
            }
        };
        let skew = response.status() == StatusCode::UNAUTHORIZED;
        let limit = if skew { MAX_SKEW_BODY } else { call.limit };
        let Ok(body) = net::read_limited(&mut response, limit).await else {
            let err = TransportError::BadResponse("response body");
            return Err(self.failed(&url, err).await);
        };
        let verified = self.verify(call.method, &signed, &response, &body);
        if skew {
            if verified.is_ok()
                && let Some(server_ms) = clock_skew(&body)
            {
                let moved = self.adjust_clock(server_ms);
                self.succeeded();
                return Err(TransportError::ClockAdjusted(moved));
            }
            return Err(self.failed(&url, TransportError::Status(401)).await);
        }
        let status = response.status();
        if let Err(e) = verified {
            if status.is_client_error() && !call.signed_only {
                let answer = Answer {
                    status,
                    signed: false,
                    body,
                };
                return Ok((url, answer));
            }
            return Err(self.failed(&url, e).await);
        }
        let answer = Answer {
            status,
            signed: true,
            body,
        };
        Ok((url, answer))
    }

    /// One long poll: blocks until the server has envelopes or the hold ends.
    ///
    /// # Errors
    /// See [`TransportError`]; [`TransportError::ClockAdjusted`] asks for a retry.
    pub async fn receive(&self) -> Result<Polled, TransportError> {
        let _one = self.receive.lock().await;
        self.load_cursor().await?;
        let (cursor, unsaved) = {
            let s = self.state();
            (s.cursor, s.cursor != s.persisted)
        };
        if unsaved {
            self.save_cursor(cursor).await?;
        }
        let started = Instant::now();
        let path = format!(
            "/v1/board/poll?cursor={cursor}&clock=1&lab=1&film=1&model={STATE_MODEL}&wait={POLL_WAIT}"
        );
        let call = Call {
            method: "GET",
            path: &path,
            body: None,
            limit: MAX_POLL_BODY,
            signed_only: true,
            timeout: POLL_REQUEST_TIMEOUT,
        };
        let (url, answer) = self.exchange(call).await?;
        match answer.status {
            StatusCode::OK => {}
            StatusCode::CONFLICT => {
                if !cursor_ahead(&answer.body) {
                    let err = TransportError::BadResponse("cursor_ahead");
                    return Err(self.failed(&url, err).await);
                }
                self.save_cursor(0).await?;
                tracing::warn!("poll cursor reset");
                self.succeeded();
                return Ok(Polled::default());
            }
            other => {
                let err = TransportError::Status(other.as_u16());
                return Err(self.failed(&url, err).await);
            }
        }
        let Some(response) = parse_poll(&answer.body, cursor) else {
            let err = TransportError::BadResponse("poll body");
            return Err(self.failed(&url, err).await);
        };
        let clock_moved = self.adjust_clock(response.server_time);
        let mut envelopes = Vec::with_capacity(response.envelopes.len());
        for (i, raw) in response.envelopes.iter().enumerate() {
            match tp_protocol::decode(raw.get().as_bytes()) {
                Ok(env) => envelopes.push(env),
                Err(e) => tracing::warn!(index = i + 1, err = %e, "invalid poll envelope"),
            }
        }
        {
            let mut s = self.state();
            s.last_main = Some(self.endpoints.is_main(&url));
            s.last_poll_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            s.cursor = response.cursor;
            s.failures = 0;
        }
        Ok(Polled {
            envelopes,
            update: response.update,
            selftest: response.selftest,
            lab: response.lab,
            clock_moved,
        })
    }

    /// Delivers acks and state envelopes (1 to 32, body ≤ 64 KiB).
    ///
    /// # Errors
    /// See [`TransportError`].
    pub async fn send(&self, envelopes: &[serde_json::Value]) -> Result<(), TransportError> {
        if envelopes.is_empty() || envelopes.len() > MAX_EVENT_ENVELOPES {
            return Err(TransportError::TooManyEvents);
        }
        let body = serde_json::json!({ "envelopes": envelopes })
            .to_string()
            .into_bytes();
        if body.len() > MAX_EVENTS_BODY {
            return Err(TransportError::TooManyEvents);
        }
        let call = Call {
            method: "POST",
            path: "/v1/board/events",
            body: Some((body, "application/json")),
            limit: 0,
            signed_only: true,
            timeout: EVENTS_TIMEOUT,
        };
        let (url, answer) = self.exchange(call).await?;
        if answer.status != StatusCode::NO_CONTENT {
            let err = TransportError::Status(answer.status.as_u16());
            return Err(self.failed(&url, err).await);
        }
        self.succeeded();
        Ok(())
    }

    /// A signed call; any verified status comes back, and an unsigned 4xx
    /// with `signed: false` (frames, invites, pairing decisions). The body is
    /// at most [`MAX_CALL_BODY`] bytes.
    ///
    /// # Errors
    /// Network, signature, size and clock failures.
    pub async fn call(
        &self,
        method: &'static str,
        path: &str,
        body: Option<(Vec<u8>, &'static str)>,
    ) -> Result<Answer, TransportError> {
        let timeout = call_timeout(body.as_ref().map_or(0, |(b, _)| b.len()));
        let call = Call {
            method,
            path,
            body,
            limit: MAX_CALL_BODY,
            signed_only: false,
            timeout,
        };
        let (_, answer) = self.exchange(call).await?;
        // Only a verified answer proves the endpoint is the server.
        if answer.signed {
            self.succeeded();
        }
        Ok(answer)
    }

    /// Starts a signed material download from `offset`. The bytes are not
    /// signed: their size and SHA-256 came in the signed poll and the caller
    /// checks them.
    ///
    /// # Errors
    /// Network failures and statuses other than 200 and 206.
    pub async fn material(
        &self,
        material_id: &str,
        offset: u64,
    ) -> Result<Response, TransportError> {
        let url = self.endpoint().await?;
        let signed = self.sign("GET", &format!("/v1/board/material/{material_id}"), b"");
        let mut request = self.build(&self.downloads, &url, "GET", &signed, None);
        if offset > 0 {
            request = request.header("Range", format!("bytes={offset}-"));
        }
        let response = match request.send().await {
            Ok(r) => r,
            Err(e) => {
                let err = TransportError::Network(net::describe(&e));
                return Err(self.failed(&url, err).await);
            }
        };
        let status = response.status();
        if status.is_server_error() {
            let err = TransportError::Status(status.as_u16());
            return Err(self.failed(&url, err).await);
        }
        if status != StatusCode::OK && status != StatusCode::PARTIAL_CONTENT {
            return Err(TransportError::Status(status.as_u16()));
        }
        if status == StatusCode::PARTIAL_CONTENT {
            let prefix = format!("bytes {offset}-");
            let range_ok = response
                .headers()
                .get("Content-Range")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v.starts_with(&prefix));
            if !range_ok {
                return Err(TransportError::BadResponse("content-range"));
            }
        }
        self.succeeded();
        Ok(response)
    }

    /// What has come of a file after its first `from` bytes; an empty answer
    /// when nothing more came for a while. Unsigned, as in [`Self::material`].
    ///
    /// # Errors
    /// Network failures and statuses other than 200 and 204.
    pub async fn stream(&self, material_id: &str, from: u64) -> Result<Response, TransportError> {
        let url = self.endpoint().await?;
        let path = format!("/v1/board/stream?id={material_id}&from={from}");
        let signed = self.sign("GET", &path, b"");
        let request = self.build(&self.downloads, &url, "GET", &signed, None);
        let response = match request.send().await {
            Ok(r) => r,
            Err(e) => {
                let err = TransportError::Network(net::describe(&e));
                return Err(self.failed(&url, err).await);
            }
        };
        let status = response.status();
        let err = TransportError::Status(status.as_u16());
        if status.is_server_error() {
            return Err(self.failed(&url, err).await);
        }
        if status != StatusCode::OK && status != StatusCode::NO_CONTENT {
            return Err(err);
        }
        self.succeeded();
        Ok(response)
    }

    /// Counts a download that broke mid-body.
    pub async fn download_failed(&self, err: TransportError) -> TransportError {
        match self.endpoints.current() {
            Some(url) => self.failed(&url, err).await,
            None => err,
        }
    }
}

/// Appends `n=<16 random base64url chars>` so no two signed requests share a
/// canonical string (P-26).
fn with_nonce(path: &str) -> String {
    let mut b = [0u8; 12];
    getrandom::fill(&mut b).expect("the system has randomness");
    let sep = if path.contains('?') { '&' } else { '?' };
    format!("{path}{sep}n={}", URL_SAFE_NO_PAD.encode(b))
}

pub fn unix_ms(t: SystemTime) -> i64 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_millis()).unwrap_or(i64::MAX),
        Err(e) => -i64::try_from(e.duration().as_millis()).unwrap_or(i64::MAX),
    }
}

/// `{"cursor": n}` and nothing else, 0 ≤ n ≤ 2^53-1.
fn parse_cursor(data: &[u8]) -> Option<i64> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct File {
        cursor: i64,
    }
    serde_json::from_slice::<File>(data)
        .ok()
        .map(|f| f.cursor)
        .filter(|c| (0..=MAX_CURSOR).contains(c))
}

fn cursor_ahead(data: &[u8]) -> bool {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Ahead {
        error: String,
        cursor: i64,
    }
    serde_json::from_slice::<Ahead>(data)
        .is_ok_and(|a| a.error == "cursor_ahead" && (0..=MAX_CURSOR).contains(&a.cursor))
}

/// The server time of a `{"error":"clock_skew","serverTime":n}` body.
fn clock_skew(data: &[u8]) -> Option<i64> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Skew {
        error: String,
        #[serde(rename = "serverTime")]
        server_time: i64,
    }
    serde_json::from_slice::<Skew>(data)
        .ok()
        .filter(|s| s.error == "clock_skew" && s.server_time > 0)
        .map(|s| s.server_time)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PollResponse {
    #[serde(default)]
    cursor: i64,
    #[serde(default)]
    envelopes: Option<Vec<Box<RawValue>>>,
    #[serde(default)]
    update: i64,
    #[serde(default, rename = "serverTime")]
    server_time: i64,
    #[serde(default)]
    selftest: i64,
    #[serde(default)]
    lab: Option<Vec<Box<RawValue>>>,
}

struct Poll {
    cursor: i64,
    envelopes: Vec<Box<RawValue>>,
    update: i64,
    server_time: i64,
    selftest: i64,
    lab: Vec<Box<RawValue>>,
}

/// The poll body, held to the rules Go checks.
fn parse_poll(data: &[u8], previous: i64) -> Option<Poll> {
    let r: PollResponse = serde_json::from_slice(data).ok()?;
    let envelopes = r.envelopes.unwrap_or_default();
    let valid = envelopes.len() <= MAX_POLL_ENVELOPES
        && r.cursor >= previous
        && r.cursor <= MAX_CURSOR
        && r.update >= 0
        && (envelopes.is_empty() || r.cursor != previous);
    valid.then(|| Poll {
        cursor: r.cursor,
        envelopes,
        update: r.update,
        server_time: r.server_time,
        selftest: r.selftest,
        lab: r.lab.unwrap_or_default(),
    })
}

/// Backoff: 1 s doubling up to `cap`, ±20 % (`sample` in 0..1).
#[must_use]
pub fn backoff(attempt: u32, cap: Duration, sample: f64) -> Duration {
    let factor = 1u32.checked_shl(attempt).unwrap_or(u32::MAX);
    Duration::from_secs(1)
        .saturating_mul(factor)
        .min(cap)
        .mul_f64(0.8 + 0.4 * sample)
}

/// Backoff for failed polls and downloads: up to 30 s.
#[must_use]
pub fn retry_delay(attempt: u32, sample: f64) -> Duration {
    backoff(attempt, Duration::from_secs(30), sample)
}

#[cfg(test)]
mod tests;
