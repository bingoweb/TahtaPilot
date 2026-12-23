//! A phone meets its board (docs/PROTOCOL.md §8, ADR 0052): the board shows a
//! QR code with an invite, the phone redeems it, the board shows four digits
//! and says it did, the teacher types them on the phone.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use hyper::{
    Request, StatusCode,
    body::{Bytes, Incoming},
};
use rusqlite::{Connection, OptionalExtension as _};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest as _, Sha256};

use crate::{
    App,
    auth::{Asker, done, signed},
    board::is_id,
    http::{self, Reply, bad_request, error, json as answer, not_found},
    queue, token, unix_now,
};

/// How long a QR code is good for: scanning it, opening the page and typing a
/// name takes a teacher far longer than the 60 s of before (ADR 0052).
const INVITE: i64 = 5 * 60;
/// How long a phone waits for its four digits.
pub(crate) const PAIRING: i64 = 5 * 60;
const TRIES: i64 = 3;
const BODY: usize = 4096;

const PENDING: &str = "pending_approval";
const APPROVED: &str = "approved";
const REJECTED: &str = "rejected";
const EXPIRED: &str = "expired";

pub fn prune(conn: &Connection, now: i64) -> rusqlite::Result<()> {
    let cutoff = now - 7 * 86400;
    conn.execute("DELETE FROM pairings WHERE created_at < ?1", [cutoff])?;
    conn.execute("DELETE FROM invites WHERE expires_at < ?1", [cutoff])?;
    Ok(())
}

/// The stored form of an invite: what a copy of the database shows cannot
/// be redeemed.
fn invite_id(token: &str) -> String {
    tp_protocol::sha256_hex(token.as_bytes())
}

fn status_at(status: &str, created: i64, now: i64) -> &str {
    if status == PENDING && now - created > PAIRING {
        EXPIRED
    } else {
        status
    }
}

/// The pairings whose digits a board has said it shows. Memory is enough: a
/// restarted server only stops saying "shown" about pairings in flight.
#[derive(Default)]
pub struct Shown(Mutex<HashMap<String, i64>>);

impl Shown {
    fn mark(&self, pairing: &str, now: i64) {
        let mut shown = self.0.lock().expect("no holder panics");
        shown.retain(|_, at| now - *at <= PAIRING);
        shown.insert(pairing.to_owned(), now);
    }

    fn has(&self, pairing: &str) -> bool {
        self.0
            .lock()
            .expect("no holder panics")
            .contains_key(pairing)
    }
}

/// `POST /v1/board/invite`: a new invite. One still running stays good: the
/// teacher may be holding the phone to the earlier code.
pub async fn invite(app: &Arc<App>, asker: &Asker) -> Reply {
    let asker = asker.clone();
    app.db(move |app, conn| {
        let token = token();
        let now = unix_now();
        let expires = now + INVITE;
        let tx = conn.transaction()?;
        let sql = "DELETE FROM invites WHERE board_id = ?1 AND used_at IS NULL AND expires_at < ?2";
        tx.execute(sql, (&asker.board, now))?;
        tx.execute(
            "INSERT INTO invites (id, board_id, expires_at) VALUES (?1, ?2, ?3)",
            (invite_id(&token), &asker.board, expires),
        )?;
        tx.commit()?;
        let url = format!("{}/e/{token}", app.config.public_url);
        let invite = json!({ "invite": token, "url": url, "expiresAt": expires });
        Ok(signed(app, &asker, StatusCode::OK, &invite))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Redeem {
    invite: String,
    device_public_key: String,
    device_name: String,
}

/// The board shows this name: it has to say something.
fn valid_name(name: &str) -> bool {
    let invisible = |c: char| {
        c.is_whitespace()
            || matches!(c,
                '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}'..='\u{1160}' | '\u{17b4}'..='\u{17b5}'
                | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{e000}'..='\u{f8ff}'
                | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}'
                | '\u{e0000}'..='\u{10ffff}')
    };
    (1..=40).contains(&name.encode_utf16().count())
        && !name
            .chars()
            .any(|c| c.is_control() || c == char::REPLACEMENT_CHARACTER)
        && !name.chars().all(invisible)
}

/// A P-256 key as a browser exports it (65 bytes, uncompressed).
pub fn phone_key(raw: &[u8]) -> Option<p256::ecdsa::VerifyingKey> {
    let key = Some(raw).filter(|k| k.len() == 65)?;
    p256::ecdsa::VerifyingKey::from_sec1_bytes(key).ok()
}

/// Four digits, each code as likely as the next.
fn new_code() -> String {
    const EVEN: u32 = u32::MAX - u32::MAX % 10_000;
    loop {
        let n = getrandom::u32().expect("the system has randomness");
        if n < EVEN {
            return format!("{:04}", n % 10_000);
        }
    }
}

/// Bound to its pairing: a stored hash says nothing of another code.
fn code_hash(pairing: &str, code: &str) -> [u8; 32] {
    Sha256::digest(format!("tahtapilot-pair-code-v1\n{pairing}\n{code}")).into()
}

/// `POST /v1/pair/redeem`
pub async fn redeem(app: &Arc<App>, req: &mut Request<Incoming>) -> Reply {
    if !app.limits.pair.allow(req.headers()) {
        return Err(http::rate_limited());
    }
    let wanted: Redeem = http::read_json(req, BODY).await?;
    if !is_id(&wanted.invite) || !valid_name(&wanted.device_name) {
        return Err(bad_request());
    }
    let key = URL_SAFE_NO_PAD
        .decode(&wanted.device_public_key)
        .ok()
        .filter(|raw| phone_key(raw).is_some())
        .ok_or_else(bad_request)?;
    app.db(move |app, conn| {
        let (pairing, name, now) = (token(), &wanted.device_name, unix_now());
        let tx = conn.transaction()?;
        // Unknown, used and expired invites all look the same.
        let sql = "UPDATE invites SET used_at = ?1 WHERE id = ?2 AND used_at IS NULL
                   AND expires_at >= ?1 RETURNING board_id";
        let board: Option<String> = tx
            .query_row(sql, (now, invite_id(&wanted.invite)), |r| r.get(0))
            .optional()?;
        let Some(board) = board else {
            // The phone's line may have dropped the answer: the same phone with
            // the same invite gets its pairing again.
            return Ok(match again(&tx, &wanted.invite, &key, now)? {
                Some(redeemed) => answer(StatusCode::OK, &redeemed),
                None => error(StatusCode::GONE, "invite_gone"),
            });
        };
        let sql = "UPDATE devices SET approved_at = ?1
                   WHERE board_id = ?2 AND public_key = ?3 AND revoked_at IS NULL";
        let known = tx.execute(sql, (now, &board, &key))? > 0;
        if known {
            drop_spare_invites(&tx, &board)?;
        }
        let code = (!known).then(new_code);
        let hash = code.as_ref().map(|code| code_hash(&pairing, code));
        let status = if known { APPROVED } else { PENDING };
        tx.execute(
            "INSERT INTO pairings
             (id, board_id, device_public_key, device_name, status, created_at, code_hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            (&pairing, &board, &key, name, status, now, hash),
        )?;
        tx.commit()?;
        let mut redeemed = json!({ "pairingId": pairing, "status": status });
        if let Some(code) = code {
            let ask = json!({ "pairingId": pairing, "deviceName": name, "code": code });
            if queue::tell(app, conn, &board, "system.approval", &ask).is_err() {
                set_status(conn, &pairing, EXPIRED)?;
                return Ok(error(StatusCode::SERVICE_UNAVAILABLE, "board_unavailable"));
            }
            redeemed["confirm"] = "code".into();
        } else {
            // A known phone needs no digits; the board's QR can go.
            close(app, conn, &board, &pairing, APPROVED);
        }
        Ok(answer(StatusCode::OK, &redeemed))
    })
    .await
}

/// What a repeated redeem gets: the pairing that this phone made with this
/// invite while the invite still ran.
fn again(
    conn: &Connection,
    invite: &str,
    key: &[u8],
    now: i64,
) -> rusqlite::Result<Option<serde_json::Value>> {
    let sql = "SELECT p.id, p.status, p.created_at, p.code_hash IS NOT NULL
               FROM invites i JOIN pairings p
               ON p.board_id = i.board_id AND p.created_at = i.used_at AND p.device_public_key = ?2
               WHERE i.id = ?1 AND i.expires_at >= ?3 ORDER BY p.rowid DESC LIMIT 1";
    let found: Option<(String, String, i64, bool)> = conn
        .query_row(sql, (invite_id(invite), key, now), |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .optional()?;
    Ok(found.map(|(pairing, status, created, coded)| {
        let status = status_at(&status, created, now);
        let mut redeemed = json!({ "pairingId": pairing, "status": status });
        if coded {
            redeemed["confirm"] = "code".into();
        }
        redeemed
    }))
}

fn set_status(conn: &Connection, pairing: &str, status: &str) -> rusqlite::Result<usize> {
    let sql = "UPDATE pairings SET status = ?1 WHERE id = ?2";
    conn.execute(sql, (status, pairing))
}

/// `GET /v1/pair/status/{id}`
pub async fn status(app: &Arc<App>, pairing: &str) -> Reply {
    if !is_id(pairing) {
        return Err(not_found());
    }
    let pairing = pairing.to_owned();
    app.db(move |app, conn| {
        let sql = "SELECT status, created_at FROM pairings WHERE id = ?1";
        let found: Option<(String, i64)> = conn
            .query_row(sql, [&pairing], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        Ok(found.map_or_else(not_found, |(status, created)| {
            let status = status_at(&status, created, unix_now());
            let shown = app.shown.has(&pairing);
            answer(StatusCode::OK, &json!({ "status": status, "shown": shown }))
        }))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Showing {
    pairing_id: String,
}

/// `POST /v1/board/pairing/shown`: the digits are on the board's screen.
pub async fn shown(app: &Arc<App>, asker: Asker, body: &Bytes) -> Reply {
    let showing: Showing = serde_json::from_slice(body).map_err(|_| bad_request())?;
    if !is_id(&showing.pairing_id) {
        return Err(bad_request());
    }
    app.db(move |app, conn| {
        let sql = "SELECT 1 FROM pairings WHERE id = ?1 AND board_id = ?2";
        let found: Option<i64> = conn
            .query_row(sql, (&showing.pairing_id, &asker.board), |r| r.get(0))
            .optional()?;
        if found.is_none() {
            return Ok(not_found());
        }
        app.shown.mark(&showing.pairing_id, unix_now());
        Ok(done(app, &asker))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Decision {
    pairing_id: String,
    accept: bool,
}

/// `POST /v1/board/pairing/decide`: the board's "Reddet" button. Only the
/// digits typed on the phone can accept one.
pub async fn decide(app: &Arc<App>, asker: Asker, body: &Bytes) -> Reply {
    let decision: Decision = serde_json::from_slice(body).map_err(|_| bad_request())?;
    if !is_id(&decision.pairing_id) {
        return Err(bad_request());
    }
    app.db(move |app, conn| {
        let pairing = &decision.pairing_id;
        let sql = "SELECT status, created_at FROM pairings WHERE id = ?1 AND board_id = ?2";
        let found: Option<(String, i64)> = conn
            .query_row(sql, (pairing, &asker.board), |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let Some((status, created)) = found else {
            return Ok(not_found());
        };
        match status_at(&status, created, unix_now()) {
            PENDING => {}
            EXPIRED => return Ok(error(StatusCode::CONFLICT, "expired")),
            _ => return Ok(error(StatusCode::CONFLICT, "already_decided")),
        }
        if decision.accept {
            let needs = json!({ "error": "code_required" });
            return Ok(signed(app, &asker, StatusCode::CONFLICT, &needs));
        }
        set_status(conn, pairing, REJECTED)?;
        let rejected = json!({ "status": REJECTED });
        Ok(signed(app, &asker, StatusCode::OK, &rejected))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Confirm {
    pairing_id: String,
    code: String,
}

struct Waiting {
    board: String,
    status: String,
    created: i64,
    key: Vec<u8>,
    name: String,
    hash: Option<[u8; 32]>,
}

impl Waiting {
    fn find(conn: &Connection, pairing: &str) -> rusqlite::Result<Option<Self>> {
        conn.query_row(
            "SELECT board_id, status, created_at, device_public_key, device_name, code_hash
             FROM pairings WHERE id = ?1",
            [pairing],
            |r| {
                Ok(Self {
                    board: r.get(0)?,
                    status: r.get(1)?,
                    created: r.get(2)?,
                    key: r.get(3)?,
                    name: r.get(4)?,
                    hash: r.get(5)?,
                })
            },
        )
        .optional()
    }
}

/// `POST /v1/pair/confirm`: the four digits from the board's notification.
pub async fn confirm(app: &Arc<App>, req: &mut Request<Incoming>) -> Reply {
    // A count of its own: one teacher redeems once and may need three tries.
    if !app.limits.confirm.allow(req.headers()) {
        return Err(http::rate_limited());
    }
    let given: Confirm = http::read_json(req, BODY).await?;
    let digits = given.code.len() == 4 && given.code.bytes().all(|b| b.is_ascii_digit());
    if !is_id(&given.pairing_id) || !digits {
        return Err(bad_request());
    }
    app.db(move |app, conn| {
        let pairing = &given.pairing_id;
        let now = unix_now();
        let tx = conn.transaction()?;
        let Some(w) = Waiting::find(&tx, pairing)? else {
            return Ok(not_found());
        };
        match status_at(&w.status, w.created, now) {
            PENDING => {}
            EXPIRED => return Ok(error(StatusCode::CONFLICT, "expired")),
            status => {
                let decided = json!({ "error": "already_decided", "status": status });
                return Ok(answer(StatusCode::CONFLICT, &decided));
            }
        }
        let Some(hash) = w.hash else {
            return Ok(error(StatusCode::CONFLICT, "no_code"));
        };
        if code_hash(pairing, &given.code) != hash {
            let sql = "UPDATE pairings SET code_tries = code_tries + 1 WHERE id = ?1
                       RETURNING code_tries";
            let tries: i64 = tx.query_row(sql, [pairing], |r| r.get(0))?;
            let left = (TRIES - tries).max(0);
            if left == 0 {
                set_status(&tx, pairing, REJECTED)?;
            }
            tx.commit()?;
            if left == 0 {
                close(app, conn, &w.board, pairing, REJECTED);
            }
            let wrong = json!({ "error": "wrong_code", "left": left });
            return Ok(answer(StatusCode::FORBIDDEN, &wrong));
        }
        // A phone that was forgotten comes back under its old id.
        tx.execute(
            "INSERT INTO devices (id, board_id, public_key, name, approved_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (board_id, public_key) DO UPDATE SET
             name = excluded.name, approved_at = excluded.approved_at, revoked_at = NULL",
            (token(), &w.board, &w.key, &w.name, now),
        )?;
        set_status(&tx, pairing, APPROVED)?;
        drop_spare_invites(&tx, &w.board)?;
        tx.commit()?;
        close(app, conn, &w.board, pairing, APPROVED);
        Ok(answer(StatusCode::OK, &json!({ "status": APPROVED })))
    })
    .await
}

/// A phone is in: the other QR codes that were on the screen open nothing,
/// so one photographed from the back of the class is of no use.
fn drop_spare_invites(conn: &Connection, board: &str) -> rusqlite::Result<()> {
    let sql = "DELETE FROM invites WHERE board_id = ?1 AND used_at IS NULL";
    conn.execute(sql, [board]).map(drop)
}

/// Takes the digits off the board's screen; it also does so by itself after
/// a while.
fn close(app: &App, conn: &mut Connection, board: &str, pairing: &str, outcome: &str) {
    let closed = json!({ "pairingId": pairing, "outcome": outcome });
    let _ = queue::tell(app, conn, board, "system.approval", &closed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_removes_only_pairings_and_invites_older_than_seven_days() {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::store::open(&dir.path().join("test.db")).unwrap();
        conn.execute("INSERT INTO boards (id, public_key, name, enrolled_at) VALUES ('b', x'01', 'board', 0)", []).unwrap();
        let now = 2_000_000_i64;
        let cutoff = now - 7 * 86400;
        for (id, at) in [("old", cutoff - 1), ("edge", cutoff), ("new", cutoff + 1)] {
            conn.execute("INSERT INTO pairings (id, board_id, device_public_key, device_name, status, created_at) VALUES (?1, 'b', x'02', 'phone', 'approved', ?2)", (id, at)).unwrap();
            for used in [false, true] {
                let invite = format!("{id}-{used}");
                conn.execute("INSERT INTO invites (id, board_id, expires_at, used_at) VALUES (?1, 'b', ?2, ?3)", (&invite, at, used.then_some(at))).unwrap();
            }
        }
        prune(&conn, now).unwrap();
        let pairs: i64 = conn
            .query_row("SELECT count(*) FROM pairings", [], |r| r.get(0))
            .unwrap();
        let invites: i64 = conn
            .query_row("SELECT count(*) FROM invites", [], |r| r.get(0))
            .unwrap();
        assert_eq!((pairs, invites), (2, 4));
        assert_eq!(
            conn.query_row("SELECT count(*) FROM pairings WHERE id = 'old'", [], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap(),
            0
        );
    }

    #[test]
    fn a_name_says_something() {
        for name in ["Ayşe'nin telefonu", "📱", "a", &"ş".repeat(40)] {
            assert!(valid_name(name), "{name}");
        }
        let long = "ş".repeat(41);
        for name in [
            "",
            "   ",
            "\u{200b}\u{200d}",
            "a\nb",
            "a\u{fffd}",
            "\u{e000}",
            &long,
        ] {
            assert!(!valid_name(name), "{name:?}");
        }
    }

    #[test]
    fn codes_are_four_digits_and_bound_to_their_pairing() {
        for _ in 0..100 {
            let code = new_code();
            assert!(code.len() == 4 && code.bytes().all(|b| b.is_ascii_digit()));
        }
        assert_ne!(code_hash("a", "1234"), code_hash("b", "1234"));
        assert_ne!(code_hash("a", "1234"), code_hash("a", "1235"));
    }

    #[test]
    fn a_pairing_waits_five_minutes() {
        assert_eq!(status_at(PENDING, 0, 300), PENDING);
        assert_eq!(status_at(PENDING, 0, 301), EXPIRED);
        assert_eq!(status_at(APPROVED, 0, 301), APPROVED);
    }
}
