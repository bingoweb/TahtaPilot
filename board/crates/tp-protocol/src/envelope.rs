//! Envelopes (`contracts/schema/envelope.schema.json`, Go:
//! `internal/protocol/protocol.go`).
//!
//! Like the Go service, the board validates envelopes structurally only: it
//! never interprets intent args or the board state.
//!
//! `args`, `snapshot` and a patch `value` stay raw JSON bytes, exactly as
//! Go's `json.RawMessage`: they are checked for JSON syntax only (numbers of
//! any size, any nesting) and forwarded unchanged.
//!
//! Deliberate differences from Go, both stricter: invalid UTF-8 or a lone
//! surrogate in a string is rejected (Go substitutes U+FFFD), and a patch
//! operation whose key equals `op`, `path` or `value` only up to ASCII case is
//! rejected (Go's decoder would match it case-insensitively).

use std::collections::HashMap;
use std::fmt;

use serde::de::DeserializeOwned;
use serde_json::Value;
use serde_json::value::RawValue;

type Raw = Box<RawValue>;
type Fields = HashMap<String, Raw>;

/// The protocol version carried in every envelope as `v`.
pub const VERSION: i64 = 1;
/// The maximum serialized size of one envelope.
pub const MAX_ENVELOPE_BYTES: usize = 8 * 1024;

/// Every validation failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid(String);

impl Invalid {
    pub(crate) fn new(reason: impl Into<String>) -> Self {
        Self(reason.into())
    }
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid envelope: {}", self.0)
    }
}

impl std::error::Error for Invalid {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Intent,
    Ack,
    State,
    Sync,
    Pointer,
}

impl Kind {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "intent" => Self::Intent,
            "ack" => Self::Ack,
            "state" => Self::State,
            "sync" => Self::Sync,
            "pointer" => Self::Pointer,
            _ => return None,
        })
    }

    fn allowed(self) -> &'static [&'static str] {
        match self {
            Self::Intent => &["v", "kind", "id", "lease", "baseRev", "type", "args"],
            Self::Ack => &["v", "kind", "id", "ok", "rev", "code", "message"],
            Self::State => &["v", "kind", "rev", "snapshot", "patch"],
            Self::Sync => &["v", "kind"],
            Self::Pointer => &["v", "kind", "x", "y"],
        }
    }
}

/// Codes allowed in a negative ack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    BadRequest,
    UnknownType,
    BadArgs,
    Forbidden,
    InvalidState,
    LeaseInvalid,
    ShellOffline,
    RateLimited,
    Internal,
}

impl ErrorCode {
    pub const ALL: [Self; 9] = [
        Self::BadRequest,
        Self::UnknownType,
        Self::BadArgs,
        Self::Forbidden,
        Self::InvalidState,
        Self::LeaseInvalid,
        Self::ShellOffline,
        Self::RateLimited,
        Self::Internal,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BadRequest => "bad_request",
            Self::UnknownType => "unknown_type",
            Self::BadArgs => "bad_args",
            Self::Forbidden => "forbidden",
            Self::InvalidState => "invalid_state",
            Self::LeaseInvalid => "lease_invalid",
            Self::ShellOffline => "shell_offline",
            Self::RateLimited => "rate_limited",
            Self::Internal => "internal",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == s)
    }
}

/// One RFC 6902 subset operation.
#[derive(Debug, Clone)]
pub struct PatchOp {
    pub op: String,
    pub path: String,
    /// The raw JSON of `value`, unchanged.
    pub value: Option<Raw>,
}

/// One validated envelope. Only the fields of its kind are set; `args`,
/// `snapshot` and patch values are the raw JSON bytes as received.
#[derive(Debug, Clone, Default)]
pub struct Envelope {
    pub kind: Option<Kind>,
    pub id: String,
    pub lease: String,
    pub base_rev: Option<i64>,
    pub intent_type: String,
    pub args: Option<Raw>,
    pub ok: Option<bool>,
    pub code: Option<ErrorCode>,
    pub message: String,
    pub rev: Option<i64>,
    pub snapshot: Option<Raw>,
    pub patch: Option<Vec<PatchOp>>,
    pub x: Option<f64>,
    pub y: Option<f64>,
}

impl Envelope {
    /// A negative ack for an intent id (Go: `NewAckError`).
    #[must_use]
    pub fn ack_error(id: &str, code: ErrorCode, message: &str) -> Value {
        serde_json::json!({"v": VERSION, "kind": "ack", "id": id, "ok": false, "code": code.as_str(), "message": message})
    }
}

/// Parses and structurally validates one envelope.
///
/// # Errors
/// [`Invalid`] with the first reason the envelope breaks the contract.
pub fn decode(data: &[u8]) -> Result<Envelope, Invalid> {
    if data.len() > MAX_ENVELOPE_BYTES {
        return Err(Invalid::new(format!(
            "envelope exceeds {MAX_ENVELOPE_BYTES} bytes"
        )));
    }
    let raw: Fields = serde_json::from_slice(data)
        .map_err(|e| Invalid::new(format!("not a JSON object: {e}")))?;

    // Typed reads first, as Go's struct decoding fails on a wrong JSON type
    // before any rule is checked. `null` reads as absent, as in Go.
    let v = typed::<i64>(&raw, "v")?.unwrap_or(0);
    let kind_text = string(&raw, "kind")?;
    let mut env = Envelope {
        id: string(&raw, "id")?,
        lease: string(&raw, "lease")?,
        base_rev: typed(&raw, "baseRev")?,
        intent_type: string(&raw, "type")?,
        args: raw.get("args").cloned(),
        ok: typed(&raw, "ok")?,
        message: string(&raw, "message")?,
        rev: typed(&raw, "rev")?,
        snapshot: raw.get("snapshot").cloned(),
        patch: patch(&raw)?,
        x: typed(&raw, "x")?,
        y: typed(&raw, "y")?,
        ..Envelope::default()
    };
    let code = string(&raw, "code")?;

    if v != VERSION {
        return Err(Invalid::new(format!("unsupported version {v}")));
    }
    let kind = Kind::parse(&kind_text)
        .ok_or_else(|| Invalid::new(format!("unknown kind {kind_text:?}")))?;
    let allowed = kind.allowed();
    if let Some(k) = raw.keys().find(|k| !allowed.contains(&k.as_str())) {
        return Err(Invalid::new(format!(
            "field {k:?} not allowed for kind {kind_text:?}"
        )));
    }
    env.kind = Some(kind);
    match kind {
        Kind::Intent => validate_intent(&env, &raw)?,
        Kind::Ack => env.code = validate_ack(&env, &code)?,
        Kind::State => validate_state(&env, &raw)?,
        Kind::Sync => {}
        Kind::Pointer => validate_pointer(&env)?,
    }
    Ok(env)
}

/// Reads `key` as `T`; absent or `null` is `None`, any other type is an error.
fn typed<T: DeserializeOwned>(raw: &Fields, key: &str) -> Result<Option<T>, Invalid> {
    raw.get(key).map_or(Ok(None), |value| {
        serde_json::from_str::<Option<T>>(value.get())
            .map_err(|_| Invalid::new(format!("decode: field {key:?} has the wrong type")))
    })
}

fn string(raw: &Fields, key: &str) -> Result<String, Invalid> {
    Ok(typed::<String>(raw, key)?.unwrap_or_default())
}

fn patch(raw: &Fields) -> Result<Option<Vec<PatchOp>>, Invalid> {
    if !raw.contains_key("patch") {
        return Ok(None);
    }
    let items = typed::<Vec<Option<Fields>>>(raw, "patch")?.unwrap_or_default();
    items
        .into_iter()
        .map(|item| {
            let Some(op) = item else {
                return Ok(PatchOp {
                    op: String::new(),
                    path: String::new(),
                    value: None,
                });
            };
            for key in op.keys() {
                let folded = ["op", "path", "value"]
                    .iter()
                    .any(|name| key != name && key.eq_ignore_ascii_case(name));
                if folded {
                    return Err(Invalid::new(format!(
                        "patch key {key:?} differs only in case"
                    )));
                }
            }
            Ok(PatchOp {
                op: string(&op, "op")?,
                path: string(&op, "path")?,
                value: op.get("value").cloned(),
            })
        })
        .collect::<Result<_, _>>()
        .map(Some)
}

/// `^[A-Za-z0-9_-]{16,64}$`
fn valid_id(id: &str) -> bool {
    (16..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// `^[a-z]+(\.[a-z]+)+$`, 3 to 64 bytes.
fn valid_type(t: &str) -> bool {
    let mut parts = t.split('.');
    (3..=64).contains(&t.len())
        && t.contains('.')
        && parts.all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase()))
}

/// `^(/[^/]+)+$`
fn valid_path(p: &str) -> bool {
    p.strip_prefix('/')
        .is_some_and(|rest| rest.split('/').all(|seg| !seg.is_empty()))
}

/// Go: the trimmed raw bytes start with `{`.
fn is_object(v: Option<&Raw>) -> bool {
    v.is_some_and(|raw| raw.get().trim_start().starts_with('{'))
}

fn validate_intent(env: &Envelope, raw: &Fields) -> Result<(), Invalid> {
    if !valid_id(&env.id) {
        return Err(Invalid::new("intent id must match ^[A-Za-z0-9_-]{16,64}$"));
    }
    if env.base_rev.is_none_or(|r| r < 0) {
        return Err(Invalid::new(
            "intent baseRev must be a non-negative integer",
        ));
    }
    if !valid_type(&env.intent_type) {
        return Err(Invalid::new(format!(
            "intent type {:?} is malformed",
            env.intent_type
        )));
    }
    if !env.lease.is_empty() && !(8..=128).contains(&env.lease.len()) {
        return Err(Invalid::new("intent lease length out of range"));
    }
    if !raw.contains_key("args") {
        return Err(Invalid::new("intent args required"));
    }
    if !is_object(env.args.as_ref()) {
        return Err(Invalid::new("intent args must be an object"));
    }
    Ok(())
}

fn validate_ack(env: &Envelope, code: &str) -> Result<Option<ErrorCode>, Invalid> {
    if !valid_id(&env.id) {
        return Err(Invalid::new("ack id must match ^[A-Za-z0-9_-]{16,64}$"));
    }
    let Some(ok) = env.ok else {
        return Err(Invalid::new("ack ok required"));
    };
    if env.message.len() > 200 {
        return Err(Invalid::new("ack message too long"));
    }
    if ok {
        if env.rev.is_none_or(|r| r < 0) {
            return Err(Invalid::new("positive ack requires rev"));
        }
        if !code.is_empty() {
            return Err(Invalid::new("positive ack must not carry code"));
        }
        return Ok(None);
    }
    ErrorCode::parse(code)
        .map(Some)
        .ok_or_else(|| Invalid::new(format!("negative ack requires a known code, got {code:?}")))
}

fn validate_state(env: &Envelope, raw: &Fields) -> Result<(), Invalid> {
    if env.rev.is_none_or(|r| r < 0) {
        return Err(Invalid::new("state rev required"));
    }
    let has_snapshot = raw.contains_key("snapshot");
    if has_snapshot == raw.contains_key("patch") {
        return Err(Invalid::new(
            "state must carry exactly one of snapshot or patch",
        ));
    }
    if has_snapshot && !is_object(env.snapshot.as_ref()) {
        return Err(Invalid::new("state snapshot must be an object"));
    }
    for (i, op) in env.patch.iter().flatten().enumerate() {
        if !matches!(op.op.as_str(), "add" | "replace" | "remove") {
            return Err(Invalid::new(format!(
                "patch[{i}] op {:?} not allowed",
                op.op
            )));
        }
        if !valid_path(&op.path) {
            return Err(Invalid::new(format!(
                "patch[{i}] path {:?} malformed",
                op.path
            )));
        }
    }
    Ok(())
}

fn validate_pointer(env: &Envelope) -> Result<(), Invalid> {
    let (Some(x), Some(y)) = (env.x, env.y) else {
        return Err(Invalid::new("pointer requires x and y"));
    };
    if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
        return Err(Invalid::new("pointer coordinates must be within [0,1]"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixtures(dir: &str) -> Vec<(String, Vec<u8>)> {
        let dir = crate::contracts_dir().join("fixtures").join(dir);
        let mut out: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .map(|p| {
                (
                    p.file_name().unwrap().to_string_lossy().into_owned(),
                    std::fs::read(&p).unwrap(),
                )
            })
            .collect();
        out.sort();
        assert!(!out.is_empty(), "no fixtures in {}", dir.display());
        out
    }

    #[test]
    fn valid_fixtures_decode() {
        for (name, data) in fixtures("valid") {
            if let Err(e) = decode(&data) {
                panic!("{name}: expected valid, got {e}");
            }
        }
    }

    #[test]
    fn invalid_fixtures_are_rejected() {
        for (name, data) in fixtures("invalid") {
            assert!(decode(&data).is_err(), "{name}: expected rejection");
        }
    }

    #[test]
    fn own_negative_ack_is_valid() {
        let ack = Envelope::ack_error(
            "01JB7Q3M9Z8K2N4P6R8T0V2X4Y",
            ErrorCode::ShellOffline,
            "shell not connected",
        );
        let env = decode(ack.to_string().as_bytes()).unwrap();
        assert_eq!(env.code, Some(ErrorCode::ShellOffline));
    }

    #[test]
    fn oversized_envelope_is_rejected() {
        assert!(decode(&vec![b' '; MAX_ENVELOPE_BYTES + 1]).is_err());
    }

    /// Edge cases where Go's `encoding/json` behaviour decides the answer.
    #[test]
    fn mirrors_go_decoding_rules() {
        let cases: &[(&str, bool)] = &[
            (r#"{"v":1,"kind":"sync"}"#, true),
            (r#"{"v":1.0,"kind":"sync"}"#, false),
            (r#"{"v":"1","kind":"sync"}"#, false),
            (r#"{"v":null,"kind":"sync"}"#, false),
            (r#"{"v":1,"kind":"sync","V":1}"#, false),
            (r#"{"v":1,"kind":"sync"} {}"#, false),
            ("null", false),
            (r#"{"v":1,"kind":"state","rev":0,"patch":null}"#, true),
            (r#"{"v":1,"kind":"state","rev":0,"snapshot":null}"#, false),
            (r#"{"v":1,"kind":"state","rev":0,"patch":[null]}"#, false),
            (
                r#"{"v":1,"kind":"state","rev":0,"patch":[{"op":"add","path":"/a","from":"/b"}]}"#,
                true,
            ),
            (
                r#"{"v":1,"kind":"state","rev":0,"patch":[{"op":"add","path":"/a//b"}]}"#,
                false,
            ),
            (r#"{"v":1,"kind":"state","rev":-1,"patch":[]}"#, false),
            (
                r#"{"v":1,"kind":"state","rev":9223372036854775808,"patch":[]}"#,
                false,
            ),
            (r#"{"v":1,"kind":"pointer","x":0,"y":1}"#, true),
            (r#"{"v":1,"kind":"pointer","x":0.5,"y":"0.5"}"#, false),
            (
                r#"{"v":1,"kind":"intent","id":"abcdefghijklmnop","baseRev":0,"type":"a.b","args":{}}"#,
                true,
            ),
            (
                r#"{"v":1,"kind":"intent","id":"abcdefghijklmnop","baseRev":0,"type":"a.b","args":null}"#,
                false,
            ),
            (
                r#"{"v":1,"kind":"intent","id":"abcdefghijklmnop","baseRev":0,"type":"a.b","args":{},"lease":"short"}"#,
                false,
            ),
            (
                r#"{"v":1,"kind":"intent","id":"abcdefghijklmnop","baseRev":0,"type":"a.","args":{}}"#,
                false,
            ),
            (
                r#"{"v":1,"kind":"intent","id":"abcdefghijklmnop","baseRev":0,"type":"ab","args":{}}"#,
                false,
            ),
            (
                r#"{"v":1,"kind":"ack","id":"abcdefghijklmnop","ok":true,"rev":3}"#,
                true,
            ),
            (
                r#"{"v":1,"kind":"ack","id":"abcdefghijklmnop","ok":true,"rev":3,"code":"internal"}"#,
                false,
            ),
            (
                r#"{"v":1,"kind":"ack","id":"abcdefghijklmnop","ok":false,"code":"nope"}"#,
                false,
            ),
        ];
        for (text, want) in cases {
            assert_eq!(decode(text.as_bytes()).is_ok(), *want, "{text}");
        }
        let long = format!(
            r#"{{"v":1,"kind":"ack","id":"abcdefghijklmnop","ok":false,"code":"internal","message":"{}"}}"#,
            "ı".repeat(101)
        );
        assert!(
            decode(long.as_bytes()).is_err(),
            "message limit counts bytes"
        );
    }

    /// `args`, `snapshot` and patch values are `json.RawMessage` in Go: any
    /// number, any depth, and their bytes forwarded untouched.
    #[test]
    fn raw_values_pass_through_unchanged() {
        let deep = format!("{}{}", "[".repeat(300), "]".repeat(300));
        let args = format!(r#"{{"z":1e400,"a":0.30000000000000004,"a":2,"deep":{deep}}}"#);
        let text = format!(
            r#"{{"v":1,"kind":"intent","id":"abcdefghijklmnop","baseRev":0,"type":"a.b","args":{args}}}"#
        );
        let env = decode(text.as_bytes()).unwrap();
        assert_eq!(env.args.unwrap().get(), args);
        let patch = r#"{"v":1,"kind":"state","rev":1,"patch":[{"op":"add","path":"/n","value":{"b":1e999,"a":[1]}}]}"#;
        let env = decode(patch.as_bytes()).unwrap();
        assert_eq!(
            env.patch.unwrap()[0].value.as_ref().unwrap().get(),
            r#"{"b":1e999,"a":[1]}"#
        );
        assert!(decode(br#"{"v":1,"kind":"intent","id":"abcdefghijklmnop","baseRev":0,"type":"a.b","args":{"a":}}"#).is_err());
        assert!(
            decode(br#"{"v":1,"kind":"pointer","x":1e400,"y":0}"#).is_err(),
            "Go cannot hold 1e400 in a float64 either"
        );
    }

    #[test]
    fn stricter_than_go_where_documented() {
        assert!(
            decode(br#"{"v":1,"kind":"state","rev":0,"patch":[{"OP":"add","path":"/a"}]}"#)
                .is_err()
        );
        assert!(decode(b"{\"v\":1,\"kind\":\"ack\",\"id\":\"abcdefghijklmnop\",\"ok\":false,\"code\":\"internal\",\"message\":\"\xff\"}").is_err());
    }
}
