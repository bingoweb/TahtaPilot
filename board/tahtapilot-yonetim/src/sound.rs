//! The board's loudspeakers and microphones, as the session's own sound
//! server knows them.

use serde_json::{Value, json};

use crate::board::{Answer, Board, Failure, Session, as_user, session};

const TEST: &str = "/usr/share/sounds/freedesktop/stereo/complete.oga";

pub fn answer(board: &impl Board, what: &str, with: &Value) -> Answer {
    let session = session(board)?;
    let kind = match with["kind"].as_str() {
        Some("output") => &OUTPUT,
        Some("microphone") => &MICROPHONE,
        _ => return Err(Failure::wrong("kind")),
    };
    let id = with["id"].as_str().ok_or_else(|| Failure::wrong("id"))?;
    // Only what the board has; never a word of pactl's own.
    let known = list(board, &session, kind)?;
    if !known.iter().any(|d| d["id"] == id) {
        return Err(Failure::new("yok", id));
    }
    let run = |args: &[&str]| as_user(board, &session, &[&["pactl"], args].concat());
    match what {
        "set" => {
            if with["main"] == true {
                run(&[&format!("set-default-{}", kind.one), id])?;
            }
            if let Some(level) = with["level"].as_u64() {
                if level > 100 {
                    return Err(Failure::wrong("level"));
                }
                let level = format!("{level}%");
                run(&[&format!("set-{}-volume", kind.one), id, &level])?;
            }
            if let Some(muted) = with["muted"].as_bool() {
                let muted = if muted { "1" } else { "0" };
                run(&[&format!("set-{}-mute", kind.one), id, muted])?;
            }
            Ok(Value::Null)
        }
        "test" if kind.one == "sink" => {
            let to = format!("--device={id}");
            as_user(board, &session, &["timeout", "10", "paplay", &to, TEST])?;
            Ok(Value::Null)
        }
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

/// What the settings page shows.
pub fn read(board: &impl Board, session: &Session) -> Value {
    let list = |kind| list(board, session, kind).ok();
    json!({ "outputs": list(&OUTPUT), "microphones": list(&MICROPHONE) })
}

struct Kind {
    one: &'static str,
    all: &'static str,
}

const OUTPUT: Kind = Kind {
    one: "sink",
    all: "sinks",
};
const MICROPHONE: Kind = Kind {
    one: "source",
    all: "sources",
};

fn list(board: &impl Board, session: &Session, kind: &Kind) -> Result<Vec<Value>, Failure> {
    let run = |args: &[&str]| as_user(board, session, &[&["pactl"], args].concat());
    let main = run(&[&format!("get-default-{}", kind.one)])?;
    let said = run(&["-f", "json", "list", kind.all])?;
    let all: Vec<Value> =
        serde_json::from_str(&said).map_err(|e| Failure::new("program", e.to_string()))?;
    let devices = all.iter().filter_map(|d| {
        let id = d["name"].as_str()?;
        // What a loudspeaker plays, offered as a microphone.
        if id.ends_with(".monitor") {
            return None;
        }
        let level = d["volume"].as_object()?.values().next()?["value_percent"]
            .as_str()?
            .trim_end_matches('%')
            .trim()
            .parse::<u64>()
            .ok()?;
        Some(json!({
            "id": id,
            "name": name(d),
            "main": id == main,
            "level": level,
            "muted": d["mute"] == true,
            // The screen's own loudspeaker has a level of its own besides.
            "screen": id.contains("hdmi"),
        }))
    });
    Ok(devices.collect())
}

/// pactl leaves a description with Turkish letters out of its JSON.
fn name(device: &Value) -> &str {
    let about = &device["properties"];
    [
        &device["description"],
        &about["device.description"],
        &about["node.nick"],
        &device["name"],
    ]
    .into_iter()
    .filter_map(Value::as_str)
    .find(|n| !n.is_empty() && *n != "(null)")
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    const SINKS: &str = r#"[{"name":"usb","description":"Sound Bar","mute":true,
        "volume":{"front-left":{"value_percent":"39%"}}},
        {"name":"pci.hdmi-stereo","description":"(null)","mute":false,
        "volume":{"front-left":{"value_percent":"40%"}},
        "properties":{"device.description":"Dahili Ses"}}]"#;

    fn board() -> Fake {
        Fake::logged_in()
            .on("get-default-sink", &["usb"])
            .on("list sinks", &[SINKS])
            .on("get-default-source", &["mic"])
            .on(
                "list sources",
                &[
                    r#"[{"name":"usb.monitor","volume":{"mono":{"value_percent":"1%"}}},
                {"name":"mic","volume":{"mono":{"value_percent":"70%"}}}]"#,
                ],
            )
    }

    #[test]
    fn loudspeakers_and_microphones_are_told_apart() {
        let board = board();
        let all = read(&board, &session(&board).unwrap());
        let usb = json!({"id": "usb", "name": "Sound Bar", "main": true, "level": 39,
            "muted": true, "screen": false});
        assert_eq!(all["outputs"][0], usb);
        assert_eq!(all["outputs"][1]["name"], "Dahili Ses");
        assert_eq!(all["outputs"][1]["screen"], true);
        assert_eq!(all["microphones"].as_array().unwrap().len(), 1);
        assert_eq!(all["microphones"][0]["id"], "mic");
    }

    #[test]
    fn only_a_device_the_board_has_is_set() {
        let board = board();
        let with =
            json!({"kind": "output", "id": "usb", "main": true, "level": 55, "muted": false});
        answer(&board, "set", &with).unwrap();
        assert_eq!(board.called("pactl set-default-sink usb"), 1);
        assert_eq!(board.called("pactl set-sink-volume usb 55%"), 1);
        assert_eq!(board.called("pactl set-sink-mute usb 0"), 1);
        for (with, code) in [
            (json!({"kind": "output", "id": "--help"}), "yok"),
            (json!({"kind": "x", "id": "usb"}), "istek"),
            (
                json!({"kind": "output", "id": "usb", "level": 101}),
                "istek",
            ),
        ] {
            assert_eq!(answer(&board, "set", &with).unwrap_err().code, code);
        }
        assert_eq!(board.called("set-"), 3);
        let with = json!({"kind": "microphone", "id": "mic"});
        assert!(answer(&board, "test", &with).is_err());
        assert_eq!(board.called("paplay"), 0);
    }
}
