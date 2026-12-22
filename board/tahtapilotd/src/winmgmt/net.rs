//! The network of a Windows board: the address of a card, and whether the way
//! to the internet works. A change of address goes back by itself unless the
//! page, still connected, keeps it (ADR 0048).

use std::fmt::Write as _;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use reqwest::Url;
use serde_json::{Value, json};

use super::{Answer, Failure, cache, shell, trial, wall};

const NAME: &str = "ag";
/// As the page says it.
const SECONDS: u32 = 90;
const WITHIN: Duration = Duration::from_secs(60);
/// A page the school network surely lets through, and a large file of the
/// Pardus store to measure the line with: as on Pardus.
const PAGE: &str = "https://www.eba.gov.tr/";
const HOST: &str = "www.eba.gov.tr";
const LARGE: &str = "http://depo.etap.org.tr/pardus/dists/yirmiuc-deb/main/Contents-amd64.gz";

static HOME: OnceLock<(PathBuf, Vec<Url>)> = OnceLock::new();
static CHANGE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static UNTIL: Mutex<Option<Instant>> = Mutex::new(None);

pub(crate) fn start(state_dir: &std::path::Path, servers: &[Url]) {
    let _ = HOME.set((state_dir.to_owned(), servers.to_vec()));
    trial::on_start(state_dir, NAME);
}

/// What `net.get` says of a change that waits for its answer.
pub(super) async fn waiting() -> Value {
    let Some((dir, _)) = HOME.get() else {
        return Value::Null;
    };
    if trial::stale(dir, NAME).await
        && let Ok(_one) = CHANGE.try_lock()
    {
        trial::waiting(dir, NAME).await;
    }
    if !trial::left_over(dir, NAME) {
        return Value::Null;
    }
    let until = *UNTIL.lock().unwrap_or_else(PoisonError::into_inner);
    let left = until.map_or(0, |u| u.saturating_duration_since(Instant::now()).as_secs());
    // While it is being made there is nothing to say yes to.
    json!({ "left": left, "ready": CHANGE.try_lock().is_ok() })
}

pub(super) async fn answer(verb: &str, with: &Value) -> Answer {
    let Some((dir, servers)) = HOME.get() else {
        return Err(Failure::new("program", "durum klasörü yok"));
    };
    if verb == "check" {
        return Ok(check(servers).await);
    }
    let _one = CHANGE.lock().await;
    let done = match verb {
        "set" => {
            if trial::waiting(dir, NAME).await {
                return Err(Failure::new("ag-denemesi", ""));
            }
            let guid = guid(with)?;
            let wanted = asked(with)?;
            let state = shell::run_with(STATE, &[("TP_GUID", guid)], WITHIN)
                .await
                .map_err(told)?;
            let state: Value =
                serde_json::from_str(&state).map_err(|e| Failure::new("program", e.to_string()))?;
            let undo = configure(guid, &Setting::of(&state));
            trial::lay(dir, NAME, &undo, SECONDS).await?;
            *UNTIL.lock().unwrap_or_else(PoisonError::into_inner) =
                Some(Instant::now() + Duration::from_secs(u64::from(SECONDS)));
            if let Err(e) = shell::run(&configure(guid, &wanted), WITHIN).await {
                trial::back(dir, NAME).await?;
                Err(e)
            } else {
                Ok(json!({ "seconds": SECONDS }))
            }
        }
        "keep" => {
            if !trial::left_over(dir, NAME) {
                return Err(Failure::new("ag-geri-dondu", ""));
            }
            // Only a new way to the server says anything of the next one. The
            // timer takes it back when there is none.
            if !wall::reached(servers).await {
                return Err(Failure::new("ag-ulasmaz", ""));
            }
            match trial::keep(dir, NAME).await {
                Err(e) if e.code == "geri-dondu" => Err(Failure::new("ag-geri-dondu", "")),
                other => other.map(|()| Value::Null),
            }
        }
        "back" => {
            if !trial::left_over(dir, NAME) {
                return Err(Failure::new("ag-geri-dondu", ""));
            }
            trial::back(dir, NAME).await.map(|()| Value::Null)
        }
        _ => Err(Failure::new("bilinmiyor", verb)),
    };
    cache::forget("net");
    done
}

fn told(e: Failure) -> Failure {
    if e.detail.contains("TP:yok") {
        Failure::new("yok", "")
    } else {
        e
    }
}

/// A card's own number, as `{8D3C…}`.
fn guid(with: &Value) -> Result<&str, Failure> {
    let guid = with["uuid"].as_str().unwrap_or_default();
    let inner = guid.strip_prefix('{').and_then(|g| g.strip_suffix('}'));
    let fits = inner
        .is_some_and(|g| g.len() == 36 && g.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit()));
    fits.then_some(guid).ok_or_else(|| Failure::wrong("uuid"))
}

/// How a card gets its address.
#[derive(Debug, PartialEq)]
struct Setting {
    /// Empty: from the network.
    addresses: Vec<(Ipv4Addr, u8)>,
    gateway: Option<Ipv4Addr>,
    /// Empty: what the network says.
    dns: Vec<Ipv4Addr>,
}

impl Setting {
    /// As `STATE` read it.
    fn of(state: &Value) -> Self {
        let ip = |v: &Value| v.as_str().and_then(|t| t.parse::<Ipv4Addr>().ok());
        let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
        let mut addresses = Vec::new();
        if state["dhcp"] != "Enabled" {
            for one in list(&state["addresses"]) {
                let bits = one["bits"].as_u64().and_then(|b| u8::try_from(b).ok());
                addresses.extend(ip(&one["ip"]).zip(bits));
            }
        }
        let gateway = ip(&state["gateway"]).filter(|g| !g.is_unspecified());
        Self {
            gateway: gateway.filter(|_| !addresses.is_empty()),
            addresses,
            dns: list(&state["dns"]).iter().filter_map(ip).collect(),
        }
    }
}

/// An address a card or a name server can have.
fn host(v: &str) -> Option<Ipv4Addr> {
    let ip = v.trim().parse::<Ipv4Addr>().ok()?;
    let none = ip.is_unspecified() || ip.is_broadcast() || ip.is_multicast() || ip.is_loopback();
    (!none).then_some(ip)
}

fn mask(bits: u8) -> Ipv4Addr {
    let ones = u32::MAX.checked_shl(32 - u32::from(bits.min(32)));
    Ipv4Addr::from(ones.unwrap_or(0))
}

/// As Pardus takes it: what reaches nothing is refused.
fn asked(with: &Value) -> Result<Setting, Failure> {
    let bad = |what: &str| Failure::new("adres", what);
    let mut dns = Vec::new();
    for one in with["dns"].as_array().into_iter().flatten() {
        dns.push(one.as_str().and_then(host).ok_or_else(|| bad("dns"))?);
    }
    match with["method"].as_str() {
        Some("auto") => Ok(Setting {
            addresses: vec![],
            gateway: None,
            dns,
        }),
        Some("manual") => {
            let text = with["address"].as_str().unwrap_or_default();
            let (address, bits) = text.split_once('/').ok_or_else(|| bad("address"))?;
            let address = host(address).ok_or_else(|| bad("address"))?;
            let bits = bits.trim().parse::<u8>().ok();
            let bits = bits.filter(|b| (8..=30).contains(b));
            let bits = bits.ok_or_else(|| bad("address"))?;
            let gateway = with["gateway"].as_str().and_then(host);
            let gateway = gateway.ok_or_else(|| bad("gateway"))?;
            let mask = mask(bits).to_bits();
            // The first and last address of a network are no card's.
            let ends = |ip: Ipv4Addr| ip.to_bits() & !mask == 0 || ip.to_bits() | mask == u32::MAX;
            if ends(address) {
                return Err(bad("address"));
            }
            // A gateway in another network is never reached.
            let apart = address.to_bits() & mask != gateway.to_bits() & mask;
            if apart || address == gateway || ends(gateway) {
                return Err(bad("gateway"));
            }
            // Nobody else would say where names are asked.
            if dns.is_empty() {
                return Err(bad("dns"));
            }
            Ok(Setting {
                addresses: vec![(address, bits)],
                gateway: Some(gateway),
                dns,
            })
        }
        _ => Err(Failure::wrong("method")),
    }
}

/// The script that gives a card this setting. Only numbers go into it.
/// `netsh` writes what is running and what is kept in one step; an error of
/// it stops a change, and the way back goes on to its next step.
fn configure(guid: &str, set: &Setting) -> String {
    let mut script = format!(
        "$a = $null\n\
         for ($n = 0; $n -lt 60 -and -not $a; $n++) {{\n\
         $a = Get-NetAdapter | Where-Object {{ $_.InterfaceGuid -eq '{guid}' }}\n\
         if (-not $a) {{ Start-Sleep -Seconds 1 }}\n\
         }}\n\
         if (-not $a) {{ throw 'TP:yok' }}\n\
         $i = $a.ifIndex\n\
         function Set-TpCard {{ & netsh.exe interface ipv4 @args | Out-Null; if ($LASTEXITCODE) {{ Write-Error \"netsh ayari yazamadi: $($args[0]) $($args[1])\" }} }}\n"
    );
    if let Some(((ip, bits), more)) = set.addresses.split_first() {
        let gateway = set
            .gateway
            .map_or_else(|| "none".to_owned(), |g| g.to_string());
        let _ = writeln!(
            script,
            "Set-TpCard set address name=$i source=static address={ip} mask={} gateway={gateway}",
            mask(*bits)
        );
        for (ip, bits) in more {
            let _ = writeln!(
                script,
                "Set-TpCard add address name=$i address={ip} mask={}",
                mask(*bits)
            );
        }
    } else {
        script.push_str(
            "if ([string](Get-NetIPInterface -InterfaceIndex $i -AddressFamily IPv4).Dhcp -ne 'Enabled') {\n\
             Set-TpCard set address name=$i source=dhcp\n\
             }\n",
        );
    }
    if let Some((first, more)) = set.dns.split_first() {
        let _ = writeln!(
            script,
            "Set-TpCard set dnsservers name=$i source=static address={first} register=primary validate=no"
        );
        for (at, dns) in more.iter().enumerate() {
            let _ = writeln!(
                script,
                "Set-TpCard add dnsservers name=$i address={dns} index={} validate=no",
                at + 2
            );
        }
    } else {
        script.push_str(
            "$kept = Get-ItemProperty ('HKLM:\\SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters\\Interfaces\\' + $a.InterfaceGuid) -ErrorAction SilentlyContinue\n\
             if ($kept.NameServer) { Set-TpCard set dnsservers name=$i source=dhcp }\n",
        );
    }
    if set.addresses.is_empty() {
        script.push_str("& ipconfig.exe /renew $a.Name | Out-Null\n");
    }
    script
}

const STATE: &str = r"
$a = Get-NetAdapter | Where-Object { $_.InterfaceGuid -eq $env:TP_GUID }
if (-not $a) { throw 'TP:yok' }
$i = $a.ifIndex
$dhcp = [string](Get-NetIPInterface -InterfaceIndex $i -AddressFamily IPv4).Dhcp
$addresses = @(Get-NetIPAddress -InterfaceIndex $i -AddressFamily IPv4 -ErrorAction SilentlyContinue |
  Where-Object { $_.PrefixOrigin -eq 'Manual' } | ForEach-Object { @{ ip = [string]$_.IPAddress; bits = [int]$_.PrefixLength } })
$gateway = [string](Get-NetRoute -InterfaceIndex $i -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Select-Object -First 1).NextHop
$kept = Get-ItemProperty ('HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\' + $a.InterfaceGuid) -ErrorAction SilentlyContinue
$dns = @(([string]$kept.NameServer) -split '[ ,]+' | Where-Object { $_ })
ConvertTo-Json -InputObject @{ dhcp = $dhcp; addresses = $addresses; gateway = $gateway; dns = $dns } -Depth 4 -Compress
";

/// The first gateway and how long it takes to answer.
const GATEWAY: &str = r"
$at = [string](Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Sort-Object RouteMetric | Select-Object -First 1).NextHop
if (-not $at -or $at -eq '0.0.0.0') { 'null'; return }
$ms = (Test-Connection -ComputerName $at -Count 4 -ErrorAction SilentlyContinue | Measure-Object ResponseTime -Average).Average
ConvertTo-Json -InputObject @{ at = $at; ms = $ms } -Compress
";

fn since(from: Instant) -> u64 {
    u64::try_from(from.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Each step of the way out, as the page words them.
async fn check(servers: &[Url]) -> Value {
    let gateway = shell::json(GATEWAY, Duration::from_secs(30));
    let names = async {
        let from = Instant::now();
        let found =
            tokio::time::timeout(Duration::from_secs(6), tokio::net::lookup_host((HOST, 443)));
        let ok = match found.await {
            Ok(Ok(mut all)) => all.next().is_some(),
            _ => false,
        };
        json!({ "ok": ok, "ms": since(from) })
    };
    let (gateway, names, page) = tokio::join!(gateway, names, fetch(PAGE));
    let mut told = Vec::new();
    for url in servers {
        let host = url.host_str().unwrap_or_default();
        let health = format!("{}/healthz", url.as_str().trim_end_matches('/'));
        let said = fetch(&health).await;
        // A filter in between answers too, with a page of its own: only 200
        // is the server.
        let ok = said["code"] == 200;
        let ms = if ok { said["ms"].clone() } else { Value::Null };
        told.push(json!({ "host": host, "ok": ok, "ms": ms }));
    }
    // Alone: it fills the line the others are measured on.
    let speed = if page["ok"] == true {
        speed().await
    } else {
        None
    };
    json!({
        "gateway": gateway.unwrap_or_default(), "names": names, "page": page,
        "servers": told, "speed": speed,
    })
}

async fn fetch(url: &str) -> Value {
    let client = crate::net::client(Duration::from_secs(8));
    let from = Instant::now();
    match client.get(url).send().await {
        Ok(said) => {
            let code = said.status().as_u16();
            let ok = (200..400).contains(&code);
            let ms = if ok { json!(since(from)) } else { Value::Null };
            json!({ "ok": ok, "code": code, "ms": ms })
        }
        Err(_) => json!({ "ok": false, "code": 0, "ms": null }),
    }
}

/// Bytes a second, over a few seconds of one large file.
#[expect(clippy::cast_precision_loss, reason = "a speed, not a count")]
async fn speed() -> Option<u64> {
    let client = crate::net::download_client();
    let mut said = tokio::time::timeout(Duration::from_secs(8), client.get(LARGE).send())
        .await
        .ok()?
        .ok()
        .filter(|s| s.status().is_success())?;
    let from = Instant::now();
    let mut bytes = 0_usize;
    let read = async {
        while let Ok(Some(chunk)) = said.chunk().await {
            bytes += chunk.len();
        }
    };
    let _ = tokio::time::timeout(Duration::from_secs(5), read).await;
    let seconds = from.elapsed().as_secs_f64();
    let speed = bytes as f64 / seconds;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a positive speed of a few hundred million at most"
    )]
    (bytes > 0 && seconds > 0.0).then(|| speed.round() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUID: &str = "{8D3C2F10-1A2B-4C3D-9E8F-0123456789AB}";

    #[test]
    fn addresses_that_reach_nothing_are_refused() {
        let fixed = json!({
            "uuid": GUID, "method": "manual", "address": "192.168.1.50/24",
            "gateway": "192.168.1.1", "dns": ["192.168.1.1", "8.8.8.8"],
        });
        assert_eq!(guid(&fixed).unwrap(), GUID);
        assert!(asked(&fixed).is_ok());
        for (key, value) in [
            ("address", json!("192.168.1.50")),
            ("address", json!("192.168.1.50/31")),
            ("address", json!("192.168.1.0/24")),
            ("address", json!("192.168.1.255/24")),
            ("gateway", json!("192.168.2.1")),
            ("gateway", json!("192.168.1.50")),
            ("gateway", json!("192.168.1.255")),
            ("dns", json!([])),
            ("dns", json!(["0.0.0.0"])),
            ("dns", json!(["x'; Remove-Item"])),
        ] {
            let mut with = fixed.clone();
            with[key] = value;
            assert_eq!(asked(&with).unwrap_err().code, "adres", "{key}");
        }
        for bad in ["", "Ethernet", "{x'; exit; '}"] {
            assert!(guid(&json!({ "uuid": bad })).is_err(), "{bad}");
        }
    }

    /// Runs the script of a setting against a card that only tells what it was
    /// asked: nothing of this PC is changed.
    async fn told_to_netsh(set: &Setting, was_dhcp: bool, kept: &str) -> Vec<String> {
        let dhcp = if was_dhcp { "Enabled" } else { "Disabled" };
        let world = format!(
            "$said = [System.Collections.Generic.List[string]]::new()\n\
             function Get-NetAdapter {{ [pscustomobject]@{{ InterfaceGuid = '{GUID}'; ifIndex = 7; Name = 'Ethernet' }} }}\n\
             function Get-NetIPInterface {{ [pscustomobject]@{{ Dhcp = '{dhcp}' }} }}\n\
             function Get-ItemProperty {{ [pscustomobject]@{{ NameServer = '{kept}' }} }}\n\
             function netsh.exe {{ $said.Add($args -join ' ') }}\n\
             function ipconfig.exe {{ $said.Add('ipconfig ' + ($args -join ' ')) }}\n"
        );
        let script = format!(
            "{world}{}ConvertTo-Json -InputObject @($said) -Compress\n",
            configure(GUID, set)
        );
        serde_json::from_value(shell::json(&script, WITHIN).await.unwrap()).unwrap()
    }

    #[tokio::test]
    async fn a_setting_and_the_way_back_are_told_to_the_card() {
        let fixed = asked(&json!({
            "method": "manual", "address": "192.168.1.50/24",
            "gateway": "192.168.1.1", "dns": ["192.168.1.1", "8.8.8.8"],
        }))
        .unwrap();
        assert_eq!(
            told_to_netsh(&fixed, true, "").await,
            [
                "interface ipv4 set address name=7 source=static address=192.168.1.50 mask=255.255.255.0 gateway=192.168.1.1",
                "interface ipv4 set dnsservers name=7 source=static address=192.168.1.1 register=primary validate=no",
                "interface ipv4 add dnsservers name=7 address=8.8.8.8 index=2 validate=no",
            ]
        );
        // Back to what the network gave.
        let was = Setting::of(&json!({
            "dhcp": "Enabled", "addresses": [], "gateway": "10.0.0.1", "dns": [],
        }));
        assert_eq!(
            told_to_netsh(&was, false, "192.168.1.1").await,
            [
                "interface ipv4 set address name=7 source=dhcp",
                "interface ipv4 set dnsservers name=7 source=dhcp",
                "ipconfig /renew Ethernet",
            ]
        );
        // A card that already asks the network is not told to again.
        assert_eq!(
            told_to_netsh(&was, true, "").await,
            ["ipconfig /renew Ethernet"]
        );
        // Every address given by hand comes back.
        let was = Setting::of(&json!({
            "dhcp": "Disabled", "gateway": "10.0.0.1", "dns": [],
            "addresses": [{ "ip": "10.0.0.5", "bits": 24 }, { "ip": "10.0.1.5", "bits": 16 }],
        }));
        assert_eq!(
            told_to_netsh(&was, false, "").await,
            [
                "interface ipv4 set address name=7 source=static address=10.0.0.5 mask=255.255.255.0 gateway=10.0.0.1",
                "interface ipv4 add address name=7 address=10.0.1.5 mask=255.255.0.0",
            ]
        );
    }

    #[tokio::test]
    async fn the_scripts_are_read_and_the_gateway_told() {
        let parse = "[void][scriptblock]::Create($env:TP_SCRIPT)";
        shell::run_with(parse, &[("TP_SCRIPT", STATE)], WITHIN)
            .await
            .unwrap();
        let none = shell::run_with(STATE, &[("TP_GUID", GUID)], WITHIN).await;
        assert!(none.unwrap_err().detail.contains("TP:yok"));
        let said = shell::json(GATEWAY, WITHIN).await.unwrap();
        assert!(said.is_null() || said["at"].is_string(), "{said}");
    }
}
