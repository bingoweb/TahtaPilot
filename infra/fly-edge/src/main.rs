use hyper::Uri;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let origin: Uri = std::env::var("TP_ORIGIN")
        .unwrap_or_else(|_| "https://tahtapilot.taylansoylu.tech".into())
        .parse()
        .map_err(|e| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("TP_ORIGIN: {e}"))
        })?;
    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());
    let listener = TcpListener::bind(format!("0.0.0.0:{port}")).await?;
    eprintln!("tahtapilot-fly-edge listening on :{port}, origin {origin}");
    tahtapilot_fly_edge::serve(listener, origin).await
}
