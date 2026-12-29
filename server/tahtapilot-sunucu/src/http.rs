//! Small pieces that every route uses: answers, request bodies, counts.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

use http_body_util::{BodyExt as _, Full, LengthLimitError, Limited, combinators::UnsyncBoxBody};
use hyper::{
    HeaderMap, Request, Response, StatusCode, Uri,
    body::{Bytes, Incoming},
    header::{self, HeaderValue},
};
use serde::{Serialize, de::DeserializeOwned};

pub type Body = UnsyncBoxBody<Bytes, Box<dyn std::error::Error + Send + Sync>>;
/// An answer, or the refusal that ended the work on one.
pub type Reply = Result<Response<Body>, Response<Body>>;

pub fn bytes(status: StatusCode, body: impl Into<Bytes>) -> Response<Body> {
    let mut r = Response::new(
        Full::new(body.into())
            .map_err(|never| match never {})
            .boxed_unsync(),
    );
    *r.status_mut() = status;
    r
}

/// A short answer in plain words.
pub fn plain(status: StatusCode, body: &'static str) -> Response<Body> {
    let mut r = bytes(status, body.as_bytes());
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    r
}

pub fn json(status: StatusCode, body: &impl Serialize) -> Response<Body> {
    let body = serde_json::to_vec(body).expect("answers are plain JSON");
    let mut r = bytes(status, body);
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    set_cache(&mut r, "no-store");
    r
}

/// `{"error":code}`
pub fn error(status: StatusCode, code: &str) -> Response<Body> {
    json(status, &serde_json::json!({ "error": code }))
}

pub fn bad_request() -> Response<Body> {
    error(StatusCode::BAD_REQUEST, "bad_request")
}

pub fn not_found() -> Response<Body> {
    error(StatusCode::NOT_FOUND, "not_found")
}

pub fn internal() -> Response<Body> {
    error(StatusCode::INTERNAL_SERVER_ERROR, "internal")
}

pub fn rate_limited() -> Response<Body> {
    let mut r = error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    r.headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
    r
}

pub fn set_cache(r: &mut Response<Body>, value: &'static str) {
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static(value));
}

/// The whole body, at most `limit` bytes of it.
pub async fn read(req: &mut Request<Incoming>, limit: usize) -> Result<Bytes, Response<Body>> {
    match Limited::new(req.body_mut(), limit).collect().await {
        Ok(body) => Ok(body.to_bytes()),
        Err(e) if e.is::<LengthLimitError>() => {
            Err(error(StatusCode::PAYLOAD_TOO_LARGE, "bad_request"))
        }
        Err(_) => Err(bad_request()),
    }
}

/// A JSON body of exactly this shape.
pub async fn read_json<T: DeserializeOwned>(
    req: &mut Request<Incoming>,
    limit: usize,
) -> Result<T, Response<Body>> {
    let body = read(req, limit).await?;
    serde_json::from_slice(&body).map_err(|_| bad_request())
}

/// Lets the rest of a request that was refused before its end come for a
/// while, or the answer could be lost with the connection.
pub async fn drain(body: &mut Incoming) {
    let rest = async { while let Some(Ok(_)) = body.frame().await {} };
    let _ = tokio::time::timeout(Duration::from_secs(5), rest).await;
}

/// Every value of a query parameter.
pub fn params(uri: &Uri, name: &str) -> Vec<String> {
    form_urlencoded::parse(uri.query().unwrap_or_default().as_bytes())
        .filter(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
        .collect()
}

/// The only value of a header.
pub fn one<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

/// Who asks, as nginx or the tunnel tells it (ADR 0060); everyone else shares
/// one count.
fn client(headers: &HeaderMap) -> Option<IpAddr> {
    let ip: IpAddr = one(headers, "cf-connecting-ip")?.parse().ok()?;
    Some(ip.to_canonical())
}

/// So many requests a minute for each client.
pub struct Limiter {
    per_minute: u32,
    windows: Mutex<HashMap<Option<IpAddr>, (Instant, u32)>>,
}

impl Limiter {
    const CLIENTS: usize = 4096;

    pub fn new(per_minute: u32) -> Self {
        Self {
            per_minute,
            windows: Mutex::default(),
        }
    }

    pub fn allow(&self, headers: &HeaderMap) -> bool {
        self.allow_at(client(headers), Instant::now())
    }

    fn allow_at(&self, client: Option<IpAddr>, now: Instant) -> bool {
        let Ok(mut windows) = self.windows.lock() else {
            return false;
        };
        windows.retain(|_, (start, _)| now.duration_since(*start) < Duration::from_mins(1));
        if !windows.contains_key(&client) && windows.len() >= Self::CLIENTS {
            return false;
        }
        let (_, count) = windows.entry(client).or_insert((now, 0));
        *count = count.saturating_add(1);
        *count <= self.per_minute
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_client_has_its_own_minute() {
        let limiter = Limiter::new(5);
        let (a, b) = ("192.0.2.1".parse().ok(), None);
        let now = Instant::now();
        for _ in 0..5 {
            assert!(limiter.allow_at(a, now));
        }
        assert!(!limiter.allow_at(a, now));
        assert!(limiter.allow_at(b, now));
        assert!(!limiter.allow_at(a, now + Duration::from_secs(59)));
        assert!(limiter.allow_at(a, now + Duration::from_mins(1)));
    }

    #[test]
    fn the_client_is_the_one_the_entry_names() {
        let mut headers = HeaderMap::new();
        assert_eq!(client(&headers), None);
        headers.insert(
            "cf-connecting-ip",
            HeaderValue::from_static("::ffff:192.0.2.1"),
        );
        assert_eq!(client(&headers), "192.0.2.1".parse().ok());
        headers.append("cf-connecting-ip", HeaderValue::from_static("192.0.2.9"));
        assert_eq!(client(&headers), None);
    }
}
