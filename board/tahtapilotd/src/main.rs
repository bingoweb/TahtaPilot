//! `TahtaPilot` board service (system service, user `tahtapilot`): enrolment,
//! signed long-poll transport, material vault, lab, self-test and status.
//! Built up to parity with the former Go `cmd/tahtapilotd` in ROADMAP Step 5.4 and
//! packaged in its place since Step 5.7.

mod agent;
mod config;
mod daemon;
#[cfg(windows)]
mod diagnose;
mod endpoints;
mod enroll;
mod lab;
mod logring;
mod net;
#[cfg(windows)]
mod rfbserver;
mod selftest;
mod service;
mod session;
mod state;
mod status;
mod transport;
mod tunnel;
mod vault;
#[cfg(windows)]
mod winmgmt;
#[cfg(windows)]
mod winroot;
#[cfg(windows)]
mod winscreen;
#[cfg(windows)]
mod winssh;
#[cfg(windows)]
mod winsvc;

use std::process::ExitCode;
use std::sync::Arc;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    // `tahtapilotd screen-helper`: the screen's helper, in a user's session (W.4).
    #[cfg(windows)]
    if first.as_deref().is_some_and(|a| a == "screen-helper") {
        return winscreen::helper();
    }
    if first.as_deref().is_some_and(|a| a == "--version") {
        // The same line as Go's: the package build reads the codename from it.
        println!(
            "{} ({})",
            status::VERSION,
            tp_protocol::release::codename(status::VERSION)
        );
        return ExitCode::SUCCESS;
    }
    // `tahtapilotd service run|install|uninstall`: the Windows board (ADR 0041).
    #[cfg(windows)]
    if first.as_deref().is_some_and(|a| a == "service") {
        let what = args.next();
        return winsvc::command(what.as_deref().and_then(std::ffi::OsStr::to_str));
    }
    let ring = Arc::new(logring::Ring::default());
    init_logging(&ring, None);
    let cfg = match config::environment().and_then(config::Config::load) {
        Ok(cfg) => cfg,
        Err(e) => {
            tracing::error!("{e}");
            return ExitCode::from(2);
        }
    };
    // A console run on a Windows board keeps the board's key as private as
    // the service does; a development run (TP_DEV=1) keeps its own folder.
    #[cfg(windows)]
    if !cfg.dev
        && let Err(e) = winsvc::secure_state_dir(&cfg.state_dir)
    {
        tracing::error!("{e}");
        return ExitCode::from(3);
    }
    let runtime = match runtime() {
        Ok(rt) => rt,
        Err(code) => return code,
    };
    match runtime.block_on(daemon::run(cfg, ring)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Logs go to the ring (the lab's `logs`) and to `file`, else to stderr
/// (journald on Pardus).
fn init_logging(ring: &Arc<logring::Ring>, file: Option<Box<dyn std::io::Write + Send>>) {
    use tracing_subscriber::fmt::writer::BoxMakeWriter;
    use tracing_subscriber::layer::SubscriberExt as _;
    use tracing_subscriber::util::SubscriberInitExt as _;
    let writer = match file {
        Some(file) => BoxMakeWriter::new(std::sync::Mutex::new(file)),
        None => BoxMakeWriter::new(std::io::stderr),
    };
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_target(false)
                .with_writer(writer),
        )
        .with(logring::RingLayer(ring.clone()))
        // As Go and the old default: INFO and above, no library chatter.
        .with(tracing_subscriber::filter::LevelFilter::INFO)
        .init();
}

fn runtime() -> Result<tokio::runtime::Runtime, ExitCode> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| {
            tracing::error!(err = %e, "start runtime");
            ExitCode::FAILURE
        })
}
