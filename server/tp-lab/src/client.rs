//! The lab's HTTP interface (`/v1/lab/…`, ADR 0014).

use std::{
    fmt, fs,
    io::Read as _,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

use jiff::{Timestamp, tz::Offset};
use reqwest::{
    Method, StatusCode, Url,
    blocking::{Body, Client},
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap},
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json, value::RawValue};
use tp_computer::{Access, HEADER_BOARD, HEADER_SIG, HEADER_TIME};

const MAX_ANSWER: u64 = 2 << 20;
const MAX_SHOT: u64 = 4 << 20;
const MAX_FRAME: u64 = 200 << 10;
/// The next address is asked beside one that has not answered so long.
const NEXT_AFTER: Duration = Duration::from_secs(2);
const HEALTH_LIMIT: Duration = Duration::from_secs(15);
const REQUEST_LIMIT: Duration = Duration::from_mins(2);
const UPLOAD_LIMIT: Duration = Duration::from_mins(15);
/// How long a board may take to answer a command.
const ANSWER_LIMIT: Duration = Duration::from_secs(90);
const TURKEY: Offset = Offset::constant(3);

/// Why a command ended, and the exit code that tells a script the same.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    NoToken,
    NoBoard,
    Other(String),
}

impl Failure {
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::Other(_) => 1,
            Self::NoToken => 2,
            Self::NoBoard => 3,
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoToken => f.write_str("lab token not found"),
            Self::NoBoard => f.write_str("no board online"),
            Self::Other(why) => f.write_str(why),
        }
    }
}

impl From<String> for Failure {
    fn from(why: String) -> Self {
        Self::Other(why)
    }
}

impl From<&str> for Failure {
    fn from(why: &str) -> Self {
        Self::Other(why.to_owned())
    }
}

pub type Done<T> = Result<T, Failure>;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Board {
    #[serde(rename = "board")]
    pub id: String,
    pub short: String,
    pub name: String,
    pub version: String,
    pub polls: i64,
    pub last_seen_at: i64,
    pub online: bool,
}

/// What became of a command.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Answer {
    pub id: String,
    pub kind: String,
    status: String,
    ok: Option<bool>,
    error: Option<String>,
    pub data: Option<Box<RawValue>>,
    shot: Option<String>,
    /// The whole answer, as the server wrote it.
    #[serde(skip)]
    pub raw: String,
}

impl Answer {
    /// The answer's data, or the default when it has another form.
    pub fn data<T: DeserializeOwned>(&self) -> Option<T> {
        serde_json::from_str(self.data.as_ref()?.get()).ok()
    }
}

struct Response {
    status: StatusCode,
    headers: HeaderMap,
    body: Vec<u8>,
}

impl Response {
    /// The body of a good answer, else the server's own error word.
    fn good(self) -> Done<Vec<u8>> {
        #[derive(Deserialize)]
        struct Refusal {
            error: String,
        }
        if self.status.is_success() {
            return Ok(self.body);
        }
        Err(serde_json::from_slice::<Refusal>(&self.body).map_or_else(
            |_| format!("lab HTTP {}", self.status.as_u16()).into(),
            |r| r.error.into(),
        ))
    }

    fn jpeg(self) -> Done<Vec<u8>> {
        let body = self.good()?;
        if body.starts_with(&[0xff, 0xd8, 0xff]) {
            Ok(body)
        } else {
            Err("invalid jpeg".into())
        }
    }
}

pub struct Lab {
    http: Client,
    server: String,
    pub access: Access,
    /// Scenario files, shots and reports are relative to it.
    pub root: PathBuf,
    /// Whose list of boards another computer is given.
    pub home: Option<PathBuf>,
}

/// The first address where our server answers; a later one is asked when those
/// before it have failed or are slow (ADR 0006).
pub fn reachable(servers: &[String]) -> Done<String> {
    let [_, _, ..] = servers else {
        return servers.first().cloned().ok_or(Failure::NoToken);
    };
    let (tell, told) = mpsc::channel();
    let mut why = None;
    let mut asked = 0;
    let mut answered = 0;
    while answered < servers.len() {
        if let Some(server) = servers.get(asked) {
            let (tell, server) = (tell.clone(), server.clone());
            std::thread::spawn(move || tell.send(is_ours(&server).map(|()| server)));
            asked += 1;
        }
        // Everyone has been asked: only the answers are left to wait for.
        let patience = if asked < servers.len() {
            NEXT_AFTER
        } else {
            REQUEST_LIMIT
        };
        match told.recv_timeout(patience) {
            Ok(Ok(server)) => return Ok(server),
            Ok(Err(e)) => {
                answered += 1;
                why.get_or_insert(e);
            }
            Err(_) if asked < servers.len() => {}
            Err(_) => break,
        }
    }
    Err(why.unwrap_or_else(|| "lab request failed".into()))
}

/// Whether our server answers there, not a filter's page.
fn is_ours(server: &str) -> Done<()> {
    let answer = http()?
        .get(format!("{server}/healthz"))
        .timeout(HEALTH_LIMIT)
        .send()
        .map_err(failed)?;
    let body = answer.bytes().map_err(failed)?;
    let health: Value = serde_json::from_slice(&body).unwrap_or_default();
    if health["product"] == "tahtapilot" {
        Ok(())
    } else {
        Err("lab request failed: another page answered".into())
    }
}

fn http() -> Done<Client> {
    Client::builder()
        .user_agent("tp-lab")
        // What proves who we are goes to the server it was meant for, nowhere else.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string().into())
}

/// The error with its causes, without the address.
fn failed(e: reqwest::Error) -> Failure {
    let e = e.without_url();
    let causes: Vec<_> = std::iter::successors(Some(&e as &dyn std::error::Error), |e| e.source())
        .map(ToString::to_string)
        .collect();
    format!("lab request failed: {}", causes.join(": ")).into()
}

/// The repository this was started in, or the folder itself.
pub fn project_root() -> PathBuf {
    let here = std::env::current_dir().unwrap_or_else(|_| ".".into());
    here.ancestors()
        .find(|p| p.join("pnpm-workspace.yaml").is_file())
        .unwrap_or(&here)
        .to_owned()
}

/// A moment in Turkey, for names and reports.
pub fn local(at: Timestamp, format: &str) -> String {
    TURKEY.to_datetime(at).strftime(format).to_string()
}

pub fn parse<T: DeserializeOwned>(raw: &[u8]) -> Done<T> {
    serde_json::from_slice(raw).map_err(|e| format!("invalid lab response: {e}").into())
}

/// The server's identifiers: 22 base64url characters.
fn is_id(id: &str) -> bool {
    id.len() == 22
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub fn save(path: &Path, body: &[u8]) -> Done<()> {
    path.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(path, body))
        .map_err(|e| format!("{}: {e}", path.display()).into())
}

impl Lab {
    pub fn new(server: &str, access: Access, root: PathBuf) -> Done<Self> {
        let server = server.trim().trim_end_matches('/');
        let plain = Url::parse(server).is_ok_and(|u| {
            matches!(u.scheme(), "http" | "https")
                && u.has_host()
                && u.username().is_empty()
                && u.password().is_none()
                && u.query().is_none()
                && u.fragment().is_none()
        });
        if !plain {
            return Err("invalid lab URL".into());
        }
        Ok(Self {
            http: http()?,
            server: server.to_owned(),
            access,
            root,
            home: std::env::home_dir(),
        })
    }

    fn send(
        &self,
        method: &Method,
        route: &str,
        body: Option<(&str, Body)>,
        max: u64,
        limit: Duration,
    ) -> Done<Response> {
        // The owner's token, or this computer's signature over the whole request.
        let signed = match &self.access {
            Access::Token(_) => None,
            Access::Own(own) => {
                let bytes = body.as_ref().map(|(_, body)| body.as_bytes());
                let bytes = bytes.unwrap_or(Some(b""));
                let bytes = bytes.ok_or("only the owner's computer sends files")?;
                Some((own, own.sign(method.as_str(), route, bytes)?))
            }
        };
        let uri = signed.as_ref().map_or(route, |(_, s)| s.uri.as_str());
        let mut request = self
            .http
            .request(method.clone(), format!("{}{uri}", self.server))
            .timeout(limit);
        request = match (&self.access, &signed) {
            (Access::Token(token), _) => request.header(AUTHORIZATION, format!("Bearer {token}")),
            (_, Some((own, signed))) => request
                .header(HEADER_BOARD, &own.id)
                .header(HEADER_TIME, &signed.time)
                .header(HEADER_SIG, &signed.sig),
            (Access::Own(_), None) => request,
        };
        if let Some((kind, body)) = body {
            request = request.header(CONTENT_TYPE, kind).body(body);
        }
        let response = request.send().map_err(failed)?;
        let (status, headers) = (response.status(), response.headers().clone());
        let mut body = Vec::new();
        response
            .take(max + 1)
            .read_to_end(&mut body)
            .map_err(|e| format!("lab request failed: {e}"))?;
        if body.len() as u64 > max {
            return Err("lab response too large".into());
        }
        // Without its signature an answer may be anybody's on the way. Only a
        // refusal comes unsigned: the server does not know who asks.
        if let Some((own, signed)) = &signed {
            let given: Vec<&str> = headers
                .get_all("X-TP-Server-Sig")
                .iter()
                .filter_map(|v| v.to_str().ok())
                .collect();
            let ours = own.is_answer(signed, method.as_str(), &given, status.as_u16(), &body);
            if !ours && status.is_success() {
                return Err("lab response not signed by the server".into());
            }
        }
        Ok(Response {
            status,
            headers,
            body,
        })
    }

    fn get(&self, route: &str) -> Done<Vec<u8>> {
        self.send(&Method::GET, route, None, MAX_ANSWER, REQUEST_LIMIT)?
            .good()
    }

    /// Every board the lab knows, as the server wrote it.
    pub fn boards(&self) -> Done<Vec<u8>> {
        self.get("/v1/lab/boards")
    }

    /// The computers beside the owner's own, as the server wrote it.
    pub fn computers(&self) -> Done<Vec<u8>> {
        self.get("/v1/lab/computers")
    }

    /// Lets a computer in and tells it the boards.
    pub fn let_in(&self, id: &str, boards: &Value) -> Done<()> {
        let body = json!({ "boards": boards }).to_string();
        let route = format!("/v1/lab/computers/{id}");
        let body = Some(("application/json", body.into()));
        self.send(&Method::PUT, &route, body, MAX_ANSWER, REQUEST_LIMIT)?
            .good()
            .map(drop)
    }

    pub fn put_out(&self, id: &str) -> Done<()> {
        let route = format!("/v1/lab/computers/{id}");
        self.send(&Method::DELETE, &route, None, MAX_ANSWER, REQUEST_LIMIT)?
            .good()
            .map(drop)
    }

    /// Asks to be let in, or whether it has been.
    pub fn hello(&self, name: &str) -> Done<Value> {
        let Access::Own(own) = &self.access else {
            return Err("this is the owner's computer".into());
        };
        let body = json!({ "publicKey": own.public_key(), "name": name }).to_string();
        let body = Some(("application/json", body.into()));
        let route = "/v1/computer/hello";
        parse(
            &self
                .send(&Method::POST, route, body, MAX_ANSWER, REQUEST_LIMIT)?
                .good()?,
        )
    }

    /// Windows boards' startup failure reports, as the server wrote them.
    pub fn reports(&self) -> Done<Vec<u8>> {
        self.get("/v1/lab/board-reports")
    }

    /// The board `wanted` names (full id or its first eight characters), or
    /// the online one seen last.
    pub fn choose(&self, wanted: Option<&str>) -> Done<Board> {
        let boards: Vec<Board> = parse(&self.boards()?)?;
        let Some(wanted) = wanted else {
            return boards
                .into_iter()
                .filter(|b| b.online)
                .max_by_key(|b| b.last_seen_at)
                .ok_or(Failure::NoBoard);
        };
        if !matches!(wanted.len(), 8 | 64) {
            return Err("invalid board id".into());
        }
        let mut named = boards.into_iter().filter(|b| b.id.starts_with(wanted));
        match (named.next(), named.next()) {
            (Some(board), None) => Ok(board),
            (None, _) => Err("board not found".into()),
            (Some(_), Some(_)) => Err("ambiguous board".into()),
        }
    }

    pub fn state(&self, board: &str) -> Done<Vec<u8>> {
        self.get(&format!("/v1/lab/boards/{board}/state"))
    }

    pub fn field(&self, board: &str, hours: u32) -> Done<Vec<u8>> {
        self.get(&format!("/v1/lab/boards/{board}/field?hours={hours}"))
    }

    /// Gives the board a command; its id.
    pub fn begin(&self, board: &str, kind: &str, args: &Value) -> Done<String> {
        #[derive(Deserialize)]
        struct Begun {
            id: String,
        }
        let body = json!({ "kind": kind, "args": args }).to_string();
        let answer = self
            .send(
                &Method::POST,
                &format!("/v1/lab/boards/{board}/commands"),
                Some(("application/json", body.into())),
                MAX_ANSWER,
                REQUEST_LIMIT,
            )?
            .good()?;
        let Begun { id } = parse(&answer)?;
        if is_id(&id) {
            Ok(id)
        } else {
            Err("invalid lab command id".into())
        }
    }

    /// Waits for the answer to command `id`; the command itself is never sent
    /// twice, since an unanswered one may still have run.
    pub fn wait(&self, id: &str, limit: Duration) -> Done<Answer> {
        let deadline = Instant::now() + limit;
        let silent = || Failure::from(format!("board did not answer within {limit:?}"));
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(silent());
            }
            let route = format!("/v1/lab/commands/{id}?wait=30");
            let asked = self.send(
                &Method::GET,
                &route,
                None,
                MAX_ANSWER,
                left.min(REQUEST_LIMIT),
            );
            let raw = match asked {
                Err(_) if Instant::now() >= deadline => return Err(silent()),
                other => other?.good()?,
            };
            let mut answer: Answer = parse(&raw)?;
            String::from_utf8_lossy(&raw)
                .trim()
                .clone_into(&mut answer.raw);
            match answer.status.as_str() {
                "queued" | "delivered" => {}
                "done" if answer.ok != Some(false) => return Ok(answer),
                "done" | "failed" | "expired" => {
                    let why = answer.error.filter(|e| !e.is_empty());
                    return Err(why.unwrap_or(answer.status).into());
                }
                other => return Err(format!("invalid lab command status {other:?}").into()),
            }
        }
    }

    pub fn command(&self, board: &str, kind: &str, args: &Value) -> Done<Answer> {
        self.wait(&self.begin(board, kind, args)?, ANSWER_LIMIT)
    }

    /// Takes a picture of the board's screen and saves it.
    pub fn shot(&self, board: &str, out: Option<&Path>) -> Done<(PathBuf, Answer)> {
        let answer = self.command(board, "shot", &json!({}))?;
        let route = format!("/v1/lab/shots/{}", answer.id);
        if answer.shot.as_deref() != Some(&route) {
            return Err("shot not found".into());
        }
        let jpeg = self
            .send(&Method::GET, &route, None, MAX_SHOT, REQUEST_LIMIT)?
            .jpeg()?;
        let out = out.map_or_else(
            || self.shots(board).with_added_extension("jpg"),
            Path::to_owned,
        );
        save(&out, &jpeg)?;
        Ok((out, answer))
    }

    /// `shots/<board>-<now>`, without an extension.
    pub fn shots(&self, board: &str) -> PathBuf {
        let short = board.get(..8).unwrap_or(board);
        let now = local(Timestamp::now(), "%Y%m%d-%H%M%S");
        self.root.join("shots").join(format!("{short}-{now}"))
    }

    /// The newest live picture and when it was taken; none before the first.
    pub fn frame(&self, board: &str) -> Done<Option<(String, Vec<u8>)>> {
        let route = format!("/v1/lab/boards/{board}/live");
        let response = self.send(&Method::GET, &route, None, MAX_FRAME, REQUEST_LIMIT)?;
        if response.status == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let taken = response
            .headers
            .get("X-TP-Shot-At")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let Some(taken) = taken else {
            return response.good().map(|_| None);
        };
        Ok(Some((taken, response.jpeg()?)))
    }

    /// Sends a file to the board: its material id, and the raw answer.
    pub fn upload(&self, board: &str, extension: &str, body: Body) -> Done<(String, Vec<u8>)> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Sent {
            material_id: String,
        }
        if extension.is_empty() || !extension.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err("file extension missing".into());
        }
        let route = format!("/v1/lab/boards/{board}/material?ext={extension}");
        let body = Some(("application/octet-stream", body));
        let raw = self
            .send(&Method::POST, &route, body, MAX_ANSWER, UPLOAD_LIMIT)?
            .good()?;
        let Sent { material_id } = parse(&raw)?;
        if is_id(&material_id) {
            Ok((material_id, raw))
        } else {
            Err("invalid material response".into())
        }
    }

    pub fn upload_file(&self, board: &str, path: &Path) -> Done<(String, Vec<u8>)> {
        let file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        self.upload(board, &extension(path), file.into())
    }
}

/// `path`'s extension in lower case.
pub fn extension(path: &Path) -> String {
    path.extension()
        .map_or_default(|e| e.to_string_lossy().to_ascii_lowercase())
}
