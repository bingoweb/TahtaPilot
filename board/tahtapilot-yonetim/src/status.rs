//! What the board tells by itself: every three seconds, and at once after
//! something was changed.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{
    board::{Board, By, desktop, session},
    packages, screen, xfce,
};

pub const TASKS: &str = "/opt/tahtapilot/bin/tahtapilot-gorev";
const EVERY: Duration = Duration::from_secs(3);
/// What does not answer in this time is left out of the news this once.
const ANSWERS: Duration = Duration::from_secs(2);

/// Until the connection ends.
pub fn tell(board: &impl Board, changes: &Receiver<()>, say: &dyn Fn(&Value)) {
    let heat = thermometer(Path::new("/sys/class"));
    let mut tasks = None;
    loop {
        screen::overdue(board, &screen::TRIAL);
        let next = Instant::now() + EVERY;
        let quick = By(board, Instant::now() + ANSWERS);
        let (status, now) = thread::scope(|all| {
            let now = all.spawn(|| {
                let said = quick.run(TASKS, &["status"]).ok()?;
                serde_json::from_str::<Value>(&said).ok()
            });
            (status(&quick, heat.as_deref()), now.join().ok().flatten())
        });
        say(&json!({ "tell": "status", "data": status }));
        if now.is_some() && now != tasks {
            say(&json!({ "tell": "tasks", "data": now }));
            tasks = now;
        }
        match changes.recv_timeout(next.saturating_duration_since(Instant::now())) {
            // What a click changed shows a moment later.
            Ok(()) => {
                board.sleep(Duration::from_millis(300));
                while changes.try_recv().is_ok() {}
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn status(board: &impl Board, heat: Option<&Path>) -> Value {
    let read = |path: &str| fs::read_to_string(path).unwrap_or_default();
    // At the same time: one that hangs takes nothing from the others.
    let (disk, desktop, job) = thread::scope(|all| {
        let disk = all.spawn(|| board.run("df", &["-B1", "--output=size,avail,used", "/"]));
        let desktop = all.spawn(|| windows(board));
        let job = packages::job(board);
        let disk = disk.join().ok().and_then(Result::ok).unwrap_or_default();
        (disk, desktop.join().unwrap_or_default(), job)
    });
    let number = |text: &str| text.trim().parse::<u64>().ok();
    let up = read("/proc/uptime");
    json!({
        // When this was read, for what is counted between two of them: the way
        // to the computer takes now longer, now shorter.
        "at": clock(&up),
        "cpu": cpu(&read("/proc/stat")),
        "heat": heat.and_then(|p| fs::read_to_string(p).ok()).and_then(|t| number(&t)).map(|t| t / 1000),
        "memory": memory(&read("/proc/meminfo")),
        "disk": disk.lines().last().map(|l| l.split_whitespace().filter_map(number).collect::<Vec<_>>()),
        "up": up.split('.').next().and_then(number),
        "net": traffic(&read("/proc/net/dev"), |card| is_card(Path::new("/sys/class/net"), card)),
        "desktop": desktop,
        "job": job,
    })
}

/// Milliseconds since the start.
fn clock(uptime: &str) -> Option<u64> {
    let (seconds, rest) = uptime.split_whitespace().next()?.split_once('.')?;
    let hundredths = rest.get(..2)?.parse::<u64>().ok()?;
    Some(seconds.parse::<u64>().ok()? * 1000 + hundredths * 10)
}

/// All and idle processor time since the start.
fn cpu(stat: &str) -> [u64; 2] {
    let line = stat.lines().next().unwrap_or_default();
    let times: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        // After these come the guests', which are in the first two already.
        .take(8)
        .filter_map(|n| n.parse().ok())
        .collect();
    let idle = times.iter().skip(3).take(2).sum();
    [times.iter().sum(), idle]
}

/// Whole and available, in bytes.
fn memory(info: &str) -> [u64; 2] {
    ["MemTotal:", "MemAvailable:"].map(|name| {
        info.lines()
            .find_map(|l| {
                l.strip_prefix(name)?
                    .split_whitespace()
                    .next()?
                    .parse()
                    .ok()
            })
            .map_or(0, |kb: u64| kb * 1024)
    })
}

/// Behind a bridge or a tunnel there is no device; what goes through one goes
/// through a card as well, and would count twice.
fn is_card(cards: &Path, name: &str) -> bool {
    cards.join(name).join("device").exists()
}

/// Bytes received and sent by the real network cards.
fn traffic(dev: &str, is_card: impl Fn(&str) -> bool) -> [u64; 2] {
    let mut sum = [0, 0];
    for (name, numbers) in dev.lines().filter_map(|l| l.split_once(':')) {
        if !is_card(name.trim()) {
            continue;
        }
        let numbers: Vec<u64> = numbers
            .split_whitespace()
            .filter_map(|n| n.parse().ok())
            .collect();
        sum[0] += numbers.first().unwrap_or(&0);
        sum[1] += numbers.get(8).unwrap_or(&0);
    }
    sum
}

/// The processor's own thermometer, or any.
fn thermometer(sys: &Path) -> Option<PathBuf> {
    let chips = fs::read_dir(sys.join("hwmon")).into_iter().flatten();
    chips
        .filter_map(Result::ok)
        .find(|chip| {
            let name = fs::read_to_string(chip.path().join("name")).unwrap_or_default();
            ["coretemp", "k10temp"].contains(&name.trim())
        })
        .map(|chip| chip.path().join("temp1_input"))
        .or_else(|| Some(sys.join("thermal/thermal_zone0/temp")))
        .filter(|path| path.exists())
}

fn windows(board: &impl Board) -> Value {
    let session = match session(board) {
        Ok(session) => session,
        // Too busy to say so in time; not that nobody is there.
        Err(e) if e.late() => return json!({ "state": "unknown" }),
        Err(_) => return json!({ "state": "out" }),
    };
    if !session.active {
        return json!({ "state": "locked", "user": session.user });
    }
    let ask = "wins.map(w => { const a = C.WindowTracker.get_default().get_window_app(w); \
        return { id: w.get_stable_sequence(), program: (a ? a.get_name() : w.get_wm_class()) || '', \
        title: w.get_title() || '' }; })";
    // The desktop may be busy or starting; its windows are told next time.
    let windows = if session.xfce {
        xfce::ask(board, &session, &json!({ "do": "windows" }))
    } else {
        desktop(board, &session, ask)
    };
    let windows = windows.ok();
    json!({ "state": "open", "user": session.user, "windows": windows })
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, sync::mpsc};

    use super::*;
    use crate::{
        board::{Answer, Failure, Real, tests::Fake},
        panel,
    };

    #[test]
    fn the_kernels_numbers_are_read() {
        assert_eq!(cpu("cpu  10 1 5 80 4 0 1 0 9 9\ncpu0 1 2"), [101, 84]);
        let info = "MemTotal:       40803352 kB\nMemFree: 1 kB\nMemAvailable:   38186084 kB\n";
        assert_eq!(memory(info), [40_803_352 * 1024, 38_186_084 * 1024]);
        let dev = "Inter-|   Receive\n face |bytes\n    lo: 9 0 0 0 0 0 0 0 9 0\n  \
            enp1s0: 100 1 0 0 0 0 0 0 20 1\nbr-1a2b: 5 0 0 0 0 0 0 0 5 0\n";
        let cards = tempfile::tempdir().unwrap();
        fs::create_dir_all(cards.path().join("enp1s0/device")).unwrap();
        fs::create_dir_all(cards.path().join("br-1a2b")).unwrap();
        assert_eq!(traffic(dev, |c| is_card(cards.path(), c)), [100, 20]);
        assert_eq!(clock("104047.42 1649472.02\n"), Some(104_047_420));
        assert_eq!(clock(""), None);
    }

    #[test]
    fn the_news_tell_their_time_and_the_disk_in_its_order() {
        let board = Fake::default().on(
            "df -B1 --output=size,avail,used /",
            &["1B-blocks Avail Used\n 1000 300 600\n"],
        );
        let news = status(&board, None);
        assert_eq!(news["disk"], json!([1000, 300, 600]));
        let (at, up) = (news["at"].as_u64(), news["up"].as_u64());
        assert_eq!(at.map(|at| at / 1000), up);
    }

    #[test]
    fn plain_pardus_tells_its_windows() {
        let all = r#"[{"id":7,"program":"Writer","title":"a"}]"#;
        let board = xfce::tests::open().on(r#"iste {"do":"windows"}"#, &[all, "!no display"]);
        let told = windows(&board);
        assert_eq!(
            (&told["state"], &told["user"]),
            (&json!("open"), &json!("ogretmen"))
        );
        assert_eq!(told["windows"][0]["id"], 7);
        assert_eq!(windows(&board)["windows"], Value::Null);
        assert_eq!(board.called("gdbus"), 0);
    }

    #[test]
    fn the_processors_thermometer_is_chosen() {
        let sys = tempfile::tempdir().unwrap();
        assert_eq!(thermometer(sys.path()), None);
        for (chip, name) in [("hwmon0", "nvme\n"), ("hwmon1", "coretemp\n")] {
            let dir = sys.path().join("hwmon").join(chip);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("name"), name).unwrap();
            fs::write(dir.join("temp1_input"), "41000\n").unwrap();
        }
        let found = thermometer(sys.path()).unwrap();
        assert!(found.ends_with("hwmon1/temp1_input"));
    }

    #[test]
    fn the_tasks_are_told_only_when_they_change() {
        let board = Fake::default().on(
            "tahtapilot-gorev status",
            &["{\"a\":1}", "{\"a\":1}", "{\"a\":2}"],
        );
        let (first, changes) = mpsc::channel();
        let told = RefCell::new(Vec::new());
        let sender = RefCell::new(Some(first));
        let rounds = RefCell::new(0);
        tell(&board, &changes, &|v| {
            told.borrow_mut()
                .push(v["tell"].as_str().unwrap().to_owned());
            if v["tell"] == "status" {
                *rounds.borrow_mut() += 1;
                let last = *rounds.borrow() == 3;
                let _ = sender.borrow().as_ref().map(|s| s.send(()));
                if last {
                    sender.borrow_mut().take();
                }
            }
        });
        let tasks = told.borrow().iter().filter(|t| *t == "tasks").count();
        assert_eq!(tasks, 2);
        assert_eq!(windows(&Fake::default()), json!({"state": "out"}));
        assert_eq!(windows(&Fake::logged_in())["state"], "locked");
    }

    /// Its programs hang, every one.
    struct Hangs(Fake);

    impl Board for Hangs {
        fn run_for(&self, limit: Duration, _: &str, _: &[&str]) -> Result<String, Failure> {
            Real.run_for(limit, "sleep", &["60"])
        }

        fn said_for(&self, limit: Duration, program: &str, args: &[&str]) -> String {
            self.run_for(limit, program, args).unwrap_or_default()
        }

        fn feed(&self, program: &str, args: &[&str], input: &str) -> Answer {
            self.0.feed(program, args, input)
        }

        fn sleep(&self, time: Duration) {
            Real.sleep(time);
        }

        fn panel(
            &self,
            frame: &[u8],
            answers: Option<Duration>,
        ) -> Result<Option<panel::Reply>, Failure> {
            self.0.panel(frame, answers)
        }
    }

    #[test]
    fn a_board_whose_programs_hang_still_tells_every_three_seconds() {
        let (sender, changes) = mpsc::channel();
        // It hangs in a question of the dashboard's as well.
        let asked = thread::spawn(|| Hangs(Fake::default()).run("nmcli", &["device"]));
        let sender = RefCell::new(Some(sender));
        let told = RefCell::new(Vec::new());
        let from = Instant::now();
        tell(&Hangs(Fake::default()), &changes, &|news| {
            assert_eq!(news["tell"], "status");
            assert!(news["data"]["memory"][0].as_u64().unwrap() > 0);
            assert_eq!(news["data"]["desktop"], json!({ "state": "unknown" }));
            told.borrow_mut().push(from.elapsed());
            if told.borrow().len() == 3 {
                sender.borrow_mut().take();
            }
        });
        let told = told.borrow();
        for two in told.windows(2) {
            let between = two[1].as_secs_f64() - two[0].as_secs_f64();
            assert!((2.5..3.5).contains(&between), "{told:?}");
        }
        assert_eq!(asked.join().unwrap().unwrap_err().code, "gecikti");
    }
}
