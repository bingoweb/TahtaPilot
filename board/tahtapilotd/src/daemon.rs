//! The service's main loop (Go: `board.Daemon.Run`): enrol until ready, then
//! long-poll for ever, re-probing the preferred endpoint every ten minutes.
//! Envelopes go to the service ([`crate::service`]), which also serves the
//! desktop agent's socket; lab commands to [`crate::lab`], self-test
//! requests to [`crate::selftest`], the update signal to its file.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::value::RawValue;
use tokio::sync::{mpsc, watch};

use crate::config::Config;
use crate::endpoints::Endpoints;
use crate::enroll::{EnrollError, Enrolled, board_id, enroll};
use crate::lab::{Lab, Wiring};
use crate::logring::Ring;
use crate::selftest::{self, Env, SYSTEM_STATUS_PATH};
use crate::service::{Input, Service, Watchers, send_events};
use crate::status::{
    STATUS_PATH, UPDATE_SIGNAL_PATH, UpdateSignal, load_controller, run_path, run_status,
};
use crate::transport::{LongPoll, Polled, TransportError, backoff, retry_delay};
use crate::vault::Vault;

/// How often a fallback endpoint re-tries the preferred one (ADR 0006).
pub const REPROBE_INTERVAL: Duration = Duration::from_mins(10);
/// Room for a whole 4 MiB screenshot (about 115 chunks and the result), so
/// the service never drops a chunk while the lab is busy.
const LAB_REPLIES: usize = 128;

/// Runs until SIGTERM or Ctrl-C.
///
/// # Errors
/// A configuration problem that a restart cannot fix.
pub async fn run(cfg: Config, ring: Arc<Ring>) -> Result<(), String> {
    run_until(cfg, ring, shutdown()).await
}

/// Runs until `stop` is ready: the Windows service manager's stop request.
///
/// # Errors
/// A configuration problem that a restart cannot fix.
pub async fn run_until(
    cfg: Config,
    ring: Arc<Ring>,
    stop: impl std::future::Future<Output = ()>,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        selftest::ensure_build_file(&cfg.state_dir);
        crate::winroot::set_script_dir(&cfg.state_dir);
        crate::winmgmt::tasks::start(&cfg.state_dir);
        crate::winmgmt::wall::start(&cfg.state_dir, &cfg.server_urls);
        crate::winmgmt::net::start(&cfg.state_dir, &cfg.server_urls);
    }
    let endpoints = Arc::new(Endpoints::new(cfg.server_urls.clone()));
    tokio::select! {
        r = serve(&cfg, endpoints, ring) => r,
        () = stop => {
            tracing::info!("board service stopping");
            Ok(())
        }
    }
}

/// Where the poll's other parts go.
struct Routes {
    inputs: mpsc::Sender<Input>,
    lab: mpsc::Sender<Vec<Box<RawValue>>>,
    /// The poll's self-test request number; a repeat changes nothing.
    selftest: watch::Sender<i64>,
    update: Arc<Mutex<UpdateSignal>>,
    server: watch::Sender<bool>,
}

async fn serve(cfg: &Config, endpoints: Arc<Endpoints>, ring: Arc<Ring>) -> Result<(), String> {
    // A socket that cannot be made is a broken installation: stop, and let
    // systemd restart the service (Go: "IPC configuration").
    #[cfg(unix)]
    let listener = crate::agent::bind(&cfg.ipc_socket)
        .map_err(|e| format!("agent socket {}: {e}", cfg.ipc_socket.display()))?;
    let Some(enrolled) = enroll_until_ready(cfg, &endpoints).await? else {
        // Rejected: wait for a restart with a corrected configuration.
        std::future::pending::<()>().await;
        return Ok(());
    };
    if endpoints.current().is_none() {
        select_endpoint(&endpoints).await;
    }
    let id = board_id(&enrolled.identity);
    let carrier = Arc::new(LongPoll::new(
        endpoints.clone(),
        enrolled.identity.key.clone(),
        id,
        cfg.server_key,
        cfg.state_dir.clone(),
    ));
    let (events, events_rx) = mpsc::channel(1024);
    let (inputs, inputs_rx) = mpsc::channel(64);
    let (agent, agent_rx) = mpsc::channel(64);
    tokio::spawn(send_events(carrier.clone(), events_rx));
    start_tunnel(&carrier, cfg);
    #[cfg(unix)]
    tokio::spawn(crate::agent::accept(listener, cfg.dev, agent));
    #[cfg(not(unix))]
    drop(agent);
    let (routes, watchers) = start_side_tasks(cfg, &carrier, ring, inputs.clone());
    let service = Service::new(
        carrier.clone(),
        Vault::new(&cfg.state_dir),
        cfg.board_name.clone(),
        events,
        inputs,
        watchers,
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
        () = poll_loop(&carrier, &routes) => Ok(()),
        () = reprobe => Ok(()),
        () = service.run(inputs_rx, agent_rx) => Ok(()),
    }
}

/// Starts the lab, the status file and the self-test; returns where the
/// poll's parts go and what the service tells the rest.
fn start_side_tasks(
    cfg: &Config,
    carrier: &Arc<LongPoll>,
    ring: Arc<Ring>,
    inputs: mpsc::Sender<Input>,
) -> (Routes, Watchers) {
    let (agent_version, agent_seen) = watch::channel(None);
    // A restart in a lesson still says "in use" until the server answers.
    let saved = cfg.state_dir.join("controller.json");
    let (controller, controller_seen) = watch::channel(load_controller(&saved));
    let (lab_replies, lab_replies_rx) = mpsc::channel(LAB_REPLIES);
    let (lab_commands, lab_commands_rx) = mpsc::channel(8);
    let (lab_selftests, lab_selftests_rx) = mpsc::channel(1);
    let (selftest, selftest_seen) = watch::channel(0);
    let (server, server_seen) = watch::channel(false);
    let lab = Lab::new(Wiring {
        carrier: carrier.clone(),
        ring,
        agent: agent_seen.clone(),
        controller: controller_seen.clone(),
        selftest: lab_selftests,
        ask: inputs.clone(),
        state_dir: cfg.state_dir.clone(),
        build_path: selftest::build_path(&cfg.state_dir),
    });
    tokio::spawn(lab.run(lab_commands_rx, lab_replies_rx));
    tokio::spawn(run_status(
        run_path(&cfg.state_dir, cfg.dev, STATUS_PATH),
        saved,
        controller_seen,
    ));
    tokio::spawn(selftest::run(
        Env {
            state_dir: cfg.state_dir.clone(),
            build_path: selftest::build_path(&cfg.state_dir),
            system_path: PathBuf::from(SYSTEM_STATUS_PATH),
            server: server_seen,
            agent: agent_seen,
            carrier: carrier.clone(),
            waits: Env::WAITS,
        },
        selftest_seen,
        lab_selftests_rx,
    ));
    let routes = Routes {
        inputs,
        lab: lab_commands,
        selftest,
        update: Arc::new(Mutex::new(UpdateSignal::new(run_path(
            &cfg.state_dir,
            cfg.dev,
            UPDATE_SIGNAL_PATH,
        )))),
        server,
    };
    let watchers = Watchers {
        agent: agent_version,
        controller,
        lab: lab_replies,
    };
    (routes, watchers)
}

async fn poll_loop(carrier: &LongPoll, routes: &Routes) {
    let mut attempt = 0;
    loop {
        match carrier.receive().await {
            Ok(polled) => {
                attempt = 0;
                deliver(polled, routes).await;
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

async fn deliver(polled: Polled, routes: &Routes) {
    log_clock(polled.clock_moved);
    routes
        .server
        .send_if_modified(|ready| !std::mem::replace(ready, true));
    if polled.update > 0 {
        let (signal, value) = (routes.update.clone(), polled.update);
        let _ = tokio::task::spawn_blocking(move || {
            signal.lock().expect("update signal lock").notify(value);
        })
        .await;
    }
    if polled.selftest > 0 {
        let n = polled.selftest;
        routes
            .selftest
            .send_if_modified(|v| std::mem::replace(v, n) != n);
    }
    if !polled.lab.is_empty() {
        let _ = routes.lab.send(polled.lab).await;
    }
    if !polled.envelopes.is_empty() {
        let _ = routes.inputs.send(Input::Polled(polled.envelopes)).await;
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
                #[cfg(windows)]
                crate::winsvc::note_failure_code(
                    crate::diagnose::Stage::Enrollment,
                    "enrollment-rejected",
                    &e.to_string(),
                );
                return Ok(None);
            }
            Err(EnrollError::Retry(e)) => {
                let delay = backoff(attempt, Duration::from_mins(1), sample());
                tracing::warn!(err = %e, delay_ms = delay.as_millis(), "board enrollment retry scheduled");
                // The third failure in a row and the twentieth are named in the event log too.
                #[cfg(windows)]
                if matches!(attempt, 2 | 19) {
                    crate::winsvc::note_failure_code(
                        crate::diagnose::Stage::Enrollment,
                        "enrollment-retry",
                        &e,
                    );
                }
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

/// The tunnel's far end: Pardus has OpenSSH on loopback; a Windows board
/// has its own SSH server inside this service and no port for it (ADR 0044).
fn start_tunnel(carrier: &Arc<LongPoll>, cfg: &Config) {
    #[cfg(windows)]
    let target = {
        // There is no port to name here: `TP_SSH_ADDR` is for Pardus.
        let _ = cfg.ssh;
        match crate::winssh::Inside::new(cfg.state_dir.clone()) {
            Ok(inside) => crate::tunnel::Target::Inside(inside),
            Err(e) => {
                tracing::error!(err = %e, "ssh server has no host key; no tunnel");
                return;
            }
        }
    };
    #[cfg(not(windows))]
    let target = crate::tunnel::Target::Port(cfg.ssh);
    tokio::spawn(crate::tunnel::run(carrier.clone(), target));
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
