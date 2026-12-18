//! What the classroom is like (D116): how fast a board answers, how long it
//! or a phone was away, how its self-tests ended. Kept for seven days; the
//! lab shows a summary (`GET /v1/lab/boards/{board}/field`).

use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use hyper::{Request, StatusCode, body::Incoming};
use rusqlite::Connection;
use serde::Serialize;

use crate::{
    App,
    http::{self, Reply, error, params},
    lab, short, unix_ms,
};

/// Events that wait to be written; more at once is a defect.
const WAITING: usize = 4096;
const KEPT: Duration = Duration::from_hours(7 * 24);

struct Event {
    board: String,
    at: i64,
    kind: &'static str,
    value: i64,
    detail: String,
}

#[derive(Default)]
pub struct Field {
    waiting: Mutex<Vec<Event>>,
    /// When each board last asked for something.
    seen: Mutex<HashMap<String, Instant>>,
}

/// Remembers an event; `write` puts it into the database.
pub fn record(app: &App, board: &str, kind: &'static str, value: i64, detail: &str) {
    let mut waiting = app.field.waiting.lock().expect("no holder panics");
    if waiting.len() < WAITING {
        waiting.push(Event {
            board: board.to_owned(),
            at: unix_ms(),
            kind,
            value,
            detail: detail.to_owned(),
        });
    }
}

/// Notes that a board is there, and how long it was away.
pub fn board_seen(app: &App, board: &str) {
    let now = Instant::now();
    let before = {
        let mut seen = app.field.seen.lock().expect("no holder panics");
        seen.insert(board.to_owned(), now)
    };
    let gap = before.map_or(Duration::ZERO, |before| now.duration_since(before));
    if gap > app.config.poll_hold + Duration::from_secs(15) {
        let s = i64::try_from(gap.as_secs()).unwrap_or(i64::MAX);
        eprintln!("field board gap board={} s={s}", short(board));
        record(app, board, "board_gap", s, "");
    }
}

/// Writes what waits.
pub fn write(app: &App, conn: &mut Connection) -> rusqlite::Result<()> {
    let events = std::mem::take(&mut *app.field.waiting.lock().expect("no holder panics"));
    if events.is_empty() {
        return Ok(());
    }
    let tx = conn.transaction()?;
    {
        let mut insert = tx.prepare_cached(
            "INSERT INTO field_events (board_id, at, kind, value, detail)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for e in &events {
            insert.execute((&e.board, e.at, e.kind, e.value, &e.detail))?;
        }
    }
    tx.commit()
}

/// Forgets what is older than seven days.
pub fn prune(conn: &Connection) -> rusqlite::Result<usize> {
    let kept = i64::try_from(KEPT.as_millis()).unwrap_or(i64::MAX);
    let sql = "DELETE FROM field_events WHERE at < ?1";
    conn.execute(sql, [unix_ms() - kept])
}

#[derive(Debug, Default, PartialEq, Serialize)]
struct Spread {
    count: usize,
    p50: i64,
    p95: i64,
    max: i64,
}

fn spread(mut values: Vec<i64>) -> Spread {
    values.sort_unstable();
    let count = values.len();
    let at = |percent: usize| {
        let n = (count * percent).div_ceil(100);
        values.get(n.saturating_sub(1)).copied().unwrap_or_default()
    };
    Spread {
        count,
        p50: at(50),
        p95: at(95),
        max: at(100),
    }
}

#[derive(Serialize)]
struct Tail {
    count: usize,
    p95: i64,
}

#[derive(Serialize)]
struct Acks {
    #[serde(flatten)]
    all: Spread,
    #[serde(rename = "byType")]
    by_type: BTreeMap<String, Tail>,
}

#[derive(Serialize)]
struct Gap {
    at: i64,
    s: i64,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct BoardGaps {
    count: usize,
    longest_s: i64,
    last: Vec<Gap>,
}

#[derive(Serialize)]
struct PhoneGaps {
    count: usize,
    p95: i64,
    max: i64,
}

#[derive(Serialize)]
struct Selftest {
    at: i64,
    ok: bool,
    failed: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    board: String,
    from: i64,
    to: i64,
    acks: Acks,
    board_gaps: BoardGaps,
    phone_ready: Spread,
    phone_gaps: PhoneGaps,
    selftests: Vec<Selftest>,
}

fn summary(conn: &Connection, board: &str, from: i64, to: i64) -> rusqlite::Result<Summary> {
    let mut rows = conn.prepare_cached(
        "SELECT at, kind, value, detail FROM field_events
         WHERE board_id = ?1 AND at >= ?2 AND at <= ?3 ORDER BY at DESC, rowid DESC",
    )?;
    let mut rows = rows.query((board, from, to))?;
    let (mut acks, mut ready, mut phone_gaps) = (Vec::new(), Vec::new(), Vec::new());
    let mut by_type: BTreeMap<String, Vec<i64>> = BTreeMap::new();
    let (mut board_gaps, mut selftests) = (BoardGaps::default(), Vec::new());
    while let Some(row) = rows.next()? {
        let (at, value): (i64, i64) = (row.get(0)?, row.get(2)?);
        let (kind, detail): (String, String) = (row.get(1)?, row.get(3)?);
        match kind.as_str() {
            "ack" => {
                acks.push(value);
                by_type.entry(detail).or_default().push(value);
            }
            "board_gap" => {
                board_gaps.count += 1;
                board_gaps.longest_s = board_gaps.longest_s.max(value);
                if board_gaps.last.len() < 50 {
                    board_gaps.last.push(Gap { at, s: value });
                }
            }
            "phone_ready" => ready.push(value),
            "phone_gap" => phone_gaps.push(value),
            "selftest" if selftests.len() < 20 => {
                let failed = detail.split(',').filter(|name| !name.is_empty());
                selftests.push(Selftest {
                    at,
                    ok: value == 1,
                    failed: failed.map(str::to_owned).collect(),
                });
            }
            _ => {}
        }
    }
    let by_type = by_type.into_iter().map(|(kind, values)| {
        let Spread { count, p95, .. } = spread(values);
        (kind, Tail { count, p95 })
    });
    let by_type = by_type.collect();
    let gaps = spread(phone_gaps);
    Ok(Summary {
        board: board.to_owned(),
        from,
        to,
        acks: Acks {
            all: spread(acks),
            by_type,
        },
        board_gaps,
        phone_ready: spread(ready),
        phone_gaps: PhoneGaps {
            count: gaps.count,
            p95: gaps.p95,
            max: gaps.max,
        },
        selftests,
    })
}

/// `GET /v1/lab/boards/{board}/field?hours=N`
pub async fn show(app: &Arc<App>, req: &Request<Incoming>, board: &str) -> Reply {
    let bad = || error(StatusCode::BAD_REQUEST, "bad_hours");
    let hours: i64 = match params(req.uri(), "hours").as_slice() {
        [] => 24,
        [hours] => hours.parse().map_err(|_| bad())?,
        _ => return Err(bad()),
    };
    if !(1..=168).contains(&hours) {
        return Err(bad());
    }
    let board = board.to_owned();
    app.db(move |app, conn| {
        if !lab::is_board(conn, &board)? {
            return Ok(http::not_found());
        }
        write(app, conn)?;
        let now = unix_ms();
        let summary = summary(conn, &board, now - hours * 3_600_000, now)?;
        Ok(http::json(StatusCode::OK, &summary))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_of_the_values_and_nearly_all() {
        assert_eq!(spread(Vec::new()), Spread::default());
        let got = spread((1..=20).rev().collect());
        let want = Spread {
            count: 20,
            p50: 10,
            p95: 19,
            max: 20,
        };
        assert_eq!(got, want);
        let one = spread(vec![7]);
        assert_eq!((one.p50, one.p95, one.max), (7, 7, 7));
    }
}
