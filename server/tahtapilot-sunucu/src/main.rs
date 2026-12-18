use tahtapilot_sunucu::{Config, serve};
use tokio::net::TcpListener;

/// Where the updater puts the release's phone app and lab page.
const WEB_DIR: &str = "/opt/tahtapilot-server/current/web";

fn env_or(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_owned())
}

/// `owner/repository`, and nothing that could lead elsewhere in an address.
fn valid_repository(name: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p != "."
            && p != ".."
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
    };
    name.split_once('/')
        .is_some_and(|(o, r)| part(o) && part(r))
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let origin = env_or("TP_ORIGIN", "http://127.0.0.1:8080")
        .parse()
        .map_err(|e| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("TP_ORIGIN: {e}"))
        })?;
    let db: std::path::PathBuf = env_or("TP_DB", "/var/lib/tahtapilot-server/server.db").into();
    // The Go server's own key, next to its database (internal/server/keys.go):
    // the board already trusts it.
    let server_key = db.with_file_name("server_key.json");
    let repository = env_or("TP_UPDATE_REPO", "bingoweb/tahtapilot-releases");
    if !valid_repository(&repository) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "TP_UPDATE_REPO must be owner/repository",
        ));
    }
    let config = Config {
        origin,
        db,
        server_key,
        web: env_or("TP_WEB_DIR", WEB_DIR).into(),
        releases: format!("https://github.com/{repository}/releases"),
        lab_token: std::env::var("TP_LAB_TOKEN").unwrap_or_default(),
    };
    let listen = env_or("TP_FRONT_LISTEN", "127.0.0.1:8090");
    let listener = TcpListener::bind(&listen).await?;
    eprintln!(
        "tahtapilot-sunucu listening on {listen}, origin {}",
        config.origin
    );
    serve(listener, config).await
}

#[cfg(test)]
mod tests {
    use super::valid_repository;

    #[test]
    fn only_a_repository_name_goes_into_the_address() {
        assert!(valid_repository("bingoweb/tahtapilot-releases"));
        for name in ["", "a", "a/", "/b", "a/..", "./b", "a/b/c", "a/b?c", "a/b#"] {
            assert!(!valid_repository(name), "{name}");
        }
    }
}
