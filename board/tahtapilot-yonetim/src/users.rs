//! The board's accounts: who there is, their passwords and rights. There is
//! always one left that may manage the board (ADR 0031).

use std::{fs, os::unix::fs::MetadataExt as _, path::Path};

use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure, HOURS},
    login,
};

/// What a teacher's account of Pardus ETAP has, as far as the board knows it.
const GROUPS: [&str; 9] = [
    "cdrom",
    "floppy",
    "audio",
    "dip",
    "video",
    "plugdev",
    "netdev",
    "bluetooth",
    "scanner",
];

pub fn answer(board: &impl Board, at: &login::Places, what: &str, with: &Value) -> Answer {
    if what == "get" {
        return Ok(everyone(board)?.into_iter().map(|p| p.0).collect());
    }
    let _held = at.hold()?;
    let all = everyone(board)?;
    if what == "new" {
        return create(board, &at.home, with);
    }
    let user = with["user"].as_str().unwrap_or_default();
    let one = all.iter().find(|p| p.is(user));
    let one = one.ok_or_else(|| Failure::wrong("user"))?;
    // Somebody must be left who may manage the board.
    let last = || {
        let others = all.iter().filter(|p| !p.is(user));
        let left = others
            .filter(|p| p.has("admin") && !p.has("locked") && !p.has("bare"))
            .count();
        if one.has("admin") && left == 0 {
            return Err(Failure::new("son-yonetici", user));
        }
        Ok(())
    };
    // The board would stop at the login screen instead.
    let opens = || match at.auto() {
        Some(auto) if auto == user => Err(Failure::new("acilis-hesabi", user)),
        _ => Ok(()),
    };
    let on = || with["on"].as_bool().ok_or_else(|| Failure::wrong("on"));
    let done = match what {
        "password" => {
            set_password(board, user, password(with)?)?;
            // It opens nothing that was closed.
            if !one.has("locked") {
                return Ok(Value::Null);
            }
            board.run("usermod", &["--lock", "--expiredate", "1", user])
        }
        "name" => board.run("usermod", &["--comment", name(with)?, user]),
        "admin" => {
            if on()? {
                board.run("usermod", &["--append", "--groups", "sudo", user])
            } else {
                last()?;
                board.run("gpasswd", &["--delete", user, "sudo"])
            }
        }
        "lock" => {
            if on()? {
                last()?;
                opens()?;
                // The password alone would still let a login without one in.
                board.run("usermod", &["--lock", "--expiredate", "1", user])
            } else if one.has("bare") {
                // `usermod` leaves it closed, and says it went well.
                Err(Failure::new("hesap-parolasiz", user))
            } else {
                board.run("usermod", &["--unlock", "--expiredate", "", user])
            }
        }
        "delete" => {
            last()?;
            opens()?;
            if one.has("here") {
                return Err(Failure::new("oturumu-acik", user));
            }
            let args: &[&str] = if with["files"] == true {
                &["--remove", user]
            } else {
                &[user]
            };
            board.run_for(HOURS, "userdel", args).map_err(|e| {
                if e.detail.contains("currently used") {
                    Failure::new("oturumu-acik", user)
                } else {
                    e
                }
            })
        }
        _ => Err(Failure::new("bilinmiyor", what)),
    };
    done.map(|_| Value::Null)
}

struct Person(Value);

impl Person {
    fn is(&self, user: &str) -> bool {
        self.0["user"] == user
    }

    fn has(&self, what: &str) -> bool {
        self.0[what] == true
    }
}

fn everyone(board: &impl Board) -> Result<Vec<Person>, Failure> {
    let here = board.run("loginctl", &["list-users", "--no-legend"])?;
    let here: Vec<&str> = here
        .lines()
        .filter_map(|l| l.split_whitespace().nth(1))
        .collect();
    let people = login::users(board)?.into_iter().map(|mut p| {
        let user = p["user"].as_str().unwrap_or_default().to_owned();
        p["here"] = json!(here.contains(&&*user));
        Person(p)
    });
    Ok(people.collect())
}

fn create(board: &impl Board, home: &Path, with: &Value) -> Answer {
    let user = with["user"].as_str().unwrap_or_default();
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    let begins = user.starts_with(|c: char| c.is_ascii_lowercase());
    if !begins || user.len() > 30 || !user.bytes().all(plain) {
        return Err(Failure::new("hesap-adi", ""));
    }
    let (name, password) = (name(with)?, password(with)?);
    let known = board.run("getent", &["group"])?;
    let known: Vec<&str> = known.lines().filter_map(|l| l.split(':').next()).collect();
    let accounts = board.run("getent", &["passwd"])?;
    let mut names = accounts.lines().filter_map(|l| l.split(':').next());
    // Also one of the services, and a group of its own name comes with it.
    if names.any(|n| n == user) || known.contains(&user) {
        return Err(Failure::new("hesap-var", user));
    }
    // What a deleted account left is nobody's to take over, neither by the
    // folder's name nor by the number its files belong to.
    if fs::symlink_metadata(home.join(user)).is_ok() {
        return Err(Failure::new("eski-klasor", user));
    }
    let failed = |e: std::io::Error| Failure::io(&e, home.display());
    let mut numbers: Vec<u32> = accounts
        .lines()
        .filter_map(|l| l.split(':').nth(2)?.parse().ok())
        .collect();
    for entry in fs::read_dir(home).map_err(failed)? {
        numbers.push(entry.and_then(|e| e.metadata()).map_err(failed)?.uid());
    }
    let taken = numbers.into_iter().filter(|n| (1000..60000).contains(n));
    let number = (taken.max().unwrap_or(999) + 1).to_string();
    let mut groups: Vec<&str> = GROUPS.into_iter().filter(|g| known.contains(g)).collect();
    if with["admin"] == true {
        groups.push("sudo");
    }
    let groups = groups.join(",");
    let args = [
        "--uid",
        &number,
        "--create-home",
        "--shell",
        "/bin/bash",
        "--comment",
        name,
        "--groups",
        &groups,
        user,
    ];
    let made = board.run("useradd", &args);
    made.and_then(|_| set_password(board, user, password))
        .inspect_err(|_| {
            // Its folder was not there before, so nothing else goes with it.
            let _ = board.run("userdel", &["--remove", user]);
        })
}

/// On its input: arguments can be read by everybody on the board.
fn set_password(board: &impl Board, user: &str, password: &str) -> Answer {
    // The method named: without it the board's PAM is asked, and the one of
    // Pardus ETAP refuses every new password ("token manipulation error").
    let args = ["--crypt-method", "YESCRYPT"];
    board.feed("chpasswd", &args, &format!("{user}:{password}\n"))
}

fn password(with: &Value) -> Result<&str, Failure> {
    let fits =
        |p: &&str| (6..=128).contains(&p.chars().count()) && !p.chars().any(char::is_control);
    let password = with["password"].as_str().filter(fits);
    password.ok_or_else(|| Failure::new("hesap-parola", ""))
}

/// As it is shown; `:` and `,` divide the file it is in.
fn name(with: &Value) -> Result<&str, Failure> {
    let name = with["name"].as_str().unwrap_or_default().trim();
    let odd = |c: char| c.is_control() || ":,=".contains(c);
    if name.is_empty() || name.chars().count() > 60 || name.starts_with('-') || name.contains(odd) {
        return Err(Failure::new("hesap-gorunen", ""));
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    const PEOPLE: &str = "root:x:0:0::/root:/bin/bash\n\
        cups:x:100:100::/:/bin/false\n\
        veli:x:1000:1000:Veli:/home/veli:/bin/bash\n\
        can:x:1001:1001:Can:/home/can:/bin/bash\n\
        ali:x:1002:1002::/home/ali:/bin/bash";
    // can's password is new, but the account is still closed.
    const SECRETS: &str = "root:!:20000:0:99999:7:::\n\
        veli:$y$v:20233:0:99999:7:::\n\
        can:$y$c:20233:0:99999:7::1:\n\
        ali:$y$a:20234:0:99999:7:::";

    fn board() -> Fake {
        Fake::default()
            .on("group sudo", &["sudo:x:27:veli,can"])
            .on("getent passwd", &[PEOPLE])
            .on("getent shadow", &[SECRETS])
            .on(
                "getent group",
                &["audio:x:1:\nvideo:x:2:\nsudo:x:27:veli,can"],
            )
            .on("list-users", &["   0 root no\n1000 veli no"])
    }

    struct Run(tempfile::TempDir);

    impl Run {
        fn new() -> Self {
            Self(tempfile::tempdir().unwrap())
        }

        fn at(&self) -> login::Places {
            let folder = self.0.path();
            let mut at = login::Places::at(folder, &folder.join("once.conf"));
            at.home = folder.join("home");
            fs::create_dir_all(&at.home).unwrap();
            at
        }

        fn ask(&self, board: &Fake, what: &str, with: &Value) -> Answer {
            answer(board, &self.at(), what, with)
        }
    }

    #[test]
    fn everyone_with_their_state() {
        let all = Run::new().ask(&board(), "get", &Value::Null).unwrap();
        assert_eq!(all.as_array().unwrap().len(), 3);
        assert_eq!(
            all[0],
            json!({"user": "veli", "name": "Veli", "admin": true, "locked": false,
                   "bare": false, "since": 20233, "here": true})
        );
        assert_eq!(all[1]["locked"], true);
        // No hash leaves the board.
        assert!(!all.to_string().contains("$y$"));
    }

    #[test]
    fn somebody_is_left_to_manage_the_board() {
        // The other one of them is closed, whatever its password.
        let (run, board) = (Run::new(), board());
        for (what, with) in [
            ("admin", json!({"user": "veli", "on": false})),
            ("lock", json!({"user": "veli", "on": true})),
            ("delete", json!({"user": "veli"})),
        ] {
            let no = run.ask(&board, what, &with).unwrap_err();
            assert_eq!(no.code, "son-yonetici");
        }
        let with = json!({"user": "can", "on": false});
        run.ask(&board, "admin", &with).unwrap();
        assert_eq!(board.called("gpasswd --delete can sudo"), 1);
        for user in ["root", "cups", "", "-x"] {
            let no = run.ask(&board, "delete", &json!({"user": user}));
            assert_eq!(no.unwrap_err().code, "istek");
        }
        assert_eq!(board.called("userdel") + board.called("usermod"), 0);
    }

    #[test]
    fn changes_wait_for_each_other() {
        let run = Run::new();
        let held = run.at().hold().unwrap();
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::scope(|all| {
            all.spawn(|| {
                let with = json!({"user": "can", "on": false});
                tell.send(run.ask(&board(), "admin", &with)).unwrap();
            });
            let soon = std::time::Duration::from_millis(200);
            assert!(told.recv_timeout(soon).is_err());
            drop(held);
            assert!(told.recv().unwrap().is_ok());
        });
    }

    #[test]
    fn the_one_that_opens_by_itself_stays() {
        let (run, board) = (Run::new(), board());
        let file = run.0.path().join("90-tahtapilot.conf");
        fs::write(file, "[Seat:*]\nautologin-user=ali\n").unwrap();
        for what in ["lock", "delete"] {
            let no = run.ask(&board, what, &json!({"user": "ali", "on": true}));
            assert_eq!(no.unwrap_err().code, "acilis-hesabi");
        }
    }

    #[test]
    fn a_password_is_never_an_argument() {
        let (run, board) = (Run::new(), board());
        let with = json!({"user": "ali", "password": "gizli: 12"});
        run.ask(&board, "password", &with).unwrap();
        // The made-up board writes the input after the arguments.
        assert_eq!(
            board.called("chpasswd --crypt-method YESCRYPT ali:gizli: 12\n"),
            1
        );
        assert_eq!(board.called("gizli"), 1);
        assert_eq!(board.called("usermod"), 0);
        // A closed one stays closed.
        let with = json!({"user": "can", "password": "gizli12"});
        run.ask(&board, "password", &with).unwrap();
        assert_eq!(board.called("usermod --lock --expiredate 1 can"), 1);
        for bad in ["kisa", "iki\nsatır"] {
            let no = run.ask(&board, "password", &json!({"user": "ali", "password": bad}));
            assert_eq!(no.unwrap_err().code, "hesap-parola");
        }
    }

    fn new(user: &str) -> Value {
        json!({"user": user, "name": "Ayşe Öğretmen", "password": "gizli12", "admin": true})
    }

    #[test]
    fn a_new_account_is_whole_or_not_there() {
        let (run, fine) = (Run::new(), board());
        run.ask(&fine, "new", &new("ayse")).unwrap();
        let args = "--uid 1003 --create-home --shell /bin/bash --comment Ayşe Öğretmen \
                    --groups audio,video,sudo ayse";
        assert_eq!(fine.called(args), 1);
        for (user, code) in [
            ("Ayşe", "hesap-adi"),
            ("-ayse", "hesap-adi"),
            ("", "hesap-adi"),
            ("ali", "hesap-var"),
            ("cups", "hesap-var"),
            ("video", "hesap-var"),
        ] {
            let no = run.ask(&fine, "new", &new(user)).unwrap_err();
            assert_eq!(no.code, code);
        }
        let mut odd = new("ayse");
        odd["name"] = json!("a:0:0");
        let no = run.ask(&fine, "new", &odd).unwrap_err();
        assert_eq!(no.code, "hesap-gorunen");
        assert_eq!(fine.called("useradd"), 1);
        for part in ["useradd", "chpasswd"] {
            let no = board().on(part, &["!BAD"]);
            assert!(run.ask(&no, "new", &new("ayse")).is_err());
            assert_eq!(no.called("userdel --remove ayse"), 1);
        }
    }

    #[test]
    fn what_a_deleted_account_left_is_not_taken_over() {
        let (run, board) = (Run::new(), board());
        fs::create_dir(run.at().home.join("ayse")).unwrap();
        let no = run.ask(&board, "new", &new("ayse")).unwrap_err();
        assert_eq!(no.code, "eski-klasor");
        assert_eq!(board.called("useradd") + board.called("userdel"), 0);
        // Its number is passed over; as root in the tests it can be given one.
        let old = run.at().home.join("ayse");
        if std::os::unix::fs::chown(&old, Some(1040), None).is_ok() {
            run.ask(&board, "new", &new("fatma")).unwrap();
            assert_eq!(board.called("--uid 1041"), 1);
        }
    }

    #[test]
    fn locking_and_deleting() {
        let used = "!user ali is currently used by process 7";
        let (run, board) = (Run::new(), board().on("userdel", &[used, ""]));
        for on in [true, false] {
            let with = json!({"user": "ali", "on": on});
            run.ask(&board, "lock", &with).unwrap();
        }
        assert_eq!(board.called("usermod --lock --expiredate 1 ali"), 1);
        assert_eq!(board.called("usermod --unlock --expiredate  ali"), 1);
        let with = json!({"user": "ali", "files": true});
        let no = run.ask(&board, "delete", &with).unwrap_err();
        assert_eq!(no.code, "oturumu-acik");
        run.ask(&board, "delete", &with).unwrap();
        assert_eq!(board.called("userdel --remove ali"), 2);
        assert_eq!(board.limit("userdel"), HOURS);
        // Without a password it would stay closed.
        let bare = Fake::default()
            .on("getent passwd", &[PEOPLE])
            .on("getent shadow", &["ali:!:20234:0:99999:7::1:"]);
        let no = run.ask(&bare, "lock", &json!({"user": "ali", "on": false}));
        assert_eq!(no.unwrap_err().code, "hesap-parolasiz");
        assert_eq!(bare.called("usermod"), 0);
    }
}
