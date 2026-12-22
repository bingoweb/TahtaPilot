//! What the dashboard asks of a Windows board over its SSH server (ADR 0041,
//! point 5): the same JSON lines `tahtapilot-yonetim` speaks on Pardus.
//!
//! This is the first part of it (W.2): the board tells its state, so the
//! window opens and shows the board alive; every request is answered
//! `desteklenmiyor` until its Windows twin exists (W.3). Nothing is hidden or
//! made up: a verb that is not here says so.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use sysinfo::{Disks, MemoryRefreshKind, Networks, RefreshKind, System};
use tokio::io::{AsyncBufReadExt as _, AsyncRead, AsyncWrite, AsyncWriteExt as _, BufReader};

/// How often the board tells its state by itself, as `tahtapilot-yonetim`.
const EVERY: Duration = Duration::from_secs(3);
/// The longest line a request may be.
const LONGEST_LINE: usize = 1 << 20;

/// Serves until the other end is gone; returns the program's exit status.
pub async fn serve<S>(stream: S) -> u32
where
    S: AsyncRead + AsyncWrite + Send + 'static,
{
    let (from, mut to) = tokio::io::split(stream);
    let mut lines = BufReader::new(from).lines();
    let probe = Arc::new(Mutex::new(Probe::new()));
    let mut tick = tokio::time::interval(EVERY);
    loop {
        tokio::select! {
            _ = tick.tick() => {
                let status = status(&probe).await;
                if say(&mut to, &json!({ "tell": "status", "data": status })).await.is_err() {
                    return 0;
                }
            }
            line = lines.next_line() => match line {
                Ok(Some(line)) => {
                    if let Some(answer) = answer(&line)
                        && say(&mut to, &answer).await.is_err()
                    {
                        return 0;
                    }
                }
                _ => return 0,
            },
        }
    }
}

async fn say<W: AsyncWrite + Unpin>(to: &mut W, value: &Value) -> std::io::Result<()> {
    let mut line = value.to_string();
    line.push('\n');
    to.write_all(line.as_bytes()).await?;
    to.flush().await
}

/// The reply to one request line; none for one that is no request.
fn answer(line: &str) -> Option<Value> {
    if line.len() > LONGEST_LINE {
        return None;
    }
    let asked: Value = serde_json::from_str(line).ok()?;
    // What is typed into a terminal wants no answer unless it has an id: the
    // dashboard numbers its requests, the computer program names its own
    // ("pc-uyandirma") and waits a minute for the answer to that name.
    let id = &asked["id"];
    (id.is_u64() || id.is_string())
        .then(|| json!({ "id": id, "error": "desteklenmiyor", "detail": asked["do"] }))
}

/// What `sysinfo` keeps between two readings. A part it cannot make is
/// left out of the reading, never made up.
struct Probe {
    system: Option<System>,
    networks: Option<Networks>,
    /// Processor time counted the way `/proc/stat` is: all, and idle.
    cpu: [u64; 2],
}

impl Probe {
    fn new() -> Self {
        let refresh = RefreshKind::nothing().with_memory(MemoryRefreshKind::everything());
        Self {
            system: System::new_with_specifics(refresh).ok(),
            networks: Networks::new_with_refreshed_list().ok(),
            cpu: [0, 0],
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a thousand at most, after the percentage is held to 0 to 100"
    )]
    fn read(&mut self) -> Value {
        let mut memory = [0, 0];
        if let Some(system) = &mut self.system {
            system.refresh_cpu_usage();
            system.refresh_memory();
            let busy = f64::from(system.global_cpu_usage()).clamp(0.0, 100.0);
            // A thousand ticks for each reading, as many idle as the processor was.
            self.cpu[0] += 1000;
            self.cpu[1] += (1000.0 - busy * 10.0).round() as u64;
            memory = [system.total_memory(), system.available_memory()];
        }
        let mut net = [0_u64, 0];
        if let Some(networks) = &mut self.networks {
            networks.refresh(true);
            for (_, data) in &*networks {
                net[0] += data.total_received();
                net[1] += data.total_transmitted();
            }
        }
        json!({
            "cpu": self.cpu,
            "heat": null,
            "memory": memory,
            "disk": system_disk(),
            "up": System::uptime().ok(),
            "net": net,
            "desktop": { "state": "open", "windows": null },
            "job": null,
        })
    }
}

/// Whole and free bytes of the drive Windows is on.
fn system_disk() -> Option<[u64; 2]> {
    let root = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let disks = Disks::new_with_refreshed_list().ok()?;
    let disk = disks.iter().find(|d| {
        let mount = d.mount_point().to_string_lossy();
        mount
            .trim_end_matches(std::path::MAIN_SEPARATOR)
            .eq_ignore_ascii_case(&root)
    })?;
    Some([disk.total_space(), disk.available_space()])
}

async fn status(probe: &Arc<Mutex<Probe>>) -> Value {
    let probe = Arc::clone(probe);
    tokio::task::spawn_blocking(move || {
        probe
            .lock()
            .map_or_else(|e| e.into_inner().read(), |mut p| p.read())
    })
    .await
    .unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_with_an_id_is_answered_that_it_is_not_supported() {
        let said = answer(r#"{"id":7,"do":"files.list","with":{"path":"/"}}"#).unwrap();
        assert_eq!(said["id"], 7);
        assert_eq!(said["error"], "desteklenmiyor");
        assert_eq!(said["detail"], "files.list");
    }

    #[test]
    fn the_computer_programs_named_request_is_answered_too() {
        let said = answer(r#"{"id":"pc-uyandirma","do":"wake.ready","with":{}}"#).unwrap();
        assert_eq!(said["id"], "pc-uyandirma");
        assert_eq!(said["error"], "desteklenmiyor");
    }

    #[test]
    fn what_is_no_request_or_wants_no_answer_gets_none() {
        assert!(answer("not json").is_none());
        assert!(answer(r#"{"do":"term.write","with":{"data":"x"}}"#).is_none());
        assert!(answer(&" ".repeat(LONGEST_LINE + 1)).is_none());
    }

    #[tokio::test]
    async fn the_board_tells_its_state_by_itself_and_answers_a_request() {
        let (mine, theirs) = tokio::io::duplex(1 << 16);
        let serving = tokio::spawn(serve(theirs));
        let (read, mut write) = tokio::io::split(mine);
        let mut lines = BufReader::new(read).lines();
        write
            .write_all(b"{\"id\":1,\"do\":\"system.get\"}\n")
            .await
            .unwrap();
        let mut seen = (false, false);
        while let Some(line) = lines.next_line().await.unwrap() {
            let value: Value = serde_json::from_str(&line).unwrap();
            if value["tell"] == "status" {
                let data = &value["data"];
                assert!(data["memory"][0].as_u64().unwrap() > 0);
                assert!(data["cpu"].is_array() && data["net"].is_array());
                assert_eq!(data["desktop"]["state"], "open");
                seen.0 = true;
            } else if value["id"] == 1 {
                assert_eq!(value["error"], "desteklenmiyor");
                seen.1 = true;
            }
            if seen == (true, true) {
                break;
            }
        }
        assert_eq!(seen, (true, true));
        drop(write);
        drop(lines);
        assert_eq!(serving.await.unwrap(), 0);
    }
}
