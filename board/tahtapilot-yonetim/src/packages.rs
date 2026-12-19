//! Programs: what is installed, what Pardus offers, installing, removing and
//! Pardus' own updates.

use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::Path,
};

use serde_json::{Value, json};

use crate::board::{Answer, Board, Failure, desktop, session};

/// The running or last installation.
const JOB: &str = "/run/tahtapilot-is";
const UNIT: &str = "tahtapilot-is";
const CATALOGUE: &str = "https://apps.pardus.org.tr/api/v3/apps/";
const APT: &str = "apt-get -q -y -o DPkg::Lock::Timeout=600 -o Acquire::Retries=3 \
    -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold -o APT::Status-Fd=1";

/// Removing one of these takes the board's desktop, network or this very
/// connection away.
const SYSTEM: [&str; 14] = [
    "tahtapilot",
    "eta-",
    "etap-",
    "pardus-etap",
    "pardus-common",
    "cinnamon",
    "muffin",
    "lightdm",
    "xserver",
    "xorg",
    "x11vnc",
    "systemd",
    "network-manager",
    "openssh",
];

fn is_system(package: &str) -> bool {
    // Of these two the add-ons may go.
    ["apt", "nemo"].contains(&package) || SYSTEM.iter().any(|s| package.starts_with(s))
}

/// apt's rule for names, so that one can be part of a command.
fn is_package(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"+.-".contains(&b))
}

pub fn answer(board: &impl Board, what: &str, with: &Value) -> Answer {
    let package = || {
        let name = with["package"].as_str().filter(|p| is_package(p));
        name.ok_or_else(|| Failure::wrong("package"))
    };
    match what {
        "store" => store(board),
        "plan" => Ok(plan(board, package()?)),
        "install" => {
            let p = package()?;
            let script = format!("{APT} install {p} || {{ {APT} update && {APT} install {p}; }}");
            start(board, "install", p, &script)
        }
        "remove" => {
            let p = package()?;
            // Looked at again: the list may be old by now.
            let plan = plan(board, p);
            if let Some(part) = plan["system"].as_str() {
                return Err(Failure::new("sistem", part));
            }
            start(board, "remove", p, &format!("{APT} remove {p}"))
        }
        "updates" => updates(board),
        "upgrade" => {
            let script = format!("{APT} update && {APT} upgrade --with-new-pkgs && apt-get clean");
            start(board, "upgrade", "", &script)
        }
        "seen" => {
            // Not under an installation that began meanwhile.
            if idle(board) {
                let _ = fs::remove_dir_all(JOB);
            }
            Ok(Value::Null)
        }
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

/// Every program in the board's menu, by its Turkish name, and the package
/// it came with.
pub fn programs(board: &impl Board) -> Answer {
    let ask = "all.get_all().filter(a => a.get_app_info() && a.get_app_info().should_show()) \
        .map(a => ({ id: a.get_id(), name: a.get_name(), \
        file: a.get_app_info().get_filename() || '' }))";
    let mut programs = desktop(board, &session(board)?, ask)?;
    let list = programs.as_array_mut().into_iter().flatten();
    let mut list: Vec<&mut Value> = list.collect();
    let files: Vec<String> = list
        .iter()
        .filter_map(|p| p["file"].as_str())
        .filter(|f| f.starts_with("/usr/"))
        .map(str::to_owned)
        .collect();
    let mut owners = HashMap::new();
    if !files.is_empty() {
        let mut args = vec!["-S"];
        args.extend(files.iter().map(String::as_str));
        // It also ends with a failure when one file belongs to nobody, and
        // says the others all the same.
        owners = owned(&board.said("dpkg-query", &args));
    }
    for program in &mut list {
        let owner = program["file"].as_str().and_then(|f| owners.get(f));
        let owner = json!(owner);
        program["package"] = owner;
    }
    Ok(programs)
}

/// `vlc: /usr/share/applications/vlc.desktop`, by file.
fn owned(said: &str) -> HashMap<String, String> {
    said.lines()
        .filter_map(|l| l.split_once(": "))
        // Several may share a file; "diversion by" is not a package.
        .filter_map(|(p, f)| Some((f.to_owned(), p.split(", ").next()?.to_owned())))
        .filter(|(_, p)| is_package(p))
        .collect()
}

/// What Pardus' software centre offers and this board can install, the most
/// used first.
fn store(board: &impl Board) -> Answer {
    let fetch = format!(
        "f=$(mktemp) && trap 'rm -f $f' EXIT && curl -sf -m 60 -o $f {CATALOGUE} || exit 1; \
         gunzip -c <$f 2>/dev/null || cat $f"
    );
    let failed = |detail: String| Failure::new("depo", detail);
    let all = board
        .run("sh", &["-c", &fetch])
        .map_err(|e| failed(e.detail))?;
    let all: serde_json::Map<String, Value> =
        serde_json::from_str(&all).map_err(|e| failed(e.to_string()))?;
    let mut args = vec!["policy"];
    args.extend(all.keys().map(String::as_str).filter(|p| is_package(p)));
    let policy = board.run("apt-cache", &args)?;
    let here = candidates(&policy);
    let mut offers: Vec<(f64, Value)> = all
        .iter()
        .filter_map(|(package, about)| {
            let installed = here.get(package.as_str())?;
            let text = |v: &Value| v.as_str().unwrap_or_default().trim().to_owned();
            let name = text(&about["prettyname"]["tr"]);
            let kind = text(&about["subcategory"][0]["tr"]);
            let offer = json!({
                "package": package,
                "name": if name.is_empty() { package } else { &name },
                "kind": if kind.is_empty() { text(&about["category"][0]["tr"]) } else { kind },
                "installed": installed,
            });
            Some((about["popularity"].as_f64().unwrap_or(0.0), offer))
        })
        .collect();
    offers.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(offers.into_iter().map(|(_, offer)| offer).collect())
}

/// The packages apt can install, and whether they are.
fn candidates(policy: &str) -> BTreeMap<&str, bool> {
    let mut found = BTreeMap::new();
    let (mut name, mut installed) = ("", false);
    for line in policy.lines() {
        if let Some(n) = line.strip_suffix(':').filter(|l| !l.starts_with(' ')) {
            name = n;
        } else if let Some(v) = line.trim().strip_prefix("Installed: ") {
            installed = v != "(none)";
        } else if let Some(v) = line.trim().strip_prefix("Candidate: ")
            && v != "(none)"
        {
            found.insert(name, installed);
        }
    }
    found
}

/// What goes with a package, and the board's own part among it.
fn plan(board: &impl Board, package: &str) -> Value {
    let said = board
        .run("apt-get", &["-s", "remove", package])
        .unwrap_or_default();
    let goes: Vec<&str> = said
        .lines()
        .filter_map(|l| l.strip_prefix("Remv ")?.split(' ').next())
        .collect();
    json!({ "goes": goes, "system": goes.iter().find(|p| is_system(p)) })
}

fn updates(board: &impl Board) -> Answer {
    let version = board.run("dpkg-query", &["-W", "-f", "${Version}", "tahtapilot"])?;
    let said = board.run("apt-get", &["-s", "upgrade", "--with-new-pkgs"])?;
    let checked = fs::metadata("/var/lib/apt/lists/partial")
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    Ok(json!({
        "version": version,
        "waiting": waiting(&said),
        "checked": checked.map(|t| t.as_secs()),
        "restart": Path::new("/run/reboot-required").exists(),
    }))
}

/// `Inst vlc [3.0.1] (3.0.2 Pardus…)`.
fn waiting(said: &str) -> Vec<Value> {
    said.lines()
        .filter_map(|l| l.strip_prefix("Inst "))
        .map(|l| {
            let (about, rest) = l.split_once('(').unwrap_or((l, ""));
            let mut words = about.split_whitespace();
            let name = words.next();
            let old = words.next().map(|w| w.trim_matches(['[', ']']));
            let new = rest.split(' ').next();
            json!({ "name": name, "old": old, "new": new })
        })
        .collect()
}

/// Nothing is being installed. Any other word, or none, may be systemd
/// updating itself.
pub fn idle(board: &impl Board) -> bool {
    quiet(board, &[UNIT])
}

/// Nor do `TahtaPilot` and Pardus update themselves.
pub fn all_idle(board: &impl Board) -> bool {
    let own = [
        "tahtapilot-update.service",
        "tahtapilot-system-update.service",
    ];
    quiet(board, &[UNIT, own[0], own[1]])
}

fn quiet(board: &impl Board, units: &[&str]) -> bool {
    let said = board.said("systemctl", &[&["is-active"], units].concat());
    let idle = |l: &&str| ["inactive", "failed"].contains(l);
    said.lines().filter(idle).count() == units.len()
}

/// In a unit of its own: a half installed package would be left behind if it
/// ended with this connection.
fn start(board: &impl Board, work: &str, package: &str, script: &str) -> Answer {
    if !idle(board) {
        return Err(Failure::new("kurulum", ""));
    }
    let failed = |e: std::io::Error| Failure::io(&e, JOB);
    let _ = fs::remove_dir_all(JOB);
    fs::create_dir(JOB).map_err(failed)?;
    fs::write(format!("{JOB}/is"), format!("{work} {package}")).map_err(failed)?;
    let script = format!("dpkg --configure -a; {script}; echo $? >{JOB}/y; mv {JOB}/y {JOB}/sonuc");
    let unit = format!("--unit={UNIT}");
    let out = format!("StandardOutput=file:{JOB}/cikti");
    let errors = format!("StandardError=file:{JOB}/hata");
    let mut args = vec!["-q", "--collect", &unit, "-p", &out, "-p", &errors];
    args.extend(["-E", "DEBIAN_FRONTEND=noninteractive"]);
    args.extend(["-E", "LC_ALL=C.UTF-8", "sh", "-c", &script]);
    let started = board.run("systemd-run", &args);
    if started.is_err() {
        let _ = fs::remove_dir_all(JOB);
    }
    started.map(|_| Value::Null)
}

/// How far the installation is; nothing when there is none to tell of.
pub fn job(board: &impl Board) -> Value {
    let read = |name: &str| fs::read_to_string(format!("{JOB}/{name}"));
    let Ok(about) = read("is") else {
        return Value::Null;
    };
    let over = idle(board);
    // After the question above: it may have ended in between.
    let code = read("sonuc").ok();
    let code = code.as_deref().map(str::trim);
    let out = read("cikti").unwrap_or_default();
    let errors = read("hata").unwrap_or_default();
    progress(
        &about,
        code.or_else(|| over.then_some("255")),
        &out,
        &errors,
    )
}

fn progress(about: &str, code: Option<&str>, out: &str, errors: &str) -> Value {
    let (work, package) = about.split_once(' ').unwrap_or_default();
    let failed = code.is_some_and(|c| c != "0");
    let (state, part) = match code {
        Some("0") => ("done", None),
        Some(_) => ("failed", None),
        None => step(out),
    };
    let lines: Vec<&str> = errors.lines().collect();
    let last = lines[lines.len().saturating_sub(20)..].join("\n");
    json!({
        "work": work,
        "package": package,
        "state": state,
        "part": part,
        "why": failed.then(|| why(errors)),
        "detail": failed.then_some(last),
    })
}

/// From `dlstatus:2:31.5:…` or `pmstatus:vlc:40.0:…`, the last one.
fn step(out: &str) -> (&'static str, Option<f64>) {
    let status = |l: &&str| l.starts_with("dlstatus:") || l.starts_with("pmstatus:");
    let Some(line) = out.lines().rev().find(status) else {
        return ("starting", None);
    };
    // A package's name may carry its architecture after a colon.
    let mut parts = line.split(':').skip(2).take(2);
    let part = parts.find_map(|p| p.parse::<f64>().ok());
    let part = part.map(|p| (p / 100.0).clamp(0.0, 1.0));
    let installing = line.starts_with("pmstatus:");
    match part {
        Some(_) if installing => ("installing", part),
        // Nought is also said all the while the package lists are fetched.
        Some(p) if p > 0.0 => ("downloading", part),
        _ => ("starting", None),
    }
}

/// A word the dashboard has a sentence for.
fn why(said: &str) -> &'static str {
    let has = |words: &[&str]| words.iter().any(|w| said.contains(w));
    if has(&["No space left", "enough free space"]) {
        "dolu"
    } else if has(&["Could not get lock", "Unable to acquire"]) {
        "kurulum"
    } else if has(&["Unable to locate package", "no installation candidate"]) {
        "depoda-yok"
    } else if has(&["Failed to fetch", "Temporary failure", "Could not resolve"]) {
        "depo"
    } else if has(&["unmet dependencies", "held broken"]) {
        "gereksinim"
    } else {
        "olmadi"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    #[test]
    fn nothing_from_outside_becomes_a_command() {
        for good in ["vlc", "libstdc++6", "0ad", "python3.11"] {
            assert!(is_package(good), "{good}");
        }
        for bad in ["", "-y", "a b", "a;b", "A", "a$(b)", "a\nb"] {
            assert!(!is_package(bad), "{bad}");
            let board = Fake::default();
            for what in ["install", "remove", "plan"] {
                let said = answer(&board, what, &json!({ "package": bad }));
                assert_eq!(said.unwrap_err().code, "istek");
            }
            assert_eq!(board.called(""), 0);
        }
    }

    #[test]
    fn the_boards_own_system_is_never_removed() {
        let goes = "Remv gimp [1]\nRemv cinnamon-core [2] (x)\n";
        let board = Fake::default().on("-s remove", &[goes]);
        let said = plan(&board, "gimp");
        assert_eq!(said["goes"], json!(["gimp", "cinnamon-core"]));
        assert_eq!(said["system"], "cinnamon-core");
        let said = answer(&board, "remove", &json!({ "package": "gimp" }));
        assert_eq!(said.unwrap_err().code, "sistem");
        assert_eq!(board.called("systemd-run"), 0);
        for (name, system) in [
            ("nemo", true),
            ("nemo-python", false),
            ("apt", true),
            ("aptitude", false),
        ] {
            assert_eq!(is_system(name), system, "{name}");
        }
    }

    #[test]
    fn a_second_installation_waits() {
        let busy = Fake::default().on("is-active", &["active"]);
        let said = answer(&busy, "install", &json!({ "package": "vlc" }));
        assert_eq!(said.unwrap_err().code, "kurulum");
    }

    #[test]
    fn programs_know_their_package() {
        let file = "/usr/share/applications/vlc.desktop";
        let list = json!([
            {"id": "vlc.desktop", "name": "VLC", "file": file},
            {"id": "b", "name": "B", "file": "/opt/b.desktop"},
        ]);
        let text = list.to_string().replace('"', "%22");
        let said = format!("(true, '\"{text}\"')");
        let owned = format!("!diversion by x from: /a\nvlc, b: {file}\nno path found");
        let board = Fake::logged_in()
            .on("Eval", &[&said])
            .on("dpkg-query", &[&owned]);
        let programs = programs(&board).unwrap();
        assert_eq!(programs[0]["package"], "vlc");
        assert_eq!(programs[1]["package"], Value::Null);
    }

    #[test]
    fn the_store_shows_what_the_board_can_install() {
        let all = r#"{"gimp": {"prettyname": {"tr": "GIMP"}, "popularity": 0.1, "category": [{"tr": "grafik"}], "subcategory": []},
            "kot;rm": {"popularity": 9}, "eski": {"popularity": 8},
            "vlc": {"popularity": 0.5, "subcategory": [{"tr": "Oynatıcı"}]}}"#;
        let policy = "eski:\n  Installed: (none)\n  Candidate: (none)\n\
            gimp:\n  Installed: (none)\n  Candidate: 2.10\n\
            vlc:\n  Installed: 3.0\n  Candidate: 3.0\n";
        let board = Fake::default().on("curl", &[all]).on("policy", &[policy]);
        let offers = store(&board).unwrap();
        assert_eq!(
            offers,
            json!([
                {"package": "vlc", "name": "vlc", "kind": "Oynatıcı", "installed": true},
                {"package": "gimp", "name": "GIMP", "kind": "grafik", "installed": false},
            ])
        );
        assert_eq!(board.called("kot;rm"), 0);
        let closed = Fake::default().on("curl", &["!"]);
        assert_eq!(store(&closed).unwrap_err().code, "depo");
    }

    #[test]
    fn waiting_updates_are_listed() {
        let said = "Inst vlc [3.0.1] (3.0.2 Pardus:23 [amd64])\n\
            Inst yeni (1.0 Pardus:23 [amd64])\nConf vlc (3.0.2)\n";
        assert_eq!(
            waiting(said),
            [
                json!({"name": "vlc", "old": "3.0.1", "new": "3.0.2"}),
                json!({"name": "yeni", "old": null, "new": "1.0"}),
            ]
        );
    }

    #[test]
    fn an_installation_is_followed_to_its_end() {
        let at = |code: Option<&str>, out: &str| {
            let p = progress("install vlc", code, out, "");
            (p["state"].as_str().unwrap().to_owned(), p["part"].as_f64())
        };
        let is = |state: &str, part| (state.to_owned(), part);
        assert_eq!(at(None, ""), is("starting", None));
        let half = is("installing", Some(0.5));
        assert_eq!(at(None, "dlstatus:2:25:x"), is("downloading", Some(0.25)));
        assert_eq!(at(None, "dlstatus:1:0:x"), is("starting", None));
        assert_eq!(at(None, "dlstatus:1:9:x\npmstatus:vlc:50.0:x\nrest"), half);
        assert_eq!(at(None, "pmstatus:libc6:amd64:50.0:x"), half);
        assert_eq!(at(Some("0"), ""), is("done", None));
        let error = "E: Failed to fetch http://depo";
        let p = progress("upgrade ", Some("100"), "", error);
        assert_eq!(
            (p["work"].as_str(), p["why"].as_str()),
            (Some("upgrade"), Some("depo"))
        );
        assert_eq!(p["detail"], error);
    }
}
