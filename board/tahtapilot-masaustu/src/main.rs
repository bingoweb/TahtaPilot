//! `TahtaPilot` desktop agent (`tahtapilot-masaustu`, ADR 0019/0020): runs in
//! the teacher's X11 session (XDG autostart), opens files in Pardus's
//! default programs and controls programs, windows, audio, the lock and the
//! screen for the board service `tahtapilotd`, over its agent socket
//! (docs/PROTOCOL.md §13).

#![cfg_attr(
    not(unix),
    allow(
        dead_code,
        reason = "the agent runs only in a Linux X11 session; tests run everywhere"
    )
)]

mod agent;
mod capture;
mod desk;
mod kind;
mod link;
mod programs;
mod x11;

use std::process::ExitCode;

/// The release this binary belongs to; packaging sets `TP_VERSION`.
pub const VERSION: &str = match option_env!("TP_VERSION") {
    Some(v) => v,
    None => "dev",
};

fn main() -> ExitCode {
    if std::env::args_os().nth(1).is_some_and(|a| a == "--version") {
        println!("tahtapilot-masaustu {VERSION}");
        return ExitCode::SUCCESS;
    }
    tracing_subscriber::fmt()
        .with_ansi(false)
        .with_target(false)
        .with_writer(std::io::stderr)
        .init();
    run()
}

#[cfg(unix)]
fn run() -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(e) => {
            tracing::error!(err = %e, "runtime");
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(serve()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!(err = e, "desktop agent stopped");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(unix))]
fn run() -> ExitCode {
    tracing::error!("the desktop agent runs only in a Linux X11 session");
    ExitCode::from(2)
}

/// Watches the desktop and the volume, then keeps a connection to the
/// service, reconnecting with backoff; ends when the X session ends.
#[cfg(unix)]
async fn serve() -> Result<(), String> {
    use std::sync::Arc;
    use std::time::Duration;

    use tokio::sync::{mpsc, watch};

    let screen = Arc::new(x11::X11::connect()?);
    let watcher = x11::X11::connect()?;
    let (desk_tx, desk_rx) = watch::channel(0u64);
    let (gone_tx, mut gone) = mpsc::channel::<String>(1);
    std::thread::spawn(move || {
        let bump = || desk_tx.send_modify(|n| *n = n.wrapping_add(1));
        let e = watcher.watch(&bump).err().unwrap_or_default();
        let _ = gone_tx.blocking_send(e);
    });
    let (audio_tx, audio_rx) = watch::channel(0u64);
    tokio::spawn(async move {
        // A missing or crashing pactl is retried, ever more slowly.
        let mut delay = Duration::from_secs(5);
        loop {
            let started = tokio::time::Instant::now();
            programs::watch_audio(|| audio_tx.send_modify(|n| *n = n.wrapping_add(1))).await;
            if started.elapsed() > Duration::from_mins(5) {
                delay = Duration::from_secs(5);
            }
            tokio::time::sleep(delay).await;
            delay = (delay * 2).min(Duration::from_mins(5));
        }
    });
    let session = Arc::new(programs::Session::from_env(|k| std::env::var(k).ok()));
    let socket =
        std::env::var("TP_IPC_SOCKET").unwrap_or_else(|_| tp_protocol::agent::SOCKET_PATH.into());
    let connections = async {
        let mut delay = Duration::from_secs(1);
        loop {
            match tokio::net::UnixStream::connect(&socket).await {
                Ok(stream) => {
                    delay = Duration::from_secs(1);
                    tracing::info!("connected to the board service");
                    let (read, write) = stream.into_split();
                    let (out_tx, out_rx) = mpsc::channel(256);
                    let (in_tx, in_rx) = mpsc::channel(64);
                    let agent = agent::Agent::new(screen.clone(), session.clone(), out_tx);
                    let signals = agent::Signals {
                        desk: desk_rx.clone(),
                        audio: audio_rx.clone(),
                    };
                    tokio::join!(
                        link::carry(read, write, VERSION, out_rx, in_tx),
                        agent.run(in_rx, signals),
                    );
                    tracing::warn!("board service connection closed");
                }
                Err(e) => tracing::warn!(err = %e, "board service not reachable"),
            }
            tokio::time::sleep(delay).await;
            delay = (delay * 2).min(Duration::from_secs(30));
        }
    };
    tokio::select! {
        () = connections => Ok(()),
        e = gone.recv() => Err(format!("X session ended: {}", e.unwrap_or_default())),
    }
}
