//! `TahtaPilot`'s Rust server (2026-12-17: the whole server moves to Rust,
//! piece by piece). It stands in front of the Go server: the routes already
//! ported are answered here, every other request goes on to Go unchanged
//! (the same forwarder as the Fly.io fallback entry).
//!
//! The first ported piece is the board tunnel (`/v2/tunnel/…`): the board
//! keeps a WebSocket open to this server, and a computer reaches the board's
//! own SSH server through it (`ssh tahta`). The MEB network blocks SSH,
//! cloudflared and VPNs; WebSocket is what it lets through (ADR 0006 Ek).

mod auth;
mod tunnel;

use std::{convert::Infallible, path::PathBuf, sync::Arc, time::Duration};

use hyper::{
    Request, Response, StatusCode, Uri, body::Incoming, server::conn::http1, service::service_fn,
};
use hyper_util::rt::TokioIo;
use tahtapilot_fly_edge::{Body, Forwarder};
use tokio::net::TcpListener;

/// Answered by this server itself, for the release health check:
/// `{"ok":true,"product":"tahtapilot-sunucu","version":…}`.
pub const HEALTH_PATH: &str = "/v2/front/health";
/// The release this binary was built for (`TP_VERSION` at build time); the
/// VPS updater waits for it after a restart.
pub const VERSION: &str = match option_env!("TP_VERSION") {
    Some(v) => v,
    None => "dev",
};

/// What the server needs from its environment.
pub struct Config {
    /// The Go server (`http://127.0.0.1:8080`).
    pub origin: Uri,
    /// The Go server's database, read for board keys.
    pub db: PathBuf,
    /// The Go server's identity file (`server_key.json`); its key signs the
    /// tunnel `open` messages the board acts on.
    pub server_key: PathBuf,
    /// The lab token (`TP_LAB_TOKEN`); empty turns the computer side off.
    pub lab_token: String,
}

struct App {
    forwarder: Forwarder,
    signer: ed25519_dalek::SigningKey,
    auth: auth::Auth,
    hub: tunnel::Hub,
}

/// Serves on `listener` until the process ends.
///
/// # Errors
///
/// Fails when the origin is unusable or the server key cannot be read;
/// accept errors are logged and the loop goes on.
pub async fn serve(listener: TcpListener, config: Config) -> std::io::Result<()> {
    let signer = tp_signing::Identity::load(&config.server_key)
        .map_err(|e| std::io::Error::other(format!("{}: {e}", config.server_key.display())))?
        .key;
    let app = Arc::new(App {
        // Go checks a browser's `Origin` against `Host`: it must see the
        // public name the phone used, not 127.0.0.1.
        forwarder: Forwarder::keeping_host(&config.origin)?,
        signer,
        auth: auth::Auth::new(config.db, &config.lab_token),
        hub: tunnel::Hub::default(),
    });
    loop {
        let stream = match listener.accept().await {
            Ok((stream, _)) => stream,
            Err(e) => {
                eprintln!("accept: {e}");
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        let _ = stream.set_nodelay(true);
        let app = app.clone();
        tokio::spawn(async move {
            let svc = service_fn(move |req| route(app.clone(), req));
            if let Err(e) = http1::Builder::new()
                .serve_connection(TokioIo::new(stream), svc)
                .with_upgrades()
                .await
            {
                eprintln!("connection: {e}");
            }
        });
    }
}

async fn route(app: Arc<App>, req: Request<Incoming>) -> Result<Response<Body>, Infallible> {
    let path = req.uri().path();
    if path == HEALTH_PATH {
        let body =
            serde_json::json!({ "ok": true, "product": "tahtapilot-sunucu", "version": VERSION });
        return Ok(tunnel::json(StatusCode::OK, body.to_string()));
    }
    if path.starts_with(tunnel::PREFIX) {
        return Ok(tunnel::handle(&app, req).await);
    }
    Ok(app.forwarder.forward(req).await)
}
