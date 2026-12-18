//! The pages and the update mirror end to end, with a fake Go server and a
//! fake GitHub behind the Rust server.

use std::{
    collections::HashMap,
    convert::Infallible,
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

use http_body_util::{BodyExt as _, Full, StreamBody, combinators::UnsyncBoxBody};
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Bytes, Frame, Incoming},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use tahtapilot_sunucu::{Config, serve};
use tokio::{
    net::TcpListener,
    sync::{mpsc, watch},
};

const PACKAGE: &str = "/v1/update/tahtapilot_0.023_amd64.deb";
/// GitHub promises ten bytes of this one and sends five.
const CUT_OFF: &str = "/download/v0.777/tahtapilot_0.777_amd64.deb";
const CSP_START: &str = "default-src 'self'; script-src 'self';";

type Body = UnsyncBoxBody<Bytes, Infallible>;

fn full(text: impl Into<Bytes>) -> Body {
    Full::new(text.into()).boxed_unsync()
}

/// Serves `answer` on a port of its own.
async fn fake<F, A>(answer: F) -> String
where
    F: Fn(Request<Incoming>) -> A + Clone + Send + 'static,
    A: Future<Output = Response<Body>> + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let (s, _) = listener.accept().await.unwrap();
            let answer = answer.clone();
            tokio::spawn(async move {
                let svc = service_fn(move |req| {
                    let answer = answer(req);
                    async move { Ok::<_, Infallible>(answer.await) }
                });
                let _ = http1::Builder::new()
                    .serve_connection(TokioIo::new(s), svc)
                    .await;
            });
        }
    });
    format!("http://{addr}")
}

/// What the fake GitHub was asked for, and whether packages may be finished.
struct GitHub {
    asked: Arc<Mutex<HashMap<String, usize>>>,
    finish: watch::Sender<bool>,
    address: String,
}

impl GitHub {
    async fn start() -> Self {
        let asked: Arc<Mutex<HashMap<String, usize>>> = Arc::default();
        let (finish, finished) = watch::channel(true);
        let seen = Arc::clone(&asked);
        let address = fake(move |req| {
            let path = req.uri().path().to_owned();
            *seen.lock().unwrap().entry(path.clone()).or_default() += 1;
            let mut finished = finished.clone();
            async move {
                let body = match path.as_str() {
                    "/latest/download/manifest.json" => full("unread manifest"),
                    "/latest/download/manifest.json.sig" => full("unread signature"),
                    "/download/v0.666/tahtapilot_0.666_amd64.deb" => full(""),
                    p if p.starts_with("/download/v0.0") || p == CUT_OFF => {
                        let cut_off = p == CUT_OFF;
                        let (tx, mut rx) = mpsc::channel(2);
                        tokio::spawn(async move {
                            let _ = tx.send("01234").await;
                            if cut_off {
                                // So that the first half is on its way.
                                return tokio::time::sleep(Duration::from_millis(50)).await;
                            }
                            let _ = finished.wait_for(|f| *f).await;
                            let _ = tx.send("56789").await;
                        });
                        let chunks = futures_util::stream::poll_fn(move |cx| rx.poll_recv(cx));
                        StreamBody::new(futures_util::StreamExt::map(chunks, |c: &str| {
                            Ok(Frame::data(Bytes::from_static(c.as_bytes())))
                        }))
                        .boxed_unsync()
                    }
                    _ => {
                        let mut r = Response::new(full("no"));
                        *r.status_mut() = StatusCode::NOT_FOUND;
                        return r;
                    }
                };
                let mut r = Response::new(body);
                if path == CUT_OFF {
                    let promised = "10".parse().unwrap();
                    r.headers_mut().insert("content-length", promised);
                }
                r
            }
        })
        .await;
        Self {
            asked,
            finish,
            address,
        }
    }

    fn asked(&self, path: &str) -> usize {
        *self.asked.lock().unwrap().get(path).unwrap_or(&0)
    }
}

struct Site {
    addr: SocketAddr,
    http: reqwest::Client,
    github: GitHub,
    dir: tempfile::TempDir,
}

impl Site {
    /// A server with these files in its web folder.
    async fn start(files: &[(&str, &str)]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let web = dir.path().join("web");
        std::fs::create_dir_all(web.join("assets")).unwrap();
        for (name, content) in files {
            std::fs::write(web.join(name), content).unwrap();
        }
        std::fs::write(dir.path().join("secret.txt"), "SECRET").unwrap();
        let server_key = dir.path().join("server_key.json");
        tp_signing::Identity::generate(SystemTime::now())
            .unwrap()
            .save(&server_key)
            .unwrap();
        let go = fake(|req| async move {
            let hook = req.uri().path() == "/v1/update/hook";
            let signed = req.headers().contains_key("x-hub-signature-256");
            let said = format!("go {} {}", req.method(), req.uri());
            let mut r = Response::new(full(said));
            if hook {
                *r.status_mut() = if signed {
                    StatusCode::NO_CONTENT
                } else {
                    StatusCode::UNAUTHORIZED
                };
                *r.body_mut() = full("");
            }
            r
        })
        .await;
        let github = GitHub::start().await;
        let config = Config {
            origin: go.parse().unwrap(),
            db: dir.path().join("server.db"),
            server_key,
            web,
            releases: github.address.clone(),
            lab_token: String::new(),
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(serve(listener, config));
        // Development builds get their TLS provider from the server's start.
        tokio::net::TcpStream::connect(addr).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        Self {
            addr,
            http,
            github,
            dir,
        }
    }

    fn request(&self, method: Method, path: &str) -> reqwest::RequestBuilder {
        self.http
            .request(method, format!("http://{}{path}", self.addr))
    }

    async fn get(&self, path: &str) -> reqwest::Response {
        self.request(Method::GET, path).send().await.unwrap()
    }

    fn cached(&self) -> PathBuf {
        self.dir.path().join("update-cache")
    }
}

fn header<'a>(r: &'a reqwest::Response, name: &str) -> &'a str {
    let mut values = r.headers().get_all(name).iter();
    let value = values.next().map_or("", |v| v.to_str().unwrap());
    assert!(values.next().is_none(), "{name} twice");
    value
}

const PAGES: &[(&str, &str)] = &[
    ("index.html", "PHONE"),
    ("lab.html", "LAB"),
    ("extra.html", "EXTRA"),
    ("assets/x-1a2b.js", "JS"),
    ("assets/x-1a2b.css", "CSS"),
    ("assets/font.woff2", "FONT"),
    ("icon.png", "ICON"),
    ("manifest.webmanifest", "{}"),
    ("sw.js", "WORKER"),
];

#[tokio::test]
async fn pages_have_their_type_their_age_and_their_rules() {
    const HTML: &str = "text/html; charset=utf-8";
    const JS: &str = "text/javascript; charset=utf-8";
    const FOREVER: &str = "public, max-age=31536000, immutable";
    const HOUR: &str = "public, max-age=3600";
    let site = Site::start(PAGES).await;
    for (path, body, kind, cache) in [
        ("/", "PHONE", HTML, "no-cache"),
        ("/?a=1", "PHONE", HTML, "no-cache"),
        ("/index.html", "PHONE", HTML, "no-cache"),
        ("/e/abc", "PHONE", HTML, "no-cache"),
        ("/lab", "LAB", HTML, "no-cache"),
        ("/lab/", "LAB", HTML, "no-cache"),
        ("/extra.html", "EXTRA", HTML, HOUR),
        ("/assets/x-1a2b.js", "JS", JS, FOREVER),
        (
            "/assets/x-1a2b.css",
            "CSS",
            "text/css; charset=utf-8",
            FOREVER,
        ),
        ("/assets/font.woff2", "FONT", "font/woff2", FOREVER),
        ("/icon.png", "ICON", "image/png", HOUR),
        (
            "/manifest.webmanifest",
            "{}",
            "application/manifest+json",
            "no-cache",
        ),
        ("/sw.js", "WORKER", JS, "no-cache"),
    ] {
        let r = site.get(path).await;
        assert_eq!(r.status(), 200, "{path}");
        assert_eq!(header(&r, "content-type"), kind, "{path}");
        assert_eq!(header(&r, "cache-control"), cache, "{path}");
        assert_eq!(header(&r, "x-content-type-options"), "nosniff", "{path}");
        assert_eq!(header(&r, "referrer-policy"), "no-referrer", "{path}");
        assert_eq!(header(&r, "cross-origin-opener-policy"), "same-origin");
        assert!(header(&r, "permissions-policy").starts_with("camera=(self),"));
        let csp = header(&r, "content-security-policy");
        if kind == HTML {
            assert!(csp.starts_with(CSP_START), "{path}");
        } else {
            assert_eq!(csp, "", "{path}");
        }
        assert_eq!(r.text().await.unwrap(), body, "{path}");
    }
}

#[tokio::test]
async fn an_address_that_is_no_page_is_not_found() {
    let site = Site::start(PAGES).await;
    for path in [
        "/lab/x",
        "/lab.html",
        "/lab.html/x",
        "/%6Cab.html",
        "/assets/old.js",
        "/v1/update/none",
        "/v1/update/tahtapilot_0.23_amd64.deb",
        "/v1/update/tahtapilot_0.023_arm64.deb",
    ] {
        let r = site.get(path).await;
        assert_eq!(r.status(), 404, "{path}");
        assert_eq!(header(&r, "x-content-type-options"), "nosniff", "{path}");
        assert_eq!(r.text().await.unwrap(), "not found", "{path}");
    }
    // The edge must not remember that a file was missing.
    let r = site.get("/assets/old.js").await;
    assert_eq!(header(&r, "cache-control"), "no-store");
    assert!(site.github.asked.lock().unwrap().is_empty());
    // Outside the web folder there is only the app itself.
    for path in ["/..%2Fsecret.txt", "/assets/..%2F..%2Fsecret.txt"] {
        assert_eq!(site.get(path).await.text().await.unwrap(), "PHONE");
    }
}

#[tokio::test]
async fn a_release_without_a_lab_page_has_no_lab() {
    let site = Site::start(&[("index.html", "PHONE")]).await;
    let r = site.get("/lab").await;
    assert_eq!(r.status(), 404);
    assert_eq!(header(&r, "cache-control"), "no-store");
}

#[tokio::test]
async fn pages_answer_head_ranges_and_dates() {
    let site = Site::start(PAGES).await;
    let r = site.request(Method::HEAD, "/").send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(header(&r, "content-length"), "5");
    let dated = header(&r, "last-modified").to_owned();
    assert_eq!(r.text().await.unwrap(), "");

    let asked = site.request(Method::GET, "/icon.png");
    let r = asked.header("Range", "bytes=1-2").send().await.unwrap();
    assert_eq!(r.status(), 206);
    assert_eq!(header(&r, "content-range"), "bytes 1-2/4");
    assert_eq!(r.text().await.unwrap(), "CO");

    // A browser that holds a part of an older file gets the new one whole.
    let asked = site.request(Method::GET, "/icon.png");
    let asked = asked.header("Range", "bytes=1-2");
    let r = asked.header("If-Range", "\"old\"").send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(r.text().await.unwrap(), "ICON");

    let asked = site.request(Method::GET, "/");
    let r = asked.header("If-Modified-Since", dated);
    let r = r.send().await.unwrap();
    assert_eq!(r.status(), 304);
    assert_eq!(header(&r, "cache-control"), "no-cache");
}

#[tokio::test]
async fn a_shared_file_without_the_worker_opens_the_app() {
    let site = Site::start(PAGES).await;
    let shared = vec![b'x'; 3 << 20];
    let asked = site.request(Method::POST, "/paylas").body(shared);
    let r = asked.send().await.unwrap();
    assert_eq!(r.status(), 303);
    assert_eq!(header(&r, "location"), "/");
    assert_eq!(header(&r, "referrer-policy"), "no-referrer");
}

#[tokio::test]
async fn what_is_not_ported_goes_to_go() {
    let site = Site::start(PAGES).await;
    for (method, path) in [
        (Method::GET, "/healthz"),
        (Method::GET, "/v1/board/poll?cursor=3"),
        (Method::GET, "/v1/controller/ws"),
        (Method::PUT, "/v1/transfer/abc"),
        (Method::POST, "/v1/pair/redeem"),
        (Method::POST, "/"),
        (Method::DELETE, "/lab"),
    ] {
        let want = format!("go {method} {path}");
        let r = site.request(method, path).send().await.unwrap();
        assert_eq!(r.text().await.unwrap(), want);
    }
}

#[tokio::test]
async fn the_newest_manifest_is_kept_until_there_is_news() {
    const MANIFEST: &str = "/latest/download/manifest.json";
    const SIGNATURE: &str = "/latest/download/manifest.json.sig";
    let site = Site::start(PAGES).await;
    for _ in 0..2 {
        let r = site.get("/v1/update/manifest.json").await;
        assert_eq!(header(&r, "content-type"), "application/json");
        assert_eq!(header(&r, "cache-control"), "no-store");
        assert_eq!(header(&r, "x-content-type-options"), "nosniff");
        assert_eq!(r.text().await.unwrap(), "unread manifest");
        let r = site.get("/v1/update/manifest.json.sig").await;
        assert_eq!(r.text().await.unwrap(), "unread signature");
    }
    assert_eq!(site.github.asked(MANIFEST), 1);
    assert_eq!(site.github.asked(SIGNATURE), 1);

    // Only a hook that the Go server has accepted is news.
    for (signed, status, asked) in [(false, 401, 1), (true, 204, 2)] {
        let mut hook = site.request(Method::POST, "/v1/update/hook");
        if signed {
            hook = hook.header("X-Hub-Signature-256", "sha256=00");
        }
        assert_eq!(hook.send().await.unwrap().status(), status);
        site.get("/v1/update/manifest.json").await;
        assert_eq!(site.github.asked(MANIFEST), asked);
        assert_eq!(site.github.asked(SIGNATURE), asked);
    }
}

#[tokio::test]
async fn packages_are_fetched_once_and_the_newest_three_are_kept() {
    let site = Site::start(PAGES).await;
    let asked = site.request(Method::GET, PACKAGE);
    let r = asked.header("Range", "bytes=2-5").send().await.unwrap();
    assert_eq!(r.status(), 206);
    assert_eq!(header(&r, "content-range"), "bytes 2-5/10");
    assert_eq!(header(&r, "cache-control"), "no-store");
    assert_eq!(
        header(&r, "content-type"),
        "application/vnd.debian.binary-package"
    );
    assert_eq!(r.text().await.unwrap(), "2345");
    let r = site.get(PACKAGE).await;
    assert_eq!(r.status(), 200);
    assert_eq!(header(&r, "content-length"), "10");
    assert_eq!(r.text().await.unwrap(), "0123456789");
    let from = "/download/v0.023/tahtapilot_0.023_amd64.deb";
    assert_eq!(site.github.asked(from), 1);

    for version in ["0.024", "0.025", "0.026"] {
        // File dates are not finer than this everywhere.
        tokio::time::sleep(Duration::from_millis(20)).await;
        let path = format!("/v1/update/tahtapilot_{version}_amd64.deb");
        assert_eq!(site.get(&path).await.status(), 200);
    }
    let mut kept: Vec<_> = std::fs::read_dir(site.cached())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    kept.sort();
    assert_eq!(
        kept,
        [
            "tahtapilot_0.024_amd64.deb",
            "tahtapilot_0.025_amd64.deb",
            "tahtapilot_0.026_amd64.deb"
        ]
    );
}

#[tokio::test]
async fn a_package_that_did_not_come_is_not_kept() {
    let site = Site::start(PAGES).await;
    // Empty, not published (404 with a page), cut off in the middle.
    for version in ["0.666", "0.999", "0.777"] {
        let path = format!("/v1/update/tahtapilot_{version}_amd64.deb");
        let r = site.get(&path).await;
        assert_eq!(r.status(), 502, "{version}");
        assert_eq!(header(&r, "cache-control"), "no-store");
        assert_eq!(r.text().await.unwrap(), "update unavailable");
        let left = std::fs::read_dir(site.cached()).unwrap().count();
        assert_eq!(left, 0, "{version}");
    }
    // An empty file that a full disk may have left is fetched again.
    std::fs::write(site.cached().join("tahtapilot_0.023_amd64.deb"), "").unwrap();
    let r = site.get(PACKAGE).await;
    assert_eq!(r.text().await.unwrap(), "0123456789");
}

#[tokio::test]
async fn a_package_on_its_way_holds_nobody_up_and_outlives_its_board() {
    let site = Site::start(PAGES).await;
    site.github.finish.send(false).unwrap();
    let board = tokio::spawn(site.request(Method::GET, PACKAGE).send());
    let part = site.cached().join(".update.part");
    let begun = async {
        while !std::fs::metadata(&part).is_ok_and(|m| m.len() == 5) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(5), begun)
        .await
        .expect("the download begins");
    let manifest = site.get("/v1/update/manifest.json");
    let r = tokio::time::timeout(Duration::from_secs(5), manifest)
        .await
        .expect("the manifest does not wait for the package");
    assert_eq!(r.status(), 200);

    // One that is already here does not wait either.
    let here = site.cached().join("tahtapilot_0.022_amd64.deb");
    std::fs::write(here, "before").unwrap();
    let before = site.get("/v1/update/tahtapilot_0.022_amd64.deb");
    let r = tokio::time::timeout(Duration::from_secs(5), before)
        .await
        .expect("a kept package does not wait for another");
    assert_eq!(r.text().await.unwrap(), "before");

    board.abort();
    let _ = board.await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    site.github.finish.send(true).unwrap();
    let r = site.get(PACKAGE).await;
    assert_eq!(r.text().await.unwrap(), "0123456789");
    let from = "/download/v0.023/tahtapilot_0.023_amd64.deb";
    assert_eq!(site.github.asked(from), 1);
}

#[tokio::test]
async fn one_client_may_ask_600_times_a_minute() {
    let site = Site::start(PAGES).await;
    let ask = |ip: &'static str| {
        let asked = site.request(Method::GET, "/v1/update/manifest.json");
        async move {
            let asked = asked.header("CF-Connecting-IP", ip);
            asked.send().await.unwrap()
        }
    };
    for _ in 0..600 {
        assert_eq!(ask("192.0.2.5").await.status(), 200);
    }
    let r = ask("192.0.2.5").await;
    assert_eq!(r.status(), 429);
    assert_eq!(header(&r, "retry-after"), "60");
    assert_eq!(header(&r, "cache-control"), "no-store");
    assert_eq!(ask("192.0.2.6").await.status(), 200);
}
