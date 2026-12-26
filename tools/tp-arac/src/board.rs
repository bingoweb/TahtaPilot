//! The real board, asked the way the computer program asks it, and over a
//! second connection of its own. Only what changes nothing is sent.

mod truth;

use std::{
    io::{BufRead as _, BufReader, Write as _},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{Done, Failure};

const PROGRAM: &str = "exec /opt/tahtapilot/bin/tahtapilot-yonetim";
/// The longest any question here may take.
const LONGEST: Duration = Duration::from_secs(100);

pub fn run(what: &str) -> Done {
    match what {
        "dogru" => truth::run(),
        _ => Err(Failure::new(format!("tahta {what}: böyle bir iş yok"))),
    }
}

fn ssh(command: &str) -> Command {
    let mut ssh = Command::new("ssh");
    ssh.args(["-o", "BatchMode=yes", "-o", "ConnectTimeout=10"])
        // A way that is cut ends it, too.
        .args(["-o", "ServerAliveInterval=10", "tahta", command])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    ssh
}

/// What a script prints there.
fn shell(script: &str) -> Result<String, Failure> {
    let mut child = ssh("timeout 60 sh -s").spawn()?;
    if let Some(mut input) = child.stdin.take() {
        input.write_all(script.replace('\r', "").as_bytes())?;
    }
    let out = child.wait_with_output()?;
    if !out.status.success() {
        return Err(Failure::new(format!("tahta: {}", out.status)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// What the board's program said, and when it came.
struct Told {
    at: Instant,
    said: Value,
}

/// The board's program at the other end, as the computer program has it.
struct Board {
    child: Child,
    input: Option<ChildStdin>,
    lines: Receiver<Told>,
    asked: u64,
    /// The status told so far, the newest last.
    status: Vec<Told>,
}

impl Board {
    fn open() -> Result<Self, Failure> {
        let mut child = ssh(PROGRAM).spawn()?;
        let input = child.stdin.take();
        let output = child.stdout.take().ok_or_else(|| Failure::new("ssh"))?;
        let (sender, lines) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                let at = Instant::now();
                if let Ok(said) = serde_json::from_str(&line)
                    && sender.send(Told { at, said }).is_err()
                {
                    return;
                }
            }
        });
        Ok(Self {
            child,
            input,
            lines,
            asked: 0,
            status: Vec::new(),
        })
    }

    /// The next line; a status is kept as well.
    fn next(&mut self) -> Result<Value, Failure> {
        let told = self
            .lines
            .recv_timeout(LONGEST)
            .map_err(|_| Failure::new("Tahta yanıt vermiyor."))?;
        let said = told.said.clone();
        if told.said["tell"] == "status" {
            self.status.push(told);
        }
        Ok(said)
    }

    fn ask(&mut self, what: &str, with: &Value) -> Result<Value, Failure> {
        self.asked += 1;
        let line = json!({ "id": self.asked, "do": what, "with": with });
        let input = self.input.as_mut().ok_or_else(|| Failure::new("ssh"))?;
        writeln!(input, "{line}")?;
        input.flush()?;
        loop {
            let mut said = self.next()?;
            if said["id"] == self.asked {
                if said["error"].is_string() {
                    return Err(Failure::new(format!("{what}: {said}")));
                }
                return Ok(said["ok"].take());
            }
        }
    }

    /// The status that comes after this moment; one that waits here is older.
    fn fresh(&mut self) -> Result<Value, Failure> {
        let since = Instant::now();
        loop {
            self.next()?;
            if let Some(last) = self.status.last().filter(|s| s.at > since) {
                return Ok(last.said["data"].clone());
            }
        }
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        // Its input ends, so it ends.
        self.input = None;
        for _ in 0..30 {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
