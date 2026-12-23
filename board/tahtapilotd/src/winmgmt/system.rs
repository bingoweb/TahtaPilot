//! The board's name and its clock (ADR 0055). A name counts from the next
//! start; a clock Windows sets by itself and right is not touched.

use std::time::Duration;

use serde_json::Value;

use super::{Answer, Failure, cache, shell};

const WITHIN: Duration = Duration::from_secs(60);

pub async fn answer(what: &str, with: &Value) -> Answer {
    let (script, value) = asked(what, with)?;
    let values: Vec<(&str, &str)> = value.iter().map(|v| ("TP_VALUE", v.as_str())).collect();
    let done = shell::run_with(&script, &values, WITHIN).await;
    // Also after a failure: a part of it may have been done.
    cache::forget("system");
    done.map(|_| Value::Null).map_err(told)
}

fn told(e: Failure) -> Failure {
    for code in ["saat-dogru", "saat-esitlenmedi", "istek"] {
        if e.detail.contains(&format!("TP:{code}")) {
            return Failure::new(code, "");
        }
    }
    e
}

fn asked(what: &str, with: &Value) -> Result<(String, Option<String>), Failure> {
    let text = |key: &str| with[key].as_str().ok_or_else(|| Failure::wrong(key));
    Ok(match what {
        "name" => (NAME.to_owned(), Some(name(text("name")?)?.to_owned())),
        "zone" => (ZONE.to_owned(), Some(text("zone")?.to_owned())),
        "auto" => {
            let on = with["on"].as_bool().ok_or_else(|| Failure::wrong("on"))?;
            (if on { synchronise() } else { OFF.to_owned() }, None)
        }
        "sync" => (synchronise(), None),
        "clock" => {
            // As on Pardus: 2026 to 2100, and never over a right one.
            let now = with["now"].as_u64();
            let now = now.filter(|n| (1_780_000_000..4_100_000_000).contains(n));
            let now = now.ok_or_else(|| Failure::wrong("now"))?;
            (format!("{SYNCED}\n$now = {now}\n{CLOCK}"), None)
        }
        _ => {
            let what = format!("system.{what}");
            return Err(Failure::new("desteklenmiyor", what));
        }
    })
}

fn synchronise() -> String {
    format!("{ON}\n$look = {{{SYNCED}}}\n{SYNC}")
}

/// What Windows keeps whole in both of a computer's names.
fn name(name: &str) -> Result<&str, Failure> {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    let edge = name.starts_with('-') || name.ends_with('-');
    let number = name.bytes().all(|b| b.is_ascii_digit());
    if edge || number || name == "localhost" || !name.bytes().all(plain) {
        return Err(Failure::new("tahta-adi", ""));
    }
    if name.len() > 15 {
        return Err(Failure::new("tahta-adi-uzun", ""));
    }
    Ok(name)
}

/// `$auto` and `$synced`. The words of `w32tm` are in the board's language,
/// its numbers are not: a first line of 3 is "not set", and the two sources
/// named here are none at all and the board's own clock.
pub const SYNCED: &str = r"
$auto = $false; $synced = $false
try {
  $time = Get-Service w32time -ErrorAction Stop
  $type = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Services\W32Time\Parameters').Type
  $auto = ($time.StartType -ne 'Disabled' -and $type -ne 'NoSync')
  if ($auto -and $time.Status -eq 'Running') {
    $said = @(& w32tm.exe /query /status 2>$null)
    $synced = ($LASTEXITCODE -eq 0 -and $said.Count -gt 5 -and $said[0] -notmatch ':\s*3\b' -and -not ($said -match '0x00000000|0x4C4F434C'))
  }
} catch { }
";

/// `Rename-Computer` would not take back a name that still waits for the next
/// start: it refuses the one in use now.
const NAME: &str = r"
$computer = Get-CimInstance Win32_ComputerSystem
$done = Invoke-CimMethod -InputObject $computer -MethodName Rename -Arguments @{ Name = $env:TP_VALUE }
if ($done.ReturnValue) { throw ('Rename ' + $done.ReturnValue) }
";

const ZONE: &str = r"
if (-not ([TimeZoneInfo]::GetSystemTimeZones() | Where-Object { $_.Id -ceq $env:TP_VALUE })) { throw 'TP:istek' }
Set-TimeZone -Id $env:TP_VALUE
";

/// Windows' own server does not answer in every school: another stands beside
/// it. A server somebody chose stays, and so does a domain's clock.
const ON: &str = r"
$parameters = 'HKLM:\SYSTEM\CurrentControlSet\Services\W32Time\Parameters'
Set-Service w32time -StartupType Automatic
if ((Get-ItemProperty $parameters).Type -in $null, '', 'NoSync') {
  $domain = (Get-CimInstance Win32_ComputerSystem).PartOfDomain
  Set-ItemProperty $parameters -Name Type -Value $(if ($domain) { 'NT5DS' } else { 'NTP' })
}
if ((Get-ItemProperty $parameters).NtpServer -match '^\s*(time\.windows\.com(,\w+)?)?\s*$') {
  Set-ItemProperty $parameters -Name NtpServer -Value 'time.windows.com,0x9 time.cloudflare.com,0x9'
}
Restart-Service w32time -Force -WarningAction SilentlyContinue
";

/// `w32tm` calls it done also when no server answered: only the state counts.
const SYNC: &str = r"
$ErrorActionPreference = 'Continue'
$synced = $false
$clock = [System.Diagnostics.Stopwatch]::StartNew()
while (-not $synced -and $clock.Elapsed.TotalSeconds -lt 30) {
  Start-Sleep -Seconds 2
  & w32tm.exe /resync /force *> $null
  . $look
}
if (-not $synced) { throw 'TP:saat-esitlenmedi' }
";

const OFF: &str = r"
Set-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Services\W32Time\Parameters' -Name Type -Value 'NoSync'
if ((Get-Service w32time).Status -eq 'Running') { Restart-Service w32time -Force -WarningAction SilentlyContinue }
";

const CLOCK: &str = r"
if ($auto -and $synced) { throw 'TP:saat-dogru' }
Set-Date -Date ([DateTimeOffset]::FromUnixTimeSeconds($now).LocalDateTime) | Out-Null
";

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_name_windows_would_cut_is_refused() {
        assert_eq!(name("tahta-3a").unwrap(), "tahta-3a");
        for (bad, code) in [
            ("", "tahta-adi"),
            ("123", "tahta-adi"),
            ("-a", "tahta-adi"),
            ("Tahta", "tahta-adi"),
            ("a b", "tahta-adi"),
            ("ogretmen-odasi-1", "tahta-adi-uzun"),
        ] {
            assert_eq!(name(bad).unwrap_err().code, code, "{bad}");
        }
    }

    #[test]
    fn requests_are_checked_and_words_stay_out_of_the_script() {
        let (script, value) = asked("zone", &json!({"zone": "x'; calc"})).unwrap();
        assert_eq!(
            (script.as_str(), value.as_deref()),
            (ZONE, Some("x'; calc"))
        );
        for (what, with, code) in [
            ("clock", json!({"now": 5}), "istek"),
            ("clock", json!({"now": 1.5}), "istek"),
            ("auto", json!({}), "istek"),
            ("language", json!({"language": "tr"}), "desteklenmiyor"),
        ] {
            assert_eq!(asked(what, &with).unwrap_err().code, code, "{what}");
        }
        let thrown = told(Failure::new("olmadi", "x TP:saat-dogru"));
        assert_eq!(thrown.code, "saat-dogru");
    }

    /// Windows as the scripts see it, made up: nothing of this computer.
    const WORLD: &str = r"
function Get-Service { [pscustomobject]@{ StartType = 'Automatic'; Status = 'Running' } }
function Get-ItemProperty { [pscustomobject]@{ Type = $(if ($env:TP_TYPE) { $env:TP_TYPE } else { 'NTP' }); NtpServer = $env:TP_SERVER } }
function Set-ItemProperty($path, $name, $value) { if ($name -eq 'NtpServer') { $global:servers = $value } else { $global:type = $value } }
function Get-CimInstance { [pscustomobject]@{ PartOfDomain = [bool]$env:TP_DOMAIN } }
function Set-Service { }
function Restart-Service { }
function Start-Sleep { }
function w32tm.exe { $global:LASTEXITCODE = 0; $env:TP_VALUE.Split('|') }
";

    /// What `w32tm` says decides, whatever its language.
    async fn synced(said: &str) -> String {
        let script = format!("{WORLD}\n{SYNCED}\n\"$auto $synced\"");
        let values = [("TP_VALUE", said)];
        shell::run_with(&script, &values, WITHIN).await.unwrap()
    }

    #[tokio::test]
    async fn the_boards_own_clock_is_not_the_internets() {
        let right = "Artık Göstergesi: 0(uyarı yok)|Katman: 4|a: 1|b: 2|c: 3|Kimlik: 0x28779413 (kaynak IP)|d: 5";
        assert_eq!(synced(right).await, "True True");
        let unset = right.replace(": 0(", ": 3(");
        assert_eq!(synced(&unset).await, "True False");
        let own = right.replace("28779413", "4C4F434C");
        assert_eq!(synced(&own).await, "True False");
    }

    #[tokio::test]
    async fn a_clock_no_server_answered_is_not_called_right() {
        let run = async |said: &str, server: &str| {
            let script = synchronise().replace("-lt 30", "-lt 1");
            let script = format!("{WORLD}\n{script}\n\"[$global:servers]\"");
            let values = [("TP_VALUE", said), ("TP_SERVER", server)];
            shell::run_with(&script, &values, WITHIN)
                .await
                .map_err(told)
        };
        let right = "a: 0(x)|b: 4|a: 1|b: 2|c: 3|d: 0x28779413 (e)|f: 5";
        let none = "a: 3(x)|b: 0|a: 1|b: 2|c: 3|d: 0x00000000 (e)|f: 5";
        let others = run(right, "time.windows.com,0x9").await.unwrap();
        assert!(others.contains("time.cloudflare.com"), "{others}");
        assert_eq!(run(right, "saat.okul.example,0x8").await.unwrap(), "[]");
        // The program itself ends with success then too.
        let failed = run(none, "").await.unwrap_err();
        assert_eq!(failed.code, "saat-esitlenmedi");
    }

    #[tokio::test]
    async fn a_domains_clock_is_left_to_the_domain() {
        for (kind, domain, written) in [
            ("NT5DS", "1", "[]"),
            ("NoSync", "", "[NTP]"),
            ("NoSync", "1", "[NT5DS]"),
        ] {
            let script = format!("{WORLD}\n{ON}\n\"[$global:type]\"");
            let values = [("TP_TYPE", kind), ("TP_DOMAIN", domain)];
            let said = shell::run_with(&script, &values, WITHIN).await;
            assert_eq!(said.unwrap(), written, "{kind}");
        }
        let off = format!("{WORLD}\n{SYNCED}\n\"$auto $synced\"");
        let said = shell::run_with(&off, &[("TP_TYPE", "NoSync")], WITHIN).await;
        assert_eq!(said.unwrap(), "False False");
    }

    #[tokio::test]
    async fn a_right_clock_and_a_refused_name_are_said() {
        const REFUSES: &str = "function Get-CimInstance { }\nfunction Invoke-CimMethod { [pscustomobject]@{ ReturnValue = 5 } }\n";
        let clock = format!("$auto = $true; $synced = $true; $now = 1\n{CLOCK}");
        let said = shell::run(&clock, WITHIN).await.map_err(told);
        assert_eq!(said.unwrap_err().code, "saat-dogru");
        let name = format!("{REFUSES}{NAME}");
        assert!(shell::run(&name, WITHIN).await.is_err());
    }

    #[tokio::test]
    async fn the_scripts_are_read_and_a_wrong_zone_changes_nothing() {
        let on = synchronise();
        for script in [NAME, ZONE, &on, OFF, CLOCK] {
            let parse = "[void][scriptblock]::Create($env:TP_SCRIPT)";
            let values = [("TP_SCRIPT", script)];
            shell::run_with(parse, &values, WITHIN).await.unwrap();
        }
        let wrong = answer("zone", &json!({"zone": "Yok Boyle Time"})).await;
        assert_eq!(wrong.unwrap_err().code, "istek");
    }
}
