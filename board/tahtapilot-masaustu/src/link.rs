//! The line connection to `tahtapilotd` (docs/PROTOCOL.md §13): `hello`
//! first, then one JSON object per line each way.

use tokio::io::{
    AsyncBufReadExt as _, AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _, BufReader,
};
use tokio::sync::mpsc;
use tp_protocol::agent::{FromAgent, MAX_AGENT_LINE, MAX_SERVICE_LINE, ToAgent};

/// Carries lines until either side ends: `out` to the service (after
/// `hello {version}`), the service's lines to `inbox`. Returns when the
/// service closes the connection or a line breaks the protocol.
pub async fn carry<R, W>(
    read: R,
    mut write: W,
    version: &str,
    mut out: mpsc::Receiver<FromAgent>,
    inbox: mpsc::Sender<ToAgent>,
) where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let hello = FromAgent::Hello {
        version: version.to_owned(),
    };
    if write_line(&mut write, &hello).await.is_err() {
        return;
    }
    let mut lines = BufReader::new(read);
    let writer = async {
        while let Some(message) = out.recv().await {
            if write_line(&mut write, &message).await.is_err() {
                return;
            }
        }
    };
    let reader = async {
        loop {
            let mut line = Vec::new();
            let limit = MAX_SERVICE_LINE as u64 + 1;
            match (&mut lines).take(limit).read_until(b'\n', &mut line).await {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
            if line.pop() != Some(b'\n') {
                tracing::warn!("service line too long or cut");
                return;
            }
            match serde_json::from_slice::<ToAgent>(&line) {
                Ok(message) => {
                    if inbox.send(message).await.is_err() {
                        return;
                    }
                }
                // A newer service may send what this agent does not know.
                Err(e) => tracing::warn!(err = %e, "service line skipped"),
            }
        }
    };
    tokio::select! {
        () = writer => {}
        () = reader => {}
    }
}

async fn write_line<W: AsyncWrite + Unpin>(
    write: &mut W,
    message: &FromAgent,
) -> std::io::Result<()> {
    let mut line = serde_json::to_vec(message).map_err(std::io::Error::other)?;
    if line.len() >= MAX_AGENT_LINE {
        tracing::warn!("agent line too large, dropped");
        return Ok(());
    }
    line.push(b'\n');
    write.write_all(&line).await?;
    write.flush().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hello_goes_first_and_lines_flow_both_ways() {
        let (agent_end, service_end) = tokio::io::duplex(4096);
        let (read, write) = tokio::io::split(agent_end);
        let (out_tx, out_rx) = mpsc::channel(4);
        let (in_tx, mut in_rx) = mpsc::channel(4);
        let task = tokio::spawn(async move { carry(read, write, "0.300", out_rx, in_tx).await });
        let (service_read, mut service_write) = tokio::io::split(service_end);
        let mut service_lines = BufReader::new(service_read).lines();
        assert_eq!(
            service_lines.next_line().await.unwrap().unwrap(),
            r#"{"t":"hello","version":"0.300"}"#
        );
        out_tx.send(FromAgent::InviteRequest {}).await.unwrap();
        assert_eq!(
            service_lines.next_line().await.unwrap().unwrap(),
            r#"{"t":"invite-request"}"#
        );
        service_write
            .write_all(b"{\"t\":\"unknown-later\"}\n{\"t\":\"live-stop\"}\n")
            .await
            .unwrap();
        assert_eq!(in_rx.recv().await, Some(ToAgent::LiveStop {}));
        drop(service_write);
        drop(service_lines);
        tokio::time::timeout(std::time::Duration::from_secs(1), task)
            .await
            .unwrap()
            .unwrap();
    }

    #[tokio::test]
    async fn an_overlong_service_line_ends_the_connection() {
        let (agent_end, service_end) = tokio::io::duplex(MAX_SERVICE_LINE * 2);
        let (read, write) = tokio::io::split(agent_end);
        let (_out_tx, out_rx) = mpsc::channel(4);
        let (in_tx, mut in_rx) = mpsc::channel(4);
        let task = tokio::spawn(async move { carry(read, write, "1", out_rx, in_tx).await });
        let (_service_read, mut service_write) = tokio::io::split(service_end);
        let mut long = vec![b'a'; MAX_SERVICE_LINE + 10];
        long.push(b'\n');
        service_write.write_all(&long).await.unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(1), task)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(in_rx.recv().await, None);
    }

    #[tokio::test]
    async fn an_overlong_agent_line_is_dropped() {
        let mut sink = Vec::new();
        let huge = FromAgent::Frame {
            jpeg: "a".repeat(MAX_AGENT_LINE),
        };
        write_line(&mut sink, &huge).await.unwrap();
        assert_eq!(sink, b"");
        write_line(&mut sink, &FromAgent::ForgetRequest {})
            .await
            .unwrap();
        assert_eq!(sink, b"{\"t\":\"forget-request\"}\n");
    }
}
