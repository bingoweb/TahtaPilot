//! The socket to the desktop agent (`tahtapilot-masaustu`, Step 5.5): NDJSON
//! over a Unix socket, one agent at a time (docs/PROTOCOL.md §13). The peer
//! must be the active local X11 session's user ([`crate::session`]);
//! the socket file is 0666 on purpose, the peer check is the gate.
#![cfg_attr(
    not(unix),
    allow(dead_code, reason = "the agent socket exists on Unix only")
)]

use std::time::Duration;

use tokio::io::{
    AsyncBufRead, AsyncBufReadExt as _, AsyncRead, AsyncReadExt as _, AsyncWrite,
    AsyncWriteExt as _, BufReader,
};
use tokio::sync::mpsc;
pub use tp_protocol::agent::{FromAgent, MAX_AGENT_LINE, MAX_SERVICE_LINE, ToAgent};

/// A write the agent does not take in this time closes the connection.
pub const WRITE_TIMEOUT: Duration = Duration::from_secs(2);

/// What a connection reports to the service loop.
#[derive(Debug)]
pub enum Event {
    /// A connection said hello; `out` reaches it until it closes.
    Connected {
        conn: u64,
        version: String,
        out: mpsc::Sender<ToAgent>,
    },
    Message {
        conn: u64,
        message: FromAgent,
    },
    Closed {
        conn: u64,
    },
}

/// Serves one accepted connection until it closes. The first line must be
/// `hello`; a malformed or oversized line closes the connection, and so does
/// the service dropping its sender (a newer agent replaced this one) or a
/// write the agent does not take within [`WRITE_TIMEOUT`].
pub async fn serve<S>(stream: S, conn: u64, events: mpsc::Sender<Event>)
where
    S: AsyncRead + AsyncWrite + Send + 'static,
{
    let (read, mut write) = tokio::io::split(stream);
    let mut lines = BufReader::new(read);
    let (out, mut outbox) = mpsc::channel::<ToAgent>(64);
    // Until hello the connection keeps its own sender; then only the service
    // holds one, and the writer ends when the service lets go.
    let mut out = Some(out);
    let mut writer = tokio::spawn(async move {
        while let Some(message) = outbox.recv().await {
            let Ok(mut line) = serde_json::to_vec(&message) else {
                continue;
            };
            if line.len() >= MAX_SERVICE_LINE {
                tracing::warn!("agent line too large, dropped");
                continue;
            }
            line.push(b'\n');
            match tokio::time::timeout(WRITE_TIMEOUT, write.write_all(&line)).await {
                Ok(Ok(())) => {}
                _ => return,
            }
        }
    });
    let mut greeted = false;
    loop {
        let read = tokio::select! {
            read = read_line(&mut lines) => read,
            _ = &mut writer => break,
        };
        let message = match read {
            Ok(Some(line)) => match serde_json::from_slice::<FromAgent>(&line) {
                Ok(m) => m,
                Err(e) => {
                    tracing::warn!(err = %e, "agent frame refused");
                    break;
                }
            },
            Ok(None) => break,
            Err(e) => {
                tracing::warn!(err = %e, "agent connection closed");
                break;
            }
        };
        if !greeted {
            let FromAgent::Hello { version } = message else {
                tracing::warn!("agent spoke before hello");
                break;
            };
            if version.is_empty() || version.chars().count() > 64 {
                break;
            }
            greeted = true;
            let out = out.take().expect("the sender waits for hello");
            if events
                .send(Event::Connected { conn, version, out })
                .await
                .is_err()
            {
                break;
            }
            continue;
        }
        if events.send(Event::Message { conn, message }).await.is_err() {
            break;
        }
    }
    writer.abort();
    if greeted {
        let _ = events.send(Event::Closed { conn }).await;
    }
}

/// One line without its newline; `None` at a clean end of stream.
async fn read_line<R: AsyncBufRead + Unpin>(r: &mut R) -> std::io::Result<Option<Vec<u8>>> {
    let mut line = Vec::new();
    let limit = MAX_AGENT_LINE as u64 + 1;
    if (&mut *r).take(limit).read_until(b'\n', &mut line).await? == 0 {
        return Ok(None);
    }
    if line.pop() != Some(b'\n') {
        let (kind, why) = if line.len() >= MAX_AGENT_LINE {
            (std::io::ErrorKind::InvalidData, "line too long")
        } else {
            (std::io::ErrorKind::UnexpectedEof, "partial line")
        };
        return Err(std::io::Error::new(kind, why));
    }
    Ok(Some(line))
}

/// Makes the socket (0666: the peer check is the gate).
///
/// # Errors
/// When the socket cannot be made; the service then stops and systemd
/// restarts it.
#[cfg(unix)]
pub fn bind(path: &std::path::Path) -> std::io::Result<tokio::net::UnixListener> {
    use std::os::unix::fs::PermissionsExt as _;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let listener = tokio::net::UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o666))?;
    Ok(listener)
}

/// How long one answer of loginctl stands for every connection.
const GATE_FRESH: Duration = Duration::from_secs(2);

/// The active session's user, asked at most once per [`GATE_FRESH`] however
/// many connections arrive: a local user flooding the 0666 socket cannot
/// starve the real agent or fork loginctl in a loop.
#[derive(Default)]
struct Gate {
    last: tokio::sync::Mutex<Option<(Result<u32, String>, tokio::time::Instant)>>,
    /// Why others were refused since the last one was let in. The agent of a
    /// login that waits behind the screen asks every second, all day long.
    refused: std::sync::Mutex<std::collections::BTreeSet<String>>,
}

impl Gate {
    async fn allows(&self, peer: u32) -> Result<(), String> {
        let mut last = self.last.lock().await;
        let fresh = last
            .as_ref()
            .is_some_and(|(_, at)| at.elapsed() < GATE_FRESH);
        if !fresh {
            *last = Some((
                crate::session::active_uid().await,
                tokio::time::Instant::now(),
            ));
        }
        match &last.as_ref().expect("just set").0 {
            Ok(uid) if *uid == peer => Ok(()),
            Ok(_) => Err(format!("uid {peer} is not the active session's")),
            Err(e) => Err(e.clone()),
        }
    }

    fn refused(&self) -> std::sync::MutexGuard<'_, std::collections::BTreeSet<String>> {
        self.refused
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Written down once, until somebody is let in again.
    fn refuse(&self, why: String) -> bool {
        self.refused().insert(why)
    }
}

/// Serves agents run by the active local X11 session's user (any local
/// user with `dev`); each peer is checked in its own task.
#[cfg(unix)]
pub async fn accept(listener: tokio::net::UnixListener, dev: bool, events: mpsc::Sender<Event>) {
    let gate = std::sync::Arc::new(Gate::default());
    let mut next = 0u64;
    loop {
        let stream = match listener.accept().await {
            Ok((stream, _)) => stream,
            Err(e) => {
                // Out of descriptors and the like: wait, do not give up.
                tracing::warn!(err = %e, "agent accept failed");
                tokio::time::sleep(Duration::from_secs(1)).await;
                continue;
            }
        };
        next += 1;
        let (conn, gate, events) = (next, gate.clone(), events.clone());
        tokio::spawn(async move {
            let allowed = match stream.peer_cred() {
                Ok(_) if dev => Ok(()),
                Ok(c) => gate.allows(c.uid()).await,
                Err(e) => Err(format!("peer unknown: {e}")),
            };
            match allowed {
                Ok(()) => {
                    gate.refused().clear();
                    serve(stream, conn, events).await;
                }
                Err(e) => {
                    if gate.refuse(e.clone()) {
                        tracing::warn!(err = e, "agent peer refused");
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use tokio::io::duplex;

    use super::*;
    use tp_protocol::agent::LabKind;
    use tp_protocol::v2::ProgramKind;

    fn connect() -> (tokio::io::DuplexStream, mpsc::Receiver<Event>) {
        let (agent, service) = duplex(1 << 20);
        let (tx, rx) = mpsc::channel(16);
        tokio::spawn(serve(service, 7, tx));
        (agent, rx)
    }

    #[test]
    fn a_refusal_is_told_once_until_somebody_is_let_in() {
        let gate = Gate::default();
        let said = ["a", "a", "b", "a", "b"].map(|e| gate.refuse(e.to_owned()));
        assert_eq!(said, [true, false, true, false, false]);
        gate.refused().clear();
        assert!(gate.refuse("a".to_owned()));
    }

    #[tokio::test]
    async fn hello_then_messages_both_ways() {
        let (mut agent, mut events) = connect();
        agent
            .write_all(b"{\"t\":\"hello\",\"version\":\"0.246\"}\n{\"t\":\"done\",\"id\":\"x\",\"ok\":true,\"kind\":\"pdf\"}\n")
            .await
            .unwrap();
        let Some(Event::Connected {
            conn: 7,
            version,
            out,
        }) = events.recv().await
        else {
            panic!("no hello");
        };
        assert_eq!(version, "0.246");
        let Some(Event::Message { message, .. }) = events.recv().await else {
            panic!("no done");
        };
        assert_matches!(
            message,
            FromAgent::Done { id, ok: true, error: None, kind: Some(ProgramKind::Pdf) } if id == "x"
        );
        out.send(ToAgent::LiveStop {}).await.unwrap();
        let mut buf = [0u8; 18];
        agent.read_exact(&mut buf).await.unwrap();
        assert_eq!(&buf, b"{\"t\":\"live-stop\"}\n");
        drop(agent);
        assert_matches!(events.recv().await, Some(Event::Closed { conn: 7 }));
    }

    #[tokio::test]
    async fn closes_when_the_service_lets_go() {
        let (mut agent, mut events) = connect();
        agent
            .write_all(b"{\"t\":\"hello\",\"version\":\"1\"}\n")
            .await
            .unwrap();
        let Some(Event::Connected { out, .. }) = events.recv().await else {
            panic!("no hello");
        };
        drop(out);
        assert_matches!(events.recv().await, Some(Event::Closed { conn: 7 }));
        let mut rest = Vec::new();
        assert_eq!(
            agent.read_to_end(&mut rest).await.unwrap(),
            0,
            "the socket closed"
        );
    }

    #[tokio::test]
    async fn refuses_a_first_line_that_is_not_hello() {
        let (mut agent, mut events) = connect();
        agent
            .write_all(b"{\"t\":\"invite-request\"}\n")
            .await
            .unwrap();
        assert!(events.recv().await.is_none(), "closed without an event");
    }

    #[tokio::test]
    async fn refuses_unknown_fields_and_long_lines() {
        let (mut agent, mut events) = connect();
        agent
            .write_all(b"{\"t\":\"hello\",\"version\":\"1\"}\n{\"t\":\"frame\",\"jpeg\":\"\",\"path\":\"/etc\"}\n")
            .await
            .unwrap();
        assert_matches!(events.recv().await, Some(Event::Connected { .. }));
        assert_matches!(events.recv().await, Some(Event::Closed { .. }));

        let (mut agent, mut events) = connect();
        agent
            .write_all(b"{\"t\":\"hello\",\"version\":\"1\"}\n")
            .await
            .unwrap();
        assert_matches!(events.recv().await, Some(Event::Connected { .. }));
        let long = vec![b'a'; MAX_AGENT_LINE + 10];
        let _ = agent.write_all(&long).await;
        assert_matches!(events.recv().await, Some(Event::Closed { .. }));
    }

    #[test]
    fn lab_and_board_requests_parse() {
        let line = r#"{"t":"lab-shot","id":"i","seq":0,"last":true,"b64":"/9j/"}"#;
        assert_matches!(
            serde_json::from_str(line).unwrap(),
            FromAgent::LabShot {
                seq: 0,
                last: true,
                ..
            }
        );
        let line = r#"{"t":"lab-result","id":"i","ok":false,"error":"capture_failed"}"#;
        assert_matches!(
            serde_json::from_str(line).unwrap(),
            FromAgent::LabResult {
                ok: false,
                error: Some(_),
                data: None,
                ..
            }
        );
        for line in [r#"{"t":"forget-request"}"#, r#"{"t":"release-request"}"#] {
            assert!(serde_json::from_str::<FromAgent>(line).is_ok(), "{line}");
        }
        let facts = r#"{"t":"facts","facts":{"audio":null}}"#;
        let FromAgent::Facts { facts } = serde_json::from_str(facts).unwrap() else {
            panic!("facts");
        };
        assert_eq!(facts, serde_json::json!({"audio": null}));
        assert_eq!(
            serde_json::to_string(&ToAgent::Lab {
                id: "i".into(),
                kind: LabKind::Shot
            })
            .unwrap(),
            r#"{"t":"lab","id":"i","kind":"shot"}"#
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn the_socket_checks_its_peer() {
        let dir = tempfile::tempdir().unwrap();
        for dev in [true, false] {
            let path = dir.path().join(format!("agent-{dev}.sock"));
            let listener = bind(&path).unwrap();
            let (tx, mut events) = mpsc::channel(4);
            let task = tokio::spawn(accept(listener, dev, tx));
            let mut agent = tokio::net::UnixStream::connect(&path).await.unwrap();
            agent
                .write_all(b"{\"t\":\"hello\",\"version\":\"1\"}\n")
                .await
                .unwrap();
            let got = tokio::time::timeout(Duration::from_secs(5), events.recv()).await;
            if dev {
                assert_matches!(
                    got,
                    Ok(Some(Event::Connected { .. })),
                    "dev takes any local user"
                );
            } else {
                // The test runs outside an active X11 seat session.
                assert_matches!(got, Err(_) | Ok(None), "a non-session peer is refused");
            }
            task.abort();
        }
    }

    #[test]
    fn service_lines_match_the_protocol() {
        let line = serde_json::to_string(&ToAgent::Do {
            id: "i".into(),
            intent_type: "file.open".into(),
            args: serde_json::json!({"materialId": "TWF0ZXJpYWxNYXRlcmlhbA"}),
            path: Some("/var/lib/tahtapilot/vault/TWF0ZXJpYWxNYXRlcmlhbA.pdf".into()),
            arriving: None,
        })
        .unwrap();
        assert_eq!(
            line,
            r#"{"t":"do","id":"i","type":"file.open","args":{"materialId":"TWF0ZXJpYWxNYXRlcmlhbA"},"path":"/var/lib/tahtapilot/vault/TWF0ZXJpYWxNYXRlcmlhbA.pdf"}"#
        );
        let welcome = serde_json::to_string(&ToAgent::Welcome {
            version: "1".into(),
            board_name: "Tahta".into(),
            enrolled: true,
        })
        .unwrap();
        assert_eq!(
            welcome,
            r#"{"t":"welcome","version":"1","boardName":"Tahta","enrolled":true}"#
        );
    }
}
