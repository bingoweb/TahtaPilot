//! The board's network. Whatever could cut the way to the board is tried
//! first: `NetworkManager` keeps a checkpoint and goes back to it by itself
//! unless the dashboard, still connected, says to keep it. Until then nothing
//! of it is on the disk, so a restart takes it back too (ADR 0030).

use std::{
    fs,
    io::Write as _,
    net::{Ipv4Addr, TcpStream, ToSocketAddrs as _},
    os::unix::fs::OpenOptionsExt as _,
    path::Path,
    sync::mpsc,
    thread,
    time::Duration,
};

use serde_json::{Value, json};

use crate::board::{Answer, Board, Failure};

/// Long enough for the tunnel to find its way again and for an answer.
const SECONDS: u64 = 90;
const MANAGER: [&str; 3] = [
    "org.freedesktop.NetworkManager",
    "/org/freedesktop/NetworkManager",
    "org.freedesktop.NetworkManager",
];
/// For a new way to the server, names and all.
const REACH: Duration = Duration::from_secs(12);
/// Delete what was added since.
const FLAGS: &str = "2";

pub struct Places<'a> {
    /// The checkpoint that waits, and until when.
    pub trial: &'a Path,
    /// Where networks are until the next start.
    pub passing: &'a Path,
    /// Where the servers' addresses are; the last one that has them counts.
    pub servers: [&'a Path; 2],
}

impl Places<'static> {
    pub fn real() -> Self {
        Self {
            trial: Path::new("/run/tahtapilot-ag.json"),
            passing: Path::new("/run/NetworkManager/system-connections"),
            servers: [
                Path::new("/usr/lib/tahtapilot/board.env"),
                Path::new("/etc/tahtapilot/board.env"),
            ],
        }
    }
}

pub fn answer(board: &impl Board, at: &Places, what: &str, with: &Value) -> Answer {
    // What is written to the disk now would not go back, or would take away
    // what the board is to go back to.
    if matches!(what, "set" | "forget" | "auto" | "wifi") && waiting(at).is_some() {
        return Err(Failure::new("ag-denemesi", ""));
    }
    match what {
        "get" => get(board, at),
        "scan" => scan(board),
        "up" => {
            let uuid = uuid(with)?;
            tried(board, at, Some(uuid), || up(board, uuid))
        }
        "down" => {
            let device = device(with)?;
            tried(board, at, None, || {
                board
                    .run_for(
                        WAITS,
                        "nmcli",
                        &["-w", "20", "device", "disconnect", device],
                    )
                    .map(|_| ())
            })
        }
        "set" => {
            let uuid = uuid(with)?;
            let change = addresses(with)?;
            let modify = |how: &[&str]| {
                let change = change.iter().map(String::as_str);
                let args = [&["connection", "modify"], how, &["uuid", uuid]].concat();
                nmcli(board, &args.into_iter().chain(change).collect::<Vec<_>>())
            };
            // One that is not in use cuts nothing.
            if !active(board)?.iter().any(|a| a == uuid) {
                return modify(&[]).map(|_| Value::Null);
            }
            tried(board, at, Some(uuid), || {
                modify(&["--temporary"])?;
                up(board, uuid)
            })
        }
        "join" => {
            let uuid = fresh()?;
            let text = network(with, &uuid)?;
            tried(board, at, Some(&uuid), || {
                let file = at.passing.join(format!("tahtapilot-{uuid}.nmconnection"));
                let failed = |e: &std::io::Error| Failure::io(e, file.display());
                // The password is in it: for root alone, and never an argument
                // that others on the board could read.
                let mut to = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&file)
                    .map_err(|e| failed(&e))?;
                to.write_all(text.as_bytes()).map_err(|e| failed(&e))?;
                let path = file.display().to_string();
                let loaded = nmcli(board, &["connection", "load", &path]);
                let done = loaded.and_then(|_| up(board, &uuid));
                if done.is_err() {
                    let _ = nmcli(board, &["connection", "delete", "uuid", &uuid]);
                    let _ = fs::remove_file(&file);
                }
                done
            })
        }
        "forget" => {
            let uuid = uuid(with)?;
            if active(board)?.iter().any(|a| a == uuid) {
                return Err(Failure::new("kullanimda", ""));
            }
            nmcli(board, &["connection", "delete", "uuid", uuid]).map(|_| Value::Null)
        }
        "auto" => {
            let uuid = uuid(with)?;
            let on = with["on"].as_bool().ok_or_else(|| Failure::wrong("on"))?;
            // Without it the board would come up without a network.
            if !on && active(board)?.iter().any(|a| a == uuid) {
                return Err(Failure::new("kullanimda", ""));
            }
            let on = if on { "yes" } else { "no" };
            let args = ["connection", "modify", uuid, "connection.autoconnect", on];
            nmcli(board, &args).map(|_| Value::Null)
        }
        "wifi" => {
            let on = with["on"].as_bool().ok_or_else(|| Failure::wrong("on"))?;
            let said = nmcli(board, &["-t", "-f", "TYPE,STATE", "device"])?;
            if !on && said.lines().any(|l| l.starts_with("wifi:connected")) {
                return Err(Failure::new("kullanimda", ""));
            }
            let on = if on { "on" } else { "off" };
            nmcli(board, &["radio", "wifi", on]).map(|_| Value::Null)
        }
        "keep" => keep(board, at),
        "back" => {
            let trial = settled(at)?;
            let back = rollback(board, &trial.point);
            let _ = fs::remove_file(at.trial);
            back.map(|()| Value::Null)
        }
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

/// Milliseconds since the board started: no clock that is set changes them.
fn now() -> u64 {
    let text = fs::read_to_string("/proc/uptime").unwrap_or_default();
    let seconds = text.split('.').next().and_then(|s| s.parse::<u64>().ok());
    seconds.unwrap_or(0) * 1000
}

/// A little more than nmcli itself waits for a network, so that its own word
/// on it is heard.
const WAITS: Duration = Duration::from_secs(40);

fn nmcli(board: &impl Board, args: &[&str]) -> Result<String, Failure> {
    board.run("nmcli", args)
}

fn call(board: &impl Board, args: &[&str]) -> Result<String, Failure> {
    board.run("busctl", &[&["call"], &MANAGER[..], args].concat())
}

fn up(board: &impl Board, uuid: &str) -> Result<(), Failure> {
    let args = ["-w", "30", "connection", "up", "uuid", uuid];
    board.run_for(WAITS, "nmcli", &args).map(|_| ())
}

struct Trial {
    point: String,
    until: u64,
    /// What is to stay when it is kept.
    uuid: Option<String>,
    /// The change is through; until then there is nothing to say yes to.
    ready: bool,
}

impl Trial {
    fn left(&self) -> u64 {
        self.until.saturating_sub(now()) / 1000
    }

    /// Whole or not at all: it is asked for meanwhile.
    fn write(&self, at: &Places) -> Result<(), Failure> {
        let text = json!({
            "point": self.point, "until": self.until, "uuid": self.uuid, "ready": self.ready,
        });
        let new = at.trial.with_extension("yeni");
        fs::write(&new, text.to_string())
            .and_then(|()| fs::rename(&new, at.trial))
            .map_err(|e| Failure::io(&e, at.trial.display()))
    }
}

/// The checkpoint that still waits for an answer.
fn waiting(at: &Places) -> Option<Trial> {
    let said: Value = serde_json::from_slice(&fs::read(at.trial).ok()?).ok()?;
    Some(Trial {
        point: said["point"].as_str()?.to_owned(),
        until: said["until"].as_u64().filter(|u| *u > now())?,
        uuid: said["uuid"].as_str().map(str::to_owned),
        ready: said["ready"] == true,
    })
}

/// The one that can be answered.
fn settled(at: &Places) -> Result<Trial, Failure> {
    let trial = waiting(at).ok_or_else(|| Failure::new("ag-geri-dondu", ""))?;
    if trial.ready {
        Ok(trial)
    } else {
        Err(Failure::new("ag-suruyor", ""))
    }
}

/// The answer may have come over a connection from before the change, which
/// says nothing of the next one: only a new way to the server does.
fn keep(board: &impl Board, at: &Places) -> Answer {
    let trial = settled(at)?;
    if !reached(&at.servers) {
        return Err(Failure::new("ag-ulasmaz", ""));
    }
    let gone = call(board, &["CheckpointDestroy", "o", &trial.point]);
    let _ = fs::remove_file(at.trial);
    // The time was up.
    gone.map_err(|_| Failure::new("ag-geri-dondu", ""))?;
    // This writes all of it to the disk, what was tried too; and the board
    // would come up without a network if none connected by itself.
    if let Some(uuid) = &trial.uuid {
        let auto = ["connection.autoconnect", "yes"];
        nmcli(
            board,
            &[&["connection", "modify", "uuid", uuid], &auto[..]].concat(),
        )
        .map_err(|e| Failure::new("ag-yazilmadi", e.detail))?;
    }
    Ok(Value::Null)
}

/// Where `TahtaPilot`'s servers are, the first choice first.
pub fn servers(files: &[&Path]) -> Vec<String> {
    let texts = files
        .iter()
        .rev()
        .filter_map(|f| fs::read_to_string(f).ok());
    let urls = texts.into_iter().find_map(|t| {
        let mut lines = t.lines();
        lines.find_map(|l| l.trim().strip_prefix("TP_SERVER_URLS=").map(str::to_owned))
    });
    let urls = urls.unwrap_or_default();
    let urls = urls.trim_matches('"').split(',').map(str::trim);
    urls.filter(|u| !u.is_empty()).map(str::to_owned).collect()
}

/// Whether one of the servers answers a new connection.
pub fn reached(files: &[&Path]) -> bool {
    let (tell, told) = mpsc::channel();
    for url in servers(files) {
        let (host, port) = url
            .strip_prefix("https://")
            .map(|h| (h, ":443"))
            .or_else(|| Some((url.strip_prefix("http://")?, ":80")))
            .unwrap_or_default();
        let host = host.split('/').next().unwrap_or_default();
        let host = host.to_owned() + if host.contains(':') { "" } else { port };
        let tell = tell.clone();
        thread::spawn(move || {
            let mut all = host.to_socket_addrs().into_iter().flatten();
            let found = all.any(|a| TcpStream::connect_timeout(&a, REACH / 3).is_ok());
            found.then(|| tell.send(()))
        });
    }
    drop(tell);
    told.recv_timeout(REACH).is_ok()
}

/// Back to what it was. `a{su} 2 "/d/4" 0 "/d/3" 3`: 3 is a card that failed.
fn rollback(board: &impl Board, point: &str) -> Result<(), Failure> {
    // It is gone when the time was up.
    let said = call(board, &["CheckpointRollback", "o", point])
        .map_err(|_| Failure::new("ag-geri-dondu", ""))?;
    if said.split('"').skip(2).step_by(2).any(|n| n.trim() == "3") {
        return Err(Failure::new("ag-donmedi", said));
    }
    Ok(())
}

/// Does it behind a checkpoint over the cards of the board itself, so that
/// nothing of Docker is touched; what fails is taken back
/// at once.
fn tried(
    board: &impl Board,
    at: &Places,
    uuid: Option<&str>,
    change: impl FnOnce() -> Result<(), Failure>,
) -> Answer {
    if waiting(at).is_some() {
        return Err(Failure::new("ag-denemesi", ""));
    }
    let said = nmcli(board, &["-t", "-f", "TYPE,DBUS-PATH", "device"])?;
    let cards = said.lines().filter_map(|l| l.split_once(':'));
    let cards: Vec<&str> = cards
        .filter(|(kind, _)| matches!(*kind, "ethernet" | "wifi"))
        .map(|(_, path)| path)
        .collect();
    let (number, seconds) = (cards.len().to_string(), SECONDS.to_string());
    let mut args = vec!["CheckpointCreate", "aouu", &number];
    args.extend(&cards);
    args.extend([&*seconds, FLAGS]);
    // `NetworkManager` itself allows one at a time for a card.
    let made = call(board, &args);
    let made = made.map_err(|e| {
        if e.detail.contains("checkpoint") {
            Failure::new("ag-denemesi", "")
        } else {
            e
        }
    })?;
    // `o "/org/freedesktop/NetworkManager/Checkpoint/1"`
    let point = made
        .split('"')
        .nth(1)
        .ok_or_else(|| Failure::new("program", &made))?;
    let mut trial = Trial {
        point: point.to_owned(),
        until: now() + SECONDS * 1000,
        uuid: uuid.map(str::to_owned),
        ready: false,
    };
    let done = trial.write(at).and_then(|()| change()).and_then(|()| {
        trial.ready = true;
        trial.write(at)
    });
    if let Err(e) = done {
        let back = rollback(board, point);
        let _ = fs::remove_file(at.trial);
        // That it is not as before matters more than why it failed.
        return Err(back.err().filter(|b| b.code == "ag-donmedi").unwrap_or(e));
    }
    Ok(json!({ "seconds": trial.left() }))
}

/// `nmcli -t` writes `a\:b:c`.
fn parts(line: &str) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut letters = line.chars();
    while let Some(c) = letters.next() {
        match c {
            ':' => all.push(String::new()),
            c => {
                let c = if c == '\\' {
                    letters.next().unwrap_or(c)
                } else {
                    c
                };
                if let Some(last) = all.last_mut() {
                    last.push(c);
                }
            }
        }
    }
    all
}

fn active(board: &impl Board) -> Result<Vec<String>, Failure> {
    let said = nmcli(
        board,
        &["-t", "-f", "UUID", "connection", "show", "--active"],
    )?;
    Ok(said.lines().map(str::to_owned).collect())
}

fn get(board: &impl Board, at: &Places) -> Answer {
    let said = nmcli(board, &["-t", "-f", "DEVICE,TYPE,STATE,CON-UUID", "device"])?;
    let devices = said.lines().map(parts).filter_map(|p| {
        let [device, kind, state, uuid] = &p[..] else {
            return None;
        };
        let shown = matches!(kind.as_str(), "ethernet" | "wifi");
        shown.then(|| {
            let fields =
                "GENERAL.HWADDR,GENERAL.VENDOR,GENERAL.PRODUCT,IP4.ADDRESS,IP4.GATEWAY,IP4.DNS";
            let about = nmcli(board, &["-t", "-f", fields, "device", "show", device]);
            let about = about.unwrap_or_default();
            let value = |key: &str| -> Vec<String> {
                let mine = about.lines().filter_map(|l| {
                    let (name, value) = l.split_once(':')?;
                    let name = name.split('[').next()?;
                    (name == key && !value.is_empty() && value != "--")
                        .then(|| parts(value).join(":"))
                });
                mine.collect()
            };
            json!({
                "device": device,
                "kind": kind,
                // `connecting (getting IP configuration)`
                "state": state.split(" (").next(),
                "uuid": Some(uuid).filter(|u| !u.is_empty()),
                "address": value("IP4.ADDRESS"),
                "gateway": value("IP4.GATEWAY").first(),
                "dns": value("IP4.DNS"),
                "hardware": value("GENERAL.HWADDR").first(),
                "name": value("GENERAL.PRODUCT").first(),
            })
        })
    });
    let devices: Vec<Value> = devices.collect();
    let said = nmcli(
        board,
        &[
            "-t",
            "-f",
            "UUID,NAME,TYPE,AUTOCONNECT,ACTIVE",
            "connection",
            "show",
        ],
    )?;
    let saved = said.lines().map(parts).filter_map(|p| {
        let [uuid, name, kind, auto, active] = &p[..] else {
            return None;
        };
        let kind = match kind.as_str() {
            "802-3-ethernet" => "ethernet",
            "802-11-wireless" => "wifi",
            _ => return None,
        };
        let fields = "ipv4.method,ipv4.addresses,ipv4.gateway,ipv4.dns";
        let set = nmcli(board, &["-t", "-f", fields, "connection", "show", "uuid", uuid]);
        let set = set.unwrap_or_default();
        let value = |key: &str| {
            let mut lines = set.lines();
            let found = lines.find_map(|l| l.strip_prefix(key)?.strip_prefix(':'));
            found.filter(|v| *v != "--").unwrap_or_default()
        };
        Some(json!({
            "uuid": uuid, "name": name, "kind": kind,
            "auto": auto == "yes", "active": active == "yes",
            "method": value("ipv4.method"), "address": value("ipv4.addresses"),
            "gateway": value("ipv4.gateway"),
            "dns": value("ipv4.dns").split(',').map(str::trim).filter(|d| !d.is_empty()).collect::<Vec<_>>(),
        }))
    });
    Ok(json!({
        "devices": devices,
        "saved": saved.collect::<Vec<_>>(),
        "wifi": nmcli(board, &["-t", "-f", "WIFI", "radio"]).is_ok_and(|s| s == "enabled"),
        "trial": waiting(at).map(|t| json!({ "left": t.left(), "ready": t.ready })),
    }))
}

/// The wireless networks around, each name once, the strongest first.
fn scan(board: &impl Board) -> Answer {
    let fields = "IN-USE,SIGNAL,SECURITY,SSID";
    let args = [
        "-t", "-f", fields, "device", "wifi", "list", "--rescan", "yes",
    ];
    let said = nmcli(board, &args)?;
    let mut all: Vec<(u64, Value)> = Vec::new();
    for line in said.lines().map(parts) {
        let [used, signal, security, name] = &line[..] else {
            continue;
        };
        if name.is_empty() || name.chars().all(|c| c == '\0') {
            continue;
        }
        let signal = signal.parse().unwrap_or(0);
        let used = used == "*";
        if let Some((best, one)) = all.iter_mut().find(|(_, one)| one["name"] == name.as_str()) {
            *best = signal.max(*best);
            one["signal"] = json!(*best);
            if used {
                one["used"] = json!(true);
            }
        } else {
            let one = json!({"name": name, "signal": signal, "security": security, "used": used});
            all.push((signal, one));
        }
    }
    all.sort_by_key(|(signal, _)| std::cmp::Reverse(*signal));
    Ok(all.into_iter().map(|(_, one)| one).collect())
}

fn uuid(with: &Value) -> Result<&str, Failure> {
    let is = |u: &&str| u.len() == 36 && u.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-');
    let uuid = with["uuid"].as_str().filter(is);
    uuid.filter(|u| !u.starts_with('-'))
        .ok_or_else(|| Failure::wrong("uuid"))
}

fn device(with: &Value) -> Result<&str, Failure> {
    let part = |b: u8| b.is_ascii_alphanumeric() || b"._-".contains(&b);
    let is = |d: &&str| !d.is_empty() && !d.starts_with('-') && d.bytes().all(part);
    with["device"]
        .as_str()
        .filter(is)
        .ok_or_else(|| Failure::wrong("device"))
}

/// The settings `nmcli connection modify` takes.
fn addresses(with: &Value) -> Result<Vec<String>, Failure> {
    let ip = |v: &str| v.trim().parse::<Ipv4Addr>().ok();
    let bad = |what: &str| Failure::new("adres", what);
    let mut dns = Vec::new();
    for one in with["dns"].as_array().into_iter().flatten() {
        let one = one.as_str().and_then(ip).ok_or_else(|| bad("dns"))?;
        dns.push(one.to_string());
    }
    let manual = match with["method"].as_str() {
        Some("auto") => false,
        Some("manual") => true,
        _ => return Err(Failure::wrong("method")),
    };
    let mut set: Vec<(&str, String)> = Vec::new();
    if manual {
        let text = with["address"].as_str().unwrap_or_default();
        let (address, bits) = text.split_once('/').ok_or_else(|| bad("address"))?;
        let address = ip(address).ok_or_else(|| bad("address"))?;
        let bits = bits.trim().parse::<u32>().ok();
        let bits = bits.filter(|b| (8..=30).contains(b));
        let bits = bits.ok_or_else(|| bad("address"))?;
        let gateway = with["gateway"].as_str().and_then(ip);
        let gateway = gateway.ok_or_else(|| bad("gateway"))?;
        let mask = u32::MAX << (32 - bits);
        // A gateway in another network is never reached.
        if address.to_bits() & mask != gateway.to_bits() & mask || address == gateway {
            return Err(bad("gateway"));
        }
        // These go together: nmcli refuses `manual` without an address.
        set.push(("ipv4.addresses", format!("{address}/{bits}")));
        set.push(("ipv4.gateway", gateway.to_string()));
        set.push(("ipv4.method", "manual".to_owned()));
        // Nobody else would say where names are asked.
        if dns.is_empty() {
            return Err(bad("dns"));
        }
    } else {
        set.push(("ipv4.method", "auto".to_owned()));
        set.push(("ipv4.gateway", String::new()));
        set.push(("ipv4.addresses", String::new()));
    }
    let own = if dns.is_empty() { "no" } else { "yes" };
    set.push(("ipv4.ignore-auto-dns", own.to_owned()));
    set.push(("ipv4.dns", dns.join(",")));
    Ok(set
        .into_iter()
        .flat_map(|(key, value)| [key.to_owned(), value])
        .collect())
}

fn fresh() -> Result<String, Failure> {
    let at = "/proc/sys/kernel/random/uuid";
    let uuid = fs::read_to_string(at).map_err(|e| Failure::io(&e, at))?;
    Ok(uuid.trim().to_owned())
}

/// The text of a network's file.
fn network(with: &Value, uuid: &str) -> Result<String, Failure> {
    let name = with["name"].as_str().unwrap_or_default();
    if name.is_empty() || name.len() > 32 {
        return Err(Failure::wrong("name"));
    }
    let password = with["password"].as_str().unwrap_or_default();
    let security = with["security"].as_str().unwrap_or_default();
    if security.contains("802.1X") {
        return Err(Failure::new("ag-turu", security));
    }
    // As numbers: a name may be anything.
    let ssid: Vec<String> = name.bytes().map(|b| b.to_string()).collect();
    let shown: String = name.chars().filter(|c| !c.is_control()).collect();
    let mut text = format!(
        "[connection]\nid={}\nuuid={uuid}\ntype=wifi\n\n[wifi]\nmode=infrastructure\nssid={};\n\
         hidden={}\n",
        escaped(&shown),
        ssid.join(";"),
        with["hidden"].as_bool().unwrap_or(false),
    );
    if !password.is_empty() || !security.is_empty() {
        let fits = (8..=63).contains(&password.len()) && !password.chars().any(char::is_control);
        if !fits {
            return Err(Failure::new("ag-parola", ""));
        }
        let only_new = security.contains("WPA3") && !security.contains("WPA2");
        let kind = if only_new { "sae" } else { "wpa-psk" };
        text += "\n[wifi-security]\nkey-mgmt=";
        text += kind;
        text += "\npsk=";
        text += &escaped(password);
        text.push('\n');
    }
    text += "\n[ipv4]\nmethod=auto\n\n[ipv6]\nmethod=auto\n";
    Ok(text)
}

/// As a key file wants it.
fn escaped(text: &str) -> String {
    let text = text.replace('\\', "\\\\");
    let rest = text.trim_start_matches(' ');
    "\\s".repeat(text.len() - rest.len()) + rest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    const WIRE: &str = "95d0c564-8a70-3fe3-a1b1-40ed0e1a27e8";
    const OTHER: &str = "323270c6-a177-3100-8487-7b2ed7d3dc01";

    struct Run(std::path::PathBuf);

    impl Run {
        fn new(name: &str) -> Self {
            let at = std::env::temp_dir().join(format!("tp-ag-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&at);
            fs::create_dir_all(&at).unwrap();
            Self(at)
        }

        fn server(&self, at: &str) {
            let text = format!("# Sunucu\nTP_SERVER_URLS=https://tp.invalid,http://{at}/api\n");
            fs::write(self.0.join("env"), text).unwrap();
        }

        fn ask(&self, board: &Fake, what: &str, with: &Value) -> Answer {
            let [trial, servers, none] = ["ag.json", "env", "none"].map(|f| self.0.join(f));
            let at = Places {
                trial: &trial,
                passing: &self.0,
                servers: [&servers, &none],
            };
            answer(board, &at, what, with)
        }
    }

    impl Drop for Run {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn board() -> Fake {
        Fake::default()
            .on(
                "TYPE,DBUS-PATH",
                &["ethernet:/d/4\nbridge:/d/5\nwifi:/d/3\nloopback:/d/1"],
            )
            .on("show --active", &[WIRE])
            .on("CheckpointCreate", &["o \"/c/1\""])
    }

    fn fixed() -> Value {
        json!({"uuid": WIRE, "method": "manual", "address": "192.168.1.50/24",
               "gateway": "192.168.1.1", "dns": ["192.168.1.1", "8.8.8.8"]})
    }

    #[test]
    fn what_may_cut_the_way_is_tried_first() {
        let (run, board) = (Run::new("dene"), board());
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap().to_string();
        let said = run.ask(&board, "set", &fixed()).unwrap();
        assert!((88..=90).contains(&said["seconds"].as_u64().unwrap()));
        assert_eq!(board.called("CheckpointCreate aouu 2 /d/4 /d/3 90 2"), 1);
        assert_eq!(board.called("connection up uuid"), 1);
        assert_eq!(board.called("connection modify --temporary uuid"), 1);
        assert_eq!(board.called("connection modify"), 1);
        // The next one waits for the answer, and it is seen after a new start.
        assert_eq!(
            run.ask(&board, "set", &fixed()).unwrap_err().code,
            "ag-denemesi"
        );
        assert_eq!(
            run.ask(&board, "get", &Value::Null).unwrap()["trial"]["ready"],
            true
        );
        // Nothing to reach: the answer came over the connection from before.
        let keep = || run.ask(&board, "keep", &Value::Null);
        run.server("127.0.0.1:1");
        assert_eq!(keep().unwrap_err().code, "ag-ulasmaz");
        assert_eq!(board.called("CheckpointDestroy"), 0);
        run.server(&address);
        keep().unwrap();
        assert_eq!(board.called("CheckpointDestroy o /c/1"), 1);
        let saved = format!("connection modify uuid {WIRE} connection.autoconnect yes");
        assert_eq!(board.called(&saved), 1);
        assert!(run.ask(&board, "get", &Value::Null).unwrap()["trial"].is_null());
        assert_eq!(
            run.ask(&board, "back", &Value::Null).unwrap_err().code,
            "ag-geri-dondu"
        );
    }

    #[test]
    fn what_fails_is_taken_back_at_once() {
        let run = Run::new("geri");
        let board = board().on("connection up", &["!no carrier"]);
        assert_eq!(
            run.ask(&board, "up", &json!({ "uuid": OTHER }))
                .unwrap_err()
                .code,
            "program"
        );
        assert_eq!(board.called("CheckpointRollback o /c/1"), 1);
        assert_eq!(board.limit("connection up"), WAITS);
        assert!(!run.0.join("ag.json").exists());
        // A checkpoint that could not be made: nothing is touched.
        let without = Fake::default().on("CheckpointCreate", &["!Access denied"]);
        assert!(run.ask(&without, "up", &json!({"uuid": OTHER})).is_err());
        assert_eq!(without.called("connection up"), 0);
    }

    #[test]
    fn nothing_is_kept_before_the_change_is_through() {
        let (run, board) = (Run::new("erken"), board());
        let write = |ready| {
            let until = now() + 60_000;
            let trial = json!({"point": "/c/1", "until": until, "uuid": WIRE, "ready": ready});
            fs::write(run.0.join("ag.json"), trial.to_string()).unwrap();
        };
        write(false);
        for what in ["keep", "back"] {
            assert_eq!(
                run.ask(&board, what, &Value::Null).unwrap_err().code,
                "ag-suruyor"
            );
        }
        assert_eq!(board.called("Checkpoint"), 0);
        // Nor is anything else put on the disk meanwhile.
        write(true);
        for (what, with) in [
            ("forget", json!({"uuid": OTHER})),
            ("auto", json!({"uuid": WIRE, "on": true})),
            ("wifi", json!({"on": true})),
            ("set", json!({"uuid": OTHER, "method": "auto"})),
        ] {
            assert_eq!(
                run.ask(&board, what, &with).unwrap_err().code,
                "ag-denemesi"
            );
        }
        assert_eq!(board.called("nmcli"), 0);
        // A card that did not go back is said.
        let board = board.on("CheckpointRollback", &["a{su} 2 \"/d/4\" 0 \"/d/3\" 3"]);
        assert_eq!(
            run.ask(&board, "back", &Value::Null).unwrap_err().code,
            "ag-donmedi"
        );
        let fine = Fake::default().on("CheckpointRollback", &["a{su} 1 \"/d/3\" 0"]);
        write(true);
        assert!(run.ask(&fine, "back", &Value::Null).is_ok());
    }

    #[test]
    fn one_not_in_use_is_changed_without_a_trial() {
        let (run, board) = (Run::new("bos"), board());
        let mut with = fixed();
        with["uuid"] = json!(OTHER);
        assert_eq!(run.ask(&board, "set", &with).unwrap(), Value::Null);
        assert_eq!(board.called("Checkpoint"), 0);
        assert_eq!(board.called("connection up"), 0);
        assert!(run.ask(&board, "forget", &json!({"uuid": OTHER})).is_ok());
        for (what, with) in [
            ("forget", json!({"uuid": WIRE})),
            ("auto", json!({"uuid": WIRE, "on": false})),
        ] {
            assert_eq!(run.ask(&board, what, &with).unwrap_err().code, "kullanimda");
        }
        let on_wifi = Fake::default().on("TYPE,STATE", &["wifi:connected\nethernet:unavailable"]);
        assert_eq!(
            run.ask(&on_wifi, "wifi", &json!({"on": false}))
                .unwrap_err()
                .code,
            "kullanimda"
        );
    }

    #[test]
    fn addresses_that_reach_nothing_are_refused() {
        let set = addresses(&fixed()).unwrap().join(" ");
        assert_eq!(
            set,
            "ipv4.addresses 192.168.1.50/24 ipv4.gateway 192.168.1.1 ipv4.method manual \
             ipv4.ignore-auto-dns yes ipv4.dns 192.168.1.1,8.8.8.8"
        );
        for (key, value) in [
            ("address", "192.168.1.50"),
            ("address", "192.168.1.50/33"),
            ("address", "192.168.1.500/24"),
            ("gateway", "192.168.2.1"),
            ("gateway", "192.168.1.50"),
            ("gateway", ""),
        ] {
            let mut with = fixed();
            with[key] = json!(value);
            assert_eq!(addresses(&with).unwrap_err().code, "adres", "{key} {value}");
        }
        let mut nameless = fixed();
        nameless["dns"] = json!([]);
        assert_eq!(addresses(&nameless).unwrap_err().detail, "dns");
        let auto = addresses(&json!({"method": "auto"})).unwrap();
        assert_eq!(auto[..2], ["ipv4.method", "auto"]);
        for bad in ["--help", "", "a b", "95d0c564"] {
            assert!(uuid(&json!({"uuid": bad})).is_err());
        }
        assert!(device(&json!({"device": "-x"})).is_err());
    }

    #[test]
    fn a_networks_password_is_in_a_file_for_root_alone() {
        use std::os::unix::fs::PermissionsExt as _;
        let (run, with_all) = (Run::new("katil"), board());
        let with = json!({"name": "Okul\nAğı", "password": " a\\b12345", "security": "WPA2 WPA3"});
        run.ask(&with_all, "join", &with).unwrap();
        let files = fs::read_dir(&run.0).unwrap().flatten();
        let file = files
            .map(|f| f.path())
            .find(|f| f.extension().is_some_and(|e| e == "nmconnection"));
        let file = file.unwrap();
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains("id=OkulAğı\n"), "{text}");
        assert!(text.contains("ssid=79;107;117;108;10;"), "{text}");
        assert!(
            text.contains("key-mgmt=wpa-psk\npsk=\\sa\\\\b12345\n"),
            "{text}"
        );
        assert_eq!(with_all.called("b12345"), 0);
        // One that does not let it in leaves nothing behind.
        let other = Run::new("olmaz");
        let no = board().on("connection up", &["!Secrets were required"]);
        assert!(other.ask(&no, "join", &with).is_err());
        assert_eq!(fs::read_dir(&other.0).unwrap().count(), 0);
        for (password, security, code) in [
            ("kisa", "WPA2", "ag-parola"),
            ("", "WPA2", "ag-parola"),
            ("x", "WPA2 802.1X", "ag-turu"),
        ] {
            let with = json!({"name": "a", "password": password, "security": security});
            assert_eq!(run.ask(&with_all, "join", &with).unwrap_err().code, code);
        }
    }

    #[test]
    fn the_networks_around_have_one_row_each() {
        let said = "*:40:WPA2:Okul\n :90:WPA2:Okul\n :70::Açık\\: ağ\n :99:WPA2:";
        let board = Fake::default().on("wifi list", &[said]);
        let all = scan(&board).unwrap();
        assert_eq!(
            all[0],
            json!({"name": "Okul", "signal": 90, "security": "WPA2", "used": true})
        );
        assert_eq!(all[1]["name"], "Açık: ağ");
        assert_eq!(all.as_array().unwrap().len(), 2);
    }

    #[test]
    fn cards_and_saved_networks_are_read() {
        let board = Fake::default()
            .on("DEVICE,TYPE,STATE,CON-UUID", &[&format!("eth0:ethernet:connected:{WIRE}\nlo:loopback:connected (externally):x\nwlan0:wifi:connecting (getting IP configuration):")])
            .on("device show eth0", &["GENERAL.HWADDR:00\\:E0\\:4C\nGENERAL.PRODUCT:RTL8152\nIP4.ADDRESS[1]:192.168.1.187/24\nIP4.GATEWAY:192.168.1.1\nIP4.DNS[1]:192.168.1.1\nIP4.DNS[2]:8.8.8.8"])
            .on("UUID,NAME,TYPE", &[&format!("{WIRE}:Kablolu: 2:802-3-ethernet:yes:yes\n{OTHER}:docker0:bridge:no:yes").replace("lu: 2", "lu\\: 2")])
            .on("connection show uuid", &["ipv4.method:auto\nipv4.addresses:\nipv4.gateway:--\nipv4.dns:192.168.1.1,8.8.8.8"])
            .on("WIFI radio", &["enabled"]);
        let run = Run::new("oku");
        let all = run.ask(&board, "get", &Value::Null).unwrap();
        assert_eq!(all["devices"].as_array().unwrap().len(), 2);
        let wire = &all["devices"][0];
        assert_eq!(
            (&wire["hardware"], &wire["dns"][1]),
            (&json!("00:E0:4C"), &json!("8.8.8.8"))
        );
        assert_eq!(all["devices"][1]["state"], "connecting");
        assert_eq!(all["saved"].as_array().unwrap().len(), 1);
        assert_eq!(all["saved"][0]["name"], "Kablolu: 2");
        assert_eq!(all["saved"][0]["gateway"], "");
        assert_eq!(all["wifi"], true);
    }
}
