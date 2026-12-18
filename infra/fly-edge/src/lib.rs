//! `TahtaPilot`'s second fallback entry, on Fly.io (ADR 0006, beside the
//! workers.dev forwarder in `infra/edge-forwarder`).
//!
//! It forwards every request, WebSocket upgrades included, to the origin (the
//! Cloudflare Tunnel hostname) unchanged except for the `Host` header. Like the
//! Worker it MUST stay logic-free: no storage, no validation, no rewriting of
//! bodies (AGENTS.md §6.14). Authentication is end-to-end between board/phone
//! and the server (Ed25519 signatures).
//!
//! The same [`Forwarder`] also stands in the Rust server in front of the Go
//! server (`server/tahtapilot-sunucu`) and passes on every route not yet ported.

use std::{convert::Infallible, sync::Arc, time::Duration};

use http_body_util::{BodyExt, Full, combinators::UnsyncBoxBody};
use hyper::{
    Request, Response, StatusCode, Uri, Version,
    body::{Bytes, Incoming},
    header::{self, HeaderValue},
    http::uri::{Authority, Scheme},
    server::conn::http1,
    service::service_fn,
    upgrade,
};
use hyper_rustls::HttpsConnector;
use hyper_util::{
    client::legacy::{Client, connect::HttpConnector},
    rt::{TokioExecutor, TokioIo},
};
use tokio::net::TcpListener;

/// The body every forwarded or local answer carries.
pub type Body = UnsyncBoxBody<Bytes, Box<dyn std::error::Error + Send + Sync>>;
type Upstream = Client<HttpsConnector<HttpConnector>, Incoming>;

/// Path answered by the edge itself, for Fly's health check.
pub const HEALTH_PATH: &str = "/__edge/health";

/// A black-holed origin fails fast so the board moves on to its next address.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Passes requests on to one origin, `Host` rewritten, upgrades spliced.
pub struct Forwarder {
    client: Upstream,
    scheme: Scheme,
    authority: Authority,
    /// `None`: the incoming `Host` goes on unchanged.
    host: Option<HeaderValue>,
}

/// Serves the forwarder on `listener` until the process ends.
///
/// # Errors
///
/// Fails only when `origin` has no scheme or host, or TLS cannot be set up;
/// accept errors are logged and the loop goes on.
pub async fn serve(listener: TcpListener, origin: Uri) -> std::io::Result<()> {
    let edge = Arc::new(Forwarder::new(&origin)?);
    loop {
        let stream = match listener.accept().await {
            Ok((stream, _)) => stream,
            Err(e) => {
                // EMFILE, ECONNABORTED and the like: keep the other boards connected.
                eprintln!("accept: {e}");
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        let _ = stream.set_nodelay(true);
        let edge = edge.clone();
        tokio::spawn(async move {
            let svc = service_fn(move |req| handle(edge.clone(), req));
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

impl Forwarder {
    /// A forwarder to `origin` (`https://host` or `http://host:port`).
    ///
    /// # Errors
    ///
    /// When `origin` has no scheme or host, or TLS cannot be set up.
    pub fn new(origin: &Uri) -> std::io::Result<Self> {
        forwarder(origin)
    }

    /// A forwarder to a local origin that keeps the incoming `Host` (the Rust
    /// server in front of Go: Go checks a browser `Origin` against `Host`).
    ///
    /// # Errors
    ///
    /// As [`Forwarder::new`].
    pub fn keeping_host(origin: &Uri) -> std::io::Result<Self> {
        let mut f = forwarder(origin)?;
        f.host = None;
        Ok(f)
    }

    /// Passes `req` on and returns the origin's answer (502 when it is
    /// unreachable). A 101 answer splices both sides in a background task.
    pub async fn forward(&self, req: Request<Incoming>) -> Response<Body> {
        forward(self, req).await
    }
}

fn forwarder(origin: &Uri) -> std::io::Result<Forwarder> {
    let bad = |m: &str| std::io::Error::new(std::io::ErrorKind::InvalidInput, m.to_owned());
    let scheme = origin
        .scheme()
        .cloned()
        .ok_or_else(|| bad("origin needs a scheme"))?;
    let authority = origin
        .authority()
        .cloned()
        .ok_or_else(|| bad("origin needs a host"))?;
    let mut http = HttpConnector::new();
    http.enforce_http(false);
    http.set_nodelay(true);
    http.set_connect_timeout(Some(CONNECT_TIMEOUT));
    let connector = hyper_rustls::HttpsConnectorBuilder::new()
        .with_provider_and_webpki_roots(provider())
        .map_err(|e| std::io::Error::other(format!("tls: {e}")))?
        .https_or_http()
        .enable_http1()
        .wrap_connector(http);
    Ok(Forwarder {
        client: Client::builder(TokioExecutor::new()).build(connector),
        host: Some(HeaderValue::from_str(authority.as_str()).map_err(|_| bad("bad origin host"))?),
        scheme,
        authority,
    })
}

#[cfg(target_os = "linux")]
fn provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::aws_lc_rs::default_provider()
}

#[cfg(not(target_os = "linux"))]
fn provider() -> rustls::crypto::CryptoProvider {
    #[expect(
        deprecated,
        reason = "ring lacks post-quantum key exchange; dev builds only"
    )]
    rustls::crypto::ring::default_provider()
}

/// A short plain-text answer.
#[must_use]
pub fn text(status: StatusCode, body: &'static str) -> Response<Body> {
    let mut r = Response::new(
        Full::new(Bytes::from_static(body.as_bytes()))
            .map_err(|never| match never {})
            .boxed_unsync(),
    );
    *r.status_mut() = status;
    r
}

fn target(edge: &Forwarder, uri: &Uri) -> Option<Uri> {
    let mut parts = hyper::http::uri::Parts::default();
    parts.scheme = Some(edge.scheme.clone());
    parts.authority = Some(edge.authority.clone());
    parts.path_and_query = uri.path_and_query().cloned();
    Uri::from_parts(parts).ok()
}

async fn handle(
    edge: Arc<Forwarder>,
    req: Request<Incoming>,
) -> Result<Response<Body>, Infallible> {
    if req.uri().path() == HEALTH_PATH {
        return Ok(text(StatusCode::OK, "ok"));
    }
    Ok(forward(&edge, req).await)
}

async fn forward(edge: &Forwarder, mut req: Request<Incoming>) -> Response<Body> {
    let Some(uri) = target(edge, req.uri()) else {
        return text(StatusCode::BAD_REQUEST, "bad request target");
    };
    let client_side = req
        .headers()
        .contains_key(header::UPGRADE)
        .then(|| upgrade::on(&mut req));

    let (mut parts, body) = req.into_parts();
    parts.uri = uri;
    parts.version = Version::HTTP_11;
    if let Some(host) = &edge.host {
        parts.headers.insert(header::HOST, host.clone());
    }
    let mut resp = match edge.client.request(Request::from_parts(parts, body)).await {
        Ok(r) => r,
        Err(e) => {
            eprintln!("origin: {e}");
            return text(StatusCode::BAD_GATEWAY, "origin unreachable");
        }
    };

    if resp.status() == StatusCode::SWITCHING_PROTOCOLS
        && let Some(client_side) = client_side
    {
        let origin_side = upgrade::on(&mut resp);
        tokio::spawn(async move {
            match tokio::try_join!(client_side, origin_side) {
                Ok((c, o)) => {
                    let (mut c, mut o) = (TokioIo::new(c), TokioIo::new(o));
                    if let Err(e) = tokio::io::copy_bidirectional(&mut c, &mut o).await {
                        eprintln!("splice: {e}");
                    }
                }
                Err(e) => eprintln!("upgrade: {e}"),
            }
        });
    }
    let (parts, body) = resp.into_parts();
    Response::from_parts(parts, body.map_err(Into::into).boxed_unsync())
}
