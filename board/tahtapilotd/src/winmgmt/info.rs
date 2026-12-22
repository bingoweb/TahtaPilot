//! What the dashboard shows about the board itself: the machine ("Sistem"),
//! its health, its disks, what happened (the event log), what starts with
//! it, which programs it has. Windows keeps all of it behind WMI and its
//! event log; PowerShell reads it and says it in the page's own shape.

use std::time::Duration;

use serde_json::Value;

use super::{Answer, Failure, cache, shell};

const WITHIN: Duration = Duration::from_secs(40);
/// A page of the log.
const PAGE: u64 = 200;

pub async fn answer(part: &str, what: &str, with: &Value) -> Answer {
    match (part, what) {
        ("system", "get") => system().await,
        ("health", "get") => kept("health", 20, HEALTH).await,
        ("disks", "get") => kept("disks", 30, DISKS).await,
        ("startup", "get") => kept("startup", 120, STARTUP).await,
        ("programs", "list") => kept("programs", 300, PROGRAMS).await,
        ("events", "get") => events(with).await,
        ("logs", "read") => logs(with).await,
        _ => Err(Failure::new("desteklenmiyor", format!("{part}.{what}"))),
    }
}

/// A page that Windows needs seconds to say, kept for `seconds`.
async fn kept(key: &'static str, seconds: u64, script: &'static str) -> Answer {
    cache::get(
        key,
        Duration::from_secs(seconds),
        shell::json(script, WITHIN),
    )
    .await
}

/// The machine does not change, but its clock does: that is read fresh.
async fn system() -> Answer {
    let mut said = kept("system", 120, SYSTEM).await?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if let Some(clock) = said.get_mut("clock") {
        clock["now"] = Value::from(now);
    }
    Ok(said)
}

/// Asks what the pages ask first, so that the first page opens at once.
pub async fn warm() {
    for (part, what) in [
        ("system", "get"),
        ("health", "get"),
        ("disks", "get"),
        ("programs", "list"),
        ("startup", "get"),
    ] {
        let _ = answer(part, what, &Value::Null).await;
    }
}

/// The time span the page asks for, in seconds.
async fn events(with: &Value) -> Answer {
    let seconds = |key: &str| with[key].as_u64().filter(|s| *s < 4_102_444_800);
    let (Some(from), Some(to)) = (seconds("from"), seconds("to")) else {
        return Err(Failure::wrong("from"));
    };
    if to < from || to - from > 90 * 86_400 {
        return Err(Failure::wrong("to"));
    }
    shell::json(&format!("$from = {from}; $to = {to}\n{EVENTS}"), WITHIN).await
}

async fn logs(with: &Value) -> Answer {
    let text = |key: &str| with[key].as_str().filter(|t| !t.is_empty());
    // The cursor is `t` and the time in milliseconds; nothing else is let in.
    let cursor = |key: &str| -> Result<u64, Failure> {
        match text(key) {
            None => Ok(0),
            Some(c) => c
                .strip_prefix('t')
                .and_then(|n| n.parse::<u64>().ok())
                .ok_or_else(|| Failure::wrong(key)),
        }
    };
    let (before, after) = (cursor("before")?, cursor("after")?);
    let level = with["level"].as_u64().filter(|l| *l < 7).unwrap_or(7);
    let boot = with["boot"].as_i64().unwrap_or(0);
    // The Windows levels that say as much as the journal level asked for.
    let levels: Vec<String> = [(1, 2), (2, 3), (3, 4), (0, 6), (4, 6), (5, 7)]
        .into_iter()
        .filter(|(_, syslog)| *syslog <= level)
        .map(|(windows, _)| windows.to_string())
        .collect();
    let levels = if level >= 7 {
        "@()".to_owned()
    } else {
        format!("@({})", levels.join(", "))
    };
    let head = format!(
        "$before = {before}; $after = {after}; $level = {level}; $boot = {boot}; $page = {PAGE}\n\
         $levels = {levels}\n\
         $unit = {unit}; $find = {find}\n",
        unit = shell::quote(text("unit").unwrap_or_default()),
        find = shell::quote(text("find").unwrap_or_default()),
    );
    let said = shell::json(&format!("{head}{LOGS}"), Duration::from_secs(60)).await?;
    Ok(said)
}

/// The machine: what it is and what its clock says.
const SYSTEM: &str = r"
$os = Get-CimInstance Win32_OperatingSystem
$cs = Get-CimInstance Win32_ComputerSystem
$bios = Get-CimInstance Win32_BIOS | Select-Object -First 1
$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
$gpu = Get-CimInstance Win32_VideoController | Where-Object { $_.Name } | Select-Object -First 1
$clean = { param($t) if ($t -and $t -notmatch '^(To be filled|Default string|System Serial|None|Not Specified)') { $t.Trim() } else { $null } }
$synced = $false
$tz = Get-TimeZone
$auto = $false
try {
  $time = Get-Service w32time -ErrorAction Stop
  $auto = ($time.StartType -ne 'Disabled')
  $last = (& w32tm.exe /query /status 2>$null) | Where-Object { $_ -match '^(Last Successful Sync Time|Son Ba)' } | Select-Object -First 1
  if ($last) { $synced = ($last -notmatch 'unspecified|belirtilmemi') }
} catch { }
$ui = [System.Globalization.CultureInfo]::InstalledUICulture.Name
@{
  name = $cs.DNSHostName
  maker = (& $clean $cs.Manufacturer)
  model = (& $clean $cs.Model)
  serial = (& $clean $bios.SerialNumber)
  firmware = (& $clean $bios.SMBIOSBIOSVersion)
  system = ($os.Caption.Trim() + ' (' + $os.Version + ')')
  kernel = ('Windows NT ' + $os.Version + ' build ' + $os.BuildNumber)
  processor = (& $clean $cpu.Name)
  cores = [int]$cpu.NumberOfLogicalProcessors
  graphics = (& $clean $gpu.Name)
  clock = @{
    zone = $tz.Id
    auto = $auto
    synced = $synced
    now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
  }
  zones = @([TimeZoneInfo]::GetSystemTimeZones() | ForEach-Object { $_.Id })
  language = $ui
  languages = @($ui)
  keyboard = $null
} | ConvertTo-Json -Depth 5 -Compress
";

/// What is wrong with the board, how hot it is, how it started, what it holds.
const HEALTH: &str = r#"
$unix = { param($t) if ($t) { [DateTimeOffset]::new($t.ToUniversalTime()).ToUnixTimeSeconds() } else { $null } }
$failed = @(Get-CimInstance Win32_Service -Filter "StartMode='Auto' and State='Stopped'" |
  Where-Object { $_.ExitCode -notin 0, 1077, 1056 } |
  ForEach-Object { @{ name = ($_.Name + '.service'); about = $_.DisplayName } })
$heat = @()
try {
  $heat = @(Get-CimInstance -Namespace root/wmi -ClassName MSAcpi_ThermalZoneTemperature -ErrorAction Stop |
    ForEach-Object { @{ chip = ($_.InstanceName -replace '^ACPI\\', ''); now = [math]::Round($_.CurrentTemperature / 10 - 273.15); most = $(if ($_.CriticalTripPoint) { [math]::Round($_.CriticalTripPoint / 10 - 273.15) } else { $null }) } } |
    Where-Object { $_.now -gt 0 -and $_.now -lt 130 })
} catch { }
$os = Get-CimInstance Win32_OperatingSystem
$boots = @()
try {
  $up = Get-WinEvent -FilterHashtable @{ LogName = 'System'; Id = 6005, 6006 } -MaxEvents 60 -ErrorAction Stop | Sort-Object TimeCreated
  $started = @($up | Where-Object { $_.Id -eq 6005 })
  for ($i = 0; $i -lt $started.Count; $i++) {
    $from = $started[$i].TimeCreated
    $limit = $(if ($i + 1 -lt $started.Count) { $started[$i + 1].TimeCreated } else { $null })
    $stop = $up | Where-Object { $_.Id -eq 6006 -and $_.TimeCreated -gt $from -and ($null -eq $limit -or $_.TimeCreated -lt $limit) } | Select-Object -First 1
    $last = ($i + 1 -eq $started.Count)
    $boots += @{
      from = (& $unix $from)
      to = $(if ($stop) { (& $unix $stop.TimeCreated) } elseif ($limit) { (& $unix $limit) } else { $null })
      now = $last
      end = $(if ($stop) { 'off' } else { $null })
    }
  }
} catch { }
if (-not $boots.Count) { $boots = @(@{ from = (& $unix $os.LastBootUpTime); to = $null; now = $true; end = $null }) }
[array]::Reverse($boots)
$kind = @{ 20 = 'DDR'; 21 = 'DDR2'; 24 = 'DDR3'; 26 = 'DDR4'; 34 = 'DDR5' }
$memory = @(Get-CimInstance Win32_PhysicalMemory | ForEach-Object {
  @{
    size = ('{0} GB' -f [math]::Round($_.Capacity / 1GB, 1))
    kind = $kind[[int]$_.SMBIOSMemoryType]
    speed = $(if ($_.Speed) { ('{0} MT/s' -f $_.Speed) } else { $null })
    maker = $(if ($_.Manufacturer -and $_.Manufacturer -notmatch '^(Unknown|0000)') { $_.Manufacturer.Trim() } else { $null })
  }
})
$usb = @(Get-CimInstance Win32_PnPEntity -Filter "PNPClass='USB' or PNPClass='HIDClass' or PNPClass='MEDIA'" |
  Where-Object { $_.PNPDeviceID -like 'USB\VID*' -and $_.Name -notmatch 'Hub|Composite|Generic|HID-compliant' } |
  ForEach-Object { @{ name = $_.Name; maker = $(if ($_.Manufacturer -and $_.Manufacturer -notmatch '^\(') { $_.Manufacturer } else { $null }) } })
@{ failed = $failed; heat = $heat; start = $null; boots = $boots; killed = @(); memory = $memory; usb = $usb } | ConvertTo-Json -Depth 6 -Compress
"#;

/// The drives, their partitions and what they say of their own health.
const DISKS: &str = r"
$boot = (Get-CimInstance Win32_OperatingSystem).SystemDrive
$reliability = @{}
try {
  # The storage namespace itself: the module's commands take seconds to load.
  $counters = @{}
  foreach ($c in Get-CimInstance -Namespace root/microsoft/windows/storage -ClassName MSFT_StorageReliabilityCounter -ErrorAction SilentlyContinue) { $counters[[string]$c.DeviceId] = $c }
  foreach ($d in Get-CimInstance -Namespace root/microsoft/windows/storage -ClassName MSFT_PhysicalDisk -ErrorAction Stop) {
    $r = $counters[[string]$d.DeviceId]
    $reliability[[string]$d.DeviceId] = @{
      well = ($d.HealthStatus -eq 0)
      heat = $(if ($r -and $r.Temperature) { [int]$r.Temperature } else { $null })
      hours = $(if ($r -and $null -ne $r.PowerOnHours) { [int]$r.PowerOnHours } else { $null })
      worn = $(if ($r -and $null -ne $r.Wear) { [int]$r.Wear } else { $null })
      errors = $(if ($r -and $null -ne $r.ReadErrorsTotal) { [int]($r.ReadErrorsTotal + $r.WriteErrorsTotal) } else { $null })
    }
  }
} catch { }
$logical = @{}
foreach ($l in Get-CimInstance Win32_LogicalDiskToPartition) { $logical[[string]$l.Antecedent.DeviceID] = $l.Dependent.DeviceID }
$volumes = @{}
foreach ($v in Get-CimInstance Win32_LogicalDisk) { $volumes[[string]$v.DeviceID] = $v }
$partitions = @(Get-CimInstance Win32_DiskPartition)
$all = @(Get-CimInstance Win32_DiskDrive | Sort-Object Index | ForEach-Object {
  $drive = $_
  $usb = ($drive.InterfaceType -eq 'USB' -or $drive.PNPDeviceID -like 'USBSTOR*')
  $holdsSystem = $false
  $parts = @($partitions | Where-Object { $_.DiskIndex -eq $drive.Index } | Sort-Object StartingOffset | ForEach-Object {
    $part = $_
    $name = $logical[[string]$part.DeviceID]
    $volume = $(if ($name) { $volumes[[string]$name] } else { $null })
    if ($part.BootPartition -or $name -eq $boot) { $holdsSystem = $true }
    @{
      path = ('Disk ' + $drive.Index + ' / bölüm ' + ($part.Index + 1))
      size = [int64]$part.Size
      kind = $(if ($volume -and $volume.FileSystem) { $volume.FileSystem } else { $part.Type })
      name = $(if ($volume -and $volume.VolumeName) { $volume.VolumeName } else { $null })
      uuid = $(if ($volume -and $volume.VolumeSerialNumber) { $volume.VolumeSerialNumber } else { $null })
      at = $(if ($volume) { $volume.DeviceID } else { $null })
      used = $(if ($volume -and $volume.Size) { [int64]($volume.Size - $volume.FreeSpace) } else { $null })
      free = $(if ($volume -and $volume.Size) { [int64]$volume.FreeSpace } else { $null })
      room = $(if ($volume -and $volume.Size) { [int64]$volume.Size } else { $null })
    }
  })
  @{
    path = $drive.DeviceID
    size = [int64]$drive.Size
    name = $(if ($drive.Model) { $drive.Model.Trim() } else { $null })
    serial = $(if ($drive.SerialNumber) { $drive.SerialNumber.Trim() } else { $null })
    usb = $usb
    loose = ($usb -and -not $holdsSystem)
    fixed = $false
    parts = $parts
    health = $reliability[[string]$drive.Index]
  }
})
ConvertTo-Json -InputObject $all -Depth 6 -Compress
";

/// What starts when somebody logs in, as the system itself keeps it.
const STARTUP: &str = r"
$all = @()
$keys = @(
  @{ path = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run'; id = 'hklm' },
  @{ path = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run'; id = 'hklm32' }
)
foreach ($key in $keys) {
  $one = Get-ItemProperty -Path $key.path -ErrorAction SilentlyContinue
  if ($one) {
    foreach ($p in $one.PSObject.Properties) {
      if ($p.Name -like 'PS*') { continue }
      $all += @{ id = ($key.id + ':' + $p.Name); name = $p.Name; about = 'Kayıt defterindeki açılış girdisi'; command = [string]$p.Value; on = $true; system = $true; part = $false }
    }
  }
}
$folder = Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs\StartUp'
if (Test-Path -LiteralPath $folder) {
  Get-ChildItem -LiteralPath $folder -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -ne 'desktop.ini' } | ForEach-Object {
    $all += @{ id = ('klasor:' + $_.Name); name = $_.BaseName; about = 'Herkesin açılış klasörü'; command = $_.FullName; on = $true; system = $true; part = $false }
  }
}
ConvertTo-Json -InputObject $all -Depth 4 -Compress
";

/// The programs the Start menu offers everyone.
const PROGRAMS: &str = r"
$root = Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs'
$all = @(Get-ChildItem -LiteralPath $root -Recurse -Filter *.lnk -File -ErrorAction SilentlyContinue |
  Where-Object { $_.BaseName -notmatch 'Uninstall|Kaldır' } |
  Sort-Object BaseName -Unique |
  ForEach-Object { @{ id = $_.FullName.Substring($root.Length + 1).Replace('\', '/'); name = $_.BaseName; file = $_.FullName.Replace('\', '/'); package = $null } })
ConvertTo-Json -InputObject $all -Depth 3 -Compress
";

/// Logins, logouts and services that failed in the time asked for.
const EVENTS: &str = r"
$start = [DateTimeOffset]::FromUnixTimeSeconds($from).LocalDateTime
$end = [DateTimeOffset]::FromUnixTimeSeconds($to).LocalDateTime
$unix = { param($t) [DateTimeOffset]::new($t.ToUniversalTime()).ToUnixTimeSeconds() }
$rows = @()
try {
  Get-WinEvent -FilterHashtable @{ LogName = 'Security'; Id = 4624, 4647; StartTime = $start; EndTime = $end } -MaxEvents 400 -ErrorAction Stop | ForEach-Object {
    $p = $_.Properties
    if ($_.Id -eq 4624) {
      $type = [int]$p[8].Value
      $user = [string]$p[5].Value
      if ($type -notin 2, 7, 10, 11 -or $user -match '^(DWM-|UMFD-|SYSTEM$|LOCAL SERVICE$|NETWORK SERVICE$)' -or $user.EndsWith('$')) { return }
      $rows += @{ at = (& $unix $_.TimeCreated); kind = 'login'; name = $user }
    } else {
      $user = [string]$p[1].Value
      if ($user -match '^(DWM-|UMFD-)' -or $user.EndsWith('$')) { return }
      $rows += @{ at = (& $unix $_.TimeCreated); kind = 'logout'; name = $user }
    }
  }
} catch { }
try {
  Get-WinEvent -FilterHashtable @{ LogName = 'System'; Id = 7031, 7034; StartTime = $start; EndTime = $end } -MaxEvents 100 -ErrorAction Stop | ForEach-Object {
    $rows += @{ at = (& $unix $_.TimeCreated); kind = 'failed'; name = [string]$_.Properties[0].Value }
  }
} catch { }
try {
  Get-WinEvent -FilterHashtable @{ LogName = 'System'; Id = 6008, 41; StartTime = $start; EndTime = $end } -MaxEvents 30 -ErrorAction Stop | ForEach-Object {
    $rows += @{ at = (& $unix $_.TimeCreated); kind = 'offline'; name = $null }
  }
} catch { }
$rows = @($rows | Sort-Object { $_.at } -Descending | Select-Object -First 400)
$boots = @()
try {
  $os = Get-CimInstance Win32_OperatingSystem
  $boot = & $unix $os.LastBootUpTime
  if ($boot -le $to) { $boots += @{ from = $boot; to = $null; now = $true; end = $null } }
} catch { }
@{ rows = $rows; on = $boots; more = $false } | ConvertTo-Json -Depth 5 -Compress
";

/// The event log, the newest first, in the shape of the journal's page.
const LOGS: &str = r#"
$syslog = { param($level) switch ($level) { 1 { 2 } 2 { 3 } 3 { 4 } 5 { 7 } default { 6 } } }
$filter = @{ LogName = 'System', 'Application' }
if ($levels.Count) { $filter.Level = $levels }
$bootAt = (Get-CimInstance Win32_OperatingSystem).LastBootUpTime.ToUniversalTime()
if ($boot -lt 0) { $filter.EndTime = $bootAt.ToLocalTime() }
if ($before -gt 0) {
  $cut = [DateTimeOffset]::FromUnixTimeMilliseconds($before).LocalDateTime
  if ($filter.EndTime -and $filter.EndTime -lt $cut) { $cut = $filter.EndTime }
  $filter.EndTime = $cut
}
if ($after -gt 0) { $filter.StartTime = [DateTimeOffset]::FromUnixTimeMilliseconds($after).LocalDateTime }
$ms = { param($t) [DateTimeOffset]::new($t.ToUniversalTime()).ToUnixTimeMilliseconds() }
$found = @()
$scanned = 0
# A page without a text to find is quick to fill; looking for something reads far back.
$max = $(if ($unit -or $find) { 4000 } else { 600 })
try {
  $events = Get-WinEvent -FilterHashtable $filter -MaxEvents $max -ErrorAction Stop
  $scanned = @($events).Count
  foreach ($e in $events) {
    $at = & $ms $e.TimeCreated
    if ($before -gt 0 -and $at -ge $before) { continue }
    if ($after -gt 0 -and $at -le $after) { continue }
    if ((& $syslog $e.Level) -gt $level) { continue }
    $text = $(if ($e.Message) { ($e.Message -split "`r?`n")[0] } else { '' })
    if ($unit) {
      $name = $unit -replace '\.service$', ''
      $pattern = '*' + [System.Management.Automation.WildcardPattern]::Escape($name) + '*'
      if (-not ($e.ProviderName -eq $name -or $text -like $pattern)) { continue }
    }
    if ($find) {
      $pattern = '*' + [System.Management.Automation.WildcardPattern]::Escape($find) + '*'
      if (-not ($text -like $pattern -or $e.ProviderName -like $pattern)) { continue }
    }
    $found += @{
      cursor = ('t' + $at)
      at = $at
      level = (& $syslog $e.Level)
      who = $e.ProviderName
      unit = $null
      text = $(if ($text.Length -gt 4000) { $text.Substring(0, 4000) } else { $text })
    }
    if ($after -le 0 -and $found.Count -gt $page) { break }
  }
} catch { }
$more = $false
if ($after -gt 0) {
  $found = @($found | Sort-Object { $_.at } | Select-Object -First $page)
  $found = @($found | Sort-Object { $_.at } -Descending)
  $more = ($found.Count -ge $page)
} else {
  # More than the scan looked at may be there when it was cut short.
  $more = ($found.Count -gt $page -or ($found.Count -gt 0 -and $scanned -ge $max))
  $found = @($found | Select-Object -First $page)
}
@{ rows = $found; more = $more; tail = $null } | ConvertTo-Json -Depth 4 -Compress
"#;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    async fn ask(part: &str, what: &str, with: &Value) -> Value {
        answer(part, what, with).await.unwrap()
    }

    #[tokio::test]
    async fn the_machine_says_what_it_is() {
        let said = ask("system", "get", &json!({})).await;
        assert_ne!(said["name"].as_str().unwrap(), "");
        assert!(said["system"].as_str().unwrap().contains("Windows"));
        assert!(said["cores"].as_u64().unwrap() >= 1);
        assert!(said["clock"]["now"].as_u64().unwrap() > 1_700_000_000);
        assert!(said["zones"].as_array().unwrap().len() > 10);
        assert!(said["keyboard"].is_null());
    }

    #[tokio::test]
    async fn the_health_page_has_every_part_it_reads() {
        let said = ask("health", "get", &json!({})).await;
        for part in ["failed", "heat", "boots", "killed", "memory", "usb"] {
            assert!(said[part].is_array(), "{part}: {said}");
        }
        assert!(said["start"].is_null());
        let boots = said["boots"].as_array().unwrap();
        assert!(boots[0]["now"].as_bool().unwrap());
        assert!(boots[0]["from"].as_u64().unwrap() > 1_700_000_000);
    }

    #[tokio::test]
    async fn the_disks_come_with_their_partitions() {
        let said = ask("disks", "get", &json!({})).await;
        let disks = said.as_array().unwrap();
        assert!(!disks.is_empty(), "{said}");
        assert!(disks[0]["size"].as_u64().unwrap() > 1_000_000_000);
        assert!(disks[0]["parts"].is_array());
        assert_eq!(disks[0]["loose"], false);
        assert!(disks[0].get("health").is_some());
    }

    #[tokio::test]
    async fn what_starts_and_what_is_installed_are_lists() {
        assert!(ask("startup", "get", &json!({})).await.is_array());
        let programs = ask("programs", "list", &json!({})).await;
        assert!(programs.is_array());
        if let Some(first) = programs.as_array().unwrap().first() {
            let id = first["id"].as_str().unwrap();
            assert!(id.to_ascii_lowercase().ends_with(".lnk"), "{id}");
        }
    }

    #[tokio::test]
    async fn the_log_pages_in_both_directions() {
        let newest = ask("logs", "read", &json!({})).await;
        let rows = newest["rows"].as_array().unwrap();
        assert!(!rows.is_empty(), "{newest}");
        assert!(rows[0]["cursor"].as_str().unwrap().starts_with('t'));
        assert!(rows[0]["at"].as_u64().unwrap() >= rows[rows.len() - 1]["at"].as_u64().unwrap());
        // Older than the last one it gave.
        let last = rows[rows.len() - 1]["cursor"].clone();
        let older = ask("logs", "read", &json!({ "before": last })).await;
        let older_rows = older["rows"].as_array().unwrap();
        assert!(
            older_rows
                .iter()
                .all(|r| r["at"].as_u64() < rows[rows.len() - 1]["at"].as_u64())
        );
        // Newer than the first: none, or only what came since.
        let first = rows[0]["cursor"].clone();
        let newer = ask("logs", "read", &json!({ "after": first })).await;
        assert!(newer["rows"].is_array());
    }

    #[tokio::test]
    async fn a_cursor_that_is_not_one_is_refused_and_the_events_need_a_span() {
        let wrong = answer("logs", "read", &json!({ "before": "'; calc; '" })).await;
        assert_eq!(wrong.unwrap_err().code, "istek");
        assert_eq!(
            answer("events", "get", &json!({})).await.unwrap_err().code,
            "istek"
        );
        let now = 1_798_000_000u64;
        let said = ask("events", "get", &json!({ "from": now - 86_400, "to": now })).await;
        assert!(said["rows"].is_array() && said["on"].is_array());
        assert_eq!(said["more"], false);
    }

    #[tokio::test]
    async fn the_times_of_the_log_are_the_real_ones() {
        let said = ask("logs", "read", &json!({})).await;
        let at = said["rows"][0]["at"].as_u64().unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        // The newest line is not from the future and not days old.
        assert!(u128::from(at) <= now + 60_000, "{at} {now}");
        assert!(u128::from(at) + 30 * 86_400_000 > now, "{at} {now}");
        let past = ask("events", "get", &json!({ "from": 1, "to": 2 })).await;
        assert_eq!(past["on"].as_array().unwrap().len(), 0);
    }

    #[tokio::test]
    async fn typographic_quotes_and_brackets_stay_inside_the_text() {
        for find in ["Ali\u{2019}nin; Stop-Computer; \u{2019}", "[abc", "a*b?c"] {
            let said = ask("logs", "read", &json!({ "find": find, "unit": find })).await;
            assert!(said["rows"].is_array(), "{find}");
        }
    }

    #[tokio::test]
    async fn the_log_search_is_text_not_script() {
        let said = ask(
            "logs",
            "read",
            &json!({ "find": "'; Remove-Item C:\\x; '" }),
        )
        .await;
        assert!(said["rows"].is_array());
    }
}
