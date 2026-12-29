//! What the strip says and does: files on their way, an offer to fetch what
//! was copied on the board, and how a transfer ended.

use std::{
    collections::VecDeque,
    fmt::Write as _,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use crate::{
    carry::{Carrier, Job, Step, Target},
    log, pack,
    paint::{Strip, Tone},
};

/// Long, because x11vnc tells of the same text only once: copying the same
/// file again brings no second offer.
const OFFER_TIME: Duration = Duration::from_secs(60);
const ARRIVED_TIME: Duration = Duration::from_secs(8);
const FAILED_TIME: Duration = Duration::from_secs(20);
/// How every warning before the window closes ends.
pub const LEAVE: &str = "çıkmak için pencereyi yeniden kapatın";
pub const WARNED_TIME: Duration = Duration::from_secs(6);
/// The window is hidden by then; removing many files takes a while.
const END_LIMIT: Duration = Duration::from_secs(10);
/// The speed of the first seconds says nothing yet.
const GUESS_AFTER: Duration = Duration::from_secs(4);

type Tell = Arc<dyn Fn(u64, Step) + Send + Sync>;

pub struct Files {
    shell: Vec<String>,
    into: PathBuf,
    /// Passes a transfer's steps to the window's thread, with its number.
    tell: Tell,
    queue: VecDeque<Job>,
    /// Copied on the board while something else was shown.
    copied: Option<Job>,
    show: Show,
    number: u64,
    /// A transfer of this row left something out.
    partly: bool,
    /// How the sending to several boards goes that is running.
    round: Option<Round>,
    sendings: u64,
    /// What is said at the end of this row.
    owed: Vec<(String, Ended)>,
    /// Cancelled, and perhaps still clearing up.
    ending: Vec<Carrier>,
}

/// How one sending to several boards went so far.
struct Round {
    sending: u64,
    title: String,
    /// The boards it reached.
    well: Vec<String>,
    /// Each reason with the boards it stopped.
    failed: Vec<(String, Vec<String>)>,
    partly: bool,
}

impl Round {
    fn new(job: &Job, sending: u64) -> Self {
        Self {
            sending,
            title: job.title(),
            well: Vec::new(),
            failed: Vec::new(),
            partly: false,
        }
    }

    fn failed(&mut self, board: String, why: String) {
        match self.failed.iter_mut().find(|(reason, _)| *reason == why) {
            Some((_, boards)) => boards.push(board),
            None => self.failed.push((why, vec![board])),
        }
    }

    /// One sentence for all of its boards; with a reason for each failure.
    fn said(&self) -> String {
        let mut text = self.title.clone();
        match (self.well.as_slice(), self.failed.is_empty()) {
            ([], _) => text += " gönderilemedi.",
            ([one], true) => {
                let _ = write!(text, " “{one}” tahtasının masaüstünde.");
            }
            (well, _) => {
                let _ = write!(text, " {} tahtanın masaüstünde.", well.len());
            }
        }
        if self.partly {
            text += " Bazı dosyalar atlandı.";
        }
        for (why, boards) in &self.failed {
            let _ = write!(text, " Gönderilemeyen: {}. {why}", boards.join(", "));
        }
        text
    }
}

enum Show {
    Nothing,
    Running {
        job: Job,
        since: Instant,
        done: u64,
        total: u64,
        /// The window was asked to close in the meantime.
        warned: Option<Instant>,
        carrier: Carrier,
    },
    Offer {
        job: Job,
        until: Instant,
    },
    Arrived {
        text: String,
        /// What to show in the computer's file manager.
        here: Option<PathBuf>,
        until: Instant,
    },
    Failed {
        text: String,
        /// Nothing when it stays until it was read.
        until: Option<Instant>,
    },
}

/// How something ended that is told at the end of the row; the worst counts.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Ended {
    Partly,
    Failed,
    /// Not on every board: a long round, that perhaps nobody watched.
    Missed,
}

impl Files {
    pub fn new(shell: Vec<String>, into: PathBuf, tell: Tell) -> Self {
        Self {
            shell,
            into,
            tell,
            queue: VecDeque::new(),
            copied: None,
            show: Show::Nothing,
            number: 0,
            partly: false,
            round: None,
            sendings: 0,
            owed: Vec::new(),
            ending: Vec::new(),
        }
    }

    /// Files of this computer for that folder of the board, or its desktop.
    pub fn send(&mut self, paths: Vec<PathBuf>, to: Option<String>) {
        self.add(Job::ToBoard(paths, to));
    }

    /// Files of this computer for the desktops of several boards, one board
    /// after another.
    pub fn send_to(&mut self, paths: &[PathBuf], boards: Vec<Target>) {
        self.sendings += 1;
        for to in boards {
            self.add(Job::ToOther {
                paths: paths.to_vec(),
                to,
                sending: self.sendings,
            });
        }
    }

    /// Files of the board for this computer. Pressed twice they come once.
    pub fn fetch(&mut self, paths: Vec<String>) {
        let job = Job::FromBoard(paths);
        let comes = matches!(&self.show, Show::Running { job: now, .. } if *now == job);
        if !comes && !self.queue.contains(&job) {
            self.add(job);
        }
    }

    /// Text was copied on the board; `paths` if it was files.
    pub fn copied(&mut self, paths: Option<Vec<String>>) {
        let job = paths.map(Job::FromBoard);
        match (&self.show, job) {
            (Show::Nothing | Show::Offer { .. }, Some(job)) => self.offer(job),
            (Show::Offer { .. }, None) => self.show = Show::Nothing,
            (_, job) => self.copied = job,
        }
    }

    fn offer(&mut self, job: Job) {
        let until = Instant::now() + OFFER_TIME;
        self.show = Show::Offer { job, until };
    }

    fn add(&mut self, job: Job) {
        // The board will not tell of these files again.
        if let Show::Offer { job, .. } = &self.show {
            self.copied = Some(job.clone());
        }
        self.queue.push_back(job);
        if !self.busy() {
            self.next();
        }
    }

    /// Starts what waits, if anything does.
    fn next(&mut self) -> bool {
        let Some(job) = self.queue.pop_front() else {
            return false;
        };
        if let Job::ToOther { sending, .. } = job
            && self.round.as_ref().is_none_or(|r| r.sending != sending)
        {
            self.round = Some(Round::new(&job, sending));
        }
        self.number += 1;
        let (number, tell) = (self.number, Arc::clone(&self.tell));
        let carrier = Carrier::start(
            self.shell.clone(),
            job.clone(),
            self.into.clone(),
            move |step| tell(number, step),
        );
        self.show = Show::Running {
            job,
            since: Instant::now(),
            done: 0,
            total: 0,
            warned: None,
            carrier,
        };
        true
    }

    /// Whether the row goes on with the sending that runs.
    fn goes_on(&self) -> bool {
        let running = self.round.as_ref().map(|r| r.sending);
        matches!(self.queue.front(), Some(Job::ToOther { sending, .. }) if Some(*sending) == running)
    }

    /// A job for one of several boards has ended. The others are no reason
    /// to stop: each has a way of its own.
    fn one_of_several(&mut self, board: String, end: Result<bool, String>) {
        let Some(round) = &mut self.round else { return };
        match end {
            Ok(partly) => {
                round.well.push(board);
                round.partly |= partly;
            }
            Err(why) => {
                log::write(&format!("files not carried to {board}: {why}"));
                round.failed(board, why);
            }
        }
        if self.goes_on() {
            self.next();
        } else {
            self.round_over("");
        }
    }

    /// Goes on with the row, or says how it ended.
    fn round_over(&mut self, rest: &str) {
        let Some(mut round) = self.round.take() else {
            return;
        };
        if self.queue.is_empty() {
            round.partly |= std::mem::take(&mut self.partly);
        }
        let text = round.said() + rest;
        let missed = !round.failed.is_empty();
        // More than that all went well is not lost when the row goes on.
        if missed || round.partly || !rest.is_empty() {
            let how = if missed { Ended::Missed } else { Ended::Partly };
            self.owed.push((text, how));
            self.next_or(None);
            return;
        }
        self.next_or(Some(Show::Arrived {
            text,
            here: None,
            until: Instant::now() + ARRIVED_TIME,
        }));
    }

    /// Starts what waits. At the end of the row stands `ended`, with what is
    /// still to be said of the way there.
    fn next_or(&mut self, ended: Option<Show>) {
        if self.next() {
            return;
        }
        self.partly = false;
        if self.owed.is_empty() {
            match ended {
                Some(ended) => self.show = ended,
                None => self.rest(),
            }
            return;
        }
        let owed = std::mem::take(&mut self.owed);
        let worst = owed.iter().map(|(_, how)| *how).max();
        let mut all: Vec<_> = owed.into_iter().map(|(text, _)| text).collect();
        let mut path = None;
        if let Some(Show::Arrived { text, here, .. }) = ended {
            all.push(text);
            path = here;
        }
        let text = all.join(" ");
        let now = Instant::now();
        self.show = match worst {
            Some(Ended::Missed) => Show::Failed { text, until: None },
            Some(Ended::Failed) => Show::Failed {
                text,
                until: Some(now + FAILED_TIME),
            },
            _ => Show::Arrived {
                text,
                here: path,
                until: now + ARRIVED_TIME,
            },
        };
    }

    /// The strip is free again.
    fn rest(&mut self) {
        self.show = Show::Nothing;
        self.partly = false;
        if let Some(job) = self.copied.take() {
            self.offer(job);
        }
    }

    pub const fn busy(&self) -> bool {
        matches!(self.show, Show::Running { .. })
    }

    /// Its row says that closing the window ends it.
    pub const fn warns(&self) -> bool {
        matches!(
            self.show,
            Show::Running {
                warned: Some(_),
                ..
            }
        )
    }

    /// Whether closing the window can go on; the first time it would end a
    /// transfer it only warns.
    pub fn may_close(&mut self) -> bool {
        match &mut self.show {
            Show::Running {
                warned: warned @ None,
                ..
            } => {
                *warned = Some(Instant::now() + WARNED_TIME);
                false
            }
            _ => true,
        }
    }

    /// The window closes: nothing half done stays behind.
    pub fn end(&self) {
        let until = Instant::now() + END_LIMIT;
        if let Show::Running { carrier, .. } = &self.show {
            carrier.cancel();
            carrier.wait(until);
        }
        self.ending.iter().for_each(|c| c.wait(until));
    }

    /// A transfer's step; one that was cancelled is no longer ours.
    pub fn step(&mut self, number: u64, step: Step) {
        let Show::Running {
            job, done, total, ..
        } = &mut self.show
        else {
            return;
        };
        if number != self.number {
            return;
        }
        match step {
            Step::Moved { done: d, total: t } => (*done, *total) = (d, t),
            Step::Arrived { files, partly } => {
                if let Job::ToOther { to, .. } = job {
                    let board = to.name.clone();
                    return self.one_of_several(board, Ok(partly));
                }
                self.partly |= partly;
                let ended = arrived(job, files, self.partly);
                self.next_or(Some(ended));
            }
            Step::Failed(why) => {
                if let Job::ToOther { to, .. } = job {
                    let board = to.name.clone();
                    return self.one_of_several(board, Err(why));
                }
                let verb = match job {
                    Job::ToBoard(..) | Job::ToOther { .. } => "gönderilemedi",
                    Job::FromBoard(_) => "indirilemedi",
                };
                let mut text = format!("{} {verb}. {why}", job.title());
                self.partly = false;
                // The rest would most likely fail the same way, one by one;
                // what is for several boards goes another way.
                let waited = self.queue.len();
                self.queue.retain(|j| matches!(j, Job::ToOther { .. }));
                if self.queue.len() < waited {
                    text += " Sıradakiler iptal edildi.";
                }
                self.owed.push((text, Ended::Failed));
                self.next_or(None);
            }
        }
    }

    /// When the strip next changes by itself.
    pub const fn until(&self) -> Option<Instant> {
        match &self.show {
            Show::Nothing => None,
            Show::Running { warned, .. } => *warned,
            Show::Offer { until, .. } | Show::Arrived { until, .. } => Some(*until),
            Show::Failed { until, .. } => *until,
        }
    }

    /// Something moves on the strip.
    pub const fn waiting(&self) -> bool {
        matches!(self.show, Show::Running { total: 0, .. })
    }

    pub fn expire(&mut self, now: Instant) {
        if self.until().is_none_or(|until| until > now) {
            return;
        }
        match &mut self.show {
            Show::Running { warned, .. } => *warned = None,
            _ => self.rest(),
        }
    }

    pub fn strip(&self) -> Option<Strip> {
        Some(match &self.show {
            Show::Nothing => return None,
            Show::Running {
                warned: Some(_), ..
            } => Strip {
                text: format!("Aktarım sürüyor. İptal edip {LEAVE}."),
                tone: Tone::Failed,
                buttons: &[],
            },
            Show::Running {
                job,
                since,
                done,
                total,
                ..
            } => Strip {
                text: running(job, *done, *total, since.elapsed()),
                tone: Tone::Busy(part(*done, *total)),
                buttons: &["İptal"],
            },
            Show::Offer { job, .. } => Strip {
                text: format!("Tahtada kopyalandı: {}", job.title()),
                tone: Tone::Plain,
                buttons: &["Bilgisayara indir", "Kapat"],
            },
            Show::Arrived { text, here, .. } => Strip {
                text: text.clone(),
                tone: Tone::Done,
                buttons: if here.is_some() {
                    &["Klasörü aç", "Kapat"]
                } else {
                    &["Kapat"]
                },
            },
            Show::Failed { text, .. } => Strip {
                text: text.clone(),
                tone: Tone::Failed,
                buttons: &["Kapat"],
            },
        })
    }

    /// The strip's button number `i` was pressed.
    pub fn press(&mut self, i: usize) {
        match std::mem::replace(&mut self.show, Show::Nothing) {
            Show::Running { carrier, .. } => {
                carrier.cancel();
                self.ending.retain(|c| !c.finished());
                self.ending.push(carrier);
                // With it goes the rest of the same sending.
                while self.goes_on() {
                    self.queue.pop_front();
                }
                match self.round.take() {
                    // What has arrived stays there.
                    Some(round) if !(round.well.is_empty() && round.failed.is_empty()) => {
                        self.round = Some(round);
                        self.round_over(" Kalanlar iptal edildi.");
                    }
                    _ => self.next_or(None),
                }
            }
            Show::Offer { job, .. } if i == 0 => self.add(job),
            Show::Arrived {
                here: Some(path), ..
            } if i == 0 => {
                show_in_folder(&path);
                self.rest();
            }
            _ => self.rest(),
        }
    }
}

fn arrived(job: &Job, files: Vec<PathBuf>, partly: bool) -> Show {
    let name = match files.as_slice() {
        [one] => pack::short(&pack::display_name(one)),
        _ => job.title(),
    };
    let (place, here) = match job {
        Job::ToBoard(_, None) | Job::ToOther { .. } => ("tahtanın masaüstünde".to_owned(), None),
        Job::ToBoard(_, Some(to)) => {
            let folder = to.trim_end_matches('/').rsplit('/').next();
            let folder = pack::short(folder.filter(|f| !f.is_empty()).unwrap_or("/"));
            (format!("tahtada, “{folder}” klasöründe"), None)
        }
        Job::FromBoard(_) => (
            "İndirilenler klasöründe".to_owned(),
            files.into_iter().next(),
        ),
    };
    let rest = if partly {
        " Bazı dosyalar atlandı."
    } else {
        ""
    };
    Show::Arrived {
        text: format!("{name} {place}.{rest}"),
        here,
        until: Instant::now() + ARRIVED_TIME,
    }
}

#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "a share of a line"
)]
fn part(done: u64, total: u64) -> Option<f32> {
    (total > 0).then(|| (done as f64 / total as f64) as f32)
}

fn running(job: &Job, done: u64, total: u64, since: Duration) -> String {
    let mut text = job.title();
    match job {
        Job::ToBoard(..) => text += " tahtaya gönderiliyor",
        Job::ToOther { to, .. } => {
            let _ = write!(text, " “{}” tahtasına gönderiliyor", pack::short(&to.name));
        }
        Job::FromBoard(_) => text += " bilgisayara indiriliyor",
    }
    if total == 0 {
        return text;
    }
    if done >= total {
        // Written here, but still on its way through the tunnel.
        return text + " · tamamlanıyor";
    }
    let percent = u128::from(done) * 100 / u128::from(total);
    let _ = write!(text, " · %{percent}");
    if since >= GUESS_AFTER && done > 0 {
        let left = since.as_millis() * u128::from(total - done) / u128::from(done);
        let minutes = (left + 30_000) / 60_000;
        if minutes > 0 {
            let _ = write!(text, " · yaklaşık {minutes} dakika kaldı");
        }
    }
    text
}

/// The user's downloads folder, also when it was moved.
pub fn downloads() -> PathBuf {
    folder("{374DE290-123F-4565-9164-39C4925E467B}", "Downloads")
}

/// Where the recordings go, in the user's videos folder.
pub fn recordings() -> PathBuf {
    folder("My Video", "Videos").join("Tahta kayıtları")
}

/// Where the pictures of the board's screen go, in the user's own pictures.
pub fn pictures() -> PathBuf {
    folder("My Pictures", "Pictures").join("Tahta görüntüleri")
}

fn folder(key: &str, usual: &str) -> PathBuf {
    let home = std::env::home_dir().unwrap_or_else(std::env::temp_dir);
    moved(&home, key).unwrap_or_else(|| home.join(usual))
}

#[cfg(windows)]
fn moved(home: &Path, key: &str) -> Option<PathBuf> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    const FOLDERS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders";
    let path: String = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(FOLDERS)
        .and_then(|folders| folders.get_value(key))
        .ok()?;
    let path = PathBuf::from(path.replace("%USERPROFILE%", &home.to_string_lossy()));
    (path.is_absolute() && path.is_dir()).then_some(path)
}

#[cfg(not(windows))]
const fn moved(_: &Path, _: &str) -> Option<PathBuf> {
    None
}

/// Opens the folder with the file selected.
pub fn show_in_folder(path: &Path) {
    #[cfg(windows)]
    let started = {
        use std::os::windows::process::CommandExt as _;
        // Explorer reads its command line itself, not as arguments. A file
        // name here has no quotation mark.
        std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .spawn()
    };
    #[cfg(not(windows))]
    let started = std::process::Command::new("xdg-open")
        .arg(path.parent().unwrap_or(path))
        .spawn();
    if let Err(e) = started {
        log::write(&format!("{}: {e}", path.display()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing is started: the program does not exist, and what it would say
    /// goes nowhere.
    fn files() -> Files {
        let into = std::env::temp_dir().join("tahta-ekran-test");
        Files::new(
            vec!["olmayan-program".to_owned()],
            into,
            Arc::new(|_, _| ()),
        )
    }

    fn text(files: &Files) -> String {
        files.strip().map_or_default(|s| s.text)
    }

    fn arrive(name: &str) -> Step {
        Step::Arrived {
            files: vec![PathBuf::from(name)],
            partly: false,
        }
    }

    #[test]
    fn dropped_files_go_one_batch_after_another() {
        let mut f = files();
        f.send(vec!["a.pdf".into()], None);
        f.send(vec!["b.pdf".into(), "c.pdf".into()], None);
        assert_eq!(text(&f), "a.pdf tahtaya gönderiliyor");
        f.step(1, Step::Moved { done: 3, total: 10 });
        assert_eq!(text(&f), "a.pdf tahtaya gönderiliyor · %30");
        f.step(1, arrive("a.pdf"));
        assert_eq!(text(&f), "2 öğe tahtaya gönderiliyor");
        // Late news of the first one.
        f.step(1, Step::Failed("x".to_owned()));
        assert!(f.busy());
        f.step(
            2,
            Step::Arrived {
                files: vec!["b.pdf".into(), "c.pdf".into()],
                partly: false,
            },
        );
        assert_eq!(text(&f), "2 öğe tahtanın masaüstünde.");
        f.expire(Instant::now() + ARRIVED_TIME);
        assert!(f.strip().is_none());
    }

    #[test]
    fn the_name_the_board_gave_is_the_one_shown() {
        let mut f = files();
        f.send(vec!["ödev.pdf".into()], None);
        f.step(1, arrive("ödev (2).pdf"));
        assert_eq!(text(&f), "ödev (2).pdf tahtanın masaüstünde.");
    }

    #[test]
    fn copied_files_are_offered_and_fetched() {
        let mut f = files();
        f.copied(Some(vec!["/home/a/ödev.pdf".to_owned()]));
        assert_eq!(text(&f), "Tahtada kopyalandı: ödev.pdf");
        // Then some text was copied: the files are no longer meant.
        f.copied(None);
        assert!(f.strip().is_none());
        f.copied(Some(vec!["/home/a/ödev.pdf".to_owned()]));
        f.press(0);
        assert_eq!(text(&f), "ödev.pdf bilgisayara indiriliyor");
        // Copied meanwhile: offered once the strip is free.
        f.copied(Some(vec!["/home/a/b".to_owned()]));
        f.step(1, arrive("/d/ödev.pdf"));
        assert_eq!(text(&f), "ödev.pdf İndirilenler klasöründe.");
        assert_eq!(f.strip().unwrap().buttons, ["Klasörü aç", "Kapat"]);
        f.press(1);
        assert_eq!(text(&f), "Tahtada kopyalandı: b");
    }

    #[test]
    fn files_asked_for_twice_come_once() {
        let mut f = files();
        let paths = |name: &str| vec![format!("/home/a/{name}")];
        for name in ["a", "a", "b", "b", "a"] {
            f.fetch(paths(name));
        }
        f.step(1, arrive("/d/a"));
        assert_eq!(text(&f), "b bilgisayara indiriliyor");
        f.step(2, arrive("/d/b"));
        assert!(!f.busy());
        // Asked for anew, it comes anew.
        f.fetch(paths("b"));
        assert!(f.busy());
    }

    #[test]
    fn closing_waits_for_a_cancelled_transfer_too() {
        let own = std::env::current_exe().unwrap();
        let shell = [
            own.to_str().unwrap(),
            "--ignored",
            "--exact",
            "carry::tests::sleeper",
        ];
        let into = pack::tests::scratch();
        let mut f = Files::new(
            shell.map(str::to_owned).to_vec(),
            into.path().to_owned(),
            Arc::new(|_, _| ()),
        );
        let half_done = || std::fs::read_dir(into.path()).unwrap().count();
        f.copied(Some(vec!["/home/a/b".to_owned()]));
        f.press(0);
        while half_done() == 0 {
            std::thread::sleep(Duration::from_millis(5));
        }
        f.press(0);
        assert!(!f.busy());
        f.end();
        assert_eq!(half_done(), 0);
    }

    #[test]
    fn an_offer_waits_while_dropped_files_go() {
        let mut f = files();
        f.copied(Some(vec!["/home/a/b".to_owned()]));
        f.send(vec!["c".into()], None);
        assert_eq!(text(&f), "c tahtaya gönderiliyor");
        f.step(1, arrive("c"));
        f.press(0);
        assert_eq!(text(&f), "Tahtada kopyalandı: b");
    }

    #[test]
    fn what_was_left_out_is_said_at_the_end_of_the_row() {
        let mut f = files();
        f.send(vec!["a".into()], None);
        f.send(vec!["b".into()], None);
        let files = vec![PathBuf::from("a")];
        f.step(
            1,
            Step::Arrived {
                files,
                partly: true,
            },
        );
        f.step(2, arrive("b"));
        assert_eq!(text(&f), "b tahtanın masaüstünde. Bazı dosyalar atlandı.");
        f.press(0);
        f.send(vec!["c".into()], None);
        f.step(3, arrive("c"));
        assert_eq!(text(&f), "c tahtanın masaüstünde.");
    }

    #[test]
    fn closing_warns_once_while_something_runs() {
        let mut f = files();
        assert!(f.may_close());
        f.send(vec!["a".into()], None);
        assert!(!f.may_close());
        assert!(text(&f).starts_with("Aktarım sürüyor."));
        assert!(f.may_close());
        f.expire(Instant::now() + WARNED_TIME);
        assert!(f.busy());
        assert!(!f.may_close());
    }

    #[test]
    fn a_failure_stops_the_rest_and_cancelling_does_not() {
        let mut f = files();
        f.send(vec!["a".into()], None);
        f.send(vec!["b".into()], None);
        f.press(0);
        assert_eq!(text(&f), "b tahtaya gönderiliyor");
        f.send(vec!["c".into()], None);
        f.step(2, Step::Failed("Tahtada yer kalmadı.".to_owned()));
        assert_eq!(
            text(&f),
            "b gönderilemedi. Tahtada yer kalmadı. Sıradakiler iptal edildi."
        );
        f.press(0);
        assert!(f.strip().is_none());
    }

    fn targets(names: &[&str]) -> Vec<Target> {
        let target = |name: &&str| Target {
            name: (*name).to_owned(),
            shell: vec!["olmayan-program".to_owned()],
        };
        names.iter().map(target).collect()
    }

    fn fail(why: &str) -> Step {
        Step::Failed(why.to_owned())
    }

    #[test]
    fn one_board_that_fails_does_not_stop_the_others() {
        let mut f = files();
        f.send_to(
            &["ödev.pdf".into()],
            targets(&["3-A sınıfı", "4-A sınıfı", "3-B sınıfı"]),
        );
        f.step(1, Step::Moved { done: 3, total: 10 });
        assert_eq!(
            text(&f),
            "ödev.pdf “3-A sınıfı” tahtasına gönderiliyor · %30"
        );
        f.step(1, arrive("ödev.pdf"));
        f.step(2, fail("Tahtada oturum açık değil."));
        assert_eq!(text(&f), "ödev.pdf “3-B sınıfı” tahtasına gönderiliyor");
        f.step(3, arrive("ödev (2).pdf"));
        assert_eq!(
            text(&f),
            "ödev.pdf 2 tahtanın masaüstünde. Gönderilemeyen: 4-A sınıfı. Tahtada oturum açık değil."
        );
        assert_eq!(f.strip().unwrap().tone, Tone::Failed);
        // It waits until it was read.
        assert_eq!(f.until(), None);
        f.expire(Instant::now() + FAILED_TIME * 100);
        assert_eq!(f.strip().unwrap().tone, Tone::Failed);
        f.press(0);
        assert!(f.strip().is_none());
    }

    #[test]
    fn several_boards_end_in_one_sentence() {
        let mut f = files();
        f.send_to(&["a.pdf".into()], targets(&["A", "B", "C"]));
        for n in 1..=3 {
            f.step(n, arrive("a.pdf"));
        }
        assert_eq!(text(&f), "a.pdf 3 tahtanın masaüstünde.");
        assert_eq!(f.strip().unwrap().tone, Tone::Done);
        f.send_to(&["b.pdf".into()], targets(&["A"]));
        f.step(4, arrive("b.pdf"));
        assert_eq!(text(&f), "b.pdf “A” tahtasının masaüstünde.");
        f.send_to(&["c.pdf".into()], targets(&["A", "B", "C"]));
        f.step(5, fail("Neden."));
        f.step(6, fail("Başka."));
        f.step(7, fail("Neden."));
        assert_eq!(
            text(&f),
            "c.pdf gönderilemedi. Gönderilemeyen: A, C. Neden. Gönderilemeyen: B. Başka."
        );
    }

    #[test]
    fn cancelling_ends_that_sending_and_no_other() {
        let mut f = files();
        f.send_to(&["a.pdf".into()], targets(&["A", "B", "C"]));
        f.send_to(&["b.pdf".into()], targets(&["A"]));
        f.press(0);
        assert_eq!(text(&f), "b.pdf “A” tahtasına gönderiliyor");
        f.press(0);
        assert!(f.strip().is_none());
        // What has arrived by then is told.
        f.send_to(&["c.pdf".into()], targets(&["A", "B", "C"]));
        f.step(3, arrive("c.pdf"));
        f.press(0);
        assert_eq!(
            text(&f),
            "c.pdf “A” tahtasının masaüstünde. Kalanlar iptal edildi."
        );
        assert!(!f.busy());
    }

    #[test]
    fn what_is_more_than_all_went_well_is_told_at_the_end() {
        let partly = |name: &str| Step::Arrived {
            files: vec![name.into()],
            partly: true,
        };
        // Left out for several boards, and then something else.
        let mut f = files();
        f.send_to(&["a".into()], targets(&["A", "B"]));
        f.send(vec!["b".into()], None);
        f.step(1, partly("a"));
        f.step(2, arrive("a"));
        f.step(3, arrive("b"));
        assert_eq!(
            text(&f),
            "a 2 tahtanın masaüstünde. Bazı dosyalar atlandı. b tahtanın masaüstünde."
        );
        assert_eq!(f.strip().unwrap().tone, Tone::Done);
        f.press(0);
        // Left out before the sending to several.
        f.send(vec!["c".into()], None);
        f.send_to(&["d".into()], targets(&["A"]));
        f.step(4, partly("c"));
        f.step(5, arrive("d"));
        assert_eq!(
            text(&f),
            "d “A” tahtasının masaüstünde. Bazı dosyalar atlandı."
        );
        f.press(0);
        // Cancelled, while something else waits.
        f.send_to(&["e".into()], targets(&["A", "B", "C"]));
        f.fetch(vec!["/home/a/g".to_owned()]);
        f.step(6, arrive("e"));
        f.press(0);
        assert_eq!(text(&f), "g bilgisayara indiriliyor");
        f.step(8, arrive("/d/g"));
        assert_eq!(
            text(&f),
            "e “A” tahtasının masaüstünde. Kalanlar iptal edildi. g İndirilenler klasöründe."
        );
        assert_eq!(f.strip().unwrap().buttons, ["Klasörü aç", "Kapat"]);
        // It is told once.
        f.press(1);
        f.send(vec!["h".into()], None);
        f.step(9, arrive("h"));
        assert_eq!(text(&f), "h tahtanın masaüstünde.");
    }

    #[test]
    fn a_failure_is_still_told_at_the_end_of_the_row() {
        let mut f = files();
        // A board that fails, and then a file for this window's own.
        f.send_to(&["a.pdf".into()], targets(&["A"]));
        f.send(vec!["b.pdf".into()], None);
        f.step(1, fail("Neden."));
        assert_eq!(text(&f), "b.pdf tahtaya gönderiliyor");
        f.step(2, arrive("b.pdf"));
        assert_eq!(
            text(&f),
            "a.pdf gönderilemedi. Gönderilemeyen: A. Neden. b.pdf tahtanın masaüstünde."
        );
        // The other way round only what goes the same way is given up.
        f.send(vec!["c.pdf".into()], None);
        f.send(vec!["d.pdf".into()], None);
        f.send_to(&["e.pdf".into()], targets(&["A"]));
        f.step(3, fail("Neden."));
        assert_eq!(text(&f), "e.pdf “A” tahtasına gönderiliyor");
        f.step(4, arrive("e.pdf"));
        assert_eq!(
            text(&f),
            "c.pdf gönderilemedi. Neden. Sıradakiler iptal edildi. e.pdf “A” tahtasının masaüstünde."
        );
        // It is told once.
        f.press(0);
        f.send(vec!["f.pdf".into()], None);
        f.step(5, arrive("f.pdf"));
        assert_eq!(text(&f), "f.pdf tahtanın masaüstünde.");
    }

    #[test]
    fn the_time_left_is_a_careful_guess() {
        let job = Job::ToBoard(vec!["a".into()], None);
        let at = |done, seconds| running(&job, done, 1000, Duration::from_secs(seconds));
        assert!(at(10, 2).ends_with("· %1"));
        assert!(at(100, 20).ends_with("· %10 · yaklaşık 3 dakika kaldı"));
        assert!(at(500, 20).ends_with("· %50"));
        assert!(at(1000, 20).ends_with("· tamamlanıyor"));
    }
}
