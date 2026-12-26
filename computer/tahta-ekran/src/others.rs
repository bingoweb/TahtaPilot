//! Questions to boards this window is not for: a connection of its own for
//! each board, closed when the answers are here.

use std::{
    io::{self, BufRead as _, BufReader, Write as _},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{
    agent,
    boards::{Board, Boards, Refused},
    link, log,
};

/// One that does not answer must not hold the others' answer back.
const ANSWERS_WITHIN: Duration = Duration::from_secs(60);
/// Before the number of each question.
const OWN: &str = "pc-soru-";

/// What the page is given of a board, and the question that brings it.
const LOOK: [(&str, &str); 3] = [
    ("health", "health.get"),
    ("updates", "packages.updates"),
    ("disks", "disks.get"),
];

/// What the page may have done on other boards. Nothing else is passed on.
const PASSED: [&str; 15] = [
    "show.message",
    "show.page",
    "scene.get",
    "scene.run",
    "scene.set",
    "tasks.get",
    "tasks.set",
    "web.get",
    "web.set",
    "packages.store",
    "packages.install",
    "packages.upgrade",
    "packages.seen",
    "power.lock",
    "power.off",
];
/// A scene has up to twenty steps, and waits up to a minute at each; one more
/// for the way there.
const SCENE_WITHIN: Duration = Duration::from_mins(21);

/// The board waits up to a minute and a half for the shop's list, and then for
/// what it says about each program, a minute; the way there comes on top.
const STORE_WITHIN: Duration = Duration::from_secs(170);

/// Why there is no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failed {
    /// The board was asked and said no: its code and detail.
    Refused(String, String),
    /// It was not reached, and asked nothing; for the log.
    Unreached(String),
    /// It was asked and then lost: it may have done what it was asked.
    Lost(String),
    /// It did not answer in time, and may have done it too; for the log.
    Late(String),
}

pub type Answer = Result<Value, Failed>;

/// What came over one connection.
#[derive(Debug, Default)]
struct Heard {
    /// The newest state the board told by itself.
    status: Option<Value>,
    /// How many it told.
    told: usize,
    /// One for each question.
    answers: Vec<Option<Answer>>,
    /// Why some of it is missing.
    why: String,
    /// The questions were sent.
    asked: bool,
    /// The time was up.
    late: bool,
}

impl Heard {
    /// Why a question has no answer.
    fn unanswered(self) -> Failed {
        if !self.asked {
            Failed::Unreached(self.why)
        } else if self.late {
            Failed::Late(self.why)
        } else {
            Failed::Lost(self.why)
        }
    }

    fn whole(&self, status: bool) -> bool {
        (self.settled() || !status) && self.answers.iter().all(Option::is_some)
    }

    /// A Windows board tells its first state before it has looked who is
    /// there: open, without windows. The next one is true.
    fn settled(&self) -> bool {
        self.status.as_ref().is_some_and(|status| {
            let desktop = &status["desktop"];
            self.told > 1 || desktop["state"] != "open" || !desktop["windows"].is_null()
        })
    }

    fn take(&mut self, mut said: Value) {
        if said["tell"] == "status" {
            self.status = Some(said["data"].take());
            self.told += 1;
            return;
        }
        let number = said["id"].as_str().and_then(|id| id.strip_prefix(OWN));
        let number = number.and_then(|n| n.parse::<usize>().ok());
        if let Some(place) = number.and_then(|n| self.answers.get_mut(n)) {
            *place = Some(answer(&mut said));
        }
    }
}

fn answer(said: &mut Value) -> Answer {
    if said["error"].is_null() {
        return Ok(said["ok"].take());
    }
    let text = |of: &Value| of.as_str().map_or_else(|| of.to_string(), str::to_owned);
    Err(Failed::Refused(text(&said["error"]), text(&said["detail"])))
}

fn command(ssh: &[String], board: &Board, boards: &Boards) -> Vec<String> {
    let mut command = boards.reach(ssh, board);
    command.push(agent::PROGRAM.to_owned());
    command
}

/// One question to a board.
pub fn ask(ssh: &[String], board: &Board, boards: &Boards, what: &str, with: &Value) -> Answer {
    let command = command(ssh, board, boards);
    one(&command, what, with, ANSWERS_WITHIN)
}

fn one(command: &[String], what: &str, with: &Value, limit: Duration) -> Answer {
    let mut heard = exchange(command, &[(what, with)], false, limit);
    let answer = heard.answers.pop().flatten();
    answer.unwrap_or_else(|| Err(heard.unanswered()))
}

/// Passes one request of the page to another board and gives back its answer,
/// or its refusal as it is: a code and its detail.
pub fn pass(
    ssh: &[String],
    boards: &Boards,
    id: &str,
    what: &str,
    with: &Value,
) -> Result<Value, (String, String)> {
    if !PASSED.contains(&what) {
        return Err(("bilinmiyor".to_owned(), what.to_owned()));
    }
    let unreached = || ("tahta-ulasilmadi".to_owned(), String::new());
    let board = boards.choose(Some(id)).ok_or_else(unreached)?;
    let command = command(ssh, &board, boards);
    pass_with(&board.name, &command, what, with, within(what))
}

fn within(what: &str) -> Duration {
    match what {
        "scene.run" => SCENE_WITHIN,
        "packages.store" => STORE_WITHIN,
        _ => ANSWERS_WITHIN,
    }
}

fn pass_with(
    board: &str,
    command: &[String],
    what: &str,
    with: &Value,
    limit: Duration,
) -> Result<Value, (String, String)> {
    one(command, what, with, limit).map_err(|failed| {
        let (code, why) = match failed {
            Failed::Refused(code, detail) => return (code, detail),
            Failed::Late(why) => ("gecikti", why),
            Failed::Lost(why) => ("kesildi", why),
            Failed::Unreached(why) => ("tahta-ulasilmadi", why),
        };
        log::write(&format!("{board} did not answer {what}: {why}"));
        (code.to_owned(), String::new())
    })
}

/// How a board is: its state and the answers to `LOOK`, `null` for what it
/// did not give.
pub fn look(ssh: &[String], boards: &Boards, id: &str) -> Result<Value, Refused> {
    let unreached = || ("tahta-ulasilmadi", String::new());
    let board = boards.choose(Some(id)).ok_or_else(unreached)?;
    let command = command(ssh, &board, boards);
    look_with(&board.name, &command, ANSWERS_WITHIN).map_err(|why| {
        log::write(&format!("{} was not reached: {why}", board.name));
        unreached()
    })
}

fn look_with(board: &str, command: &[String], limit: Duration) -> Result<Value, String> {
    let nothing = json!({});
    let questions = LOOK.map(|(_, what)| (what, &nothing));
    let heard = exchange(command, &questions, true, limit);
    if heard.status.is_none() && heard.answers.iter().all(Option::is_none) {
        return Err(heard.why);
    }
    let mut out = json!({ "status": heard.status, "health": null, "updates": null, "disks": null });
    for ((name, what), answer) in LOOK.into_iter().zip(heard.answers) {
        let missing = match answer {
            Some(Ok(found)) => {
                out[name] = found;
                continue;
            }
            // An older board, or a Windows one, does not know every question.
            Some(Err(Failed::Refused(code, _)))
                if ["bilinmiyor", "desteklenmiyor"].contains(&code.as_str()) =>
            {
                continue;
            }
            Some(Err(why)) => format!("{why:?}"),
            None => heard.why.clone(),
        };
        log::write(&format!("{board} did not answer {what}: {missing}"));
    }
    Ok(out)
}

/// Asks everything at once over one connection and waits until all of it is
/// answered, with `status` also until the board has told its state.
fn exchange(
    command: &[String],
    questions: &[(&str, &Value)],
    status: bool,
    limit: Duration,
) -> Heard {
    let mut heard = Heard {
        answers: vec![None; questions.len()],
        ..Heard::default()
    };
    let until = Instant::now() + limit;
    let mut child = match link::start(command) {
        Ok(child) => child,
        Err(e) => {
            heard.why = e.to_string();
            return heard;
        }
    };
    let (to, from) = (child.stdin.take(), child.stdout.take());
    let errors = child.stderr.take().map(link::Said::listen);
    let (tell, told) = mpsc::channel();
    if let Some(from) = from {
        thread::spawn(move || {
            for line in BufReader::new(from).lines().map_while(Result::ok) {
                let said = serde_json::from_str::<Value>(&line).unwrap_or_default();
                if tell.send(said).is_err() {
                    return;
                }
            }
        });
    } else {
        drop(tell);
    }
    // Kept until the answers are here: its end would be the end of the
    // board's program too.
    let mut to = to;
    let mut write = || -> io::Result<()> {
        let Some(to) = &mut to else { return Ok(()) };
        for (n, (what, with)) in questions.iter().enumerate() {
            let id = format!("{OWN}{n}");
            writeln!(to, "{}", json!({ "id": id, "do": what, "with": with }))?;
        }
        Ok(())
    };
    // What only looks is asked at once. Anything else waits for the board's
    // first word: when it is not reached, nothing was done there.
    if status {
        heard.asked = true;
        let _ = write();
    }
    let mut ended = None;
    while !heard.whole(status) {
        match told.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(said) => {
                if !heard.asked && said.is_object() {
                    heard.asked = true;
                    let _ = write();
                }
                heard.take(said);
            }
            Err(e) => {
                ended = Some(e);
                break;
            }
        }
    }
    drop(to);
    let _ = child.kill();
    let _ = child.wait();
    if let Some(e) = ended {
        // Why `ssh` ended, when it did.
        let said = errors.map_or_else(String::new, |e| e.all());
        heard.why = format!("{e} {said}");
        heard.late = e == mpsc::RecvTimeoutError::Timeout;
    }
    heard
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(25);

    /// A program that reads `questions` lines, says `lines` and stays.
    fn stand_in(questions: usize, lines: &[String]) -> Vec<String> {
        program(questions, lines, 30)
    }

    /// It tells how it is, reads one question, says `lines` and stays.
    fn board(lines: &[String], stays: u32) -> Vec<String> {
        greets(&[status(1)], 1, lines, stays)
    }

    fn program(questions: usize, lines: &[String], stays: u32) -> Vec<String> {
        greets(&[], questions, lines, stays)
    }

    fn greets(first: &[String], questions: usize, lines: &[String], stays: u32) -> Vec<String> {
        let say = |lines: &[String], echo: &str| {
            let said: Vec<_> = lines.iter().map(|l| format!("{echo}'{l}'; ")).collect();
            said.concat()
        };
        if cfg!(windows) {
            let (first, said) = (say(first, ""), say(lines, ""));
            let run = format!(
                "{first}1..{questions} | % {{ $null = [Console]::In.ReadLine() }}; {said}Start-Sleep {stays}"
            );
            ["powershell", "-NoProfile", "-Command", &run]
                .map(str::to_owned)
                .into()
        } else {
            let read = "read -r l; ".repeat(questions);
            let (first, said) = (say(first, "echo "), say(lines, "echo "));
            [
                "sh",
                "-c",
                &format!("{first}{read}{said}exec sleep {stays}"),
            ]
            .map(str::to_owned)
            .into()
        }
    }

    /// It says why and ends, as `ssh` does when it cannot connect.
    fn gone() -> Vec<String> {
        if cfg!(windows) {
            ["cmd", "/c", "echo reddedildi 1>&2"]
        } else {
            ["sh", "-c", "echo reddedildi >&2"]
        }
        .map(str::to_owned)
        .into()
    }

    fn said(number: usize, ok: &Value) -> String {
        json!({ "id": format!("{OWN}{number}"), "ok": ok }).to_string()
    }

    fn status(up: u32) -> String {
        json!({ "tell": "status", "data": { "up": up } }).to_string()
    }

    #[test]
    fn the_answer_is_picked_out_of_what_the_board_tells() {
        let ask = |answer: &str| {
            let command = board(&[status(1), answer.to_owned()], 30);
            one(&command, "wake.send", &Value::Null, LONG)
        };
        assert_eq!(ask(&said(0, &json!(1))), Ok(json!(1)));
        let refused = json!({ "id": format!("{OWN}0"), "error": "uyandir-ag", "detail": "eth0" });
        let no = Failed::Refused("uyandir-ag".into(), "eth0".into());
        assert_eq!(ask(&refused.to_string()), Err(no));
        // What `ssh` says when it cannot connect is not lost.
        let Err(Failed::Unreached(why)) = one(&gone(), "wake.send", &Value::Null, LONG) else {
            panic!("it was not reached");
        };
        assert!(why.contains("reddedildi"));
    }

    #[test]
    fn only_what_is_on_the_list_is_passed_on() {
        // It would be found out by the program it starts: there is none.
        let ssh = ["yok-boyle-program".to_owned()];
        let id = "a".repeat(64);
        let boards = Boards::of(vec![Board {
            id: id.clone(),
            name: "3-B".into(),
            host: None,
            cards: Vec::new(),
        }]);
        let ask = |what: &str| pass(&ssh, &boards, &id, what, &json!({})).unwrap_err();
        for what in ["power.restart", "users.password", "term.open", ""] {
            assert_eq!(ask(what), ("bilinmiyor".to_owned(), what.to_owned()));
        }
        for what in PASSED {
            assert_eq!(ask(what).0, "tahta-ulasilmadi");
        }
    }

    #[test]
    fn only_long_work_is_waited_for_longer() {
        let of = ["scene.run", "packages.store", "packages.install"];
        let of = of.map(|what| within(what).as_secs());
        assert_eq!(of, [1260, 170, ANSWERS_WITHIN.as_secs()]);
    }

    #[test]
    fn a_board_that_is_lost_or_late_may_have_done_it() {
        let code = |command: &[String]| {
            let answer = pass_with("3-B", command, "scene.run", &json!({}), LONG);
            answer.unwrap_err().0
        };
        // It takes the question and is gone before the answer.
        assert_eq!(code(&board(&[], 0)), "kesildi");
        assert_eq!(code(&gone()), "tahta-ulasilmadi");
        // One that never said a word was asked nothing, however long it took.
        let ended = |asked, late| {
            let heard = Heard {
                asked,
                late,
                ..Heard::default()
            };
            heard.unanswered()
        };
        let why = String::new;
        assert_eq!(ended(true, true), Failed::Late(why()));
        assert_eq!(ended(true, false), Failed::Lost(why()));
        assert_eq!(ended(false, true), Failed::Unreached(why()));
        assert!(within("scene.run") > Duration::from_mins(20));
        assert_eq!(within("power.off"), Duration::from_mins(1));
    }

    #[test]
    fn a_refusal_arrives_whole() {
        let id = "a".repeat(64);
        let boards = Boards::of(vec![Board {
            id: id.clone(),
            name: "3-B".into(),
            host: None,
            cards: Vec::new(),
        }]);
        let no = json!({ "id": format!("{OWN}0"), "error": "program", "detail": "xournalpp" });
        // What `ssh` is given after its own options does not matter to it.
        let mut ssh = board(&[no.to_string()], 30);
        if cfg!(windows) {
            let run = ssh.pop().unwrap();
            ssh.push(format!("& {{ {run} }}"));
        }
        let said = pass(&ssh, &boards, &id, "show.page", &json!({}));
        assert_eq!(said, Err(("program".to_owned(), "xournalpp".to_owned())));
    }

    #[test]
    fn three_questions_are_answered_in_any_order() {
        let (health, updates, disks) =
            (json!({ "failed": [] }), json!({ "waiting": [] }), json!([]));
        let all = [
            said(2, &disks),
            said(0, &health),
            status(1),
            status(2),
            said(1, &updates),
        ];
        let looked = look_with("a", &stand_in(3, &all), LONG).unwrap();
        let status = json!({ "up": 2 });
        let whole =
            json!({ "status": status, "health": health, "updates": updates, "disks": disks });
        assert_eq!(looked, whole);
    }

    #[test]
    fn what_a_board_does_not_answer_is_null() {
        let some = [said(0, &json!(1)), said(2, &json!(3)), status(1)];
        let looked = look_with("a", &program(3, &some, 0), LONG).unwrap();
        assert_eq!(looked["updates"], Value::Null);
        assert_eq!(
            (&looked["health"], &looked["disks"]),
            (&json!(1), &json!(3))
        );
        // Nor is a refusal the page's: an older board does not know the question.
        let old = json!({ "id": format!("{OWN}1"), "error": "bilinmiyor", "detail": "" });
        let all = [
            said(0, &json!(1)),
            old.to_string(),
            said(2, &json!(3)),
            status(1),
        ];
        let looked = look_with("a", &stand_in(3, &all), LONG).unwrap();
        assert_eq!(looked["updates"], Value::Null);
    }

    #[test]
    fn the_first_state_of_a_windows_board_is_not_believed() {
        let state = |desktop: &Value| json!({ "tell": "status", "data": { "desktop": desktop } });
        let mut heard = Heard::default();
        heard.take(state(&json!({ "state": "open", "windows": null })));
        assert!(!heard.whole(true));
        heard.take(state(&json!({ "state": "out", "windows": null })));
        assert!(heard.whole(true));
        assert_eq!(heard.status.unwrap()["desktop"]["state"], "out");
        // It may stay so: that is not waited for without an end.
        let mut heard = Heard::default();
        for _ in 0..2 {
            heard.take(state(&json!({ "state": "open", "windows": null })));
        }
        assert!(heard.whole(true));
    }

    #[test]
    fn a_board_that_is_not_reached_is_no_answer() {
        assert!(
            look_with("a", &gone(), LONG)
                .unwrap_err()
                .contains("reddedildi")
        );
        let boards = Boards::of(Vec::new());
        let unknown = look(&["yok".to_owned()], &boards, &"a".repeat(64));
        assert_eq!(unknown.unwrap_err().0, "tahta-ulasilmadi");
    }
}
