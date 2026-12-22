//! What Windows says only through PowerShell takes seconds to ask, and the
//! pages ask again every few seconds. An answer is kept for a short while,
//! several askers at once share one question, and one a little older is told
//! at once while it is asked again behind.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::Answer;

/// An answer older than this is not told any more: it is waited for.
const STALE: Duration = Duration::from_mins(5);

#[derive(Default)]
struct Kept {
    answer: Option<(Instant, Value)>,
    /// Grows when what is kept stops being true, so that a question asked
    /// before then is not kept either.
    changes: u64,
}

#[derive(Default)]
struct Slot {
    kept: Mutex<Kept>,
    /// Held while it is asked.
    asking: Arc<tokio::sync::Mutex<()>>,
}

impl Slot {
    fn kept(&self) -> std::sync::MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn younger(&self, than: Duration) -> Option<Value> {
        let kept = self.kept();
        let (at, value) = kept.answer.as_ref()?;
        (at.elapsed() < than).then(|| value.clone())
    }

    async fn ask(&self, make: impl Future<Output = Answer>) -> Answer {
        let before = self.kept().changes;
        let value = make.await?;
        let mut kept = self.kept();
        if kept.changes == before {
            kept.answer = Some((Instant::now(), value.clone()));
        }
        Ok(value)
    }
}

static SLOTS: LazyLock<Mutex<HashMap<&'static str, Arc<Slot>>>> = LazyLock::new(Mutex::default);

fn slot(key: &'static str) -> Arc<Slot> {
    let mut all = SLOTS.lock().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(all.entry(key).or_default())
}

/// The kept answer for `key` while it is younger than `ttl`; one older than
/// that but not [`STALE`] is told too, and `make` asks again behind. Without
/// one `make` is waited for, once however many ask at the same time. A
/// failure is not kept.
pub async fn get<F>(key: &'static str, ttl: Duration, make: F) -> Answer
where
    F: Future<Output = Answer> + Send + 'static,
{
    let slot = slot(key);
    if let Some(value) = slot.younger(ttl) {
        return Ok(value);
    }
    if let Some(value) = slot.younger(STALE) {
        if let Ok(asking) = Arc::clone(&slot.asking).try_lock_owned() {
            tokio::spawn(async move {
                let _asking = asking;
                if let Err(e) = slot.ask(make).await {
                    tracing::debug!(key, code = e.code, "not asked again");
                }
            });
        }
        return Ok(value);
    }
    let _asking = slot.asking.lock().await;
    // Another may have asked while this one waited.
    if let Some(value) = slot.younger(ttl) {
        return Ok(value);
    }
    slot.ask(make).await
}

/// Something changed that the kept answer of `key` tells about.
pub fn forget(key: &'static str) {
    let slot = slot(key);
    let mut kept = slot.kept();
    kept.answer = None;
    kept.changes += 1;
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use serde_json::json;

    use super::*;
    use crate::winmgmt::Failure;

    fn ask(asked: &Arc<AtomicU32>) -> impl Future<Output = Answer> + use<> {
        let asked = Arc::clone(asked);
        async move {
            let n = asked.fetch_add(1, Ordering::SeqCst) + 1;
            tokio::time::sleep(Duration::from_millis(50)).await;
            Ok(json!(n))
        }
    }

    #[tokio::test]
    async fn an_answer_is_kept_shared_and_forgotten() {
        let asked = Arc::new(AtomicU32::new(0));
        let ttl = Duration::from_secs(30);
        // Three at once make one question.
        let (a, b, c) = tokio::join!(
            get("test-a", ttl, ask(&asked)),
            get("test-a", ttl, ask(&asked)),
            get("test-a", ttl, ask(&asked)),
        );
        assert_eq!(
            (a.unwrap(), b.unwrap(), c.unwrap()),
            (json!(1), json!(1), json!(1))
        );
        // Later it is kept; forgotten, it is waited for.
        assert_eq!(get("test-a", ttl, ask(&asked)).await.unwrap(), json!(1));
        forget("test-a");
        assert_eq!(get("test-a", ttl, ask(&asked)).await.unwrap(), json!(2));
        // Too old for its time: told at once, and asked again behind.
        let told = get("test-a", Duration::ZERO, ask(&asked)).await;
        assert_eq!(told.unwrap(), json!(2));
        for _ in 0..100 {
            if get("test-a", ttl, ask(&asked)).await.unwrap() == json!(3) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(get("test-a", ttl, ask(&asked)).await.unwrap(), json!(3));
        assert_eq!(asked.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn what_was_asked_before_a_change_is_not_kept() {
        let asked = Arc::new(AtomicU32::new(0));
        let ttl = Duration::from_secs(30);
        let first = tokio::spawn(get("test-c", ttl, ask(&asked)));
        tokio::time::sleep(Duration::from_millis(10)).await;
        forget("test-c");
        assert_eq!(first.await.unwrap().unwrap(), json!(1));
        assert_eq!(get("test-c", ttl, ask(&asked)).await.unwrap(), json!(2));
    }

    #[tokio::test]
    async fn a_failure_is_not_kept() {
        let said = get("test-b", Duration::from_secs(30), async {
            Err(Failure::new("olmadi", "x"))
        })
        .await;
        assert_eq!(said.unwrap_err().code, "olmadi");
        let said = get("test-b", Duration::from_secs(30), async { Ok(json!(1)) }).await;
        assert_eq!(said.unwrap(), json!(1));
    }
}
