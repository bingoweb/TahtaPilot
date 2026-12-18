//! The server's side of a WebSocket handshake.

use hyper::{
    Request, Response, StatusCode,
    body::{Bytes, Incoming},
    header::{self, HeaderName, HeaderValue},
    upgrade::{OnUpgrade, Upgraded},
};
use hyper_util::rt::TokioIo;
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{
        handshake::derive_accept_key,
        protocol::{Role, WebSocketConfig},
    },
};

use crate::http::{Body, bytes, one, plain};

pub type Ws = WebSocketStream<TokioIo<Upgraded>>;

pub fn has_token(req: &Request<Incoming>, name: HeaderName, token: &str) -> bool {
    req.headers().get_all(name).iter().any(|v| {
        v.to_str()
            .is_ok_and(|v| v.split(',').any(|t| t.trim().eq_ignore_ascii_case(token)))
    })
}

/// A browser names the page that opens the socket: it must be ours.
pub fn same_origin(req: &Request<Incoming>) -> bool {
    let headers = req.headers();
    if !headers.contains_key(header::ORIGIN) {
        return true;
    }
    let origin = one(headers, "origin").and_then(|o| o.split_once("://"));
    let host = one(headers, "host");
    origin
        .zip(host)
        .is_some_and(|((_, origin), host)| origin.eq_ignore_ascii_case(host))
}

/// Checks a WebSocket handshake; returns the 101 answer and the upgrade.
pub fn accept(req: &mut Request<Incoming>) -> Result<(Response<Body>, OnUpgrade), Response<Body>> {
    let key = req
        .headers()
        .get(header::SEC_WEBSOCKET_KEY)
        .map(|k| derive_accept_key(k.as_bytes()));
    let version = req.headers().get(header::SEC_WEBSOCKET_VERSION);
    let (Some(key), true, true, true) = (
        key,
        version.is_some_and(|v| v == "13"),
        has_token(req, header::CONNECTION, "upgrade"),
        has_token(req, header::UPGRADE, "websocket"),
    ) else {
        return Err(plain(StatusCode::BAD_REQUEST, "websocket expected"));
    };
    let on = hyper::upgrade::on(req);
    let mut r = bytes(StatusCode::SWITCHING_PROTOCOLS, Bytes::new());
    let h = r.headers_mut();
    h.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
    h.insert(header::CONNECTION, HeaderValue::from_static("Upgrade"));
    let accept =
        HeaderValue::from_str(&key).map_err(|_| plain(StatusCode::BAD_REQUEST, "bad key"))?;
    h.insert(header::SEC_WEBSOCKET_ACCEPT, accept);
    Ok((r, on))
}

/// The socket once the 101 answer is out; no message may be longer than `max`.
pub async fn open(on: OnUpgrade, max: usize) -> Option<Ws> {
    let config = WebSocketConfig::default()
        .max_message_size(Some(max))
        .max_frame_size(Some(max));
    match on.await {
        Ok(up) => {
            let up = TokioIo::new(up);
            Some(WebSocketStream::from_raw_socket(up, Role::Server, Some(config)).await)
        }
        Err(e) => {
            eprintln!("websocket upgrade: {e}");
            None
        }
    }
}
