//! The board's firewall: what listens on it, and who may reach that from the
//! network. Only what comes in is looked at; what the board asks for itself,
//! the tunnel of this dashboard too, always gets its answers. New rules go
//! back by themselves unless the dashboard, still connected, keeps them
//! (ADR 0033).

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure},
    login::write,
    net,
};

const TABLE: [&str; 3] = ["table", "inet", "tahtapilot"];
/// Takes an unkept change back; a timer of systemd, so that it needs neither
/// us nor the connection.
const BACK: &str = "tahtapilot-duvar-geri";
const SECONDS: &str = "--on-active=45";
/// Without these the board gets no address and finds no printer: DHCP for
/// both kinds of address, and mDNS.
const NEEDED: [u16; 3] = [68, 546, 5353];

pub struct Places {
    /// What `tahtapilot-duvar.service` reads at every start.
    rules: PathBuf,
    /// What is being tried.
    trial: PathBuf,
    lock: PathBuf,
    /// Where the servers' addresses are.
    servers: Vec<PathBuf>,
}

impl Places {
    pub fn real() -> Self {
        let servers = net::Places::real().servers.map(Path::to_path_buf);
        Self::at(
            Path::new("/etc/tahtapilot"),
            Path::new("/run"),
            servers.into(),
        )
    }

    fn at(etc: &Path, run: &Path, servers: Vec<PathBuf>) -> Self {
        Self {
            rules: etc.join("duvar.nft"),
            trial: run.join("tahtapilot-duvar.nft"),
            lock: run.join("tahtapilot-duvar.lock"),
            servers,
        }
    }
}

/// The ports that may be reached from the network.
#[derive(Debug, Default, PartialEq)]
struct Ports {
    tcp: BTreeSet<u16>,
    udp: BTreeSet<u16>,
}

impl Ports {
    fn read(from: &Value) -> Option<Self> {
        let all = |kind: &str| -> Option<BTreeSet<u16>> {
            let all = from[kind].as_array()?;
            let one = |p: &Value| u16::try_from(p.as_u64()?).ok().filter(|p| *p > 0);
            all.iter().map(one).collect()
        };
        Some(Self {
            tcp: all("tcp")?,
            udp: all("udp")?,
        })
    }

    /// The first line says what was chosen, for us to read again.
    fn rules(&self) -> String {
        let line = |kind: &str, ports: &BTreeSet<u16>| {
            let ports: Vec<String> = ports.iter().map(u16::to_string).collect();
            if ports.is_empty() {
                return String::new();
            }
            format!("\t\t{kind} dport {{ {} }} accept\n", ports.join(", "))
        };
        let needed = line("udp", &NEEDED.into());
        let (tcp, udp) = (line("tcp", &self.tcp), line("udp", &self.udp));
        let table = TABLE.join(" ");
        format!(
            "# {}\n\
             # TahtaPilot writes this file; the page \"Güvenlik duvarı\" changes it.\n\
             {table}\n\
             delete {table}\n\
             {table} {{\n\
             \tchain input {{\n\
             \t\ttype filter hook input priority filter; policy accept;\n\
             \t\tct state established,related accept\n\
             \t\tiif \"lo\" accept\n\
             \t\tiifname \"docker*\" accept\n\
             \t\tiifname \"br-*\" accept\n\
             \t\tmeta l4proto {{ icmp, ipv6-icmp }} accept\n\
             {needed}{tcp}{udp}\
             \t\tcounter drop\n\
             \t}}\n\
             }}\n",
            json!({ "tcp": self.tcp, "udp": self.udp })
        )
    }

    fn kept(file: &Path) -> Option<Self> {
        let text = fs::read_to_string(file).ok()?;
        let first = text.lines().next()?.strip_prefix("# ")?;
        Self::read(&serde_json::from_str(first).ok()?)
    }
}

pub fn answer(board: &impl Board, at: &Places, what: &str, with: &Value) -> Answer {
    if what == "get" {
        return get(board, at);
    }
    let lock = fs::File::create(&at.lock).and_then(|f| f.lock().map(|()| f));
    let _held = lock.map_err(|e| Failure::io(&e, at.lock.display()))?;
    match what {
        "set" => {
            let on = with["on"].as_bool().ok_or_else(|| Failure::wrong("on"))?;
            if !on {
                write(&at.rules, None)?;
                open(board)?;
                settled(board, at);
                return Ok(Value::Null);
            }
            let ports = Ports::read(with).ok_or_else(|| Failure::wrong("tcp"))?;
            // One after the other: the first may still go back.
            if trying(board, at)? {
                return Err(Failure::new("mesgul", ""));
            }
            if waits(at)? {
                // Nobody is left to take it back: we were stopped halfway.
                back(board, at)?;
            }
            attempt(board, at, &ports.rules())
        }
        "keep" => keep(board, at),
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

fn nft(board: &impl Board, args: &[&str]) -> Result<String, Failure> {
    board.run("nft", args)
}

/// Nothing when there are none.
fn rules_now(board: &impl Board) -> Result<Option<String>, Failure> {
    match nft(board, &[&["list"], &TABLE[..]].concat()) {
        Err(e) if e.late() => Err(e),
        said => Ok(said.ok()),
    }
}

/// Everything may come in again.
fn open(board: &impl Board) -> Result<(), Failure> {
    if rules_now(board)?.is_none() {
        return Ok(());
    }
    nft(board, &[&["delete"], &TABLE[..]].concat()).map(|_| ())
}

/// Whether there is one that nobody kept.
fn waits(at: &Places) -> Result<bool, Failure> {
    fs::exists(&at.trial).map_err(|e| Failure::io(&e, at.trial.display()))
}

/// Whether it goes back by itself.
fn trying(board: &impl Board, at: &Places) -> Result<bool, Failure> {
    let timer = format!("{BACK}.timer");
    Ok(waits(at)? && board.run("systemctl", &["is-active", &timer]).is_ok())
}

/// The way back is laid before the first step.
fn attempt(board: &impl Board, at: &Places, text: &str) -> Answer {
    write(&at.trial, Some(text))?;
    let (trial, rules) = (at.trial.display(), at.rules.display());
    let table = TABLE.join(" ");
    // Whoever comes first decides; the other one finds no trial any more.
    let way = format!(
        "[ -e {trial} ] || exit 0; \
         if [ -e {rules} ]; then nft -f {rules}; else nft delete {table}; fi && rm -f {trial}"
    );
    let unit = format!("--unit={BACK}");
    let lock = at.lock.to_string_lossy();
    let args = [
        "--quiet",
        "--collect",
        &unit,
        SECONDS,
        "--timer-property=AccuracySec=1s",
        "flock",
        &*lock,
        "sh",
        "-c",
        &way,
    ];
    let begun = board.run("systemd-run", &args).map(|_| ());
    let done = begun.and_then(|()| board.feed("nft", &["-f", "-"], text).map(|_| ()));
    if let Err(e) = done {
        if e.late() {
            // They may be in force all the same: the timer takes them back.
            return Err(e);
        }
        // nft takes all of it or nothing: the board is as it was.
        settled(board, at);
        return Err(e);
    }
    Ok(Value::Null)
}

/// The trial is over.
fn settled(board: &impl Board, at: &Places) {
    let _ = fs::remove_file(&at.trial);
    let units = [format!("{BACK}.timer"), format!("{BACK}.service")];
    let _ = board.run("systemctl", &["stop", &units[0], &units[1]]);
}

/// That this was asked shows that the connection lives; a new one must be
/// possible too.
fn keep(board: &impl Board, at: &Places) -> Answer {
    if !waits(at)? {
        return Err(Failure::new("duvar-geri-dondu", ""));
    }
    let servers: Vec<&Path> = at.servers.iter().map(PathBuf::as_path).collect();
    let kept = if net::reached(&servers) {
        let text = fs::read_to_string(&at.trial);
        let text = text.map_err(|e| Failure::io(&e, at.trial.display()));
        text.and_then(|t| write(&at.rules, Some(&t)))
    } else {
        Err(Failure::new("duvar-ulasmaz", ""))
    };
    match kept {
        Ok(()) => settled(board, at),
        Err(_) => back(board, at)?,
    }
    kept.map(|()| Value::Null)
}

/// What the timer does. When it fails here, the timer still tries.
fn back(board: &impl Board, at: &Places) -> Result<(), Failure> {
    if fs::exists(&at.rules).map_err(|e| Failure::io(&e, at.rules.display()))? {
        board.run("nft", &["-f", &at.rules.to_string_lossy()])?;
    } else {
        open(board)?;
    }
    settled(board, at);
    Ok(())
}

fn get(board: &impl Board, at: &Places) -> Answer {
    let now = rules_now(board)?;
    let ports = Ports::kept(&at.rules).unwrap_or_default();
    let mut all = listening(&board.run("ss", &["-Htulnp"])?);
    // One that was let in and does not run now stays to be seen.
    for (kind, ports) in [("tcp", &ports.tcp), ("udp", &ports.udp)] {
        for port in ports {
            let one = all.entry((*port, kind.to_owned())).or_default();
            one.far = true;
        }
    }
    let rows = all.iter().map(|((port, kind), one)| {
        let let_in = if kind == "tcp" {
            &ports.tcp
        } else {
            &ports.udp
        };
        json!({
            "port": port,
            "kind": kind,
            "programs": one.programs,
            "far": one.far,
            "open": let_in.contains(port),
            "needed": kind == "udp" && NEEDED.contains(port),
        })
    });
    Ok(json!({
        "on": now.is_some(),
        "trial": trying(board, at)?,
        "dropped": now.as_deref().and_then(dropped),
        "rows": rows.collect::<Vec<_>>(),
    }))
}

/// `counter packets 12 bytes 900 drop`
fn dropped(rules: &str) -> Option<u64> {
    let line = rules.lines().find(|l| l.trim().ends_with(" drop"))?;
    let (_, rest) = line.split_once("packets ")?;
    rest.split(' ').next()?.parse().ok()
}

#[derive(Default)]
struct Listening {
    programs: BTreeSet<String>,
    /// It can be reached from the network, not from the board alone.
    far: bool,
}

/// `tcp LISTEN 0 128 127.0.0.1:631 0.0.0.0:* users:(("cupsd",pid=711,fd=8))`
fn listening(said: &str) -> BTreeMap<(u16, String), Listening> {
    let mut all = BTreeMap::<(u16, String), Listening>::new();
    for line in said.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let [kind, _, _, _, at, _, rest @ ..] = &parts[..] else {
            continue;
        };
        let Some((host, port)) = at.rsplit_once(':') else {
            continue;
        };
        let Ok(port) = port.parse() else { continue };
        // The answers to its own questions come here; the next time it takes
        // another number.
        if port != 5353 && rest.iter().any(|r| r.contains("\"avahi-daemon\"")) {
            continue;
        }
        let one = all.entry((port, (*kind).to_owned())).or_default();
        let near = ["127.", "[::1]", "[::ffff:127."];
        one.far |= !near.iter().any(|n| host.starts_with(n));
        let names = rest.join(" ");
        let names = names.split("((\"").skip(1);
        let names = names.filter_map(|n| n.split('"').next());
        one.programs.extend(names.map(str::to_owned));
    }
    all
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;
    use crate::board::tests::Fake;

    const SS: &str = "udp UNCONN 0 0 0.0.0.0:5353 0.0.0.0:* users:((\"avahi-daemon\",pid=616,fd=12))\n\
        tcp LISTEN 0 128 127.0.0.1:631 0.0.0.0:* users:((\"cupsd\",pid=711,fd=8))\n\
        tcp LISTEN 0 100 [::ffff:127.0.0.1]:8005 *:*\n\
        udp UNCONN 0 0 0.0.0.0:51820 0.0.0.0:*\n\
        tcp LISTEN 0 128 [::1]:631 [::]:* users:((\"cupsd\",pid=711,fd=7))\n\
        tcp LISTEN 0 512 *:5380 *:* users:((\"dotnet\",pid=712,fd=211))\n\
        udp UNCONN 0 0 0.0.0.0:34791 0.0.0.0:* users:((\"avahi-daemon\",pid=616,fd=14))\n\
        udp UNCONN 0 0 127.0.0.53%lo:53 0.0.0.0:*\n";

    fn ask(board: &Fake, at: &Places, what: &str, with: &Value) -> Answer {
        answer(board, at, what, with)
    }

    /// A server that takes a connection, and the file that names it.
    fn server(dir: &Path) -> (TcpListener, PathBuf) {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let file = dir.join("board.env");
        let at = server.local_addr().unwrap();
        fs::write(&file, format!("TP_SERVER_URLS=http://{at}\n")).unwrap();
        (server, file)
    }

    #[test]
    fn what_listens_and_who_reaches_it() {
        let dir = tempfile::tempdir().unwrap();
        let at = Places::at(dir.path(), dir.path(), vec![]);
        let ports = Ports {
            tcp: [5380, 8000].into(),
            udp: BTreeSet::new(),
        };
        fs::write(&at.rules, ports.rules()).unwrap();
        let rules = "table inet tahtapilot {\n\tchain input {\n\t\tcounter packets 12 bytes 900 drop\n\t}\n}";
        let board = Fake::default()
            .on("nft list", &[rules])
            .on("ss -Htulnp", &[SS]);
        let row = |port: u16, kind: &str, programs: Value, far: bool, open: bool, needed: bool| json!({"port": port, "kind": kind, "programs": programs, "far": far, "open": open, "needed": needed});
        assert_eq!(
            ask(&board, &at, "get", &Value::Null).unwrap(),
            json!({"on": true, "trial": false, "dropped": 12, "rows": [
                row(53, "udp", json!([]), false, false, false),
                row(631, "tcp", json!(["cupsd"]), false, false, false),
                row(5353, "udp", json!(["avahi-daemon"]), true, false, true),
                row(5380, "tcp", json!(["dotnet"]), true, true, false),
                row(8000, "tcp", json!([]), true, true, false),
                row(8005, "tcp", json!([]), false, false, false),
                row(51820, "udp", json!([]), true, false, false),
            ]})
        );
        let off = Fake::default().on("nft list", &["!No such file or directory"]);
        let said = ask(&off, &at, "get", &Value::Null).unwrap();
        assert_eq!(
            (&said["on"], &said["dropped"]),
            (&json!(false), &Value::Null)
        );
    }

    #[test]
    fn a_late_word_is_not_taken_for_a_good_one() {
        let dir = tempfile::tempdir().unwrap();
        let at = Places::at(dir.path(), dir.path(), vec![]);
        let slow = Fake::default().on("nft -f -", &[Fake::HANGS]);
        let on = json!({"on": true, "tcp": [], "udp": []});
        assert_eq!(ask(&slow, &at, "set", &on).unwrap_err().code, "gecikti");
        // The new rules may be in force: the way back stays.
        assert!(waits(&at).unwrap());
        assert_eq!(slow.called("systemctl stop"), 0);
        let mute = Fake::default().on("nft list", &[Fake::HANGS]);
        for (what, with) in [("get", Value::Null), ("set", json!({"on": false}))] {
            assert_eq!(ask(&mute, &at, what, &with).unwrap_err().code, "gecikti");
        }
        assert!(waits(&at).unwrap());
    }

    #[test]
    fn the_rules_let_in_what_is_needed_and_chosen() {
        let ports = Ports {
            tcp: [80, 5380].into(),
            udp: BTreeSet::new(),
        };
        let text = ports.rules();
        assert!(
            text.starts_with("# {\"tcp\":[80,5380],\"udp\":[]}\n"),
            "{text}"
        );
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        let place = |line: &str| lines.iter().position(|l| *l == line).expect(line);
        let end = place("counter drop");
        for line in [
            "ct state established,related accept",
            "iif \"lo\" accept",
            "udp dport { 68, 546, 5353 } accept",
            "tcp dport { 80, 5380 } accept",
            "meta l4proto { icmp, ipv6-icmp } accept",
            "iifname \"docker*\" accept",
            "iifname \"br-*\" accept",
        ] {
            assert!(place(line) < end, "{line}");
        }
        // The old one goes in the same step.
        assert!(place("table inet tahtapilot") < place("delete table inet tahtapilot"));
        assert_eq!(text.matches("udp dport").count(), 1);
    }

    #[test]
    fn it_is_kept_only_over_a_living_connection() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, file) = server(dir.path());
        let at = Places::at(dir.path(), dir.path(), vec![file]);
        let board = Fake::default();
        let on = json!({"on": true, "tcp": [5380], "udp": []});
        ask(&board, &at, "set", &on).unwrap();
        // Until it is kept a start would come up without it.
        assert!(at.trial.exists() && !at.rules.exists());
        {
            let calls = board.calls.lock().unwrap();
            let place = |part: &str| calls.iter().position(|c| c.contains(part)).expect(part);
            assert!(place("systemd-run") < place("nft -f -"));
            let back = &calls[place("systemd-run")];
            assert!(back.contains(SECONDS) && back.contains("nft delete table inet tahtapilot"));
        }
        // Not two at a time.
        let no = ask(&board, &at, "set", &on).unwrap_err();
        assert_eq!(no.code, "mesgul");
        ask(&board, &at, "keep", &Value::Null).unwrap();
        assert_eq!(
            board.called("systemctl stop tahtapilot-duvar-geri.timer"),
            1
        );
        assert!(!at.trial.exists());
        let kept = Ports::kept(&at.rules).unwrap();
        assert_eq!(kept.tcp, [5380].into());
    }

    #[test]
    fn what_does_not_reach_the_server_goes_back() {
        let dir = tempfile::tempdir().unwrap();
        let at = Places::at(dir.path(), dir.path(), vec![]);
        let before = Ports::default().rules();
        fs::write(&at.rules, &before).unwrap();
        let board = Fake::default();
        let on = json!({"on": true, "tcp": [1], "udp": []});
        ask(&board, &at, "set", &on).unwrap();
        let no = ask(&board, &at, "keep", &Value::Null).unwrap_err();
        assert_eq!(no.code, "duvar-ulasmaz");
        assert!(!at.trial.exists());
        assert_eq!(fs::read_to_string(&at.rules).unwrap(), before);
        assert_eq!(board.called(&format!("nft -f {}", at.rules.display())), 2);
    }

    #[test]
    fn too_late_is_said_and_nothing_is_left_half() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, file) = server(dir.path());
        let at = Places::at(dir.path(), dir.path(), vec![file]);
        // The timer was faster: the trial is gone, and so are its rules.
        let board = Fake::default();
        let no = ask(&board, &at, "keep", &Value::Null).unwrap_err();
        assert_eq!(no.code, "duvar-geri-dondu");
        assert_eq!(board.called(""), 0);
        assert!(!at.rules.exists());
    }

    #[test]
    fn a_trial_that_nobody_takes_back_is_taken_back() {
        let dir = tempfile::tempdir().unwrap();
        let at = Places::at(dir.path(), dir.path(), vec![]);
        fs::write(&at.trial, "x").unwrap();
        let board = Fake::default().on("is-active", &["!inactive"]);
        assert_eq!(
            ask(&board, &at, "get", &Value::Null).unwrap()["trial"],
            false
        );
        let on = json!({"on": true, "tcp": [], "udp": []});
        ask(&board, &at, "set", &on).unwrap();
        assert_eq!(board.called("nft delete table inet tahtapilot"), 2);
        assert!(at.trial.exists());
        // Off is off, also in the middle of one.
        let board = Fake::default();
        ask(&board, &at, "set", &json!({"on": false})).unwrap();
        assert!(!at.trial.exists());
        assert_eq!(board.called("systemctl stop"), 1);
    }

    #[test]
    fn a_way_back_that_fails_is_left_to_the_timer() {
        let dir = tempfile::tempdir().unwrap();
        let at = Places::at(dir.path(), dir.path(), vec![]);
        fs::write(&at.trial, "x").unwrap();
        let board = Fake::default().on("nft delete", &["!no"]);
        ask(&board, &at, "keep", &Value::Null).unwrap_err();
        assert!(at.trial.exists());
        assert_eq!(board.called("systemctl stop"), 0);
    }

    /// The shell that the timer runs, with an `nft` that writes down its words.
    #[test]
    fn the_timer_takes_it_back_once() {
        let dir = tempfile::tempdir().unwrap();
        let at = Places::at(dir.path(), dir.path(), vec![]);
        let board = Fake::default();
        let on = json!({"on": true, "tcp": [], "udp": []});
        ask(&board, &at, "set", &on).unwrap();
        let call = board.calls.lock().unwrap();
        let call = call.iter().find(|c| c.contains("systemd-run")).unwrap();
        let (_, way) = call.split_once(" sh -c ").unwrap();
        let said = dir.path().join("said");
        let run = || {
            let way = format!("nft() {{ echo \"$*\" >> {}; }}; {way}", said.display());
            let mut sh = std::process::Command::new("sh");
            assert!(sh.args(["-c", &way]).status().unwrap().success());
            fs::read_to_string(&said).unwrap()
        };
        assert_eq!(run(), "delete table inet tahtapilot\n");
        assert!(!at.trial.exists());
        assert_eq!(run().lines().count(), 1);
        fs::write(&at.trial, "x").unwrap();
        fs::write(&at.rules, "x").unwrap();
        assert!(run().ends_with(&format!("-f {}\n", at.rules.display())));
    }

    #[test]
    fn rules_the_board_does_not_take_change_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let at = Places::at(dir.path(), dir.path(), vec![]);
        let on = || json!({"on": true, "tcp": [], "udp": []});
        for broken in ["nft -f", "systemd-run"] {
            let board = Fake::default().on(broken, &["!no"]);
            ask(&board, &at, "set", &on()).unwrap_err();
            assert!(!at.trial.exists() && !at.rules.exists(), "{broken}");
            assert_eq!(board.called("systemctl stop"), 1);
        }
        for bad in [
            json!({"on": true, "tcp": [0], "udp": []}),
            json!({"on": true, "tcp": [70000], "udp": []}),
            json!({"on": true, "tcp": ["80; drop"], "udp": []}),
            json!({"on": true, "tcp": []}),
            json!({"tcp": [], "udp": []}),
        ] {
            let board = Fake::default();
            let no = ask(&board, &at, "set", &bad).unwrap_err();
            assert_eq!((no.code, board.called("")), ("istek", 0));
        }
    }

    #[test]
    fn switched_off_it_is_gone_for_good() {
        let dir = tempfile::tempdir().unwrap();
        let at = Places::at(dir.path(), dir.path(), vec![]);
        fs::write(&at.rules, Ports::default().rules()).unwrap();
        let board = Fake::default();
        ask(&board, &at, "set", &json!({"on": false})).unwrap();
        assert!(!at.rules.exists());
        assert_eq!(board.called("nft delete table inet tahtapilot"), 1);
        // It was not on.
        let off = Fake::default().on("nft list", &["!no"]);
        ask(&off, &at, "set", &json!({"on": false})).unwrap();
        assert_eq!(off.called("nft delete"), 0);
    }
}
