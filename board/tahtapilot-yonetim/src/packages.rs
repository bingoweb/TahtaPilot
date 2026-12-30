//! Programs: what is installed, what Pardus offers, installing, removing and
//! Pardus' own updates.

use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    thread,
    time::{Duration, SystemTime},
};

use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure, desktop, session},
    xfce,
};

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

/// The same on a board with XFCE (D185); of the others the add-ons may go.
const XFCE: [&str; 2] = ["pardus-xfce", "light-locker"];
const XFCE_ALONE: [&str; 8] = [
    "thunar",
    "xfce4",
    "xfce4-panel",
    "xfce4-session",
    "xfce4-settings",
    "xfconf",
    "xfdesktop4",
    "xfwm4",
];

fn is_system(package: &str, xfce: bool) -> bool {
    let begins = |all: &[&str]| all.iter().any(|s| package.starts_with(s));
    // Of these two the add-ons may go.
    ["apt", "nemo"].contains(&package)
        || begins(&SYSTEM)
        || xfce && (XFCE_ALONE.contains(&package) || begins(&XFCE))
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
        "plan" => plan(board, package()?),
        "install" => {
            let p = package()?;
            let script = format!("{APT} install {p} || {{ {APT} update && {APT} install {p}; }}");
            start(board, "install", p, &script)
        }
        "remove" => {
            let p = package()?;
            // Looked at again: the list may be old by now.
            let plan = plan(board, p)?;
            if let Some(part) = plan["system"].as_str() {
                return Err(Failure::new("sistem", part));
            }
            start(board, "remove", p, &format!("{APT} remove {p}"))
        }
        "file" => {
            let file = package_file(with)?;
            look(board, file)
        }
        "install-file" => {
            let file = package_file(with)?;
            if !idle(board) {
                return Err(Failure::new("kurulum", ""));
            }
            // A copy: what is looked into is what gets installed.
            let copy = copy(file)?;
            let begun = look(board, &copy).and_then(|about| {
                // Only what was shown and agreed to.
                if ["package", "version", "goes"]
                    .iter()
                    .any(|p| about[p] != with[p])
                {
                    return Err(Failure::new("paket-degisti", file));
                }
                let name = about["package"].as_str().unwrap_or_default();
                start(board, "install", name, &script(&copy, &about["goes"]))
            });
            if begun.is_err() {
                let _ = fs::remove_file(&copy);
            }
            begun
        }
        "refresh" => {
            let script = format!("{APT} -o APT::Update::Error-Mode=any update");
            start(board, "refresh", "", &script)
        }
        "history" => {
            let log = "/var/log/apt/history.log";
            Ok(history(&board.said("zcat", &["-f", &format!("{log}.1.gz"), log])).into())
        }
        "updates" => updates(board, Path::new("/"), &WAITING),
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
    let session = session(board)?;
    let mut programs = if session.xfce {
        xfce::ask(board, &session, &json!({ "do": "programs" }))?
    } else {
        desktop(board, &session, ask)?
    };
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

/// Working out what an installation means takes apt a while on a slow board.
const THINKS: Duration = Duration::from_mins(1);

/// What Pardus' software centre offers and this board can install, the most
/// used first.
fn store(board: &impl Board) -> Answer {
    let fetch = format!(
        "f=$(mktemp) && trap 'rm -f $f' EXIT && curl -sf -m 60 -o $f {CATALOGUE} || exit 1; \
         gunzip -c <$f 2>/dev/null || cat $f"
    );
    let failed = |detail: String| Failure::new("depo", detail);
    let all = board
        .run_for(Duration::from_secs(90), "sh", &["-c", &fetch])
        .map_err(|e| failed(e.detail))?;
    let all: serde_json::Map<String, Value> =
        serde_json::from_str(&all).map_err(|e| failed(e.to_string()))?;
    let mut args = vec!["policy"];
    args.extend(all.keys().map(String::as_str).filter(|p| is_package(p)));
    let policy = board.run_for(THINKS, "apt-cache", &args)?;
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
fn plan(board: &impl Board, package: &str) -> Answer {
    // Without its word nothing would seem to go along.
    let said = board.run_for(THINKS, "apt-get", &["-s", "remove", package])?;
    let goes: Vec<&str> = said
        .lines()
        .filter_map(|l| l.strip_prefix("Remv ")?.split(' ').next())
        .collect();
    let xfce = xfce::installed();
    let system = goes.iter().find(|p| is_system(p, xfce));
    Ok(json!({ "goes": goes, "system": system }))
}

/// When each file that apt decides by was changed, and how long it is.
type Stamps = Vec<(PathBuf, SystemTime, u64)>;
/// What apt said last, and by which files.
type Waiting = Mutex<Option<(Stamps, String, Value)>>;

/// apt thinks for a third of a second, and finds the same until one of its
/// files changes.
static WAITING: Waiting = Mutex::new(None);

/// What is installed, what the sources offer and what was set about them.
fn stamps(root: &Path) -> Stamps {
    fn put(all: &mut Stamps, at: PathBuf, deep: bool) {
        // Not there, or there: both are told apart.
        let Ok((about, changed)) = fs::metadata(&at).and_then(|m| m.modified().map(|t| (m, t)))
        else {
            return;
        };
        if deep && about.is_dir() {
            for one in fs::read_dir(&at).into_iter().flatten().flatten() {
                put(all, one.path(), true);
            }
        }
        all.push((at, changed, about.len()));
    }
    let mut all = Stamps::new();
    for at in ["dpkg/status", "dpkg/arch", "apt/extended_states"] {
        put(&mut all, root.join("var/lib").join(at), false);
    }
    // Every new list is moved into this folder, which changes it.
    put(&mut all, root.join("var/lib/apt/lists"), false);
    put(&mut all, root.join("etc/apt"), true);
    all.sort_unstable();
    all
}

fn updates(board: &impl Board, root: &Path, last: &Waiting) -> Answer {
    // Held while apt thinks: who asks at the same time gets the same.
    let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
    // Before apt is asked: what changes while it thinks makes it think again.
    let now = stamps(root);
    if last.as_ref().is_none_or(|(then, ..)| *then != now) {
        let (version, said) = thread::scope(|all| {
            let args = ["-W", "-f", "${Version}", "tahtapilot"];
            let version = all.spawn(move || board.run("dpkg-query", &args));
            let said = board.run_for(THINKS, "apt-get", &["-s", "upgrade", "--with-new-pkgs"]);
            let version = version.join();
            (version.unwrap_or_else(|_| Ok(String::new())), said)
        });
        *last = None;
        *last = Some((now, version?, waiting(&said?).into()));
    }
    let (version, waiting) = last
        .as_ref()
        .map_or_default(|(_, version, waiting)| (version.clone(), waiting.clone()));
    drop(last);
    let checked = fs::metadata(root.join("var/lib/apt/lists/partial"))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    Ok(json!({
        "version": version,
        "waiting": waiting,
        "checked": checked.map(|t| t.as_secs()),
        "restart": root.join("run/reboot-required").exists(),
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

fn package_file(with: &Value) -> Result<&str, Failure> {
    let path = with["path"].as_str().filter(|p| p.starts_with('/'));
    let path = path.ok_or_else(|| Failure::wrong("path"))?;
    let about = fs::metadata(path).map_err(|e| Failure::io(&e, path))?;
    let is = about.is_file() && path.strip_suffix(".deb").is_some();
    is.then_some(path)
        .ok_or_else(|| Failure::new("paket-bozuk", path))
}

/// apt decides anew when it really installs: when nothing was to go, it may then
/// take nothing away. `name-` removes what was agreed to.
fn script(file: &str, goes: &Value) -> String {
    let goes: Vec<String> = goes
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| {
            g.as_str()
                .filter(|g| is_package(g))
                .map(|g| format!(" {g}-"))
        })
        .collect();
    let install = if goes.is_empty() {
        let one = format!("{APT} --allow-downgrades --no-remove install {file}");
        format!("{one} || {{ {APT} update && {one}; }}")
    } else {
        format!("{APT} --allow-downgrades install {file}{}", goes.concat())
    };
    format!("{install}; c=$?; rm -f {file}; (exit $c)")
}

/// Its name has nothing that the shell would read.
fn copy(from: &str) -> Result<String, Failure> {
    // What a power cut left behind.
    for old in fs::read_dir("/var/tmp").into_iter().flatten().flatten() {
        let name = old.file_name().to_string_lossy().into_owned();
        let age = old
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok());
        let ours = name
            .strip_prefix("tahtapilot-")
            .and_then(|n| n.strip_suffix(".deb"));
        let ours = ours.is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()));
        if ours && age.is_some_and(|a| a > Duration::from_hours(24)) {
            let _ = fs::remove_file(old.path());
        }
    }
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let to = format!(
        "/var/tmp/tahtapilot-{}.deb",
        now.unwrap_or_default().as_nanos()
    );
    let copied =
        File::open(from).and_then(|mut from| io::copy(&mut from, &mut File::create_new(&to)?));
    copied.map_err(|e| {
        let _ = fs::remove_file(&to);
        Failure::io(&e, from)
    })?;
    Ok(to)
}

/// What a package file is, and what installing it would bring and take away.
fn look(board: &impl Board, file: &str) -> Answer {
    let bad = || Failure::new("paket-bozuk", file);
    let fields = [
        "Package",
        "Version",
        "Architecture",
        "Installed-Size",
        "Maintainer",
        "Description",
    ];
    let said = board.run("dpkg-deb", &[&["-f", file], &fields[..]].concat());
    let said = said.map_err(|_| bad())?;
    let field = |name: &str| {
        let of = said
            .lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix(": "));
        of.unwrap_or_default().trim()
    };
    let name = field("Package");
    if !is_package(name) {
        return Err(bad());
    }
    // It keeps itself new, and only with what is signed for it.
    if name == "tahtapilot" {
        return Err(Failure::new("paket-bizim", name));
    }
    let own = board.run("dpkg", &["--print-architecture"])?;
    if ![own.as_str(), "all"].contains(&field("Architecture")) {
        return Err(Failure::new("paket-mimari", field("Architecture")));
    }
    let plan = board.run_for(
        THINKS,
        "apt-get",
        &["-s", "--allow-downgrades", "install", file],
    );
    let plan = plan.map_err(|e| e.or_late("gereksinim"))?;
    let names = |what: &str| -> Vec<String> {
        let of = plan
            .lines()
            .filter_map(|l| l.strip_prefix(what)?.split(' ').next());
        of.filter(|n| *n != name).map(str::to_owned).collect()
    };
    let goes = names("Remv ");
    let xfce = xfce::installed();
    if let Some(part) = goes.iter().find(|p| is_system(p, xfce)) {
        return Err(Failure::new("paket-sistem", part));
    }
    let version = field("Version");
    // One that was removed may have left its settings, and its version.
    let old = board.run(
        "dpkg-query",
        &["-W", "-f", "${db:Status-Status} ${Version}", name],
    );
    let old = old
        .ok()
        .and_then(|o| Some(o.strip_prefix("installed ")?.to_owned()));
    let older = old.as_deref().is_some_and(|o| {
        let args = ["--compare-versions", o, "gt", version];
        board.run("dpkg", &args).is_ok()
    });
    Ok(json!({
        "package": name, "version": version, "about": field("Description"), "from": field("Maintainer"),
        "size": field("Installed-Size").parse::<u64>().ok().map(|k| k * 1024),
        "old": old, "older": older, "brings": names("Inst "), "goes": goes,
    }))
}

/// apt's own diary, the newest first.
fn history(said: &str) -> Vec<Value> {
    let one = |part: &str| {
        let field = |name: &str| {
            part.lines()
                .find_map(|l| l.strip_prefix(name)?.strip_prefix(": "))
        };
        let packages = |list: &str| -> Vec<Value> {
            let one = |p: &str| {
                let (name, rest) = p.split_once(" (")?;
                let name = name.split(':').next();
                let rest = rest.trim_end_matches(')').trim_end_matches(", automatic");
                Some(json!({ "name": name, "version": rest.replace(", ", " → ") }))
            };
            list.split("), ").filter_map(one).collect()
        };
        let kinds = [
            ("Install", "install"),
            ("Upgrade", "upgrade"),
            ("Downgrade", "downgrade"),
            ("Reinstall", "again"),
            ("Remove", "remove"),
            ("Purge", "remove"),
        ];
        let did: Vec<Value> = kinds
            .iter()
            .filter_map(|(name, what)| {
                Some(json!({ "what": what, "packages": packages(field(name)?) }))
            })
            .collect();
        let when = field("Start-Date")?.replace("  ", " ");
        (!did.is_empty()).then(|| {
            json!({
                "when": when, "did": did, "failed": field("Error").is_some(),
                "by": field("Requested-By").and_then(|b| b.split(' ').next()),
            })
        })
    };
    let parts: Vec<&str> = said.split("\n\n").collect();
    parts.into_iter().rev().filter_map(one).take(100).collect()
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

    const DEB: &str = "Package: ornek\nVersion: 2.0\nArchitecture: amd64\nInstalled-Size: 11784\n\
        Maintainer: Biri <x@y>\nDescription: Örnek program\n Uzun: anlatım\n";

    #[test]
    fn a_package_file_is_looked_into_first() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Örnek program.deb");
        fs::write(&file, "x").unwrap();
        let path = file.to_str().unwrap();
        let plan = "Inst libx (1 P [amd64])\nInst ornek [2.5] (2.0 P)\nRemv eski [1]\n";
        let made = |deb: &str, plan: &str| {
            Fake::default()
                .on("dpkg-deb", &[deb])
                .on("--print-architecture", &["amd64"])
                .on("is-active", &["inactive"])
                .on("-s --allow-downgrades install", &[plan])
                .on("dpkg-query", &["installed 2.5"])
        };
        let said = answer(&made(DEB, plan), "file", &json!({ "path": path })).unwrap();
        assert_eq!(
            said,
            json!({
                "package": "ornek", "version": "2.0", "about": "Örnek program", "from": "Biri <x@y>",
                "size": 11784 * 1024, "old": "2.5", "older": true, "brings": ["libx"], "goes": ["eski"],
            })
        );
        for (deb, plan, code) in [
            ("!not a Debian archive", "", "paket-bozuk"),
            (&DEB.replace("ornek", "-x"), "", "paket-bozuk"),
            (&DEB.replace("amd64", "arm64"), "", "paket-mimari"),
            (&DEB.replace("ornek", "tahtapilot"), "", "paket-bizim"),
            (DEB, "!E: Unable to correct problems", "gereksinim"),
            (DEB, "Remv cinnamon [1]", "paket-sistem"),
        ] {
            let board = made(deb, plan);
            let no = answer(&board, "install-file", &json!({ "path": path })).unwrap_err();
            assert_eq!(no.code, code);
            assert_eq!(board.called("systemd-run"), 0);
        }
        let one = |version: &str| json!({"path": path, "package": "ornek", "version": version, "goes": ["eski"]});
        let board = made(DEB, plan);
        let no = answer(&board, "install-file", &one("1.0")).unwrap_err();
        assert_eq!((no.code, board.called("systemd-run")), ("paket-degisti", 0));
        let left = fs::read_dir("/var/tmp").unwrap().flatten();
        let left = left.filter(|f| f.file_name().to_string_lossy().starts_with("tahtapilot-"));
        assert_eq!(left.count(), 0);
        for bad in [
            "-x.deb",
            "/yok/a.deb",
            "/etc/passwd",
            dir.path().to_str().unwrap(),
        ] {
            let board = Fake::default();
            assert!(
                answer(&board, "file", &json!({ "path": bad })).is_err(),
                "{bad}"
            );
            assert_eq!(board.called(""), 0);
        }
    }

    #[test]
    fn apt_takes_nothing_away_that_was_not_shown() {
        let plain = script("/var/tmp/a.deb", &json!([]));
        assert_eq!(
            plain.matches("--no-remove install /var/tmp/a.deb").count(),
            2
        );
        assert!(plain.ends_with("; c=$?; rm -f /var/tmp/a.deb; (exit $c)"));
        let goes = script("/var/tmp/a.deb", &json!(["eski", "b;reboot"]));
        assert!(goes.contains("install /var/tmp/a.deb eski-; c=$?"));
        assert!(!goes.contains("update") && !goes.contains("reboot"));
    }

    #[test]
    fn a_removed_program_is_not_called_installed() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.deb");
        fs::write(&file, "x").unwrap();
        let board = Fake::default()
            .on("dpkg-deb", &[DEB])
            .on("--print-architecture", &["amd64"])
            .on("dpkg-query", &["config-files 2.5"]);
        let said = answer(&board, "file", &json!({ "path": file })).unwrap();
        assert_eq!(
            (&said["old"], &said["older"]),
            (&Value::Null, &json!(false))
        );
    }

    #[test]
    fn what_was_installed_before() {
        let said = "\nStart-Date: 2026-11-02  09:43:08\nCommandline: apt install /x.deb\nRequested-By: etapadmin (1000)\n\
            Install: a:amd64 (1.0), b:amd64 (2, automatic)\nError: Sub-process\nEnd-Date: 2026-11-02  09:43:09\n\n\
            Start-Date: 2026-12-19  20:39:25\nUpgrade: tahtapilot:amd64 (0.450, 0.460)\nRemove: c:amd64 (3)\nEnd-Date: x\n\n\
            Start-Date: 2026-12-19  20:40:00\nEnd-Date: x\n";
        assert_eq!(
            history(said),
            [
                json!({"when": "2026-12-19 20:39:25", "by": null, "failed": false, "did": [
                    {"what": "upgrade", "packages": [{"name": "tahtapilot", "version": "0.450 → 0.460"}]},
                    {"what": "remove", "packages": [{"name": "c", "version": "3"}]},
                ]}),
                json!({"when": "2026-11-02 09:43:08", "by": "etapadmin", "failed": true, "did": [
                    {"what": "install", "packages": [{"name": "a", "version": "1.0"}, {"name": "b", "version": "2"}]},
                ]}),
            ]
        );
    }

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
        let said = plan(&board, "gimp").unwrap();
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
            assert_eq!(is_system(name, false), system, "{name}");
        }
        for name in [
            "xfwm4",
            "xfce4-session",
            "thunar",
            "light-locker",
            "pardus-xfce-tweaks",
        ] {
            assert!(is_system(name, true) && !is_system(name, false), "{name}");
        }
        assert!(!is_system("xfce4-screenshooter", true));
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
        let xfce = xfce::tests::open()
            .on("dpkg-query -S", &[&format!("vlc: {file}")])
            .on(r#"iste {"do":"programs"}"#, &[&list.to_string()]);
        assert_eq!(super::programs(&xfce).unwrap(), programs);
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
    fn apt_thinks_again_only_when_its_files_changed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for at in [
            "etc/apt/sources.list.d",
            "var/lib/dpkg",
            "var/lib/apt/lists",
        ] {
            fs::create_dir_all(root.join(at)).unwrap();
        }
        fs::write(root.join("var/lib/dpkg/status"), "a").unwrap();
        // Two changes within one tick of the clock would look like one.
        let lists = File::open(root.join("var/lib/apt/lists")).unwrap();
        lists.set_modified(SystemTime::UNIX_EPOCH).unwrap();
        let vlc = "Inst vlc [3.0.1] (3.0.2 Pardus:23 [amd64])";
        let board = Fake::default()
            .on("dpkg-query", &["0.64.0"])
            .on("apt-get", &["!yarım", vlc, "", vlc]);
        let last = Waiting::default();
        let ask = || updates(&board, root, &last);
        let thought = || board.called("apt-get");
        // A failure is not kept.
        assert!(ask().is_err());
        assert_eq!(ask().unwrap()["waiting"][0]["name"], "vlc");
        assert_eq!(ask().unwrap()["version"], "0.64.0");
        assert_eq!(thought(), 2);
        // Installed, a new list, and a setting written in its place.
        fs::write(root.join("var/lib/dpkg/status"), "ab").unwrap();
        assert_eq!(ask().unwrap()["waiting"], json!([]));
        fs::write(root.join("var/lib/apt/lists/depo"), "").unwrap();
        ask().unwrap();
        fs::write(root.join("etc/apt/sources.list.d/x.list"), "deb x").unwrap();
        ask().unwrap();
        fs::write(root.join("etc/apt/sources.list.d/x.list"), "deb yy").unwrap();
        ask().unwrap();
        ask().unwrap();
        assert_eq!(thought(), 6);
        // Another kind of processor, and what came along with something.
        for at in ["var/lib/dpkg/arch", "var/lib/apt/extended_states"] {
            fs::write(root.join(at), "a").unwrap();
            ask().unwrap();
        }
        assert_eq!(thought(), 8);
        // What is no answer of apt's is always looked at anew.
        fs::create_dir_all(root.join("run")).unwrap();
        fs::write(root.join("run/reboot-required"), "").unwrap();
        assert_eq!(ask().unwrap()["restart"], true);
        assert_eq!(thought(), 8);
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
