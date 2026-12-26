//! `cargo arac tahta dogru`: every value of the board beside the same one,
//! read in another way over a connection of its own.

use std::{collections::BTreeMap, fmt::Display, thread, time::Instant};

use serde_json::{Value, json};

use super::{Board, Told, shell};
use crate::{Done, Failure};

/// Its last line is the time in which the processor did nothing, in percent.
const LOAD: &str = "LC_ALL=C vmstat 10 2 | awk 'END { print $15 }'";

const MB: f64 = 1_048_576.0;

type Facts = BTreeMap<String, String>;

struct Row {
    what: String,
    ours: String,
    theirs: String,
    /// How far apart they are, where that is a number.
    by: Option<f64>,
    /// Nothing when this board is too old to tell it.
    right: Option<bool>,
}

#[derive(Default)]
struct Table(Vec<Row>);

impl Table {
    fn put(&mut self, what: &str, ours: impl Display, theirs: impl Display, right: bool) {
        self.0.push(Row {
            what: what.to_owned(),
            ours: ours.to_string(),
            theirs: theirs.to_string(),
            by: None,
            right: Some(right),
        });
    }

    fn by(&mut self, far: f64) {
        if let Some(row) = self.0.last_mut() {
            row.by = Some(far);
        }
    }

    fn same(&mut self, what: &str, ours: impl Display, theirs: impl Display) {
        let (ours, theirs) = (ours.to_string(), theirs.to_string());
        let right = ours == theirs;
        self.put(what, ours, theirs, right);
    }

    fn near(&mut self, what: &str, ours: f64, theirs: f64, most: f64) {
        let right = (ours - theirs).abs() <= most;
        self.put(what, format!("{ours:.1}"), format!("{theirs:.1}"), right);
        self.by((ours - theirs).abs());
    }

    /// Two lists: their length, and what only one of them has.
    fn list(&mut self, what: &str, mut ours: Vec<&str>, theirs: &str) {
        let mut theirs: Vec<&str> = theirs.split_whitespace().collect();
        ours.sort_unstable();
        theirs.sort_unstable();
        let right = ours == theirs;
        let only = |of: &[&str], other: &[&str]| {
            let only: Vec<&str> = of.iter().filter(|x| !other.contains(x)).copied().collect();
            format!("{} {}", of.len(), only.join(" ")).trim().to_owned()
        };
        self.put(what, only(&ours, &theirs), only(&theirs, &ours), right);
    }
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or(f64::NAN)
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("-")
}

fn rows(of: &Value) -> impl Iterator<Item = &Value> {
    of.as_array().into_iter().flatten()
}

/// The one of this name, whatever its kind calls it.
fn named(of: &Value, name: &str) -> Value {
    let is = |one: &&Value| ["name", "user", "path"].iter().any(|k| one[k] == name);
    rows(of).find(is).cloned().unwrap_or_default()
}

fn names(of: &[(String, String)]) -> String {
    let names: Vec<&str> = of.iter().map(|(name, _)| name.as_str()).collect();
    names.join(" ")
}

fn facts(said: &str) -> Facts {
    let all = said.lines().filter_map(|l| l.split_once('\t'));
    all.map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}

pub fn run() -> Done {
    let mut board = Board::open(super::PROGRAM)?;
    let other = thread::spawn(|| (shell(LOAD), Instant::now()));
    board.fresh()?;
    while !other.is_finished() {
        board.fresh()?;
    }
    let (idle, ended) = other.join().map_err(|_| Failure::new("ssh"))?;
    let idle: f64 = idle?.trim().parse()?;
    let mut table = Table::default();
    let ours = load(&board.status, ended).unwrap_or(f64::NAN);
    table.near("İşlemci yükü, 10 sn (%)", ours, 100.0 - idle, 10.0);

    let before = board.fresh()?;
    let facts = facts(&shell(include_str!("truth.sh"))?);
    let after = board.fresh()?;
    let get = |name: &str| facts.get(name).map_or("okunamadı", String::as_str);
    status(&mut table, &before, &after, &get);
    asked(&mut table, &mut board, &facts, &get)?;
    lists(&mut table, &mut board, &facts, &get)?;

    let wide = table.0.iter().map(|r| r.what.chars().count()).max();
    let wide = wide.unwrap_or(0);
    for row in &table.0 {
        let mark = match row.right {
            Some(true) => "✓",
            Some(false) => "✗",
            None => "·",
        };
        let by = row.by.map(|by| format!("  |  fark {by:.1}"));
        let by = by.unwrap_or_default();
        println!(
            "{mark} {:wide$}  {}  |  {}{by}",
            row.what, row.ours, row.theirs
        );
    }
    let count = |right: Option<bool>| table.0.iter().filter(|r| r.right == right).count();
    let (wrong, untold) = (count(Some(false)), count(None));
    println!(
        "{} değer: {wrong} yanlış, {untold} bu sürümde söylenmiyor",
        table.0.len()
    );
    if wrong > 0 {
        return Err(Failure::new(""));
    }
    Ok(())
}

/// The load between the two news nearest to the ten seconds before `ended`.
fn load(told: &[Told], ended: Instant) -> Option<f64> {
    let nearest = |to: f64| {
        let far = |t: &&Told| {
            let before = ended.saturating_duration_since(t.at).as_secs_f64();
            let after = t.at.saturating_duration_since(ended).as_secs_f64();
            (before - after - to).abs()
        };
        told.iter().min_by(|a, b| far(a).total_cmp(&far(b)))
    };
    let cpu = |t: &Told, i: usize| number(&t.said["data"]["cpu"][i]);
    let (first, last) = (nearest(10.0)?, nearest(0.0)?);
    let (all, idle) = (cpu(last, 0) - cpu(first, 0), cpu(last, 1) - cpu(first, 1));
    (all > 0.0).then(|| 100.0 * (1.0 - idle / all))
}

/// The other reading was made between the two news.
fn status<'a>(table: &mut Table, before: &Value, after: &Value, get: &impl Fn(&str) -> &'a str) {
    let part = |name: &str, i: usize| {
        let word = get(name).split_whitespace().nth(i);
        word.and_then(|w| w.parse::<f64>().ok()).unwrap_or(f64::NAN)
    };
    let mut between = |what: &str, at: &str, theirs: f64, slack: f64| {
        let [first, last] = [before, after].map(|s| number(s.pointer(at).unwrap_or(&Value::Null)));
        let right = first.min(last) - slack <= theirs && theirs <= first.max(last) + slack;
        table.put(what, format!("{first}–{last}"), theirs, right);
        let out = (first.min(last) - theirs).max(theirs - first.max(last));
        table.by(out.max(0.0));
        // The first boards that tell their clock tell this as well.
        if at == "/disk/2"
            && before["at"].is_null()
            && let Some(row) = table.0.last_mut()
        {
            row.right = None;
        }
    };
    let whole = part("memory", 0);
    between("Bellek, bütünü (bayt)", "/memory/0", whole, 0.0);
    between(
        "Bellek, boş (bayt)",
        "/memory/1",
        part("memory", 1),
        whole * 0.03,
    );
    let whole = part("disk", 0);
    between("Disk, bütünü (bayt)", "/disk/0", whole, 0.0);
    between(
        "Disk, boş (bayt)",
        "/disk/1",
        part("disk", 2),
        whole * 0.0001,
    );
    let used = part("disk", 1);
    between("Disk, dolu (bayt)", "/disk/2", used, whole * 0.0001);
    between("Sıcaklık (°C)", "/heat", part("heat", 0), 3.0);
    between("Açık kalma (sn)", "/up", part("up", 0), 1.0);
    between("Gelen (bayt)", "/net/0", part("received", 0), 0.0);
    between("Giden (bayt)", "/net/1", part("sent", 0), 0.0);
}

/// Those facts whose name begins with this word, by the rest of it.
fn begun(facts: &Facts, word: &str) -> Vec<(String, String)> {
    let all = facts.iter().filter_map(|(name, value)| {
        let name = name.strip_prefix(word)?.strip_prefix(' ')?;
        Some((name.to_owned(), value.clone()))
    });
    all.collect()
}

fn asked<'a>(
    table: &mut Table,
    board: &mut Board,
    facts: &Facts,
    get: &impl Fn(&str) -> &'a str,
) -> Done {
    let none = Value::Null;
    // First, for the next questions wake services of their own.
    let services = board.ask("services.list", &none)?;
    let those = |part: &str, is: &str| {
        let those = rows(&services).filter(|s| s[part] == is);
        those.map(|s| text(&s["name"])).collect::<Vec<_>>()
    };
    table.list("Çalışan hizmetler", those("sub", "running"), get("running"));
    table.list(
        "Hata veren hizmetler",
        those("active", "failed"),
        get("failed"),
    );

    // The clock again, now: both beside this computer's.
    let system = board.ask("system.get", &none)?;
    let here = jiff::Timestamp::now().as_second();
    let theirs: i64 = shell("date +%s")?.trim().parse()?;
    let there = jiff::Timestamp::now().as_second();
    let ours = system["clock"]["now"].as_i64().unwrap_or(0);
    let drift = |of: i64| {
        if of == 0 {
            "≈0 sn".to_owned()
        } else {
            format!("{of} sn")
        }
    };
    let close = |d: i64| if d.abs() <= 2 { 0 } else { d };
    table.same(
        "Saat, bu bilgisayara göre",
        drift(close(ours - here)),
        drift(close(theirs - there)),
    );
    table.same("Saat dilimi", text(&system["clock"]["zone"]), get("zone"));
    table.same("Tahtanın adı", text(&system["name"]), get("name"));

    let settings = board.ask("settings.get", &none)?;
    let main = rows(&settings["sound"]["outputs"]).find(|d| d["main"] == true);
    table.same(
        "Ses düzeyi (%)",
        &main.unwrap_or(&none)["level"],
        get("volume"),
    );

    let programs = board.ask("programs.list", &none)?;
    let ids = rows(&programs).map(|p| text(&p["id"])).collect();
    table.list("Programlar", ids, get("programs"));

    let timers = board.ask("timers.list", &none)?;
    let on = rows(&timers).filter(|t| t["on"] == true);
    let theirs = begun(facts, "timer");
    table.list(
        "Zamanlanmış görevler",
        on.map(|t| text(&t["name"])).collect(),
        &names(&theirs),
    );
    for (name, times) in &theirs {
        let one = named(&timers, name);
        let ours = [&one["last"], &one["next"]].map(|t| t.as_i64().unwrap_or(0));
        let there = times.split_whitespace().map(|t| t.parse().unwrap_or(-9));
        let there: Vec<i64> = there.collect();
        // Rounded down from a millionth, here or there.
        let near = ours.iter().zip(&there).all(|(o, t)| (o - t).abs() <= 1);
        let right = near && there.len() == ours.len();
        table.put(name, format!("{} {}", ours[0], ours[1]), times, right);
    }

    Ok(())
}

fn lists<'a>(
    table: &mut Table,
    board: &mut Board,
    facts: &Facts,
    get: &impl Fn(&str) -> &'a str,
) -> Done {
    let none = Value::Null;
    let processes = board.ask("proc.list", &none)?;
    let largest = begun(facts, "process");
    table.same("En çok bellek kullananlar", 5, largest.len());
    for (pid, said) in largest {
        let one = rows(&processes["rows"]).find(|p| p["pid"].as_u64() == pid.parse().ok());
        let (rss, name) = said.split_once(' ').unwrap_or_default();
        let theirs = rss.parse::<f64>().unwrap_or(f64::NAN) * 1024.0;
        let ours = number(&one.unwrap_or(&none)["memory"]);
        let what = format!("Bellek: {name} (MB)");
        table.near(&what, ours / MB, theirs / MB, theirs * 0.03 / MB);
    }

    let net = board.ask("net.get", &none)?;
    let cards = rows(&net["devices"])
        .flat_map(|d| rows(&d["address"]).map(|a| format!("{}={}", text(&d["device"]), text(a))));
    let cards: Vec<String> = cards.collect();
    let theirs: Vec<String> = begun(facts, "address")
        .iter()
        .map(|(c, a)| format!("{c}={a}"))
        .collect();
    table.list(
        "Ağ adresleri",
        cards.iter().map(String::as_str).collect(),
        &theirs.join(" "),
    );
    let gateway = rows(&net["devices"]).find_map(|d| d["gateway"].as_str());
    table.same("Ağ geçidi", gateway.unwrap_or("-"), get("gateway"));

    let disks = board.ask("disks.get", &none)?;
    let there = begun(facts, "disk");
    let ours = rows(&disks).map(|d| text(&d["path"])).collect();
    table.list("Diskler", ours, &names(&there));
    for (path, theirs) in there {
        let one = named(&disks, &path);
        let well = u8::from(one["health"]["well"] == true);
        let ours = format!("{} {well} {}", one["size"], one["health"]["hours"]);
        table.same(&format!("{path}: boy, sağlam, saat"), ours, theirs);
    }

    let login = board.ask("login.get", &none)?;
    let there = begun(facts, "account");
    let ours = rows(&login["users"]).map(|u| text(&u["user"])).collect();
    table.list("Hesaplar", ours, &names(&there));
    for (user, said) in there {
        let one = named(&login["users"], &user);
        let state = if one["bare"] == true {
            "NP"
        } else if one["locked"] == true {
            "L"
        } else {
            "P"
        };
        let ours = format!("{state} {}", u8::from(one["admin"] == true));
        table.same(&format!("Hesap {user}: durum, yönetici"), ours, said);
    }

    let updates = board.ask("packages.updates", &none)?;
    // What comes along new is no update of something.
    let waiting = rows(&updates["waiting"]).filter(|u| u["old"].is_string());
    table.list(
        "Bekleyen güncellemeler",
        waiting.map(|u| text(&u["name"])).collect(),
        get("updates"),
    );
    table.same(
        "TahtaPilot sürümü",
        text(&updates["version"]),
        get("version"),
    );

    let today: i64 = get("today").parse()?;
    let with = json!({ "from": today, "to": today + 86_400 });
    let events = board.ask("events.get", &with)?;
    let count = |kind: &str| -> u64 {
        let those = rows(&events["rows"]).filter(|r| r["kind"] == kind);
        those.map(|r| r["count"].as_u64().unwrap_or(1)).sum()
    };
    for (what, kind, name) in [
        ("Bugün: buradan yapılanlar", "remote", "remote"),
        ("Bugün: oturum açma", "login", "logins"),
        ("Bugün: hata veren", "failed", "failures"),
        ("Bugün: takılan aygıt", "plugged", "plugged"),
    ] {
        table.same(what, count(kind), get(name));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_load_is_that_of_the_same_ten_seconds() {
        let from = Instant::now();
        let told = |after: u64, all: u64, idle: u64| Told {
            at: from + Duration::from_secs(after),
            size: 0,
            said: json!({"data": {"cpu": [all, idle]}}),
        };
        let all = [
            told(0, 0, 0),
            told(3, 100, 0),
            told(12, 200, 75),
            told(20, 900, 75),
        ];
        let ours = load(&all, from + Duration::from_secs(13)).unwrap();
        assert!((ours - 25.0).abs() < 0.01, "{ours}");
        assert!(load(&all[..1], from).is_none());
    }

    #[test]
    fn a_list_names_what_only_one_has() {
        let mut table = Table::default();
        table.list("x", vec!["b", "a"], "a b");
        table.list("x", vec!["a", "c"], "a b");
        let [same, other] = table.0.as_slice() else {
            panic!()
        };
        assert_eq!((same.right, other.right), (Some(true), Some(false)));
        assert_eq!((other.ours.as_str(), other.theirs.as_str()), ("2 c", "2 b"));
        // A value that is missing is never right.
        table.near("x", number(&Value::Null), 1.0, 10.0);
        assert_eq!(table.0[2].right, Some(false));
        // Nor is a list that could not be read there.
        table.list("x", Vec::new(), "okunamadı");
        assert_eq!(table.0[3].right, Some(false));
    }

    #[test]
    fn only_what_an_older_board_cannot_tell_is_left_open() {
        let get = |name: &str| match name {
            "disk" => "1000 600 400 60",
            "up" => "9",
            _ => "okunamadı",
        };
        let right = |news: &Value, what: &str| {
            let mut table = Table::default();
            status(&mut table, news, news, &get);
            let row = table.0.iter().find(|r| r.what.starts_with(what));
            row.unwrap().right
        };
        let mut news = json!({"disk": [1000, 400], "up": 5, "heat": 40});
        assert_eq!(right(&news, "Disk, bütünü"), Some(true));
        assert_eq!(right(&news, "Disk, dolu"), None);
        assert_eq!(right(&news, "Açık kalma"), Some(false));
        // Told here, but not read there.
        assert_eq!(right(&news, "Sıcaklık"), Some(false));
        news["at"] = json!(5000);
        assert_eq!(right(&news, "Disk, dolu"), Some(false));
        news["disk"] = json!([1000, 400, 600]);
        assert_eq!(right(&news, "Disk, dolu"), Some(true));
    }
}
