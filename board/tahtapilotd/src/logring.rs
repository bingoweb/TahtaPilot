//! The last 1000 log lines in memory for the lab's `logs` command (Go:
//! `LogRing` and its slog handler): every `tracing` event also lands here as
//! one line, `message key=value …`, cut to 500 characters.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;

pub const CAPACITY: usize = 1000;
pub const MAX_CHARS: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub t: i64,
    pub src: &'static str,
    pub level: String,
    pub msg: String,
}

#[derive(Default)]
pub struct Ring {
    entries: Mutex<VecDeque<Entry>>,
}

impl Ring {
    pub fn add(&self, mut entry: Entry) {
        if let Some((cut, _)) = entry.msg.char_indices().nth(MAX_CHARS) {
            entry.msg.truncate(cut);
        }
        let mut entries = self.entries.lock().expect("log ring lock");
        if entries.len() == CAPACITY {
            entries.pop_front();
        }
        entries.push_back(entry);
    }

    /// The newest `lines` entries, oldest first.
    #[must_use]
    pub fn latest(&self, lines: usize) -> Vec<Entry> {
        let entries = self.entries.lock().expect("log ring lock");
        let skip = entries.len().saturating_sub(lines);
        entries.iter().skip(skip).cloned().collect()
    }
}

/// Copies every event into the ring.
pub struct RingLayer(pub Arc<Ring>);

#[derive(Default)]
struct Line {
    message: String,
    fields: String,
}

impl Visit for Line {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message.push_str(value);
        } else {
            let _ = write!(self.fields, " {}={value}", field.name());
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            let _ = write!(self.message, "{value:?}");
        } else {
            let _ = write!(self.fields, " {}={value:?}", field.name());
        }
    }
}

impl<S: Subscriber> Layer<S> for RingLayer {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let mut line = Line::default();
        event.record(&mut line);
        let t = crate::transport::unix_ms(std::time::SystemTime::now());
        self.0.add(Entry {
            t,
            src: "daemon",
            level: event.metadata().level().as_str().to_ascii_lowercase(),
            msg: line.message + &line.fields,
        });
    }
}

#[cfg(test)]
mod tests {
    use tracing_subscriber::layer::SubscriberExt as _;

    use super::*;

    #[test]
    fn keeps_the_newest_lines_with_their_fields() {
        let ring = Arc::new(Ring::default());
        let subscriber = tracing_subscriber::registry().with(RingLayer(ring.clone()));
        tracing::subscriber::with_default(subscriber, || {
            tracing::warn!(attempt = 2, err = "dns", "poll failed");
            for i in 0..CAPACITY {
                tracing::info!(i, "line");
            }
        });
        let all = ring.latest(usize::MAX);
        assert_eq!(all.len(), CAPACITY, "the oldest line left");
        assert_eq!(all.last().unwrap().msg, format!("line i={}", CAPACITY - 1));
        assert_eq!(ring.latest(2).len(), 2);
        ring.add(Entry {
            t: 1,
            src: "daemon",
            level: "warn".into(),
            msg: "ş".repeat(MAX_CHARS + 9),
        });
        assert_eq!(
            ring.latest(1)[0].msg.chars().count(),
            MAX_CHARS,
            "cut by characters"
        );
    }

    #[test]
    fn formats_like_the_go_ring() {
        let ring = Arc::new(Ring::default());
        let subscriber = tracing_subscriber::registry().with(RingLayer(ring.clone()));
        tracing::subscriber::with_default(subscriber, || {
            tracing::warn!(attempt = 2, err = "dns", "poll failed");
        });
        let e = &ring.latest(1)[0];
        assert_eq!(
            (e.level.as_str(), e.msg.as_str()),
            ("warn", "poll failed attempt=2 err=dns")
        );
    }
}
