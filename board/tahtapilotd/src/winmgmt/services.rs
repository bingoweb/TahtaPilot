//! Windows services: what each does, starting and stopping them (the page
//! "Hizmetler"). A name ends with `.service` here as it does on Pardus, so
//! that the page needs nothing of its own.

use std::time::Duration;

use serde_json::{Value, json};

use super::{Answer, Failure, cache, shell};

/// Without one of these the board is out of reach or Windows does not work:
/// they may be started again, never stopped.
const KEPT: [&str; 20] = [
    "tahtapilotd",
    "sshd",
    "rpcss",
    "rpceptmapper",
    "dcomlaunch",
    "lsm",
    "eventlog",
    "dhcp",
    "dnscache",
    "nsi",
    "nlasvc",
    "netprofm",
    "winmgmt",
    "bfe",
    "mpssvc",
    "cryptsvc",
    "profsvc",
    "usermanager",
    "samss",
    "wlansvc",
];

/// Whether a service is one the board cannot do without: the list above and
/// everything of the board's own (the service is called `TahtaPilot`).
fn is_kept(name: &str) -> bool {
    let low = name.to_lowercase();
    KEPT.contains(&low.as_str()) || low.starts_with("tahtapilot")
}

/// A script that refuses when stopping the service would also stop one that
/// is kept: a service takes the ones that depend on it along.
fn guard(word: &str) -> String {
    let kept: Vec<String> = KEPT.iter().map(|k| shell::quote(k)).collect();
    format!(
        "$kept = @({}); \
         $dependents = @((Get-Service -Name {word}).DependentServices | ForEach-Object {{ $_.Name.ToLower() }}); \
         if ($dependents | Where-Object {{ $kept -contains $_ -or $_.StartsWith('tahtapilot') }}) {{ throw 'gerekli' }}; ",
        kept.join(", ")
    )
}

pub async fn answer(what: &str, with: &Value) -> Answer {
    if what == "list" {
        return cache::get("services", Duration::from_secs(10), list()).await;
    }
    let name = name(with)?;
    let kept = is_kept(&name);
    let word = shell::quote(&name);
    let script = match what {
        "show" => {
            let script = format!(
                "$n = {word}; \
                 $s = Get-CimInstance Win32_Service -Filter (\"Name='\" + $n + \"'\"); \
                 if (-not $s) {{ throw 'yok' }}; \
                 @{{ text = (\"{{0}} ({{1}})`nDurum: {{2}}`nAçılış: {{3}}`nHesap: {{4}}`nİşlem: {{5}}`nProgram: {{6}}\" -f \
                 $s.DisplayName, $s.Name, $s.State, $s.StartMode, $s.StartName, $s.ProcessId, $s.PathName) }} | ConvertTo-Json -Compress",
            );
            return shell::json(&script, Duration::from_secs(30)).await;
        }
        // The work of a timer may take long; there are no such timers here.
        "begin" | "start" => format!("Start-Service -Name {word}"),
        "stop" | "disable" | "restart" if kept => return Err(Failure::new("gerekli", name)),
        "stop" => format!("{}Stop-Service -Name {word} -Force", guard(&word)),
        "restart" => format!("{}Restart-Service -Name {word} -Force", guard(&word)),
        "enable" => format!("Set-Service -Name {word} -StartupType Automatic"),
        "disable" => format!(
            "{}Set-Service -Name {word} -StartupType Disabled",
            guard(&word)
        ),
        _ => return Err(Failure::new("bilinmiyor", what)),
    };
    let done = shell::run(&script, Duration::from_secs(90)).await;
    // What the list says is not true any more, whichever way it went.
    cache::forget("services").await;
    match done {
        Ok(_) => Ok(Value::Null),
        Err(e) if e.detail.contains("gerekli") => Err(Failure::new("gerekli", name)),
        Err(e) => Err(e),
    }
}

fn name(with: &Value) -> Result<String, Failure> {
    let part = |b: u8| b.is_ascii_alphanumeric() || b"._-$@".contains(&b);
    with["name"]
        .as_str()
        .and_then(|n| n.strip_suffix(".service"))
        .filter(|n| !n.is_empty() && !n.starts_with(['-', '.']) && n.bytes().all(part))
        .map(str::to_owned)
        .ok_or_else(|| Failure::wrong("name"))
}

async fn list() -> Answer {
    let script = "@(Get-CimInstance Win32_Service -Property Name,DisplayName,State,StartMode | ForEach-Object { \
        @{ name = $_.Name; about = $_.DisplayName; state = $_.State; mode = $_.StartMode } }) \
        | ConvertTo-Json -Compress";
    let all = shell::json(script, Duration::from_secs(60)).await?;
    let rows = match &all {
        Value::Array(rows) => rows.clone(),
        Value::Null => Vec::new(),
        one => vec![one.clone()],
    };
    Ok(Value::Array(rows.iter().filter_map(row).collect()))
}

fn row(one: &Value) -> Option<Value> {
    let name = one["name"].as_str()?;
    let state = one["state"].as_str().unwrap_or_default();
    let active = match state {
        "Running" => "active",
        "Start Pending" | "Continue Pending" => "activating",
        "Stop Pending" | "Pause Pending" => "deactivating",
        _ => "inactive",
    };
    let start = match one["mode"].as_str().unwrap_or_default() {
        "Auto" => "enabled",
        "Disabled" => "disabled",
        _ => "static",
    };
    Some(json!({
        "kept": is_kept(name),
        "name": format!("{name}.service"),
        "about": one["about"].as_str().unwrap_or_default(),
        "active": active,
        "sub": state.to_lowercase(),
        "start": start,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_has_the_pages_words() {
        let one =
            json!({ "name": "Spooler", "about": "Yazdırma", "state": "Running", "mode": "Auto" });
        let row = row(&one).unwrap();
        assert_eq!(row["name"], "Spooler.service");
        assert_eq!(row["active"], "active");
        assert_eq!(row["start"], "enabled");
        assert_eq!(row["kept"], false);
        let off = json!({ "name": "sshd", "state": "Stopped", "mode": "Manual" });
        let row = super::row(&off).unwrap();
        assert_eq!(
            (row["active"].as_str(), row["start"].as_str()),
            (Some("inactive"), Some("static"))
        );
        assert_eq!(row["kept"], true);
    }

    #[test]
    fn the_boards_own_service_is_kept() {
        for name in ["TahtaPilot", "tahtapilotd", "Dnscache", "WlanSvc"] {
            assert!(is_kept(name), "{name}");
        }
        assert!(!is_kept("Spooler"));
        assert!(guard("'Wcmsvc'").contains("'wlansvc'"));
    }

    #[test]
    fn only_a_plain_service_name_is_taken() {
        let ok = |n: &str| name(&json!({ "name": n })).is_ok();
        assert!(ok("Spooler.service"));
        assert!(ok("Wcmsvc.service"));
        assert!(ok("User_1a2b3.service"));
        assert!(!ok("Spooler"));
        assert!(!ok("a b.service"));
        assert!(!ok("x';calc;'.service"));
        assert!(!ok("-x.service"));
        assert!(!ok(".service"));
    }

    #[tokio::test]
    async fn the_real_list_has_services_and_keeps_the_board_running() {
        let all = answer("list", &Value::Null).await.unwrap();
        let rows = all.as_array().unwrap();
        assert!(rows.len() > 20);
        assert!(rows.iter().any(|r| r["name"] == "Dnscache.service"));
        for kept in ["Dnscache", "TahtaPilot", "tahtapilotd", "SSHD"] {
            for what in ["stop", "disable", "restart"] {
                let said = answer(what, &json!({ "name": format!("{kept}.service") })).await;
                assert_eq!(said.unwrap_err().code, "gerekli", "{what} {kept}");
            }
        }
        let shown = answer("show", &json!({ "name": "Dnscache.service" }))
            .await
            .unwrap();
        assert!(shown["text"].as_str().unwrap().contains("Dnscache"));
    }
}
