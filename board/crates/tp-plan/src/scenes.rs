//! A scene as it is kept: its name and its steps, without what it does not
//! know.

use serde_json::{Value, json};

pub const SCENES: usize = 24;
pub const STEPS: usize = 20;
pub const NAME: usize = 40;
/// The longest message a board shows.
pub const MESSAGE: usize = 300;
/// Seconds a scene may wait at one step.
pub const WAIT: std::ops::RangeInclusive<u64> = 1..=60;

/// What a board can do in a step, and how it knows its programs and files.
pub struct Rules {
    /// The kinds of step the board does; another is refused.
    pub steps: &'static [&'static str],
    pub program: fn(&str) -> bool,
    pub file: fn(&str) -> bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wrong {
    /// The part of the request that is wrong.
    Part(&'static str),
    /// Two scenes of one name.
    SameName(String),
}

/// A message's text, trimmed.
#[must_use]
pub fn message(text: &str) -> Option<&str> {
    let text = text.trim();
    let wrong = |c: char| c.is_control() && c != '\n';
    (!text.is_empty() && text.chars().count() <= MESSAGE && !text.contains(wrong)).then_some(text)
}

/// A web page's address: `http` or `https`, with a host.
#[must_use]
pub fn address(text: &str) -> Option<&str> {
    let lower = text.to_ascii_lowercase();
    let rest = ["https://", "http://"]
        .iter()
        .find_map(|start| lower.strip_prefix(start));
    let host = rest.and_then(|r| r.split(['/', '?', '#']).next());
    let wrong = |c: char| c.is_whitespace() || c.is_control();
    let right = !(host.is_none_or(str::is_empty) || text.len() > 2000 || text.contains(wrong));
    right.then_some(text)
}

/// The scenes of `with`, as they are kept.
///
/// # Errors
/// What is wrong with them.
pub fn read(with: &Value, rules: &Rules) -> Result<Vec<Value>, Wrong> {
    let wrong = Wrong::Part("scenes");
    let all = with["scenes"].as_array().filter(|a| a.len() <= SCENES);
    let mut names: Vec<String> = Vec::new();
    let one = |scene: &Value| {
        let name = scene["name"].as_str().map_or("", str::trim);
        if name.is_empty() || name.chars().count() > NAME || name.contains(char::is_control) {
            return Err(Wrong::Part("name"));
        }
        if names.iter().any(|n| n == name) {
            return Err(Wrong::SameName(name.to_owned()));
        }
        names.push(name.to_owned());
        let steps = scene["steps"].as_array().filter(|s| s.len() <= STEPS);
        let steps = steps.ok_or_else(|| wrong.clone())?;
        let steps = steps.iter().map(|s| step(s, rules));
        let steps = steps.collect::<Result<Vec<Value>, Wrong>>()?;
        Ok(json!({ "name": name, "steps": steps }))
    };
    all.ok_or_else(|| wrong.clone())?.iter().map(one).collect()
}

/// A step as it is kept, without what it does not know.
///
/// # Errors
/// What is wrong with it.
pub fn step(of: &Value, rules: &Rules) -> Result<Value, Wrong> {
    let what = of["do"].as_str().unwrap_or_default();
    if !rules.steps.contains(&what) {
        return Err(Wrong::Part("do"));
    }
    let text = |key: &str| of[key].as_str().unwrap_or_default();
    let number = |key: &'static str, range: std::ops::RangeInclusive<u64>| {
        let number = of[key].as_u64().filter(|n| range.contains(n));
        number.ok_or(Wrong::Part(key))
    };
    Ok(match what {
        "unlock" | "close" | "mute" | "lock" => json!({ "do": what }),
        "volume" => json!({ "do": what, "level": number("level", 0..=100)? }),
        "brightness" => json!({ "do": what, "level": number("level", 5..=100)? }),
        "wait" => json!({ "do": what, "seconds": number("seconds", WAIT)? }),
        "night" => {
            let on = of["on"].as_bool().ok_or(Wrong::Part("on"))?;
            json!({ "do": what, "on": on })
        }
        "program" => {
            let id = text("id");
            if !(rules.program)(id) || id.len() > 250 {
                return Err(Wrong::Part("id"));
            }
            json!({ "do": what, "id": id })
        }
        "page" => {
            let address = address(text("address")).ok_or(Wrong::Part("address"))?;
            json!({ "do": what, "address": address })
        }
        "file" => {
            let path = text("path");
            if !(rules.file)(path) || path.len() > 4000 || path.contains('\0') {
                return Err(Wrong::Part("path"));
            }
            json!({ "do": what, "path": path })
        }
        "message" => {
            let text = message(text("text")).ok_or(Wrong::Part("text"))?;
            json!({ "do": what, "text": text, "stays": of["stays"] == true })
        }
        _ => return Err(Wrong::Part("do")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: Rules = Rules {
        steps: &[
            "close",
            "volume",
            "brightness",
            "night",
            "program",
            "page",
            "file",
            "message",
            "wait",
        ],
        program: |id| id.contains(".desktop"),
        file: |path| path.starts_with('/'),
    };

    fn one(steps: &Value) -> Value {
        json!({ "scenes": [{ "name": " Derse başla ", "steps": steps }] })
    }

    #[test]
    fn only_what_is_known_is_kept() {
        let steps = json!([
            { "do": "volume", "level": 40, "x": 1 },
            { "do": "message", "text": " Merhaba " },
        ]);
        let kept = json!([{ "name": "Derse başla", "steps": [
            { "do": "volume", "level": 40 },
            { "do": "message", "text": "Merhaba", "stays": false },
        ]}]);
        assert_eq!(json!(read(&one(&steps), &RULES).unwrap()), kept);
    }

    #[test]
    fn a_step_the_board_does_not_know_or_do_is_refused() {
        for bad in [
            json!({ "do": "sh", "text": "rm" }),
            // Known, but not one of this board's.
            json!({ "do": "lock" }),
            json!({ "do": "volume", "level": 101 }),
            json!({ "do": "brightness", "level": 4 }),
            json!({ "do": "night" }),
            json!({ "do": "program", "id": "chrome" }),
            json!({ "do": "page", "address": "file:///etc" }),
            json!({ "do": "file", "path": "etc" }),
            json!({ "do": "message", "text": " " }),
            json!({ "do": "wait", "seconds": 61 }),
            json!("close"),
        ] {
            assert!(read(&one(&json!([bad])), &RULES).is_err(), "{bad}");
        }
        let close = json!({ "do": "close" });
        assert!(read(&one(&json!(vec![close.clone(); STEPS])), &RULES).is_ok());
        assert!(read(&one(&json!(vec![close; STEPS + 1])), &RULES).is_err());
        let twice =
            json!({ "scenes": [{ "name": "a", "steps": [] }, { "name": "a ", "steps": [] }] });
        assert_eq!(read(&twice, &RULES), Err(Wrong::SameName("a".to_owned())));
    }
}
