//! What is around the board's picture: the toolbar over it and the management
//! panel beside it, with everything the panel knows and asks.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use serde_json::Value;

use crate::{
    board::{
        At, Desktop, Job, News, Offer, Plan, Program, Report, Session, Stats, Task, TaskSettings,
        Tasks, Tell, Updates, Win, Work, date,
    },
    paint::{
        AMBER, FIELD, GREEN, HEAD, INK, Kind, LINE, MUTED, NAVY, NAVY_DARK, NAVY_SOFT, PAGE, PANEL,
        Painter, RED, SMALL, Style, Touch, f, u,
    },
    rfb::Rect,
};

const WIDTH: f32 = 380.0;
const PAD: f32 = 16.0;
/// A window that is still there this long after it was asked to close.
const STUCK_AFTER: Duration = Duration::from_secs(5);
/// Settings the board has not taken on by then were not saved.
const SAVED_WITHIN: Duration = Duration::from_secs(15);
/// As many programs as the board opens in the morning.
const MOST_PROGRAMS: usize = 10;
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

const BODY: Style = Style::regular(14.0, INK);
const NAME: Style = Style::bold(14.0, INK);
const SMALL_TEXT: Style = Style::regular(12.5, MUTED);

/// Where everything goes in the window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Layout {
    pub size: (usize, usize),
    /// Height of the toolbar; none in full screen.
    pub bar: usize,
    pub side: Option<Rect>,
    pub picture: Rect,
}

impl Layout {
    pub fn new((w, h): (usize, usize), scale: f32, full: bool, open: bool) -> Self {
        let bar = if full {
            0
        } else {
            u(Painter::TOOLBAR * scale).min(h)
        };
        let wide = if open { u(WIDTH * scale).min(w) } else { 0 };
        let room = |x, w| Rect {
            x,
            y: bar,
            w,
            h: h - bar,
        };
        Self {
            size: (w, h),
            bar,
            side: open.then(|| room(w - wide, wide)),
            picture: room(0, w - wide),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    General,
    Programs,
    Get,
    Tasks,
}

/// A change to the scheduled tasks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    OnOff(Task),
    /// Minutes to add to the time.
    Time(Task, i32),
    Days(Task),
    Louder,
    Quieter,
    /// Opens this program in the morning, or no longer.
    Program(String),
}

/// What a click does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Do {
    /// Opens or closes the panel.
    Panel,
    FullScreen,
    /// Turns the board's sound on or off.
    Sound,
    /// Between the smooth and the sharp picture.
    Video,
    /// Starts or ends the recording.
    Record,
    Tab(Tab),
    Field,
    CloseWindow(u64),
    KillWindow(u64),
    Launch(String),
    Install(String),
    /// Package and name.
    AskRemove(String, String),
    AskRestart,
    AskOff,
    Yes,
    No,
    Lock,
    Unlock,
    Upgrade,
    /// Takes the finished job's line away.
    Seen,
    /// The catalogue did not come.
    Again,
    Change(Change),
    Save,
    /// Takes the changes back.
    Undo,
    /// Shows the programs to choose one for the morning, or no longer.
    Pick,
    Run(Task),
    AskPrepare,
}

/// Whose the end of a click was.
#[derive(Debug, PartialEq, Eq)]
pub enum Release {
    /// No press began here.
    Passed,
    /// Done already, or it slid off what it began on.
    Done,
    /// The window has to do this.
    Window(Do),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Ask {
    Remove {
        package: String,
        name: String,
        plan: Option<Vec<String>>,
    },
    Restart,
    Off,
    Prepare,
}

#[derive(Default)]
enum Offers {
    #[default]
    Unasked,
    Asked,
    Missing,
    Here(Vec<Offer>),
}

#[derive(Default)]
enum Scheduled {
    #[default]
    Unknown,
    /// The board's package is older than the scheduled tasks.
    Old,
    Here(Tasks),
}

impl Scheduled {
    const fn here(&self) -> Option<&Tasks> {
        match self {
            Self::Here(tasks) => Some(tasks),
            _ => None,
        }
    }
}

/// What else of the board is on here.
#[derive(Debug, Clone, Copy, Default)]
pub struct Streams {
    pub sound: bool,
    /// The smooth picture.
    pub video: bool,
    pub recording: Recording,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Recording {
    #[default]
    Off,
    /// For so many seconds.
    On(u64),
    /// The file is being finished.
    Ending,
}

pub struct Side {
    shell: Vec<String>,
    tell: Tell,
    session: Option<Session>,
    /// Why there is no connection.
    down: Option<String>,

    stats: Option<Stats>,
    /// The busy share of the processor between the last two reports.
    load: Option<f32>,
    desktop: Desktop,
    programs: Vec<Program>,
    owners: HashMap<String, String>,
    offers: Offers,
    packages: HashMap<String, bool>,
    updates: Option<Updates>,
    job: Option<Job>,
    tasks: Scheduled,
    /// The settings as changed here, until the board has them.
    draft: Option<TaskSettings>,
    saving: Option<Instant>,
    picking: bool,
    /// What a person calls the packages installed and removed here.
    names: HashMap<String, String>,

    tab: Tab,
    ask: Option<Ask>,
    closing: HashMap<u64, Instant>,
    search: String,
    focus: bool,
    scroll: usize,

    hot: Vec<(Rect, Do)>,
    over: Option<Do>,
    pressed: Option<Do>,
    pub streams: Streams,
    /// Has to be drawn again.
    pub dirty: bool,
}

impl Side {
    pub fn new(shell: Vec<String>, tell: Tell) -> Self {
        Self {
            shell,
            tell,
            session: None,
            down: None,
            stats: None,
            load: None,
            desktop: Desktop::LoggedOut,
            programs: Vec::new(),
            owners: HashMap::new(),
            offers: Offers::Unasked,
            packages: HashMap::new(),
            updates: None,
            job: None,
            tasks: Scheduled::Unknown,
            draft: None,
            saving: None,
            picking: false,
            names: HashMap::new(),
            tab: Tab::General,
            ask: None,
            closing: HashMap::new(),
            search: String::new(),
            focus: false,
            scroll: 0,
            hot: Vec::new(),
            over: None,
            pressed: None,
            streams: Streams::default(),
            dirty: true,
        }
    }

    pub const fn is_open(&self) -> bool {
        self.session.is_some()
    }

    /// Opens the panel with its connection, or closes both. What the board
    /// is installing goes on there.
    pub fn toggle(&mut self) {
        let session = self.session.take();
        let open = session.is_none();
        // Ended first: nothing of it may arrive in the next one.
        drop(session);
        let (shell, tell) = (self.shell.clone(), self.tell.clone());
        let names = std::mem::take(&mut self.names);
        let streams = self.streams;
        *self = Self::new(shell, tell);
        self.names = names;
        self.streams = streams;
        if open {
            let session = Session::open(self.shell.clone(), self.tell.clone());
            self.session = Some(session);
        }
    }

    /// The keyboard is the search field's.
    pub const fn typing(&self) -> bool {
        self.focus
    }

    /// Something on the panel moves by itself.
    pub fn moves(&self) -> bool {
        self.is_open()
            && self.down.is_none()
            && (self.stats.is_none()
                || self.tab == Tab::Get && matches!(self.offers, Offers::Asked)
                || matches!(&self.ask, Some(Ask::Remove { plan: None, .. }))
                || self.job.as_ref().is_some_and(|j| j.at == At::Starting))
    }

    fn working(&self) -> bool {
        let over = |at: &At| matches!(at, At::Done | At::Failed(_));
        self.job.as_ref().is_some_and(|j| !over(&j.at))
    }

    pub fn news(&mut self, news: News) {
        if !self.is_open() {
            return;
        }
        self.dirty = true;
        match news {
            News::Down(why) => {
                self.down = Some(why);
                self.stats = None;
                self.load = None;
                self.ask = None;
                self.closing.clear();
                // What was asked may never have arrived; what runs is told
                // again.
                if self.working() {
                    self.job = None;
                }
                // The next connection knows nothing of what this one fetched.
                self.offers = Offers::Unasked;
                self.packages.clear();
                self.tasks = Scheduled::Unknown;
                self.saving = None;
            }
            News::Report(report) => {
                let answer = self.learn(report);
                self.send(answer);
            }
        }
    }

    fn send(&self, command: Option<String>) {
        if let (Some(session), Some(command)) = (&self.session, command) {
            session.send(command);
        }
    }

    /// Takes a report in; returns what to send back.
    fn learn(&mut self, report: Report) -> Option<String> {
        self.down = None;
        match report {
            Report::Stats(stats) => {
                if let Some(was) = self.stats {
                    let all = stats.cpu.0.saturating_sub(was.cpu.0);
                    let idle = stats.cpu.1.saturating_sub(was.cpu.1);
                    self.load = (all > 0).then(|| 1.0 - share(idle, all));
                }
                self.stats = Some(stats);
                return self.catalogue();
            }
            Report::Desktop(desktop) => {
                let windows: &[Win] = match &desktop {
                    Desktop::Open(windows) => windows,
                    _ => &[],
                };
                let here = |id: &u64| windows.iter().any(|w| w.id == *id);
                self.closing.retain(|id, _| here(id));
                self.desktop = desktop;
            }
            Report::Programs(mut programs) => {
                programs.sort_by_cached_key(|p| fold(&p.name));
                self.programs = programs;
            }
            Report::Owners(owners) => self.owners = owners,
            Report::Catalogue(offers) => {
                self.offers = offers.map_or(Offers::Missing, Offers::Here);
            }
            Report::Packages(packages) => {
                if packages.is_empty() {
                    self.offers = Offers::Missing;
                }
                self.packages = packages;
            }
            Report::Updates(updates) => self.updates = Some(updates),
            Report::Plan(of, all) => {
                if let Some(Ask::Remove { package, plan, .. }) = &mut self.ask
                    && *package == of
                {
                    *plan = Some(all);
                }
            }
            Report::Tasks(tasks) => {
                let has = tasks.as_ref().map(|t| &t.settings);
                if self.draft.as_ref() == has {
                    self.draft = None;
                    self.saving = None;
                }
                self.tasks = tasks.map_or(Scheduled::Old, Scheduled::Here);
            }
            Report::Job(job) => {
                let over = matches!(job.at, At::Done | At::Failed(_));
                self.job = Some(job);
                if !over {
                    // Nothing else may be begun under it.
                    self.ask = None;
                }
                return over.then(|| "goruldu".to_owned());
            }
        }
        None
    }

    /// The catalogue is fetched when it is first looked at.
    fn catalogue(&mut self) -> Option<String> {
        let wanted = self.tab == Tab::Get && matches!(self.offers, Offers::Unasked);
        // Without a connection the question would be lost.
        let wanted = wanted && self.stats.is_some();
        wanted.then(|| {
            self.offers = Offers::Asked;
            "depo".to_owned()
        })
    }

    /// Carries a click out; returns what to send to the board.
    fn act(&mut self, what: Do) -> Option<String> {
        match what {
            // The window's own.
            Do::Panel | Do::FullScreen | Do::Sound | Do::Video | Do::Record => {}
            Do::Tab(tab) => {
                self.focus = matches!(tab, Tab::Programs | Tab::Get);
                self.picking = false;
                if self.tab != tab {
                    self.tab = tab;
                    self.scroll = 0;
                    self.search.clear();
                }
                return self.catalogue();
            }
            Do::Field => self.focus = true,
            Do::CloseWindow(id) => {
                self.closing.insert(id, Instant::now());
                return Some(format!("kapat {id}"));
            }
            Do::KillWindow(id) => {
                self.closing.insert(id, Instant::now());
                return Some(format!("zorla {id}"));
            }
            Do::Launch(id) => return Some(format!("ac {}", crate::board::encode(&id))),
            Do::Install(package) => {
                self.ask = None;
                if let Offers::Here(offers) = &self.offers
                    && let Some(offer) = offers.iter().find(|o| o.package == package)
                {
                    self.names.insert(package.clone(), offer.name.clone());
                }
                self.job = Some(Job {
                    work: Work::Install,
                    package: package.clone(),
                    at: At::Starting,
                });
                return Some(format!("kur {package}"));
            }
            Do::AskRemove(package, name) => {
                let command = format!("plan {package}");
                self.ask = Some(Ask::Remove {
                    package,
                    name,
                    plan: None,
                });
                return Some(command);
            }
            Do::AskRestart => self.ask = Some(Ask::Restart),
            Do::AskOff => self.ask = Some(Ask::Off),
            Do::No => self.ask = None,
            Do::Yes => return self.yes(),
            Do::Lock => return Some("kilitle".to_owned()),
            Do::Unlock => return Some("kilitac".to_owned()),
            Do::Upgrade => {
                self.ask = None;
                self.job = Some(Job {
                    work: Work::Upgrade,
                    package: "-".to_owned(),
                    at: At::Starting,
                });
                return Some("guncelle".to_owned());
            }
            Do::Seen => self.job = None,
            Do::Again => {
                self.offers = Offers::Unasked;
                return self.catalogue();
            }
            Do::Change(change) => self.change(change),
            Do::Save => {
                self.saving = Some(Instant::now());
                return self.draft.as_ref().map(TaskSettings::command);
            }
            Do::Undo => {
                self.draft = None;
                self.saving = None;
            }
            Do::Pick => {
                self.picking = !self.picking;
                self.focus = self.picking;
                self.search.clear();
                self.scroll = 0;
            }
            Do::AskPrepare => self.ask = Some(Ask::Prepare),
            Do::Run(task) => {
                if let Scheduled::Here(tasks) = &mut self.tasks {
                    // Until the board says so itself.
                    tasks.running.push(task.name().to_owned());
                }
                return Some(format!("gorev {}", task.name()));
            }
        }
        None
    }

    /// Does what was asked.
    fn yes(&mut self) -> Option<String> {
        Some(match self.ask.take()? {
            Ask::Remove { package, name, .. } => {
                self.names.insert(package.clone(), name);
                let command = format!("kaldir {package}");
                self.job = Some(Job {
                    work: Work::Remove,
                    package,
                    at: At::Starting,
                });
                command
            }
            Ask::Restart => "yeniden".to_owned(),
            Ask::Off => "kapan".to_owned(),
            Ask::Prepare => return self.act(Do::Run(Task::Prepare)),
        })
    }

    fn change(&mut self, change: Change) {
        let Some(tasks) = self.tasks.here() else {
            return;
        };
        let mut new = self.draft.take().unwrap_or_else(|| tasks.settings.clone());
        let plan = |s: &mut TaskSettings, task, f: &dyn Fn(&mut Plan)| match task {
            Task::Clean => f(&mut s.clean),
            Task::Prepare => f(&mut s.prepare),
        };
        match change {
            Change::OnOff(task) => plan(&mut new, task, &|p| p.on = !p.on),
            Change::Days(task) => plan(&mut new, task, &|p| p.weekdays = !p.weekdays),
            Change::Time(task, by) => plan(&mut new, task, &|p| {
                let at = (i32::from(p.at) + by).rem_euclid(24 * 60);
                p.at = at.try_into().unwrap_or(p.at);
            }),
            Change::Louder => new.volume = Some(new.volume.map_or(5, |v| (v + 5).min(100))),
            // Below the quietest it is left as it is.
            Change::Quieter => new.volume = new.volume.and_then(|v| v.checked_sub(5)),
            Change::Program(id) => {
                let before = new.programs.len();
                new.programs.retain(|p| *p != id);
                if new.programs.len() == before && before < MOST_PROGRAMS {
                    new.programs.push(id);
                }
                self.picking = false;
                self.focus = false;
            }
        }
        self.saving = None;
        self.draft = (new != tasks.settings).then_some(new);
    }

    fn at(&self, (x, y): (usize, usize)) -> Option<&Do> {
        let inside = |r: &Rect| (r.x..r.x + r.w).contains(&x) && (r.y..r.y + r.h).contains(&y);
        self.hot
            .iter()
            .find(|(r, _)| inside(r))
            .map(|(_, what)| what)
    }

    /// The pointer is here, or not on the toolbar and the panel; returns
    /// what it is on.
    pub fn hover(&mut self, pointer: Option<(usize, usize)>) -> Option<&Do> {
        let over = pointer.and_then(|p| self.at(p)).cloned();
        if over != self.over {
            self.over = over;
            self.dirty = true;
        }
        self.over.as_ref()
    }

    pub fn press(&mut self, pointer: (usize, usize)) {
        self.pressed = self.at(pointer).cloned();
        self.dirty = true;
    }

    /// The board or another window was clicked.
    pub fn leave(&mut self) {
        self.dirty |= self.focus;
        self.focus = false;
        // Its release got lost, to a lock screen for one.
        self.pressed = None;
    }

    pub fn release(&mut self, pointer: Option<(usize, usize)>) -> Release {
        let Some(pressed) = self.pressed.take() else {
            return Release::Passed;
        };
        self.dirty = true;
        if pointer.and_then(|p| self.at(p)) != Some(&pressed) {
            return Release::Done;
        }
        if matches!(
            pressed,
            Do::Panel | Do::FullScreen | Do::Sound | Do::Video | Do::Record
        ) {
            return Release::Window(pressed);
        }
        let command = self.act(pressed);
        self.send(command);
        Release::Done
    }

    pub fn wheel(&mut self, pixels: f32) {
        self.scroll = if pixels < 0.0 {
            self.scroll + u(-pixels)
        } else {
            self.scroll.saturating_sub(u(pixels))
        };
        self.dirty = true;
    }

    pub fn type_text(&mut self, text: &str) {
        let room = 40_usize.saturating_sub(self.search.chars().count());
        self.search
            .extend(text.chars().filter(|c| !c.is_control()).take(room));
        self.scroll = 0;
        self.dirty = true;
    }

    pub fn erase(&mut self) {
        self.search.pop();
        self.scroll = 0;
        self.dirty = true;
    }

    /// Escape: first the text goes, then the keyboard is the board's again.
    pub fn escape(&mut self) {
        self.focus = !self.search.is_empty();
        self.search.clear();
        self.scroll = 0;
        self.dirty = true;
    }

    pub fn draw(
        &mut self,
        p: &mut Painter,
        layout: Layout,
        (state, colour): (&str, u32),
        time: Option<Duration>,
    ) {
        self.dirty = false;
        let mut hot = Vec::new();
        if layout.bar > 0 {
            let panel = if self.is_open() {
                "Paneli kapat"
            } else {
                "Yönetim paneli"
            };
            let sound = if self.streams.sound {
                "Sesi kapat"
            } else {
                "Sesi aç"
            };
            let video = if self.streams.video {
                "Net görüntü"
            } else {
                "Akıcı görüntü"
            };
            let mut buttons = vec![
                (panel, Kind::Quiet, Do::Panel),
                ("Tam ekran", Kind::Quiet, Do::FullScreen),
            ];
            let recording = self.streams.recording;
            // The recording brings the smooth picture with it.
            if recording == Recording::Off {
                buttons.push((video, Kind::Quiet, Do::Video));
            }
            buttons.push((sound, Kind::Quiet, Do::Sound));
            let end;
            match recording {
                Recording::Off => buttons.push(("Ekranı kaydet", Kind::Quiet, Do::Record)),
                Recording::On(seconds) => {
                    end = format!("Kaydı bitir · {}", clock(seconds));
                    buttons.push((&end, Kind::Danger, Do::Record));
                }
                Recording::Ending => {}
            }
            let acts: Vec<Do> = buttons.iter().map(|b| b.2.clone()).collect();
            let buttons: Vec<_> = buttons.iter().map(|b| (b.0, b.1)).collect();
            let index = |what: &Option<Do>| acts.iter().position(|a| Some(a) == what.as_ref());
            let drawn = p.toolbar(
                state,
                colour,
                &buttons,
                index(&self.over),
                index(&self.pressed),
            );
            hot.extend(drawn.into_iter().zip(acts));
        }
        if let Some(at) = layout.side {
            let (mut own, most) = self.paint(p, at, time);
            if self.scroll > most {
                self.scroll = most;
                own = self.paint(p, at, time).0;
            }
            hot.extend(own);
        }
        self.hot = hot;
    }

    /// Returns what can be clicked and how far the list scrolls.
    fn paint(&self, p: &mut Painter, at: Rect, time: Option<Duration>) -> (Vec<(Rect, Do)>, usize) {
        let pad = p.s(PAD);
        let whole = p.lines.clone();
        p.lines = at.y..at.y + at.h;
        p.fill(at, (0.0, 0.0), PANEL);
        let mut pen = Pen {
            x: at.x + pad,
            w: at.w.saturating_sub(2 * pad),
            y: at.y,
            at,
            side: self,
            time,
            hot: Vec::new(),
            p,
        };
        pen.head();
        if let Some(why) = &self.down {
            let text = format!("{why} Birkaç saniyede bir yeniden denenecek.");
            pen.notice(RED, &text, None, vec![]);
        } else if self.stats.is_none() {
            let text = "Tahtadan bilgi alınıyor.";
            pen.notice(NAVY, text, Some(Bar::Waiting), vec![]);
        } else {
            pen.asked();
            pen.job();
            if matches!(self.tab, Tab::Programs | Tab::Get) || self.picking {
                pen.field();
            }
            let top = pen.y;
            let under = pen.unsaved(at.y + at.h);
            let top = top.min(under);
            pen.y = top;
            pen.p.lines = top..under;
            pen.p.lift = self.scroll;
            match self.tab {
                Tab::General => pen.general(),
                Tab::Programs => pen.programs(),
                Tab::Get => pen.offers(),
                Tab::Tasks if self.picking => pen.pick(),
                Tab::Tasks => pen.tasks(),
            }
            pen.y += pen.p.s(PAD);
            let (shown, long) = (under - top, pen.y.saturating_sub(top));
            pen.p.lift = 0;
            pen.scrolled(top, shown, long);
            pen.edge();
            let hot = pen.hot;
            p.lines = whole;
            return (hot, long.saturating_sub(shown));
        }
        pen.edge();
        let hot = pen.hot;
        p.lines = whole;
        (hot, 0)
    }

    fn finds(&self, name: &str, more: &str) -> bool {
        let wanted = fold(self.search.trim());
        fold(name).contains(&wanted) || fold(more).contains(&wanted)
    }
}

impl Side {
    /// What a person calls the program with this id.
    fn program<'a>(&'a self, id: &'a str) -> &'a str {
        let known = self.programs.iter().find(|p| p.id == id);
        known.map_or_else(|| id.trim_suffix(".desktop"), |p| p.name.as_str())
    }
}

/// `02:05`, `1:02:05`.
fn clock(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        return format!("{hours}:{minutes:02}:{seconds:02}");
    }
    format!("{minutes:02}:{seconds:02}")
}

/// Draws the panel from top to bottom.
struct Pen<'p, 'a, 's> {
    p: &'p mut Painter<'a>,
    side: &'s Side,
    /// The whole panel, and the part text goes in.
    at: Rect,
    x: usize,
    w: usize,
    y: usize,
    time: Option<Duration>,
    hot: Vec<(Rect, Do)>,
}

enum Bar {
    Waiting,
    Part(f32),
}

impl Pen<'_, '_, '_> {
    fn touch(&self, what: &Do) -> Touch {
        let over = self.side.over.as_ref() == Some(what);
        match &self.side.pressed {
            Some(pressed) if pressed == what && over => Touch::Down,
            None if over => Touch::Over,
            _ => Touch::None,
        }
    }

    /// `r` can be clicked, as far as it is on the screen.
    fn hot(&mut self, r: Rect, what: Do) {
        let (lift, lines) = (self.p.lift, &self.p.lines);
        let top = r.y.saturating_sub(lift).max(lines.start);
        let bottom = (r.y + r.h).saturating_sub(lift).min(lines.end);
        if top < bottom {
            let r = Rect {
                y: top,
                h: bottom - top,
                ..r
            };
            self.hot.push((r, what));
        }
    }

    /// The next `h` pixels are on the screen at all.
    fn shown(&self, h: usize) -> bool {
        let (lift, lines) = (self.p.lift, &self.p.lines);
        self.y + h > lines.start + lift && self.y < lines.end + lift
    }

    fn rule(&mut self, y: usize) {
        let r = Rect {
            x: self.at.x,
            y,
            w: self.at.w,
            h: self.p.s(1.0).max(1),
        };
        self.p.fill(r, (0.0, 0.0), LINE);
    }

    /// The line between the picture and the panel.
    fn edge(&mut self) {
        self.p.lines = self.at.y..self.at.y + self.at.h;
        let r = Rect {
            w: self.p.s(1.0).max(1),
            ..self.at
        };
        self.p.fill(r, (0.0, 0.0), FIELD);
    }

    /// How far down the list is.
    fn scrolled(&mut self, top: usize, shown: usize, long: usize) {
        if long <= shown || shown == 0 {
            return;
        }
        let part = f(shown) / f(long);
        let wide = self.p.s(4.0);
        let r = Rect {
            x: self.at.x + self.at.w.saturating_sub(wide + self.p.s(3.0)),
            y: top + u(f(self.side.scroll.min(long - shown)) * part),
            w: wide,
            h: u(f(shown) * part),
        };
        self.p.fill(r, (f(wide) / 2.0, f(wide) / 2.0), FIELD);
    }

    /// A button whose right edge is at `right`, in the middle of `y`;
    /// returns where it begins.
    fn button(&mut self, label: &str, kind: Kind, right: usize, y: usize, what: Do) -> usize {
        let (w, h) = (self.p.button_width(label, SMALL), self.p.s(32.0));
        let r = Rect {
            x: right.saturating_sub(w),
            y: y.saturating_sub(h / 2),
            w,
            h,
        };
        self.p.button(label, SMALL, r, kind, self.touch(&what));
        self.hot(r, what);
        r.x
    }

    /// Buttons from the left.
    fn buttons(&mut self, buttons: Vec<(&str, Kind, Do)>) {
        let h = self.p.s(32.0);
        let mut x = self.x;
        for (label, kind, what) in buttons {
            let right = x + self.p.button_width(label, SMALL);
            self.button(label, kind, right, self.y + h / 2, what);
            x = right + self.p.s(8.0);
        }
        self.y += h;
    }

    fn text(&mut self, text: &str, style: Style) {
        let line = self.p.s(20.0);
        for part in self.p.wrap(text, style, self.w) {
            self.p.write(part, self.x, self.y + line / 2, style);
            self.y += line;
        }
    }

    fn head(&mut self) {
        let h = self.p.s(60.0);
        let band = Rect { h, ..self.at };
        let pad = self.p.s(PAD);
        self.p.band(band, pad, 0.0, "Yönetim paneli");
        self.y += h + self.p.s(3.0);

        let h = self.p.s(44.0);
        let tabs = [
            ("Genel", Tab::General),
            ("Programlar", Tab::Programs),
            ("Program kur", Tab::Get),
            ("Görevler", Tab::Tasks),
        ];
        let mut x = self.at.x;
        for (i, (label, tab)) in tabs.into_iter().enumerate() {
            let right = self.at.x + self.at.w * (i + 1) / tabs.len();
            let r = Rect {
                x,
                y: self.y,
                w: right - x,
                h,
            };
            x = right;
            let own = self.side.tab == tab;
            let ground = match self.touch(&Do::Tab(tab)) {
                _ if own => PANEL,
                Touch::None => HEAD,
                _ => NAVY_SOFT,
            };
            self.p.fill(r, (0.0, 0.0), ground);
            if own {
                let mark = Rect {
                    y: r.y + h - self.p.s(3.0),
                    h: self.p.s(3.0),
                    ..r
                };
                self.p.fill(mark, (0.0, 0.0), NAVY);
            }
            let style = Style::bold(SMALL, if own { NAVY_DARK } else { MUTED });
            let free = r.w.saturating_sub(u(self.p.width(label, style)));
            self.p.write(label, r.x + free / 2, r.y + h / 2, style);
            self.hot(r, Do::Tab(tab));
        }
        self.y += h;
        self.rule(self.y - self.p.s(1.0).max(1));
    }

    /// A message over the list, with a coloured edge.
    fn notice(
        &mut self,
        colour: u32,
        text: &str,
        bar: Option<Bar>,
        buttons: Vec<(&str, Kind, Do)>,
    ) {
        let (pad, line) = (self.p.s(12.0), self.p.s(20.0));
        let mut h = 2 * pad + self.p.wrap(text, BODY, self.w).len() * line;
        if bar.is_some() {
            h += self.p.s(14.0);
        }
        if !buttons.is_empty() {
            h += self.p.s(10.0 + 32.0);
        }
        let ground = Rect {
            y: self.y,
            h,
            ..self.at
        };
        self.p.fill(ground, (0.0, 0.0), HEAD);
        let mark = Rect {
            w: self.p.s(5.0),
            ..ground
        };
        self.p.fill(mark, (0.0, 0.0), colour);
        let bottom = self.y + h;
        self.y += pad;
        self.text(text, BODY);
        if let Some(bar) = bar {
            let track = Rect {
                x: self.x,
                y: self.y + self.p.s(8.0),
                w: self.w,
                h: self.p.s(6.0),
            };
            match (bar, self.time) {
                (Bar::Waiting, Some(time)) => self.p.waiting_line(track, time, colour),
                (Bar::Waiting, None) => self.meter(track, 0.0, colour),
                (Bar::Part(part), _) => self.meter(track, part, colour),
            }
            self.y += self.p.s(14.0);
        }
        if !buttons.is_empty() {
            self.y += self.p.s(10.0);
            self.buttons(buttons);
        }
        self.y = bottom;
        self.rule(bottom.saturating_sub(self.p.s(1.0).max(1)));
    }

    fn meter(&mut self, track: Rect, part: f32, colour: u32) {
        let radius = f(track.h) / 2.0;
        self.p.fill(track, (radius, radius), PAGE);
        let w = u(f(track.w) * part.clamp(0.0, 1.0));
        // A thinner one would not be round.
        if w >= track.h {
            self.p.fill(Rect { w, ..track }, (radius, radius), colour);
        }
    }

    /// The question waiting for an answer.
    fn asked(&mut self) {
        let Some(ask) = &self.side.ask else { return };
        // "Vazgeç" is always the first one: while the plan of a removal is on
        // its way it is alone, and a click on it must not become a yes.
        let yes = |label| (label, Kind::Danger, Do::Yes);
        let no = |label| (label, Kind::Quiet, Do::No);
        match ask {
            Ask::Remove {
                name, plan: None, ..
            } => {
                let text = format!("“{name}” ile birlikte nelerin kaldırılacağına bakılıyor.");
                self.notice(NAVY, &text, Some(Bar::Waiting), vec![no("Vazgeç")]);
            }
            Ask::Remove {
                package,
                name,
                plan: Some(plan),
            } => match removal(package, name, plan) {
                Ok(text) => self.notice(RED, &text, None, vec![no("Vazgeç"), yes("Kaldır")]),
                Err(text) => self.notice(AMBER, &text, None, vec![no("Tamam")]),
            },
            Ask::Restart => self.notice(
                RED,
                "Tahta yeniden başlatılsın mı? Açık programlar kapanır, kaydedilmemiş \
                 çalışmalar kaybolur. Bağlantı, tahta açılınca kendiliğinden yeniden kurulur.",
                None,
                vec![no("Vazgeç"), yes("Yeniden başlat")],
            ),
            Ask::Off => self.notice(
                RED,
                "Tahta kapatılsın mı? Kapanan tahta buradan açılamaz; açmak için tahtanın \
                 düğmesine basmak gerekir. Açık programlar kapanır, kaydedilmemiş çalışmalar \
                 kaybolur.",
                None,
                vec![no("Vazgeç"), yes("Tahtayı kapat")],
            ),
            Ask::Prepare => self.notice(
                AMBER,
                "Sabah hazırlığı şimdi yapılsın mı? Tahtadaki açık pencereler kapatılır; \
                 kapanırken kaydetmeyi soran program açık kalır.",
                None,
                vec![no("Vazgeç"), yes("Şimdi hazırla")],
            ),
        }
    }

    /// The installation that runs, or how the last one ended.
    fn job(&mut self) {
        let Some(job) = &self.side.job else { return };
        let name = self.side.names.get(&job.package).unwrap_or(&job.package);
        let seen = || vec![("Tamam", Kind::Quiet, Do::Seen)];
        let (now, then, not) = match job.work {
            Work::Install => ("kuruluyor", "kuruldu", "kurulamadı"),
            Work::Remove => ("kaldırılıyor", "kaldırıldı", "kaldırılamadı"),
            Work::Upgrade => ("güncelleniyor", "güncellendi", "güncellenemedi"),
        };
        let what = if job.work == Work::Upgrade {
            "Pardus".to_owned()
        } else {
            format!("“{name}”")
        };
        match &job.at {
            At::Starting => {
                let text = format!("{what} {now}: hazırlanıyor.");
                self.notice(NAVY, &text, Some(Bar::Waiting), vec![]);
            }
            At::Downloading(part) => {
                let text = format!("{what} {now}: indiriliyor, {}.", percent(*part));
                self.notice(NAVY, &text, Some(Bar::Part(*part)), vec![]);
            }
            At::Unpacking(part) => {
                let text = format!("{what} {now}: {}.", percent(*part));
                self.notice(NAVY, &text, Some(Bar::Part(*part)), vec![]);
            }
            At::Done => self.notice(GREEN, &format!("{what} {then}."), None, seen()),
            At::Failed(why) => self.notice(RED, &format!("{what} {not}. {why}"), None, seen()),
        }
    }

    fn field(&mut self) {
        let (gap, h, line) = (self.p.s(12.0), self.p.s(38.0), self.p.s(1.0).max(1));
        let r = Rect {
            x: self.x,
            y: self.y + gap,
            w: self.w,
            h,
        };
        let focus = self.side.focus;
        let (colour, line) = if focus {
            (NAVY, 2 * line)
        } else {
            (FIELD, line)
        };
        let radius = 4.0 * f(self.p.s(1.0).max(1));
        self.p.fill(r, (radius, radius), colour);
        let inside = Rect {
            x: r.x + line,
            y: r.y + line,
            w: r.w.saturating_sub(2 * line),
            h: r.h.saturating_sub(2 * line),
        };
        self.p.fill(inside, (radius, radius), PANEL);
        let (x, middle) = (r.x + self.p.s(12.0), r.y + h / 2);
        let text = &self.side.search;
        if text.is_empty() {
            let hint = Style::regular(14.0, MUTED);
            self.p.write("Program adını yazın", x, middle, hint);
        } else {
            let most = self.w.saturating_sub(self.p.s(24.0));
            let shown = self.p.cut(text, BODY, most);
            self.p.write(&shown, x, middle, BODY);
        }
        if focus {
            let caret = Rect {
                // Not on the first letter of the hint.
                x: x.saturating_sub(self.p.s(if text.is_empty() { 4.0 } else { 0.0 }))
                    + u(self.p.width(text, BODY)).min(self.w.saturating_sub(self.p.s(24.0))),
                y: middle - self.p.s(9.0),
                w: self.p.s(1.5),
                h: self.p.s(18.0),
            };
            self.p.fill(caret, (0.0, 0.0), NAVY);
        }
        self.hot(r, Do::Field);
        self.y += 2 * gap + h;
        self.rule(self.y - self.p.s(1.0).max(1));
    }

    fn title(&mut self, text: &str) {
        let h = self.p.s(36.0);
        let r = Rect {
            y: self.y,
            h,
            ..self.at
        };
        self.p.fill(r, (0.0, 0.0), HEAD);
        self.rule(self.y);
        self.rule(self.y + h - self.p.s(1.0).max(1));
        let style = Style::bold(13.0, NAVY_DARK);
        self.p.write(text, self.x, self.y + h / 2, style);
        self.y += h;
    }

    fn gap(&mut self, n: f32) {
        self.y += self.p.s(n);
    }

    fn general(&mut self) {
        self.title("DURUM");
        self.gap(10.0);
        if let Some(stats) = self.side.stats {
            self.state(&stats);
        }
        self.gap(10.0);

        self.title("AÇIK PROGRAMLAR");
        self.windows();

        self.title("GÜNCELLEMELER");
        self.gap(10.0);
        if let Some(updates) = &self.side.updates {
            let pardus = match updates.waiting {
                0 => "Pardus güncel.".to_owned(),
                n => format!("Pardus için {n} güncelleme bekliyor."),
            };
            self.text(&pardus, NAME);
            if !updates.checked.is_empty() {
                let checked = format!("Son denetim: {}", updates.checked);
                self.text(&checked, SMALL_TEXT);
            }
            if updates.reboot {
                let text = "Kurulan güncellemeler, tahta yeniden başlatılınca tamamlanacak.";
                self.text(text, Style::regular(14.0, AMBER));
            }
            if !self.side.working() {
                self.gap(8.0);
                self.buttons(vec![("Denetle ve güncelle", Kind::Quiet, Do::Upgrade)]);
            }
            self.gap(10.0);
            self.text(&format!("TahtaPilot {}", updates.version), NAME);
            let text = "Yeni sürümler tahtaya kendiliğinden kurulur.";
            self.text(text, SMALL_TEXT);
        }
        self.gap(12.0);

        self.title("TAHTA");
        self.gap(12.0);
        match self.side.desktop {
            Desktop::LoggedOut => {}
            Desktop::Locked => {
                self.text("Ekran kilitli; bu yüzden görüntü karanlık.", BODY);
                self.gap(8.0);
                self.buttons(vec![("Kilidi aç", Kind::Main, Do::Unlock)]);
                self.gap(8.0);
            }
            Desktop::Open(_) => {
                self.buttons(vec![("Ekranı kilitle", Kind::Quiet, Do::Lock)]);
                self.gap(8.0);
            }
        }
        if self.side.working() {
            let text = "Süren işlem bitince tahtayı yeniden başlatabilir ve kapatabilirsiniz.";
            self.text(text, SMALL_TEXT);
        } else {
            self.buttons(vec![
                ("Yeniden başlat", Kind::Danger, Do::AskRestart),
                ("Tahtayı kapat", Kind::Danger, Do::AskOff),
            ]);
        }
    }

    fn state(&mut self, stats: &Stats) {
        let load = self.side.load;
        let full = |(used, all): (u64, u64)| share(used, all.max(1));
        let warn = |part: f32, at: f32| if part >= at { RED } else { NAVY };
        let cpu = load.map_or_else(|| "ölçülüyor".to_owned(), percent);
        self.measure("İşlemci", &cpu, load.unwrap_or(0.0), NAVY);
        if let Some(heat) = stats.heat {
            let (part, colour) = match heat {
                0..80 => (heat, NAVY),
                80..95 => (heat, AMBER),
                _ => (heat.min(100), RED),
            };
            let note = match heat {
                0..80 => "",
                80..95 => ", yüksek",
                _ => ", çok yüksek",
            };
            let text = format!("{heat} °C{note}");
            self.measure("Sıcaklık", &text, share(part, 100), colour);
        }
        let part = full(stats.memory);
        self.measure("Bellek", &of(stats.memory), part, warn(part, 0.95));
        let part = full(stats.disk);
        self.measure("Disk", &of(stats.disk), part, warn(part, 0.9));
        let y = self.y + self.p.s(11.0);
        self.pair("Açık kalma süresi", &duration(stats.up), y);
        self.gap(22.0);
    }

    fn pair(&mut self, label: &str, value: &str, y: usize) {
        self.p.write(label, self.x, y, BODY);
        let right = (self.x + self.w).saturating_sub(u(self.p.width(value, NAME)));
        self.p.write(value, right, y, NAME);
    }

    fn measure(&mut self, label: &str, value: &str, part: f32, colour: u32) {
        let y = self.y + self.p.s(11.0);
        self.pair(label, value, y);
        let track = Rect {
            x: self.x,
            y: self.y + self.p.s(24.0),
            w: self.w,
            h: self.p.s(6.0),
        };
        self.meter(track, part, colour);
        self.gap(40.0);
    }

    /// Nothing to list, and why.
    fn empty(&mut self, text: &str) {
        self.gap(12.0);
        self.text(text, Style::regular(14.0, MUTED));
        self.gap(12.0);
    }

    /// A line of a list: the texts and, from the right, the buttons.
    fn row(&mut self, name: &str, more: &str, buttons: Vec<(&str, Kind, Do)>, note: &str) {
        let h = self.p.s(52.0);
        if self.shown(h) {
            let middle = self.y + h / 2;
            let mut right = self.x + self.w;
            for (label, kind, what) in buttons {
                right = self.button(label, kind, right, middle, what);
                right = right.saturating_sub(self.p.s(8.0));
            }
            if !note.is_empty() {
                right = right.saturating_sub(u(self.p.width(note, SMALL_TEXT)));
                self.p.write(note, right, middle, SMALL_TEXT);
                right = right.saturating_sub(self.p.s(8.0));
            }
            let most = right.saturating_sub(self.x);
            let name = self.p.cut(name, NAME, most);
            if more.is_empty() {
                self.p.write(&name, self.x, middle, NAME);
            } else {
                let more = self.p.cut(more, SMALL_TEXT, most);
                self.p.write(&name, self.x, middle - self.p.s(9.0), NAME);
                self.p
                    .write(&more, self.x, middle + self.p.s(10.0), SMALL_TEXT);
            }
            self.rule(self.y + h - self.p.s(1.0).max(1));
        }
        self.y += h;
    }

    fn windows(&mut self) {
        let side = self.side;
        let windows = match &side.desktop {
            Desktop::Open(windows) => windows,
            Desktop::Locked => return self.empty("Kilit açılınca gösterilir."),
            Desktop::LoggedOut => return self.empty("Tahtada oturum açılmamış."),
        };
        if windows.is_empty() {
            return self.empty("Açık program yok.");
        }
        for w in windows {
            let (name, more) = match w.program.as_str() {
                "" => (w.title.as_str(), ""),
                name if name == w.title => (name, ""),
                name => (name, w.title.as_str()),
            };
            match side.closing.get(&w.id) {
                None => {
                    let close = ("Kapat", Kind::Quiet, Do::CloseWindow(w.id));
                    self.row(name, more, vec![close], "");
                }
                Some(since) if since.elapsed() < STUCK_AFTER => {
                    self.row(name, more, vec![], "Kapatılıyor");
                }
                Some(_) => {
                    let kill = ("Zorla kapat", Kind::Danger, Do::KillWindow(w.id));
                    let more = "Kapanmadı. Kayıtsız iş olabilir.";
                    self.row(name, more, vec![kill], "");
                }
            }
        }
    }

    fn programs(&mut self) {
        let side = self.side;
        let found = || side.programs.iter().filter(|p| side.finds(&p.name, ""));
        if found().next().is_none() {
            return self.empty(match side.desktop {
                _ if !side.programs.is_empty() => "Bu adla kurulu bir program yok.",
                Desktop::Open(_) => "Programların listesi alınıyor.",
                Desktop::Locked => "Kilit açılınca gösterilir.",
                Desktop::LoggedOut => "Tahtada oturum açılmamış.",
            });
        }
        for program in found() {
            let launch = Do::Launch(program.id.clone());
            // From the right: what most rows have stays in one column.
            let mut buttons = vec![("Aç", Kind::Quiet, launch)];
            if let Some(package) = side.owners.get(&program.file)
                && !is_system(package)
                && !side.working()
            {
                let remove = Do::AskRemove(package.clone(), program.name.clone());
                buttons.push(("Kaldır", Kind::Danger, remove));
            }
            self.row(&program.name, "", buttons, "");
        }
    }

    /// The changes the board does not have yet, at the panel's foot: over the
    /// list they would push a button away from under the pointer. Returns
    /// where it begins.
    fn unsaved(&mut self, bottom: usize) -> usize {
        if self.side.draft.is_none() || self.side.tab != Tab::Tasks {
            return bottom;
        }
        let save = |label| {
            vec![
                (label, Kind::Main, Do::Save),
                ("Vazgeç", Kind::Quiet, Do::Undo),
            ]
        };
        let (colour, text, buttons) = match self.side.saving {
            None => (AMBER, "Değişiklikler kaydedilmedi.", save("Kaydet")),
            Some(since) if since.elapsed() < SAVED_WITHIN => {
                (NAVY, "Değişiklikler tahtaya kaydediliyor.", vec![])
            }
            Some(_) => {
                let text = "Değişiklikler tahtaya kaydedilemedi.";
                (RED, text, save("Yeniden dene"))
            }
        };
        let h = self.p.s(if buttons.is_empty() { 44.0 } else { 86.0 });
        let top = bottom.saturating_sub(h).max(self.y);
        self.y = top;
        self.notice(colour, text, None, buttons);
        self.rule(top);
        top.min(bottom)
    }

    fn tasks(&mut self) {
        let side = self.side;
        let tasks = match &side.tasks {
            Scheduled::Here(tasks) => tasks,
            Scheduled::Old => {
                return self.empty(
                    "Tahtadaki TahtaPilot sürümünde otomatik görevler henüz yok. Yeni sürüm \
                     tahtaya kendiliğinden kurulur.",
                );
            }
            Scheduled::Unknown => return self.empty("Görevler tahtadan alınıyor."),
        };
        let now = side.draft.as_ref().unwrap_or(&tasks.settings);

        self.title("GECE TEMİZLİĞİ");
        self.gap(10.0);
        let text = "30 günden eski sistem günlükleri, tarayıcıların ve öteki bilinen programların \
                    30 gündür kullanılmayan önbelleği ve indirilmiş kurulum paketleri silinir. \
                    Belgelere, İndirilenler klasörüne ve çöp kutusuna dokunulmaz.";
        self.text(text, SMALL_TEXT);
        self.gap(4.0);
        self.plan(Task::Clean, now.clean, 15);
        self.last(tasks, Task::Clean, &cleaned(&tasks.cleaned));

        self.title("SABAH HAZIRLIĞI");
        self.gap(10.0);
        let text = "Açık kalan pencereler kapatılır, ses ayarlanır ve seçtiğiniz programlar \
                    açılır. Kapanırken kaydetmeyi soran program açık kalır. Telefon bağlıysa, ses \
                    çalıyorsa ya da son 10 dakikada tahtaya dokunulduysa hiçbir şey yapılmaz.";
        self.text(text, SMALL_TEXT);
        self.gap(4.0);
        self.plan(Task::Prepare, now.prepare, 5);
        let volume = now
            .volume
            .map_or_else(|| "Değiştirilmez".to_owned(), |v| format!("%{v}"));
        self.steps("Ses düzeyi", &volume, Change::Quieter, Change::Louder);
        for id in &now.programs {
            let drop = Do::Change(Change::Program(id.clone()));
            let buttons = vec![("Çıkar", Kind::Quiet, drop)];
            self.row(side.program(id), "Sabah açılır", buttons, "");
        }
        if now.programs.len() < MOST_PROGRAMS {
            let more = if now.programs.is_empty() {
                "Seçilmedi"
            } else {
                ""
            };
            let add = vec![("Program ekle", Kind::Quiet, Do::Pick)];
            self.row("Açılacak programlar", more, add, "");
        }
        self.last(tasks, Task::Prepare, &prepared(side, &tasks.prepared));
    }

    /// On or off, when and on which days.
    fn plan(&mut self, task: Task, plan: Plan, step: i32) {
        let (state, label, kind) = if plan.on {
            ("Açık", "Kapat", Kind::Quiet)
        } else {
            ("Kapalı", "Aç", Kind::Main)
        };
        let turn = vec![(label, kind, Do::Change(Change::OnOff(task)))];
        self.row("Durum", state, turn, "");
        let at = format!("{:02}.{:02}", plan.at / 60, plan.at % 60);
        let time = |by| Change::Time(task, by);
        self.steps("Saat", &at, time(-step), time(step));
        let days = if plan.weekdays {
            "Hafta içi"
        } else {
            "Her gün"
        };
        let other = Do::Change(Change::Days(task));
        self.row("Günler", days, vec![("Değiştir", Kind::Quiet, other)], "");
    }

    fn steps(&mut self, name: &str, value: &str, less: Change, more: Change) {
        let buttons = vec![
            ("+", Kind::Quiet, Do::Change(more)),
            ("–", Kind::Quiet, Do::Change(less)),
        ];
        self.row(name, value, buttons, "");
    }

    /// What came of a task, and the button that runs it at once.
    fn last(&mut self, tasks: &Tasks, task: Task, text: &str) {
        self.gap(12.0);
        if tasks.running.iter().any(|t| t == task.name()) {
            self.text("Şu anda çalışıyor.", NAME);
        } else {
            self.text(text, SMALL_TEXT);
            self.gap(8.0);
            if self.side.draft.is_some() {
                // It would run with the settings the board has.
                self.gap(6.0);
                self.text("Değişiklikler kaydedilince çalıştırılabilir.", SMALL_TEXT);
                self.gap(6.0);
            } else {
                let (label, what) = match task {
                    Task::Clean => ("Şimdi temizle", Do::Run(task)),
                    Task::Prepare => ("Şimdi hazırla", Do::AskPrepare),
                };
                self.buttons(vec![(label, Kind::Quiet, what)]);
            }
        }
        self.gap(12.0);
    }

    /// The programs to choose one for the morning from.
    fn pick(&mut self) {
        let side = self.side;
        self.gap(12.0);
        self.text("Sabah açılacak programı seçin.", BODY);
        self.gap(8.0);
        self.buttons(vec![("Vazgeç", Kind::Quiet, Do::Pick)]);
        self.gap(12.0);
        self.rule(self.y - self.p.s(1.0).max(1));
        let saved = side.tasks.here().map(|t| &t.settings);
        let chosen = side.draft.as_ref().or(saved);
        let is_chosen = |id: &String| chosen.is_some_and(|s| s.programs.contains(id));
        let mut found = side
            .programs
            .iter()
            .filter(|p| side.finds(&p.name, "") && !is_chosen(&p.id))
            .peekable();
        if found.peek().is_none() {
            return self.empty(if side.programs.is_empty() {
                "Programların listesi, tahtada oturum açıkken ve ekran kilitli değilken alınır."
            } else {
                "Bu adla kurulu bir program yok."
            });
        }
        for program in found {
            let add = Do::Change(Change::Program(program.id.clone()));
            self.row(&program.name, "", vec![("Seç", Kind::Quiet, add)], "");
        }
    }

    fn offers(&mut self) {
        let side = self.side;
        let offers = match &side.offers {
            Offers::Here(offers) if !side.packages.is_empty() => offers,
            Offers::Missing => {
                self.empty("Pardus’un program listesine ulaşılamadı.");
                return self.buttons(vec![("Yeniden dene", Kind::Quiet, Do::Again)]);
            }
            _ => return self.empty("Pardus’un program listesi alınıyor."),
        };
        let mut found = offers
            .iter()
            .filter(|o| side.finds(&o.name, &o.kind) || side.finds(&o.package, ""))
            .filter_map(|o| Some((o, *side.packages.get(&o.package)?)))
            .peekable();
        if found.peek().is_none() {
            return self.empty("Pardus deposunda bu adla bir program yok.");
        }
        for (offer, installed) in found {
            let install = Do::Install(offer.package.clone());
            let (buttons, note) = match (installed, side.working()) {
                (true, _) => (vec![], "Kurulu"),
                (_, true) => (vec![], ""),
                _ => (vec![("Kur", Kind::Quiet, install)], ""),
            };
            self.row(&offer.name, &offer.kind, buttons, note);
        }
    }
}

/// When a task ran last; nothing when it never did.
fn when(of: &Value) -> Option<String> {
    let when = date(of["when"].as_str()?);
    Some(if of["asked"] == true {
        format!("Son çalışma: {when}, elle.")
    } else {
        format!("Son çalışma: {when}.")
    })
}

fn cleaned(of: &Value) -> String {
    let Some(when) = when(of) else {
        return "Henüz çalışmadı.".to_owned();
    };
    let bytes = ["logs", "caches", "packages"].map(|part| of[part].as_u64().unwrap_or(0));
    let freed = match bytes.iter().sum::<u64>() >> 20 {
        0 => "Silinecek gereksiz dosya yoktu.".to_owned(),
        mb @ 1..1024 => format!("{mb} MB yer açıldı."),
        mb => format!("{},{} GB yer açıldı.", mb >> 10, (mb % 1024) * 10 / 1024),
    };
    let not = if of["result"] == "failed" {
        " Bir bölümü tamamlanamadı; sonraki çalışmada yeniden denenecek."
    } else {
        ""
    };
    format!("{when} {freed}{not}")
}

fn prepared(side: &Side, of: &Value) -> String {
    let Some(when) = when(of) else {
        return "Henüz çalışmadı.".to_owned();
    };
    let list = |part: &str| -> Vec<&str> {
        let all = of[part].as_array().into_iter().flatten();
        all.filter_map(Value::as_str).collect()
    };
    let done = match of["result"].as_str() {
        Some("in-use") => {
            return format!("{when} Tahta kullanımda olduğu için hiçbir şey yapılmadı.");
        }
        Some("no-session") => {
            return format!("{when} Tahtada oturum açılmadığı için hiçbir şey yapılmadı.");
        }
        Some("off") => return format!("{when} Beklerken kapatıldığı için yapılmadı."),
        Some("done") => format!(
            "{when} {} pencere kapatıldı, {} program hazır.",
            of["closed"].as_u64().unwrap_or(0),
            of["opened"].as_u64().unwrap_or(0)
        ),
        _ => format!("{when} Tamamlanamadı."),
    };
    let left = match list("left").as_slice() {
        [] => String::new(),
        left => format!(" Açık kalan: {}.", left.join(", ")),
    };
    let missing: Vec<&str> = list("missing").iter().map(|id| side.program(id)).collect();
    let missing = match missing.as_slice() {
        [] => String::new(),
        missing => format!(" Tahtada bulunamayan: {}.", missing.join(", ")),
    };
    format!("{done}{left}{missing}")
}

fn is_system(package: &str) -> bool {
    // Of these two the add-ons may go.
    ["apt", "nemo"].contains(&package) || SYSTEM.iter().any(|s| package.starts_with(s))
}

/// The question before a removal, or why there is none.
fn removal(package: &str, name: &str, plan: &[String]) -> Result<String, String> {
    if plan.is_empty() {
        return Err(format!(
            "“{name}” kaldırılamıyor: Pardus buna izin vermedi."
        ));
    }
    if let Some(part) = plan.iter().find(|p| is_system(p)) {
        return Err(format!(
            "“{name}” buradan kaldırılamaz: tahtanın sistemine ait “{part}” paketi de birlikte gider."
        ));
    }
    let question = format!("“{name}” tahtadan kaldırılsın mı? Belgeler silinmez.");
    let others: Vec<&str> = plan
        .iter()
        .map(String::as_str)
        .filter(|p| *p != package)
        .collect();
    Ok(match others.as_slice() {
        [] => question,
        few if few.len() <= 6 => {
            format!("{question} Birlikte kaldırılacaklar: {}.", few.join(", "))
        }
        many => format!(
            "{question} Birlikte kaldırılacaklar: {} ve {} paket daha.",
            many[..5].join(", "),
            many.len() - 5
        ),
    })
}

/// `a / b`, for drawing.
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "a share needs a few digits"
)]
fn share(a: u64, b: u64) -> f32 {
    (a as f64 / b as f64) as f32
}

fn percent(part: f32) -> String {
    format!("%{}", u(part.clamp(0.0, 1.0) * 100.0))
}

/// `2,5 / 38,9 GB`.
fn of((used, all): (u64, u64)) -> String {
    let gb = |bytes: u64| {
        let tenths = (bytes * 10 + (1 << 29)) >> 30;
        match tenths {
            1000.. => format!("{}", (tenths + 5) / 10),
            _ => format!("{},{}", tenths / 10, tenths % 10),
        }
    };
    format!("{} / {} GB", gb(used), gb(all))
}

fn duration(up: Duration) -> String {
    let minutes = up.as_secs() / 60;
    match (minutes / 1440, minutes / 60 % 24, minutes % 60) {
        (0, 0, m) => format!("{m} dakika"),
        (0, h, 0) => format!("{h} saat"),
        (0, h, m) => format!("{h} saat {m} dakika"),
        (d, 0, _) => format!("{d} gün"),
        (d, h, _) => format!("{d} gün {h} saat"),
    }
}

/// For searching and sorting: small letters, the Turkish ones without their
/// marks, so that "muzik" finds "Müzik".
fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| {
            Some(match c {
                'ı' | 'î' => 'i',
                'ş' => 's',
                'ğ' => 'g',
                'ç' => 'c',
                'ö' => 'o',
                'ü' | 'û' => 'u',
                'â' => 'a',
                // What is left of a small İ.
                '\u{307}' => return None,
                c => c,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::paint::Fonts;

    const SIZE: (usize, usize) = (1300, 900);

    fn side() -> Side {
        let mut side = Side::new(Vec::new(), Arc::new(|_| ()));
        // A connection that ends at once.
        side.session = Some(Session::open(
            vec!["yok-boyle-bir-program".to_owned()],
            Arc::new(|_| ()),
        ));
        side.learn(Report::Stats(Stats {
            cpu: (1000, 900),
            heat: Some(41),
            memory: (2 << 30, 39 << 30),
            disk: (107 << 30, 908 << 30),
            up: Duration::from_secs(61_642),
        }));
        side.learn(Report::Desktop(Desktop::Open(vec![Win {
            id: 7,
            program: "Dosyalar".into(),
            title: "Masaüstü".into(),
        }])));
        side.learn(Report::Programs(
            ["Öykü", "VLC ortam oynatıcısı", "Ayarlar"]
                .map(|name| Program {
                    id: format!("{name}.desktop"),
                    name: name.into(),
                    file: format!("/{name}"),
                })
                .into(),
        ));
        side.learn(Report::Owners(HashMap::from([
            ("/VLC ortam oynatıcısı".into(), "vlc".into()),
            ("/Ayarlar".into(), "cinnamon".into()),
        ])));
        side.learn(Report::Updates(Updates::default()));
        side
    }

    fn draw(side: &mut Side) -> Vec<u32> {
        let mut px = vec![0; SIZE.0 * SIZE.1];
        let fonts = Fonts::load().unwrap();
        let mut p = Painter::new(&mut px, SIZE, &fonts, 1.0);
        let layout = Layout::new(SIZE, 1.0, false, true);
        side.draw(&mut p, layout, ("Bağlı", GREEN), None);
        px
    }

    fn acts(side: &mut Side) -> Vec<Do> {
        draw(side);
        side.hot.iter().map(|(_, what)| what.clone()).collect()
    }

    #[test]
    fn the_picture_gets_what_is_left() {
        let l = Layout::new(SIZE, 1.0, false, true);
        assert_eq!((l.bar, l.picture.y, l.picture.w), (48, 48, 920));
        assert_eq!(l.side.unwrap().x, 920);
        let l = Layout::new(SIZE, 2.0, true, false);
        assert_eq!((l.picture.w, l.picture.h, l.side), (1300, 900, None));
        // Too small for either.
        let l = Layout::new((100, 20), 1.0, false, true);
        assert_eq!((l.picture.w, l.picture.h), (0, 0));
    }

    #[test]
    fn a_recording_changes_the_toolbar() {
        let mut side = side();
        let shown = acts(&mut side);
        assert!(shown.contains(&Do::Record) && shown.contains(&Do::Video));
        side.streams.recording = Recording::On(5);
        let shown = acts(&mut side);
        assert!(shown.contains(&Do::Record) && !shown.contains(&Do::Video));
        side.streams.recording = Recording::Ending;
        let shown = acts(&mut side);
        assert!(!shown.contains(&Do::Record) && shown.contains(&Do::Sound));
        assert_eq!([clock(125), clock(3725)], ["02:05", "1:02:05"]);
    }

    #[test]
    fn a_program_is_closed_and_then_forced() {
        let mut side = side();
        assert!(acts(&mut side).contains(&Do::CloseWindow(7)));
        assert_eq!(side.act(Do::CloseWindow(7)).unwrap(), "kapat 7");
        let now = acts(&mut side);
        assert!(!now.contains(&Do::CloseWindow(7)) && !now.contains(&Do::KillWindow(7)));
        let long_ago = Instant::now().checked_sub(STUCK_AFTER).unwrap();
        side.closing.insert(7, long_ago);
        assert!(acts(&mut side).contains(&Do::KillWindow(7)));
        side.learn(Report::Desktop(Desktop::Open(vec![])));
        assert!(side.closing.is_empty());
    }

    fn tasks() -> Tasks {
        let plan = |at, weekdays| Plan {
            on: true,
            at,
            weekdays,
        };
        Tasks {
            settings: TaskSettings {
                clean: plan(120, false),
                prepare: plan(495, true),
                volume: Some(5),
                programs: vec!["Öykü.desktop".into()],
            },
            running: Vec::new(),
            cleaned: Value::Null,
            prepared: Value::Null,
        }
    }

    #[test]
    fn the_tasks_are_changed_and_then_saved() {
        let mut side = side();
        side.act(Do::Tab(Tab::Tasks));
        assert!(!side.typing());
        draw(&mut side);
        side.learn(Report::Tasks(None));
        let none = acts(&mut side);
        assert!(!none.iter().any(|a| matches!(a, Do::Change(_))));
        side.learn(Report::Tasks(Some(tasks())));
        assert!(acts(&mut side).contains(&Do::Run(Task::Clean)));

        side.act(Do::Change(Change::Time(Task::Clean, -135)));
        side.act(Do::Change(Change::OnOff(Task::Clean)));
        side.act(Do::Change(Change::Days(Task::Prepare)));
        side.act(Do::Change(Change::Quieter));
        side.act(Do::Change(Change::Quieter));
        side.act(Do::Change(Change::Program("Öykü.desktop".into())));
        side.act(Do::Pick);
        assert!(side.typing());
        let vlc = Do::Change(Change::Program("VLC ortam oynatıcısı.desktop".into()));
        assert!(acts(&mut side).contains(&vlc));
        side.act(vlc);
        assert!(!side.typing());
        let now = side.draft.clone().unwrap();
        assert_eq!((now.clean.at, now.clean.on), (23 * 60 + 45, false));
        assert_eq!((now.volume, now.prepare.weekdays), (None, false));
        assert_eq!(now.programs, ["VLC ortam oynatıcısı.desktop"]);

        // Nothing moves from under the pointer with the first change.
        let place = |side: &mut Side| {
            draw(side);
            let days = Do::Change(Change::Days(Task::Prepare));
            side.hot.iter().find(|(_, w)| *w == days).unwrap().0
        };
        let before = place(&mut side);
        let changed = side.draft.take();
        assert_eq!(place(&mut side).y, before.y);
        side.draft = changed;

        // A report of the old ones does not take the changes away.
        side.learn(Report::Tasks(Some(tasks())));
        let shown = acts(&mut side);
        assert!(shown.contains(&Do::Save) && !shown.contains(&Do::Run(Task::Clean)));
        assert_eq!(side.act(Do::Save), Some(now.command()));
        assert!(!acts(&mut side).contains(&Do::Save));
        side.saving = Instant::now().checked_sub(SAVED_WITHIN);
        assert!(acts(&mut side).contains(&Do::Save), "it did not arrive");
        let mut taken = tasks();
        taken.settings = now;
        side.learn(Report::Tasks(Some(taken)));
        assert!(side.draft.is_none());
        // Back to what the board has: nothing to save.
        side.act(Do::Change(Change::Louder));
        side.act(Do::Change(Change::Quieter));
        side.act(Do::Change(Change::Quieter));
        assert!(side.draft.is_none());
    }

    #[test]
    fn the_morning_is_tried_only_after_a_yes() {
        let mut side = side();
        side.learn(Report::Tasks(Some(tasks())));
        side.act(Do::Tab(Tab::Tasks));
        side.wheel(-1.0e6);
        assert!(acts(&mut side).contains(&Do::AskPrepare));
        assert_eq!(side.act(Do::AskPrepare), None);
        assert_eq!(side.act(Do::Yes).unwrap(), "gorev prepare");
        assert!(!acts(&mut side).contains(&Do::AskPrepare), "it runs");
        assert_eq!(side.act(Do::Run(Task::Clean)).unwrap(), "gorev clean");
    }

    #[test]
    fn what_came_of_the_tasks_is_told() {
        let side = side();
        assert_eq!(cleaned(&Value::Null), "Henüz çalışmadı.");
        let of = serde_json::json!({"when": "19 12 02.00", "asked": false, "result": "done",
            "logs": 1_500_u64 << 20, "caches": 100 << 20, "packages": 0});
        assert_eq!(
            cleaned(&of),
            "Son çalışma: 19 Aralık, 02.00. 1,5 GB yer açıldı."
        );
        let of = serde_json::json!({"when": "19 12 08.15", "asked": true, "result": "done",
            "closed": 2, "opened": 1, "left": ["Yazı"], "missing": ["yok.desktop"]});
        assert_eq!(
            prepared(&side, &of),
            "Son çalışma: 19 Aralık, 08.15, elle. 2 pencere kapatıldı, 1 program hazır. \
             Açık kalan: Yazı. Tahtada bulunamayan: yok."
        );
    }

    #[test]
    fn a_locked_board_can_be_opened() {
        let mut side = side();
        assert!(acts(&mut side).contains(&Do::Lock));
        side.learn(Report::Desktop(Desktop::Locked));
        let all = acts(&mut side);
        assert!(all.contains(&Do::Unlock) && !all.contains(&Do::Lock));
        assert_eq!(side.act(Do::Unlock).unwrap(), "kilitac");
        side.learn(Report::Desktop(Desktop::LoggedOut));
        let all = acts(&mut side);
        assert!(!all.contains(&Do::Unlock) && !all.contains(&Do::Lock));
    }

    #[test]
    fn a_removal_is_asked_with_its_plan() {
        let mut side = side();
        side.act(Do::Tab(Tab::Programs));
        let shown = acts(&mut side);
        let remove = Do::AskRemove("vlc".into(), "VLC ortam oynatıcısı".into());
        assert!(shown.contains(&remove));
        // The desktop's own settings and what no package owns are not removed.
        let removals = shown.iter().filter(|a| matches!(a, Do::AskRemove(..)));
        assert_eq!(removals.count(), 1);
        assert_eq!(side.act(remove).unwrap(), "plan vlc");
        assert!(!acts(&mut side).contains(&Do::Yes), "no plan yet");
        side.learn(Report::Plan("gimp".into(), vec!["gimp".into()]));
        assert!(!acts(&mut side).contains(&Do::Yes), "another's plan");
        let with = |more: &str| Report::Plan("vlc".into(), vec!["vlc".into(), more.into()]);
        side.learn(with("cinnamon-core"));
        assert!(
            !acts(&mut side).contains(&Do::Yes),
            "takes the desktop away"
        );
        side.learn(with("vlc-l10n"));
        assert!(acts(&mut side).contains(&Do::Yes));
        assert_eq!(side.act(Do::Yes).unwrap(), "kaldir vlc");
        assert_eq!(side.act(Do::Yes), None, "only once");
        // One at a time.
        let removes = |a: &Do| matches!(a, Do::AskRemove(..));
        assert!(!acts(&mut side).iter().any(removes));
        let done = |at| {
            Report::Job(Job {
                work: Work::Remove,
                package: "vlc".into(),
                at,
            })
        };
        assert_eq!(side.learn(done(At::Unpacking(0.5))), None);
        assert_eq!(side.learn(done(At::Done)).unwrap(), "goruldu");
        assert!(acts(&mut side).contains(&Do::Seen));
    }

    #[test]
    fn the_catalogue_is_fetched_once_and_searched() {
        let mut side = side();
        assert_eq!(side.act(Do::Tab(Tab::Get)).unwrap(), "depo");
        assert_eq!(side.act(Do::Tab(Tab::Get)), None);
        side.learn(Report::Catalogue(None));
        assert!(acts(&mut side).contains(&Do::Again));
        assert_eq!(side.act(Do::Again).unwrap(), "depo");
        let offer = |package: &str, name: &str, kind: &str| Offer {
            package: package.into(),
            name: name.into(),
            kind: kind.into(),
        };
        side.learn(Report::Catalogue(Some(vec![
            offer("gimp", "GIMP", "Grafik"),
            offer("vlc", "VLC", "Oynatıcı"),
            offer("lmms", "LMMS", "Müzik"),
            offer("eski", "Eski program", "Müzik"),
        ])));
        side.learn(Report::Packages(HashMap::from([
            ("gimp".into(), false),
            ("vlc".into(), true),
            ("lmms".into(), false),
        ])));
        let installs = |side: &mut Side| {
            let all = acts(side).into_iter();
            all.filter_map(|a| match a {
                Do::Install(p) => Some(p),
                _ => None,
            })
            .collect::<Vec<_>>()
        };
        assert_eq!(installs(&mut side), ["gimp", "lmms"]);
        side.type_text("muz\n");
        assert_eq!(installs(&mut side), ["lmms"]);
        assert_eq!(side.act(Do::Install("lmms".into())).unwrap(), "kur lmms");
        assert_eq!(installs(&mut side), [""; 0]);
        // A broken connection: the next one is asked again, also when the
        // tab is clicked in between.
        side.news(News::Down("Kesildi.".into()));
        assert!(!side.moves(), "nothing to draw again and again");
        assert_eq!(side.act(Do::Tab(Tab::Get)), None);
        let stats = Report::Stats(Stats::default());
        assert_eq!(side.learn(stats).unwrap(), "depo");
        assert!(!side.working(), "the installation may not have begun");
        // No package list on the board: an answer, not an endless wait.
        side.learn(Report::Catalogue(Some(vec![offer("gimp", "GIMP", "")])));
        side.learn(Report::Packages(HashMap::new()));
        assert!(acts(&mut side).contains(&Do::Again));
    }

    #[test]
    fn the_board_goes_off_only_after_a_yes() {
        let mut side = side();
        assert_eq!(side.act(Do::AskOff), None);
        side.act(Do::No);
        assert_eq!(side.act(Do::Yes), None);
        side.act(Do::AskRestart);
        assert!(acts(&mut side).contains(&Do::Yes));
        assert_eq!(side.act(Do::Yes).unwrap(), "yeniden");
        side.act(Do::AskOff);
        assert_eq!(side.act(Do::Yes).unwrap(), "kapan");
        // Not under a running installation, also when it is heard of later.
        side.act(Do::AskOff);
        side.learn(Report::Job(Job {
            work: Work::Install,
            package: "vlc".into(),
            at: At::Unpacking(0.5),
        }));
        assert_eq!(side.act(Do::Yes), None);
        side.job = None;
        side.act(Do::AskOff);
        side.act(Do::Upgrade);
        let all = acts(&mut side);
        assert!(!all.contains(&Do::Yes));
        assert!(!all.contains(&Do::AskOff) && !all.contains(&Do::AskRestart));
        assert!(!all.contains(&Do::Upgrade));
    }

    #[test]
    fn a_click_is_a_press_and_a_release_on_the_same_thing() {
        let mut side = side();
        draw(&mut side);
        let find = |side: &Side, what: &Do| {
            let (r, _) = side.hot.iter().find(|(_, w)| w == what).unwrap();
            (r.x + r.w / 2, r.y + r.h / 2)
        };
        let panel = find(&side, &Do::Panel);
        let nothing = side.release(Some(panel));
        assert_eq!(nothing, Release::Passed);
        side.press(panel);
        assert_eq!(side.release(Some(panel)), Release::Window(Do::Panel));
        let tab = find(&side, &Do::Tab(Tab::Programs));
        side.press(tab);
        assert_eq!(side.release(Some(panel)), Release::Done);
        assert_eq!(side.tab, Tab::General);
        side.press(tab);
        assert_eq!(side.release(Some(tab)), Release::Done);
        assert!(side.tab == Tab::Programs && side.typing());
        // Only a click on the board gives the keyboard back to it.
        let other = find(&side, &Do::Panel);
        side.press(other);
        side.release(None);
        assert!(side.typing());
        // Its release got lost; the next one is the board's.
        side.press(other);
        side.leave();
        assert!(!side.typing());
        assert_eq!(side.release(Some(other)), Release::Passed);
    }

    #[test]
    fn a_long_list_scrolls_to_its_end_and_no_further() {
        let mut side = side();
        let many = (0..60).map(|i| Program {
            id: format!("{i:02}"),
            name: format!("Program {i:02}"),
            file: String::new(),
        });
        side.learn(Report::Programs(many.collect()));
        side.act(Do::Tab(Tab::Programs));
        let first = acts(&mut side);
        assert!(first.contains(&Do::Launch("00".into())));
        assert!(!first.contains(&Do::Launch("59".into())));
        side.wheel(-1.0e6);
        let last = acts(&mut side);
        assert!(last.contains(&Do::Launch("59".into())));
        assert!(!last.contains(&Do::Launch("00".into())));
        let end = side.scroll;
        assert!(end > 1000 && end < 60 * 52);
        // Nothing of the list can be clicked through the tabs over it.
        for (r, what) in &side.hot {
            assert!(!matches!(what, Do::Launch(_)) || r.y > 48 + 63 + 44);
        }
        side.wheel(1.0e6);
        assert_eq!(side.scroll, 0);
    }

    #[test]
    fn tiny_windows_and_every_state_are_drawn() {
        let fonts = Fonts::load().unwrap();
        for size in [(1, 1), (90, 60), (400, 300), (2000, 1500)] {
            for tab in [Tab::General, Tab::Programs, Tab::Get, Tab::Tasks] {
                let mut side = side();
                side.learn(Report::Tasks(Some(tasks())));
                side.act(Do::Tab(tab));
                side.act(Do::AskOff);
                side.act(Do::Upgrade);
                side.type_text("ğüşiöç");
                for scale in [1.0, 2.5] {
                    let mut px = vec![0; size.0 * size.1];
                    let mut p = Painter::new(&mut px, size, &fonts, scale);
                    let layout = Layout::new(size, scale, false, true);
                    let time = Some(Duration::from_millis(500));
                    side.draw(&mut p, layout, ("Bağlı", GREEN), time);
                }
            }
        }
    }

    #[test]
    fn numbers_read_as_turkish() {
        assert_eq!(of((2_684_354_560, 41_768_300_000)), "2,5 / 38,9 GB");
        assert_eq!(of((114_585_436_160, 975_173_664_768)), "107 / 908 GB");
        assert_eq!(percent(0.084), "%8");
        assert_eq!(duration(Duration::from_secs(61_642)), "17 saat 7 dakika");
        assert_eq!(duration(Duration::from_secs(200_000)), "2 gün 7 saat");
        assert_eq!(duration(Duration::from_secs(30)), "0 dakika");
        assert_eq!(fold("İSTANBUL Işık Çağ"), "istanbul isik cag");
    }

    #[test]
    fn a_removal_tells_what_goes_with_it() {
        let plan = |n: usize| (0..n).map(|i| format!("p{i}")).collect::<Vec<_>>();
        let text = removal("p0", "Ad", &plan(1)).unwrap();
        assert_eq!(text, "“Ad” tahtadan kaldırılsın mı? Belgeler silinmez.");
        assert!(removal("p0", "Ad", &plan(3)).unwrap().ends_with("p1, p2."));
        let text = removal("p0", "Ad", &plan(20)).unwrap();
        assert!(text.ends_with("p5 ve 14 paket daha."), "{text}");
        assert!(removal("p0", "Ad", &[]).is_err());
        let with = |p: &str| removal("p0", "Ad", &["p0".into(), p.into()]);
        for p in ["nemo", "cinnamon-core", "tahtapilot", "openssh-server"] {
            assert!(with(p).unwrap_err().contains(p));
        }
        // An add-on of the archive manager, not the file manager.
        assert!(with("nemo-fileroller").is_ok());
    }
}
