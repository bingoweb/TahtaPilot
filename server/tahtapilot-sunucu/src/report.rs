//! Windows boards' startup failure reports (ADR 0043): an unauthenticated,
//! report-only channel (`POST /v1/board-report`) that never creates or
//! changes a board, plus the lab's read (`GET /v1/lab/board-reports`).
//! Reports are held in memory for a day and are lost on restart.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use hyper::{Request, StatusCode, body::Bytes, body::Incoming};
use serde::Serialize;
use serde_json::Value;
use tp_protocol::{BoardReport, MAX_BOARD_REPORT_BYTES, decode_board_report};

use crate::{
    App,
    http::{self, Reply, bad_request},
    unix_ms,
};

/// Reports kept at once; the oldest leaves first.
const MAX_REPORTS: usize = 256;
/// How long a report is kept.
const KEEP_MS: i64 = 24 * 60 * 60 * 1000;
/// A report that does not arrive in this time is dropped.
const READ_DEADLINE: Duration = Duration::from_secs(5);

struct Stored {
    received_at: i64,
    report: Value,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Seen {
    received_at: i64,
    trusted: bool,
    report: Value,
}

#[derive(Default)]
pub struct Reports {
    entries: Mutex<VecDeque<Stored>>,
}

impl Reports {
    /// Keeps one report; anything older than a day is dropped first.
    pub fn add(&self, report: &BoardReport, received_at: i64) {
        let Ok(mut entries) = self.entries.lock() else {
            return;
        };
        Self::prune(&mut entries, received_at);
        while entries.len() >= MAX_REPORTS {
            entries.pop_front();
        }
        entries.push_back(Stored {
            received_at,
            report: serde_json::to_value(report).unwrap_or_default(),
        });
    }

    /// The reports that are still kept, newest first.
    #[must_use]
    pub fn list(&self, now: i64) -> Vec<Value> {
        let Ok(mut entries) = self.entries.lock() else {
            return Vec::new();
        };
        Self::prune(&mut entries, now);
        entries
            .iter()
            .rev()
            .map(|entry| {
                serde_json::to_value(Seen {
                    received_at: entry.received_at,
                    trusted: false,
                    report: entry.report.clone(),
                })
                .unwrap_or_default()
            })
            .collect()
    }

    fn prune(entries: &mut VecDeque<Stored>, now: i64) {
        entries.retain(|entry| now.saturating_sub(entry.received_at) < KEEP_MS);
    }
}

/// `POST /v1/board-report`: accepts one fixed-shape report and nothing else.
pub async fn accept(app: &Arc<App>, req: &mut Request<Incoming>) -> Reply {
    if !app.limits.report.allow(req.headers()) {
        return Err(http::rate_limited());
    }
    let Ok(_slot) = Arc::clone(&app.report_slots).try_acquire_owned() else {
        return Err(http::rate_limited());
    };
    let body =
        match tokio::time::timeout(READ_DEADLINE, http::read(req, MAX_BOARD_REPORT_BYTES)).await {
            Ok(read) => read?,
            Err(_) => return Err(bad_request()),
        };
    let report = decode_board_report(&body).map_err(|_| bad_request())?;
    app.reports.add(&report, unix_ms());
    Ok(http::bytes(StatusCode::NO_CONTENT, Bytes::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(code: &str) -> BoardReport {
        BoardReport {
            platform: "windows".into(),
            version: "dev".into(),
            stage: "settings".into(),
            code: code.into(),
            settings_file: true,
            identity_file: false,
            receipt_file: false,
            packaged_defaults: false,
        }
    }

    #[test]
    fn reports_are_capped_and_expire_after_a_day() {
        let reports = Reports::default();
        let base = 1_000_i64;
        for n in 0..MAX_REPORTS + 5 {
            reports.add(
                &report("invalid-settings"),
                base + i64::try_from(n).unwrap(),
            );
        }
        let kept = reports.list(10_000);
        assert_eq!(kept.len(), MAX_REPORTS);
        let newest = base + i64::try_from(MAX_REPORTS + 4).unwrap();
        assert_eq!(kept[0]["receivedAt"], newest);
        assert_eq!(kept[0]["trusted"], false);
        assert_eq!(reports.list(newest + KEEP_MS).len(), 0);
    }
}
