//! Changing the firewall of a Windows board: on or off, and single ports.
//! What the board asks for itself is never blocked. A change goes back by
//! itself unless the page, still connected, keeps it (ADR 0048).

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use reqwest::Url;
use serde_json::Value;

use super::{Answer, Failure, cache, more, shell, trial};

const NAME: &str = "duvar";
/// Long enough for the change and one answer of the page over the new rules.
const SECONDS: u32 = 90;
const WITHIN: Duration = Duration::from_secs(60);
const PROFILES: [&str; 3] = ["Domain", "Private", "Public"];
const INBOUND: [&str; 3] = ["Allow", "Block", "NotConfigured"];
const ENABLED: [&str; 3] = ["True", "False", "NotConfigured"];

static HOME: OnceLock<(PathBuf, Vec<Url>)> = OnceLock::new();
static CHANGE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
/// The last change asked for nothing: its keep has nothing to say no to.
static NOTHING: AtomicBool = AtomicBool::new(false);

/// Where the way back is kept, and the servers that must stay reachable.
pub(crate) fn start(state_dir: &std::path::Path, servers: &[Url]) {
    let _ = HOME.set((state_dir.to_owned(), servers.to_vec()));
    trial::on_start(state_dir, NAME);
}

pub(super) async fn waiting() -> bool {
    let Some((dir, _)) = HOME.get() else {
        return false;
    };
    if !trial::left_over(dir, NAME) {
        return false;
    }
    // Asked without the lock, so that a look never holds up an answer. While
    // a change is being made it waits, whatever is there.
    if trial::stale(dir, NAME).await
        && let Ok(_one) = CHANGE.try_lock()
    {
        return trial::waiting(dir, NAME).await;
    }
    trial::left_over(dir, NAME)
}

pub(super) async fn answer(verb: &str, with: &Value) -> Answer {
    let Some((dir, servers)) = HOME.get() else {
        return Err(Failure::new("program", "durum klasörü yok"));
    };
    let _one = CHANGE.lock().await;
    match verb {
        "set" => {
            if trial::waiting(dir, NAME).await {
                return Err(Failure::new("mesgul", ""));
            }
            NOTHING.store(false, Ordering::SeqCst);
            let state = shell::json(STATE, WITHIN).await?;
            let rows = if with["on"] == true && !all_off(&state) {
                cache::forget("wall");
                more::answer("wall", "get").await?["rows"].take()
            } else {
                Value::Null
            };
            let (change, way_back) = plan(with, &state, &rows)?;
            if change.is_empty() {
                NOTHING.store(true, Ordering::SeqCst);
                return Ok(Value::Null);
            }
            if way_back {
                trial::lay(dir, NAME, &undo(&state), SECONDS).await?;
            }
            let done = shell::run(&change, WITHIN).await;
            cache::forget("wall");
            if let Err(e) = done {
                if way_back {
                    trial::back(dir, NAME).await?;
                }
                return Err(e);
            }
            Ok(Value::Null)
        }
        "keep" => {
            if !trial::left_over(dir, NAME) {
                return if NOTHING.swap(false, Ordering::SeqCst) {
                    Ok(Value::Null)
                } else {
                    Err(Failure::new("duvar-geri-dondu", ""))
                };
            }
            // That this was asked shows that the connection lives; a new one
            // must be possible too.
            if !reached(servers).await {
                trial::back(dir, NAME).await?;
                cache::forget("wall");
                return Err(Failure::new("duvar-ulasmaz", ""));
            }
            let kept = trial::keep(dir, NAME).await;
            cache::forget("wall");
            match kept {
                Err(e) if e.code == "geri-dondu" => Err(Failure::new("duvar-geri-dondu", "")),
                other => other.map(|()| Value::Null),
            }
        }
        _ => Err(Failure::new("bilinmiyor", verb)),
    }
}

/// The script of a `set`, and whether it must be able to go back: a firewall
/// that is switched off cannot cut the board off.
fn plan(with: &Value, state: &Value, rows: &Value) -> Result<(String, bool), Failure> {
    let on = with["on"].as_bool().ok_or_else(|| Failure::wrong("on"))?;
    if !on {
        return Ok((OFF.to_owned(), false));
    }
    if all_off(state) {
        return Ok((format!("{}{ON}", needed()), true));
    }
    let changed = ports(&changes(rows, with)?);
    if changed.is_empty() {
        return Ok((changed, true));
    }
    Ok((format!("{}{changed}", needed()), true))
}

/// The addresses of the network (DHCP) are let in by rules of our own too:
/// Windows' own may have been switched off on a board.
fn needed() -> String {
    rule("udp", 68, true) + &rule("udp", 546, true)
}

/// Whether one of the servers answers a new connection, through the same
/// proxy as the service's own.
pub(super) async fn reached(servers: &[Url]) -> bool {
    let client = crate::net::client(Duration::from_secs(10));
    let any = async {
        for url in servers {
            // Any answer at all is an answer.
            if client.get(url.clone()).send().await.is_ok() {
                return true;
            }
        }
        false
    };
    tokio::time::timeout(Duration::from_secs(20), any)
        .await
        .unwrap_or(false)
}

fn all_off(state: &Value) -> bool {
    let profiles = state["profiles"].as_array();
    profiles.is_some_and(|all| all.iter().all(|p| p["enabled"] == "False"))
}

/// The ports whose answer differs from what the page wants open: `(kind,
/// port, let in)`. What the board needs is not touched.
fn changes(rows: &Value, with: &Value) -> Result<Vec<(&'static str, u64, bool)>, Failure> {
    let mut wanted = Vec::new();
    for kind in ["tcp", "udp"] {
        let ports = with[kind].as_array().ok_or_else(|| Failure::wrong(kind))?;
        for port in ports {
            let port = port.as_u64().filter(|p| (1..=65535).contains(p));
            wanted.push((kind, port.ok_or_else(|| Failure::wrong(kind))?));
        }
    }
    let mut all = Vec::new();
    for row in rows.as_array().into_iter().flatten() {
        let kind = match row["kind"].as_str() {
            Some("tcp") => "tcp",
            Some("udp") => "udp",
            _ => continue,
        };
        let Some(port) = row["port"].as_u64() else {
            continue;
        };
        if row["far"] != true || row["needed"] == true {
            continue;
        }
        let want = wanted.contains(&(kind, port));
        if (row["open"] == true) != want {
            all.push((kind, port, want));
        }
    }
    Ok(all)
}

/// One rule of ours for a port, replacing what we said of it before.
fn rule(kind: &str, port: u64, allow: bool) -> String {
    let action = if allow { "Allow" } else { "Block" };
    let name = format!("TahtaPilot {kind} {port}");
    format!(
        "Get-NetFirewallRule -Group 'TahtaPilot' -ErrorAction SilentlyContinue | Where-Object {{ $_.DisplayName -eq '{name}' }} | Remove-NetFirewallRule\n\
         [void](New-NetFirewallRule -DisplayName '{name}' -Group 'TahtaPilot' -Direction Inbound -Protocol {kind} -LocalPort {port} -Action {action} -Profile Any)\n"
    )
}

fn ports(changes: &[(&str, u64, bool)]) -> String {
    changes
        .iter()
        .map(|&(kind, port, allow)| rule(kind, port, allow))
        .collect()
}

/// The firewall as it is now, written as the script that makes it so again.
fn undo(state: &Value) -> String {
    let mut script = String::new();
    for p in state["profiles"].as_array().into_iter().flatten() {
        let name = PROFILES.iter().find(|n| p["name"] == **n);
        let inbound = INBOUND.iter().find(|n| p["inbound"] == **n);
        let enabled = ENABLED.iter().find(|n| p["enabled"] == **n);
        if let (Some(name), Some(inbound), Some(on)) = (name, inbound, enabled) {
            let _ = writeln!(
                script,
                "Set-NetFirewallProfile -Profile {name} -Enabled {on} -DefaultInboundAction {inbound}"
            );
        }
    }
    script.push_str(
        "Get-NetFirewallRule -Group 'TahtaPilot' -ErrorAction SilentlyContinue | Remove-NetFirewallRule\n",
    );
    for r in state["rules"].as_array().into_iter().flatten() {
        let kind = match r["kind"].as_str() {
            Some("tcp") => "tcp",
            Some("udp") => "udp",
            _ => continue,
        };
        if let Some(port) = r["port"].as_u64() {
            script.push_str(&rule(kind, port, r["allow"] == true));
        }
    }
    script
}

const STATE: &str = r"
$profiles = @(Get-NetFirewallProfile | ForEach-Object {
  @{ name = [string]$_.Name; enabled = [string]$_.Enabled; inbound = [string]$_.DefaultInboundAction }
})
$rules = @(Get-NetFirewallRule -Group 'TahtaPilot' -ErrorAction SilentlyContinue | ForEach-Object {
  $port = $_ | Get-NetFirewallPortFilter
  @{ kind = ([string]$port.Protocol).ToLower(); port = [int][string]$port.LocalPort; allow = ([string]$_.Action -eq 'Allow') }
})
ConvertTo-Json -InputObject @{ profiles = $profiles; rules = $rules } -Depth 4 -Compress
";

const ON: &str = "Set-NetFirewallProfile -Profile Domain,Private,Public -Enabled True -DefaultInboundAction Block";

const OFF: &str = r"
Set-NetFirewallProfile -Profile Domain,Private,Public -Enabled False
Get-NetFirewallRule -Group 'TahtaPilot' -ErrorAction SilentlyContinue | Remove-NetFirewallRule
";

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn only_the_ports_that_differ_are_changed() {
        let row = |port: u64, far: bool, open: bool, needed: bool| json!({ "port": port, "kind": "tcp", "far": far, "open": open, "needed": needed });
        let rows = json!([
            row(445, true, true, false),
            row(3389, true, false, false),
            row(80, true, true, false),
            row(5000, false, true, false),
            row(68, true, true, true),
        ]);
        let with = json!({ "tcp": [80, 3389], "udp": [] });
        let said = changes(&rows, &with).unwrap();
        assert_eq!(said, [("tcp", 445, false), ("tcp", 3389, true)]);
        let script = ports(&said);
        assert!(script.contains("-LocalPort 445 -Action Block"));
        assert!(script.contains("-LocalPort 3389 -Action Allow"));
        for bad in [json!({ "tcp": [0], "udp": [] }), json!({ "tcp": [] })] {
            assert_eq!(changes(&rows, &bad).unwrap_err().code, "istek");
        }
    }

    #[test]
    fn switching_off_needs_no_way_back_and_switching_on_lets_addresses_in() {
        let off = json!({ "profiles": [{ "enabled": "False" }] });
        let on = json!({ "profiles": [{ "enabled": "True" }] });
        let said = plan(&json!({ "on": false }), &on, &Value::Null).unwrap();
        assert_eq!(said, (OFF.to_owned(), false));
        let (script, way_back) = plan(&json!({ "on": true }), &off, &Value::Null).unwrap();
        assert!(way_back && script.contains("-LocalPort 68 -Action Allow"));
        assert!(script.ends_with(ON));
        let rows =
            json!([{ "port": 80, "kind": "tcp", "far": true, "open": true, "needed": false }]);
        let same = json!({ "on": true, "tcp": [80], "udp": [] });
        assert_eq!(plan(&same, &on, &rows).unwrap(), (String::new(), true));
        assert_eq!(plan(&json!({}), &on, &rows).unwrap_err().code, "istek");
    }

    #[test]
    fn the_way_back_says_the_firewall_as_it_was() {
        let state = json!({
            "profiles": [
                { "name": "Public", "enabled": "False", "inbound": "NotConfigured" },
                { "name": "x; Remove-Item", "enabled": "True", "inbound": "Block" },
            ],
            "rules": [{ "kind": "tcp", "port": 445, "allow": false }],
        });
        let script = undo(&state);
        assert!(script.starts_with(
            "Set-NetFirewallProfile -Profile Public -Enabled False -DefaultInboundAction NotConfigured\n"
        ));
        assert!(!script.contains("Remove-Item"));
        assert!(script.contains("-LocalPort 445 -Action Block"));
        assert!(all_off(&json!({ "profiles": [{ "enabled": "False" }] })));
        assert!(!all_off(&state));
        assert!(!all_off(
            &json!({ "profiles": [{ "enabled": "NotConfigured" }] })
        ));
    }

    #[tokio::test]
    async fn the_firewalls_scripts_are_read_and_its_state_told() {
        let state = shell::json(STATE, WITHIN).await.unwrap();
        assert_eq!(state["profiles"].as_array().unwrap().len(), 3, "{state}");
        let back = undo(&state);
        for script in [back.as_str(), ON, OFF, &rule("udp", 53, true)] {
            let parse = "[void][scriptblock]::Create($env:TP_SCRIPT)";
            shell::run_with(parse, &[("TP_SCRIPT", script)], WITHIN)
                .await
                .unwrap();
        }
    }
}
