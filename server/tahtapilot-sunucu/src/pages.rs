//! The phone app and the lab page, from the release's `web` folder.
//!
//! Every address that is not a file is the phone app's own (`/e/<code>`), so
//! it answers with `index.html`. The lab page has one address, `/lab`.

use std::path::Path;

use http_body_util::BodyExt as _;
use hyper::{
    Request, Response, StatusCode,
    body::Incoming,
    header::{self, HeaderMap, HeaderName, HeaderValue},
};
use percent_encoding::percent_decode_str;
use tahtapilot_fly_edge::{Body, text};
use tower_http::services::ServeFile;

const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; font-src 'self'; connect-src 'self'; worker-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'";
const PERMISSIONS_POLICY: &str = "camera=(self), microphone=(), geolocation=(), payment=(), usb=()";

/// On every answer a browser may read. HSTS belongs to the edge.
pub fn secure(headers: &mut HeaderMap) {
    for (name, value) in [
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (
            HeaderName::from_static("cross-origin-opener-policy"),
            "same-origin",
        ),
        (
            HeaderName::from_static("permissions-policy"),
            PERMISSIONS_POLICY,
        ),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
}

/// A short answer in plain words.
pub fn plain(status: StatusCode, body: &'static str) -> Response<Body> {
    let mut r = text(status, body);
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    r
}

/// Answers a `GET` or `HEAD` for a page or one of its files under `web`.
pub async fn serve(web: &Path, req: &Request<Incoming>) -> Response<Body> {
    let name = clean(req.uri().path());
    let first = name.split('/').next().unwrap_or_default();
    let (file, cache) = if name == "lab" {
        ("lab.html", "no-cache")
    } else if first == "lab" || first == "lab.html" {
        return plain(StatusCode::NOT_FOUND, "not found");
    } else if is_file(&web.join(&name)).await {
        (name.as_str(), cache_of(&name))
    } else if first == "assets" {
        // A file of another release. The app's page in its place would be
        // kept by the edge for hours under the file's name.
        let mut r = plain(StatusCode::NOT_FOUND, "not found");
        set_cache(&mut r, "no-store");
        return r;
    } else {
        ("index.html", "no-cache")
    };
    let mut r = send(&web.join(file), req).await;
    if r.status().is_client_error() || r.status().is_server_error() {
        set_cache(&mut r, "no-store");
        return r;
    }
    set_cache(&mut r, cache);
    if Path::new(file).extension().is_some_and(|e| e == "html") {
        r.headers_mut().insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(CONTENT_SECURITY_POLICY),
        );
    }
    r
}

pub fn set_cache(r: &mut Response<Body>, value: &'static str) {
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static(value));
}

/// How long a browser may keep a file: the names under `assets/` change with
/// their content, the others do not.
fn cache_of(name: &str) -> &'static str {
    if ["index.html", "manifest.webmanifest", "sw.js"].contains(&name) {
        "no-cache"
    } else if name.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "public, max-age=3600"
    }
}

/// The file the path names, relative to the web folder and never outside it;
/// empty for the folder itself and for anything that cannot be a name there.
fn clean(path: &str) -> String {
    let Ok(path) = percent_decode_str(path).decode_utf8() else {
        return String::new();
    };
    if path.contains(['\\', ':', '\0']) {
        return String::new();
    }
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

async fn is_file(path: &Path) -> bool {
    tokio::fs::metadata(path).await.is_ok_and(|m| m.is_file())
}

/// A file with its type, its date and the ranges that were asked for.
pub async fn send(path: &Path, req: &Request<Incoming>) -> Response<Body> {
    let mut asked = Request::new(());
    *asked.method_mut() = req.method().clone();
    *asked.headers_mut() = req.headers().clone();
    // "The rest, if the file is still the same" is not understood below; the
    // whole file is always a right answer to it.
    if asked.headers().contains_key(header::IF_RANGE) {
        asked.headers_mut().remove(header::RANGE);
    }
    let sent = ServeFile::new(path)
        .ignore_multi_range_requests(true)
        .try_call(asked)
        .await;
    let mut r = match sent {
        Ok(r) => r.map(|body| body.map_err(Into::into).boxed_unsync()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return plain(StatusCode::NOT_FOUND, "not found");
        }
        Err(e) => {
            eprintln!("{}: {e}", path.display());
            return plain(StatusCode::INTERNAL_SERVER_ERROR, "internal");
        }
    };
    if r.status() == StatusCode::NOT_FOUND {
        return plain(StatusCode::NOT_FOUND, "not found");
    }
    let kind = r.headers().get(header::CONTENT_TYPE);
    if let Some(kind) = kind.and_then(|k| k.to_str().ok())
        && kind.starts_with("text/")
        && !kind.contains("charset")
        && let Ok(kind) = HeaderValue::from_str(&format!("{kind}; charset=utf-8"))
    {
        r.headers_mut().insert(header::CONTENT_TYPE, kind);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn a_path_never_leads_out_of_the_web_folder() {
        for (path, want) in [
            ("/", ""),
            ("/assets/a.js", "assets/a.js"),
            ("//lab/", "lab"),
            ("/a/./b/../c", "a/c"),
            ("/../../etc/passwd", "etc/passwd"),
            ("/%2e%2e/%2e%2e/etc/passwd", "etc/passwd"),
            ("/%2E%2E%2Fetc%2Fpasswd", "etc/passwd"),
            ("/..%5C..%5Cetc", ""),
            ("/C:/Windows", ""),
            ("/a%00.js", ""),
            ("/%ff", ""),
            ("/%C4%B1%C5%9F%C4%B1k", "ışık"),
        ] {
            assert_eq!(clean(path), want, "{path}");
        }
    }
}
