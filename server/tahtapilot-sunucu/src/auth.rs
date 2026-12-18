//! Who may ask: a board by its signed request (docs/SECURITY.md §3), the
//! owner's computer by the lab token.

use std::{
    collections::{HashSet, VecDeque},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signer as _, VerifyingKey};
use hyper::{
    HeaderMap, Request, Response, StatusCode,
    body::{Bytes, Incoming},
    header::{self, AUTHORIZATION, HeaderValue},
};
use rusqlite::OptionalExtension as _;
use sha2::{Digest as _, Sha256};
use tp_signing::{HEADER_BOARD, HEADER_SIG, HEADER_TIME, SignatureError};

use crate::{
    App, field,
    http::{self, Body, one},
    unix_now,
};

/// A signature stays valid for its clock skew both ways: 2 × 180 s.
const REMEMBERED_FOR: Duration = Duration::from_mins(6);
/// Remembered signatures; more at once is a defect. Never forget one early
/// to make room: the request is refused instead.
const MAX_REMEMBERED: usize = 1 << 17;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Denied {
    Unauthorized,
    /// The signature is right, the board's clock is not.
    Skew,
    /// The lab side is not configured on this server.
    Disabled,
    Busy,
    Internal,
}

/// A board's signed request, as its answer has to name it.
#[derive(Debug, Clone)]
pub struct Asker {
    pub board: String,
    method: String,
    uri: String,
    time: String,
    sig: String,
}

pub struct Auth {
    lab: Option<[u8; 32]>,
    seen: Mutex<Seen>,
    /// This process's start: a restarted server has forgotten what it saw,
    /// so it refuses signatures made before it started (D2).
    started: SystemTime,
}

#[derive(Default)]
struct Seen {
    signatures: HashSet<Arc<str>>,
    /// The oldest first.
    until: VecDeque<(Instant, Arc<str>)>,
}

impl Seen {
    /// A signature is accepted once while its time is valid.
    fn remember(&mut self, sig: &str, now: Instant) -> Result<(), Denied> {
        while let Some((_, old)) = self.until.pop_front_if(|(until, _)| *until < now) {
            self.signatures.remove(&old);
        }
        if self.signatures.contains(sig) {
            return Err(Denied::Unauthorized);
        }
        if self.signatures.len() >= MAX_REMEMBERED {
            return Err(Denied::Busy);
        }
        let sig: Arc<str> = sig.into();
        self.signatures.insert(Arc::clone(&sig));
        self.until.push_back((now + REMEMBERED_FOR, sig));
        Ok(())
    }
}

impl Auth {
    pub fn new(lab_token: &str) -> Self {
        Self {
            lab: (!lab_token.is_empty()).then(|| Sha256::digest(lab_token.as_bytes()).into()),
            seen: Mutex::default(),
            started: SystemTime::now(),
        }
    }

    pub fn lab_enabled(&self) -> bool {
        self.lab.is_some()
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

    fn check(&self, asker: &Asker, key: &VerifyingKey, body: &[u8]) -> Result<(), Denied> {
        let Asker {
            method,
            uri,
            time,
            sig,
            ..
        } = asker;
        match tp_signing::verify(key, method, uri, time, sig, body, SystemTime::now()) {
            Ok(()) => {}
            Err(SignatureError::Invalid) => return Err(Denied::Unauthorized),
            Err(SignatureError::Skew) => return Err(Denied::Skew),
        }
        let signed_at = time.parse().map_err(|_| Denied::Unauthorized)?;
        if UNIX_EPOCH + Duration::from_secs(signed_at) < self.started {
            return Err(Denied::Unauthorized);
        }
        let mut seen = self.seen.lock().map_err(|_| Denied::Internal)?;
        seen.remember(sig, Instant::now())
    }
}

/// The board a request names, and that board's key; nothing is proved yet.
async fn claim(app: &Arc<App>, req: &Request<Incoming>) -> Result<(Asker, VerifyingKey), Denied> {
    let headers = req.headers();
    let (Some(board), Some(time), Some(sig)) = (
        one(headers, HEADER_BOARD),
        one(headers, HEADER_TIME),
        one(headers, HEADER_SIG),
    ) else {
        return Err(Denied::Unauthorized);
    };
    if board.len() != 64 || time.len() > 32 || sig.len() > 100 {
        return Err(Denied::Unauthorized);
    }
    let asker = Asker {
        board: board.to_owned(),
        method: req.method().as_str().to_owned(),
        uri: req
            .uri()
            .path_and_query()
            .map_or_else(String::new, |p| p.as_str().to_owned()),
        time: time.to_owned(),
        sig: sig.to_owned(),
    };
    let id = asker.board.clone();
    let key: Option<[u8; 32]> = app
        .db(move |_, conn| {
            let sql = "SELECT public_key FROM boards WHERE id = ?1";
            conn.query_row(sql, [id], |r| r.get(0)).optional()
        })
        .await
        .map_err(|_| Denied::Internal)?;
    let key = VerifyingKey::from_bytes(&key.ok_or(Denied::Unauthorized)?)
        .map_err(|_| Denied::Unauthorized)?;
    Ok((asker, key))
}

/// Checks a board's signed request without a body and returns the board's id.
pub async fn tunnel(app: &Arc<App>, req: &Request<Incoming>) -> Result<String, Denied> {
    let (asker, key) = claim(app, req).await?;
    app.auth.check(&asker, &key, b"")?;
    Ok(asker.board)
}

/// Checks a board's signed request and notes that the board is there. Only
/// an enrolled board's body is read at all.
pub async fn board(
    app: &Arc<App>,
    req: &mut Request<Incoming>,
    limit: usize,
) -> Result<(Asker, Bytes), Response<Body>> {
    let denied = |d| match d {
        Denied::Unauthorized | Denied::Disabled | Denied::Skew => {
            http::error(StatusCode::UNAUTHORIZED, "unauthorized")
        }
        Denied::Busy => http::error(StatusCode::SERVICE_UNAVAILABLE, "busy"),
        Denied::Internal => http::internal(),
    };
    let (asker, key) = claim(app, req).await.map_err(denied)?;
    let body = http::read(req, limit).await?;
    match app.auth.check(&asker, &key, &body) {
        Ok(()) => {}
        Err(Denied::Skew) => {
            // The board sets its own clock by this, so it is signed.
            let now = serde_json::json!({ "error": "clock_skew", "serverTime": crate::unix_ms() });
            return Err(signed(app, &asker, StatusCode::UNAUTHORIZED, &now));
        }
        Err(d) => return Err(denied(d)),
    }
    let board = asker.board.clone();
    app.db(move |app, conn| {
        field::board_seen(app, &board);
        let now = unix_now();
        conn.execute(
            "UPDATE boards SET last_seen_at = ?1 WHERE id = ?2 AND (last_seen_at IS NULL OR last_seen_at <= ?1 - 30)",
            (now, board),
        )
    })
    .await?;
    Ok((asker, body))
}

/// An answer that the board can check: the signature binds it to the very
/// request (TLS is not trusted on the MEB network, ADR 0006).
pub fn signed(
    app: &App,
    asker: &Asker,
    status: StatusCode,
    body: &impl serde::Serialize,
) -> Response<Body> {
    let body = serde_json::to_vec(body).expect("answers are plain JSON");
    let mut r = sign(app, asker, status, body);
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    r
}

/// A signed `204 No Content`.
pub fn done(app: &App, asker: &Asker) -> Response<Body> {
    sign(app, asker, StatusCode::NO_CONTENT, Vec::new())
}

fn sign(app: &App, asker: &Asker, status: StatusCode, body: Vec<u8>) -> Response<Body> {
    let canonical = tp_protocol::response_canonical(
        &asker.method,
        &asker.uri,
        &asker.board,
        &asker.time,
        &asker.sig,
        status.as_u16(),
        &body,
    );
    let signature = URL_SAFE_NO_PAD.encode(app.signer.sign(&canonical).to_bytes());
    let mut r = http::bytes(status, body);
    r.headers_mut().insert(
        tp_protocol::HEADER_SERVER_SIG,
        HeaderValue::from_str(&signature).expect("base64 fits in a header"),
    );
    http::set_cache(&mut r, "no-store");
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signature_is_used_once_and_forgotten_only_when_it_is_worthless() {
        let mut seen = Seen::default();
        let now = Instant::now();
        assert_eq!(seen.remember("a", now), Ok(()));
        assert_eq!(seen.remember("b", now), Ok(()));
        assert_eq!(seen.remember("a", now), Err(Denied::Unauthorized));
        let last = now + REMEMBERED_FOR;
        assert_eq!(seen.remember("a", last), Err(Denied::Unauthorized));
        let after = last + Duration::from_secs(1);
        assert_eq!(seen.remember("a", after), Ok(()));
        assert_eq!((seen.signatures.len(), seen.until.len()), (1, 1));
    }

    #[test]
    fn a_full_memory_refuses_rather_than_forgets() {
        let mut seen = Seen::default();
        let now = Instant::now();
        for n in 0..MAX_REMEMBERED {
            seen.remember(&n.to_string(), now).unwrap();
        }
        assert_eq!(seen.remember("new", now), Err(Denied::Busy));
        assert_eq!(seen.remember("0", now), Err(Denied::Unauthorized));
    }
}
