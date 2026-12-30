//! A video the phone makes smaller while it sends it (ADR 0058). Its size is
//! a guess until its end; the server tells with every part of it how far in
//! the film that reaches, and at the end what the whole file is.

use std::sync::Arc;
use std::time::Duration;

use tokio::io::AsyncWriteExt as _;
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;
use tp_protocol::v2::{FILM_EXTENSION, FailReason, Film, Filmed, Incoming, MAX_FILM_BYTES};

use super::{Input, download, prepare};
use crate::daemon::sample;
use crate::transport::{LongPoll, TransportError, retry_delay};
use crate::vault::{Vault, set_mode};

/// Without anything new for so long the film is given up; the server does the
/// same with one the phone left.
const PATIENCE: Duration = Duration::from_mins(5);
/// What the film is follows its last bytes within moments.
const VERDICT: Duration = Duration::from_mins(1);
/// The time in the film that the end of an answer reaches.
const MS: &str = "x-tp-ms";
/// Only in the answer to a board that has the whole film.
const SIZE: &str = "x-tp-size";

/// What the board knows of a film before its end. A player that is told too
/// small a size stops there, so the guess is doubled.
pub(super) fn guess(film: &Film) -> Incoming {
    Incoming {
        material_id: film.material_id.clone(),
        ext: FILM_EXTENSION.into(),
        size: film.size.saturating_mul(2).min(MAX_FILM_BYTES),
        sha256: String::new(),
        open: film.open,
    }
}

pub(super) fn whole(film: &Filmed) -> Incoming {
    Incoming {
        material_id: film.material_id.clone(),
        ext: FILM_EXTENSION.into(),
        size: film.size,
        sha256: film.sha256.clone(),
        open: film.open,
    }
}

/// Whether the film can start: the rest has to come before it is shown.
pub(super) struct Pace {
    /// `None`: its beginning was announced before this service started.
    duration_ms: Option<u64>,
    /// When the first part was here, and how much of the film it was.
    first: Option<(Instant, u64)>,
}

impl Pace {
    /// The rate is not known earlier.
    const MEASURED: Duration = Duration::from_secs(1);
    /// So much of the film is there before it starts.
    const AHEAD_MS: u64 = 4_000;

    pub(super) fn new(duration_ms: Option<u64>) -> Self {
        Self {
            duration_ms,
            first: None,
        }
    }

    pub(super) fn can_play(&mut self, have_ms: u64, now: Instant) -> bool {
        let (since, from) = *self.first.get_or_insert((now, have_ms));
        let Some(duration) = self.duration_ms.map(u128::from) else {
            return false;
        };
        let took = now.duration_since(since);
        if took < Self::MEASURED || have_ms < Self::AHEAD_MS {
            return false;
        }
        // While it plays, a fifth less may come than so far.
        let new = u128::from(have_ms.saturating_sub(from));
        u128::from(have_ms) + new * duration * 4 / (took.as_millis() * 5) >= duration
    }
}

/// Fetches the film while the phone makes it, checks it and puts it into the
/// vault. Nothing of it is on the server a second time.
pub(super) async fn follow(
    carrier: &LongPoll,
    vault: &Arc<Vault>,
    id: &str,
    pace: Pace,
    mut end: watch::Receiver<Option<Incoming>>,
    inputs: &mpsc::Sender<Input>,
) -> Result<std::path::PathBuf, FailReason> {
    if let Some(path) = vault.find(id) {
        return Ok(path);
    }
    let fetched = fetch(carrier, vault, id, pace, inputs).await;
    if fetched.is_none() {
        // Its player sees the end where the film broke off.
        let _ = tokio::fs::remove_file(vault.part(id)).await;
        return Err(FailReason::Download);
    }
    let whole = tokio::time::timeout(VERDICT, end.wait_for(Option::is_some)).await;
    let whole = whole.ok().and_then(|told| told.ok()?.clone());
    let Some(whole) = whole else {
        tracing::warn!(material_id = id, "nobody told what the film is");
        let _ = tokio::fs::remove_file(vault.part(id)).await;
        return Err(FailReason::Download);
    };
    download(carrier, vault, &whole).await
}

/// `None` when the film does not come to its end.
async fn fetch(
    carrier: &LongPoll,
    vault: &Arc<Vault>,
    id: &str,
    mut pace: Pace,
    inputs: &mpsc::Sender<Input>,
) -> Option<()> {
    prepare(vault).await.ok()?;
    let part = vault.part(id);
    let mut options = tokio::fs::OpenOptions::new();
    let mut to = options.create(true).append(true).open(&part).await.ok()?;
    // The agent reads it before it is whole.
    set_mode(&part, 0o644).ok()?;
    let mut have = to.metadata().await.ok()?.len();
    let (mut failed, mut told, mut news) = (0, false, Instant::now());
    while news.elapsed() < PATIENCE {
        let broken = match carrier.stream(id, have).await {
            Ok(response) if response.headers().contains_key(SIZE) => return Some(()),
            Ok(mut response) => {
                let ms = response.headers().get(MS);
                let ms = ms.and_then(|v| v.to_str().ok()?.parse().ok());
                loop {
                    let chunk = match response.chunk().await {
                        Ok(Some(chunk)) => chunk,
                        Ok(None) => {
                            if let Some(ms) = ms
                                && pace.can_play(ms, Instant::now())
                                && !told
                            {
                                told = true;
                                let material_id = id.to_owned();
                                let _ = inputs.send(Input::Playable { material_id }).await;
                            }
                            break None;
                        }
                        // It is asked for again from where it broke off.
                        Err(e) => {
                            let err = TransportError::Network(crate::net::describe(&e));
                            break Some(carrier.download_failed(err).await);
                        }
                    };
                    have += chunk.len() as u64;
                    if have > MAX_FILM_BYTES {
                        return None;
                    }
                    to.write_all(&chunk).await.ok()?;
                    to.flush().await.ok()?;
                    (failed, news) = (0, Instant::now());
                }
            }
            Err(TransportError::Status(status @ 400..=499)) => {
                tracing::warn!(material_id = id, status, "the film is gone");
                return None;
            }
            Err(e) => Some(e),
        };
        if let Some(e) = broken {
            tracing::warn!(err = %e, failed, "film interrupted");
            tokio::time::sleep(retry_delay(failed, sample())).await;
            failed += 1;
        }
    }
    None
}
