//! The lines between `tahtapilotd` and the desktop agent
//! (`tahtapilot-masaustu`): NDJSON over the agent socket, each object tagged
//! by `t` (docs/PROTOCOL.md §13). Both binaries use these types, so the two
//! ends cannot drift apart.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::v2::ProgramKind;

/// Where the service listens and the agent connects on the board
/// (`TP_IPC_SOCKET` overrides it at both ends).
pub const SOCKET_PATH: &str = "/run/tahtapilot/sahne.sock";
/// One agent line: a base64 JPEG of at most 200 KiB is ≈ 274 KiB.
pub const MAX_AGENT_LINE: usize = 320 * 1024;
/// One service line.
pub const MAX_SERVICE_LINE: usize = 64 * 1024;
/// A live frame, JPEG bytes.
pub const MAX_FRAME_BYTES: usize = 200 * 1024;
/// A full lab screenshot, JPEG bytes.
pub const MAX_SHOT_BYTES: usize = 4 << 20;
/// One `lab-shot` chunk, base64 characters (36 KiB of JPEG).
pub const MAX_CHUNK_CHARS: usize = 48 * 1024;

/// Agent → service. The service refuses unknown fields.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "t", deny_unknown_fields)]
pub enum FromAgent {
    #[serde(rename = "hello")]
    Hello { version: String },
    /// Parts of the state the agent sees: any of `focus`, `windows`,
    /// `media`, `audio`, `power` and `open` (only `null`). A `Value`: serde
    /// cannot buffer a `RawValue` in a tagged enum.
    #[serde(rename = "facts")]
    Facts { facts: Value },
    /// The result of a `do`; `kind` names the program a `file.open` used.
    #[serde(rename = "done")]
    Done {
        id: String,
        ok: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<ProgramKind>,
    },
    /// One screen frame, standard base64 JPEG.
    #[serde(rename = "frame")]
    Frame { jpeg: String },
    /// The pairing notification's "Reddet" button.
    #[serde(rename = "pair-reject")]
    PairReject {
        #[serde(rename = "pairingId")]
        pairing_id: String,
    },
    /// The pairing's four digits are on the screen; the phone may say so.
    #[serde(rename = "pair-shown")]
    PairShown {
        #[serde(rename = "pairingId")]
        pairing_id: String,
    },
    /// "Telefonla bağlan": the agent wants an invite to show as a QR.
    #[serde(rename = "invite-request")]
    InviteRequest {},
    /// "Telefonları unut": revoke every paired phone.
    #[serde(rename = "forget-request")]
    ForgetRequest {},
    /// "Denetimi bitir": end the phone's lease.
    #[serde(rename = "release-request")]
    ReleaseRequest {},
    /// One screenshot chunk for a lab job: consecutive `seq` from 0,
    /// standard base64 of at most [`MAX_CHUNK_CHARS`].
    #[serde(rename = "lab-shot")]
    LabShot {
        id: String,
        seq: u32,
        last: bool,
        b64: String,
    },
    /// The end of a lab job; `error` matches `^[a-z_]{1,32}$`.
    #[serde(rename = "lab-result")]
    LabResult {
        id: String,
        ok: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        data: Option<Value>,
    },
}

/// What a lab job asks of the agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LabKind {
    /// The full screen, at most [`MAX_SHOT_BYTES`].
    Shot,
    /// A live frame, at most [`MAX_FRAME_BYTES`].
    Frame,
    /// The desktop facts of ROADMAP Step 5.1.
    Probe,
}

/// A file on its way to the board (ADR 0057).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arriving {
    pub coming: String,
    pub size: u64,
}

/// Service → agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum ToAgent {
    #[serde(rename = "welcome")]
    Welcome {
        version: String,
        #[serde(rename = "boardName")]
        board_name: String,
        enrolled: bool,
    },
    /// Carry out an intent; `path` is the vault file for `file.open`, and
    /// `arriving` says where its bytes are until it is whole.
    #[serde(rename = "do")]
    Do {
        id: String,
        #[serde(rename = "type")]
        intent_type: String,
        args: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        arriving: Option<Arriving>,
    },
    #[serde(rename = "invite")]
    Invite {
        url: String,
        #[serde(rename = "expiresAt")]
        expires_at: i64,
    },
    #[serde(rename = "invite-error")]
    InviteError {},
    /// No phone watches (409) or the frame budget is spent (429): stop live
    /// frames; one frame after an action is still welcome.
    #[serde(rename = "live-stop")]
    LiveStop {},
    #[serde(rename = "forget-done")]
    ForgetDone {},
    #[serde(rename = "forget-error")]
    ForgetError {},
    #[serde(rename = "lab")]
    Lab { id: String, kind: LabKind },
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;

    #[test]
    fn both_ends_read_what_the_other_writes() {
        let lab = ToAgent::Lab {
            id: "a".repeat(22),
            kind: LabKind::Frame,
        };
        let line = serde_json::to_string(&lab).unwrap();
        assert_eq!(
            line,
            format!(r#"{{"t":"lab","id":"{}","kind":"frame"}}"#, "a".repeat(22))
        );
        assert_eq!(serde_json::from_str::<ToAgent>(&line).unwrap(), lab);
        let done = FromAgent::Done {
            id: "x".into(),
            ok: true,
            error: None,
            kind: Some(ProgramKind::Pdf),
        };
        let line = serde_json::to_string(&done).unwrap();
        assert_eq!(line, r#"{"t":"done","id":"x","ok":true,"kind":"pdf"}"#);
        assert_matches!(
            serde_json::from_str::<FromAgent>(&line).unwrap(),
            FromAgent::Done { ok: true, .. }
        );
        let welcome = r#"{"t":"welcome","version":"1","boardName":"A","enrolled":true}"#;
        assert_matches!(
            serde_json::from_str::<ToAgent>(welcome).unwrap(),
            ToAgent::Welcome { enrolled: true, .. }
        );
    }
}
