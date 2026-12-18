use tahtapilot_sunucu::{Config, VERSION, serve};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env(|name| std::env::var(name).ok())?;
    let listener = TcpListener::bind(config.listen).await?;
    eprintln!("tahtapilot-sunucu {VERSION} on {}", config.listen);
    serve(listener, config, stop_asked()).await
}

/// Until systemd, or Ctrl+C, asks the server to stop.
async fn stop_asked() {
    let ctrl_c = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = ctrl_c => {}
                _ = term.recv() => {}
            }
            return;
        }
    }
    let _ = ctrl_c.await;
}
