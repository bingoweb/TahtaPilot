//! Who is logged in at the board: by itself after the start, or at once from
//! the dashboard. The login screen's own program, lightdm, does it; this
//! writes its settings (ADR 0028).

use std::{
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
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
    /// Where the accounts' own folders are.
    pub home: PathBuf,
}

impl Places {
    pub fn real() -> Self {
        Self::at(
            Path::new("/etc/lightdm/lightdm.conf.d"),
            Path::new("/run/tahtapilot-giris.conf"),
        )
    }

    pub fn at(folder: &Path, once: &Path) -> Self {
        Self {
            always: folder.join("90-tahtapilot.conf"),
            once: once.to_owned(),
            link: folder.join("91-tahtapilot-bir-kez.conf"),
            home: PathBuf::from("/home"),
        }
    }

    /// One change of the accounts at a time, over all dashboards: each looks
    /// first at what the others left.
    pub fn hold(&self) -> Result<fs::File, Failure> {
        let path = self.once.with_extension("lock");
        let lock = fs::File::create(&path).and_then(|f| f.lock().map(|()| f));
        lock.map_err(|e| Failure::io(&e, path.display()))
    }

    /// Who is logged in by itself after the start.
    pub fn auto(&self) -> Option<String> {
        auto(&fs::read_to_string(&self.always).ok()?).map(str::to_owned)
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
            "auto": at.auto(),
            "users": users(board)?,
        })),
        "set" => {
            let _held = at.hold()?;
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
            let _held = at.hold()?;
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

/// Whole or not at all, also on a full disk; `None` takes it away.
pub fn write(file: &Path, text: Option<&str>) -> Result<(), Failure> {
    // Not a name that lightdm or X reads.
    let mut new = file.as_os_str().to_owned();
    new.push(".yeni");
    write_by(Path::new(&new), file, text)
}

/// The same, for a folder in which every name is read: `new` is elsewhere on
/// the same disk.
pub fn write_by(new: &Path, file: &Path, text: Option<&str>) -> Result<(), Failure> {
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
    fs::File::create(new)
        .and_then(|mut f| f.write_all(text.as_bytes()).and_then(|()| f.sync_all()))
        .and_then(|()| fs::rename(new, file))
        .map_err(|e| {
            let _ = fs::remove_file(new);
            failed(&e)
        })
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
    let one = all.iter().find(|u| u["user"] == user);
    let one = one.ok_or_else(|| Failure::wrong("user"))?;
    // It would end at the login screen.
    if one["locked"] == true {
        return Err(Failure::new("hesap-kapali", user));
    }
    Ok(())
}

/// The people of the board, without its services.
pub fn users(board: &impl Board) -> Result<Vec<Value>, Failure> {
    let admins = board.run("getent", &["group", "sudo"]).unwrap_or_default();
    let admins = admins.rsplit(':').next().unwrap_or_default();
    let all = board.run("getent", &["passwd"])?;
    let secrets = board.run("getent", &["shadow"])?;
    let users = all.lines().filter_map(|l| {
        let mut parts = l.split(':');
        let user = parts.next()?;
        let uid: u32 = parts.nth(1)?.parse().ok()?;
        let name = parts.nth(1)?.split(',').next()?.trim();
        let shell = parts.nth(1)?;
        let person = (1000..60000).contains(&uid) && !shell.ends_with("nologin");
        (person && !shell.ends_with("/false")).then(|| {
            let mut lines = secrets.lines();
            let own = lines.find_map(|l| l.strip_prefix(user)?.strip_prefix(':'));
            let (locked, bare, since) = state(own);
            json!({
                "user": user,
                "name": if name.is_empty() { user } else { name },
                "admin": admins.split(',').any(|a| a == user),
                // Nobody gets in with it; it has no password; the day its
                // password is from, counted from 1970.
                "locked": locked, "bare": bare, "since": since,
            })
        })
    });
    Ok(users.collect())
}

/// Closed, without a password, and since when, of `hash:20233:0:99999:7::1:`.
/// The hash itself goes no further.
fn state(secret: Option<&str>) -> (bool, bool, Option<u64>) {
    let Some(secret) = secret else {
        return (true, true, None);
    };
    let parts: Vec<&str> = secret.split(':').collect();
    let day = |at: usize| parts.get(at).and_then(|d| d.parse::<u64>().ok());
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let today = now.map_or(0, |d| d.as_secs() / 86400);
    let hash = parts.first().copied().unwrap_or_default();
    let over = day(6).is_some_and(|d| d <= today);
    let bare = hash.trim_start_matches(['!', '*']).is_empty();
    (hash.starts_with(['!', '*']) || over, bare, day(1))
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
            .on(
                "getent shadow",
                &["etapadmin:$y$a:20233:0:99999:7:::\nogrenci:$y$b:20234:0:99999:7:::"],
            )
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
                {"user": "etapadmin", "name": "ETAP Yönetici", "admin": true,
                 "locked": false, "bare": false, "since": 20233},
                {"user": "ogrenci", "name": "ogrenci", "admin": false,
                 "locked": false, "bare": false, "since": 20234},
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
    fn a_closed_account_does_not_open_by_itself() {
        let dir = tempfile::tempdir().unwrap();
        for (secret, closed, bare) in [
            ("$y$a:20233:0:99999:7:::", false, false),
            ("!$y$a:20233:0:99999:7::1:", true, false),
            // A new password takes the mark away, not the end.
            ("$y$a:20233:0:99999:7::1:", true, false),
            ("$y$a:20233:0:99999:7::99999:", false, false),
            ("!:20233:0:99999:7:::", true, true),
            (":20233:0:99999:7:::", false, true),
        ] {
            let (was, none, _) = state(Some(secret));
            assert_eq!((was, none), (closed, bare), "{secret}");
        }
        let board = Fake::default()
            .on("getent passwd", &[PEOPLE])
            .on("getent shadow", &["ogrenci:$y$b:20234:0:99999:7::1:"]);
        for what in ["set", "now"] {
            let said = answer(&board, &places(&dir), what, &json!({"user": "ogrenci"}));
            assert_eq!(said.unwrap_err().code, "hesap-kapali");
        }
    }

    #[test]
    fn a_choice_waits_for_the_accounts_to_be_changed() {
        let dir = tempfile::tempdir().unwrap();
        let at = places(&dir);
        for what in ["set", "now"] {
            let held = at.hold().unwrap();
            let (tell, told) = std::sync::mpsc::channel();
            std::thread::scope(|all| {
                all.spawn(|| {
                    let said = answer(&board(""), &at, what, &json!({"user": "yok"}));
                    tell.send(said.unwrap_err().code).unwrap();
                });
                assert!(told.recv_timeout(Duration::from_millis(200)).is_err());
                drop(held);
                assert_eq!(told.recv().unwrap(), "istek");
            });
        }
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
