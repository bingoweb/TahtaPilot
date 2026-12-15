//! The service's main loop (Go: `board.Daemon.Run`): enrol until ready, then
//! long-poll for ever, re-probing the preferred endpoint every ten minutes.
//! Envelopes go to the state owner (Step 5.4b); until then they are logged.

use std::sync::Arc;
use std::time::Duration;

use crate::config::Config;
use crate::endpoints::Endpoints;
use crate::enroll::{EnrollError, Enrolled, board_id, enroll};
use crate::transport::{LongPoll, Polled, TransportError, backoff, retry_delay};

/// How often a fallback endpoint re-tries the preferred one (ADR 0006).
pub const REPROBE_INTERVAL: Duration = Duration::from_mins(10);

/// Runs until SIGTERM or Ctrl-C.
///
/// # Errors
/// A configuration problem that a restart cannot fix.
pub async fn run(cfg: Config) -> Result<(), String> {
    let endpoints = Arc::new(Endpoints::new(cfg.server_urls.clone()));
    tokio::select! {
        r = serve(&cfg, endpoints) => r,
        () = shutdown() => {
            tracing::info!("board service stopping");
            Ok(())
        }
    }
}

async fn serve(cfg: &Config, endpoints: Arc<Endpoints>) -> Result<(), String> {
    let Some(enrolled) = enroll_until_ready(cfg, &endpoints).await? else {
        // Rejected: wait for a restart with a corrected configuration.
        std::future::pending::<()>().await;
        return Ok(());
    };
    if endpoints.current().is_none() {
        select_endpoint(&endpoints).await;
    }
    let id = board_id(&enrolled.identity);
    let carrier = LongPoll::new(
        endpoints.clone(),
        enrolled.identity.key.clone(),
        id,
        cfg.server_key,
        cfg.state_dir.clone(),
    );
    let reprobe = async {
        let start = tokio::time::Instant::now() + REPROBE_INTERVAL;
        let mut ticker = tokio::time::interval_at(start, REPROBE_INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            if !endpoints.is_preferred() {
                select_endpoint(&endpoints).await;
            }
        }
    };
    tokio::select! {
        () = poll_loop(&carrier) => Ok(()),
        () = reprobe => Ok(()),
    }
}

async fn poll_loop(carrier: &LongPoll) {
    let mut attempt = 0;
    loop {
        match carrier.receive().await {
            Ok(polled) => {
                attempt = 0;
                deliver(&polled);
            }
            // Retry at once after the first correction only: a server whose
            // clock keeps jumping must not be hit in a tight loop.
            Err(TransportError::ClockAdjusted(moved)) if attempt == 0 => {
                log_clock(moved);
                attempt = 1;
            }
            Err(e) => {
                if let TransportError::ClockAdjusted(moved) = e {
                    log_clock(moved);
                }
                let delay = retry_delay(attempt, sample());
                tracing::warn!(err = %e, delay_ms = delay.as_millis(), "poll failed");
                attempt = attempt.saturating_add(1);
                tokio::time::sleep(delay).await;
            }
        }
    }
}

fn log_clock(moved: Option<i64>) {
    if let Some(offset) = moved {
        tracing::info!(offset_ms = offset, "board clock offset from server");
    }
}

fn deliver(polled: &Polled) {
    log_clock(polled.clock_moved);
    if !polled.envelopes.is_empty() {
        tracing::info!(count = polled.envelopes.len(), "envelopes received");
    }
}

async fn enroll_until_ready(
    cfg: &Config,
    endpoints: &Endpoints,
) -> Result<Option<Enrolled>, String> {
    let mut attempt = 0u32;
    loop {
        match enroll(cfg, endpoints).await {
            Ok(enrolled) => {
                let id = board_id(&enrolled.identity);
                tracing::info!(fingerprint = &id[..8], "board enrollment ready");
                return Ok(Some(enrolled));
            }
            Err(EnrollError::Config(e)) => {
                return Err(format!("invalid board enrollment configuration: {e}"));
            }
            Err(e @ EnrollError::Rejected(_)) => {
                tracing::error!(err = %e, "board enrollment rejected; correct activation configuration and restart");
                return Ok(None);
            }
            Err(EnrollError::Retry(e)) => {
                let delay = backoff(attempt, Duration::from_mins(1), sample());
                tracing::warn!(err = %e, delay_ms = delay.as_millis(), "board enrollment retry scheduled");
                attempt = attempt.saturating_add(1);
                tokio::time::sleep(delay).await;
            }
        }
    }
}

async fn select_endpoint(endpoints: &Endpoints) {
    match tokio::time::timeout(Duration::from_secs(30), endpoints.select()).await {
        Ok(Ok(url)) => tracing::info!(
            host = url.host_str().unwrap_or(""),
            preferred = endpoints.is_preferred(),
            "server endpoint selected"
        ),
        Ok(Err(e)) => tracing::warn!(err = %e, "no server endpoint reachable"),
        Err(_) => tracing::warn!("server endpoint probe timed out"),
    }
}

/// A uniform sample in 0..1 for jitter.
pub fn sample() -> f64 {
    f64::from(getrandom::u32().expect("the system has randomness")) / 4_294_967_296.0
}

async fn shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let Ok(mut term) = signal(SignalKind::terminate()) else {
            let _ = tokio::signal::ctrl_c().await;
            return;
        };
        tokio::select! {
            _ = term.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enrollment_delays_grow_to_a_minute() {
        let minute = Duration::from_mins(1);
        assert_eq!(backoff(0, minute, 0.5), Duration::from_secs(1));
        assert_eq!(backoff(5, minute, 0.5), Duration::from_secs(32));
        assert_eq!(backoff(9, minute, 0.5), minute);
        assert_eq!(backoff(u32::MAX, minute, 1.0), Duration::from_secs(72));
    }

    #[test]
    fn samples_stay_in_range() {
        for _ in 0..1000 {
            assert!((0.0..1.0).contains(&sample()));
        }
    }
}
