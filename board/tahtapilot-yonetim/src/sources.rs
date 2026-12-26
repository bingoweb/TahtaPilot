//! Where packages come from: apt's own lists, each switched on or off.

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure},
    login,
};

pub const APT: &str = "/etc/apt";

pub fn answer(board: &impl Board, apt: &Path, what: &str, with: &Value) -> Answer {
    match what {
        "list" => {
            let all = files(apt).into_iter().flat_map(|file| {
                let text = fs::read_to_string(&file).unwrap_or_default();
                let rows = parts(&file, &text)
                    .into_iter()
                    .filter_map(move |p| shown(&file, p));
                rows.collect::<Vec<_>>()
            });
            Ok(all.collect())
        }
        "set" => set(board, apt, with),
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

fn files(apt: &Path) -> Vec<PathBuf> {
    let inside = fs::read_dir(apt.join("sources.list.d"))
        .into_iter()
        .flatten();
    let ours = |p: &PathBuf| p.extension().is_some_and(|e| e == "list" || e == "sources");
    let mut all: Vec<_> = inside.flatten().map(|e| e.path()).filter(ours).collect();
    all.sort();
    all.insert(0, apt.join("sources.list"));
    all
}

fn new_kind(file: &Path) -> bool {
    file.extension().is_some_and(|e| e == "sources")
}

/// Each line, or in the newer kind of file each paragraph, as it is written.
fn parts<'a>(file: &Path, text: &'a str) -> Vec<&'a str> {
    if new_kind(file) {
        text.split("\n\n").collect()
    } else {
        text.lines().collect()
    }
}

/// Nothing for what is no source of programs, such as a remark.
fn shown(file: &Path, part: &str) -> Option<Value> {
    let (on, at, suite, areas) = if new_kind(file) {
        let field = |name: &str| {
            part.lines().find_map(|l| {
                let (key, value) = l.split_once(':')?;
                key.eq_ignore_ascii_case(name).then(|| value.trim())
            })
        };
        if !field("Types")?.split_whitespace().any(|t| t == "deb") {
            return None;
        }
        let off = field("Enabled").is_some_and(|e| {
            let off = ["no", "false", "off", "without", "disable", "0"];
            off.iter().any(|o| e.eq_ignore_ascii_case(o))
        });
        let areas = field("Components").unwrap_or_default().to_owned();
        (!off, field("URIs")?, field("Suites")?, areas)
    } else {
        let line = part.trim();
        let bare = line.trim_start_matches(['#', ' ', '\t']);
        let rest = bare.strip_prefix("deb")?;
        if !rest.starts_with([' ', '\t']) {
            return None;
        }
        let rest = rest.trim_start();
        // `[arch=amd64 signed-by=…]`
        let rest = match rest.strip_prefix('[') {
            Some(inside) => inside.split_once(']')?.1,
            None => rest,
        };
        let mut words = rest.split_whitespace();
        let (at, suite) = (words.next()?, words.next()?);
        (
            !line.starts_with('#'),
            at,
            suite,
            words.collect::<Vec<_>>().join(" "),
        )
    };
    // A remark may begin with the same word.
    (at.contains(":/")).then(|| {
        json!({ "file": file, "text": part, "on": on, "at": at, "suite": suite, "areas": areas })
    })
}

/// One that does not answer, or is not signed, stops every update, also
/// `TahtaPilot`'s own. It is tried alone before it is let in.
fn tried(board: &impl Board, apt: &Path, file: &Path, part: &str) -> Result<(), Failure> {
    let end = if new_kind(file) { "sources" } else { "list" };
    let alone = apt.join(format!("tahtapilot-deneme.{end}"));
    login::write(&alone, Some(&format!("{part}\n")))?;
    let list = format!("Dir::Etc::sourcelist={}", alone.display());
    let options = [
        &list,
        "Dir::Etc::sourceparts=/dev/null",
        "APT::Get::List-Cleanup=0",
        "APT::Update::Error-Mode=any",
        // A host that is gone is given up soon, a slow line is not.
        "Acquire::http::Timeout=15",
        "Acquire::https::Timeout=15",
        "Acquire::Retries=1",
    ];
    let mut args = vec!["-q"];
    args.extend(options.iter().flat_map(|o| ["-o", o]));
    args.push("update");
    let said = board.run_for(Duration::from_mins(10), "apt-get", &args);
    login::write(&alone, None)?;
    said.map(|_| ()).map_err(|e| {
        let has = |word: &str| e.detail.contains(word);
        let code = match () {
            () if has("Could not get lock") => "kurulum",
            () if has("E: ") => "kaynak-calismiyor",
            // Ended by its time, it says nothing of an error.
            () => "kaynak-yavas",
        };
        Failure::new(code, e.detail)
    })
}

fn set(board: &impl Board, apt: &Path, with: &Value) -> Answer {
    let on = with["on"].as_bool().ok_or_else(|| Failure::wrong("on"))?;
    let part = with["text"]
        .as_str()
        .ok_or_else(|| Failure::wrong("text"))?;
    let file = files(apt)
        .into_iter()
        .find(|f| with["file"].as_str() == f.to_str());
    let file = file.ok_or_else(|| Failure::wrong("file"))?;
    let before = fs::read_to_string(&file).map_err(|e| Failure::io(&e, file.display()))?;
    let all = parts(&file, &before);
    // As it was shown; the file may have been written anew since.
    let Some(place) = all.iter().position(|p| *p == part) else {
        return Err(Failure::new("kaynak-degisti", file.display().to_string()));
    };
    let now = shown(&file, part).ok_or_else(|| Failure::wrong("text"))?;
    if now["on"] == on {
        return Ok(Value::Null);
    }
    let mut new: Vec<String> = all.iter().map(|p| (*p).to_owned()).collect();
    new[place] = if new_kind(&file) {
        let is = |l: &&str| {
            let key = l.split_once(':').map(|(key, _)| key);
            !key.is_some_and(|k| k.eq_ignore_ascii_case("Enabled"))
        };
        let mut lines: Vec<&str> = part.trim_end_matches('\n').lines().filter(is).collect();
        if !on {
            lines.push("Enabled: no");
        }
        lines.join("\n")
    } else if on {
        part.trim_start()
            .trim_start_matches(['#', ' ', '\t'])
            .to_owned()
    } else {
        format!("# {part}")
    };
    if on {
        tried(board, apt, &file, &new[place])?;
    }
    let between = if new_kind(&file) { "\n\n" } else { "\n" };
    let text = format!("{}\n", new.join(between).trim_end_matches('\n'));
    login::write(&file, Some(&text))?;
    // Together they may contradict each other, and then apt reads none. One is
    // switched off in any case: that is how a broken list gets well again.
    if on && let Err(e) = board.run_for(Duration::from_mins(1), "apt-cache", &["policy"]) {
        login::write(&file, Some(&before))?;
        return Err(e.or_late("kaynak-calismiyor"));
    }
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    const OLD: &str = "deb http://depo.etap.org.tr/etap yirmiuc main contrib\n\
        #deb-src http://depo.etap.org.tr/etap yirmiuc main\n\
        # deb packages are listed here\n\n\
        #deb [arch=amd64 signed-by=/k.gpg] https://x.org/apt stable main\n";
    const NEW: &str = "Types: deb deb-src\nURIs: https://y.org/apt\nSuites: stable\nComponents: main\nSigned-By:\n -----BEGIN\n .\n\n\
        Types: deb-src\nURIs: https://y.org/apt\nSuites: stable\n";

    fn apt() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("sources.list.d")).unwrap();
        fs::write(dir.path().join("sources.list"), OLD).unwrap();
        fs::write(dir.path().join("sources.list.d/y.sources"), NEW).unwrap();
        fs::write(dir.path().join("sources.list.d/z.list.save"), OLD).unwrap();
        dir
    }

    #[test]
    fn the_sources_as_they_are_written() {
        let apt = apt();
        let all = answer(&Fake::default(), apt.path(), "list", &Value::Null).unwrap();
        let said: Vec<_> = all
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                let part = |name: &str| s[name].as_str().unwrap().to_owned();
                (s["on"] == true, part("at"), part("suite"), part("areas"))
            })
            .collect();
        let is = |on, at: &str, suite: &str, areas: &str| {
            (on, at.to_owned(), suite.to_owned(), areas.to_owned())
        };
        assert_eq!(
            said,
            [
                is(
                    true,
                    "http://depo.etap.org.tr/etap",
                    "yirmiuc",
                    "main contrib"
                ),
                is(false, "https://x.org/apt", "stable", "main"),
                is(true, "https://y.org/apt", "stable", "main"),
            ]
        );
    }

    #[test]
    fn one_is_switched_and_the_rest_stays() {
        let apt = apt();
        let path = apt.path();
        let board = Fake::default();
        let read = |name: &str| fs::read_to_string(path.join(name)).unwrap();
        let turn = |i: usize, on: bool| {
            let mut one = answer(&board, path, "list", &Value::Null).unwrap()[i].clone();
            one["on"] = json!(on);
            answer(&board, path, "set", &one).unwrap();
            answer(
                &board,
                path,
                "set",
                &json!({"file": one["file"], "text": "deb http://z x", "on": on}),
            )
            .unwrap_err()
        };
        assert_eq!(turn(0, false).code, "kaynak-degisti");
        assert_eq!(read("sources.list"), format!("# {OLD}"));
        turn(0, true);
        assert_eq!(read("sources.list"), OLD);
        turn(1, true);
        assert_eq!(read("sources.list"), OLD.replace("#deb [", "deb ["));
        turn(2, false);
        let off = NEW.replacen(" .\n\n", " .\nEnabled: no\n\n", 1);
        assert_eq!(read("sources.list.d/y.sources"), off);
        turn(2, true);
        assert_eq!(read("sources.list.d/y.sources"), NEW);
        // One that does not work, or makes the others unreadable, is not let in.
        let mut one = answer(&board, path, "list", &Value::Null).unwrap()[1].clone();
        one["on"] = json!(false);
        answer(&board, path, "set", &one).unwrap();
        one = answer(&board, path, "list", &Value::Null).unwrap()[1].clone();
        let now = read("sources.list");
        one["on"] = json!(true);
        for (rule, said, code) in [
            ("apt-get", "!E: no Release file", "kaynak-calismiyor"),
            ("apt-get", "!E: Could not get lock", "kurulum"),
            ("apt-get", "!Get:1 http://x", "kaynak-yavas"),
            (
                "apt-cache",
                "!E: Conflicting values set",
                "kaynak-calismiyor",
            ),
            // Nothing is known of the source then, bad or good.
            ("apt-cache", Fake::HANGS, "gecikti"),
        ] {
            let bad = Fake::default().on(rule, &[said]);
            assert_eq!(answer(&bad, path, "set", &one).unwrap_err().code, code);
            assert_eq!(read("sources.list"), now);
            assert!(!path.join("tahtapilot-deneme.list").exists());
        }
        let broken = Fake::default().on("apt-cache", &["!E: Malformed entry 7"]);
        let mut first = answer(&board, path, "list", &Value::Null).unwrap()[0].clone();
        first["on"] = json!(false);
        answer(&broken, path, "set", &first).unwrap();
        assert!(read("sources.list").starts_with("# deb http://depo"));
        for file in ["/etc/passwd", "sources.list", ""] {
            let no = answer(
                &board,
                path,
                "set",
                &json!({"file": file, "text": "x", "on": true}),
            );
            assert_eq!(no.unwrap_err().code, "istek");
        }
    }
}
