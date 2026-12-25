//! What the dashboard asks of a Windows board over its SSH server (ADR 0041,
//! point 5): the same JSON lines `tahtapilot-yonetim` speaks on Pardus, with
//! their twins here (W.3): processes, services, files and the bin, the
//! terminal, power. A verb that has no Windows twin says `desteklenmiyor`;
//! nothing is hidden or made up.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use sysinfo::{Disks, MemoryRefreshKind, Networks, RefreshKind, System};
use tokio::io::{AsyncBufReadExt as _, AsyncRead, AsyncWrite, AsyncWriteExt as _, BufReader};
use tokio::sync::mpsc;

mod advanced;
mod cache;
mod files;
mod info;
mod look;
mod more;
pub(crate) mod net;
mod packages;
mod power;
mod printers;
mod procs;
mod scenes;
mod services;
mod session;
pub(crate) mod shell;
mod startup;
mod system;
pub(crate) mod tasks;
mod term;
mod trash;
mod trial;
mod tweaks;
mod users;
pub(crate) mod wall;
mod web;

/// Where a path as the pages write it (`C:/…`) really is.
pub(crate) fn local_path(text: &str) -> Option<std::path::PathBuf> {
    files::local(text).ok().flatten()
}

/// How often the board tells its state by itself, as `tahtapilot-yonetim`.
const EVERY: Duration = Duration::from_secs(3);
/// The longest line a request may be.
const LONGEST_LINE: usize = 1 << 20;

/// Why a request failed: a code the page has words for, and a detail.
#[derive(Debug)]
pub struct Failure {
    pub code: &'static str,
    pub detail: String,
}

impl Failure {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    /// The request itself is wrong.
    pub fn wrong(part: &str) -> Self {
        Self::new("istek", part)
    }

    pub fn io(e: &std::io::Error, at: impl std::fmt::Display) -> Self {
        use std::io::ErrorKind as Kind;
        let code = match e.kind() {
            Kind::NotFound => "yok",
            Kind::PermissionDenied => "izin",
            Kind::StorageFull | Kind::QuotaExceeded => "dolu",
            Kind::ReadOnlyFilesystem => "salt-okunur",
            Kind::AlreadyExists => "var",
            _ => "olmadi",
        };
        Self::new(code, format!("{at}: {e}"))
    }
}

pub type Answer = Result<Value, Failure>;

/// The dashboard's pages this board can fill (W.8): the others would only say
/// that they are not supported, so the program leaves them out.
const PAGES: [&str; 26] = [
    "overview",
    "screen",
    "files",
    "programs",
    "startup",
    "scenes",
    "tasks",
    "timers",
    "settings",
    "devices",
    "users",
    "power",
    "advanced",
    "tweaks",
    "system",
    "network",
    "wall",
    "web",
    "look",
    "health",
    "events",
    "disks",
    "processes",
    "services",
    "logs",
    "terminal",
];

/// The requests of the dashboard's buttons this board answers: the program
/// shows no button for another.
// `net.set`, `net.keep` and `net.back` are answered but not offered until they
// were tried on a real board: a wrong one can only be mended at the board.
const CAN: [&str; 111] = [
    "packages.store",
    "packages.plan",
    "packages.install",
    "packages.remove",
    "packages.seen",
    "proc.list",
    "proc.end",
    "proc.nice",
    "services.list",
    "services.show",
    "services.start",
    "services.stop",
    "services.restart",
    "services.enable",
    "services.disable",
    "files.places",
    "files.list",
    "files.new",
    "files.new-file",
    "files.rename",
    "files.move",
    "files.copy",
    "files.trash",
    "files.read",
    "files.size",
    "files.find",
    "files.text",
    "files.write",
    "files.open",
    "trash.list",
    "trash.restore",
    "trash.delete",
    "programs.list",
    "programs.open",
    "settings.get",
    "sound.set",
    "sound.test",
    "show.message",
    "show.page",
    "window.close",
    "window.kill",
    "power.lock",
    "power.restart",
    "power.off",
    "system.get",
    "system.name",
    "system.zone",
    "system.auto",
    "system.sync",
    "system.clock",
    "advanced.get",
    "advanced.screen",
    "advanced.sleep",
    "advanced.button",
    "advanced.notices",
    "advanced.hours",
    "advanced.pause",
    "tweaks.get",
    "tweaks.set",
    "health.get",
    "disks.get",
    "startup.get",
    "startup.set",
    "events.get",
    "logs.read",
    "users.get",
    "users.new",
    "users.password",
    "users.name",
    "users.admin",
    "users.lock",
    "users.delete",
    "printers.main",
    "printers.pause",
    "printers.resume",
    "printers.test",
    "printers.cancel",
    "login.get",
    "login.out",
    "login.set",
    "printers.get",
    "bluetooth.get",
    "wall.get",
    "wall.set",
    "wall.keep",
    "web.get",
    "web.set",
    "look.get",
    "look.small",
    "look.wallpaper",
    "look.style",
    "net.get",
    "net.check",
    "net.scan",
    "timers.list",
    "term.open",
    "tasks.get",
    "tasks.set",
    "tasks.run",
    "scene.get",
    "scene.set",
    "scene.run",
    // The kinds of step a scene may have here.
    "step.close",
    "step.program",
    "step.page",
    "step.file",
    "step.message",
    "step.volume",
    "step.mute",
    "step.wait",
    "step.lock",
];

/// Lifts what the pages laid on the computer itself, before the program goes.
pub fn leave() -> Result<(), String> {
    let tweaks = tweaks::leave();
    web::clear().and(tweaks)
}

/// What the requests share.
struct Shared {
    /// The desktop as it was last seen: who is at it and their windows.
    desktop: Mutex<Value>,
    /// The slow pages were already asked beforehand.
    warmed: AtomicBool,
    procs: Arc<procs::Watch>,
    terms: Arc<term::Terminals>,
    session: session::Cache,
}

/// Serves until the other end is gone; returns the program's exit status.
pub async fn serve<S>(stream: S) -> u32
where
    S: AsyncRead + AsyncWrite + Send + 'static,
{
    let (from, mut to) = tokio::io::split(stream);
    let mut lines = BufReader::new(from).lines();
    let probe = Arc::new(Mutex::new(Probe::new()));
    let shared = Arc::new(Shared {
        desktop: Mutex::new(unseen()),
        warmed: AtomicBool::new(false),
        procs: Arc::new(procs::Watch::new()),
        terms: Arc::new(term::Terminals::new(term::Shell::powershell())),
        session: session::Cache::default(),
    });
    // Looking at the desktop asks the helper; the status does not wait for it.
    let watching = tokio::spawn(watch_desktop(Arc::clone(&shared)));
    // Answers and tells of every request come back through one place, so
    // that a slow one holds up no other.
    let (said, mut heard) = mpsc::channel::<Value>(256);
    let ended = run(&mut to, &mut lines, &probe, &shared, &said, &mut heard).await;
    // Nothing is left running for a connection that is gone.
    watching.abort();
    shared.terms.close_all();
    ended
}

/// Before the first look: somebody may be there.
fn unseen() -> Value {
    json!({ "state": "open", "windows": null })
}

/// The pages Windows needs seconds for are asked before anyone opens them.
async fn warm() {
    info::warm().await;
    more::warm().await;
    let _ = services::answer("list", &Value::Null).await;
}

async fn watch_desktop(shared: Arc<Shared>) {
    loop {
        let seen = session::desktop().await;
        if let Ok(mut held) = shared.desktop.lock() {
            *held = seen;
        }
        tokio::time::sleep(EVERY * 2).await;
    }
}

async fn run<W, R>(
    to: &mut W,
    lines: &mut tokio::io::Lines<BufReader<R>>,
    probe: &Arc<Mutex<Probe>>,
    shared: &Arc<Shared>,
    said: &mpsc::Sender<Value>,
    heard: &mut mpsc::Receiver<Value>,
) -> u32
where
    W: AsyncWrite + Unpin,
    R: AsyncRead + Unpin,
{
    let mut tick = tokio::time::interval(EVERY);
    loop {
        tokio::select! {
            _ = tick.tick() => {
                let mut status = status(probe).await;
                if let Ok(seen) = shared.desktop.lock() {
                    status["desktop"] = seen.clone();
                }
                if say(to, &json!({ "tell": "status", "data": status })).await.is_err() {
                    return 0;
                }
            }
            Some(value) = heard.recv() => {
                if say(to, &value).await.is_err() {
                    return 0;
                }
            }
            line = lines.next_line() => match line {
                Ok(Some(line)) => request(&line, shared, said),
                _ => return 0,
            },
        }
    }
}

async fn say<W: AsyncWrite + Unpin>(to: &mut W, value: &Value) -> std::io::Result<()> {
    let mut line = value.to_string();
    line.push('\n');
    to.write_all(line.as_bytes()).await?;
    to.flush().await
}

/// Starts the work of one request line; its answer comes back through
/// `said`. What is typed into a terminal stays in its order and wants no
/// answer unless it has an id.
fn request(line: &str, shared: &Arc<Shared>, said: &mpsc::Sender<Value>) {
    if line.len() > LONGEST_LINE {
        return;
    }
    let Ok(asked) = serde_json::from_str::<Value>(line) else {
        return;
    };
    // The dashboard numbers its requests, the computer program names its own
    // ("pc-uyandirma") and waits a minute for the answer to that name.
    let id = asked["id"].clone();
    let wants = id.is_u64() || id.is_string();
    let what = asked["do"].as_str().unwrap_or_default().to_owned();
    if let Some(what) = what.strip_prefix("term.") {
        let tell = said.clone();
        let say = move |v: &Value| {
            let _ = tell.blocking_send(v.clone());
        };
        let answer = shared.terms.answer(what, &asked["with"], say);
        if wants {
            // Never dropped when another terminal floods the channel.
            let said = said.clone();
            tokio::spawn(async move {
                let _ = said.send(answered(&id, answer)).await;
            });
        }
        return;
    }
    if !wants {
        return;
    }
    // The dashboard numbers its requests; the one-time question of the
    // computer program does not read the pages.
    if id.is_u64() && !shared.warmed.swap(true, Ordering::Relaxed) {
        tokio::spawn(warm());
    }
    let (shared, said) = (Arc::clone(shared), said.clone());
    tokio::spawn(async move {
        let answer = answer(&shared, &what, &asked["with"]).await;
        let _ = said.send(answered(&id, answer)).await;
    });
}

fn answered(id: &Value, answer: Answer) -> Value {
    match answer {
        Ok(value) => json!({ "id": id, "ok": value }),
        Err(e) => json!({ "id": id, "error": e.code, "detail": e.detail }),
    }
}

async fn answer(shared: &Shared, what: &str, with: &Value) -> Answer {
    let (part, verb) = what.split_once('.').unwrap_or((what, ""));
    match part {
        "proc" => procs::answer(&shared.procs, verb, with).await,
        "services" => services::answer(verb, with).await,
        "files" if verb == "open" => session::open(with).await,
        "files" => {
            let home = if verb == "places" {
                shared.session.profile().await
            } else {
                None
            };
            files::answer(verb, with, home).await
        }
        "programs" if verb == "open" => session::program(with).await,
        "settings" if verb == "get" => Ok(session::settings().await),
        "sound" if verb == "set" => session::sound(with).await,
        "sound" if verb == "test" => session::sound_test(with).await,
        "show" if verb == "message" => session::message(with).await,
        "show" if verb == "page" => session::page(with).await,
        "window" if matches!(verb, "close" | "kill") => session::window(verb, with).await,
        "power" if verb == "lock" => session::ask(json!({ "do": "lock" })).await,
        "login" if verb == "out" => session::ask(json!({ "do": "logoff" })).await,
        "login" if verb == "set" => users::answer("auto", with).await,
        "trash" => {
            let (verb, with) = (verb.to_owned(), with.clone());
            tokio::task::spawn_blocking(move || trash::answer(&verb, &with))
                .await
                .map_err(|e| Failure::new("program", e.to_string()))?
        }
        "startup" => startup::answer(verb, with).await,
        "advanced" => advanced::answer(verb, with).await,
        "tweaks" => tweaks::answer(verb, with).await,
        "system" if verb != "get" => system::answer(verb, with).await,
        "system" | "health" | "disks" | "programs" | "events" | "logs" => {
            info::answer(part, verb, with).await
        }
        "power" if matches!(verb, "restart" | "off") => power::answer(verb).await,
        "tasks" if verb == "get" => tasks::status(),
        "tasks" if verb == "set" => tasks::set(with),
        "tasks" if verb == "run" => tasks::run_now(with),
        "scene" => scenes::answer(verb, with).await,
        "users"
            if matches!(
                verb,
                "new" | "password" | "name" | "admin" | "lock" | "delete"
            ) =>
        {
            users::answer(verb, with).await
        }
        "packages" => packages::answer(verb, with).await,
        "printers" if matches!(verb, "main" | "pause" | "resume" | "test" | "cancel") => {
            printers::answer(verb, with).await
        }
        "wall" if matches!(verb, "set" | "keep") => wall::answer(verb, with).await,
        "web" => web::answer(verb, with).await,
        "look" => look::answer(verb, with).await,
        "wall" if verb == "get" => {
            let mut said = more::answer(part, verb).await?;
            said["trial"] = json!(wall::waiting().await);
            Ok(said)
        }
        "users" | "login" | "printers" | "bluetooth" | "timers"
            if verb == "get" || verb == "list" =>
        {
            more::answer(part, verb).await
        }
        "net" if matches!(verb, "set" | "keep" | "back" | "check") => net::answer(verb, with).await,
        "net" if verb == "get" => {
            let mut said = more::answer(part, verb).await?;
            said["trial"] = net::waiting().await;
            Ok(said)
        }
        "net" if verb == "scan" => more::answer(part, verb).await,
        _ => Err(Failure::new("desteklenmiyor", what)),
    }
}

/// What `sysinfo` keeps between two readings. A part it cannot make is
/// left out of the reading, never made up.
struct Probe {
    system: Option<System>,
    networks: Option<Networks>,
    /// Processor time counted the way `/proc/stat` is: all, and idle.
    cpu: [u64; 2],
}

impl Probe {
    fn new() -> Self {
        let refresh = RefreshKind::nothing().with_memory(MemoryRefreshKind::everything());
        Self {
            system: System::new_with_specifics(refresh).ok(),
            networks: Networks::new_with_refreshed_list().ok(),
            cpu: [0, 0],
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a thousand at most, after the percentage is held to 0 to 100"
    )]
    fn read(&mut self) -> Value {
        let mut memory = [0, 0];
        if let Some(system) = &mut self.system {
            system.refresh_cpu_usage();
            system.refresh_memory();
            let busy = f64::from(system.global_cpu_usage()).clamp(0.0, 100.0);
            // A thousand ticks for each reading, as many idle as the processor was.
            self.cpu[0] += 1000;
            self.cpu[1] += (1000.0 - busy * 10.0).round() as u64;
            memory = [system.total_memory(), system.available_memory()];
        }
        let mut net = [0_u64, 0];
        if let Some(networks) = &mut self.networks {
            networks.refresh(true);
            for (_, data) in &*networks {
                net[0] += data.total_received();
                net[1] += data.total_transmitted();
            }
        }
        json!({
            "cpu": self.cpu,
            "heat": null,
            "memory": memory,
            "disk": system_disk(),
            "up": System::uptime().ok(),
            "net": net,
            "desktop": unseen(),
            "os": "windows",
            "pages": PAGES,
            "can": CAN.as_slice(),
            "job": packages::job(),
        })
    }
}

/// Whole and free bytes of the drive Windows is on.
fn system_disk() -> Option<[u64; 2]> {
    let root = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let disks = Disks::new_with_refreshed_list().ok()?;
    let disk = disks.iter().find(|d| {
        let mount = d.mount_point().to_string_lossy();
        mount
            .trim_end_matches(std::path::MAIN_SEPARATOR)
            .eq_ignore_ascii_case(&root)
    })?;
    Some([disk.total_space(), disk.available_space()])
}

async fn status(probe: &Arc<Mutex<Probe>>) -> Value {
    let probe = Arc::clone(probe);
    tokio::task::spawn_blocking(move || {
        probe
            .lock()
            .map_or_else(|e| e.into_inner().read(), |mut p| p.read())
    })
    .await
    .unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn ask(line: &str) -> Value {
        let shared = Arc::new(Shared {
            desktop: Mutex::new(unseen()),
            warmed: AtomicBool::new(false),
            procs: Arc::new(procs::Watch::new()),
            terms: Arc::new(term::Terminals::new(term::Shell::powershell())),
            session: session::Cache::default(),
        });
        let (said, mut heard) = mpsc::channel(8);
        request(line, &shared, &said);
        tokio::time::timeout(Duration::from_secs(60), heard.recv())
            .await
            .unwrap()
            .unwrap()
    }

    #[tokio::test]
    async fn a_request_with_no_twin_is_answered_that_it_is_not_supported() {
        let said = ask(r#"{"id":7,"do":"bluetooth.find","with":{}}"#).await;
        assert_eq!(said["id"], 7);
        assert_eq!(said["error"], "desteklenmiyor");
        assert_eq!(said["detail"], "bluetooth.find");
    }

    #[tokio::test]
    async fn the_computer_programs_named_request_is_answered_too() {
        let said = ask(r#"{"id":"pc-uyandirma","do":"wake.ready","with":{}}"#).await;
        assert_eq!(said["id"], "pc-uyandirma");
        assert_eq!(said["error"], "desteklenmiyor");
    }

    #[tokio::test]
    async fn what_is_no_request_or_wants_no_answer_gets_none() {
        let shared = Arc::new(Shared {
            desktop: Mutex::new(unseen()),
            warmed: AtomicBool::new(false),
            procs: Arc::new(procs::Watch::new()),
            terms: Arc::new(term::Terminals::new(term::Shell::powershell())),
            session: session::Cache::default(),
        });
        let (said, mut heard) = mpsc::channel(8);
        request("not json", &shared, &said);
        request(r#"{"do":"files.list","with":{"path":"/"}}"#, &shared, &said);
        request(&" ".repeat(LONGEST_LINE + 1), &shared, &said);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(heard.try_recv().is_err());
    }

    #[test]
    fn what_it_offers_is_what_the_list_says() {
        let list = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../contracts/yonetim-istekler.json"
        );
        let list = std::fs::read(list).unwrap();
        let list: std::collections::BTreeMap<String, Value> =
            serde_json::from_slice(&list).unwrap();
        let ours = |one: &Value| {
            let by = one["by"].as_array().unwrap();
            by.iter().any(|b| b == "windows")
        };
        let ours = list.iter().filter(|(_, one)| ours(one));
        let ours: Vec<&str> = ours.map(|(name, _)| name.as_str()).collect();
        // The kinds of step are no requests.
        let mut can: Vec<&str> = CAN
            .into_iter()
            .filter(|c| !c.starts_with("step."))
            .collect();
        can.sort_unstable();
        assert_eq!(can, ours);
    }

    #[tokio::test]
    async fn the_board_tells_its_state_by_itself_and_answers_requests_at_once() {
        let (mine, theirs) = tokio::io::duplex(1 << 16);
        let serving = tokio::spawn(serve(theirs));
        let (read, mut write) = tokio::io::split(mine);
        let mut lines = BufReader::new(read).lines();
        write
            .write_all(b"{\"id\":1,\"do\":\"proc.list\"}\n{\"id\":2,\"do\":\"files.list\",\"with\":{\"path\":\"/\"}}\n")
            .await
            .unwrap();
        let mut seen = (false, false, false);
        while let Some(line) = lines.next_line().await.unwrap() {
            let value: Value = serde_json::from_str(&line).unwrap();
            if value["tell"] == "status" {
                let data = &value["data"];
                assert!(data["memory"][0].as_u64().unwrap() > 0);
                assert!(data["cpu"].is_array() && data["net"].is_array());
                assert!(
                    data["pages"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|p| p == "files")
                );
                let can = data["can"].as_array().unwrap();
                assert!(can.iter().any(|v| v == "files.list"));
                assert!(can.iter().all(|v| v != "printers.add"));
                // Somebody, or nobody: the test machine has no helper running.
                assert!(matches!(
                    data["desktop"]["state"].as_str(),
                    Some("open" | "out")
                ));
                seen.0 = true;
            } else if value["id"] == 1 {
                assert!(value["ok"]["rows"].as_array().unwrap().len() > 10);
                seen.1 = true;
            } else if value["id"] == 2 {
                assert_eq!(value["ok"]["path"], "/");
                seen.2 = true;
            }
            if seen == (true, true, true) {
                break;
            }
        }
        assert_eq!(seen, (true, true, true));
        drop(write);
        drop(lines);
        assert_eq!(serving.await.unwrap(), 0);
    }
}
