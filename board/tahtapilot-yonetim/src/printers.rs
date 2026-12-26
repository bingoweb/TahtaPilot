//! The board's printers and what waits to be printed, as CUPS has them.

use std::{
    fs::File,
    net::{TcpStream, ToSocketAddrs as _},
    path::Path,
    thread,
    time::Duration,
};

use serde_json::{Value, json};

use crate::board::{Answer, Board, Failure};

const TEST: &str = "/usr/share/cups/data/default-testpage.pdf";

pub const LOCK: &str = "/run/tahtapilot-yazici.lock";

/// CUPS may be stopped, or wait for a printer that does not answer.
fn ask(board: &impl Board, program: &str, args: &[&str]) -> Result<String, Failure> {
    board.run(program, args)
}

pub fn answer(board: &impl Board, lock: &Path, what: &str, with: &Value) -> Answer {
    match what {
        "get" => return get(board),
        "add" => return add(board, lock, with),
        _ => {}
    }
    let id = with["id"].as_str().ok_or_else(|| Failure::wrong("id"))?;
    // Only what is there; never a word of the programs' own.
    let has = |list: Vec<Value>| list.iter().any(|one| one["id"] == id);
    let known = if what == "cancel" {
        has(jobs(board)?)
    } else {
        has(printers(board)?)
    };
    if !known {
        return Err(Failure::new("yok", id));
    }
    let run = |program: &str, args: &[&str]| ask(board, program, args).map(|_| Value::Null);
    match what {
        "main" => run("lpadmin", &["-d", id]),
        "pause" => run("cupsdisable", &[id]),
        "resume" => {
            run("cupsaccept", &[id])?;
            run("cupsenable", &[id])
        }
        "test" => run("lp", &["-d", id, "-t", "TahtaPilot deneme", TEST]),
        "cancel" => run("cancel", &[id]),
        "delete" => run("lpadmin", &["-x", id]),
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

fn get(board: &impl Board) -> Answer {
    thread::scope(|all| {
        let printers = all.spawn(|| printers(board));
        let jobs = jobs(board)?;
        let printers = printers.join().unwrap_or_else(|_| Ok(Vec::new()))?;
        Ok(json!({ "printers": printers, "jobs": jobs }))
    })
}

fn printers(board: &impl Board) -> Result<Vec<Value>, Failure> {
    // It fails when there is no printer at all, and says so.
    // At the same time: CUPS takes a tenth of a second and more for a list.
    let (about, main, said) = thread::scope(|all| {
        let about = all.spawn(|| board.said("lpstat", &["-l", "-p"]));
        let main = all.spawn(|| board.said("lpstat", &["-d"]));
        let said = ask(board, "lpstat", &["-v"]);
        let [about, main] = [about, main].map(|t| t.join().unwrap_or_default());
        (about, main, said)
    });
    let main = main.strip_prefix("system default destination: ");
    let said = said.or_else(|e| {
        let none = e.detail.contains("No destinations added");
        if none { Ok(String::new()) } else { Err(e) }
    })?;
    let all = said.lines().filter_map(|l| {
        let (id, at) = l.strip_prefix("device for ")?.split_once(": ")?;
        let (state, why) = state(&about, id);
        Some(json!({
            "id": id,
            "name": named(&about, id),
            "state": state,
            "why": why,
            "main": main == Some(id),
            // Found in the network by cups-browsed, which brings it back too.
            "auto": at.starts_with("implicitclass:"),
            "at": at,
        }))
    });
    Ok(all.collect())
}

/// What is said of one: the rest of its first line, and the lines below it.
fn part<'a>(about: &'a str, id: &str) -> Option<(&'a str, impl Iterator<Item = &'a str>)> {
    let mut lines = about.lines();
    let first = lines.find_map(|l| {
        let rest = l.strip_prefix("printer ")?.strip_prefix(id)?;
        rest.strip_prefix(' ')
    })?;
    Some((first, lines.map_while(|l| l.strip_prefix('\t'))))
}

/// `printer X now printing X-5.  enabled since …`, and why on the next line.
fn state<'a>(about: &'a str, id: &str) -> (&'static str, Option<&'a str>) {
    let Some((first, mut lines)) = part(about, id) else {
        return ("unknown", None);
    };
    let states = [
        ("is idle", "idle"),
        ("now printing", "printing"),
        ("disabled", "paused"),
    ];
    let state = states.iter().find(|(said, _)| first.starts_with(said));
    let why = lines.next().map(str::trim);
    let why = why.filter(|w| !w.is_empty() && !w.starts_with("Form mounted"));
    (state.map_or("unknown", |s| s.1), why)
}

/// The name somebody gave it; CUPS takes no Turkish letters for its own.
fn named<'a>(about: &'a str, id: &str) -> Option<&'a str> {
    let (_, mut lines) = part(about, id)?;
    let name = lines.find_map(|l| l.strip_prefix("Description:"))?.trim();
    (!name.is_empty() && name != id).then_some(name)
}

/// `X-4    etapadmin        38912   Thu Nov 26 15:11:19 2026`
fn jobs(board: &impl Board) -> Result<Vec<Value>, Failure> {
    let said = ask(board, "lpstat", &["-W", "not-completed", "-o"])?;
    let all = said.lines().filter_map(|l| {
        let mut parts = l.split_whitespace();
        let id = parts.next()?;
        let user = parts.next()?;
        let size: u64 = parts.next()?.parse().ok()?;
        let when = parts.collect::<Vec<_>>().join(" ");
        let printer = id.rsplit_once('-')?.0;
        Some(json!({ "id": id, "printer": printer, "user": user, "size": size, "when": when }))
    });
    Ok(all.collect())
}

/// One that the network does not tell of, by its address; driverless, as
/// every network printer of the last ten years can be used.
fn add(board: &impl Board, lock: &Path, with: &Value) -> Answer {
    let address = with["address"].as_str().unwrap_or_default().trim();
    let name = with["name"].as_str().unwrap_or_default().trim();
    let (host, port) = address.split_once(':').unwrap_or((address, "631"));
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    let fits = host.starts_with(|c: char| c.is_ascii_alphanumeric()) && host.chars().all(plain);
    let port: Option<u16> = port.parse().ok();
    let (true, Some(port)) = (fits, port) else {
        return Err(Failure::new("yazici-adresi", ""));
    };
    let odd = name.chars().any(char::is_control) || name.chars().count() > 60;
    if name.is_empty() || odd {
        return Err(Failure::wrong("name"));
    }
    // One at a time, over all dashboards: the second would write over the first.
    let _held = File::create(lock)
        .and_then(|f| f.lock().map(|()| f))
        .map_err(|e| Failure::io(&e, lock.display()))?;
    // CUPS takes any address, and says nothing when nobody is there.
    let found = (host, port).to_socket_addrs().ok();
    let here = found.into_iter().flatten().any(|at| {
        let wait = Duration::from_secs(5);
        TcpStream::connect_timeout(&at, wait).is_ok()
    });
    if !here {
        return Err(Failure::new("yazici-yok", address));
    }
    let all = printers(board)?;
    let is = |one: &Value, part: &str, what: &str| {
        let own = one[part].as_str();
        own.is_some_and(|o| o.to_lowercase() == what.to_lowercase())
    };
    if all
        .iter()
        .any(|p| is(p, "name", name) || is(p, "id", name) || is(p, "id", &name.replace(' ', "_")))
    {
        return Err(Failure::new("yazici-var", name));
    }
    // "Ö Sınıfı" and "Ü Sınıfı" come out the same.
    let plain: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let mut id = plain.clone();
    let mut number = 2;
    while all.iter().any(|p| is(p, "id", &id)) {
        id = format!("{plain}_{number}");
        number += 1;
    }
    let uri = format!("ipp://{host}:{port}/ipp/print");
    let args = ["-p", &id, "-D", name, "-E", "-v", &uri, "-m", "everywhere"];
    let made = ask(board, "lpadmin", &args).and_then(|_| {
        // It asks the printer what it can do by the way; without an answer
        // nothing would ever come out.
        for _ in 0..25 {
            if !board.said("lpoptions", &["-p", &id, "-l"]).is_empty() {
                return Ok(Value::Null);
            }
            board.sleep(Duration::from_secs(1));
        }
        Err(Failure::new("yazici-tanimsiz", address))
    });
    made.inspect_err(|_| {
        let _ = ask(board, "lpadmin", &["-x", &id]);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    const ABOUT: &str = "printer UTAX is idle.  enabled since Sat\n\tForm mounted:\n\tDescription: UTAX\n\
        printer UTAX_2 disabled since Sat -\n\tPaused\n\tForm mounted:\n\
        printer Oda now printing Oda-5.  enabled since Sat\n\tPrinting.\n\tDescription: Ö Sınıfı";

    fn board() -> Fake {
        Fake::default()
            .on("lpstat -l -p", &[ABOUT])
            .on("lpstat -d", &["system default destination: Oda"])
            .on("lpstat -v", &["device for Oda: ipp://10.0.0.5:631/ipp/print\ndevice for UTAX: implicitclass://UTAX/\ndevice for UTAX_2: ipp://x/"])
            .on("not-completed", &["Oda-5             root            110592   Sat Dec 19 20:29:27 2026"])
    }

    struct Run(tempfile::TempDir);

    impl Run {
        fn ask(&self, board: &Fake, what: &str, with: &Value) -> Answer {
            answer(board, &self.0.path().join("lock"), what, with)
        }
    }

    fn run() -> Run {
        Run(tempfile::tempdir().unwrap())
    }

    #[test]
    fn the_printers_and_what_waits() {
        let said = run().ask(&board(), "get", &Value::Null).unwrap();
        assert_eq!(
            said,
            json!({
                "printers": [
                    {"id": "Oda", "name": "Ö Sınıfı", "state": "printing", "why": "Printing.", "main": true, "auto": false, "at": "ipp://10.0.0.5:631/ipp/print"},
                    {"id": "UTAX", "name": null, "state": "idle", "why": null, "main": false, "auto": true, "at": "implicitclass://UTAX/"},
                    {"id": "UTAX_2", "name": null, "state": "paused", "why": "Paused", "main": false, "auto": false, "at": "ipp://x/"},
                ],
                "jobs": [{"id": "Oda-5", "printer": "Oda", "user": "root", "size": 110_592, "when": "Sat Dec 19 20:29:27 2026"}],
            })
        );
        let none = Fake::default().on("lpstat -v", &["!lpstat: No destinations added."]);
        let said = run().ask(&none, "get", &Value::Null).unwrap();
        assert_eq!(said, json!({"printers": [], "jobs": []}));
    }

    #[test]
    fn only_what_is_there_is_changed() {
        let (run, board) = (run(), board());
        for (what, id, call) in [
            ("main", "UTAX", "lpadmin -d UTAX"),
            ("pause", "UTAX", "cupsdisable UTAX"),
            ("resume", "UTAX_2", "cupsenable UTAX_2"),
            ("test", "Oda", "lp -d Oda"),
            ("cancel", "Oda-5", "cancel Oda-5"),
            ("delete", "UTAX_2", "lpadmin -x UTAX_2"),
        ] {
            run.ask(&board, what, &json!({ "id": id })).unwrap();
            assert_eq!(board.called(call), 1, "{call}");
        }
        for (what, id) in [
            ("delete", "-x"),
            ("cancel", "-a"),
            ("cancel", "Oda"),
            ("main", "yok"),
        ] {
            let no = run.ask(&board, what, &json!({ "id": id })).unwrap_err();
            assert_eq!(no.code, "yok");
        }
    }

    #[test]
    fn a_printer_is_added_whole_or_not_at_all() {
        let run = run();
        let here = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = here.local_addr().unwrap().to_string();
        let with = |address: &str, name: &str| json!({"address": address, "name": name});
        let fine = board().on("lpoptions", &["", "", "PageSize/Media Size: *A4"]);
        run.ask(&fine, "add", &with(&address, "Öğretmenler Odası"))
            .unwrap();
        let args = format!(
            "-p __retmenler_Odas_ -D Öğretmenler Odası -E -v ipp://{address}/ipp/print -m everywhere"
        );
        assert_eq!(fine.called(&args), 1);
        assert_eq!(fine.called("lpadmin -x"), 0);

        let dumb = board();
        let no = run
            .ask(&dumb, "add", &with(&address, "Sessiz"))
            .unwrap_err();
        assert_eq!(
            (no.code, dumb.called("lpadmin -x Sessiz")),
            ("yazici-tanimsiz", 1)
        );
        // Another printer whose name only comes out the same is left alone.
        run.ask(&dumb, "add", &with(&address, "UTAX-2"))
            .unwrap_err();
        assert_eq!(dumb.called("lpadmin -x UTAX_2_2"), 1);

        for (address, name, code) in [
            // Nothing is there; a port of our own would be given to others.
            ("127.0.0.1:1", "Yeni", "yazici-yok"),
            ("-o x", "Yeni", "yazici-adresi"),
            ("a/b", "Yeni", "yazici-adresi"),
            ("a:b", "Yeni", "yazici-adresi"),
            ("", "Yeni", "yazici-adresi"),
            (address.as_str(), "utax", "yazici-var"),
            // Shown with this name.
            (address.as_str(), "UTAX 2", "yazici-var"),
            (address.as_str(), "ö sınıfı", "yazici-var"),
            ("127.0.0.1", "", "istek"),
        ] {
            let no = run.ask(&dumb, "add", &with(address, name)).unwrap_err();
            assert_eq!(no.code, code, "{address} {name}");
        }
        assert_eq!(dumb.called("-E"), 2);
    }

    #[test]
    fn two_printers_are_added_one_after_the_other() {
        let run = run();
        let held = File::create(run.0.path().join("lock")).unwrap();
        held.lock().unwrap();
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::scope(|all| {
            all.spawn(|| {
                let with = json!({"address": "127.0.0.1:1", "name": "Yeni"});
                tell.send(run.ask(&board(), "add", &with).unwrap_err().code)
                    .unwrap();
            });
            assert!(told.recv_timeout(Duration::from_millis(200)).is_err());
            drop(held);
            assert_eq!(told.recv().unwrap(), "yazici-yok");
        });
    }
}
