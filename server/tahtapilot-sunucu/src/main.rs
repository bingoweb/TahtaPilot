use tahtapilot_sunucu::{Config, serve};
use tokio::net::TcpListener;

fn env_or(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_owned())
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
    let config = Config {
        origin,
        db,
        server_key,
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
