//! The board's journal: the newest first, older ones page by page, and what
//! came after the last one that was seen.

use std::time::Duration;

use serde_json::{Value, json};

use crate::board::{Answer, Board, Failure};

const PAGE: usize = 200;
/// The last line when the time was up: what was found until then is not all.
pub const TOO_LONG: &str = "uzun";
pub const RUN: &str =
    "timeout 20 journalctl \"$@\"; s=$?; [ $s != 124 ] || { echo; echo uzun; exit 0; }; exit $s";

/// `with`: `unit`, `level` (0–7), `find`, `boot` (0 is this one, -1 the one
/// before); `before` or `after` is where an earlier answer ended.
pub fn read(board: &impl Board, with: &Value) -> Answer {
    let text = |key: &str| with[key].as_str().filter(|t| !t.is_empty());
    let mut args: Vec<String> = [
        "-c",
        RUN,
        "sh",
        "--no-pager",
        "--quiet",
        "--output=json",
        "--output-fields=MESSAGE,PRIORITY,SYSLOG_IDENTIFIER,_COMM,_SYSTEMD_UNIT",
    ]
    .map(str::to_owned)
    .into();
    if let Some(unit) = text("unit") {
        args.push(format!("--unit={unit}"));
    }
    if let Some(level) = with["level"].as_u64().filter(|l| *l < 7) {
        args.push(format!("--priority={level}"));
    }
    if let Some(boot) = with["boot"].as_i64() {
        args.push(format!("--boot={boot}"));
    }
    if let Some(find) = text("find") {
        args.push("--case-sensitive=no".to_owned());
        args.push(format!("--grep={}", as_it_is(find)));
    }
    let (before, after) = (text("before"), text("after"));
    // One more tells whether there are older ones; the page before ended with
    // the first one here.
    let mut lines = PAGE + 1;
    if let Some(after) = after {
        // The first ones after it: the page asks for the rest.
        lines = PAGE;
        args.push(format!("--after-cursor={after}"));
    } else {
        args.push("--reverse".to_owned());
        if let Some(before) = before {
            args.push(format!("--cursor={before}"));
            lines += 1;
        }
    }
    // With both a search and a number of lines it reads backwards from the end
    // through all there is.
    if after.is_none() || text("find").is_none() {
        args.push(format!("--lines={lines}"));
    }
    // Taken before the search, for going on from here when it finds nothing.
    let tail = (text("find").is_some() && before.is_none() && after.is_none())
        .then(|| tail(board))
        .flatten();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let said = match board.run_for(Duration::from_secs(30), "sh", &args) {
        Ok(said) => said,
        // Nothing that matches is a failure for it, without a word.
        Err(e) if e.detail.is_empty() => String::new(),
        Err(e) => return Err(e),
    };
    if said.lines().next_back() == Some(TOO_LONG) {
        return Err(Failure::new("uzun-surdu", ""));
    }
    let mut rows: Vec<Value> = said
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .map(|one| row(&one))
        .take(lines)
        .collect();
    if before.is_some() && rows.first().is_some_and(|r| r["cursor"] == with["before"]) {
        rows.remove(0);
    }
    if after.is_some() {
        rows.reverse();
    }
    let more = rows.len() > PAGE || (after.is_some() && rows.len() == PAGE);
    rows.truncate(PAGE);
    Ok(json!({ "rows": rows, "more": more, "tail": tail }))
}

/// Where the journal ends now.
fn tail(board: &impl Board) -> Option<String> {
    let args = [
        "--no-pager",
        "--quiet",
        "--output=json",
        "--output-fields=PRIORITY",
        "--lines=1",
    ];
    let said = board.run("journalctl", &args).ok()?;
    let one: Value = serde_json::from_str(&said).ok()?;
    one["__CURSOR"].as_str().map(str::to_owned)
}

/// The words themselves, not a pattern.
fn as_it_is(find: &str) -> String {
    let mut all = String::new();
    for c in find.chars() {
        if c.is_ascii_punctuation() {
            all.push('\\');
        }
        all.push(c);
    }
    all
}

fn row(one: &Value) -> Value {
    let text = |key: &str| one[key].as_str();
    let who = ["SYSLOG_IDENTIFIER", "_COMM", "_SYSTEMD_UNIT"];
    // What is no text comes as numbers; what is too long does not come.
    let message = match &one["MESSAGE"] {
        Value::String(said) => said.clone(),
        Value::Array(raw) => {
            let raw = raw.iter().filter_map(|b| u8::try_from(b.as_u64()?).ok());
            String::from_utf8_lossy(&raw.collect::<Vec<_>>()).into_owned()
        }
        _ => String::new(),
    };
    let at = text("__REALTIME_TIMESTAMP").and_then(|t| t.parse::<u64>().ok());
    json!({
        "cursor": one["__CURSOR"],
        // Milliseconds, as the page counts them.
        "at": at.map(|t| t / 1000),
        "level": text("PRIORITY").and_then(|p| p.parse::<u8>().ok()).unwrap_or(6),
        "who": who.iter().find_map(|k| text(k)),
        "unit": text("_SYSTEMD_UNIT"),
        "text": message.chars().take(4000).collect::<String>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    fn lines(from: usize, to: usize) -> String {
        let one = |n| {
            json!({"__CURSOR": format!("c{n}"), "MESSAGE": format!("m{n}"), "PRIORITY": "3",
                "__REALTIME_TIMESTAMP": "1797689068409393", "_COMM": "cron"})
        };
        let all: Vec<_> = (from..to).map(|n| one(n).to_string()).collect();
        all.join("\n")
    }

    #[test]
    fn the_newest_then_the_older_ones() {
        let (first, full, last) = (lines(0, 201), lines(199, 401), lines(399, 430));
        let board = Fake::default().on("journalctl", &[&first, &full, &last]);
        let page = read(&board, &json!({"boot": 0, "level": 4})).unwrap();
        assert_eq!(page["rows"].as_array().unwrap().len(), 200);
        assert_eq!(page["more"], true);
        assert_eq!(page["rows"][0]["at"], 1_797_689_068_409_u64);
        assert_eq!(page["rows"][0]["who"], "cron");
        let older = read(&board, &json!({"before": "c199"})).unwrap();
        assert_eq!(older["rows"][0]["cursor"], "c200");
        assert_eq!(
            (&older["rows"][199]["cursor"], &older["more"]),
            (&json!("c399"), &json!(true))
        );
        let oldest = read(&board, &json!({"before": "c399"})).unwrap();
        assert_eq!(
            (&oldest["rows"][0]["cursor"], &oldest["more"]),
            (&json!("c400"), &json!(false))
        );
        let calls = board.calls.lock().unwrap();
        assert!(calls[0].contains("--priority=4") && calls[0].contains("--boot=0"));
        assert!(calls[1].contains("--reverse") && calls[1].contains("--cursor=c199"));
    }

    #[test]
    fn what_came_since_is_newest_first_too() {
        let since = lines(5, 8);
        let board = Fake::default().on("journalctl", &[&since]);
        let new = read(&board, &json!({"after": "c4", "find": "a.b -x"})).unwrap();
        assert_eq!(new["rows"][0]["cursor"], "c7");
        assert_eq!(board.called("--reverse"), 0);
        assert_eq!(board.called(r"--grep=a\.b \-x"), 1);
    }

    #[test]
    fn nothing_found_is_not_a_failure() {
        let ask = |said| {
            read(
                &Fake::default().on("journalctl", &[said]),
                &json!({"find": "z"}),
            )
        };
        assert_eq!(ask("!").unwrap()["rows"], json!([]));
        let part = format!("{}\n\nuzun", lines(0, 40));
        let slow = Fake::default().on("sh -c", &[&part]);
        let slow = read(&slow, &json!({"find": "z"}));
        assert_eq!(slow.unwrap_err().code, "uzun-surdu");
        // Going on with a search must not go through everything again.
        let next = Fake::default().on("sh -c", &[&lines(5, 8)]);
        let found = read(&next, &json!({"find": "z", "after": "c4"})).unwrap();
        assert_eq!(found["rows"][0]["cursor"], "c7");
        assert_eq!(next.called("--lines"), 0);
        // Where to go on from, although nothing was found.
        let last = lines(7, 8);
        let none = Fake::default()
            .on("sh -c", &["!"])
            .on("--lines=1", &[&last]);
        assert_eq!(read(&none, &json!({"find": "z"})).unwrap()["tail"], "c7");
        assert_eq!(ask("!Failed to add match").unwrap_err().code, "program");
    }

    #[test]
    fn a_message_may_be_no_text() {
        assert_eq!(
            row(&json!({"MESSAGE": [104, 105, 255]}))["text"],
            "hi\u{fffd}"
        );
        assert_eq!(row(&json!({"MESSAGE": null}))["text"], "");
    }
}
