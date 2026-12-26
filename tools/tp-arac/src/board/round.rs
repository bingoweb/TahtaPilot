//! `cargo arac tahta tur evet`: changes that leave nothing behind, over the
//! way the computer program takes. Only when nobody uses the board, and only
//! after its owner has said yes to this one run.

use jiff::civil::Time;
use serde_json::{Value, json};

use super::{Board, PROGRAM, shell};
use crate::{Done, Failure};

const FOLDER: &str = "tahtapilot-deneme-";
const TEXT: &str = "Deneme: ığüşöç İĞÜŞÖÇ\nİkinci satır\n";
/// A timer that is started again may run its task at once, some hours long.
const BEFORE: i64 = 15;
const AFTER: i64 = 6 * 60;

/// Why the board is not free, if it is not.
fn used(status: &Value) -> Option<&'static str> {
    if !status["job"].is_null()
        && !matches!(status["job"]["state"].as_str(), Some("done" | "failed"))
    {
        return Some("tahtada bir kurulum sürüyor");
    }
    let desktop = &status["desktop"];
    match desktop["state"].as_str() {
        Some("locked") => None,
        // Also said when the board could not tell.
        Some("out") => Some("tahtada oturum kapalı"),
        Some("open") => match desktop["windows"].as_array() {
            Some(all) if all.is_empty() => None,
            Some(_) => Some("tahtada açık pencere var"),
            None => Some("tahtadaki pencereler okunamadı"),
        },
        _ => Some("tahtanın durumu okunamadı"),
    }
}

/// Whether saving the tasks now could start one of them.
fn near(tasks: &Value, now: Time) -> bool {
    let minutes = |t: Time| i64::from(t.hour()) * 60 + i64::from(t.minute());
    let running = tasks["running"]
        .as_array()
        .is_none_or(|all| !all.is_empty());
    running
        || ["clean", "prepare", "off"].iter().any(|name| {
            let task = &tasks["settings"][name];
            if task["on"] == false {
                return false;
            }
            let Some(at) = task["at"].as_str().and_then(|at| at.parse::<Time>().ok()) else {
                return true;
            };
            let since = minutes(now) - minutes(at);
            // Also over midnight.
            [since, since + 24 * 60, since - 24 * 60]
                .iter()
                .any(|since| (-BEFORE..=AFTER).contains(since))
        })
}

/// The settings of the tasks without the moment they were saved.
fn tasks(of: &Value) -> Value {
    let mut settings = of["settings"].clone();
    if let Some(all) = settings.as_object_mut() {
        all.remove("changed");
    }
    settings
}

#[derive(Default)]
struct Round {
    wrong: usize,
    skipped: usize,
}

impl Round {
    fn tell(&mut self, what: &str, came: Result<bool, Failure>) -> bool {
        let (mark, more) = match came {
            Ok(true) => ("✓", String::new()),
            Ok(false) => ("✗", ": okunan değer başka".to_owned()),
            Err(e) => ("✗", format!(": {}", e.text)),
        };
        println!("{mark} {what}{more}");
        self.wrong += usize::from(mark != "✓");
        mark == "✓"
    }

    fn skip(&mut self, what: &str, why: &str) {
        println!("– {what}: denenmedi, {why}");
        self.skipped += 1;
    }

    fn end(&self) -> Result<String, Failure> {
        if self.wrong > 0 {
            return Err(Failure::new(format!("{} adım başarısız.", self.wrong)));
        }
        Ok(match self.skipped {
            0 => "Hepsi geçti.".to_owned(),
            n => format!("Denenenler geçti, {n} adım denenmedi."),
        })
    }
}

fn free(board: &mut Board) -> Done {
    match used(&board.fresh()?) {
        Some(why) => Err(Failure::new(format!("Deneme yapılmadı: {why}."))),
        None => Ok(()),
    }
}

/// Set to what it is now: read and written with nothing in between, so that
/// nobody's change is undone. `own` finds the request in the settings, and
/// what has to stay as it was.
fn again(
    board: &mut Board,
    round: &mut Round,
    what: &str,
    own: fn(&Value) -> Option<(&'static str, Value, Value)>,
) -> Done {
    free(board)?;
    let before = board.ask("settings.get", &json!({}))?;
    let Some((request, with, was)) = own(&before) else {
        round.skip(
            what,
            "tahta bu değeri söylemiyor ya da değer sınırların dışında",
        );
        return Ok(());
    };
    let came = board.ask(request, &with).and_then(|_| {
        let now = board.ask("settings.get", &json!({}))?;
        Ok(own(&now).is_some_and(|now| now.2 == was))
    });
    round.tell(what, came);
    Ok(())
}

fn within(level: &Value, least: u64) -> bool {
    level.as_u64().is_some_and(|l| (least..=100).contains(&l))
}

/// The loudspeaker in use.
fn sound(settings: &Value) -> Option<(&'static str, Value, Value)> {
    let all = settings["sound"]["outputs"].as_array()?;
    let one = all.iter().find(|o| o["main"] == true)?;
    let with = json!({ "kind": "output", "id": one["id"], "level": one["level"] });
    within(&one["level"], 0).then(|| ("sound.set", with, one.clone()))
}

fn light(settings: &Value) -> Option<(&'static str, Value, Value)> {
    let panel = &settings["panel"];
    let with = json!({ "part": "brightness", "level": panel["brightness"] });
    // The board refuses a screen that is almost dark.
    within(&panel["brightness"], 5).then(|| ("panel.set", with, panel.clone()))
}

fn profile(settings: &Value) -> Option<(&'static str, Value, Value)> {
    let profile = &settings["profile"];
    let with = json!({ "name": profile["now"] });
    let known = profile["now"].is_string();
    known.then(|| ("power.profile", with, profile.clone()))
}

fn settings(board: &mut Board, round: &mut Round) -> Done {
    again(board, round, "Ses düzeyi", sound)?;
    again(board, round, "Ekran parlaklığı", light)?;
    again(board, round, "Güç ayarı", profile)?;

    free(board)?;
    let was = board.ask("scene.get", &json!({}))?;
    let came = board
        .ask("scene.set", &json!({ "was": was, "scenes": was }))
        .and_then(|_| Ok(board.ask("scene.get", &json!({}))? == was));
    round.tell("Senaryolar", came);

    // The board's own clock starts them.
    let clock = shell("date +%H:%M")?.trim().parse()?;
    free(board)?;
    let was = board.ask("tasks.get", &json!({}))?;
    if let Some(why) = kept_back(&was, clock) {
        round.skip("Otomatik görevler", why);
        return Ok(());
    }
    let came = board
        .ask("tasks.set", &json!({ "settings": was["settings"] }))
        .and_then(|_| {
            let now = board.ask("tasks.get", &json!({}))?;
            let quiet = now["running"].as_array().is_some_and(Vec::is_empty);
            Ok(quiet && tasks(&now) == tasks(&was))
        });
    round.tell("Otomatik görevler", came);
    Ok(())
}

/// Why the tasks are not saved, if they are not.
fn kept_back(all: &Value, now: Time) -> Option<&'static str> {
    // Without a moment these are the defaults: saving would make them real.
    if all["settings"]["changed"].as_i64().unwrap_or(0) <= 0 {
        return Some("bu tahtada hiç kaydedilmemiş, kaydetmek yeni ayar oluştururdu");
    }
    near(all, now).then_some("bir görevin saati yakın")
}

impl Board {
    fn names(&mut self, path: &str) -> Result<Vec<String>, Failure> {
        let said = self.ask("files.list", &json!({ "path": path }))?;
        let rows = said["rows"].as_array().into_iter().flatten();
        let mut names: Vec<_> = rows
            .filter_map(|r| r["name"].as_str().map(str::to_owned))
            .collect();
        names.sort_unstable();
        Ok(names)
    }

    fn text(&mut self, path: &str) -> Result<Value, Failure> {
        self.ask("files.text", &json!({ "path": path }))
    }
}

/// Every step stands on the one before; the first that fails ends it.
fn files(board: &mut Board, round: &mut Round, at: &str) -> Result<bool, Failure> {
    let (one, two) = (format!("{at}/bir.txt"), format!("{at}/iki.txt"));
    let new = board.ask(
        "files.new-file",
        &json!({ "path": at, "name": "bir.txt", "system": false }),
    )?;
    if !round.tell(
        "Dosya: oluşturma",
        Ok(new == "bir.txt" && board.names(at)? == ["bir.txt"]),
    ) {
        return Ok(false);
    }
    let stamp = board.text(&one)?["stamp"].clone();
    let with = json!({ "path": one, "text": TEXT, "stamp": stamp, "system": false });
    board.ask("files.write", &with)?;
    if !round.tell(
        "Dosya: yazma ve okuma",
        Ok(board.text(&one)?["text"] == TEXT),
    ) {
        return Ok(false);
    }
    board.ask(
        "files.rename",
        &json!({ "path": one, "name": "iki.txt", "system": false }),
    )?;
    if !round.tell(
        "Dosya: yeniden adlandırma",
        Ok(board.names(at)? == ["iki.txt"]),
    ) {
        return Ok(false);
    }
    let sub = board.ask(
        "files.new",
        &json!({ "path": at, "name": "alt", "system": false }),
    )?;
    let into = format!("{at}/alt");
    let done = board.ask(
        "files.copy",
        &json!({ "paths": [two], "to": into, "system": false }),
    )?;
    let copy = format!("{into}/iki.txt");
    let same = sub == "alt" && done["done"] == 1 && board.text(&copy)?["text"] == TEXT;
    if !round.tell("Dosya: kopyalama", Ok(same)) {
        return Ok(false);
    }
    let size = board.ask("files.size", &json!({ "paths": [two] }))?;
    if !round.tell("Dosya: boyut ölçme", Ok(size == TEXT.len())) {
        return Ok(false);
    }
    let packed = board.ask("files.pack", &json!({ "paths": [into], "system": false }))?;
    let there = packed == "alt.zip" && board.names(at)?.contains(&"alt.zip".to_owned());
    if !round.tell("Dosya: paketleme", Ok(there)) {
        return Ok(false);
    }
    let out = board.ask(
        "files.unpack",
        &json!({ "path": format!("{at}/alt.zip"), "system": false }),
    )?;
    let out = out.as_str().unwrap_or_default().to_owned();
    // The folder that was packed may stand in one of its own.
    let mut found = false;
    for path in [
        format!("{at}/{out}/iki.txt"),
        format!("{at}/{out}/alt/iki.txt"),
    ] {
        found = found || board.text(&path).is_ok_and(|t| t["text"] == TEXT);
    }
    Ok(round.tell(
        "Dosya: paketi açma",
        Ok(!out.is_empty() && out != "alt" && found),
    ))
}

/// Whether the folder was made as asked: only then may it be deleted.
fn ours(made: &Value, name: &str) -> bool {
    let number = name.strip_prefix(FOLDER).unwrap_or_default();
    *made == name && !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
}

pub fn run(yes: bool) -> Done {
    if !yes {
        return Err(Failure::new(
            "Bu komut gerçek tahtada iz bırakmayan değişiklikler yapar. Tahtanın sahibi bu koşuya evet dediyse: cargo arac tahta tur evet",
        ));
    }
    let mut board = Board::open(PROGRAM)?;
    let mut round = Round::default();
    // Somebody came: then nothing more is done, the files neither.
    settings(&mut board, &mut round)?;
    free(&mut board)?;

    let name = format!("{FOLDER}{}", jiff::Timestamp::now().as_second());
    println!("Deneme klasörü: /tmp/{name}");
    let with = json!({ "path": "/tmp", "name": name, "system": false });
    let made = board.ask("files.new", &with)?;
    if !ours(&made, &name) {
        // Another one may have had the name: neither is touched.
        return Err(Failure::new(format!(
            "/tmp içinde klasör başka adla açıldı: {made}. Silinmedi."
        )));
    }
    if let Err(e) = files(&mut board, &mut round, &format!("/tmp/{name}")) {
        round.tell("Dosyalar", Err(e));
    }
    // Also after a failure.
    let gone = shell(&format!(
        "rm -rf -- /tmp/{name}; test ! -e /tmp/{name} && echo yok"
    ));
    round.tell(
        "Deneme klasörü silindi",
        gone.map(|said| said.trim() == "yok"),
    );
    println!("{}", round.end()?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_board_nobody_uses_is_changed() {
        let desk = |desktop: Value| used(&json!({ "job": null, "desktop": desktop }));
        assert_eq!(desk(json!({ "state": "locked" })), None);
        assert_eq!(desk(json!({ "state": "open", "windows": [] })), None);
        for busy in [
            json!({ "state": "open", "windows": [{ "id": 1 }] }),
            json!({ "state": "open", "windows": null }),
            json!({ "state": "out" }),
            json!({ "state": "unknown" }),
            Value::Null,
        ] {
            assert!(desk(busy.clone()).is_some(), "{busy}");
        }
        let job = json!({ "job": { "state": "running" }, "desktop": { "state": "locked" } });
        assert!(used(&job).is_some());
    }

    #[test]
    fn tasks_are_not_saved_near_their_time() {
        let at = |on: bool, at: &str| {
            json!({ "running": [], "settings": {
                "clean": { "on": false, "at": "02:00" },
                "prepare": { "on": on, "at": at }, "off": { "on": false, "at": "18:00" },
            } })
        };
        let now = |text: &str| text.parse::<Time>().unwrap();
        assert!(!near(&at(true, "08:10"), now("20:40")));
        assert!(!near(&at(false, "08:10"), now("08:10")));
        for time in ["07:56", "08:10", "11:00", "14:10"] {
            assert!(near(&at(true, "08:10"), now(time)), "{time}");
        }
        assert!(near(&at(true, "00:05"), now("23:55")));
        assert!(near(&at(true, "23:00"), now("01:00")));
        assert!(near(&at(true, "?"), now("12:00")));
        let running = json!({ "running": ["clean"], "settings": {} });
        assert!(near(&running, now("12:00")));
    }

    #[test]
    fn only_our_own_folder_is_deleted() {
        let name = "tahtapilot-deneme-1798306286";
        assert!(ours(&json!(name), name));
        // One of that name was there already.
        assert!(!ours(&json!("tahtapilot-deneme-1798306286 (2)"), name));
        assert!(!ours(&Value::Null, name));
        for name in [
            "",
            "tahtapilot-deneme-",
            "tahtapilot-deneme-1/..",
            "tahtapilot-deneme-1 x",
        ] {
            assert!(!ours(&json!(name), name), "{name}");
        }
    }

    #[test]
    fn defaults_are_not_made_real() {
        let noon = "12:00".parse().unwrap();
        let all = |changed: Value| {
            json!({ "running": [], "settings": { "changed": changed,
            "clean": { "on": true, "at": "02:00" }, "prepare": { "on": false }, "off": { "on": false } } })
        };
        assert!(kept_back(&all(json!(0)), noon).is_some());
        assert!(kept_back(&all(Value::Null), noon).is_some());
        assert_eq!(kept_back(&all(json!(1_797_700_000)), noon), None);
        assert!(kept_back(&all(json!(1_797_700_000)), "02:01".parse().unwrap()).is_some());
    }

    #[test]
    fn what_was_not_tried_is_said() {
        let end = |wrong, skipped| Round { wrong, skipped }.end().map_err(|e| e.text);
        assert_eq!(end(0, 0).unwrap(), "Hepsi geçti.");
        assert!(end(0, 2).unwrap().contains("2 adım denenmedi"));
        assert!(end(1, 0).is_err());
    }

    #[test]
    fn only_values_the_board_takes_are_sent() {
        let of = |level: u64| {
            json!({ "panel": { "brightness": level },
            "sound": { "outputs": [{ "id": "hdmi", "main": true, "level": level, "muted": true }] } })
        };
        assert_eq!(
            sound(&of(40)).unwrap().1,
            json!({ "kind": "output", "id": "hdmi", "level": 40 })
        );
        assert!(sound(&of(120)).is_none() && light(&of(120)).is_none());
        assert!(sound(&of(0)).is_some() && light(&of(4)).is_none());
        assert!(profile(&Value::Null).is_none() && sound(&Value::Null).is_none());
    }

    #[test]
    fn the_moment_of_saving_does_not_count() {
        let one = json!({ "settings": { "clean": { "on": true }, "changed": 1 } });
        let two = json!({ "settings": { "clean": { "on": true }, "changed": 2 } });
        assert_eq!(tasks(&one), tasks(&two));
        let other = json!({ "settings": { "clean": { "on": false }, "changed": 1 } });
        assert_ne!(tasks(&one), tasks(&other));
    }
}
