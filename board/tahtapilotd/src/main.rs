//! `TahtaPilot` board service (system service, user `tahtapilot`): enrolment,
//! signed long-poll transport, material vault, lab, self-test and status.
//! Built up to parity with the former Go `cmd/tahtapilotd` in ROADMAP Step 5.4 and
//! packaged in its place since Step 5.7.

mod agent;
mod config;
mod daemon;
mod endpoints;
mod enroll;
mod lab;
mod logring;
mod net;
mod selftest;
mod service;
mod session;
mod state;
mod status;
mod transport;
mod tunnel;
mod vault;

use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args_os().nth(1).is_some_and(|a| a == "--version") {
        // The same line as Go's: the package build reads the codename from it.
        println!(
            "{} ({})",
            status::VERSION,
            tp_protocol::release::codename(status::VERSION)
        );
        return ExitCode::SUCCESS;
    }
    let ring = std::sync::Arc::new(logring::Ring::default());
    {
        use tracing_subscriber::layer::SubscriberExt as _;
        use tracing_subscriber::util::SubscriberInitExt as _;
        tracing_subscriber::registry()
            .with(
                tracing_subscriber::fmt::layer()
                    .with_ansi(false)
                    .with_target(false)
                    .with_writer(std::io::stderr),
            )
            .with(logring::RingLayer(ring.clone()))
            // As Go and the old default: INFO and above, no library chatter.
            .with(tracing_subscriber::filter::LevelFilter::INFO)
            .init();
    }
    let cfg = match config::Config::load(|k| std::env::var(k).ok()) {
        Ok(cfg) => cfg,
        Err(e) => {
            tracing::error!("{e}");
            return ExitCode::from(2);
        }
    };
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            tracing::error!(err = %e, "start runtime");
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(daemon::run(cfg, ring)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!("{e}");
            ExitCode::FAILURE
        }
    }
}
