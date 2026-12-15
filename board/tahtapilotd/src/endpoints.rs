//! Picks the first healthy server URL from the priority list (ADR 0006:
//! Tunnel domain first, workers.dev forwarder second). Go: `EndpointSelector`.

use std::sync::Mutex;
use std::time::Duration;

use reqwest::{Client, StatusCode, Url};
use serde::Deserialize;

use crate::config::endpoint_url;
use crate::net;

/// No configured endpoint answered `/healthz`; the text lists each failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoEndpoint(pub String);

impl std::fmt::Display for NoEndpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "no healthy server endpoint: {}", self.0)
    }
}

impl std::error::Error for NoEndpoint {}

pub struct Endpoints {
    urls: Vec<Url>,
    client: Client,
    current: Mutex<Option<usize>>,
}

impl Endpoints {
    /// `urls` comes from [`crate::config::parse_server_urls`] and is never empty.
    #[must_use]
    pub fn new(urls: Vec<Url>) -> Self {
        assert!(!urls.is_empty(), "the config keeps at least one endpoint");
        Self {
            urls,
            client: net::client(Duration::from_secs(10)),
            current: Mutex::new(None),
        }
    }

    /// Probes in priority order and remembers the first healthy endpoint.
    ///
    /// # Errors
    /// [`NoEndpoint`] when none answers.
    pub async fn select(&self) -> Result<Url, NoEndpoint> {
        self.probe_from(0, self.urls.len(), true).await
    }

    /// Probes the alternatives after `failed`, wrapping in priority order.
    ///
    /// # Errors
    /// [`NoEndpoint`] when none answers or `failed` is not configured.
    pub async fn skip(&self, failed: &Url) -> Result<Url, NoEndpoint> {
        let Some(index) = self.urls.iter().position(|u| u == failed) else {
            return Err(NoEndpoint("unknown endpoint".into()));
        };
        self.probe_from(index + 1, self.urls.len() - 1, false).await
    }

    async fn probe_from(
        &self,
        start: usize,
        count: usize,
        forget: bool,
    ) -> Result<Url, NoEndpoint> {
        let mut errors = Vec::new();
        for offset in 0..count {
            let i = (start + offset) % self.urls.len();
            let url = &self.urls[i];
            match self.healthy(url).await {
                Ok(()) => {
                    *self.current.lock().expect("endpoint lock") = Some(i);
                    return Ok(url.clone());
                }
                Err(e) => errors.push(format!("{}: {e}", url.host_str().unwrap_or("?"))),
            }
        }
        if forget {
            *self.current.lock().expect("endpoint lock") = None;
        }
        Err(NoEndpoint(errors.join("; ")))
    }

    /// The last selected endpoint.
    #[must_use]
    pub fn current(&self) -> Option<Url> {
        self.current
            .lock()
            .expect("endpoint lock")
            .map(|i| self.urls[i].clone())
    }

    /// Whether the current endpoint is the top-priority one.
    #[must_use]
    pub fn is_preferred(&self) -> bool {
        *self.current.lock().expect("endpoint lock") == Some(0)
    }

    /// Whether `url` is the top-priority endpoint ("main" in lab status).
    #[must_use]
    pub fn is_main(&self, url: &Url) -> bool {
        self.urls[0] == *url
    }

    /// The shared client (10 s per request, no redirects).
    #[must_use]
    pub fn client(&self) -> &reqwest::Client {
        &self.client
    }

    #[expect(dead_code, reason = "status arrives in Step 5.4c")]
    #[must_use]
    pub fn urls(&self) -> &[Url] {
        &self.urls
    }

    async fn healthy(&self, url: &Url) -> Result<(), String> {
        #[derive(Deserialize)]
        struct Health {
            #[serde(default)]
            ok: bool,
            #[serde(default)]
            product: String,
        }
        let response = self
            .client
            .get(endpoint_url(url, "/healthz"))
            .send()
            .await
            .map_err(|e| net::describe(&e))?;
        if response.status() != StatusCode::OK {
            return Err(format!("status {}", response.status().as_u16()));
        }
        let mut response = response;
        let data = net::read_limited(&mut response, 4096)
            .await
            .map_err(|_| "server health response unreadable or too large".to_owned())?;
        match serde_json::from_slice::<Health>(&data) {
            Ok(h) if h.ok && h.product == "tahtapilot" => Ok(()),
            _ => Err("server health is not TahtaPilot".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::config::parse_server_urls;
    use crate::net::testserver::{Reply, start};

    async fn server(body: &'static str, status: u16) -> String {
        start(Arc::new(move |_| Reply::json(status, body))).await.0
    }

    #[tokio::test]
    async fn picks_the_first_healthy_and_skips_around() {
        let good = r#"{"ok":true,"product":"tahtapilot","version":"1"}"#;
        let a = server(r#"{"ok":true,"product":"other"}"#, 200).await;
        let b = server(good, 200).await;
        let c = server(good, 503).await;
        let urls = parse_server_urls(&format!("{a},{b},{c}")).unwrap();
        let e = Endpoints::new(urls.clone());
        assert_eq!(e.current(), None);
        assert_eq!(e.select().await.unwrap(), urls[1]);
        assert!(!e.is_preferred());
        assert_eq!(
            e.skip(&urls[1]).await.unwrap_err().0.matches(';').count(),
            1
        );
        assert_eq!(
            e.current(),
            Some(urls[1].clone()),
            "a failed skip keeps the endpoint"
        );
        assert_eq!(e.skip(&urls[0]).await.unwrap(), urls[1]);
    }

    #[tokio::test]
    async fn nothing_healthy() {
        let a = server("{}", 200).await;
        let urls = parse_server_urls(&format!("{a},http://127.0.0.1:9")).unwrap();
        let e = Endpoints::new(urls);
        let err = e.select().await.unwrap_err();
        assert!(err.0.contains("not TahtaPilot"), "{err}");
        assert_eq!(e.current(), None);
    }

    #[tokio::test]
    async fn redirects_are_not_followed() {
        let target = server(r#"{"ok":true,"product":"tahtapilot"}"#, 200).await;
        let redirect = start(Arc::new(move |_| Reply {
            status: 302,
            headers: vec![("Location".into(), format!("{target}/healthz"))],
            body: Vec::new(),
        }))
        .await
        .0;
        let e = Endpoints::new(parse_server_urls(&redirect).unwrap());
        assert!(e.select().await.unwrap_err().0.contains("status 302"));
    }
}
