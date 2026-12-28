//! Who may ask: a board by its signed request (docs/SECURITY.md §3), the
//! owner's computer by the lab token, any other computer the owner has let in
//! by its signed request (ADR 0059).

use std::{
    collections::{HashSet, VecDeque},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signer as _, VerifyingKey};
use http_body_util::BodyExt as _;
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
        self.proves(asker, key, body)?;
        let mut seen = self.seen.lock().map_err(|_| Denied::Internal)?;
        seen.remember(&asker.sig, Instant::now())
    }

    /// The signature and its time, without remembering it.
    fn proves(&self, asker: &Asker, key: &VerifyingKey, body: &[u8]) -> Result<(), Denied> {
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
        Ok(())
    }
}

/// Whose key a request is signed with.
#[derive(Debug, Clone, Copy)]
enum Who {
    Board,
    Computer,
}

/// Whether the request says it is signed; the lab token comes without that.
pub fn is_signed(headers: &HeaderMap) -> bool {
    headers.contains_key(HEADER_BOARD)
}

/// Who a request says it comes from; nothing is proved yet.
fn named(req: &Request<Incoming>) -> Result<Asker, Denied> {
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
    Ok(Asker {
        board: board.to_owned(),
        method: req.method().as_str().to_owned(),
        uri: req
            .uri()
            .path_and_query()
            .map_or_else(String::new, |p| p.as_str().to_owned()),
        time: time.to_owned(),
        sig: sig.to_owned(),
    })
}

/// The one a request names, and that one's key; nothing is proved yet.
async fn claim(
    app: &Arc<App>,
    req: &Request<Incoming>,
    who: Who,
) -> Result<(Asker, VerifyingKey), Denied> {
    let asker = named(req)?;
    let id = asker.board.clone();
    let key: Option<[u8; 32]> = app
        .db(move |_, conn| {
            let sql = match who {
                Who::Board => "SELECT public_key FROM boards WHERE id = ?1",
                Who::Computer => {
                    "SELECT public_key FROM computers WHERE id = ?1 AND approved_at IS NOT NULL"
                }
            };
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
    let (asker, key) = claim(app, req, Who::Board).await?;
    app.auth.check(&asker, &key, b"")?;
    Ok(asker.board)
}

/// Lets a computer to the tunnel: by the lab token or its own signature,
/// which gives its id.
pub async fn tunnel_lab(app: &Arc<App>, req: &Request<Incoming>) -> Result<Option<String>, Denied> {
    if !is_signed(req.headers()) {
        return app.auth.lab(req.headers()).map(|()| None);
    }
    if !app.auth.lab_enabled() {
        return Err(Denied::Disabled);
    }
    let (asker, key) = claim(app, req, Who::Computer).await?;
    app.auth.check(&asker, &key, b"")?;
    Ok(Some(asker.board))
}

/// The refusal of a signed request. A wrong clock is told in a signed answer.
fn refusal(app: &App, asker: &Asker, denied: Denied) -> Response<Body> {
    match denied {
        Denied::Skew => {
            let now = serde_json::json!({ "error": "clock_skew", "serverTime": crate::unix_ms() });
            signed(app, asker, StatusCode::UNAUTHORIZED, &now)
        }
        other => unsigned(other),
    }
}

fn unsigned(denied: Denied) -> Response<Body> {
    match denied {
        Denied::Unauthorized | Denied::Disabled | Denied::Skew => {
            http::error(StatusCode::UNAUTHORIZED, "unauthorized")
        }
        Denied::Busy => http::error(StatusCode::SERVICE_UNAVAILABLE, "busy"),
        Denied::Internal => http::internal(),
    }
}

/// Checks the signed request of a computer the owner has let in.
pub async fn computer(
    app: &Arc<App>,
    req: &mut Request<Incoming>,
    limit: usize,
) -> Result<(Asker, Bytes), Response<Body>> {
    let (asker, key) = claim(app, req, Who::Computer).await.map_err(unsigned)?;
    let body = http::read(req, limit).await?;
    let checked = app.auth.check(&asker, &key, &body);
    checked.map_err(|d| refusal(app, &asker, d))?;
    let id = asker.board.clone();
    app.db(move |_, conn| {
        conn.execute(
            "UPDATE computers SET last_seen_at = ?1 WHERE id = ?2
             AND (last_seen_at IS NULL OR last_seen_at <= ?1 - 30)",
            (unix_now(), id),
        )
    })
    .await?;
    Ok((asker, body))
}

/// Checks that who asks holds `key`, whoever that is, and is named by it.
/// Strangers' signatures take no place in the boards' memory; a repeated
/// hello changes nothing.
pub fn newcomer(
    app: &App,
    req: &Request<Incoming>,
    key: &VerifyingKey,
    body: &[u8],
) -> Result<Asker, Response<Body>> {
    let asker = named(req).map_err(unsigned)?;
    if asker.board != tp_protocol::sha256_hex(key.as_bytes()) {
        return Err(unsigned(Denied::Unauthorized));
    }
    let checked = app.auth.proves(&asker, key, body);
    checked.map_err(|d| refusal(app, &asker, d))?;
    Ok(asker)
}

/// Checks a board's signed request and notes that the board is there. Only
/// an enrolled board's body is read at all.
pub async fn board(
    app: &Arc<App>,
    req: &mut Request<Incoming>,
    limit: usize,
) -> Result<(Asker, Bytes), Response<Body>> {
    let (asker, key) = claim(app, req, Who::Board).await.map_err(unsigned)?;
    let body = http::read(req, limit).await?;
    // The board sets its own clock by the answer to a wrong one.
    let checked = app.auth.check(&asker, &key, &body);
    checked.map_err(|d| refusal(app, &asker, d))?;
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

/// Signs an answer that was made for the lab token's side too.
pub async fn sign_whole(app: &App, asker: &Asker, answer: Response<Body>) -> Response<Body> {
    let (parts, body) = answer.into_parts();
    let Ok(body) = body.collect().await else {
        return http::internal();
    };
    let mut r = sign(app, asker, parts.status, body.to_bytes().into());
    for (name, value) in &parts.headers {
        r.headers_mut().insert(name, value.clone());
    }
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
