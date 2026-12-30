//! State model 2 (ADR 0020): the intents the Rust board accepts and the state
//! it publishes. Mirrors `contracts/schema/v2/` and is held to
//! `contracts/fixtures/v2`. The envelope around them is unchanged
//! ([`crate::decode`]); this module reads `args` and `snapshot`.
//!
//! Stricter than the schema where documented: an integer written with a
//! fraction or exponent (`35.0`, `3.5e1`) is rejected, and `since` holds at
//! most 64 bytes (`cargo arac contracts` does not check the
//! schema's `date-time` format).

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value, value::RawValue};

/// The `model` field of every model-2 snapshot.
pub const STATE_MODEL: u8 = 2;
/// At most this many windows are listed in the state.
pub const MAX_WINDOWS: usize = 30;
/// Highest volume a phone may set; the state may report up to 150.
pub const MAX_SET_VOLUME: u8 = 100;
/// `screen.tap` counts a place in this many steps along each side of the
/// screen (ADR 0062).
pub const TAP_STEPS: u16 = 10_000;
/// Highest volume the state may report (`PulseAudio` allows boosting).
pub const MAX_STATE_VOLUME: u8 = 150;
/// Longest URL `link.open` accepts.
pub const MAX_URL_CHARS: usize = 2048;

/// Programs `app.launch` may start: the `.desktop` id without its suffix.
/// The board starts one only when it is installed.
pub const LAUNCHABLE_APPS: [&str; 20] = [
    "onlyoffice-desktopeditors",
    "libreoffice-writer",
    "libreoffice-calc",
    "libreoffice-impress",
    "org.gnome.Evince",
    "google-chrome",
    "firefox-esr",
    "com.github.xournalpp.xournalpp",
    "com.github.maoschanz.drawing",
    "tr.org.pardus.pen",
    "tr.org.pardus.eta-screen-cover",
    "tr.org.pardus.eta.count",
    "eta-keyboard",
    "org.gnome.Calculator",
    "google-earth-pro",
    "nemo",
    "vlc",
    "e-tahta",
    "mikroskop-tahta",
    "okuyorum",
];

/// File extensions `system.incoming` may announce (same list as model 1).
pub const MATERIAL_EXTENSIONS: [&str; 24] = [
    "pdf", "docx", "doc", "odt", "rtf", "txt", "pptx", "ppt", "ppsx", "odp", "xlsx", "xls", "ods",
    "jpg", "png", "webp", "gif", "mp4", "webm", "mov", "mp3", "m4a", "wav", "ogg",
];
/// Largest material the server relays, in bytes (90 MiB).
pub const MAX_MATERIAL_BYTES: u64 = 94_371_840;
/// What a film is (`system.film`): Matroska can be written from start to end.
pub const FILM_EXTENSION: &str = "mkv";
/// The largest film the phone may make while it sends it (1 GiB, ADR 0058).
pub const MAX_FILM_BYTES: u64 = 1 << 30;
/// The longest video `system.stream` may announce: a day.
pub const MAX_DURATION_MS: u64 = 86_400_000;

/// Why intent args were refused; maps to the ack codes `unknown_type` and
/// `bad_args`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntentError {
    UnknownType,
    BadArgs(&'static str),
}

impl fmt::Display for IntentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownType => f.write_str("unknown intent type"),
            Self::BadArgs(why) => write!(f, "bad args: {why}"),
        }
    }
}

impl std::error::Error for IntentError {}

/// What kind of program a window belongs to; picks the key map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProgramKind {
    Pdf,
    Slides,
    Document,
    Sheet,
    Image,
    Media,
    Browser,
    Other,
}

/// `program.act` actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Next,
    Prev,
    First,
    Last,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    Fullscreen,
    Play,
    Pause,
    Toggle,
    SeekBack,
    SeekForward,
    Close,
}

/// A controller badge: who controls the board, since when (RFC 3339).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Controller {
    pub name: String,
    pub since: String,
}

/// The pairing notification: open it with the code, or close it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Approval {
    /// Show "<device> wants to connect, type <code>" with a Reddet button.
    /// The board closes it by itself after 5 minutes.
    Open {
        pairing_id: String,
        device_name: String,
        code: String,
    },
    /// Close that pairing's notification; other pairings stay.
    Close {
        pairing_id: String,
        outcome: Outcome,
    },
}

/// How a pairing ended on the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Approved,
    Rejected,
}

/// A file the server announced; the board downloads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incoming {
    pub material_id: String,
    pub ext: String,
    pub size: u64,
    pub sha256: String,
    /// `false`: it is kept for later, the others of its batch come after the
    /// one on the screen.
    pub open: bool,
}

/// A file that has begun to come from the phone; the board fetches it
/// meanwhile (ADR 0057).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stream {
    pub file: Incoming,
    /// Of a video whose index comes first: it can play before it is whole.
    pub duration_ms: Option<u64>,
}

/// A video the phone makes smaller while it sends it (ADR 0058): a Matroska
/// file whose size only its end tells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Film {
    pub material_id: String,
    /// The phone's guess.
    pub size: u64,
    pub duration_ms: u64,
    pub open: bool,
}

/// What a film turned out to be, once the server has all of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filmed {
    pub material_id: String,
    pub size: u64,
    pub sha256: String,
    pub open: bool,
}

/// One accepted intent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intent {
    FileOpen {
        material_id: String,
    },
    LinkOpen {
        url: String,
    },
    ProgramAct {
        action: Action,
    },
    WindowFocus {
        id: u32,
    },
    WindowMinimize {
        id: u32,
    },
    WindowClose {
        id: u32,
    },
    DesktopShow,
    AudioSet {
        volume: Option<u8>,
        muted: Option<bool>,
    },
    ScreenLock,
    AppLaunch {
        app: &'static str,
    },
    PowerOff,
    PowerReboot,
    PowerCancel,
    ScreenView {
        live: bool,
    },
    /// Steps from the top left corner, each below [`TAP_STEPS`].
    ScreenTap {
        x: u16,
        y: u16,
    },
    LeaseEnd,
    /// `None` clears the badge.
    SystemController(Option<Controller>),
    SystemIncoming(Incoming),
    SystemStream(Stream),
    SystemFilm(Film),
    SystemFilmed(Filmed),
    SystemApproval(Approval),
}

impl Intent {
    /// Intents only the server may send; a phone's is refused with
    /// `forbidden` before it reaches the board.
    #[must_use]
    pub fn is_system(&self) -> bool {
        matches!(
            self,
            Self::SystemController(_)
                | Self::SystemIncoming(_)
                | Self::SystemStream(_)
                | Self::SystemFilm(_)
                | Self::SystemFilmed(_)
                | Self::SystemApproval(_)
        )
    }
}

/// Reads the args of an intent of type `intent_type` (both from a decoded
/// envelope).
///
/// # Errors
/// [`IntentError::UnknownType`] for a type model 2 does not have (model-1
/// types included), [`IntentError::BadArgs`] when the args break the schema.
pub fn parse_intent(intent_type: &str, args: &RawValue) -> Result<Intent, IntentError> {
    let mut a = Args::new(args)?;
    let intent = match intent_type {
        "file.open" => Intent::FileOpen {
            material_id: a.material_id("materialId")?,
        },
        "link.open" => Intent::LinkOpen { url: a.url("url")? },
        "program.act" => Intent::ProgramAct {
            action: serde_json::from_value(a.required("action")?)
                .map_err(|_| IntentError::BadArgs("action"))?,
        },
        "window.focus" => Intent::WindowFocus {
            id: a.window_id("id")?,
        },
        "window.minimize" => Intent::WindowMinimize {
            id: a.window_id("id")?,
        },
        "window.close" => Intent::WindowClose {
            id: a.window_id("id")?,
        },
        "desktop.show" => Intent::DesktopShow,
        "audio.set" => {
            let volume = a
                .optional("volume")
                .map(|v| small_int(&v, MAX_SET_VOLUME).ok_or(IntentError::BadArgs("volume")))
                .transpose()?;
            let muted = a
                .optional("muted")
                .map(|v| v.as_bool().ok_or(IntentError::BadArgs("muted")))
                .transpose()?;
            if volume.is_none() && muted.is_none() {
                return Err(IntentError::BadArgs("volume or muted required"));
            }
            Intent::AudioSet { volume, muted }
        }
        "screen.lock" => Intent::ScreenLock,
        "app.launch" => {
            let app = a.string("app")?;
            Intent::AppLaunch {
                app: LAUNCHABLE_APPS
                    .iter()
                    .find(|x| **x == app)
                    .ok_or(IntentError::BadArgs("app"))?,
            }
        }
        "power.off" => Intent::PowerOff,
        "power.reboot" => Intent::PowerReboot,
        "power.cancel" => Intent::PowerCancel,
        "screen.view" => Intent::ScreenView {
            live: a
                .required("live")?
                .as_bool()
                .ok_or(IntentError::BadArgs("live"))?,
        },
        "screen.tap" => Intent::ScreenTap {
            x: a.steps("x")?,
            y: a.steps("y")?,
        },
        "lease.end" => Intent::LeaseEnd,
        "system.controller" => system_controller(&mut a)?,
        "system.incoming" => Intent::SystemIncoming(incoming(&mut a)?),
        "system.stream" => system_stream(&mut a)?,
        "system.film" => Intent::SystemFilm(Film {
            material_id: a.material_id("materialId")?,
            size: size(&mut a, MAX_FILM_BYTES)?,
            duration_ms: duration(&a.required("durationMs")?)?,
            open: open(&mut a)?,
        }),
        "system.filmed" => Intent::SystemFilmed(Filmed {
            material_id: a.material_id("materialId")?,
            size: size(&mut a, MAX_FILM_BYTES)?,
            sha256: sha256(&mut a)?,
            open: open(&mut a)?,
        }),
        "system.approval" => system_approval(&mut a)?,
        _ => return Err(IntentError::UnknownType),
    };
    a.finish()?;
    Ok(intent)
}

fn system_controller(a: &mut Args) -> Result<Intent, IntentError> {
    Ok(match a.required("name")? {
        Value::Null => Intent::SystemController(None),
        Value::String(name) if valid_name(&name) => {
            let since = a.string("since")?;
            if since.is_empty() || since.len() > 64 {
                return Err(IntentError::BadArgs("since"));
            }
            Intent::SystemController(Some(Controller { name, since }))
        }
        _ => return Err(IntentError::BadArgs("name")),
    })
}

fn size(a: &mut Args, max: u64) -> Result<u64, IntentError> {
    a.required("size")?
        .as_u64()
        .filter(|n| (1..=max).contains(n))
        .ok_or(IntentError::BadArgs("size"))
}

fn sha256(a: &mut Args) -> Result<String, IntentError> {
    let sha256 = a.string("sha256")?;
    let hex = |b| matches!(b, b'0'..=b'9' | b'a'..=b'f');
    if sha256.len() == 64 && sha256.bytes().all(hex) {
        Ok(sha256)
    } else {
        Err(IntentError::BadArgs("sha256"))
    }
}

fn duration(v: &Value) -> Result<u64, IntentError> {
    v.as_u64()
        .filter(|ms| (1..=MAX_DURATION_MS).contains(ms))
        .ok_or(IntentError::BadArgs("durationMs"))
}

/// Whether a file opens by itself; it does when nothing is said.
fn open(a: &mut Args) -> Result<bool, IntentError> {
    a.optional("open").map_or(Ok(true), |v| {
        v.as_bool().ok_or(IntentError::BadArgs("open"))
    })
}

fn incoming(a: &mut Args) -> Result<Incoming, IntentError> {
    let material_id = a.material_id("materialId")?;
    let ext = a.string("ext")?;
    if !MATERIAL_EXTENSIONS.contains(&ext.as_str()) {
        return Err(IntentError::BadArgs("ext"));
    }
    let size = size(a, MAX_MATERIAL_BYTES)?;
    let sha256 = sha256(a)?;
    Ok(Incoming {
        material_id,
        ext,
        size,
        sha256,
        open: open(a)?,
    })
}

fn system_stream(a: &mut Args) -> Result<Intent, IntentError> {
    let file = incoming(a)?;
    let duration_ms = a.optional("durationMs").map(|v| duration(&v)).transpose()?;
    Ok(Intent::SystemStream(Stream { file, duration_ms }))
}

fn system_approval(a: &mut Args) -> Result<Intent, IntentError> {
    let pairing_id = a.string("pairingId")?;
    if !valid_token(&pairing_id) {
        return Err(IntentError::BadArgs("pairingId"));
    }
    if let Some(outcome) = a.optional("outcome") {
        let outcome =
            serde_json::from_value(outcome).map_err(|_| IntentError::BadArgs("outcome"))?;
        return Ok(Intent::SystemApproval(Approval::Close {
            pairing_id,
            outcome,
        }));
    }
    let device_name = a.string("deviceName")?;
    if !valid_name(&device_name) {
        return Err(IntentError::BadArgs("deviceName"));
    }
    let code = a.string("code")?;
    if code.len() != 4 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(IntentError::BadArgs("code"));
    }
    Ok(Intent::SystemApproval(Approval::Open {
        pairing_id,
        device_name,
        code,
    }))
}

fn args_value(args: &RawValue) -> Result<Map<String, Value>, IntentError> {
    serde_json::from_str(args.get()).map_err(|_| IntentError::BadArgs("args must be an object"))
}

/// The args object; every key must be read exactly once.
struct Args {
    unread: Map<String, Value>,
}

impl Args {
    fn new(args: &RawValue) -> Result<Self, IntentError> {
        Ok(Self {
            unread: args_value(args)?,
        })
    }

    fn optional(&mut self, key: &'static str) -> Option<Value> {
        self.unread.remove(key)
    }

    fn required(&mut self, key: &'static str) -> Result<Value, IntentError> {
        self.unread.remove(key).ok_or(IntentError::BadArgs(key))
    }

    fn string(&mut self, key: &'static str) -> Result<String, IntentError> {
        match self.required(key)? {
            Value::String(s) => Ok(s),
            _ => Err(IntentError::BadArgs(key)),
        }
    }

    fn material_id(&mut self, key: &'static str) -> Result<String, IntentError> {
        let s = self.string(key)?;
        if valid_token(&s) {
            Ok(s)
        } else {
            Err(IntentError::BadArgs(key))
        }
    }

    fn steps(&mut self, key: &'static str) -> Result<u16, IntentError> {
        self.required(key)?
            .as_u64()
            .and_then(|n| u16::try_from(n).ok())
            .filter(|n| *n < TAP_STEPS)
            .ok_or(IntentError::BadArgs(key))
    }

    fn window_id(&mut self, key: &'static str) -> Result<u32, IntentError> {
        parse_window_id(&self.string(key)?).ok_or(IntentError::BadArgs(key))
    }

    fn url(&mut self, key: &'static str) -> Result<String, IntentError> {
        let s = self.string(key)?;
        let scheme_ok = s
            .get(..8)
            .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
            || s.get(..7)
                .is_some_and(|p| p.eq_ignore_ascii_case("http://"));
        if scheme_ok && s.chars().count() <= MAX_URL_CHARS {
            Ok(s)
        } else {
            Err(IntentError::BadArgs(key))
        }
    }

    fn finish(self) -> Result<(), IntentError> {
        if self.unread.is_empty() {
            Ok(())
        } else {
            Err(IntentError::BadArgs("unknown field"))
        }
    }
}

fn small_int(v: &Value, max: u8) -> Option<u8> {
    v.as_u64()
        .and_then(|n| u8::try_from(n).ok())
        .filter(|n| *n <= max)
}

/// A 22-character base64url token (material and pairing ids).
fn valid_token(s: &str) -> bool {
    s.len() == 22
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn valid_name(s: &str) -> bool {
    (1..=40).contains(&s.chars().count())
}

/// An X11 window id written as 1–8 lowercase hex digits.
#[must_use]
pub fn parse_window_id(s: &str) -> Option<u32> {
    if (1..=8).contains(&s.len()) && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        u32::from_str_radix(s, 16).ok()
    } else {
        None
    }
}

/// The wire form of an X11 window id.
#[must_use]
pub fn window_id(id: u32) -> String {
    format!("{id:x}")
}

/// The board's state, model 2. Every field is always present; `None` is
/// `null` on the wire. Never holds window titles, file names or paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct State {
    pub model: u8,
    pub rev: u64,
    #[serde(deserialize_with = "present")]
    pub controller: Option<Controller>,
    #[serde(deserialize_with = "present")]
    pub incoming: Option<IncomingState>,
    #[serde(deserialize_with = "present")]
    pub open: Option<OpenFile>,
    #[serde(deserialize_with = "present")]
    pub focus: Option<Focus>,
    pub windows: Vec<Window>,
    #[serde(deserialize_with = "present")]
    pub media: Option<Media>,
    #[serde(deserialize_with = "present")]
    pub audio: Option<Audio>,
    #[serde(deserialize_with = "present")]
    pub screen: Option<Screen>,
    pub power: Power,
}

/// A download in progress or failed; cleared once the file opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase", tag = "status")]
pub enum IncomingState {
    #[serde(rename = "downloading")]
    Downloading {
        #[serde(rename = "materialId")]
        material_id: String,
    },
    #[serde(rename = "failed")]
    Failed {
        #[serde(rename = "materialId")]
        material_id: String,
        reason: FailReason,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FailReason {
    Download,
    Checksum,
    Unsupported,
    Open,
}

/// The file `TahtaPilot` opened last, while its program still runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct OpenFile {
    pub material_id: String,
    pub kind: ProgramKind,
}

/// The active window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Focus {
    pub window: String,
    pub kind: ProgramKind,
    pub fullscreen: bool,
}

/// One window in the list; `app` is the `WM_CLASS` program name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub id: String,
    pub kind: ProgramKind,
    pub app: String,
    pub minimized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Media {
    pub status: MediaStatus,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub position_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub length_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaStatus {
    Playing,
    Paused,
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Audio {
    pub volume: u8,
    pub muted: bool,
}

/// The last screen frame: its sequence number and board time (epoch ms).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Screen {
    pub seq: u64,
    pub at: u64,
    pub live: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Power {
    pub can_power_off: bool,
    pub can_reboot: bool,
    #[serde(deserialize_with = "present")]
    pub pending: Option<PendingPower>,
}

/// A shutdown or reboot counting down; `at` is when it runs (epoch ms).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingPower {
    pub action: PowerAction,
    pub at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PowerAction {
    Off,
    Reboot,
}

/// A nullable field that must still be present (the schema's `required`).
fn present<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d)
}

impl State {
    /// Reads a snapshot and checks every rule of the schema.
    ///
    /// # Errors
    /// The first rule the snapshot breaks.
    pub fn parse(snapshot: &RawValue) -> Result<Self, String> {
        let state: Self = serde_json::from_str(snapshot.get()).map_err(|e| e.to_string())?;
        state.check()?;
        Ok(state)
    }

    /// Checks the rules serde types cannot express. The board calls this
    /// before it publishes, so it never sends what the phone would refuse.
    ///
    /// # Errors
    /// The first broken rule.
    pub fn check(&self) -> Result<(), String> {
        let fail = |why: &str| Err(why.to_owned());
        if self.model != STATE_MODEL {
            return fail("model must be 2");
        }
        if let Some(c) = &self.controller
            && (!valid_name(&c.name) || c.since.is_empty() || c.since.len() > 64)
        {
            return fail("controller");
        }
        let incoming_id = match &self.incoming {
            Some(
                IncomingState::Downloading { material_id }
                | IncomingState::Failed { material_id, .. },
            ) => Some(material_id),
            None => None,
        };
        if incoming_id.is_some_and(|id| !valid_token(id)) {
            return fail("incoming.materialId");
        }
        if self
            .open
            .as_ref()
            .is_some_and(|o| !valid_token(&o.material_id))
        {
            return fail("open.materialId");
        }
        if self
            .focus
            .as_ref()
            .is_some_and(|f| parse_window_id(&f.window).is_none())
        {
            return fail("focus.window");
        }
        if self.windows.len() > MAX_WINDOWS {
            return fail("too many windows");
        }
        for w in &self.windows {
            let app_ok = (1..=64).contains(&w.app.len())
                && w.app
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
            if parse_window_id(&w.id).is_none() || !app_ok {
                return fail("window");
            }
        }
        if self
            .audio
            .as_ref()
            .is_some_and(|a| a.volume > MAX_STATE_VOLUME)
        {
            return fail("audio.volume");
        }
        if self.screen.as_ref().is_some_and(|s| s.seq == 0) {
            return fail("screen.seq");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Kind, decode};

    fn check(data: &[u8]) -> Result<(), String> {
        let env = decode(data).map_err(|e| e.to_string())?;
        match env.kind {
            Some(Kind::Intent) => parse_intent(&env.intent_type, env.args.as_deref().unwrap())
                .map(|_| ())
                .map_err(|e| e.to_string()),
            Some(Kind::State) => match env.snapshot {
                Some(s) => State::parse(&s).map(|_| ()),
                None => Ok(()),
            },
            _ => Ok(()),
        }
    }

    #[test]
    fn valid_fixtures_are_accepted() {
        for (name, data) in crate::fixture_files("v2/valid") {
            assert_eq!(check(&data), Ok(()), "{name}");
        }
    }

    #[test]
    fn invalid_fixtures_are_rejected() {
        for (name, data) in crate::fixture_files("v2/invalid") {
            assert!(check(&data).is_err(), "{name} was accepted");
        }
    }

    #[test]
    fn snapshots_round_trip() {
        for name in ["state-snapshot.json", "state-snapshot-idle.json"] {
            let data =
                std::fs::read(crate::contracts_dir().join("fixtures/v2/valid").join(name)).unwrap();
            let env: Value = serde_json::from_slice(&data).unwrap();
            let raw = serde_json::to_string(&env["snapshot"]).unwrap();
            let state = State::parse(&RawValue::from_string(raw).unwrap()).unwrap();
            assert_eq!(
                serde_json::to_value(&state).unwrap(),
                env["snapshot"],
                "{name}"
            );
        }
    }

    fn args(json: &str) -> Box<RawValue> {
        RawValue::from_string(json.to_owned()).unwrap()
    }

    #[test]
    fn parses_each_intent() {
        let cases: [(&str, &str, Intent); 9] = [
            (
                "screen.tap",
                r#"{"x":0,"y":9999}"#,
                Intent::ScreenTap { x: 0, y: 9999 },
            ),
            (
                "program.act",
                r#"{"action":"zoomIn"}"#,
                Intent::ProgramAct {
                    action: Action::ZoomIn,
                },
            ),
            (
                "window.minimize",
                r#"{"id":"4a0000c"}"#,
                Intent::WindowMinimize { id: 0x4a0_000c },
            ),
            (
                "audio.set",
                r#"{"volume":0,"muted":false}"#,
                Intent::AudioSet {
                    volume: Some(0),
                    muted: Some(false),
                },
            ),
            (
                "app.launch",
                r#"{"app":"okuyorum"}"#,
                Intent::AppLaunch { app: "okuyorum" },
            ),
            (
                "link.open",
                r#"{"url":"HTTP://eba.gov.tr"}"#,
                Intent::LinkOpen {
                    url: "HTTP://eba.gov.tr".into(),
                },
            ),
            ("power.reboot", "{}", Intent::PowerReboot),
            (
                "system.controller",
                r#"{"name":null}"#,
                Intent::SystemController(None),
            ),
            (
                "system.approval",
                r#"{"pairingId":"Qm9hcmRQYWlyaW5nMDAwMQ","outcome":"rejected"}"#,
                Intent::SystemApproval(Approval::Close {
                    pairing_id: "Qm9hcmRQYWlyaW5nMDAwMQ".into(),
                    outcome: Outcome::Rejected,
                }),
            ),
        ];
        for (t, a, want) in cases {
            assert_eq!(parse_intent(t, &args(a)), Ok(want), "{t} {a}");
        }
    }

    #[test]
    fn refuses_what_the_schema_refuses() {
        let cases = [
            ("audio.set", r#"{"volume":null}"#),
            ("audio.set", r#"{"volume":35.0}"#),
            ("audio.set", r#"{"volume":-1}"#),
            ("audio.set", r#"{"muted":"yes"}"#),
            ("window.close", r#"{"id":""}"#),
            ("window.close", r#"{"id":"123456789"}"#),
            ("window.close", r#"{"id":"4A0000C"}"#),
            ("link.open", r#"{"url":"file:///etc/passwd"}"#),
            ("link.open", r#"{"url":"https:/x"}"#),
            ("screen.view", r#"{"live":1}"#),
            ("screen.tap", r#"{"x":5}"#),
            ("screen.tap", r#"{"x":5,"y":10000}"#),
            ("screen.tap", r#"{"x":-1,"y":5}"#),
            ("screen.tap", r#"{"x":0.5,"y":5}"#),
            ("screen.tap", r#"{"x":5,"y":5,"button":3}"#),
            ("desktop.show", "[]"),
            ("lease.end", r#"{"x":1}"#),
            ("system.controller", r#"{"name":null,"since":"x"}"#),
            (
                "system.controller",
                r#"{"name":"","since":"2026-12-15T09:00:00Z"}"#,
            ),
            ("system.approval", r#"{"pairingId":null}"#),
            (
                "system.approval",
                r#"{"pairingId":"Qm9hcmRQYWlyaW5nMDAwMQ","outcome":"approved","code":"1234"}"#,
            ),
            ("program.act", r#"{"action":"ZoomIn"}"#),
            ("program.act", r#"{"action":null}"#),
            (
                "system.approval",
                r#"{"pairingId":"short","deviceName":"A","code":"1234"}"#,
            ),
            (
                "system.incoming",
                r#"{"materialId":"TWF0ZXJpYWxNYXRlcmlhbA","ext":"exe","size":1,"sha256":"aa"}"#,
            ),
            (
                "system.stream",
                r#"{"materialId":"TWF0ZXJpYWxNYXRlcmlhbA","ext":"mp4","size":1,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","durationMs":0}"#,
            ),
            (
                "system.film",
                r#"{"materialId":"TWF0ZXJpYWxNYXRlcmlhbA","size":0,"durationMs":1}"#,
            ),
            (
                "system.filmed",
                r#"{"materialId":"TWF0ZXJpYWxNYXRlcmlhbA","size":1,"sha256":"aa"}"#,
            ),
            ("scene.idle", "{}"),
        ];
        for (t, a) in cases {
            assert!(parse_intent(t, &args(a)).is_err(), "{t} {a} was accepted");
        }
        assert_eq!(
            parse_intent("content.open", &args("{}")),
            Err(IntentError::UnknownType)
        );
    }

    #[test]
    fn a_file_opens_unless_it_is_only_kept() {
        let id = "TWF0ZXJpYWxNYXRlcmlhbA";
        let hash = "a".repeat(64);
        let whole = format!(r#""materialId":"{id}","ext":"mp4","size":1,"sha256":"{hash}""#);
        let begun = format!(r#""materialId":"{id}","size":1,"durationMs":1"#);
        let ended = format!(r#""materialId":"{id}","size":1,"sha256":"{hash}""#);
        for (kind, fields) in [
            ("system.incoming", &whole),
            ("system.stream", &whole),
            ("system.film", &begun),
            ("system.filmed", &ended),
        ] {
            let opens = |more: &str| {
                let all = args(&format!("{{{fields}{more}}}"));
                parse_intent(kind, &all).map(|intent| match intent {
                    Intent::SystemIncoming(it) => it.open,
                    Intent::SystemStream(it) => it.file.open,
                    Intent::SystemFilm(it) => it.open,
                    Intent::SystemFilmed(it) => it.open,
                    other => panic!("{other:?}"),
                })
            };
            assert_eq!(opens(""), Ok(true), "{kind}");
            assert_eq!(opens(r#","open":true"#), Ok(true), "{kind}");
            assert_eq!(opens(r#","open":false"#), Ok(false), "{kind}");
            assert_eq!(
                opens(r#","open":0"#),
                Err(IntentError::BadArgs("open")),
                "{kind}"
            );
        }
    }

    #[test]
    fn long_urls_and_names_count_characters() {
        let url = format!(r#"{{"url":"https://{}"}}"#, "ş".repeat(MAX_URL_CHARS - 8));
        assert!(parse_intent("link.open", &args(&url)).is_ok());
        let url = format!(r#"{{"url":"https://{}"}}"#, "ş".repeat(MAX_URL_CHARS - 7));
        assert!(parse_intent("link.open", &args(&url)).is_err());
        let name = format!(
            r#"{{"name":"{}","since":"2026-12-15T09:00:00Z"}}"#,
            "ç".repeat(40)
        );
        assert!(parse_intent("system.controller", &args(&name)).is_ok());
    }

    #[test]
    fn system_intents_are_marked() {
        assert!(
            parse_intent(
                "system.approval",
                &args(r#"{"pairingId":"Qm9hcmRQYWlyaW5nMDAwMQ","outcome":"rejected"}"#)
            )
            .unwrap()
            .is_system()
        );
        assert!(
            !parse_intent("power.cancel", &args("{}"))
                .unwrap()
                .is_system()
        );
    }

    /// The lists copied from the schema must stay equal to it.
    #[test]
    fn enums_match_the_schema() {
        let schema: Value = serde_json::from_slice(
            &std::fs::read(crate::contracts_dir().join("schema/v2/intents.schema.json")).unwrap(),
        )
        .unwrap();
        let list = |v: &Value| -> Vec<String> {
            v.as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_str().unwrap().to_owned())
                .collect()
        };
        assert_eq!(list(&schema["$defs"]["app"]["enum"]), LAUNCHABLE_APPS);
        assert_eq!(
            list(&schema["properties"]["system.incoming"]["properties"]["ext"]["enum"]),
            MATERIAL_EXTENSIONS
        );
        assert_eq!(
            schema["properties"]["system.incoming"]["properties"]["size"]["maximum"],
            MAX_MATERIAL_BYTES
        );
        let place = &schema["properties"]["screen.tap"]["properties"];
        assert_eq!(place["x"]["maximum"], TAP_STEPS - 1);
        assert_eq!(place["y"]["maximum"], TAP_STEPS - 1);
        let stream = &schema["properties"]["system.stream"]["properties"];
        assert_eq!(list(&stream["ext"]["enum"]), MATERIAL_EXTENSIONS);
        assert_eq!(stream["size"]["maximum"], MAX_MATERIAL_BYTES);
        assert_eq!(stream["durationMs"]["maximum"], MAX_DURATION_MS);
        let film = &schema["properties"]["system.film"]["properties"];
        assert_eq!(film["size"]["maximum"], MAX_FILM_BYTES);
        assert_eq!(film["durationMs"]["maximum"], MAX_DURATION_MS);
        let filmed = &schema["properties"]["system.filmed"]["properties"];
        assert_eq!(filmed["size"]["maximum"], MAX_FILM_BYTES);
        assert_eq!(
            names(&every_action()),
            list(&schema["$defs"]["action"]["enum"])
        );
        let mut types: Vec<_> = schema["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        types.sort();
        for t in &types {
            assert_ne!(
                parse_intent(t, &args("{}")),
                Err(IntentError::UnknownType),
                "{t}"
            );
        }
        assert_eq!(types.len(), 22);
        let state: Value = serde_json::from_slice(
            &std::fs::read(crate::contracts_dir().join("schema/v2/state.schema.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            names(&every_program_kind()),
            list(&state["$defs"]["programKind"]["enum"])
        );
    }

    fn names<T: Serialize>(all: &[T]) -> Vec<String> {
        all.iter()
            .map(|x| {
                serde_json::to_value(x)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect()
    }

    /// Every variant in schema order; the match fails to compile when a
    /// variant is added here and not to the list.
    fn every_action() -> Vec<Action> {
        use Action::{
            Close, First, Fullscreen, Last, Next, Pause, Play, Prev, SeekBack, SeekForward, Toggle,
            ZoomFit, ZoomIn, ZoomOut,
        };
        let all = vec![
            Next,
            Prev,
            First,
            Last,
            ZoomIn,
            ZoomOut,
            ZoomFit,
            Fullscreen,
            Play,
            Pause,
            Toggle,
            SeekBack,
            SeekForward,
            Close,
        ];
        for a in &all {
            match a {
                Next | Prev | First | Last | ZoomIn | ZoomOut | ZoomFit | Fullscreen | Play
                | Pause | Toggle | SeekBack | SeekForward | Close => {}
            }
        }
        all
    }

    fn every_program_kind() -> Vec<ProgramKind> {
        use ProgramKind::{Browser, Document, Image, Media, Other, Pdf, Sheet, Slides};
        let all = vec![Pdf, Slides, Document, Sheet, Image, Media, Browser, Other];
        for k in &all {
            match k {
                Pdf | Slides | Document | Sheet | Image | Media | Browser | Other => {}
            }
        }
        all
    }

    #[test]
    fn window_ids_round_trip() {
        assert_eq!(parse_window_id(&window_id(0x4a0_000c)), Some(0x4a0_000c));
        assert_eq!(parse_window_id(&window_id(u32::MAX)), Some(u32::MAX));
        assert_eq!(window_id(0), "0");
    }

    #[test]
    fn a_missing_nullable_field_is_refused() {
        let raw = args(
            r#"{"model":2,"rev":0,"controller":null,"incoming":null,"open":null,"focus":null,"windows":[],"media":null,"audio":null,"power":{"canPowerOff":true,"canReboot":true,"pending":null}}"#,
        );
        assert!(State::parse(&raw).unwrap_err().contains("screen"));
    }
}
