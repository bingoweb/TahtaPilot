//! Switching on a board that is off (ADR 0040). It hears nothing from the
//! internet, so another board in the school that is on calls it, with the
//! addresses of its network cards that this computer wrote down earlier.

use std::{
    net::{Ipv4Addr, UdpSocket},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{
    boards,
    boards::{Board, Boards, Refused},
    log, others,
};

/// From the packet until the board is at the server again: its start takes
/// about a minute.
const COMES_WITHIN: Duration = Duration::from_secs(180);
/// Nobody else could call it: only this computer did, if it is in the school.
const ALONE_WITHIN: Duration = Duration::from_secs(90);
const LOOK_EVERY: Duration = Duration::from_secs(10);
/// "Discard".
const PORT: u16 = 9;
/// The number of the question that the program itself asks the board.
const OWN: &str = "pc-uyandirma";

/// A wired network card of a board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub mac: String,
    /// The board's network came through it.
    pub cable: bool,
    /// On a USB adapter: it may have no power while the board is off.
    pub usb: bool,
}

impl Card {
    pub fn read(from: &Value) -> Option<Self> {
        let mac = from["mac"].as_str().filter(|m| address(m).is_some())?;
        Some(Self {
            mac: mac.to_owned(),
            cable: from["cable"] == true,
            usb: from["usb"] == true,
        })
    }

    pub fn written(&self) -> Value {
        json!({ "mac": self.mac, "cable": self.cable, "usb": self.usb })
    }
}

fn address(mac: &str) -> Option<[u8; 6]> {
    let plain = |p: &str| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit());
    let parts = mac.split(':').map(|p| {
        let part = Some(p).filter(|p| plain(p))?;
        u8::from_str_radix(part, 16).ok()
    });
    parts.collect::<Option<Vec<_>>>()?.try_into().ok()
}

/// Asks a board for its cards, over the dashboard's own connection.
pub fn question() -> String {
    json!({ "id": OWN, "do": "wake.ready", "with": {} }).to_string()
}

/// The answer to `question`, which is not the page's; empty from a board that
/// is older or has none.
pub fn answered(line: &str) -> Option<Vec<Card>> {
    if !line.contains(OWN) {
        return None;
    }
    let said: Value = serde_json::from_str(line).ok()?;
    (said["id"] == OWN).then(|| cards(&said["ok"]))
}

pub fn cards(from: &Value) -> Vec<Card> {
    let all = from.as_array().into_iter().flatten();
    all.filter_map(Card::read).collect()
}

/// Has the board called, and waits until it is there.
pub fn wake(boards: &Boards, id: &str, ssh: &[String]) -> Result<(), Refused> {
    let boards = &boards.again();
    let unknown = ("uyandir-bilinmiyor", String::new());
    let board = boards.choose(Some(id)).ok_or_else(|| unknown.clone())?;
    if board.cards.is_empty() {
        return Err(unknown);
    }
    let online = boards::online(boards)?;
    if online.iter().any(|o| o == id) {
        return Ok(());
    }
    let macs: Vec<&str> = board.cards.iter().map(|c| c.mac.as_str()).collect();
    // This computer may be in the school itself.
    call_from_here(&board.cards);
    let on = callers(boards, id, &online);
    let with = json!({ "macs": macs });
    let called = thread::scope(|all| {
        let asked: Vec<_> = on
            .iter()
            .map(|other| all.spawn(|| others::ask(ssh, other, boards, "wake.send", &with)))
            .collect();
        let mut called = 0;
        for (other, asked) in on.iter().zip(asked) {
            match asked.join() {
                Ok(Ok(_)) => called += 1,
                said => log::write(&format!("{} did not call: {said:?}", other.name)),
            }
        }
        called
    });
    let within = if on.is_empty() {
        ALONE_WITHIN
    } else {
        COMES_WITHIN
    };
    let until = Instant::now() + within;
    while Instant::now() < until {
        thread::sleep(LOOK_EVERY);
        // The internet may be away for a moment.
        if boards::online(boards).is_ok_and(|now| now.iter().any(|o| o == id)) {
            return Ok(());
        }
    }
    Err((why(on.len(), called), String::new()))
}

/// The boards that can call it.
fn callers<'a>(boards: &'a Boards, id: &str, online: &[String]) -> Vec<&'a Board> {
    let all = boards.all.iter();
    all.filter(|b| b.id != id && online.contains(&b.id))
        .collect()
}

const fn why(others: usize, called: usize) -> &'static str {
    match (others, called) {
        (0, _) => "uyandir-kimse",
        (_, 0) => "uyandir-gonderilmedi",
        _ => "uyandir-gelmedi",
    }
}

fn call_from_here(cards: &[Card]) {
    let sent = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).and_then(|socket| {
        socket.set_broadcast(true)?;
        for card in cards.iter().filter_map(|c| address(&c.mac)) {
            let packet = [&[0xff; 6][..], &card.repeat(16)].concat();
            socket.send_to(&packet, (Ipv4Addr::BROADCAST, PORT))?;
        }
        Ok(())
    });
    if let Err(e) = sent {
        log::write(&format!("this computer did not call: {e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_programs_own_answer_is_taken() {
        let card = json!({ "mac": "a4:17:91:37:d2:ed", "cable": true, "usb": false });
        let odd = json!({ "mac": "a4:17:91:37:d2:+d" });
        let line = json!({ "id": OWN, "ok": [card, odd] }).to_string();
        let own = answered(&line).unwrap();
        assert_eq!(own.iter().map(Card::written).collect::<Vec<_>>(), [card]);
        let old = json!({ "id": OWN, "error": "bilinmiyor", "detail": "wake.ready" });
        assert_eq!(answered(&old.to_string()), Some(Vec::new()));
        // The page's own answer may hold any text.
        let page = json!({ "id": 4, "ok": OWN }).to_string();
        assert_eq!(answered(&page), None);
        assert_eq!(answered(r#"{"id":4,"ok":null}"#), None);
    }

    #[test]
    fn only_boards_that_are_on_call_another() {
        let board = |id: &str| Board {
            id: id.repeat(64),
            name: id.into(),
            host: None,
            cards: Vec::new(),
        };
        let boards = Boards::of(vec![board("a"), board("b"), board("c")]);
        let online = ["a".repeat(64), "b".repeat(64), "d".repeat(64)];
        let found = callers(&boards, &"a".repeat(64), &online);
        assert_eq!(found, [&board("b")]);
        assert_eq!(why(0, 0), "uyandir-kimse");
        assert_eq!(why(2, 0), "uyandir-gonderilmedi");
        assert_eq!(why(2, 1), "uyandir-gelmedi");
    }
}
