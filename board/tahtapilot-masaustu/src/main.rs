//! `TahtaPilot` desktop agent (`tahtapilot-masaustu`, ADR 0019/0020): runs in
//! the teacher's X11 session (XDG autostart), opens files in Pardus's
//! default programs and controls programs, windows, audio, the lock and the
//! screen for the board service `tahtapilotd`, over its agent socket
//! (docs/PROTOCOL.md §13). `tahtapilot-masaustu baglan|unut|birak` are the
//! menu shortcuts: they pass the press to the running agent over D-Bus.
//! `tahtapilot-masaustu iste <json>` answers the owner's dashboard once, on a
//! desktop that has no answers of its own (`ask`).

#![cfg_attr(
    not(unix),
    allow(
        dead_code,
        reason = "the agent runs only in a Linux X11 session; tests run everywhere"
    )
)]

mod agent;
mod ask;
mod bus;
mod capture;
#[cfg(unix)]
mod dbus;
mod desk;
#[cfg(unix)]
mod growing;
mod kind;
mod link;
mod menu;
mod pairing_window;
mod poster;
mod probe;
mod programs;
mod x11;

use std::process::ExitCode;

/// The release this binary belongs to; packaging sets `TP_VERSION`.
pub const VERSION: &str = match option_env!("TP_VERSION") {
    Some(v) => v,
    None => "dev",
};

fn main() -> ExitCode {
    let first = std::env::args_os().nth(1);
    let first = first.as_ref().map(|a| a.to_str().unwrap_or("?"));
    if first == Some("--version") {
        println!("tahtapilot-masaustu {VERSION}");
        return ExitCode::SUCCESS;
    }
    tracing_subscriber::fmt()
        .with_ansi(false)
        .with_target(false)
        .with_writer(std::io::stderr)
        .init();
    match first {
        None => run(),
        Some(ask::WORD) => {
            let with = std::env::args().nth(2).unwrap_or_default();
            ask::run(&with)
        }
        Some(word) => {
            if let Some(&(_, menu)) = bus::Menu::ALL.iter().find(|m| m.0 == word) {
                shortcut(menu)
            } else {
                eprintln!(
                    "kullanım: tahtapilot-masaustu [baglan | unut | birak | iste <json> | --version]"
                );
                ExitCode::from(2)
            }
        }
    }
}

#[cfg(unix)]
fn shortcut(menu: bus::Menu) -> ExitCode {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    match runtime.map(|r| r.block_on(dbus::press(menu))) {
        Ok(Ok(())) => ExitCode::SUCCESS,
        Ok(Err(e)) => {
            tracing::error!(err = e, "shortcut not delivered");
            ExitCode::FAILURE
        }
        Err(e) => {
            tracing::error!(err = %e, "runtime");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(unix))]
fn shortcut(_menu: bus::Menu) -> ExitCode {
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

    let (events_tx, events_rx) = mpsc::channel(32);
    let window = pairing_window::PairingWindow::start(events_tx.clone());
    let screen = Arc::new(x11::X11::connect()?.with_pairing_window(window));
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
    if let Err(e) = session.settle_vlc() {
        tracing::warn!(err = %e, "VLC settings not written");
    }
    if let Err(e) = session.settle_onlyoffice() {
        tracing::warn!(err = %e, "ONLYOFFICE settings not written");
    }
    let (media_tx, media_rx) = watch::channel(0u64);
    let Ok(bus) = dbus::DBus::connect(events_tx, media_tx).await else {
        tracing::info!("another desktop agent already serves this session");
        return Ok(());
    };
    let bus = Arc::new(bus);
    let mut signals = agent::Signals {
        desk: desk_rx,
        audio: audio_rx,
        media: media_rx,
        events: events_rx,
    };
    let greet = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let socket =
        std::env::var("TP_IPC_SOCKET").unwrap_or_else(|_| tp_protocol::agent::SOCKET_PATH.into());
    let connections = async move {
        let mut delay = Duration::from_secs(1);
        loop {
            match tokio::net::UnixStream::connect(&socket).await {
                Ok(stream) => {
                    delay = Duration::from_secs(1);
                    tracing::info!("connected to the board service");
                    let (read, write) = stream.into_split();
                    let (out_tx, out_rx) = mpsc::channel(256);
                    let (in_tx, in_rx) = mpsc::channel(64);
                    let agent =
                        agent::Agent::new(screen.clone(), session.clone(), bus.clone(), out_tx)
                            .greeting(greet.clone());
                    tokio::join!(
                        link::carry(read, write, VERSION, out_rx, in_tx),
                        agent.run(in_rx, &mut signals),
                    );
                    tracing::warn!("board service connection closed");
                }
                Err(e) => tracing::warn!(err = %e, "board service not reachable"),
            }
            tokio::select! {
                () = tokio::time::sleep(delay) => {}
                () = idle(&mut signals.events, &bus) => {}
            }
            delay = (delay * 2).min(Duration::from_secs(30));
        }
    };
    tokio::select! {
        () = connections => Ok(()),
        e = gone.recv() => Err(format!("X session ended: {}", e.unwrap_or_default())),
    }
}

/// Between connections nothing can act: a menu press says so at once
/// instead of waiting to surprise a later lesson, the rest is dropped.
#[cfg(unix)]
async fn idle(events: &mut tokio::sync::mpsc::Receiver<bus::BusEvent>, bus: &dbus::DBus) {
    use bus::Bus;
    while let Some(event) = events.recv().await {
        if matches!(event, bus::BusEvent::Menu(_)) {
            let note = bus::Note::info(
                "TahtaPilot hizmetine ulaşılamıyor",
                "Biraz sonra yeniden deneyin; sorun sürerse tahtayı yeniden başlatın.",
            );
            let _ = bus.notify(note).await;
        }
    }
}
