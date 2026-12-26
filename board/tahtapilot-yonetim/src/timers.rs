//! What the board does by itself at its time: systemd's timers.

use std::{collections::BTreeMap, time::Duration};

use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure},
    services,
};

/// Without it no repair would reach the board any more.
const KEPT: &str = "tahtapilot-update.timer";

/// These belong to the page "Otomatik görevler", with their hours and days; the
/// last one switches the board off.
const TASKS: [&str; 3] = [
    "tahtapilot-hazirlik.timer",
    "tahtapilot-temizlik.timer",
    "tahtapilot-kapanma.timer",
];

pub fn answer(board: &impl Board, what: &str, with: &Value) -> Answer {
    if what == "list" {
        return list(board);
    }
    let part = |b: u8| b.is_ascii_alphanumeric() || b"@._-:\\".contains(&b);
    let name = with["name"].as_str().filter(|n| {
        n.strip_suffix(".timer").is_some() && !n.starts_with(['-', '.']) && n.bytes().all(part)
    });
    let name = name.ok_or_else(|| Failure::wrong("name"))?;
    if TASKS.contains(&name) {
        return Err(Failure::new("gorev-sayfasi", name));
    }
    match what {
        "set" => {
            let on = with["on"].as_bool().ok_or_else(|| Failure::wrong("on"))?;
            if name == KEPT && !on {
                return Err(Failure::new("gerekli", name));
            }
            let what = if on { "enable" } else { "disable" };
            let args = [what, "--now", "--", name];
            board
                .run_for(Duration::from_mins(1), "systemctl", &args)
                .map(|_| Value::Null)
        }
        // What it would start at its time, now.
        "run" => {
            let unit = board.run(
                "systemctl",
                &["show", "--property=Unit", "--value", "--", name],
            )?;
            if !unit.ends_with(".service") {
                return Err(Failure::new("gerekli", unit));
            }
            let with = json!({ "name": unit });
            services::answer(board, "begin", &with)
        }
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

fn list(board: &impl Board) -> Answer {
    let ask = |args: &[&str]| -> Result<Vec<Value>, Failure> {
        let said = board.run(
            "systemctl",
            &[args, &["--no-pager", "--output=json"]].concat(),
        )?;
        serde_json::from_str(&said).map_err(|e| Failure::new("program", e.to_string()))
    };
    let mut all = BTreeMap::<String, Value>::new();
    let mut put = |name: &Value, part: &str, value: Value| {
        if let Some(name) = name.as_str().filter(|n| !n.ends_with("@.timer")) {
            all.entry(name.to_owned()).or_insert_with(|| json!({}))[part] = value;
        }
    };
    for one in ask(&["list-unit-files", "--type=timer"])? {
        put(&one["unit_file"], "start", one["state"].clone());
    }
    for one in ask(&["list-units", "--type=timer", "--all"])? {
        if one["load"] != "not-found" {
            put(&one["unit"], "about", one["description"].clone());
            put(&one["unit"], "on", json!(one["active"] == "active"));
        }
    }
    for one in ask(&["list-timers", "--all"])? {
        // In millionths of a second; nought is never.
        let time = |part: &str| json!(one[part].as_u64().filter(|t| *t > 0).map(|t| t / 1_000_000));
        put(&one["unit"], "next", time("next"));
        put(&one["unit"], "last", time("last"));
        put(&one["unit"], "does", one["activates"].clone());
    }
    let rows = all.into_iter().map(|(name, t)| {
        json!({
            "kept": name == KEPT, "task": TASKS.contains(&name.as_str()), "name": name, "about": t["about"], "start": t["start"],
            "on": t["on"] == true, "next": t["next"], "last": t["last"], "does": t["does"],
        })
    });
    Ok(rows.collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    #[test]
    fn three_lists_become_one() {
        let board = Fake::default()
            .on("list-unit-files", &[r#"[{"unit_file":"a.timer","state":"enabled"},{"unit_file":"b.timer","state":"disabled"},{"unit_file":"c@.timer","state":"static"}]"#])
            .on("list-units", &[r#"[{"unit":"a.timer","load":"loaded","active":"active","description":"Her gün"},{"unit":"yok.timer","load":"not-found","active":"inactive","description":"yok"}]"#])
            .on("list-timers", &[r#"[{"next":1797703360754696,"last":0,"unit":"a.timer","activates":"a.service"}]"#]);
        assert_eq!(
            answer(&board, "list", &Value::Null).unwrap(),
            json!([
                {"kept": false, "task": false, "name": "a.timer", "about": "Her gün", "start": "enabled", "on": true, "next": 1_797_703_360, "last": null, "does": "a.service"},
                {"kept": false, "task": false, "name": "b.timer", "about": null, "start": "disabled", "on": false, "next": null, "last": null, "does": null},
            ])
        );
    }

    #[test]
    fn switched_and_run_but_never_the_boards_end() {
        let ask = |board: &Fake, what, with: Value| answer(board, what, &with);
        let board = Fake::default().on("--property=Unit ", &["a.service"]);
        ask(&board, "set", json!({"name": "a.timer", "on": false})).unwrap();
        assert_eq!(board.called("systemctl disable --now -- a.timer"), 1);
        ask(&board, "run", json!({"name": "a.timer"})).unwrap();
        assert_eq!(board.called("systemctl start --no-block -- a.service"), 1);
        let no = ask(&board, "set", json!({"name": KEPT, "on": false})).unwrap_err();
        assert_eq!(no.code, "gerekli");
        for unit in ["systemd-poweroff.service", "reboot.target", ""] {
            let board = Fake::default().on("--property=Unit ", &[unit]);
            let no = ask(&board, "run", json!({"name": "a.timer"})).unwrap_err();
            assert_eq!((no.code, board.called("start")), ("gerekli", 0), "{unit}");
        }
        for (name, what) in TASKS.iter().flat_map(|t| [(t, "run"), (t, "set")]) {
            let board = Fake::default();
            let no = ask(&board, what, json!({"name": name, "on": true})).unwrap_err();
            assert_eq!((no.code, board.called("")), ("gorev-sayfasi", 0));
        }
        for name in ["a.service", "-a.timer", "a b.timer", ""] {
            let no = ask(&board, "set", json!({"name": name, "on": true})).unwrap_err();
            assert_eq!(no.code, "istek");
        }
    }
}
