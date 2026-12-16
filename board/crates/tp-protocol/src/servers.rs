//! `TP_SERVER_URLS` (Go: `config.ParseServerURLs`), shared by the board
//! service and the updater.

use std::net::IpAddr;

use url::Url;

/// A comma-separated, priority-ordered endpoint list: https only, plain http
/// only for loopback hosts in development; no path, query or credentials.
///
/// # Errors
/// A message naming the bad entry.
pub fn parse_server_urls(raw: &str) -> Result<Vec<Url>, String> {
    let mut out = Vec::new();
    for part in raw.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let trimmed = part.trim_end_matches('/');
        let url = Url::parse(trimmed)
            .ok()
            .filter(|u| u.host_str().is_some_and(|h| !h.is_empty()))
            .ok_or_else(|| format!("TP_SERVER_URLS: invalid url {part:?}"))?;
        if url.path() != "/"
            || url.query().is_some()
            || url.fragment().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(format!(
                "TP_SERVER_URLS: {part:?} must not contain a path or query"
            ));
        }
        match url.scheme() {
            "https" => {}
            "http" if is_loopback(&url) => {}
            "http" => return Err(format!("TP_SERVER_URLS: {part:?} must use https")),
            _ => return Err(format!("TP_SERVER_URLS: unsupported scheme in {part:?}")),
        }
        out.push(url);
    }
    if out.is_empty() {
        return Err("TP_SERVER_URLS: at least one url required".to_owned());
    }
    Ok(out)
}

fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(d)) => d == "localhost",
        Some(url::Host::Ipv4(ip)) => IpAddr::V4(ip).is_loopback(),
        Some(url::Host::Ipv6(ip)) => IpAddr::V6(ip).is_loopback(),
        None => false,
    }
}
