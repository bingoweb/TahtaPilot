//! Computers beside the owner's own (ADR 0059). Each makes a key, says hello
//! with it and waits; the owner lets it in by the code it shows. From then on
//! it signs its requests as a board does.

use std::sync::Arc;

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use hyper::{
    Method, Request, StatusCode,
    body::{Bytes, Incoming},
};
use rusqlite::{Connection, OptionalExtension as _};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json, value::RawValue};

use crate::{
    App,
    auth::{self, signed},
    http::{self, Reply, bad_request, error, not_found},
    short, unix_now,
};

const HELLO: usize = 1 << 10;
const LIST: usize = 64 << 10;
const LONGEST_NAME: usize = 40;

/// Strangers can say hello too: only so many wait at once, and not for long.
const WAITING: i64 = 5000;
const WAITS: i64 = 24 * 3600;

/// A key's SHA-256, as a board's id is.
fn is_id(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn prune(conn: &Connection, now: i64) -> rusqlite::Result<()> {
    let sql = "DELETE FROM computers WHERE approved_at IS NULL AND asked_at < ?1";
    conn.execute(sql, [now - WAITS]).map(drop)
}

/// `POST /v1/computer/hello`: asks to be let in, or whether it has been.
pub async fn hello(app: &Arc<App>, req: &mut Request<Incoming>) -> Reply {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Hello {
        public_key: String,
        name: String,
    }
    if !app.auth.lab_enabled() {
        return Err(not_found());
    }
    if !app.limits.hello.allow(req.headers()) {
        return Err(http::rate_limited());
    }
    let body = http::read(req, HELLO).await?;
    let hello: Hello = serde_json::from_slice(&body).map_err(|_| bad_request())?;
    let name = hello.name.trim().to_owned();
    if !(1..=LONGEST_NAME).contains(&name.chars().count()) || name.chars().any(char::is_control) {
        return Err(bad_request());
    }
    let key = tp_signing::decode_public_key(&hello.public_key).map_err(|_| bad_request())?;
    let asker = auth::newcomer(app, req, &key, &body)?;
    app.db(move |app, conn| {
        let tx = conn.transaction()?;
        let now = unix_now();
        prune(&tx, now)?;
        let sql = "SELECT approved_at IS NOT NULL, boards FROM computers WHERE id = ?1";
        let known: Option<(bool, Option<String>)> = tx
            .query_row(sql, [&asker.board], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let answer = match known {
            Some((true, boards)) => {
                let boards: Value =
                    serde_json::from_str(&boards.unwrap_or_default()).unwrap_or(json!([]));
                json!({ "status": "ready", "boards": boards })
            }
            Some((false, _)) => json!({ "status": "waiting" }),
            None => {
                let sql = "SELECT COUNT(*) FROM computers WHERE approved_at IS NULL";
                let waiting: i64 = tx.query_row(sql, [], |r| r.get(0))?;
                if waiting >= WAITING {
                    let full = json!({ "error": "computers_full" });
                    return Ok(signed(app, &asker, StatusCode::SERVICE_UNAVAILABLE, &full));
                }
                tx.execute(
                    "INSERT INTO computers (id, public_key, name, asked_at) VALUES (?1, ?2, ?3, ?4)",
                    (&asker.board, key.as_bytes(), &name, now),
                )?;
                eprintln!("computer {} asks to be let in", short(&asker.board));
                json!({ "status": "waiting" })
            }
        };
        tx.commit()?;
        Ok(signed(app, &asker, StatusCode::OK, &answer))
    })
    .await
}

/// `/v1/lab/computers…`: only for the lab token, never for such a computer.
pub async fn owner(app: &Arc<App>, req: &mut Request<Incoming>, rest: &[&str]) -> Reply {
    let method = req.method().clone();
    match (&method, rest) {
        (&Method::GET, []) => list(app).await,
        (&Method::PUT, [id]) if is_id(id) => let_in(app, req, id).await,
        (&Method::DELETE, [id]) if is_id(id) => {
            let id = (*id).to_owned();
            app.db(move |app, conn| {
                let gone = conn.execute("DELETE FROM computers WHERE id = ?1", [&id])?;
                eprintln!("computer {} removed", short(&id));
                app.hub.end(id);
                Ok(done(gone))
            })
            .await
        }
        _ => Err(not_found()),
    }
}

fn done(changed: usize) -> hyper::Response<http::Body> {
    if changed == 0 {
        not_found()
    } else {
        http::bytes(StatusCode::NO_CONTENT, Bytes::new())
    }
}

async fn list(app: &Arc<App>) -> Reply {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Computer {
        id: String,
        public_key: String,
        name: String,
        asked_at: i64,
        approved_at: Option<i64>,
        last_seen_at: Option<i64>,
    }
    app.db(|_, conn| {
        let mut rows = conn.prepare(
            "SELECT id, public_key, name, asked_at, approved_at, last_seen_at
             FROM computers ORDER BY asked_at DESC",
        )?;
        let computers: Vec<Computer> = rows
            .query_map([], |r| {
                Ok(Computer {
                    id: r.get(0)?,
                    public_key: URL_SAFE_NO_PAD.encode(r.get::<_, [u8; 32]>(1)?),
                    name: r.get(2)?,
                    asked_at: r.get(3)?,
                    approved_at: r.get(4)?,
                    last_seen_at: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(http::json(StatusCode::OK, &computers))
    })
    .await
}

/// Lets a computer in, with the boards the owner's own computer knows.
async fn let_in(app: &Arc<App>, req: &mut Request<Incoming>, id: &str) -> Reply {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Boards {
        boards: Vec<Box<RawValue>>,
    }
    let Boards { boards } = http::read_json(req, LIST).await?;
    let boards = serde_json::to_string(&boards)
        .map_err(|_| error(StatusCode::BAD_REQUEST, "bad_request"))?;
    let id = id.to_owned();
    app.db(move |_, conn| {
        let sql = "UPDATE computers SET approved_at = COALESCE(approved_at, ?1), boards = ?2
                   WHERE id = ?3";
        let changed = conn.execute(sql, (unix_now(), boards, &id))?;
        eprintln!("computer {} let in: {}", short(&id), changed == 1);
        Ok(done(changed))
    })
    .await
}
