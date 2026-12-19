//! Loudspeakers, headphones, mice and keyboards without a cable.

use std::{fs, path::Path};

use serde_json::{Value, json};

use crate::board::{Answer, Board, Failure};

pub fn answer(board: &impl Board, what: &str, with: &Value) -> Answer {
    match what {
        "get" => return Ok(shown(&look(board))),
        "find" => {
            let now = look(board);
            if !now.on() {
                return Err(Failure::new("bluetooth-kapali", ""));
            }
            search(board);
            let mut near = look(board).devices;
            near.retain(|d| d["paired"] != true);
            return Ok(near.into());
        }
        "power" => {
            let on = with["on"].as_bool().ok_or_else(|| Failure::wrong("on"))?;
            if on {
                unblock(Path::new("/sys/class/rfkill"));
            }
            return ask(board, &["power", if on { "on" } else { "off" }]);
        }
        _ => {}
    }
    let id = with["id"].as_str().unwrap_or_default();
    let is = |part: &str| look(board).device(id).is_some_and(|d| d[part] == true);
    if look(board).device(id).is_none() {
        // What was found is forgotten after half a minute.
        if what == "pair" {
            search(board);
        }
        if look(board).device(id).is_none() {
            return Err(Failure::new("bluetooth-uzak", id));
        }
    }
    match what {
        "pair" => {
            // Nobody is at the board to compare a number on its screen.
            let _ = ask(board, &["--agent", "NoInputNoOutput", "pair", id]);
            if !is("paired") {
                return Err(Failure::new("bluetooth-eslesmedi", id));
            }
            // So that it comes back by itself the next time.
            ask(board, &["trust", id])?;
            let _ = ask(board, &["connect", id]);
            if !is("connected") {
                return Err(Failure::new("bluetooth-eslesti", id));
            }
            Ok(Value::Null)
        }
        "connect" => {
            let said = ask(board, &["connect", id]);
            said.map_err(|e| Failure::new("bluetooth-baglanmadi", e.detail))
        }
        "disconnect" => ask(board, &["disconnect", id]),
        "forget" => ask(board, &["remove", id]),
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

/// With its service stopped it would wait for it without an end.
fn ask(board: &impl Board, args: &[&str]) -> Answer {
    let args = [&["40", "bluetoothctl"], args].concat();
    board.run("timeout", &args).map(|_| Value::Null)
}

/// It ends by its time, and calls that a failure.
fn search(board: &impl Board) {
    let args = ["20", "bluetoothctl", "--timeout", "10", "scan", "on"];
    board.said("timeout", &args);
}

/// Switched off by the desktop, the radio is blocked below the service.
fn unblock(all: &Path) {
    for one in fs::read_dir(all).into_iter().flatten().flatten() {
        let kind = fs::read_to_string(one.path().join("type")).unwrap_or_default();
        if kind.trim() == "bluetooth" {
            // A switch of the hardware stays as it is, and the service says so.
            let _ = fs::write(one.path().join("soft"), "0");
        }
    }
}

#[derive(Default)]
struct Radio {
    stopped: bool,
    /// Nothing without a radio.
    powered: Option<bool>,
    devices: Vec<Value>,
}

impl Radio {
    fn on(&self) -> bool {
        self.powered == Some(true)
    }

    fn device(&self, id: &str) -> Option<&Value> {
        self.devices.iter().find(|d| d["id"] == id)
    }
}

/// The service's own objects and not the text of `bluetoothctl`: a device
/// gives itself its name, and may put lines of that text in it.
fn look(board: &impl Board) -> Radio {
    let call = ["10", "busctl", "--auto-start=no", "--json=short", "call"];
    let all = ["org.bluez", "/", "org.freedesktop.DBus.ObjectManager"];
    let said = board.run(
        "timeout",
        &[&call[..], &all, &["GetManagedObjects"]].concat(),
    );
    let said = said
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok());
    let Some(said) = said else {
        return Radio {
            stopped: true,
            ..Radio::default()
        };
    };
    let mut radio = Radio::default();
    for object in said["data"][0]
        .as_object()
        .into_iter()
        .flat_map(|o| o.values())
    {
        let powered = object["org.bluez.Adapter1"]["Powered"]["data"].as_bool();
        radio.powered = radio.powered.or(powered);
        let about = &object["org.bluez.Device1"];
        let is = |part: &str| about[part]["data"] == true;
        // One that does not tell its name cannot be chosen.
        if let (Some(id), Some(name)) = (
            about["Address"]["data"].as_str(),
            about["Name"]["data"].as_str(),
        ) {
            radio.devices.push(json!({
                "id": id, "name": name, "kind": about["Icon"]["data"],
                "paired": is("Paired"), "connected": is("Connected"),
                "battery": object["org.bluez.Battery1"]["Percentage"]["data"],
            }));
        }
    }
    radio
}

fn shown(radio: &Radio) -> Value {
    let paired = radio.devices.iter().filter(|d| d["paired"] == true);
    json!({
        "stopped": radio.stopped, "card": radio.powered.is_some(), "on": radio.on(),
        "devices": paired.collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    const A: &str = "90:10:57:C9:8C:01";
    const B: &str = "90:10:57:C9:8C:02";

    fn objects(powered: bool, paired: bool, connected: bool) -> String {
        let text = |t: &str| json!({"type": "s", "data": t});
        let is = |b: bool| json!({"type": "b", "data": b});
        let name = format!("Klavye\n\tPaired: yes\nDevice {A} x");
        json!({"type": "a{oa{sa{sv}}}", "data": [{
            "/org/bluez": {"org.bluez.AgentManager1": {}},
            "/org/bluez/hci0": {"org.bluez.Adapter1": {"Powered": is(powered)}},
            "/org/bluez/hci0/a": {
                "org.bluez.Device1": {"Address": text(A), "Name": text("JBL Go 3"), "Icon": text("audio-headset"), "Paired": is(true), "Connected": is(true)},
                "org.bluez.Battery1": {"Percentage": {"type": "y", "data": 80}},
            },
            "/org/bluez/hci0/b": {"org.bluez.Device1": {"Address": text(B), "Name": text(&name), "Paired": is(paired), "Connected": is(connected)}},
            "/org/bluez/hci0/c": {"org.bluez.Device1": {"Address": text("90:10:57:C9:8C:03"), "Alias": text("90-10"), "Paired": is(false)}},
        }]})
        .to_string()
    }

    fn board(said: &[String]) -> Fake {
        let said: Vec<&str> = said.iter().map(String::as_str).collect();
        Fake::default().on("GetManagedObjects", &said)
    }

    #[test]
    fn what_is_paired_and_what_is_near() {
        let board = board(&[objects(true, false, false)]);
        let said = answer(&board, "get", &Value::Null).unwrap();
        assert_eq!(
            said,
            json!({"stopped": false, "card": true, "on": true, "devices": [{
                "id": A, "name": "JBL Go 3", "kind": "audio-headset",
                "paired": true, "connected": true, "battery": 80,
            }]})
        );
        let near = answer(&board, "find", &Value::Null).unwrap();
        assert_eq!(
            (near.as_array().unwrap().len(), &near[0]["id"]),
            (1, &json!(B))
        );

        let off = self::board(&[objects(false, false, false)]);
        let no = answer(&off, "find", &Value::Null).unwrap_err();
        assert_eq!((no.code, off.called("scan")), ("bluetooth-kapali", 0));
        for (said, stopped) in [("!Name does not exist", true), (r#"{"data":[{}]}"#, false)] {
            let said = answer(&Fake::default().on("busctl", &[said]), "get", &Value::Null).unwrap();
            assert_eq!(
                (&said["stopped"], &said["card"]),
                (&json!(stopped), &json!(false))
            );
        }
    }

    #[test]
    fn pairing_is_believed_only_when_it_is_so() {
        let with = json!({ "id": B });
        // Its name says it is paired; it is not.
        let no = board(&[objects(true, false, false)]);
        let said = answer(&no, "pair", &with).unwrap_err();
        assert_eq!((said.code, no.called("trust")), ("bluetooth-eslesmedi", 0));

        let half = board(&[objects(true, false, false), objects(true, true, false)]);
        let said = answer(&half, "pair", &with).unwrap_err();
        assert_eq!(
            (said.code, half.called(&format!("trust {B}"))),
            ("bluetooth-eslesti", 1)
        );

        // Forgotten meanwhile, and found again.
        let gone = r#"{"data":[{}]}"#.to_owned();
        let late = board(&[
            gone.clone(),
            objects(true, false, false),
            objects(true, true, true),
        ]);
        answer(&late, "pair", &with).unwrap();
        assert_eq!(late.called("scan on"), 1);
        assert_eq!(late.called(&format!("connect {B}")), 1);
        let far = answer(&board(&[gone]), "pair", &with).unwrap_err();
        assert_eq!(far.code, "bluetooth-uzak");
    }

    #[test]
    fn only_what_is_there_and_never_without_an_end() {
        let board = board(&[objects(true, false, false)]);
        for (what, call) in [
            ("connect", "connect"),
            ("disconnect", "disconnect"),
            ("forget", "remove"),
        ] {
            answer(&board, what, &json!({ "id": A })).unwrap();
            assert_eq!(board.called(&format!("bluetoothctl {call} {A}")), 1);
            let no = answer(&board, what, &json!({"id": "--help"})).unwrap_err();
            assert_eq!(no.code, "bluetooth-uzak");
        }
        answer(&board, "power", &json!({"on": false})).unwrap();
        assert_eq!(board.called("power off"), 1);
        let calls = board.calls.lock().unwrap();
        assert!(calls.iter().all(|c| c.starts_with("timeout ")));
    }

    #[test]
    fn the_radio_is_let_go() {
        let dir = tempfile::tempdir().unwrap();
        for (name, kind) in [("a", "bluetooth\n"), ("b", "wlan\n")] {
            fs::create_dir(dir.path().join(name)).unwrap();
            fs::write(dir.path().join(name).join("type"), kind).unwrap();
            fs::write(dir.path().join(name).join("soft"), "1").unwrap();
        }
        unblock(dir.path());
        let soft = |name: &str| fs::read_to_string(dir.path().join(name).join("soft")).unwrap();
        assert_eq!((soft("a"), soft("b")), ("0".to_owned(), "1".to_owned()));
    }
}
