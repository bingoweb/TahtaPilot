//! What waits for a board: envelopes in the database, and the bell that
//! wakes the board's open question.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use rusqlite::{Connection, OptionalExtension as _};
use serde_json::{Value, json};
use tokio::sync::Notify;
use tp_protocol::{Kind, decode};

use crate::{App, token, unix_now};

/// Undelivered envelopes of one board.
const MAX_QUEUED: i64 = 1024;

/// A bell for each board; the database is never held while a board waits.
#[derive(Default)]
pub struct Bells(Mutex<HashMap<String, Arc<Notify>>>);

impl Bells {
    pub fn of(&self, board: &str) -> Arc<Notify> {
        let mut bells = self.0.lock().expect("no holder panics");
        Arc::clone(bells.entry(board.to_owned()).or_default())
    }

    pub fn ring(&self, board: &str) {
        self.of(board).notify_waiters();
    }

    pub fn ring_all(&self) {
        for bell in self.0.lock().expect("no holder panics").values() {
            bell.notify_waiters();
        }
    }
}

#[derive(Debug)]
pub enum NotQueued {
    BadEnvelope,
    Full,
    UnknownBoard,
    Database(rusqlite::Error),
}

impl From<rusqlite::Error> for NotQueued {
    fn from(e: rusqlite::Error) -> Self {
        Self::Database(e)
    }
}

impl std::fmt::Display for NotQueued {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadEnvelope => f.write_str("not an envelope for a board"),
            Self::Full => f.write_str("the board's queue is full"),
            Self::UnknownBoard => f.write_str("unknown board"),
            Self::Database(e) => write!(f, "database: {e}"),
        }
    }
}

/// Puts an intent or a sync at the end of the board's queue.
pub fn enqueue(
    app: &App,
    conn: &mut Connection,
    board: &str,
    envelope: &str,
) -> Result<(), NotQueued> {
    enqueue_waited(app, conn, board, envelope, 0)
}

/// [`enqueue`] for what a phone has already waited for this many seconds.
pub fn enqueue_waited(
    app: &App,
    conn: &mut Connection,
    board: &str,
    envelope: &str,
    waited: u32,
) -> Result<(), NotQueued> {
    let kind = decode(envelope.as_bytes()).ok().and_then(|e| e.kind);
    if !matches!(kind, Some(Kind::Intent | Kind::Sync)) {
        return Err(NotQueued::BadEnvelope);
    }
    let tx = conn.transaction()?;
    let sql = "SELECT COUNT(*) FROM queue WHERE board_id = ?1";
    let waiting: i64 = tx.query_row(sql, [board], |r| r.get(0))?;
    if waiting >= MAX_QUEUED {
        return Err(NotQueued::Full);
    }
    let sql = "UPDATE boards SET queue_seq = queue_seq + 1 WHERE id = ?1 RETURNING queue_seq";
    let seq: i64 = tx
        .query_row(sql, [board], |r| r.get(0))
        .optional()?
        .ok_or(NotQueued::UnknownBoard)?;
    tx.execute(
        "INSERT INTO queue (board_id, seq, envelope, created_at) VALUES (?1, ?2, ?3, ?4)",
        (
            board,
            seq,
            envelope.as_bytes(),
            unix_now() - i64::from(waited),
        ),
    )?;
    tx.commit()?;
    app.bells.ring(board);
    Ok(())
}

/// The server's own word to a board (`system.…`).
pub fn tell(
    app: &App,
    conn: &mut Connection,
    board: &str,
    kind: &str,
    args: &Value,
) -> Result<(), NotQueued> {
    let envelope = json!({
        "v": 1, "kind": "intent", "id": token(), "baseRev": 0, "type": kind, "args": args,
    });
    let told = enqueue(app, conn, board, &envelope.to_string());
    if let Err(e) = &told {
        eprintln!("{kind} to {}: {e}", crate::short(board));
    }
    told
}

/// Asks the board for its whole state.
pub fn ask_state(app: &App, conn: &mut Connection, board: &str) {
    if let Err(e) = enqueue(app, conn, board, r#"{"v":1,"kind":"sync"}"#) {
        eprintln!("sync to {}: {e}", crate::short(board));
    }
}
