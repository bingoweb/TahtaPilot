//! What opens by itself when somebody logs in, for each account: the
//! system's own and the account's (the desktop's autostart rules).

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure},
    xfce,
};

const CINNAMON: &str = "X-Cinnamon";
const XFCE: &str = "XFCE";
const SWITCH: &str = "X-GNOME-Autostart-enabled";

/// Written by the account itself: root must not follow what it finds there.
const PUT: &str = "umask 022; mkdir -p \"$1\" && t=$(mktemp \"$1/.tahtapilot.XXXXXX\") && \
    cat > \"$t\" && chmod 644 \"$t\" && mv -fT \"$t\" \"$1/$2\"";

/// What is there, read by the account too: name and text in turn, each closed
/// by a zero. Nothing that never ends, nor more than one can hold.
const READ: &str = "cd \"$1\" 2>/dev/null || exit 0; for f in *.desktop; do \
    [ -f \"$f\" ] && printf '%s\\0' \"$f\" && head -c 1M -- \"$f\" | tr -d '\\0' && \
    printf '\\0'; done | head -c 8M";

pub struct Places<'a> {
    /// Of two with the same name the earlier folder's counts.
    pub system: Vec<&'a Path>,
    pub programs: &'a Path,
    /// Whose entries they are, as an entry calls the board's desktop.
    pub desktop: &'static str,
}

impl Places<'static> {
    pub fn real() -> Self {
        let cinnamon = Path::new("/usr/share/xsessions/cinnamon.desktop");
        let mut system = vec![Path::new("/etc/xdg/autostart")];
        let desktop = if xfce::installed() && !cinnamon.exists() {
            // Pardus gives its XFCE a folder of its own (D185).
            system.insert(0, Path::new("/etc/xdg/pardus/autostart"));
            XFCE
        } else {
            CINNAMON
        };
        Self {
            system,
            programs: Path::new("/usr/share/applications"),
            desktop,
        }
    }
}

impl Places<'_> {
    fn find(&self, id: &str) -> Option<PathBuf> {
        let mut all = self.system.iter().map(|folder| folder.join(id));
        all.find(|path| fs::exists(path).unwrap_or(true))
    }
}

pub fn answer(board: &impl Board, at: &Places, what: &str, with: &Value) -> Answer {
    let user = with["user"].as_str().unwrap_or_default();
    let own = folder(board, user)?;
    if what == "get" {
        return Ok(list(at, read_own(board, user, &own)?));
    }
    let id = with["id"].as_str().filter(|i| {
        let plain = |c: char| !c.is_control() && c != '/';
        i.ends_with(".desktop") && !i.starts_with(['.', '-']) && i.chars().all(plain)
    });
    let id = id.ok_or_else(|| Failure::wrong("id"))?;
    let mine = own.join(id);
    let read = |path: &Path| fs::read_to_string(path).map_err(|e| Failure::io(&e, id));
    let text = match what {
        "set" => {
            let on = with["on"].as_bool().ok_or_else(|| Failure::wrong("on"))?;
            let text = if let Some(text) = read_own(board, user, &own)?.remove(id) {
                text
            } else {
                read(&at.find(id).ok_or_else(|| Failure::new("yok", id))?)?
            };
            if !text.lines().any(|l| l.trim() == "[Desktop Entry]") {
                return Err(Failure::new("yok", id));
            }
            switched(&text, on, at.desktop)
        }
        "add" => switched(&read(&at.programs.join(id))?, true, at.desktop),
        "remove" => {
            if at.find(id).is_some() {
                return Err(Failure::new("gerekli", id));
            }
            let args = ["-u", user, "--", "rm", "-f", "--", &*mine.to_string_lossy()];
            return board.run("runuser", &args).map(|_| Value::Null);
        }
        _ => return Err(Failure::new("bilinmiyor", what)),
    };
    let own = own.to_string_lossy();
    let args = ["-u", user, "--", "sh", "-c", PUT, "sh", &*own, id];
    board.feed("runuser", &args, &text)
}

/// The account's own folder for it.
fn folder(board: &impl Board, user: &str) -> Result<PathBuf, Failure> {
    let all = board.run("getent", &["passwd"])?;
    let home = all.lines().find_map(|l| {
        let parts: Vec<&str> = l.split(':').collect();
        let uid: u32 = parts.get(2)?.parse().ok()?;
        let is = parts[0] == user && (1000..60000).contains(&uid);
        is.then(|| parts.get(5).copied()).flatten()
    });
    home.filter(|h| h.starts_with('/') && h.len() > 1)
        .map(|h| Path::new(h).join(".config/autostart"))
        .ok_or_else(|| Failure::wrong("user"))
}

/// With the account's own rights: what it put there may lead anywhere.
fn read_own(
    board: &impl Board,
    user: &str,
    own: &Path,
) -> Result<BTreeMap<String, String>, Failure> {
    let own = own.to_string_lossy();
    let args = [
        "-u", user, "--", "timeout", "10", "sh", "-c", READ, "sh", &*own,
    ];
    let said = board.run("runuser", &args)?;
    let mut parts = said.split('\0').map(str::to_owned);
    Ok(std::iter::from_fn(|| Some((parts.next()?, parts.next()?))).collect())
}

fn list(at: &Places, own: BTreeMap<String, String>) -> Value {
    let mut all = BTreeMap::<String, (String, bool)>::new();
    let folders = at.system.iter().rev();
    for entry in folders.flat_map(fs::read_dir).flatten().flatten() {
        let Ok(id) = entry.file_name().into_string() else {
            continue;
        };
        if id.ends_with(".desktop")
            && let Ok(text) = fs::read_to_string(entry.path())
        {
            all.insert(id, (text, true));
        }
    }
    for (id, text) in own {
        let system = all.contains_key(&id);
        all.insert(id, (text, system));
    }
    let rows = all.into_iter().filter_map(|(id, (text, system))| {
        let value = |key: &str| value(&text, key);
        let has = |key: &str| value(key).map(|v| v.split(';').any(|d| d == at.desktop));
        // For another desktop.
        if has("OnlyShowIn") == Some(false) || has("NotShowIn") == Some(true) {
            return None;
        }
        // XFCE does not look at the switch.
        let off = at.desktop != XFCE && value(SWITCH) == Some("false");
        Some(json!({
            "id": id,
            "name": value("Name[tr]").or_else(|| value("Name")),
            "about": value("Comment[tr]").or_else(|| value("Comment")),
            "command": value("Exec"),
            "on": value("Hidden") != Some("true") && !off,
            "system": system,
            // A part of the desktop rather than a program.
            "part": value("NoDisplay") == Some("true"),
        }))
    });
    rows.collect()
}

/// The lines of the entry itself, without its actions'.
fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .skip_while(|l| l.trim() != "[Desktop Entry]")
        .skip(1)
        .take_while(|l| !l.starts_with('['))
        .find_map(|l| Some(l.strip_prefix(key)?.trim_start().strip_prefix('=')?.trim()))
}

fn switched(text: &str, on: bool, desktop: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for line in text.lines() {
        if line.starts_with('[') {
            inside = line.trim() == "[Desktop Entry]";
            out += line;
            out.push('\n');
            if inside {
                out += SWITCH;
                out += if on { "=true\n" } else { "=false\n" };
                if !on && desktop == XFCE {
                    out += "Hidden=true\n";
                }
            }
            continue;
        }
        let key = line.split('=').next().unwrap_or_default().trim();
        if inside && (key == SWITCH || key == "Hidden") {
            continue;
        }
        out += line;
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    const ENTRY: &str = "[Desktop Entry]\nName=Help\nName[tr]=Yardım\nExec=help\nHidden=true\n\n[Desktop Action x]\nName=Other\nHidden=x\n";

    struct Home(tempfile::TempDir);

    impl Home {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            for part in ["system", "programs", "home/.config/autostart"] {
                fs::create_dir_all(dir.path().join(part)).unwrap();
            }
            Self(dir)
        }

        fn at(&self, part: &str) -> PathBuf {
            self.0.path().join(part)
        }

        fn put(&self, at: &str, text: &str) {
            fs::write(self.at(at), text).unwrap();
        }

        fn board(&self) -> Fake {
            let home = self.at("home").display().to_string();
            let users = format!("root:x:0:0::/root:/bin/sh\nali:x:1001:1001:Ali:{home}:/bin/bash");
            let own = self.at("home/.config/autostart");
            let said = std::process::Command::new("sh")
                .args(["-c", READ, "sh", &own.display().to_string()])
                .output()
                .unwrap();
            let own = String::from_utf8_lossy(&said.stdout).into_owned();
            Fake::default()
                .on("getent", &[&users])
                .on("timeout 10 sh -c", &[&own])
        }

        fn ask(&self, board: &Fake, what: &str, with: &Value) -> Answer {
            let (system, programs) = (self.at("system"), self.at("programs"));
            let at = Places {
                system: vec![&system],
                programs: &programs,
                desktop: CINNAMON,
            };
            answer(board, &at, what, with)
        }
    }

    #[test]
    fn the_accounts_own_word_comes_first() {
        let home = Home::new();
        home.put(
            "system/a.desktop",
            "[Desktop Entry]\nName=A\nExec=a\nNoDisplay=true\n",
        );
        home.put("system/b.desktop", "[Desktop Entry]\nName=B\nExec=b\n");
        home.put(
            "system/gnome.desktop",
            "[Desktop Entry]\nName=G\nOnlyShowIn=GNOME;Unity;\n",
        );
        home.put(
            "home/.config/autostart/b.desktop",
            &switched("[Desktop Entry]\nName=B\n", false, CINNAMON),
        );
        home.put("home/.config/autostart/own.desktop", ENTRY);
        let all = home
            .ask(&home.board(), "get", &json!({"user": "ali"}))
            .unwrap();
        let row = |i: usize| {
            (
                all[i]["id"].as_str().unwrap(),
                all[i]["on"] == true,
                all[i]["system"] == true,
                all[i]["part"] == true,
            )
        };
        assert_eq!(row(0), ("a.desktop", true, true, true));
        assert_eq!(row(1), ("b.desktop", false, true, false));
        assert_eq!(row(2), ("own.desktop", false, false, false));
        assert_eq!(all[2]["name"], "Yardım");
        assert_eq!(all.as_array().unwrap().len(), 3);
    }

    #[test]
    fn it_is_switched_in_the_accounts_own_folder_and_by_the_account() {
        let home = Home::new();
        home.put("system/a.desktop", "[Desktop Entry]\nName=A\n");
        home.put("home/.config/autostart/own.desktop", ENTRY);
        let board = home.board();
        let set = |id: &str, on: bool| {
            home.ask(&board, "set", &json!({"user": "ali", "id": id, "on": on}))
        };
        set("a.desktop", false).unwrap();
        assert_eq!(board.called("runuser -u ali -- sh -c"), 1);
        assert_eq!(
            board.called("a.desktop [Desktop Entry]\nX-GNOME-Autostart-enabled=false\nName=A"),
            1
        );
        set("own.desktop", true).unwrap();
        assert_eq!(board.called("X-GNOME-Autostart-enabled=true\nName=Help\nName[tr]=Yardım\nExec=help\n\n[Desktop Action x]\nName=Other\nHidden=x"), 1);
        let gone = home.ask(&board, "remove", &json!({"user": "ali", "id": "a.desktop"}));
        assert_eq!(gone.unwrap_err().code, "gerekli");
        assert!(
            home.ask(
                &board,
                "remove",
                &json!({"user": "ali", "id": "own.desktop"})
            )
            .is_ok()
        );
    }

    #[test]
    fn plain_pardus_has_its_own_folder_and_its_own_switch() {
        let home = Home::new();
        fs::create_dir(home.at("pardus")).unwrap();
        home.put("system/a.desktop", "[Desktop Entry]\nName=A\n");
        home.put(
            "system/c.desktop",
            "[Desktop Entry]\nName=C\nOnlyShowIn=X-Cinnamon;\n",
        );
        home.put(
            "pardus/a.desktop",
            "[Desktop Entry]\nName=Pardus A\nOnlyShowIn=XFCE;\n",
        );
        // Switched off for a desktop that looks at this; XFCE opens it.
        home.put(
            "home/.config/autostart/b.desktop",
            "[Desktop Entry]\nName=B\nX-GNOME-Autostart-enabled=false\n",
        );
        let board = home.board();
        let (system, pardus, programs) =
            (home.at("system"), home.at("pardus"), home.at("programs"));
        let ask = |what: &str, with: Value| {
            let at = Places {
                system: vec![&pardus, &system],
                programs: &programs,
                desktop: XFCE,
            };
            answer(&board, &at, what, &with)
        };
        let all = ask("get", json!({ "user": "ali" })).unwrap();
        let rows = all.as_array().unwrap().iter();
        let rows: Vec<_> = rows
            .map(|r| (r["name"].as_str().unwrap(), r["on"] == true))
            .collect();
        assert_eq!(rows, [("Pardus A", true), ("B", true)]);
        ask(
            "set",
            json!({ "user": "ali", "id": "a.desktop", "on": false }),
        )
        .unwrap();
        assert_eq!(board.called("enabled=false\nHidden=true\nName=Pardus A"), 1);
        let gone = ask("remove", json!({ "user": "ali", "id": "a.desktop" }));
        assert_eq!(gone.unwrap_err().code, "gerekli");
    }

    #[test]
    fn nothing_is_copied_out_through_a_link() {
        let home = Home::new();
        home.put("system/x.desktop", "[Desktop Entry]\nName=X\n");
        let link = home.at("home/.config/autostart/x.desktop");
        std::os::unix::fs::symlink("/dev/zero", link).unwrap();
        let board = home.board();
        // The endless one is passed over, and replaced by the system's.
        let with = json!({"user": "ali", "id": "x.desktop", "on": true});
        home.ask(&board, "set", &with).unwrap();
        assert_eq!(board.called("enabled=true\nName=X"), 1);
        assert_eq!(
            home.ask(&board, "get", &with).unwrap()[0]["system"],
            json!(true)
        );
        // Root itself opens nothing there.
        let blind = Fake::default()
            .on("getent", &[&board.run("getent", &[]).unwrap()])
            .on("timeout 10 sh -c", &["!Permission denied"]);
        for what in ["get", "set"] {
            assert_eq!(home.ask(&blind, what, &with).unwrap_err().code, "program");
        }
        for (user, id) in [
            ("root", "a.desktop"),
            ("yok", "a.desktop"),
            ("ali", "../a.desktop"),
            ("ali", "-a.desktop"),
            ("ali", "a.txt"),
        ] {
            assert_eq!(
                home.ask(&board, "set", &json!({"user": user, "id": id, "on": true}))
                    .unwrap_err()
                    .code,
                "istek"
            );
        }
    }
}
