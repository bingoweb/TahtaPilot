//! The update mirror (`GET /v1/update/{file}`): the signed release files for
//! boards whose network does not let GitHub through. The files pass on
//! unread; the board checks the signature itself.

use std::{
    collections::HashMap,
    net::IpAddr,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

use http_body_util::{BodyExt as _, Full};
use hyper::{
    HeaderMap, Request, Response, StatusCode,
    body::{Bytes, Incoming},
    header::{self, HeaderValue},
};
use tahtapilot_fly_edge::Body;
use tokio::{fs, io::AsyncWriteExt as _};

use crate::{
    pages::{plain, send, set_cache},
    tunnel::json,
};

pub const PREFIX: &str = "/v1/update/";
/// GitHub tells here of a new release; still answered by the Go server.
pub const HOOK_PATH: &str = "/v1/update/hook";

const MANIFEST: &str = "manifest.json";
const SIGNATURE: &str = "manifest.json.sig";
const MAX_MANIFEST: usize = 4096;
const MAX_SIGNATURE: usize = 256;
const MAX_PACKAGE: u64 = 300 << 20;
/// How long the newest manifest is kept before GitHub is asked again.
const FRESH: Duration = Duration::from_secs(30);
const MANIFEST_LIMIT: Duration = Duration::from_secs(30);
const PACKAGE_LIMIT: Duration = Duration::from_mins(15);
/// A download that brings nothing for so long is given up.
const SILENT_LIMIT: Duration = Duration::from_secs(30);
const KEPT_PACKAGES: usize = 3;
/// A whole school stands behind one address.
const PER_MINUTE: u32 = 600;

type Failure = Box<dyn std::error::Error + Send + Sync>;

struct Latest {
    manifest: Bytes,
    signature: Bytes,
    until: Instant,
    generation: u64,
}

pub struct Mirror {
    http: reqwest::Client,
    /// `https://github.com/<owner>/<repository>/releases`
    releases: String,
    dir: PathBuf,
    fresh: Duration,
    latest: tokio::sync::Mutex<Option<Latest>>,
    /// One package download at a time; manifests do not wait for it.
    downloading: tokio::sync::Mutex<()>,
    /// Grows with every release that GitHub has told of.
    generation: AtomicU64,
    limiter: Limiter,
}

impl Mirror {
    /// `releases` is the release address, `dir` keeps the packages.
    pub fn new(releases: String, dir: PathBuf) -> std::io::Result<Self> {
        // Development builds have no default TLS provider (Cargo.toml).
        #[cfg(not(target_os = "linux"))]
        {
            #[expect(
                deprecated,
                reason = "ring lacks post-quantum key exchange; dev builds only"
            )]
            let provider = rustls::crypto::ring::default_provider();
            let _ = provider.install_default();
        }
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(SILENT_LIMIT)
            .build()
            .map_err(std::io::Error::other)?;
        Ok(Self {
            http,
            releases,
            dir,
            fresh: FRESH,
            latest: tokio::sync::Mutex::new(None),
            downloading: tokio::sync::Mutex::new(()),
            generation: AtomicU64::new(0),
            limiter: Limiter::default(),
        })
    }

    /// There is a newer release than the one kept.
    pub fn outdated(&self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
    }

    pub async fn answer(self: &Arc<Self>, req: &Request<Incoming>) -> Response<Body> {
        let name = &req.uri().path()[PREFIX.len()..];
        let manifest = name == MANIFEST || name == SIGNATURE;
        let version = package_version(name);
        if !manifest && version.is_none() {
            return plain(StatusCode::NOT_FOUND, "not found");
        }
        if !self.limiter.allow(client(req.headers()), Instant::now()) {
            let mut r = json(
                StatusCode::TOO_MANY_REQUESTS,
                r#"{"error":"rate_limited"}"#.to_owned(),
            );
            r.headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
            set_cache(&mut r, "no-store");
            return r;
        }
        let answer = match version {
            Some(version) => self.package(name, version, req).await,
            None => self.newest(name).await,
        };
        let mut r = answer.unwrap_or_else(|e| {
            eprintln!("update mirror, {name}: {e}");
            plain(StatusCode::BAD_GATEWAY, "update unavailable")
        });
        set_cache(&mut r, "no-store");
        r
    }

    async fn newest(&self, name: &str) -> Result<Response<Body>, Failure> {
        let mut latest = self.latest.lock().await;
        // Read before GitHub is asked: news that comes meanwhile asks again.
        let generation = self.generation.load(Ordering::Relaxed);
        let kept = latest
            .take()
            .filter(|l| l.generation == generation && Instant::now() < l.until);
        let l = match kept {
            Some(kept) => kept,
            None => Latest {
                manifest: self.small(MANIFEST, MAX_MANIFEST).await?,
                signature: self.small(SIGNATURE, MAX_SIGNATURE).await?,
                until: Instant::now() + self.fresh,
                generation,
            },
        };
        let (body, kind) = if name == SIGNATURE {
            (l.signature.clone(), "text/plain; charset=utf-8")
        } else {
            (l.manifest.clone(), "application/json")
        };
        *latest = Some(l);
        let mut r = Response::new(
            Full::new(body)
                .map_err(|never| match never {})
                .boxed_unsync(),
        );
        r.headers_mut()
            .insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
        Ok(r)
    }

    async fn small(&self, name: &str, max: usize) -> Result<Bytes, Failure> {
        let url = format!("{}/latest/download/{name}", self.releases);
        let request = self.http.get(url).timeout(MANIFEST_LIMIT);
        let mut from = request.send().await?.error_for_status()?;
        let mut body = Vec::new();
        while let Some(chunk) = from.chunk().await? {
            body.extend_from_slice(&chunk);
            if body.len() > max {
                return Err(format!("{name} is too big").into());
            }
        }
        if body.is_empty() {
            return Err(format!("{name} is empty").into());
        }
        Ok(body.into())
    }

    async fn package(
        self: &Arc<Self>,
        name: &str,
        version: &str,
        req: &Request<Incoming>,
    ) -> Result<Response<Body>, Failure> {
        let path = self.dir.join(name);
        // A task of its own: a board that hangs up does not stop it, and the
        // next one finds the file here.
        let url = format!("{}/download/v{version}/{name}", self.releases);
        let (mirror, to) = (Arc::clone(self), path.clone());
        tokio::spawn(async move { mirror.fetch(&url, &to).await }).await??;
        let mut r = send(&path, req).await;
        if r.status() == StatusCode::NOT_FOUND {
            return Err("the package was removed meanwhile".into());
        }
        r.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/vnd.debian.binary-package"),
        );
        Ok(r)
    }

    /// Makes sure that the package is in the folder, whole.
    async fn fetch(&self, url: &str, to: &Path) -> Result<(), Failure> {
        if whole(to).await {
            return Ok(());
        }
        let _only = self.downloading.lock().await;
        // The one before may have brought it.
        if whole(to).await {
            return Ok(());
        }
        fs::create_dir_all(&self.dir).await?;
        // Always the same name: what a stopped server left is written over.
        let part = self.dir.join(".update.part");
        if let Err(e) = self.download(url, &part).await {
            let _ = fs::remove_file(&part).await;
            return Err(e);
        }
        fs::rename(&part, to).await?;
        self.prune().await;
        Ok(())
    }

    async fn download(&self, url: &str, part: &Path) -> Result<(), Failure> {
        let request = self.http.get(url).timeout(PACKAGE_LIMIT);
        let mut from = request.send().await?.error_for_status()?;
        let mut file = fs::File::create(part).await?;
        let mut size = 0;
        while let Some(chunk) = from.chunk().await? {
            size += chunk.len() as u64;
            if size > MAX_PACKAGE {
                return Err("the package is too big".into());
            }
            file.write_all(&chunk).await?;
        }
        if size == 0 {
            return Err("the package is empty".into());
        }
        // Only the flush tells of a last write that failed; `sync_all` alone
        // does not.
        file.flush().await?;
        file.sync_all().await?;
        Ok(())
    }

    /// Keeps the newest packages.
    async fn prune(&self) {
        let Ok(mut entries) = fs::read_dir(&self.dir).await else {
            return;
        };
        let mut packages: Vec<(SystemTime, String)> = Vec::new();
        while let Ok(Some(entry)) = entries.next_entry().await {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if package_version(&name).is_some()
                && let Ok(meta) = entry.metadata().await
                && let Ok(at) = meta.modified()
            {
                packages.push((at, name));
            }
        }
        packages.sort_unstable_by(|a, b| b.cmp(a));
        for (_, name) in packages.into_iter().skip(KEPT_PACKAGES) {
            let _ = fs::remove_file(self.dir.join(name)).await;
        }
    }
}

/// A package that is there and neither empty nor too big.
async fn whole(package: &Path) -> bool {
    fs::metadata(package)
        .await
        .is_ok_and(|m| m.is_file() && (1..=MAX_PACKAGE).contains(&m.len()))
}

/// `0.360` in `tahtapilot_0.360_amd64.deb`; nothing else is a package.
fn package_version(name: &str) -> Option<&str> {
    let version = name
        .strip_prefix("tahtapilot_")?
        .strip_suffix("_amd64.deb")?;
    let (major, minor) = version.split_once('.')?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    (digits(major) && digits(minor) && minor.len() == 3).then_some(version)
}

/// Who asks, as Cloudflare tells it; everyone else shares one count.
fn client(headers: &HeaderMap) -> Option<IpAddr> {
    let mut given = headers.get_all("cf-connecting-ip").iter();
    let ip: IpAddr = given.next()?.to_str().ok()?.parse().ok()?;
    given.next().is_none().then(|| ip.to_canonical())
}

/// So many requests a minute for each client.
#[derive(Default)]
struct Limiter(Mutex<HashMap<Option<IpAddr>, (Instant, u32)>>);

impl Limiter {
    const CLIENTS: usize = 4096;

    fn allow(&self, client: Option<IpAddr>, now: Instant) -> bool {
        let Ok(mut windows) = self.0.lock() else {
            return false;
        };
        windows.retain(|_, (start, _)| now.duration_since(*start) < Duration::from_mins(1));
        if !windows.contains_key(&client) && windows.len() >= Self::CLIENTS {
            return false;
        }
        let (_, count) = windows.entry(client).or_insert((now, 0));
        *count += 1;
        *count <= PER_MINUTE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_release_packages_are_packages() {
        assert_eq!(package_version("tahtapilot_0.023_amd64.deb"), Some("0.023"));
        assert_eq!(
            package_version("tahtapilot_12.345_amd64.deb"),
            Some("12.345")
        );
        for name in [
            "index.html",
            "manifest.json.bak",
            "tahtapilot_0.23_amd64.deb",
            "tahtapilot_0.023_arm64.deb",
            "tahtapilot_.023_amd64.deb",
            "tahtapilot_+1.023_amd64.deb",
            "tahtapilot_0.0/3_amd64.deb",
            "../tahtapilot_0.023_amd64.deb",
        ] {
            assert_eq!(package_version(name), None, "{name}");
        }
    }

    #[test]
    fn each_client_has_its_own_minute() {
        let limiter = Limiter::default();
        let (a, b) = ("192.0.2.1".parse().ok(), None);
        let now = Instant::now();
        for _ in 0..PER_MINUTE {
            assert!(limiter.allow(a, now));
        }
        assert!(!limiter.allow(a, now));
        assert!(limiter.allow(b, now));
        assert!(!limiter.allow(a, now + Duration::from_secs(59)));
        assert!(limiter.allow(a, now + Duration::from_mins(1)));
    }

    #[test]
    fn the_client_is_the_one_cloudflare_names() {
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

    /// The manifest is asked for again after a while, not only after news.
    #[tokio::test]
    async fn the_manifest_gets_old() {
        use tokio::io::AsyncReadExt as _;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(AtomicU64::new(0));
        let count = Arc::clone(&asked);
        tokio::spawn(async move {
            loop {
                let (mut s, _) = listener.accept().await.unwrap();
                count.fetch_add(1, Ordering::Relaxed);
                let _ = s.read(&mut [0; 4096]).await;
                let _ = s
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nConnection: close\r\n\r\nx",
                    )
                    .await;
            }
        });
        let mut mirror = Mirror::new(address, PathBuf::new()).unwrap();
        for (fresh, want) in [(FRESH, 2), (Duration::ZERO, 4)] {
            mirror.fresh = fresh;
            *mirror.latest.lock().await = None;
            asked.store(0, Ordering::Relaxed);
            for _ in 0..2 {
                mirror.newest(MANIFEST).await.unwrap();
            }
            assert_eq!(asked.load(Ordering::Relaxed), want);
        }
    }
}
