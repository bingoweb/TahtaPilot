//! GitHub tells of a new release (`POST /v1/update/hook`). It only wakes
//! those who then look for themselves: the boards, the mirror and the
//! server's own updater. Nothing else is taken from the message.

use std::sync::{Arc, atomic::Ordering};

use hmac::{Hmac, KeyInit as _, Mac as _};
use hyper::{
    Request, StatusCode,
    body::{Bytes, Incoming},
};
use serde::Deserialize;
use sha2::Sha256;

use crate::{
    App,
    http::{self, Reply, error, one},
    unix_ms,
};

const BODY: usize = 1 << 20;

#[derive(Deserialize)]
struct News {
    action: String,
    release: Release,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

impl News {
    fn is_release(&self) -> bool {
        let tag = self.release.tag_name.strip_prefix('v');
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        ["published", "released", "edited"].contains(&self.action.as_str())
            && tag
                .and_then(|v| v.split_once('.'))
                .is_some_and(|(a, b)| digits(a) && digits(b) && b.len() == 3)
    }
}

/// Whether GitHub signed `body` with the shared secret.
fn is_signed(secret: &str, signature: &str, body: &[u8]) -> bool {
    let Some(hex) = signature.strip_prefix("sha256=").filter(|h| h.len() == 64) else {
        return false;
    };
    let given: Option<Vec<u8>> = (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok())
        .collect();
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(body);
    given.is_some_and(|given| mac.verify_slice(&given).is_ok())
}

pub async fn hear(app: &Arc<App>, req: &mut Request<Incoming>) -> Reply {
    let secret = &app.config.hook_secret;
    if secret.is_empty() {
        return Err(http::not_found());
    }
    if !app.limits.hook.allow(req.headers()) {
        return Err(http::rate_limited());
    }
    let body = http::read(req, BODY).await?;
    let signature = one(req.headers(), "x-hub-signature-256").unwrap_or_default();
    if !is_signed(secret, signature, &body) {
        return Err(error(StatusCode::UNAUTHORIZED, "bad_signature"));
    }
    let event = one(req.headers(), "x-github-event").unwrap_or_default();
    if event == "release"
        && let Ok(news) = serde_json::from_slice::<News>(&body)
        && news.is_release()
    {
        // Grows with every release, also when two come in one millisecond.
        let newer = |before: i64| Some(unix_ms().max(before + 1));
        let _ = app
            .update_signal
            .try_update(Ordering::Relaxed, Ordering::Relaxed, newer);
        app.mirror.outdated();
        app.bells.ring_all();
        if let Err(e) = tokio::fs::write(&app.config.wake_file, "").await {
            eprintln!("{}: {e}", app.config.wake_file.display());
        }
        eprintln!("release {} {}", news.release.tag_name, news.action);
    }
    let mut r = http::bytes(StatusCode::NO_CONTENT, Bytes::new());
    http::set_cache(&mut r, "no-store");
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_github_is_believed() {
        // The example in GitHub's documentation.
        let (secret, body) = ("It's a Secret to Everybody", b"Hello, World!");
        let good = "sha256=757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17";
        assert!(is_signed(secret, good, body));
        assert!(!is_signed(secret, good, b"Hello, World?"));
        assert!(!is_signed("another", good, body));
        for bad in ["", "sha256=", &good[7..], &good[..70], "sha256=+57107ea"] {
            assert!(!is_signed(secret, bad, body), "{bad}");
        }
    }

    #[test]
    fn only_a_release_wakes_the_boards() {
        let news = |action: &str, tag: &str| News {
            action: action.to_owned(),
            release: Release {
                tag_name: tag.to_owned(),
            },
        };
        assert!(news("published", "v0.361").is_release());
        assert!(news("edited", "v12.000").is_release());
        for (action, tag) in [
            ("deleted", "v0.361"),
            ("published", "0.361"),
            ("published", "v0.36"),
            ("published", "v0.361-beta"),
        ] {
            assert!(!news(action, tag).is_release(), "{action} {tag}");
        }
    }
}
