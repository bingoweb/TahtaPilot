//! `cargo arac tahta hiz`: how long the board needs for every question that
//! changes nothing, with and without the way there and back.

use std::{
    collections::HashMap,
    fs,
    time::{Duration, Instant},
};

use serde_json::{Map, Value, json};

use super::{Board, shell};
use crate::{Done, Failure};

/// Every request, by name; the board's tests hold it true.
const REQUESTS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../contracts/yonetim-istekler.json"
);
/// What a start asks at the same time.
const START: [&str; 6] = [
    "settings.get",
    "programs.list",
    "health.get",
    "disks.get",
    "scene.get",
    "packages.updates",
];
const TIMES: usize = 5;
const MINUTE: Duration = Duration::from_secs(60);
/// For the board's own work, in milliseconds: the middle one, the worst one.
const MOST: (f64, f64) = (200.0, 400.0);
/// Between two news, in milliseconds.
const RHYTHM: f64 = 3200.0;
/// Of one processor, in percent.
const LOAD: f64 = 2.0;

fn requests() -> Result<Map<String, Value>, Failure> {
    Ok(serde_json::from_slice(&fs::read(REQUESTS)?)?)
}

/// The names that are asked here, of those that change nothing.
fn questions(all: &Map<String, Value>) -> Vec<&str> {
    let asked = |(name, of): &(&String, &Value)| {
        let quiet = of["changes"] == false;
        let here = of["by"]
            .as_array()
            .is_some_and(|by| by.contains(&json!("pardus")));
        let kind = name.ends_with(".get") || name.ends_with(".list");
        let more = ["logs.read", "packages.updates", "packages.history"].contains(&name.as_str());
        quiet && here && (kind || more)
    };
    all.iter()
        .filter(asked)
        .map(|(name, _)| name.as_str())
        .collect()
}

/// The middle and the largest one.
fn middle(of: &[f64]) -> (f64, f64) {
    let mut of = of.to_vec();
    of.sort_unstable_by(f64::total_cmp);
    match of.last() {
        Some(last) => (of[of.len() / 2], *last),
        None => (f64::NAN, f64::NAN),
    }
}

/// What was not measured is not fast.
fn slow(mid: f64, most: f64) -> bool {
    !(mid <= MOST.0 && most <= MOST.1)
}

fn ms(of: Duration) -> f64 {
    of.as_secs_f64() * 1000.0
}

impl Board {
    /// These at the same time: how long each took, in milliseconds, and the
    /// size of its answer.
    fn time(&mut self, all: &[(&str, Value)]) -> Result<Vec<(f64, usize)>, Failure> {
        let mut open = HashMap::new();
        for (at, (what, with)) in all.iter().enumerate() {
            let since = Instant::now();
            open.insert(self.put(what, with)?, (at, since));
        }
        let mut took = vec![(f64::NAN, 0); all.len()];
        while !open.is_empty() {
            let told = self.next()?;
            let Some((at, since)) = told.said["id"].as_u64().and_then(|id| open.remove(&id)) else {
                continue;
            };
            // Only the name that is none may be refused.
            if told.said["error"].is_string() && all[at].0 != NONE {
                return Err(Failure::new(format!("{}: {}", all[at].0, told.said)));
            }
            took[at] = (ms(told.at - since), told.size);
        }
        Ok(took)
    }
}

/// A name that no board knows: its answer is the bare way.
const NONE: &str = "yok.yok";

pub fn run(program: &str) -> Done {
    let all = requests()?;
    let begun = Instant::now();
    let mut board = Board::open(program)?;
    board.time(&[(NONE, Value::Null)])?;
    println!("Bağlanma: {:.0} ms", ms(begun.elapsed()));
    // This one, whoever connects later.
    let pid = shell(&format!("pgrep -n -x -f '{program}'"))?;
    let pid: u32 = pid.trim().parse()?;

    let login = board.ask("login.get", &Value::Null)?;
    let user = login["users"][0]["user"].clone();
    let now = jiff::Timestamp::now().as_second();
    let with = |what: &str| match what {
        "startup.get" => json!({ "user": user }),
        "events.get" => json!({ "from": now - 86_400, "to": now }),
        "files.list" => json!({ "path": "/etc" }),
        _ => json!({}),
    };

    let mut over = Vec::new();
    let mut bare = Vec::new();
    let names = questions(&all);
    let mut took: Vec<(Vec<f64>, usize)> = vec![(Vec::new(), 0); names.len()];
    for _ in 0..TIMES {
        for (name, took) in names.iter().zip(&mut took) {
            let one = board.time(&[(name, with(name))])?[0];
            took.0.push(one.0);
            took.1 = one.1;
        }
        // Between them, for the way changes too.
        for _ in 0..3 {
            bare.push(board.time(&[(NONE, Value::Null)])?[0].0);
        }
    }
    let (way, worst) = middle(&bare);
    println!("Boş gidiş dönüş: orta {way:.0} ms, en kötü {worst:.0} ms");
    println!("Tahtanın kendi işi (parantezde yoluyla), ms: orta, en kötü; yanıtın boyu");
    let mut rows: Vec<_> = names
        .iter()
        .zip(&took)
        .map(|(n, t)| (n, middle(&t.0), t.1))
        .collect();
    rows.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
    for (name, (mid, most), size) in rows {
        let own = (mid - way, most - way);
        let slow = slow(own.0, own.1);
        if slow {
            over.push((*name).to_owned());
        }
        let mark = if slow { "✗" } else { "✓" };
        println!(
            "{mark} {name:18} {:5.0} {:5.0}  ({mid:.0}, {most:.0})  {size} bayt",
            own.0, own.1
        );
    }

    let six = START.map(|name| (name, with(name)));
    let mut together = vec![Vec::new(); six.len()];
    for _ in 0..TIMES {
        for (one, all) in board.time(&six)?.iter().zip(&mut together) {
            all.push(one.0 - way);
        }
    }
    println!("Açılışta birlikte sorulanlar, ms: orta, en kötü");
    for (name, all) in START.iter().zip(&together) {
        let (mid, most) = middle(all);
        let slow = slow(mid, most);
        if slow {
            over.push(format!("açılışta {name}"));
        }
        let mark = if slow { "✗" } else { "✓" };
        println!("{mark} {name:18} {mid:5.0} {most:5.0}");
    }

    let before = spent(pid)?;
    let (begun, had) = (Instant::now(), board.status.len());
    while begun.elapsed() < MINUTE {
        board.next()?;
    }
    let work = spent(pid)? - before;
    let load = 100.0 * work / begun.elapsed().as_secs_f64();
    let news: Vec<f64> = board.status[had..]
        .windows(2)
        .map(|two| ms(two[1].at - two[0].at))
        .collect();
    let (mid, most) = middle(&news);
    println!(
        "Durum haberi: {} kez, arası orta {mid:.0} ms, en uzun {most:.0} ms",
        news.len() + 1
    );
    println!("Tahtadaki program: bir işlemcinin %{load:.1} kadarı");
    // The way may hold one back; what the board does shows in the middle.
    if mid.is_nan() || mid > RHYTHM {
        over.push("durum haberi".to_owned());
    }
    if !(0.0..=LOAD).contains(&load) {
        over.push("işlemci".to_owned());
    }
    if over.is_empty() {
        println!("Hepsi sınırın altında.");
        return Ok(());
    }
    Err(Failure::new(format!(
        "Sınırın üstünde: {}",
        over.join(", ")
    )))
}

/// Seconds of processor time it and all it started have used.
fn spent(pid: u32) -> Result<f64, Failure> {
    let ask = format!(
        "set -e; hz=$(getconf CLK_TCK); all=$(sed 's/.*) //' /proc/{pid}/stat); \
         echo \"$all\" | LC_ALL=C awk -v hz=\"$hz\" '{{ print ($12 + $13 + $14 + $15) / hz }}'"
    );
    Ok(shell(&ask)?.trim().parse()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_changes_nothing_is_asked() {
        let all = requests().ok().unwrap();
        let names = questions(&all);
        assert!(names.len() > 25);
        assert!(names.iter().all(|n| all[*n]["changes"] == false));
        assert!(START.iter().all(|n| names.contains(n)));
        // They look, but the board does something for it.
        for name in ["bluetooth.find", "net.scan", "net.check", "tweaks.get"] {
            assert!(!names.contains(&name), "{name}");
        }
        assert!(!all.contains_key(NONE));
    }

    #[test]
    fn the_middle_and_the_worst() {
        let (mid, most) = middle(&[5.0, 1.0, 900.0, 2.0, 3.0]);
        assert!((mid - 3.0).abs() < 0.01 && (most - 900.0).abs() < 0.01);
        let (none, _) = middle(&[]);
        assert!(slow(none, none) && slow(1.0, 401.0) && !slow(200.0, 400.0));
    }
}
