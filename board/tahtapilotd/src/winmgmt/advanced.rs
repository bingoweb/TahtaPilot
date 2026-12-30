//! What the board does by itself while nobody touches it, its power button,
//! the notifications of whoever is logged in and the hours in which Windows
//! does not restart for an update (ADR 0055). Sticks are not offered here:
//! closing them was never tried on a Windows board.

use std::{fs, path::Path, time::Duration};

use serde_json::{Value, json};

use super::{Answer, Failure, shell};

const WITHIN: Duration = Duration::from_secs(40);
/// Half a day; what is longer is "never".
const LONGEST: u64 = 12 * 3600;
/// Windows takes no longer span.
const HOURS: u64 = 18;

/// Windows itself waits five weeks at most.
const WEEKS: u64 = 4;

/// As the page names them, and by Windows' own numbers.
const BUTTON: [(&str, u64); 3] = [("off", 3), ("sleep", 1), ("nothing", 0)];

/// Left once the button was looked at.
const SETTLED: &str = "dugme-uyku";

/// The board's own power button puts it to sleep, as on Pardus (ADR 0061).
/// Once only: what is chosen later stays.
pub(crate) fn start(state_dir: &Path) {
    let settled = state_dir.join(SETTLED);
    tokio::spawn(async move { once(&settled, &format!("{POWER}\n{SLEEPS}")).await });
}

async fn once(settled: &Path, script: &str) {
    if settled.exists() {
        return;
    }
    match shell::run(script, WITHIN).await {
        Ok(said) => {
            tracing::info!(said = said.trim(), "power button");
            if let Err(e) = fs::write(settled, "") {
                tracing::warn!(err = %e, "power button not noted");
            }
        }
        // The next start asks again.
        Err(e) => tracing::warn!(err = e.detail, "power button not set"),
    }
}

pub async fn answer(what: &str, with: &Value) -> Answer {
    if what == "get" {
        let said = shell::json(&format!("{FIND}\n{GET}"), WITHIN).await;
        return said.map(told);
    }
    let done = shell::run(&script(what, with)?, WITHIN).await;
    match done {
        Ok(_) => Ok(Value::Null),
        Err(e) if e.detail.contains("TP:oturum") => Err(Failure::new("oturum", "")),
        Err(e) => Err(e),
    }
}

/// Windows' numbers in the page's words.
fn told(mut said: Value) -> Value {
    let button = said["button"].as_u64().map(|b| {
        let name = BUTTON.iter().find(|(_, n)| *n == b);
        name.map_or(if b == 4 { "blank" } else { "hibernate" }, |(name, _)| name)
    });
    said["button"] = json!(button);
    said["buttons"] = json!(BUTTON.map(|(name, _)| name));
    said["stick"] = Value::Null;
    said["usb"] = Value::Null;
    said
}

/// The change as a script; only numbers of ours are written into it.
fn script(what: &str, with: &Value) -> Result<String, Failure> {
    let seconds = || {
        let whole = |s: &u64| *s == 0 || (60..=LONGEST).contains(s);
        let given = with["seconds"].as_u64().filter(whole);
        given.ok_or_else(|| Failure::wrong("seconds"))
    };
    let power = |part: &str, number: u64| format!("{POWER}\nSet-Power {part} {number}");
    Ok(match what {
        "screen" => power("SUB_VIDEO VIDEOIDLE", seconds()?),
        "sleep" => power("SUB_SLEEP STANDBYIDLE", seconds()?),
        "button" => {
            let one = BUTTON.iter().find(|(name, _)| with["does"] == *name);
            let (_, number) = one.ok_or_else(|| Failure::wrong("does"))?;
            power("SUB_BUTTONS PBUTTONACTION", *number)
        }
        "notices" => {
            let on = with["on"].as_bool().ok_or_else(|| Failure::wrong("on"))?;
            format!("{FIND}\n$on = {}\n{NOTICES}", u8::from(on))
        }
        "hours" => {
            let hour = |key: &str| {
                let given = with[key].as_u64().filter(|h| *h < 24);
                given.ok_or_else(|| Failure::wrong(key))
            };
            let (from, to) = (hour("from")?, hour("to")?);
            if !(1..=HOURS).contains(&((to + 24 - from) % 24)) {
                return Err(Failure::new("saat-araligi", ""));
            }
            format!("$from = {from}; $to = {to}\n{SET_HOURS}")
        }
        "pause" => {
            let weeks = with["weeks"].as_u64().filter(|w| *w <= WEEKS);
            let weeks = weeks.ok_or_else(|| Failure::wrong("weeks"))?;
            format!("$weeks = {weeks}\n{PAUSE}")
        }
        _ => {
            let what = format!("advanced.{what}");
            return Err(Failure::new("desteklenmiyor", what));
        }
    })
}

/// Whoever is at the console, and where their own settings are kept.
const FIND: &str = r"
$who = (Get-CimInstance Win32_ComputerSystem).UserName
$own = $null
if ($who) {
  try {
    $sid = ([System.Security.Principal.NTAccount]$who).Translate([System.Security.Principal.SecurityIdentifier]).Value
    if (Test-Path -LiteralPath ('Registry::HKEY_USERS\' + $sid + '\Software')) {
      $own = 'Registry::HKEY_USERS\' + $sid + '\Software\Microsoft\Windows\CurrentVersion\PushNotifications'
    }
  } catch { }
}
";

/// The words around the numbers are in the board's language: the last two
/// numbers are the ones in use, plugged in and on a battery.
const GET: &str = r"
function Read-Power($sub, $part) {
  $ErrorActionPreference = 'Continue'
  $all = @(& powercfg.exe /qh SCHEME_CURRENT $sub $part 2>$null | Select-String -Pattern '0x([0-9a-fA-F]{8})\s*$')
  if ($all.Count -lt 2) { return $null }
  [Convert]::ToInt64($all[-2].Matches[0].Groups[1].Value, 16)
}
$notices = $null
if ($own) {
  $said = Get-ItemProperty -LiteralPath $own -Name ToastEnabled -ErrorAction SilentlyContinue
  $notices = -not ($said -and $said.ToastEnabled -eq 0)
}
$update = Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Microsoft\WindowsUpdate\UX\Settings' -ErrorAction SilentlyContinue
# Windows' own while nobody chose any.
$hours = @{ from = 8; to = 17; auto = ($update.SmartActiveHoursState -eq 1) }
if ($null -ne $update.ActiveHoursStart -and $null -ne $update.ActiveHoursEnd) {
  $hours.from = [int]$update.ActiveHoursStart; $hours.to = [int]$update.ActiveHoursEnd
}
$pause = 0
if ($update.PauseUpdatesExpiryTime) {
  try {
    $until = [DateTimeOffset]::Parse($update.PauseUpdatesExpiryTime, [cultureinfo]::InvariantCulture)
    if ($until -gt [DateTimeOffset]::UtcNow) { $pause = $until.ToUnixTimeSeconds() }
  } catch { }
}
@{
  user = $(if ($own) { ($who -split '\\')[-1] } else { $null })
  screen = (Read-Power SUB_VIDEO VIDEOIDLE)
  sleep = (Read-Power SUB_SLEEP STANDBYIDLE)
  button = (Read-Power SUB_BUTTONS PBUTTONACTION)
  notices = $notices
  hours = $hours
  pause = $pause
} | ConvertTo-Json -Compress
";

/// A board is never on a battery: only the plugged-in side is written.
const POWER: &str = r"
function Set-Power($sub, $part, $number) {
  $ErrorActionPreference = 'Continue'
  & powercfg.exe /setacvalueindex SCHEME_CURRENT $sub $part $number 2>$null
  if ($LASTEXITCODE) { throw 'powercfg' }
  & powercfg.exe /setactive SCHEME_CURRENT 2>$null
  if ($LASTEXITCODE) { throw 'powercfg' }
}
";

/// A board that knows no sleep (neither S3 nor the light one) keeps its button:
/// it would do nothing at all.
const SLEEPS: &str = r#"
Add-Type -Namespace TahtaPilot -Name Power -MemberDefinition @'
[DllImport("powrprof.dll")] [return: MarshalAs(UnmanagedType.U1)] public static extern bool GetPwrCapabilities(byte[] all);
'@
$all = New-Object byte[] 256
if (-not [TahtaPilot.Power]::GetPwrCapabilities($all)) { throw 'GetPwrCapabilities' }
if ($all[5] -or $all[20]) { Set-Power SUB_BUTTONS PBUTTONACTION 1; 'uyutur' } else { 'uyuyamaz' }
"#;

const NOTICES: &str = r"
if (-not $own) { throw 'TP:oturum' }
if (-not (Test-Path -LiteralPath $own)) { New-Item -Path $own -Force | Out-Null }
Set-ItemProperty -LiteralPath $own -Name ToastEnabled -Type DWord -Value $on
";

/// Windows would move the hours by itself otherwise.
const SET_HOURS: &str = r"
$at = 'HKLM:\SOFTWARE\Microsoft\WindowsUpdate\UX\Settings'
if (-not (Test-Path -LiteralPath $at)) { New-Item -Path $at -Force | Out-Null }
Set-ItemProperty -LiteralPath $at -Name SmartActiveHoursState -Type DWord -Value 2
Set-ItemProperty -LiteralPath $at -Name ActiveHoursStart -Type DWord -Value $from
Set-ItemProperty -LiteralPath $at -Name ActiveHoursEnd -Type DWord -Value $to
";

/// What the settings of Windows write for "pause updates".
const PAUSE: &str = r"
$at = 'HKLM:\SOFTWARE\Microsoft\WindowsUpdate\UX\Settings'
if (-not (Test-Path -LiteralPath $at)) { New-Item -Path $at -Force | Out-Null }
$say = { param($when) $when.ToString('yyyy-MM-ddTHH:mm:ssZ', [cultureinfo]::InvariantCulture) }
$now = [DateTime]::UtcNow
$from = & $say $now
$to = & $say $now.AddDays(7 * $weeks)
$all = [ordered]@{
  PauseFeatureUpdatesStartTime = $from; PauseFeatureUpdatesEndTime = $to
  PauseQualityUpdatesStartTime = $from; PauseQualityUpdatesEndTime = $to
  PauseUpdatesStartTime = $from; PauseUpdatesExpiryTime = $to
}
foreach ($one in $all.GetEnumerator()) {
  if ($weeks) { Set-ItemProperty -LiteralPath $at -Name $one.Key -Type String -Value $one.Value }
  else { Remove-ItemProperty -LiteralPath $at -Name $one.Key -ErrorAction SilentlyContinue }
}
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_windows_takes_becomes_a_script() {
        let made = |what: &str, with: Value| script(what, &with).unwrap();
        assert!(made("screen", json!({"seconds": 600})).ends_with("SUB_VIDEO VIDEOIDLE 600"));
        assert!(made("sleep", json!({"seconds": 0})).ends_with("STANDBYIDLE 0"));
        assert!(made("button", json!({"does": "off"})).ends_with("PBUTTONACTION 3"));
        assert!(made("notices", json!({"on": false})).contains("$on = 0\n"));
        assert!(made("hours", json!({"from": 7, "to": 18})).starts_with("$from = 7; $to = 18\n"));
        // Over midnight, eighteen hours at most.
        assert!(script("hours", &json!({"from": 20, "to": 14})).is_ok());
        for (what, with, code) in [
            ("hours", json!({"from": 5, "to": 0}), "saat-araligi"),
            ("hours", json!({"from": 8, "to": 8}), "saat-araligi"),
            ("hours", json!({"from": 8, "to": 24}), "istek"),
            ("screen", json!({"seconds": 5}), "istek"),
            ("sleep", json!({"seconds": "600; calc"}), "istek"),
            ("button", json!({"does": "ask"}), "istek"),
            ("notices", json!({}), "istek"),
            ("pause", json!({"weeks": 5}), "istek"),
            ("usb", json!({"on": false}), "desteklenmiyor"),
        ] {
            assert_eq!(script(what, &with).unwrap_err().code, code, "{what} {with}");
        }
    }

    #[test]
    fn windows_numbers_become_the_pages_words() {
        let said = |n: Value| told(json!({ "button": n }))["button"].take();
        assert_eq!(said(json!(0)), "nothing");
        assert_eq!(said(json!(3)), "off");
        assert_eq!(said(json!(2)), "hibernate");
        assert_eq!(said(json!(4)), "blank");
        assert_eq!(said(Value::Null), Value::Null);
    }

    /// Reads this computer; nothing on it is changed.
    #[tokio::test]
    async fn this_computer_says_its_own() {
        let said = answer("get", &Value::Null).await.unwrap();
        assert!(said["screen"].is_u64(), "{said}");
        assert!(said["sleep"].is_u64(), "{said}");
        assert_eq!(said["usb"], Value::Null);
    }

    /// The changing scripts are only read by PowerShell here; a setting that
    /// `powercfg` does not know is a failure and changes nothing.
    #[tokio::test]
    async fn a_refused_power_setting_is_said() {
        for (what, with) in [
            ("screen", json!({"seconds": 600})),
            ("notices", json!({"on": true})),
            ("hours", json!({"from": 8, "to": 17})),
            ("pause", json!({"weeks": 2})),
        ] {
            shell::parse(&script(what, &with).unwrap()).await;
        }
        shell::parse(&format!("{POWER}\n{SLEEPS}")).await;
        let wrong = format!("{POWER}\nSet-Power SUB_VIDEO tp-yok 600");
        assert!(shell::run(&wrong, WITHIN).await.is_err());
    }

    #[tokio::test]
    async fn the_button_is_set_once_and_again_only_after_a_failure() {
        let dir = tempfile::tempdir().unwrap();
        let settled = dir.path().join(SETTLED);
        once(&settled, "throw 'yok'").await;
        assert!(!settled.exists());
        once(&settled, "'uyutur'").await;
        assert!(settled.exists());
        // A script that ran again would write its mark anew.
        fs::write(&settled, "once").unwrap();
        once(&settled, "'uyutur'").await;
        assert_eq!(fs::read_to_string(&settled).unwrap(), "once");
    }

    /// This computer's own word on sleep; its button is not touched.
    #[tokio::test]
    async fn a_board_is_asked_whether_it_can_sleep() {
        let script = format!("function Set-Power {{ $args -join ' ' }}\n{SLEEPS}");
        let said = shell::run(&script, WITHIN).await.unwrap();
        let sleeps = said.contains("SUB_BUTTONS PBUTTONACTION 1");
        assert_ne!(said.contains("uyuyamaz"), sleeps, "{said}");
    }

    /// `powercfg` and the registry made up: the plugged-in number is taken,
    /// and what one part does not know costs only that part.
    #[tokio::test]
    async fn the_board_is_read_part_by_part() {
        const WORLD: &str = r"
function powercfg.exe {
  if ($args[3] -eq 'STANDBYIDLE') { [Console]::Error.WriteLine('yok'); return }
  'Olası: 0x00000000'; 'AC Güç Ayarı: 0x00000258'; 'DC Güç Ayarı: 0x0000012c'
}
function Get-ItemProperty { if ($env:TP_AUTO) { [pscustomobject]@{ SmartActiveHoursState = 1; ActiveHoursStart = 7; ActiveHoursEnd = 15; PauseUpdatesExpiryTime = '2099-01-01T00:00:00Z' } } }
";
        let read = async |auto: &str| {
            let script = format!("{WORLD}\n$who = $null; $own = $null\n{GET}");
            let said = shell::run_with(&script, &[("TP_AUTO", auto)], WITHIN).await;
            serde_json::from_str::<Value>(&said.unwrap()).unwrap()
        };
        let said = read("1").await;
        assert_eq!(said["screen"], 600);
        assert_eq!(said["sleep"], Value::Null);
        assert_eq!(said["hours"], json!({"from": 7, "to": 15, "auto": true}));
        assert_eq!(said["pause"], 4_070_908_800_u64);
        let bare = read("").await;
        assert_eq!(bare["hours"], json!({"from": 8, "to": 17, "auto": false}));
        assert_eq!(bare["pause"], 0);
    }
}
