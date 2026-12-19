//! Who is logged in at the board: by itself after the start, or at once from
//! the dashboard. The login screen's own program, lightdm, does it; this
//! writes its settings (ADR 0028).

use std::{
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    time::Duration,
};

use serde_json::{Value, json};

use crate::board::{Answer, Board, Failure, session};

/// Where lightdm is told of it.
pub struct Places {
    /// The account for every start; read after Pardus' own, which says
    /// nothing of an automatic login.
    always: PathBuf,
    /// The account of one login, gone with the power: what is in `/etc` is
    /// only a link to it, and lightdm passes over one that leads nowhere.
    once: PathBuf,
    link: PathBuf,
}

impl Places {
    pub fn real() -> Self {
        Self::at(
            Path::new("/etc/lightdm/lightdm.conf.d"),
            Path::new("/run/tahtapilot-giris.conf"),
        )
    }

    fn at(folder: &Path, once: &Path) -> Self {
        Self {
            always: folder.join("90-tahtapilot.conf"),
            once: once.to_owned(),
            link: folder.join("91-tahtapilot-bir-kez.conf"),
        }
    }

    fn forget_once(&self) {
        let _ = fs::remove_file(&self.link);
        let _ = fs::remove_file(&self.once);
    }
}

pub fn answer(board: &impl Board, at: &Places, what: &str, with: &Value) -> Answer {
    let file = at.always.as_path();
    match what {
        "get" => Ok(json!({
            "auto": auto(&fs::read_to_string(file).unwrap_or_default()),
            "users": users(board)?,
        })),
        "set" => {
            let user = with["user"].as_str();
            if let Some(user) = user {
                known(board, user)?;
            }
            // Until then lightdm would show the other account as the answer.
            if at.once.exists() {
                return Err(Failure::new("mesgul", ""));
            }
            let old = fs::read(file).ok();
            let done = write(file, user.map(text).as_deref()).and_then(|()| proven(board, user));
            if done.is_err() {
                let _ = match old {
                    Some(old) => fs::write(file, old),
                    None => fs::remove_file(file),
                };
            }
            done.map(|()| Value::Null)
        }
        "now" => {
            let user = with["user"].as_str().unwrap_or_default();
            known(board, user)?;
            // Whoever makes the file has the turn.
            let mut once = fs::File::create_new(&at.once).map_err(|e| match e.kind() {
                std::io::ErrorKind::AlreadyExists => Failure::new("mesgul", ""),
                _ => Failure::io(&e, at.once.display()),
            })?;
            let begun = once
                .write_all(text(user).as_bytes())
                .and_then(|()| at.link.parent().map_or(Ok(()), fs::create_dir_all))
                .and_then(|()| match fs::remove_file(&at.link) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                    _ => std::os::unix::fs::symlink(&at.once, &at.link),
                })
                .map_err(|e| Failure::io(&e, at.link.display()))
                .and_then(|()| proven(board, Some(user)))
                .and_then(|()| again(board, at));
            if begun.is_err() {
                at.forget_once();
            }
            begun.map(|()| Value::Null)
        }
        "out" => {
            let session = session(board)?;
            board.run("loginctl", &["terminate-session", &session.id])?;
            board.sleep(Duration::from_secs(1));
            Ok(Value::Null)
        }
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

/// Starts lightdm again. systemd does it, not the dashboard, and forgets the
/// account however that ends.
fn again(board: &impl Board, at: &Places) -> Result<(), Failure> {
    let forget = format!(
        "--property=ExecStopPost=/bin/rm -f {} {}",
        at.link.display(),
        at.once.display()
    );
    let unit = ["-q", "--collect", "--unit=tahtapilot-giris", &forget];
    let script = ["sh", "-c", "systemctl restart lightdm; sleep 25"];
    board
        .run("systemd-run", &[&unit[..], &script].concat())
        .map(|_| ())
}

fn text(user: &str) -> String {
    format!(
        "# Set on the owner's computer, in TahtaPilot's management screen.\n\
         [Seat:*]\nautologin-user={user}\nautologin-user-timeout=0\n"
    )
}

fn auto(file: &str) -> Option<&str> {
    file.lines().find_map(|l| l.strip_prefix("autologin-user="))
}

fn write(file: &Path, text: Option<&str>) -> Result<(), Failure> {
    let failed = |e: &std::io::Error| Failure::io(e, file.display());
    let Some(text) = text else {
        return match fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(failed(&e)),
            _ => Ok(()),
        };
    };
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(|e| failed(&e))?;
    }
    fs::write(file, text).map_err(|e| failed(&e))
}

/// Asks lightdm itself what it will do at the next start.
fn proven(board: &impl Board, user: Option<&str>) -> Result<(), Failure> {
    let said = board.run("sh", &["-c", "lightdm --show-config 2>&1"])?;
    // `C  autologin-user=…`, with a letter for the file it comes from.
    let will = said
        .lines()
        .filter_map(|l| l.split_whitespace().nth(1))
        .find_map(auto);
    if will == user {
        Ok(())
    } else {
        Err(Failure::new("giris", said))
    }
}

fn known(board: &impl Board, user: &str) -> Result<(), Failure> {
    let all = users(board)?;
    if all.iter().any(|u| u["user"] == user) {
        Ok(())
    } else {
        Err(Failure::wrong("user"))
    }
}

/// The people of the board, without its services.
fn users(board: &impl Board) -> Result<Vec<Value>, Failure> {
    let admins = board.run("getent", &["group", "sudo"]).unwrap_or_default();
    let admins = admins.rsplit(':').next().unwrap_or_default();
    let all = board.run("getent", &["passwd"])?;
    let users = all.lines().filter_map(|l| {
        let mut parts = l.split(':');
        let user = parts.next()?;
        let uid: u32 = parts.nth(1)?.parse().ok()?;
        let name = parts.nth(1)?.split(',').next()?.trim();
        let shell = parts.nth(1)?;
        let person = (1000..60000).contains(&uid) && !shell.ends_with("nologin");
        (person && !shell.ends_with("/false")).then(|| {
            json!({
                "user": user,
                "name": if name.is_empty() { user } else { name },
                "admin": admins.split(',').any(|a| a == user),
            })
        })
    });
    Ok(users.collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    const PEOPLE: &str = "root:x:0:0:root:/root:/bin/bash\n\
        lightdm:x:108:113:Light Display Manager:/var/lib/lightdm:/bin/false\n\
        etapadmin:x:1000:1000:ETAP Yönetici,,,:/home/etapadmin:/bin/bash\n\
        ogrenci:x:1002:1002::/home/ogrenci:/bin/bash\n\
        hizmet:x:1003:1003::/:/usr/sbin/nologin";

    fn board(config: &'static str) -> Fake {
        Fake::logged_in()
            .on("getent group sudo", &["sudo:x:27:etapadmin"])
            .on("getent passwd", &[PEOPLE])
            .on("--show-config", &[config])
    }

    fn places(dir: &tempfile::TempDir) -> Places {
        Places::at(&dir.path().join("conf.d"), &dir.path().join("once.conf"))
    }

    #[test]
    fn an_account_is_chosen_for_the_start() {
        let dir = tempfile::tempdir().unwrap();
        let at = places(&dir);
        let file = at.always.clone();
        let on = board("[Seat:*]\nB  greeter-session=pardus\nC  autologin-user=etapadmin");
        answer(&on, &at, "set", &json!({"user": "etapadmin"})).unwrap();
        let said = answer(&on, &at, "get", &Value::Null).unwrap();
        assert_eq!(
            said,
            json!({"auto": "etapadmin", "users": [
                {"user": "etapadmin", "name": "ETAP Yönetici", "admin": true},
                {"user": "ogrenci", "name": "ogrenci", "admin": false},
            ]})
        );
        // Nobody who is not there, and no second line slipped in.
        for user in ["yok", "lightdm", "ogrenci\ngreeter-session=x", ""] {
            let said = answer(&on, &at, "set", &json!({ "user": user }));
            assert_eq!(said.unwrap_err().code, "istek");
        }
        // What lightdm does not take is not left there.
        let said = answer(&on, &at, "set", &json!({"user": "ogrenci"}));
        assert_eq!(said.unwrap_err().code, "giris");
        let still = fs::read_to_string(&file).unwrap();
        assert_eq!(auto(&still), Some("etapadmin"));
        let off = board("[Seat:*]\nB  greeter-session=pardus");
        answer(&off, &at, "set", &json!({"user": null})).unwrap();
        assert!(!file.exists());
        answer(&off, &at, "set", &json!({"user": null})).unwrap();
    }

    #[test]
    fn the_session_on_the_screen_is_ended() {
        let board = board("");
        let dir = tempfile::tempdir().unwrap();
        let at = places(&dir);
        answer(&board, &at, "out", &Value::Null).unwrap();
        assert_eq!(board.called("terminate-session 7"), 1);
        let said = answer(&board, &at, "now", &json!({"user": "yok"}));
        assert_eq!(said.unwrap_err().code, "istek");
        assert_eq!(board.called("systemd-run"), 0);
    }

    #[test]
    fn one_login_leaves_the_setting_alone() {
        let dir = tempfile::tempdir().unwrap();
        let at = places(&dir);
        let will = "[Seat:*]\nC  autologin-user=ogrenci";
        let ask = |board: &Fake, what, user| answer(board, &at, what, &json!({ "user": user }));
        fs::create_dir(dir.path().join("conf.d")).unwrap();
        fs::write(&at.always, text("etapadmin")).unwrap();
        let on = board(will);
        ask(&on, "now", "ogrenci").unwrap();
        let once = fs::read_to_string(&at.link).unwrap();
        assert_eq!(auto(&once), Some("ogrenci"));
        assert_eq!(fs::read_link(&at.link).unwrap(), at.once);
        assert_eq!(on.called("systemctl restart lightdm"), 1);
        // It is systemd that forgets it, whatever happens to the dashboard.
        let forget = format!(
            "ExecStopPost=/bin/rm -f {} {}",
            at.link.display(),
            at.once.display()
        );
        assert!(on.calls.lock().unwrap().iter().any(|c| c.contains(&forget)));
        // Meanwhile nobody else's turn, and the setting says what it said.
        assert_eq!(ask(&on, "now", "etapadmin").unwrap_err().code, "mesgul");
        assert_eq!(ask(&on, "set", "etapadmin").unwrap_err().code, "mesgul");
        assert_eq!(ask(&on, "get", "").unwrap()["auto"], "etapadmin");
        // The power went: the link leads nowhere, and is made anew.
        fs::remove_file(&at.once).unwrap();
        ask(&on, "now", "ogrenci").unwrap();
        at.forget_once();

        // Not taken by lightdm, or not begun: nothing is left of it.
        let other = board("[Seat:*]\nD  autologin-user=etapadmin");
        assert_eq!(ask(&other, "now", "ogrenci").unwrap_err().code, "giris");
        assert_eq!(other.called("systemd-run"), 0);
        let fails = board(will).on("systemd-run", &["!no"]);
        assert_eq!(ask(&fails, "now", "ogrenci").unwrap_err().code, "program");
        assert!(!at.once.exists() && fs::read_link(&at.link).is_err());
        assert_eq!(fs::read_to_string(&at.always).unwrap(), text("etapadmin"));
    }
}
