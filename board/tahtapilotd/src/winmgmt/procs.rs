//! What runs on a Windows board, and ending one (the page "İşlemler").

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind, Users};

use super::{Answer, Failure, shell};
use crate::winroot::system32;

/// What ends no process by this program: Windows or the board needs it.
const KEPT: [&str; 12] = [
    "system",
    "registry",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "winlogon.exe",
    "svchost.exe",
    "tahtapilotd.exe",
    "tahtapilot-ekran.exe",
    "memory compression",
];

/// What stays between two answers: the page works out how busy each process
/// was from the processor time they carry.
pub struct Watch {
    system: Mutex<Option<System>>,
    began: Instant,
}

impl Watch {
    pub fn new() -> Self {
        Self {
            system: Mutex::new(System::new().ok()),
            began: Instant::now(),
        }
    }

    fn refresh(&self) -> Option<(Vec<Row>, u64)> {
        let mut held = self
            .system
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let system = held.as_mut()?;
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .with_cmd(UpdateKind::OnlyIfNotSet)
                .with_user(UpdateKind::OnlyIfNotSet),
        );
        let users = Users::new_with_refreshed_list().ok();
        let rows = system
            .processes()
            .values()
            .map(|p| {
                let command: String = p
                    .cmd()
                    .iter()
                    .map(|a| a.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(" ");
                let user = p.user_id().map_or_else(String::new, |id| {
                    let sid = id.to_string();
                    well_known(&sid).map_or_else(
                        || {
                            users
                                .as_ref()
                                .and_then(|u| u.get_user_by_id(id))
                                .map_or(sid.clone(), |u| u.name().to_owned())
                        },
                        str::to_owned,
                    )
                });
                Row {
                    pid: p.pid().as_u32(),
                    parent: p.parent().map_or(0, Pid::as_u32),
                    name: p.name().to_string_lossy().into_owned(),
                    command: command.chars().take(600).collect(),
                    user,
                    running: format!("{:?}", p.status()).starts_with("Run"),
                    used: p.accumulated_cpu_time(),
                    memory: p.memory(),
                    start: p.start_time(),
                }
            })
            .collect();
        // Every core counts as one more of the time that has gone by, in
        // thousandths of a second, as the processes' own time does.
        let cores = u64::try_from(system.cpus().len().max(1)).unwrap_or(1);
        let gone = u64::try_from(self.began.elapsed().as_millis()).unwrap_or(u64::MAX);
        Some((rows, gone.saturating_mul(cores)))
    }
}

struct Row {
    pid: u32,
    parent: u32,
    name: String,
    command: String,
    user: String,
    running: bool,
    used: u64,
    memory: u64,
    start: u64,
}

fn well_known(sid: &str) -> Option<&'static str> {
    match sid {
        "S-1-5-18" => Some("SYSTEM"),
        "S-1-5-19" => Some("LOCAL SERVICE"),
        "S-1-5-20" => Some("NETWORK SERVICE"),
        _ => None,
    }
}

pub async fn answer(watch: &std::sync::Arc<Watch>, what: &str, with: &Value) -> Answer {
    match what {
        "list" => {
            let watch = std::sync::Arc::clone(watch);
            let read = tokio::task::spawn_blocking(move || watch.refresh())
                .await
                .map_err(|e| Failure::new("program", e.to_string()))?;
            let (rows, total) = read.ok_or_else(|| Failure::new("program", "process list"))?;
            Ok(list(&rows, total))
        }
        "end" | "nice" => {
            let pid = number(with)?;
            let start = with["start"]
                .as_u64()
                .ok_or_else(|| Failure::wrong("start"))?;
            let watch = std::sync::Arc::clone(watch);
            let one = tokio::task::spawn_blocking(move || watch.find(pid, start))
                .await
                .map_err(|e| Failure::new("program", e.to_string()))??;
            if what == "end" {
                end(pid, &one, with["force"].as_bool().unwrap_or(false)).await
            } else {
                let nice = with["nice"].as_i64().filter(|n| (-20..=19).contains(n));
                priority(pid, nice.ok_or_else(|| Failure::wrong("nice"))?).await
            }
        }
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

fn list(rows: &[Row], total: u64) -> Value {
    let rows: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({
                "pid": r.pid,
                "parent": r.parent,
                "name": r.name,
                "state": if r.running { "R" } else { "S" },
                "user": r.user,
                "used": r.used,
                "memory": r.memory,
                "nice": 0,
                "start": r.start,
                // Windows' own, with no program behind them.
                "system": r.command.is_empty(),
                "command": r.command,
            })
        })
        .collect();
    json!({ "total": total, "rows": rows })
}

impl Watch {
    /// The one that was shown: its number may belong to another by now.
    fn find(&self, pid: u32, start: u64) -> Result<String, Failure> {
        let mut held = self
            .system
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let system = held
            .as_mut()
            .ok_or_else(|| Failure::new("program", "process list"))?;
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[Pid::from_u32(pid)]),
            true,
            ProcessRefreshKind::nothing(),
        );
        let process = system
            .process(Pid::from_u32(pid))
            .filter(|p| p.start_time() == start)
            .ok_or_else(|| Failure::new("yok", pid.to_string()))?;
        Ok(process.name().to_string_lossy().into_owned())
    }
}

fn number(with: &Value) -> Result<u32, Failure> {
    with["pid"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| *n > 4)
        .ok_or_else(|| Failure::wrong("pid"))
}

/// Never windows itself, this program, or its connection.
fn kept(pid: u32, name: &str) -> Result<(), Failure> {
    let lower = name.to_lowercase();
    if pid == std::process::id() || KEPT.contains(&lower.as_str()) {
        return Err(Failure::new("gerekli", name));
    }
    Ok(())
}

async fn end(pid: u32, name: &str, force: bool) -> Answer {
    kept(pid, name)?;
    let arg = pid.to_string();
    let mut taskkill = tokio::process::Command::new(system32("taskkill.exe"));
    taskkill.args(["/PID", &arg]);
    if force {
        taskkill.arg("/F");
    }
    let out = tokio::time::timeout(Duration::from_secs(20), taskkill.output())
        .await
        .map_err(|_| Failure::new("gecikti", name))?
        .map_err(|e| Failure::new("olmadi", e.to_string()))?;
    if out.status.success() {
        return Ok(Value::Null);
    }
    let said = String::from_utf8_lossy(&out.stdout);
    let last = said.lines().rev().find(|l| !l.trim().is_empty());
    Err(Failure::new("olmadi", last.unwrap_or(name).trim()))
}

/// Linux's -20 to 19, as the priority classes Windows has.
const fn class(nice: i64) -> &'static str {
    match nice {
        ..=-11 => "RealTime",
        -10..=-6 => "High",
        -5..=-1 => "AboveNormal",
        0..=4 => "Normal",
        5..=11 => "BelowNormal",
        _ => "Idle",
    }
}

async fn priority(pid: u32, nice: i64) -> Answer {
    // Real time can lock a board: it is never given from here.
    let class = if class(nice) == "RealTime" {
        "High"
    } else {
        class(nice)
    };
    let script = format!("(Get-Process -Id {pid}).PriorityClass = '{class}'");
    shell::run(&script, Duration::from_secs(20)).await?;
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[tokio::test]
    async fn the_list_has_this_program_and_a_total_that_grows() {
        let watch = Arc::new(Watch::new());
        let first = answer(&watch, "list", &Value::Null).await.unwrap();
        tokio::time::sleep(Duration::from_millis(60)).await;
        let second = answer(&watch, "list", &Value::Null).await.unwrap();
        assert!(second["total"].as_u64() > first["total"].as_u64());
        let me = u64::from(std::process::id());
        let row = second["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["pid"] == me)
            .unwrap();
        assert!(row["memory"].as_u64().unwrap() > 0);
        assert_ne!(row["name"].as_str().unwrap(), "");
        assert_eq!(row["system"], false);
        assert!(row["user"].as_str().is_some());
    }

    #[tokio::test]
    async fn a_child_is_ended_by_its_number_and_start_and_windows_is_kept() {
        let watch = Arc::new(Watch::new());
        let mut child = tokio::process::Command::new("ping.exe")
            .args(["-n", "300", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id().unwrap();
        let all = answer(&watch, "list", &Value::Null).await.unwrap();
        let start = all["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["pid"] == pid)
            .unwrap()["start"]
            .clone();
        // Another start is another process.
        let wrong = json!({ "pid": pid, "start": 1, "force": true });
        assert_eq!(answer(&watch, "end", &wrong).await.unwrap_err().code, "yok");
        let with = json!({ "pid": pid, "start": start, "force": true });
        answer(&watch, "end", &with).await.unwrap();
        let status = tokio::time::timeout(Duration::from_secs(10), child.wait()).await;
        assert!(status.is_ok());
        // This very program is not ended.
        let me = std::process::id();
        let own = watch.find(me, watch_start(&all, me)).unwrap();
        assert_eq!(kept(me, &own).unwrap_err().code, "gerekli");
        assert_eq!(kept(9999, "csrss.exe").unwrap_err().code, "gerekli");
        assert!(kept(9999, "notepad.exe").is_ok());
        assert_eq!(
            answer(&watch, "end", &json!({ "pid": 4, "start": 0 }))
                .await
                .unwrap_err()
                .code,
            "istek"
        );
    }

    fn watch_start(all: &Value, pid: u32) -> u64 {
        all["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["pid"] == pid)
            .unwrap()["start"]
            .as_u64()
            .unwrap()
    }

    #[test]
    fn linuxs_priority_numbers_become_windows_classes() {
        assert_eq!(class(0), "Normal");
        assert_eq!(class(10), "BelowNormal");
        assert_eq!(class(19), "Idle");
        assert_eq!(class(-8), "High");
        assert_eq!(class(-2), "AboveNormal");
    }
}
