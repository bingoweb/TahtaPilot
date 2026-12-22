//! What Windows says only through PowerShell takes seconds to ask, and the
//! pages ask again every few seconds. An answer is kept for a short while,
//! and several askers at once share one question.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::Answer;

#[derive(Default)]
struct Slot {
    kept: Option<(Instant, Value)>,
}

type Slots = Mutex<HashMap<&'static str, Arc<tokio::sync::Mutex<Slot>>>>;

static SLOTS: LazyLock<Slots> = LazyLock::new(Slots::default);

fn slot(key: &'static str) -> Arc<tokio::sync::Mutex<Slot>> {
    let mut all = SLOTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Arc::clone(all.entry(key).or_default())
}

/// The kept answer for `key` while it is younger than `ttl`; otherwise
/// `make` is asked, once however many ask at the same time. A failure is
/// told to the one who asked and not kept.
pub async fn get<F>(key: &'static str, ttl: Duration, make: F) -> Answer
where
    F: Future<Output = Answer>,
{
    let slot = slot(key);
    let mut slot = slot.lock().await;
    if let Some((at, value)) = &slot.kept
        && at.elapsed() < ttl
    {
        return Ok(value.clone());
    }
    let value = make.await?;
    slot.kept = Some((Instant::now(), value.clone()));
    Ok(value)
}

/// Something changed that the kept answer of `key` tells about.
pub async fn forget(key: &'static str) {
    slot(key).lock().await.kept = None;
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use serde_json::json;

    use super::*;
    use crate::winmgmt::Failure;

    #[tokio::test]
    async fn an_answer_is_kept_shared_and_forgotten() {
        let asked = Arc::new(AtomicU32::new(0));
        let ask = |asked: Arc<AtomicU32>| async move {
            asked.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(50)).await;
            Ok(json!(7))
        };
        let ttl = Duration::from_secs(30);
        // Three at once make one question.
        let (a, b, c) = tokio::join!(
            get("test-a", ttl, ask(asked.clone())),
            get("test-a", ttl, ask(asked.clone())),
            get("test-a", ttl, ask(asked.clone())),
        );
        assert_eq!(
            (a.unwrap(), b.unwrap(), c.unwrap()),
            (json!(7), json!(7), json!(7))
        );
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        // Later it is kept; forgotten, it is asked again.
        get("test-a", ttl, ask(asked.clone())).await.unwrap();
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        forget("test-a").await;
        get("test-a", ttl, ask(asked.clone())).await.unwrap();
        assert_eq!(asked.load(Ordering::SeqCst), 2);
        // Too old is asked again.
        get("test-a", Duration::ZERO, ask(asked.clone()))
            .await
            .unwrap();
        assert_eq!(asked.load(Ordering::SeqCst), 3);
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
