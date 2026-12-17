//! Who may use the tunnel: a board by its signed request (docs/SECURITY.md §3,
//! the same check as Go's `withBoardAuth`), the computer by the lab token.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use ed25519_dalek::VerifyingKey;
use hyper::{HeaderMap, header::AUTHORIZATION};
use rusqlite::{OpenFlags, OptionalExtension as _};
use sha2::{Digest as _, Sha256};
use tp_signing::{HEADER_BOARD, HEADER_SIG, HEADER_TIME, MAX_SKEW, SignatureError};

/// Remembered signatures; more at once is an attack or a defect.
const MAX_REMEMBERED: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Denied {
    Unauthorized,
    /// The lab side is not configured on this server.
    Disabled,
    Busy,
    Internal,
}

pub struct Auth {
    db: PathBuf,
    lab: Option<[u8; 32]>,
    /// Signature → the Unix second after which it can be forgotten.
    seen: Mutex<HashMap<String, i64>>,
    /// This process's start: a restarted server has forgotten what it saw,
    /// so it refuses signatures made before it started (Go: D2).
    started: SystemTime,
}

fn one<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

impl Auth {
    pub fn new(db: PathBuf, lab_token: &str) -> Self {
        Self {
            db,
            lab: (!lab_token.is_empty()).then(|| Sha256::digest(lab_token.as_bytes()).into()),
            seen: Mutex::new(HashMap::new()),
            started: SystemTime::now(),
        }
    }

    /// Checks a board's signed request (empty body) and returns its id.
    pub async fn board(
        &self,
        headers: &HeaderMap,
        method: &str,
        uri: &str,
    ) -> Result<String, Denied> {
        let (Some(board), Some(time), Some(sig)) = (
            one(headers, HEADER_BOARD),
            one(headers, HEADER_TIME),
            one(headers, HEADER_SIG),
        ) else {
            return Err(Denied::Unauthorized);
        };
        let id_ok = board.len() == 64
            && board
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase());
        if !id_ok || time.len() > 32 || sig.len() > 100 {
            return Err(Denied::Unauthorized);
        }
        let key = self.board_key(board.to_owned()).await?;
        match tp_signing::verify(&key, method, uri, time, sig, b"", SystemTime::now()) {
            Ok(()) => {}
            Err(SignatureError::Invalid | SignatureError::Skew) => {
                return Err(Denied::Unauthorized);
            }
        }
        let unix: i64 = time.parse().map_err(|_| Denied::Unauthorized)?;
        let signed_at =
            u64::try_from(unix).map_or(UNIX_EPOCH, |s| UNIX_EPOCH + Duration::from_secs(s));
        if signed_at < self.started {
            return Err(Denied::Unauthorized);
        }
        self.remember(format!("{board}:{sig}"), unix)?;
        Ok(board.to_owned())
    }

    async fn board_key(&self, board: String) -> Result<VerifyingKey, Denied> {
        let db = self.db.clone();
        let found = tokio::task::spawn_blocking(move || -> rusqlite::Result<Option<Vec<u8>>> {
            let conn = rusqlite::Connection::open_with_flags(
                &db,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )?;
            conn.busy_timeout(Duration::from_secs(5))?;
            conn.query_row(
                "SELECT public_key FROM boards WHERE id = ?1",
                [&board],
                |row| row.get(0),
            )
            .optional()
        })
        .await
        .map_err(|_| Denied::Internal)?
        .map_err(|e| {
            eprintln!("board key: {e}");
            Denied::Internal
        })?;
        let bytes: [u8; 32] = found
            .ok_or(Denied::Unauthorized)?
            .try_into()
            .map_err(|_| Denied::Unauthorized)?;
        VerifyingKey::from_bytes(&bytes).map_err(|_| Denied::Unauthorized)
    }

    /// Replay protection: a signature is accepted once while its time is valid.
    fn remember(&self, key: String, unix: i64) -> Result<(), Denied> {
        let now = unix_now();
        let mut seen = self.seen.lock().map_err(|_| Denied::Internal)?;
        seen.retain(|_, until| *until >= now);
        if seen.contains_key(&key) {
            return Err(Denied::Unauthorized);
        }
        if seen.len() >= MAX_REMEMBERED {
            return Err(Denied::Busy);
        }
        let skew = i64::try_from(MAX_SKEW.as_secs()).unwrap_or(i64::MAX);
        seen.insert(key, unix.saturating_add(skew).saturating_add(1));
        Ok(())
    }

    /// Checks the computer's `Authorization: Bearer <lab token>`.
    pub fn lab(&self, headers: &HeaderMap) -> Result<(), Denied> {
        let want = self.lab.ok_or(Denied::Disabled)?;
        // No failure counter: the token is 32 random bytes, and the owner
        // wants nothing between them and their board but the token itself.
        let given = one(headers, AUTHORIZATION.as_str()).and_then(|v| v.strip_prefix("Bearer "));
        let got: [u8; 32] = Sha256::digest(given.unwrap_or_default().as_bytes()).into();
        if given.is_some() && got == want {
            Ok(())
        } else {
            Err(Denied::Unauthorized)
        }
    }
}
