//! `TahtaPilot`'s server. It listens on this machine only; nginx brings the
//! internet to it, and Cloudflare's tunnel stays in reserve (ADR 0023, ADR 0060).
//!
//! - `board`, `queue`: what a board asks, and what waits for it;
//! - `pairing`, `controller`, `spool`: the phone, its control and its files;
//! - `lab`, `field`: the owner's computer and what it sees of a classroom;
//! - `tunnel`: the way to a board's own SSH server (`ssh tahta`);
//! - `pages`, `mirror`, `hook`: the phone app, the lab page, and the signed
//!   releases for boards that GitHub does not reach.
//!
//! One process, one database connection (`App::db`). Locks are taken in one
//! order: the connection, then whatever a module keeps in memory.

mod auth;
mod board;
mod computers;
mod config;
mod controller;
mod field;
mod hook;
mod http;
mod lab;
mod mirror;
mod pages;
mod pairing;
mod queue;
mod report;
mod spool;
mod store;
mod tunnel;
mod ws;

use std::{
    sync::{Arc, Mutex, PoisonError, atomic::AtomicI64},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use http_body_util::BodyExt as _;
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Body as _, Incoming},
    header::{self, HeaderValue},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use rusqlite::Connection;
use tokio::{
    net::TcpListener,
    sync::{mpsc, watch},
};

pub use config::Config;
use http::{Body, Limiter, Reply};

/// The release this binary was built for (`TP_VERSION` at build time); the
/// updater waits for it after a restart.
pub const VERSION: &str = match option_env!("TP_VERSION") {
    Some(v) => v,
    None => "dev",
};

/// How long requests may go on after the server was asked to stop.
const LAST_WORDS: Duration = Duration::from_secs(10);
/// How long a connection may stay without a request. cloudflared closes its
/// idle ones after 120 s (nginx keeps none); were this shorter, a request
/// could meet a closing end.
const IDLE_LIMIT: Duration = Duration::from_secs(150);

struct Limits {
    enroll: Limiter,
    pair: Limiter,
    confirm: Limiter,
    hook: Limiter,
    report: Limiter,
    hello: Limiter,
}

struct App {
    config: Config,
    signer: ed25519_dalek::SigningKey,
    conn: Mutex<Connection>,
    auth: auth::Auth,
    limits: Limits,
    /// When GitHub last told of a release (Unix milliseconds); 0 for never.
    update_signal: AtomicI64,
    /// Ends every wait when the server is to stop.
    stopping: watch::Sender<bool>,
    bells: queue::Bells,
    polls: board::Polls,
    film_boards: board::FilmBoards,
    shown: pairing::Shown,
    frames: board::Frames,
    phones: controller::Phones,
    spool: spool::Spool,
    field: field::Field,
    reports: report::Reports,
    /// At most this many report requests are read at once.
    report_slots: Arc<tokio::sync::Semaphore>,
    lab: lab::Lab,
    hub: tunnel::Hub,
    mirror: Arc<mirror::Mirror>,
}

impl App {
    /// Waits until the server is to stop.
    async fn stopped(&self) {
        let mut stopping = self.stopping.subscribe();
        let _ = stopping.wait_for(|stop| *stop).await;
    }

    fn new(config: Config) -> Result<Self, Box<dyn std::error::Error>> {
        let conn = store::open(&config.db)?;
        // Beside the database since the first release; every board knows it.
        let key = config.db.with_file_name("server_key.json");
        let (identity, _) = tp_signing::Identity::load_or_create(&key, SystemTime::now())
            .map_err(|e| format!("{}: {e}", key.display()))?;
        let packages = config.db.with_file_name("update-cache");
        let mirror = mirror::Mirror::new(config.releases.clone(), packages)?;
        Ok(Self {
            signer: identity.key,
            conn: Mutex::new(conn),
            auth: auth::Auth::new(&config.lab_token),
            limits: Limits {
                enroll: Limiter::new(5),
                pair: Limiter::new(5),
                confirm: Limiter::new(5),
                hook: Limiter::new(30),
                report: Limiter::new(10),
                hello: Limiter::new(10),
            },
            update_signal: AtomicI64::new(0),
            stopping: watch::Sender::new(false),
            bells: queue::Bells::default(),
            polls: board::Polls::default(),
            film_boards: board::FilmBoards::default(),
            shown: pairing::Shown::default(),
            frames: board::Frames::default(),
            phones: controller::Phones::default(),
            spool: spool::Spool::open(config.spool.clone())?,
            field: field::Field::default(),
            reports: report::Reports::default(),
            report_slots: Arc::new(tokio::sync::Semaphore::new(8)),
            lab: lab::Lab::default(),
            hub: tunnel::Hub::default(),
            mirror: Arc::new(mirror),
            config,
        })
    }

    /// Does `work` with the database. It goes on to its end even when the
    /// one who asked has gone.
    async fn db<T: Send + 'static>(
        self: &Arc<Self>,
        work: impl FnOnce(&Self, &mut Connection) -> rusqlite::Result<T> + Send + 'static,
    ) -> Result<T, Response<Body>> {
        let app = Arc::clone(self);
        let done = tokio::task::spawn_blocking(move || {
            // A panic has rolled its transaction back; the connection is whole.
            let mut conn = app.conn.lock().unwrap_or_else(PoisonError::into_inner);
            work(&app, &mut conn)
        });
        match done.await {
            Ok(Ok(done)) => Ok(done),
            Ok(Err(e)) => {
                eprintln!("database: {e}");
                Err(http::internal())
            }
            Err(_) => Err(http::internal()),
        }
    }
}

fn unix_ms() -> i64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    i64::try_from(now.unwrap_or_default().as_millis()).unwrap_or(i64::MAX)
}

fn unix_now() -> i64 {
    unix_ms() / 1000
}

/// A new id, or a secret: 128 random bits.
fn token() -> String {
    let mut bits = [0; 16];
    getrandom::fill(&mut bits).expect("the system has randomness");
    URL_SAFE_NO_PAD.encode(bits)
}

/// A board's name in the log.
fn short(board: &str) -> &str {
    board.get(..8).unwrap_or(board)
}

/// Serves on `listener` until `stop`, then lets the open requests end.
///
/// # Errors
///
/// Fails when the database, the server's key or the file folder cannot be
/// used; accept errors are logged and the loop goes on.
pub async fn serve(
    listener: TcpListener,
    config: Config,
    stop: impl Future<Output = ()>,
) -> Result<(), Box<dyn std::error::Error>> {
    let app = Arc::new(App::new(config)?);
    let housekeeping = tokio::spawn(keep_house(Arc::clone(&app)));
    // Every open connection holds one end.
    let (open, mut closed) = mpsc::channel::<!>(1);
    let mut stop = std::pin::pin!(stop);
    loop {
        let stream = tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => stream,
                Err(e) => {
                    eprintln!("accept: {e}");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                }
            },
            () = &mut stop => break,
        };
        let _ = stream.set_nodelay(true);
        let served = Arc::clone(&app);
        let svc = service_fn(move |req| route(Arc::clone(&served), req));
        let connection = http1::Builder::new()
            .timer(TokioTimer::new())
            .header_read_timeout(IDLE_LIMIT)
            .serve_connection(TokioIo::new(stream), svc)
            .with_upgrades();
        let (app, open) = (Arc::clone(&app), open.clone());
        tokio::spawn(async move {
            let mut connection = std::pin::pin!(connection);
            let ended = tokio::select! {
                ended = &mut connection => ended,
                () = app.stopped() => {
                    connection.as_mut().graceful_shutdown();
                    connection.await
                }
            };
            if let Err(e) = ended {
                eprintln!("connection: {e}");
            }
            drop(open);
        });
    }
    drop((listener, open));
    app.stopping.send_replace(true);
    let _ = tokio::time::timeout(LAST_WORDS, closed.recv()).await;
    housekeeping.abort();
    let _ = app.db(field::write).await;
    Ok(())
}

/// What has to be done every so often.
async fn keep_house(app: Arc<App>) {
    let mut second = tokio::time::interval(Duration::from_secs(1));
    second.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut n = 0_u64;
    loop {
        second.tick().await;
        let _ = app.db(field::write).await;
        if n.is_multiple_of(15) {
            let _ = app.db(controller::sweep).await;
        }
        if n.is_multiple_of(300) {
            let app = Arc::clone(&app);
            let _ = tokio::task::spawn_blocking(move || app.spool.sweep()).await;
        }
        if n.is_multiple_of(3600) {
            let sweep = |app: &App, conn: &mut Connection| {
                field::prune(conn)?;
                let now = unix_now();
                pairing::prune(conn, now)?;
                controller::prune(conn, now)?;
                computers::prune(conn, now)?;
                lab::sweep(app, conn)
            };
            let _ = app.db(sweep).await;
        }
        n += 1;
    }
}

async fn route(app: Arc<App>, mut req: Request<Incoming>) -> Result<Response<Body>, !> {
    let mut r = answer(&app, &mut req)
        .await
        .unwrap_or_else(|refused| refused);
    if r.status() != StatusCode::SWITCHING_PROTOCOLS {
        if !req.body().is_end_stream() {
            http::drain(req.body_mut()).await;
        }
        pages::secure(r.headers_mut());
    }
    Ok(r)
}

async fn answer(app: &Arc<App>, req: &mut Request<Incoming>) -> Reply {
    let (method, path) = (req.method().clone(), req.uri().path().to_owned());
    let get = method == Method::GET;
    let parts: Vec<&str> = path.split('/').skip(1).collect();
    match (&method, parts.as_slice()) {
        (_, ["healthz"]) => Ok(health()),
        (_, ["v1", "board", rest @ ..]) => board::route(app, req, rest).await,
        (&Method::POST, ["v1", "board-report"]) => report::accept(app, req).await,
        (_, ["v1", "lab", rest @ ..]) => lab::route(app, req, rest).await,
        (&Method::POST, ["v1", "computer", "hello"]) => computers::hello(app, req).await,
        (_, ["v2", "tunnel", rest @ ..]) => tunnel::handle(app, req, rest).await,
        (&Method::POST, ["v1", "pair", "redeem"]) => pairing::redeem(app, req).await,
        (&Method::POST, ["v1", "pair", "confirm"]) => pairing::confirm(app, req).await,
        (_, ["v1", "pair", "status", id]) if get => pairing::status(app, id).await,
        (_, ["v1", "controller", "ws"]) if get => controller::connect(app, req),
        (&Method::PUT, ["v1", "transfer", ticket]) => spool::transfer(app, req, ticket).await,
        (&Method::POST, ["v1", "update", "hook"]) => hook::hear(app, req).await,
        (_, ["v1", "update", file]) if get || method == Method::HEAD => {
            Ok(app.mirror.answer(file, req).await)
        }
        (_, ["v1" | "v2", ..]) => Err(http::not_found()),
        (&Method::POST, ["paylas"]) => {
            // A phone's share menu without the app's own worker. What was shared
            // is read to its end, or the answer could be lost with the rest.
            while let Some(Ok(_)) = req.body_mut().frame().await {}
            let mut r = http::plain(StatusCode::SEE_OTHER, "");
            r.headers_mut()
                .insert(header::LOCATION, HeaderValue::from_static("/"));
            Ok(r)
        }
        _ if get || method == Method::HEAD => Ok(pages::serve(&app.config.web, req).await),
        _ => Err(http::plain(
            StatusCode::METHOD_NOT_ALLOWED,
            "method not allowed",
        )),
    }
}

/// `GET /healthz`: the updater waits here for the new version.
fn health() -> Response<Body> {
    let now = jiff::Timestamp::from_second(unix_now()).unwrap_or_default();
    let health = serde_json::json!({
        "ok": true, "product": "tahtapilot", "version": VERSION, "time": now.to_string(),
    });
    http::json(StatusCode::OK, &health)
}
