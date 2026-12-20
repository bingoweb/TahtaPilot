//! Switching boards on from afar (ADR 0040). A board that is off hears only
//! the magic packet, and only from its own network: so one that is on sends
//! it, and each one is told beforehand to listen for it.

use std::{fs, path::Path, time::Duration};

use serde_json::{Value, json};

use crate::board::{Answer, Board, Failure};

/// A packet may get lost, and nobody says that it arrived.
const TIMES: usize = 3;
const BETWEEN: Duration = Duration::from_millis(200);
const MOST: usize = 16;

pub fn answer(board: &impl Board, sys: &Path, what: &str, with: &Value) -> Answer {
    match what {
        "ready" => ready(board, sys),
        "send" => send(board, sys, with),
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

/// The wired cards that can switch the board on, each told to listen.
/// After a restart the package's udev rule does the same.
fn ready(board: &impl Board, sys: &Path) -> Answer {
    let mut cards = Vec::new();
    for name in own_cards(sys)? {
        let at = sys.join("class/net").join(&name);
        let read = |part: &str| fs::read_to_string(at.join(part)).unwrap_or_default();
        if at.join("phy80211").exists() || read("type").trim() != "1" {
            continue;
        }
        // One that cannot be asked does not hide the others.
        let said = board.said("ethtool", &[&name]);
        if !waking(&said, "Supports Wake-on:") {
            continue;
        }
        if !waking(&said, "Wake-on:") && board.run("ethtool", &["-s", &name, "wol", "g"]).is_err() {
            continue;
        }
        let way = fs::canonicalize(at.join("device")).unwrap_or_default();
        cards.push(json!({
            "mac": read("address").trim(),
            "cable": read("carrier").trim() == "1",
            // Its socket may have no power while the board is off.
            "usb": way.iter().any(|part| part.to_string_lossy().starts_with("usb")),
        }));
    }
    Ok(json!(cards))
}

/// Whether `g`, the magic packet, is among the letters after this name.
fn waking(said: &str, name: &str) -> bool {
    let mut lines = said.lines();
    lines.any(|l| l.trim().strip_prefix(name).is_some_and(|l| l.contains('g')))
}

/// Not Docker's, and not the loopback: those have no device behind them.
fn own_cards(sys: &Path) -> Result<Vec<String>, Failure> {
    let at = sys.join("class/net");
    let all = fs::read_dir(&at).map_err(|e| Failure::io(&e, at.display()))?;
    let mut names: Vec<String> = all
        .filter_map(Result::ok)
        .filter(|e| e.path().join("device").exists())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    Ok(names)
}

/// Sends every card in `with` its packet, into each network the board is on.
/// `etherwake` writes straight onto the cable and opens no port.
fn send(board: &impl Board, sys: &Path, with: &Value) -> Answer {
    let macs = with["macs"].as_array().filter(|m| m.len() <= MOST);
    let macs: Option<Vec<&str>> = macs
        .into_iter()
        .flatten()
        .map(|m| m.as_str().filter(|m| is_address(m)))
        .collect();
    let macs = macs
        .filter(|m| !m.is_empty())
        .ok_or_else(|| Failure::wrong("macs"))?;
    let carrier = |name: &str| sys.join("class/net").join(name).join("carrier");
    let on = |name: &String| fs::read_to_string(carrier(name)).is_ok_and(|c| c.trim() == "1");
    let mut networks = own_cards(sys)?;
    networks.retain(on);
    let mut failed = Failure::new("uyandir-ag", "");
    let mut sent = vec![false; networks.len()];
    for turn in 0..TIMES {
        if turn > 0 {
            board.sleep(BETWEEN);
        }
        for (network, sent) in networks.iter().zip(&mut sent) {
            let call = |mac: &&str| board.run("etherwake", &["-b", "-i", network, mac]);
            match macs.iter().try_for_each(|mac| call(mac).map(drop)) {
                Ok(()) => *sent = true,
                Err(e) => failed.detail = e.detail,
            }
        }
    }
    match sent.iter().filter(|sent| **sent).count() {
        0 => Err(failed),
        reached => Ok(json!(reached)),
    }
}

/// `a4:17:91:37:d2:ed`; it becomes an argument of a program.
fn is_address(mac: &str) -> bool {
    let plain = |p: &str| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit());
    mac.split(':').count() == 6 && mac.split(':').all(plain)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;
    use crate::board::tests::Fake;

    const CARD: &str = "a4:17:91:37:d2:ed";

    /// A wired card, one on a USB adapter, a wireless one and Docker's.
    fn sys() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let net = dir.path().join("class/net");
        for (name, device) in [
            ("enp1s0", "devices/pci0/01:00.0"),
            ("enx1", "devices/pci0/usb3/3-7"),
            ("wlp0", "devices/pci0/14.3"),
            ("docker0", ""),
        ] {
            let at = net.join(name);
            fs::create_dir_all(&at).unwrap();
            fs::write(at.join("type"), "1\n").unwrap();
            fs::write(at.join("address"), format!("{CARD}\n")).unwrap();
            if !device.is_empty() {
                let device = dir.path().join(device);
                fs::create_dir_all(&device).unwrap();
                symlink(device, at.join("device")).unwrap();
            }
        }
        fs::write(net.join("enx1/carrier"), "1\n").unwrap();
        fs::create_dir(net.join("wlp0/phy80211")).unwrap();
        dir
    }

    fn ask(board: &Fake, sys: &Path, what: &str) -> Answer {
        answer(board, sys, what, &Value::Null)
    }

    #[test]
    fn every_wired_card_is_told_to_listen() {
        let off = "\tSupports Wake-on: pumbg\n\tWake-on: d\n";
        let on = "\tSupports Wake-on: pumbg\n\tWake-on: g\n";
        let board = Fake::default()
            .on("ethtool enp1s0", &[off])
            .on("ethtool enx1", &[on]);
        let sys = sys();
        let cards = ask(&board, sys.path(), "ready").unwrap();
        let told = json!([
            { "mac": CARD, "cable": false, "usb": false },
            { "mac": CARD, "cable": true, "usb": true },
        ]);
        assert_eq!(cards, told);
        assert_eq!(board.called("ethtool -s enp1s0 wol g"), 1);
        assert_eq!(board.called("ethtool -s"), 1);
        assert_eq!(board.called("wlp0") + board.called("docker0"), 0);
    }

    #[test]
    fn a_card_that_cannot_wake_is_not_offered() {
        let board = Fake::default().on("ethtool", &["\tSupports Wake-on: d\n\tWake-on: d\n"]);
        assert_eq!(ask(&board, sys().path(), "ready").unwrap(), json!([]));
        assert_eq!(board.called("ethtool -s"), 0);
    }

    #[test]
    fn the_packet_goes_into_the_boards_own_networks() {
        let board = Fake::default();
        let with = json!({ "macs": [CARD, "00:e0:4c:36:01:31"] });
        assert_eq!(answer(&board, sys().path(), "send", &with), Ok(json!(1)));
        for mac in [CARD, "00:e0:4c:36:01:31"] {
            let call = format!("etherwake -b -i enx1 {mac}");
            assert_eq!(board.called(&call), TIMES);
        }
        // Neither Docker's network nor a card without a cable.
        assert_eq!(board.called("etherwake"), 2 * TIMES);
    }

    #[test]
    fn nothing_sent_is_never_a_success() {
        let with = json!({ "macs": [CARD] });
        let send = |board: &Fake, sys: &Path| answer(board, sys, "send", &with).unwrap_err();
        let cut = Fake::default().on("etherwake", &["!SIOCGIFHWADDR"]);
        let said = send(&cut, sys().path());
        assert_eq!(said, Failure::new("uyandir-ag", "SIOCGIFHWADDR"));
        let alone = sys();
        fs::remove_file(alone.path().join("class/net/enx1/carrier")).unwrap();
        let said = send(&Fake::default(), alone.path());
        assert_eq!(said.code, "uyandir-ag");
    }

    #[test]
    fn only_addresses_of_cards_are_taken() {
        let board = Fake::default();
        for odd in [
            json!([]),
            json!(["a4:17:91:37:d2"]),
            json!(["a4:17:91:37:d2:ed:00"]),
            json!(["a4:17:91:37:d2:+d"]),
            json!(["-u"]),
            json!([CARD, 5]),
            json!(vec![CARD; MOST + 1]),
            Value::Null,
        ] {
            let with = json!({ "macs": odd });
            let said = answer(&board, sys().path(), "send", &with);
            assert_eq!(said.unwrap_err().code, "istek", "{with}");
        }
        assert_eq!(board.called("etherwake"), 0);
    }
}
