//! Switching on a board that is off (ADR 0040). It hears nothing from the
//! internet, so another board in the school that is on calls it, with the
//! addresses of its network cards that this computer wrote down earlier.

use std::{
    io::{BufRead as _, BufReader, Write as _},
    net::{Ipv4Addr, UdpSocket},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{
    agent, boards,
    boards::{Board, Boards, Refused},
    link, log,
};

/// From the packet until the board is at the server again: its start takes
/// about a minute.
const COMES_WITHIN: Duration = Duration::from_secs(180);
/// Nobody else could call it: only this computer did, if it is in the school.
const ALONE_WITHIN: Duration = Duration::from_secs(90);
const LOOK_EVERY: Duration = Duration::from_secs(10);
/// One that does not answer must not hold the others' answer back.
const ANSWERS_WITHIN: Duration = Duration::from_secs(60);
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

/// One question to a board this window is not for.
pub fn ask(ssh: &[String], board: &Board, boards: &Boards, what: &str, with: &Value) -> Answer {
    let mut command = ssh.to_vec();
    command.extend(board.target(boards.home()));
    command.push(agent::PROGRAM.to_owned());
    exchange(&command, what, with, ANSWERS_WITHIN)
}

type Answer = Result<Value, String>;

fn exchange(command: &[String], what: &str, with: &Value, limit: Duration) -> Answer {
    let mut child = link::start(command).map_err(|e| e.to_string())?;
    let (to, from) = (child.stdin.take(), child.stdout.take());
    let errors = child.stderr.take().map(link::Said::listen);
    let (tell, told) = std::sync::mpsc::channel();
    let reader = from.map(|from| {
        thread::spawn(move || {
            for line in BufReader::new(from).lines().map_while(Result::ok) {
                // The board also tells things nobody asked for.
                let said: Value = serde_json::from_str(&line).unwrap_or_default();
                if said["id"] == OWN {
                    let _ = tell.send(said);
                    return;
                }
            }
        })
    });
    let request = json!({ "id": OWN, "do": what, "with": with });
    // Kept until the answer is here: its end would be the end of the board's
    // program too.
    let written = to.map(|mut to| writeln!(to, "{request}").map(|()| to));
    let said = told.recv_timeout(limit);
    drop(written);
    let _ = child.kill();
    let _ = child.wait();
    drop(reader);
    match said {
        Ok(said) if said["error"].is_null() => Ok(said["ok"].clone()),
        Ok(said) => Err(format!("{} {}", said["error"], said["detail"])),
        // Why `ssh` ended, when it did.
        Err(e) => Err(format!(
            "{e} {}",
            errors.map_or_else(String::new, |e| e.all())
        )),
    }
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
    let others = callers(boards, id, &online);
    let with = json!({ "macs": macs });
    let called = thread::scope(|all| {
        let asked: Vec<_> = others
            .iter()
            .map(|other| all.spawn(|| ask(ssh, other, boards, "wake.send", &with)))
            .collect();
        let mut called = 0;
        for (other, asked) in others.iter().zip(asked) {
            match asked.join() {
                Ok(Ok(_)) => called += 1,
                said => log::write(&format!("{} did not call: {said:?}", other.name)),
            }
        }
        called
    });
    let within = if others.is_empty() {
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
    Err((why(others.len(), called), String::new()))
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
    fn the_answer_is_picked_out_of_what_the_board_tells() {
        let said = json!({ "id": OWN, "ok": 1 }).to_string();
        let ask = |answer: &str, limit| {
            let command: Vec<String> = if cfg!(windows) {
                let run = format!(
                    "$null = [Console]::In.ReadLine(); '{{\"tell\":\"status\"}}'; '{answer}'; Start-Sleep 30"
                );
                ["powershell", "-NoProfile", "-Command", &run]
                    .map(str::to_owned)
                    .into()
            } else {
                let run = format!(
                    "read -r l; echo '{{\"tell\":\"status\"}}'; echo '{answer}'; exec sleep 30"
                );
                ["sh", "-c", &run].map(str::to_owned).into()
            };
            exchange(
                &command,
                "wake.send",
                &Value::Null,
                Duration::from_secs(limit),
            )
        };
        assert_eq!(ask(&said, 25), Ok(json!(1)));
        let refused = json!({ "id": OWN, "error": "uyandir-ag", "detail": "" }).to_string();
        assert!(ask(&refused, 25).unwrap_err().contains("uyandir-ag"));
        assert!(ask("{}", 2).is_err());
        // What `ssh` says when it cannot connect is not lost.
        let gone = if cfg!(windows) {
            ["cmd", "/c", "echo reddedildi 1>&2"]
        } else {
            ["sh", "-c", "echo reddedildi >&2"]
        };
        let limit = Duration::from_secs(25);
        let said = exchange(&gone.map(str::to_owned), "wake.send", &Value::Null, limit);
        assert!(said.unwrap_err().contains("reddedildi"));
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
