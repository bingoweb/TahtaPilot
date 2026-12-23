//! The pages that tell about what is around the board and who uses it:
//! accounts, printers, Bluetooth, the firewall, the network and the
//! scheduled tasks. They only read; what changes accounts and printers is in
//! files of its own, and what could cut the board off is not offered yet.

use std::time::Duration;

use super::{Answer, Failure, cache, shell};

const WITHIN: Duration = Duration::from_secs(60);

pub async fn answer(part: &str, what: &str) -> Answer {
    let (key, seconds, script) = match (part, what) {
        ("users", "get") => ("users", 15, format!("{ACCOUNTS}\n{USERS}")),
        ("login", "get") => ("login", 15, format!("{ACCOUNTS}\n{LOGIN}")),
        ("printers", "get") => ("printers", 15, format!("{WHY}\n{PRINTERS}")),
        ("bluetooth", "get") => ("bluetooth", 15, BLUETOOTH.to_owned()),
        ("wall", "get") => ("wall", 20, WALL.to_owned()),
        ("net", "get") => ("net", 10, NET.to_owned()),
        ("net", "scan") => ("net-scan", 20, SCAN.to_owned()),
        ("timers", "list") => ("timers", 60, format!("{UNIX}\n{TIMERS}")),
        _ => return Err(Failure::new("desteklenmiyor", format!("{part}.{what}"))),
    };
    cache::get(key, Duration::from_secs(seconds), async move {
        shell::json(&script, WITHIN).await
    })
    .await
}

/// Asks what the pages ask first, so that the first page opens at once.
pub async fn warm() {
    for (part, what) in [("printers", "get"), ("timers", "list"), ("users", "get")] {
        let _ = answer(part, what).await;
    }
}

/// The accounts of this computer: who may do what, and who is at it. The
/// system's own accounts are known by the end of their number, as their names
/// are in its language. Whether one has a password is not to be found out.
const ACCOUNTS: &str = r"
$admins = @{}
try {
  $sid = New-Object System.Security.Principal.SecurityIdentifier 'S-1-5-32-544'
  $group = $sid.Translate([System.Security.Principal.NTAccount]).Value.Split('\')[1]
  foreach ($m in ([ADSI]('WinNT://./' + $group + ',group')).Invoke('Members')) {
    $admins[[string]$m.GetType().InvokeMember('Name', 'GetProperty', $null, $m, $null)] = $true
  }
} catch { }
$here = ''
try { $here = [string](Get-CimInstance Win32_ComputerSystem -Property UserName).UserName } catch { }
$people = @(Get-CimInstance Win32_UserAccount -Filter 'LocalAccount=True' -Property Name,FullName,Disabled,Lockout,SID |
  Where-Object { $_.SID -notmatch '-50[134]$' -and -not ($_.Disabled -and $_.SID -like '*-500') } |
  ForEach-Object {
    @{
      user = $_.Name
      name = $(if ($_.FullName) { $_.FullName } else { $_.Name })
      admin = [bool]$admins[$_.Name]
      locked = [bool]($_.Disabled -or $_.Lockout)
      bare = $null
      since = $null
      here = ($here -ne '' -and $here.EndsWith('\' + $_.Name))
    }
  })
";

const USERS: &str = "ConvertTo-Json -InputObject $people -Depth 4 -Compress";

const LOGIN: &str = r"
$auto = $null
$key = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon' -ErrorAction SilentlyContinue
if ($key -and $key.AutoAdminLogon -eq '1' -and $key.DefaultUserName) { $auto = [string]$key.DefaultUserName }
ConvertTo-Json -InputObject @{ auto = $auto; users = $people } -Depth 5 -Compress
";

/// `DetectedErrorState` of `Win32_Printer`, in the page's words.
const WHY: &str = r"
$why = @{ 3 = 'Kağıt az'; 4 = 'Kağıt bitti'; 5 = 'Toner az'; 6 = 'Toner bitti'; 7 = 'Kapak açık'; 8 = 'Kağıt sıkıştı'; 9 = 'Yazıcı çevrim dışı'; 10 = 'Bakım istiyor'; 11 = 'Çıktı gözü dolu' }
";

/// Printers and what waits to be printed. The printers' own cmdlets load
/// a module for seconds; the classes are asked directly.
const PRINTERS: &str = r"
$state = @{ 3 = 'idle'; 4 = 'printing'; 5 = 'printing'; 6 = 'paused'; 7 = 'paused' }
$mine = $null
try {
  $user = [string](Get-CimInstance Win32_ComputerSystem -Property UserName).UserName
  if ($user) {
    $sid = (New-Object System.Security.Principal.NTAccount $user).Translate([System.Security.Principal.SecurityIdentifier]).Value
    $device = (Get-ItemProperty ('Registry::HKEY_USERS\' + $sid + '\Software\Microsoft\Windows NT\CurrentVersion\Windows')).Device
    if ($device) { $mine = ($device -split ',')[0] }
  }
} catch { }
$printers = @(Get-CimInstance Win32_Printer | ForEach-Object {
  $held = ($_.WorkOffline -or $_.ExtendedPrinterStatus -eq 8 -or ($_.PrinterState -band 1))
  $s = $(if ($held) { 'paused' } elseif ($state.ContainsKey([int]$_.PrinterStatus)) { $state[[int]$_.PrinterStatus] } else { 'unknown' })
  @{
    id = $_.Name
    name = $_.Name
    state = $s
    why = $(if ($_.DetectedErrorState -and $why.ContainsKey([int]$_.DetectedErrorState)) { $why[[int]$_.DetectedErrorState] } elseif ($_.WorkOffline) { 'Yazıcı çevrim dışı' } else { $null })
    main = [bool]$(if ($mine) { $_.Name -eq $mine } else { $_.Default })
    auto = $false
    at = [string]$_.PortName
  }
})
$jobs = @(Get-CimInstance Win32_PrintJob -Property Name,JobId,Owner,Size,TimeSubmitted -ErrorAction SilentlyContinue | ForEach-Object {
  @{
    id = [string]$_.Name
    printer = ($_.Name -replace ',\s*\d+$', '')
    user = [string]$_.Owner
    size = [int64]$_.Size
    when = $(if ($_.TimeSubmitted) { $_.TimeSubmitted.ToString('yyyy-MM-dd HH:mm') } else { '' })
  }
})
ConvertTo-Json -InputObject @{ printers = $printers; jobs = $jobs } -Depth 5 -Compress
";

/// The radio and what is paired with it. A paired device's entry says "OK"
/// also while it is away, so whether it is connected is not told.
const BLUETOOTH: &str = r#"
$service = Get-CimInstance Win32_Service -Filter "Name='bthserv'" -Property State,StartMode
$running = ($service -and $service.State -eq 'Running')
$all = @(Get-CimInstance Win32_PnPEntity -Filter "PNPClass='Bluetooth'" -Property Name,PNPDeviceID,Status)
$radio = @($all | Where-Object { $_.PNPDeviceID -match '^(USB|PCI|ACPI|ROOT)\\' -and $_.Name -notmatch 'Enumerator|Enumeration|Transport' })
$devices = @($all | Where-Object { $_.PNPDeviceID -match '^BTH(ENUM|LE)\\DEV_' } | ForEach-Object {
  $mac = ($_.PNPDeviceID -replace '^.*DEV_([0-9A-F]{12}).*$', '$1')
  @{
    id = $mac
    name = $_.Name
    kind = $null
    paired = $true
    connected = $null
    battery = $null
  }
})
ConvertTo-Json -InputObject @{
  stopped = (-not $running)
  card = ($radio.Count -gt 0)
  on = ($running -and $radio.Count -gt 0 -and ($radio | Where-Object { $_.Status -eq 'OK' }).Count -gt 0)
  devices = $devices
} -Depth 5 -Compress
"#;

/// The firewall: whether it is on for the networks the board is on, which
/// doors are open and which of them it lets through. The rules are read as
/// the system keeps them; asking for each through its own objects takes long.
const WALL: &str = r"
$fw = New-Object -ComObject HNetCfg.FwPolicy2
$now = [int]$fw.CurrentProfileTypes
$on = $false
$here = @()
foreach ($bit in 1, 2, 4) {
  if (-not ($now -band $bit)) { continue }
  $here += @{ 1 = 'Domain'; 2 = 'Private'; 4 = 'Public' }[$bit]
  if ($fw.FirewallEnabled($bit)) { $on = $true }
}
$policy = 'HKLM:\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy'
$allow = @()
$deny = @()
$rules = Get-ItemProperty -Path (Join-Path $policy 'FirewallRules') -ErrorAction SilentlyContinue
if ($rules) {
  foreach ($p in $rules.PSObject.Properties) {
    $t = [string]$p.Value
    if ($t -notlike 'v2*' -or $t -notmatch '\|Action=(Allow|Block)\|' -or $t -notmatch '\|Active=TRUE\|' -or $t -notmatch '\|Dir=In\|') { continue }
    # A rule of an app from the store holds for that app alone.
    if ($t -match '\|(LUOwn|LUAuth|PFN)=') { continue }
    $profiles = @([regex]::Matches($t, '\|Profile=([^|]+)') | ForEach-Object { $_.Groups[1].Value })
    if ($profiles.Count -gt 0 -and @($profiles | Where-Object { $here -contains $_ }).Count -eq 0) { continue }
    $ports = @([regex]::Matches($t, '\|LPort(?:2_\d+)?=([^|]+)') | ForEach-Object { $_.Groups[1].Value -split ',' })
    $app = $null; $service = $null; $proto = $null
    if ($t -match '\|App=([^|]+)\|') { $app = [Environment]::ExpandEnvironmentVariables($Matches[1]) }
    if ($t -match '\|Svc=([^|]+)\|') { $service = $Matches[1] }
    if ($t -match '\|Protocol=(\d+)\|') { $proto = [int]$Matches[1] }
    $rule = @{ ports = $ports; app = $app; service = $service; proto = $proto }
    if ($t -match '\|Action=Block\|') { $deny += $rule } else { $allow += $rule }
  }
}
$hosted = @{}
foreach ($s in Get-CimInstance Win32_Service -Filter 'ProcessId>0' -Property Name,ProcessId) { $hosted[[int]$s.ProcessId] += @($s.Name) }
$names = @{}
Get-Process | ForEach-Object { $names[[int]$_.Id] = @{ name = $_.ProcessName; path = $(try { $_.Path } catch { $null }) } }
# Whether a rule speaks of the listener in hand.
$fits = {
  param($a)
  if ($null -ne $a.proto -and $a.proto -ne 256 -and $a.proto -ne $proto) { return $false }
  if ($a.ports.Count -gt 0 -and @($a.ports | Where-Object { $_ -eq '*' -or $_ -eq [string]$port -or ($_ -match '^(\d+)-(\d+)$' -and $port -ge [int]$Matches[1] -and $port -le [int]$Matches[2]) }).Count -eq 0) { return $false }
  if ($null -ne $a.app -and -not (($a.app -eq 'System' -and $pid_ -eq 4) -or ($path -and $a.app -eq $path))) { return $false }
  if ($null -ne $a.service -and -not (($a.service -eq '*' -and $hosted.ContainsKey($pid_)) -or ($hosted[$pid_] -contains $a.service))) { return $false }
  return $true
}
$rows = @{}
foreach ($line in (& netstat.exe -ano)) {
  $f = ($line.Trim() -split '\s+')
  if ($f.Count -lt 4) { continue }
  $kind = $f[0].ToLower()
  if ($kind -eq 'tcp') {
    if ($f.Count -lt 5 -or $f[2] -notmatch '^(0\.0\.0\.0|\[::\]):0$') { continue }
    $pid_ = [int]$f[4]
  } elseif ($kind -eq 'udp') { $pid_ = [int]$f[3] } else { continue }
  $at = $f[1]; $port = [int]($at.Substring($at.LastIndexOf(':') + 1)); $host_ = $at.Substring(0, $at.LastIndexOf(':'))
  if ($port -eq 0) { continue }
  $far = -not ($host_ -match '^(127\.|\[::1\])')
  $proto = $(if ($kind -eq 'tcp') { 6 } else { 17 })
  $proc = $names[$pid_]
  $name = $(if ($proc) { $proc.name } else { 'sistem' })
  $key = ($kind + ':' + $port)
  if (-not $rows.ContainsKey($key)) {
    $rows[$key] = @{ port = $port; kind = $kind; programs = @(); far = $false; open = $false; needed = $false; blocked = $false }
  }
  $row = $rows[$key]
  if ($row.programs -notcontains $name) { $row.programs += $name }
  if ($far) { $row.far = $true }
  # Without them the board gets no address.
  if ($name -like 'tahtapilot*' -or ($kind -eq 'udp' -and ($port -eq 68 -or $port -eq 546))) { $row.needed = $true }
  if (-not $on) { $row.open = $true }
  if (-not $on) { continue }
  $path = $(if ($proc) { $proc.path } else { $null })
  if (@($deny | Where-Object { & $fits $_ }).Count -gt 0) { $row.blocked = $true }
  if (-not $row.open -and @($allow | Where-Object { & $fits $_ }).Count -gt 0) { $row.open = $true }
}
# A rule that blocks wins over every rule that lets in.
foreach ($row in $rows.Values) {
  if ($row.blocked) { $row.open = $false }
  $row.Remove('blocked')
}
$list = @($rows.Values | Where-Object { $_.far } | Sort-Object { $_.port })
ConvertTo-Json -InputObject @{ on = $on; trial = $false; dropped = $null; rows = $list } -Depth 6 -Compress
";

/// The network cards with what they hold, and the saved wireless networks.
const NET: &str = r#"
$configs = @{}
foreach ($c in Get-CimInstance Win32_NetworkAdapterConfiguration -Property Index,IPAddress,IPSubnet,DefaultIPGateway,DNSServerSearchOrder,DHCPEnabled) { $configs[[int]$c.Index] = $c }
$wlan = [bool](Get-CimInstance Win32_Service -Filter "Name='WlanSvc'" -Property Name)
$state = @{ 0 = 'disconnected'; 1 = 'connecting'; 2 = 'connected'; 3 = 'disconnected'; 4 = 'unavailable'; 5 = 'unavailable'; 6 = 'unavailable'; 7 = 'unavailable'; 8 = 'connecting'; 9 = 'connecting'; 10 = 'connecting'; 11 = 'unavailable'; 12 = 'connecting' }
$devices = @(); $saved = @()
foreach ($a in Get-CimInstance Win32_NetworkAdapter -Filter 'PhysicalAdapter=True' -Property Index,Name,NetConnectionID,NetConnectionStatus,GUID,AdapterType) {
  if ($a.Name -match 'Bluetooth|Virtual|Miniport') { continue }
  $c = $configs[[int]$a.Index]
  $wifi = ($a.Name -match 'Wi-?Fi|Wireless|WLAN|802\.11' -or $a.NetConnectionID -match 'Wi-?Fi|Wireless|WLAN|Kablosuz')
  $kind = $(if ($wifi) { 'wifi' } else { 'ethernet' })
  $address = @(); if ($c -and $c.IPAddress) { $address = @($c.IPAddress | Where-Object { $_ -match '^\d+\.\d+\.\d+\.\d+$' } | ForEach-Object { $_ }) }
  $gateway = $(if ($c -and $c.DefaultIPGateway) { [string]@($c.DefaultIPGateway)[0] } else { $null })
  $dns = @(); if ($c -and $c.DNSServerSearchOrder) { $dns = @($c.DNSServerSearchOrder | ForEach-Object { [string]$_ }) }
  $devices += @{
    device = [string]$a.NetConnectionID
    kind = $kind
    state = $(if ($state.ContainsKey([int]$a.NetConnectionStatus)) { $state[[int]$a.NetConnectionStatus] } else { 'disconnected' })
    uuid = $(if (-not $wifi -and $a.NetConnectionStatus -eq 2) { [string]$a.GUID } else { $null })
    address = $address
    gateway = $gateway
    dns = $dns
    hardware = [string]$a.Name
    name = $(if ($wifi) { $null } else { [string]$a.NetConnectionID })
  }
  if (-not $wifi -and $a.NetConnectionStatus -eq 2 -and $c) {
    # As the form takes them: the first address with its length, and only the
    # name servers given by hand.
    $first = ''
    for ($n = 0; $c.IPAddress -and $c.IPSubnet -and $n -lt @($c.IPAddress).Count -and -not $first; $n++) {
      if ($c.IPAddress[$n] -match '^\d+\.\d+\.\d+\.\d+$') {
        $ones = (([ipaddress]$c.IPSubnet[$n]).GetAddressBytes() | ForEach-Object { [Convert]::ToString($_, 2) }) -join ''
        $first = $c.IPAddress[$n] + '/' + ($ones -replace '0', '').Length
      }
    }
    $kept = Get-ItemProperty ('HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\' + $a.GUID) -ErrorAction SilentlyContinue
    $saved += @{
      uuid = [string]$a.GUID; name = [string]$a.NetConnectionID; kind = 'ethernet'; auto = $true; active = $true
      method = $(if ($c.DHCPEnabled) { 'auto' } else { 'manual' })
      address = $first; gateway = [string]$gateway; dns = @(([string]$kept.NameServer) -split '[ ,]+' | Where-Object { $_ })
    }
  }
}
$active = $null
if ($wlan) {
  $line = (& netsh.exe wlan show interfaces) | Where-Object { $_ -match '^\s*SSID\s*:' } | Select-Object -First 1
  if ($line) { $active = ($line -replace '^\s*SSID\s*:\s*', '').Trim() }
  $folder = Join-Path $env:ProgramData 'Microsoft\Wlansvc\Profiles\Interfaces'
  if (Test-Path -LiteralPath $folder) {
    foreach ($f in Get-ChildItem -LiteralPath $folder -Recurse -Filter *.xml -File -ErrorAction SilentlyContinue) {
      try {
        $x = [xml](Get-Content -LiteralPath $f.FullName -Raw)
        $p = $x.WLANProfile
        $saved += @{
          uuid = [string]$p.name; name = [string]$p.name; kind = 'wifi'; auto = ($p.connectionMode -eq 'auto')
          active = ($active -and $p.name -eq $active); method = 'auto'; address = ''; gateway = ''; dns = @()
        }
      } catch { }
    }
  }
}
ConvertTo-Json -InputObject @{ devices = $devices; saved = $saved; wifi = $wlan; trial = $null } -Depth 6 -Compress
"#;

/// The wireless networks in reach.
const SCAN: &str = r"
$lines = @(& netsh.exe wlan show networks mode=bssid)
$active = $null
$now = (& netsh.exe wlan show interfaces) | Where-Object { $_ -match '^\s*SSID\s*:' } | Select-Object -First 1
if ($now) { $active = ($now -replace '^\s*SSID\s*:\s*', '').Trim() }
$found = @{}
for ($i = 0; $i -lt $lines.Count; $i++) {
  if ($lines[$i] -match '^\s*SSID\s+\d+\s*:\s*(.*)$') {
    $name = $Matches[1].Trim()
    $security = $(if ($i + 2 -lt $lines.Count) { ($lines[$i + 2] -replace '^[^:]*:\s*', '').Trim() } else { '' })
    $best = 0
    for ($j = $i + 1; $j -lt $lines.Count -and $lines[$j] -notmatch '^\s*SSID\s+\d+'; $j++) {
      # Turkish writes the sign before the number.
      if ($lines[$j] -match ':\s*(?:%\s*(\d+)|(\d+)\s*%)') { $best = [math]::Max($best, [int]($Matches[1] + $Matches[2])) }
    }
    if ($name -and (-not $found.ContainsKey($name) -or $found[$name].signal -lt $best)) {
      $found[$name] = @{ name = $name; signal = $best; security = $(if ($security -match 'Open|Açık') { '' } else { $security }); used = ($name -eq $active) }
    }
  }
}
ConvertTo-Json -InputObject @($found.Values | Sort-Object { -$_.signal }) -Depth 4 -Compress
";

/// A time of the system, which is local, as seconds since 1970.
const UNIX: &str = r"
$unix = { param($t) if ($t -and $t.Year -gt 1999) { ([DateTimeOffset]$t).ToUnixTimeSeconds() } else { $null } }
";

/// What the system starts by itself at its time; its own tasks are left
/// out, the ones people and programs added are shown.
const TIMERS: &str = r"
$tasks = @(Get-ScheduledTask | Where-Object { $_.TaskPath -notlike '\Microsoft\*' })
$all = @($tasks | ForEach-Object {
  $info = $_ | Get-ScheduledTaskInfo -ErrorAction SilentlyContinue
  $act = $_.Actions | Select-Object -First 1
  @{
    name = ($_.TaskPath + $_.TaskName).TrimStart('\')
    about = $(if ($_.Description) { [string]$_.Description } else { $null })
    start = $(if ($_.State -ne 'Disabled') { 'enabled' } else { 'disabled' })
    on = ($_.State -ne 'Disabled')
    kept = ($_.TaskName -like 'TahtaPilot*')
    task = $false
    next = $(if ($info) { & $unix $info.NextRunTime } else { $null })
    last = $(if ($info) { & $unix $info.LastRunTime } else { $null })
    does = $(if ($act -and $act.Execute) { [string]$act.Execute } else { $null })
  }
})
ConvertTo-Json -InputObject $all -Depth 4 -Compress
";

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_accounts_have_the_pages_words() {
        let people = answer("users", "get").await.unwrap();
        let people = people.as_array().unwrap();
        assert_ne!(people.len(), 0);
        for p in people {
            for key in ["user", "name", "admin", "locked", "bare", "here"] {
                assert!(p.get(key).is_some(), "{key} in {p}");
            }
        }
        let login = answer("login", "get").await.unwrap();
        assert!(login["users"].is_array());
        assert!(login.get("auto").is_some());
    }

    #[tokio::test]
    async fn the_printers_have_the_pages_words() {
        let said = answer("printers", "get").await.unwrap();
        assert!(said["jobs"].is_array(), "{said}");
        for p in said["printers"].as_array().unwrap() {
            assert!(p["main"].is_boolean() && p["state"].is_string(), "{p}");
        }
    }

    #[tokio::test]
    async fn the_network_and_the_door_pages_have_the_pages_words() {
        let net = answer("net", "get").await.unwrap();
        assert!(net["devices"].is_array() && net["saved"].is_array());
        assert!(net["trial"].is_null());
        let wall = answer("wall", "get").await.unwrap();
        assert!(wall["on"].is_boolean());
        for row in wall["rows"].as_array().unwrap() {
            assert!(row["port"].is_u64() && row["programs"].is_array(), "{row}");
        }
    }

    #[tokio::test]
    async fn a_printers_trouble_is_named_as_the_system_numbers_it() {
        let script = format!(
            "{WHY}\nConvertTo-Json -InputObject @($why[4], $why[6], $why[7], $why[8]) -Compress"
        );
        let said = shell::json(&script, WITHIN).await.unwrap();
        assert_eq!(
            said,
            serde_json::json!(["Kağıt bitti", "Toner bitti", "Kapak açık", "Kağıt sıkıştı"])
        );
    }

    #[tokio::test]
    async fn a_local_time_is_told_as_the_worlds_seconds() {
        let script = format!("{UNIX}\nConvertTo-Json -InputObject (& $unix (Get-Date)) -Compress");
        let said = shell::json(&script, WITHIN).await.unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert!(said.as_u64().unwrap().abs_diff(now) < 60, "{said} {now}");
    }

    #[tokio::test]
    async fn printers_bluetooth_and_tasks_are_lists() {
        let printing = answer("printers", "get").await.unwrap();
        assert!(printing["printers"].is_array() && printing["jobs"].is_array());
        let radio = answer("bluetooth", "get").await.unwrap();
        assert!(radio["stopped"].is_boolean() && radio["devices"].is_array());
        let timers = answer("timers", "list").await.unwrap();
        assert!(timers.is_array());
        assert_eq!(
            answer("net", "set").await.unwrap_err().code,
            "desteklenmiyor"
        );
    }

    /// The script of the network page against a connected wired card, which
    /// this PC may not have.
    #[tokio::test]
    async fn a_connected_wired_card_is_told_as_the_form_takes_it() {
        let world = r"
function Get-CimInstance {
  param([Parameter(Position=0)]$ClassName, $Property, $Filter)
  $all = switch ($ClassName) {
    'Win32_NetworkAdapterConfiguration' {
      [pscustomobject]@{ Index = 1; IPAddress = @('10.0.0.5', 'fe80::1'); IPSubnet = @('255.255.254.0', '64'); DefaultIPGateway = @('10.0.0.1'); DNSServerSearchOrder = @('10.0.0.1'); DHCPEnabled = $true }
      [pscustomobject]@{ Index = 2; IPAddress = $null; IPSubnet = $null; DefaultIPGateway = $null; DNSServerSearchOrder = $null; DHCPEnabled = $false }
    }
    'Win32_NetworkAdapter' {
      [pscustomobject]@{ Index = 1; Name = 'Kart'; NetConnectionID = 'Ethernet'; NetConnectionStatus = 2; GUID = '{8D3C2F10-1A2B-4C3D-9E8F-0123456789AB}'; AdapterType = 'Ethernet' }
      # Lent to a virtual switch: connected, with no address of its own.
      [pscustomobject]@{ Index = 2; Name = 'Kart 2'; NetConnectionID = 'Ethernet 2'; NetConnectionStatus = 2; GUID = '{9D3C2F10-1A2B-4C3D-9E8F-0123456789AB}'; AdapterType = 'Ethernet' }
    }
  }
  if ($Property) { $all | Select-Object -Property $Property } else { $all }
}
function Get-ItemProperty { [pscustomobject]@{ NameServer = '' } }
";
        let net = super::shell::json(
            &format!("{world}{}", super::NET),
            std::time::Duration::from_secs(60),
        )
        .await
        .unwrap();
        let saved = &net["saved"][0];
        assert_eq!(saved["address"], "10.0.0.5/23", "{net}");
        assert_eq!(saved["method"], "auto");
        assert!(saved["dns"].as_array().is_some_and(Vec::is_empty), "{net}");
        assert_eq!(net["devices"][0]["uuid"], saved["uuid"]);
        assert_eq!(net["saved"][1]["address"], "", "{net}");
    }
}
