//! The window: shows the board's picture and passes on the mouse, the
//! keyboard, the clipboard and files; the dashboard is beside the picture, or
//! over all of it.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};
#[cfg(windows)]
use std::{
    mem::DropGuard,
    sync::atomic::{AtomicBool, Ordering},
};

use arboard::Clipboard;
use serde_json::{Value, json};
use softbuffer::{Context, Surface};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey},
    platform::modifier_supplement::KeyEventExtModifierSupplement as _,
    window::{
        Cursor as Shape, CursorIcon, CustomCursor, Fullscreen, ResizeDirection, Window,
        WindowAttributes, WindowId,
    },
};

use crate::{
    agent::{self, Agent},
    bar::{Bar, Do, Layout, PAGES, Recording, Release},
    boards::{self, Board, Boards, Held},
    carry::{self, Step, Target},
    desk::{Desk, Look, Said},
    feed::{self, Feed},
    files::{self, Files, LEAVE},
    keys,
    link::{Event, Link, State},
    log, others,
    paint::{AMBER, Drawn, Fonts, GREEN, PAGE, Painter, Panel, RED, Strip, Tone, u},
    record::{self, Record},
    rfb::{Cursor, Out, Rect},
    sound::{self, Sound},
    video::{self, Video},
    view::{Place, Scaler},
    wake::{self, Card},
};

const TITLE: &str = "TahtaPilot · Tahta yönetimi";
/// Instead of `LEAVE` when another board is wanted.
const SWITCH: &str = "öbür tahtaya geçmek için pencereyi kapatın";
const HINT: &str = "Tam ekrandan çıkmak için F11’e basın.";
const DROP_HINT: &str = "Bıraktığınız dosya tahtanın masaüstüne gönderilir.";
const HINT_TIME: Duration = Duration::from_secs(4);
const ANIMATE_EVERY: Duration = Duration::from_millis(33);
/// The board's picture as x11vnc sends it (`tahtapilot-vnc@.service`).
const PICTURE: (u32, u32) = (1920, 1080);
/// x11vnc drops clipboard text that arrives in a session's first 15 s.
const CLIPBOARD_AFTER: Duration = Duration::from_secs(20);

/// After this a button left down by a broken connection is not touched: the
/// board may have been restarted, and the release would be a click.
const RELEASE_WITHIN: Duration = Duration::from_secs(30);

type Failure = Box<dyn std::error::Error>;

/// News from the other threads.
pub enum News {
    Link(Event),
    /// Of the transfer with this number.
    Files(u64, Step),
    Agent(agent::News),
    Desk(Said),
    /// Chosen on this computer for a folder of the board.
    /// Or for the desktops of these boards.
    Picked(Vec<PathBuf>, Option<String>, Vec<Target>),
    /// Of the stream with this number.
    Sound(u64, feed::State),
    Video(u64, feed::State),
    /// Of the recording with this number.
    Record(u64, record::Step),
    /// The answer to something about the list of boards.
    Found(Value),
    /// A board has been called, and came or not.
    Woken(String, Value),
    /// A board is ready, with its name and cards, or why it is not.
    Added(Value, Option<(String, String, Vec<Card>)>),
}

/// Returns the board the window is wanted for next.
pub fn run(
    command: Vec<String>,
    shell: Vec<String>,
    ssh: Vec<String>,
    boards: Boards,
    board: Board,
) -> Result<Option<Board>, Failure> {
    let event_loop = EventLoop::<News>::with_user_event().build()?;
    let mut app = App {
        command,
        shell,
        ssh,
        boards,
        board,
        next: None,
        proxy: event_loop.create_proxy(),
        fonts: Fonts::load()?,
        clipboard: Clipboard::new().ok(),
        open: None,
        failed: None,
    };
    event_loop.run_app(&mut app)?;
    app.failed.map_or(Ok(app.next), Err)
}

struct App {
    command: Vec<String>,
    shell: Vec<String>,
    /// `ssh` and its options, for a board that is being made ready.
    ssh: Vec<String>,
    boards: Boards,
    board: Board,
    /// Wanted once this window has closed.
    next: Option<Board>,
    proxy: EventLoopProxy<News>,
    fonts: Fonts,
    clipboard: Option<Clipboard>,
    open: Option<Open>,
    failed: Option<Failure>,
}

/// What of the window's own the mouse button went down on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pressed {
    Nothing,
    /// "Şimdi dene" on the panel.
    Retry,
    /// The strip, or one of its buttons.
    Strip(Option<usize>),
}

/// What the strip tells about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Of {
    Files,
    Sound,
    Video,
    Record,
}

/// Whose a click of the left button is.
#[derive(Debug, PartialEq, Eq)]
enum Click {
    /// Not the strip's.
    Passed,
    Strip,
    /// A whole click on this button of the strip.
    Button(usize),
}

impl Pressed {
    /// `on` the strip, `at` one of its buttons; `held` while the board has a
    /// button down, whose release belongs to it wherever the pointer is.
    fn click_strip(&mut self, down: bool, on: bool, at: Option<usize>, held: bool) -> Click {
        if down {
            // A release can get lost, to a lock screen for one.
            *self = Self::Nothing;
            if !on || held {
                return Click::Passed;
            }
            *self = Self::Strip(at);
            return Click::Strip;
        }
        let Self::Strip(pressed) = *self else {
            return Click::Passed;
        };
        *self = Self::Nothing;
        at.filter(|_| at == pressed)
            .map_or(Click::Strip, Click::Button)
    }
}

/// What the dashboard shows of the board's picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    /// All of it, in the window beside the dashboard.
    Screen,
    /// A small one, now and then.
    Look,
    Other,
}

/// What the dashboard was told last, and whether that is old.
#[derive(Default)]
struct Told {
    last: String,
    old: bool,
}

/// Everything that exists while the window does.
struct Open {
    window: Rc<Window>,
    proxy: EventLoopProxy<News>,
    surface: Surface<Rc<Window>, Rc<Window>>,
    link: Link,
    state: State,
    /// A picture has been shown, so it stays under the status panel.
    seen: bool,
    started: Instant,
    hint_until: Option<Instant>,
    /// When the window next changes by itself.
    wake: Option<Instant>,
    /// Off when Windows' animation effects are.
    animated: bool,

    /// What the board does when the dashboard asks it.
    agent: Option<Agent>,
    /// Why the dashboard cannot ask the board; empty while it connects.
    down: Option<String>,
    desk: Option<Desk>,
    page: Page,
    /// The board's folder the dashboard is in: files dropped go there. With
    /// `true` the page asks before.
    folder: Option<(String, bool)>,
    /// The ids of the boards chosen on the page of all boards: files go to
    /// them then.
    targets: Vec<String>,
    /// Waiting for the answer.
    unasked: Vec<PathBuf>,
    /// The system's dialog for choosing files is open.
    #[cfg(windows)]
    picking: Arc<AtomicBool>,
    told: Told,
    /// The boards and this window's, as the page is told.
    boards: Value,
    /// One that is being made ready.
    adding: Option<Held>,
    /// While the page does something on several boards.
    doing: Option<Held>,
    /// The ids of those that are being called.
    waking: Vec<String>,
    /// What closing the window leads to, as its warnings end: `LEAVE`, or
    /// `SWITCH` while another board is wanted.
    leave: &'static str,
    bar: Bar,
    /// The scaled picture without anything over it, and what is around it.
    canvas: Vec<u32>,
    layout: Layout,
    place: Option<Place>,
    scaler: Option<Scaler>,

    pointer: PhysicalPosition<f64>,
    /// The board's own pointer shape, and the one shown now.
    board_shape: Shape,
    shape: Shape,
    buttons: u8,
    /// Buttons that were down when the connection broke.
    left_down: Option<(u8, Instant)>,
    wheel: (f64, f64),
    button: Option<Rect>,
    pressed: Pressed,

    files: Files,
    sound: Feed,
    video: Feed,
    record: Record,
    strip: Drawn,
    strip_of: Of,
    /// Files are held over the window.
    hovered: bool,
    /// Each dropped file is an event of its own; they go together.
    dropped: Vec<PathBuf>,

    modifiers: ModifiersState,
    /// What each held key sent, so its release matches its press.
    held: HashMap<PhysicalKey, Vec<u32>>,
    /// This computer's text that the board has already, or that is older
    /// than what was copied there.
    shared_text: Option<String>,
    live_since: Instant,
}

impl ApplicationHandler<News> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.open.is_some() {
            return;
        }
        match Open::new(event_loop, self) {
            Ok(open) => self.open = Some(open),
            Err(e) => {
                self.failed = Some(e);
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, news: News) {
        // The window has no frame of the system's: its own key closes it, the
        // same way the system's would.
        if let News::Desk(Said::Message(text)) = &news
            && closes(text)
            && let Some(id) = self.open.as_ref().map(|open| open.window.id())
        {
            return self.window_event(event_loop, id, WindowEvent::CloseRequested);
        }
        if let News::Desk(Said::Message(text)) = &news
            && let Some(message) = about_boards(text)
        {
            return self.boards_asked(event_loop, &message);
        }
        if let News::Agent(agent::News::Line(line)) = &news
            && let Some(cards) = wake::answered(line)
        {
            return self.keep_cards(&self.board.id.clone(), cards);
        }
        let news = match news {
            News::Found(answer) => return self.boards_answer(answer, None),
            News::Woken(board, answer) => {
                if let Some(open) = &mut self.open {
                    open.waking.retain(|b| *b != board);
                }
                return self.boards_answer(answer, None);
            }
            News::Added(answer, named) => {
                if let Some(open) = &mut self.open {
                    open.adding = None;
                    open.strip_changed();
                }
                let (named, cards) = named.map_or((None, None), |(board, name, cards)| {
                    (Some((board.clone(), name)), Some((board, cards)))
                });
                self.boards_answer(answer, named);
                if let Some((board, cards)) = cards {
                    self.keep_cards(&board, cards);
                }
                return;
            }
            other => other,
        };
        let Some(open) = &mut self.open else { return };
        let event = match news {
            News::Found(_) | News::Woken(..) | News::Added(..) => return,
            News::Link(event) => event,
            News::Files(number, step) => {
                open.files.step(number, step);
                return open.strip_changed();
            }
            News::Agent(news) => return open.agent_says(news),
            News::Desk(Said::Message(text)) => return open.asked(&text),
            News::Desk(Said::Held(held)) => {
                open.hovered = held;
                return open.strip_changed();
            }
            News::Desk(Said::Dropped(paths)) => {
                open.hovered = false;
                if open.folder.as_ref().is_some_and(|f| f.1) {
                    // A folder of the system's: the page asks first.
                    open.unasked = paths;
                    open.tell(&json!({ "tell": "dropped", "data": null }));
                    open.strip_changed();
                } else {
                    let folder = open.folder_path();
                    self.dropped(paths, folder);
                }
                return;
            }
            News::Picked(paths, folder, boards) => return open.send(paths, folder, boards),
            News::Sound(number, state) => {
                open.sound.news(number, state);
                return open.strip_changed();
            }
            News::Video(number, state) => {
                open.video.news(number, state);
                open.rest();
                return open.strip_changed();
            }
            News::Record(number, step) => return open.record_step(number, step),
        };
        match event {
            Event::State(state) => {
                open.enter(state);
                open.wake = None;
            }
            Event::Frame => {}
            Event::Cursor(cursor) => return open.show_cursor(event_loop, &cursor),
            Event::Clipboard(latin1) => {
                let text = from_board(&latin1);
                if !text.is_empty() {
                    // x11vnc also sends back what it was given; setting that
                    // again would cost the text its formatting here.
                    let same = plain_text(&mut self.clipboard).as_ref() == Some(&text);
                    let set = |c: &mut Clipboard| c.set_text(&text).is_ok();
                    if same || self.clipboard.as_mut().is_some_and(set) {
                        open.shared_text = Some(text.clone());
                    }
                }
                open.files.copied(carry::copied_paths(&text));
                return open.strip_changed();
            }
        }
        open.window.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(open) = &mut self.open else { return };
        match event {
            // Both are asked, so one more try is enough.
            WindowEvent::CloseRequested if !open.may_close() => {
                open.strip_changed();
            }
            WindowEvent::CloseRequested => {
                open.let_go();
                open.window.set_visible(false);
                open.files.end();
                open.record.end();
                open.sound.close();
                open.video.close();
                open.agent = None;
                open.link.close();
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = open.redraw(&self.fonts) {
                    self.failed = Some(e.into());
                    event_loop.exit();
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                open.place_desk();
                open.window.request_redraw();
            }
            // Alt+Tab would leave Alt held on the board.
            WindowEvent::Focused(false) => open.let_go(),
            // Windows gives the keyboard to the window, not to what is in it.
            WindowEvent::Focused(true) if open.page != Page::Screen => {
                if let Some(desk) = &open.desk {
                    desk.focus(true);
                }
            }
            WindowEvent::ModifiersChanged(m) => open.modifiers = m.state(),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => open.key(&event, &mut self.clipboard),
            WindowEvent::CursorMoved { position, .. } => {
                open.pointer = position;
                if let Some(edge) = open.edge() {
                    let shape: Shape = grip(edge).into();
                    if shape != open.shape {
                        open.window.set_cursor(shape.clone());
                        open.shape = shape;
                    }
                } else {
                    open.point(false);
                    open.hover();
                }
            }
            WindowEvent::CursorLeft { .. } => {
                // The last place on the board stays: a button may still have
                // to come up there.
                open.bar.hover(None);
                if open.bar.dirty {
                    open.window.request_redraw();
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                if down
                    && button == MouseButton::Left
                    && let Some(edge) = open.edge()
                {
                    let _ = open.window.drag_resize_window(edge);
                } else {
                    open.click(button, down);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => open.scroll(delta),
            WindowEvent::HoveredFile(_) | WindowEvent::HoveredFileCancelled => {
                open.hovered = matches!(event, WindowEvent::HoveredFile(_));
                open.window.request_redraw();
            }
            WindowEvent::DroppedFile(path) => {
                open.hovered = false;
                open.dropped.push(path);
            }
            _ => {}
        }
    }

    /// Wakes up only while something on the window moves by itself.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(open) = &mut self.open else { return };
        let paths = std::mem::take(&mut open.dropped);
        if !paths.is_empty() {
            self.dropped(paths, None);
        }
        let Some(open) = &mut self.open else { return };
        let now = Instant::now();
        // Checked here and not on the timer's own event: a moving mouse
        // would keep cancelling that one.
        if open.wake.is_some_and(|t| t <= now) {
            open.wake = None;
            open.hint_until = open.hint_until.filter(|t| *t > now);
            open.files.expire(now);
            open.record.expire(now);
            for held in [&mut open.adding, &mut open.doing].into_iter().flatten() {
                held.expire(now);
            }
            open.show_recording();
            open.strip_changed();
        }
        if open.leave == SWITCH && !open.warns() && !event_loop.exiting() {
            open.leave = LEAVE;
            self.next = None;
        }
        if open.told.old {
            open.sync();
        }
        if open.wake.is_none() {
            let own = match &open.state {
                State::Connecting | State::Receiving => open.animated.then(|| now + ANIMATE_EVERY),
                State::Lost { retry_at, .. } => {
                    // The next change of the seconds shown.
                    let left = retry_at.saturating_duration_since(now);
                    Some(now + Duration::from_nanos(u64::from(left.subsec_nanos()) + 1_000_000))
                }
                State::Live => open.hint_until,
            };
            let moves = open.animated
                && (open.files.waiting()
                    || open.sound.waiting()
                    || open.video.waiting()
                    || open.record.waiting());
            // The dashboard moves its own.
            let line = (moves && open.page == Page::Screen).then(|| now + ANIMATE_EVERY);
            let adding = open.adding.as_ref().and_then(Held::until);
            let doing = open.doing.as_ref().and_then(Held::until);
            let (files, record) = (open.files.until(), open.record.until());
            open.wake = [own, line, files, record, adding, doing]
                .into_iter()
                .flatten()
                .min();
        }
        event_loop.set_control_flow(open.wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

impl App {
    fn boards_told(&self) -> Value {
        let now = json!({ "id": self.board.id, "name": self.board.name });
        json!({ "now": now, "all": self.boards.told() })
    }

    /// The boards chosen on the page.
    fn targets(&self) -> Option<Vec<Target>> {
        let chosen = self.open.as_ref().map_or(&[][..], |open| &open.targets);
        targets(&self.boards, chosen, &self.board.id, &self.shell, &self.ssh)
    }

    /// To the chosen boards, or to the folder or desktop of this window's.
    fn dropped(&mut self, paths: Vec<PathBuf>, folder: Option<String>) {
        let boards = self.targets();
        let Some(open) = &mut self.open else { return };
        match boards {
            None => open.send(paths, folder, Vec::new()),
            Some(boards) if boards.is_empty() => {}
            Some(boards) => open.send(paths, None, boards),
        }
    }

    /// The page wants another board, or something done with their list.
    fn boards_asked(&mut self, event_loop: &ActiveEventLoop, message: &Value) {
        let (id, with) = (message["id"].clone(), &message["with"]);
        let board = with["id"].as_str().unwrap_or_default().to_owned();
        let name = boards::name(with["name"].as_str().unwrap_or_default());
        let unnamed = || refused(&id, ("tahta-ad", String::new()));
        match message["do"].as_str().unwrap_or_default() {
            "pc.boards.open" => self.open_next(event_loop, &board),
            "pc.boards.name" => {
                let known = self.boards.all.iter().any(|b| b.id == board);
                match name {
                    Some(name) if known => {
                        let done = json!({ "id": id, "ok": null });
                        self.boards_answer(done, Some((board, name)));
                    }
                    _ => self.boards_answer(unnamed(), None),
                }
            }
            "pc.boards.remove" => {
                let done = self.board_removed(&board);
                self.boards_answer(answered(&id, done), None);
            }
            "pc.boards.order" => {
                let done = self.boards_ordered(&with["ids"]);
                self.boards_answer(answered(&id, done), None);
            }
            "pc.boards.find" => self.boards_away(id, |boards, _| boards::found(boards)),
            "pc.boards.who" => self.boards_away(id, move |boards, _| boards::who(boards, &board)),
            "pc.boards.show" => self.boards_away(id, move |boards, _| {
                boards::show(boards, &board).map(|()| Value::Null)
            }),
            "pc.boards.look" => {
                self.boards_away(id, move |boards, ssh| others::look(ssh, boards, &board));
            }
            "pc.boards.ask" => {
                let (what, given) = (with["do"].clone(), with["with"].clone());
                self.boards_away(id, move |boards, ssh| {
                    let what = what.as_str().unwrap_or_default();
                    others::pass(ssh, boards, &board, what, &given)
                });
            }
            "pc.boards.targets" => {
                let Some(open) = &mut self.open else { return };
                let ids = with["ids"].as_array().into_iter().flatten();
                open.targets = ids.filter_map(|i| i.as_str().map(str::to_owned)).collect();
            }
            "pc.boards.upload" => {
                let boards = self.targets().filter(|b| !b.is_empty());
                if let (Some(open), Some(boards)) = (&self.open, boards) {
                    open.pick(false, boards);
                }
            }
            "pc.boards.doing" => {
                let Some(open) = &mut self.open else { return };
                open.doing = with["on"].as_bool().unwrap_or(false).then(Held::working);
                open.strip_changed();
            }
            "pc.boards.wake" => {
                let Some(open) = &mut self.open else { return };
                if open.waking.contains(&board) {
                    let busy = refused(&id, ("uyandir-suruyor", String::new()));
                    return self.boards_answer(busy, None);
                }
                open.waking.push(board.clone());
                open.strip_changed();
                let (boards, proxy) = (self.boards.clone(), self.proxy.clone());
                let ssh = self.ssh.clone();
                std::thread::spawn(move || {
                    let answer = match wake::wake(&boards, &board, &ssh) {
                        Ok(()) => json!({ "id": id, "ok": null }),
                        Err(why) => refused(&id, why),
                    };
                    let _ = proxy.send_event(News::Woken(board, answer));
                });
            }
            "pc.boards.add" => {
                let Some(name) = name else {
                    return self.boards_answer(unnamed(), None);
                };
                let Some(open) = &mut self.open else { return };
                if open.adding.is_some() {
                    let busy = refused(&id, ("tahta-ekleniyor", String::new()));
                    return self.boards_answer(busy, None);
                }
                open.adding = Some(Held::adding(board.clone()));
                open.told.old = true;
                let (boards, proxy) = (self.boards.clone(), self.proxy.clone());
                let ssh = self.ssh.clone();
                std::thread::spawn(move || {
                    let (answer, named) = match boards::prepare(&boards, &board, &ssh) {
                        Ok(cards) => {
                            let done = json!({ "id": id, "ok": null });
                            (done, Some((board, name, cards)))
                        }
                        Err(why) => (refused(&id, why), None),
                    };
                    let _ = proxy.send_event(News::Added(answer, named));
                });
            }
            _ => {}
        }
    }

    /// Asks other boards, or the server about them, while the window goes on.
    fn boards_away<Code: AsRef<str>>(
        &self,
        id: Value,
        ask: impl FnOnce(&Boards, &[String]) -> Result<Value, (Code, String)> + Send + 'static,
    ) {
        let (boards, ssh) = (self.boards.clone(), self.ssh.clone());
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let answer = match ask(&boards, &ssh) {
                Ok(found) => json!({ "id": id, "ok": found }),
                Err(why) => refused(&id, why),
            };
            let _ = proxy.send_event(News::Found(answer));
        });
    }

    fn board_removed(&mut self, board: &str) -> Result<(), boards::Refused> {
        let adding = self.open.as_ref().and_then(|open| open.adding.as_ref());
        if adding.is_some_and(|a| a.id == board) {
            return Err(("tahta-ekleniyor", String::new()));
        }
        self.boards.remove(board, &self.board.id)
    }

    fn boards_ordered(&mut self, ids: &Value) -> Result<(), boards::Refused> {
        let ids = ids.as_array().into_iter().flatten();
        let ids: Vec<String> = ids.filter_map(|i| i.as_str().map(str::to_owned)).collect();
        self.boards.order(&ids).map_err(|e| {
            log::write(&format!("the list of boards: {e}"));
            ("tahta-yaz", e.to_string())
        })
    }

    /// Closes this window as its own key would; `main` opens the next one.
    fn open_next(&mut self, event_loop: &ActiveEventLoop, board: &str) {
        let wanted = self.boards.all.iter().find(|b| b.id == board);
        let wanted = wanted.filter(|b| b.id != self.board.id).cloned();
        let window = self.open.as_ref().map(|open| open.window.id());
        if let (Some(wanted), Some(window)) = (wanted, window) {
            self.next = Some(wanted);
            self.window_event(event_loop, window, WindowEvent::CloseRequested);
            // Something that would be lost may hold it open; the warning's
            // answer is then the next closing.
            if let Some(open) = self.open.as_mut().filter(|_| !event_loop.exiting()) {
                open.leave = SWITCH;
                open.strip_changed();
            }
        }
    }

    /// What a board can be switched on with, for when it is off.
    fn keep_cards(&mut self, board: &str, cards: Vec<Card>) {
        // In a trial the one that answers is not the board.
        if std::env::var_os("TP_EKRAN_SHELL").is_some() {
            return;
        }
        if let Err(e) = self.boards.keep_cards(board, cards) {
            log::write(&format!("the list of boards: {e}"));
        }
        let told = self.boards_told();
        if let Some(open) = &mut self.open {
            open.boards = told;
            open.sync();
        }
    }

    /// Writes a name down, if there is one, and answers the page.
    fn boards_answer(&mut self, mut answer: Value, named: Option<(String, String)>) {
        if let Some((board, name)) = named {
            if let Err(e) = self.boards.put(&board, &name) {
                log::write(&format!("the list of boards: {e}"));
                answer = refused(&answer["id"], ("tahta-yaz", e.to_string()));
            } else if board == self.board.id {
                self.board.name = name;
            }
        }
        let told = self.boards_told();
        let Some(open) = &mut self.open else { return };
        open.window.set_title(&title(&self.board.name));
        open.boards = told;
        open.sync();
        open.tell(&answer);
    }
}

/// Of the list, in its order, those that are chosen, each with the command
/// that reaches it; `None` when nothing is chosen. A chosen one that is not on
/// the list any more is left out: no other board stands in for it.
fn targets(
    boards: &Boards,
    chosen: &[String],
    own: &str,
    shell: &[String],
    ssh: &[String],
) -> Option<Vec<Target>> {
    let target = |b: &Board| Target {
        name: b.name.clone(),
        shell: if b.id == own {
            shell.to_vec()
        } else {
            boards.reach(ssh, b)
        },
    };
    let all = boards.all.iter().filter(|b| chosen.contains(&b.id));
    (!chosen.is_empty()).then(|| all.map(target).collect())
}

fn answered(id: &Value, done: Result<(), boards::Refused>) -> Value {
    match done {
        Ok(()) => json!({ "id": id, "ok": null }),
        Err(why) => refused(id, why),
    }
}

fn refused(id: &Value, (why, detail): (impl AsRef<str>, String)) -> Value {
    json!({ "id": id, "error": why.as_ref(), "detail": detail })
}

impl Open {
    fn new(event_loop: &ActiveEventLoop, app: &App) -> Result<Self, Failure> {
        let window = Rc::new(event_loop.create_window(attributes(event_loop, &app.board.name))?);
        let context = Context::new(Rc::clone(&window))?;
        let surface = Surface::new(&context, Rc::clone(&window))?;
        let proxy = app.proxy.clone();
        let link = Link::open(app.command.clone(), move |event| {
            // Fails only after the window is gone.
            let _ = proxy.send_event(News::Link(event));
        });
        let proxy = app.proxy.clone();
        let files = Files::new(
            app.shell.clone(),
            files::downloads(),
            Arc::new(move |number, step| {
                let _ = proxy.send_event(News::Files(number, step));
            }),
        );
        let proxy = app.proxy.clone();
        let agent = Agent::open(
            app.shell.clone(),
            Arc::new(move |news| {
                let _ = proxy.send_event(News::Agent(news));
            }),
        );
        let proxy = app.proxy.clone();
        let canvas = link.canvas();
        let look: Look = Box::new(move || canvas.look());
        let desk = Desk::open(&window, look, move |said| {
            let _ = proxy.send_event(News::Desk(said));
        });
        let (sound, video, record) = streams(app, &link);
        record.recover();
        Ok(Self {
            window,
            surface,
            link,
            state: State::Connecting,
            seen: false,
            started: Instant::now(),
            hint_until: None,
            wake: None,
            animated: animations_on(),
            agent: Some(agent),
            down: Some(String::new()),
            page: if desk.is_some() {
                Page::Look
            } else {
                Page::Screen
            },
            desk,
            folder: None,
            targets: Vec::new(),
            unasked: Vec::new(),
            #[cfg(windows)]
            picking: Arc::default(),
            told: Told::default(),
            boards: app.boards_told(),
            adding: None,
            doing: None,
            waking: Vec::new(),
            leave: LEAVE,
            proxy: app.proxy.clone(),
            bar: Bar::default(),
            canvas: Vec::new(),
            layout: Layout::default(),
            place: None,
            scaler: None,
            pointer: PhysicalPosition::default(),
            board_shape: CursorIcon::Default.into(),
            shape: CursorIcon::Default.into(),
            buttons: 0,
            left_down: None,
            wheel: (0.0, 0.0),
            button: None,
            pressed: Pressed::Nothing,
            files,
            sound,
            video,
            record,
            strip: Drawn::default(),
            strip_of: Of::Files,
            hovered: false,
            dropped: Vec::new(),
            modifiers: ModifiersState::empty(),
            held: HashMap::new(),
            shared_text: None,
            live_since: Instant::now(),
        })
    }

    fn live(&self) -> bool {
        self.state == State::Live
    }

    /// The strip says something else, or is gone.
    fn strip_changed(&mut self) {
        self.wake = None;
        self.told.old = true;
        self.window.request_redraw();
    }

    fn enter(&mut self, state: State) {
        self.bar.dirty = true;
        self.told.old = true;
        if state == State::Live {
            self.seen = true;
            // A new session on the board shares no text with this computer.
            self.shared_text = None;
            self.live_since = Instant::now();
            self.state = state;
            // x11vnc lets go of the keys itself when a connection breaks
            // (`-clear_keys`), but not of a mouse button. The board ignores
            // the press of a button that is already down.
            if let Some((buttons, since)) = self.left_down.take()
                && since.elapsed() < RELEASE_WITHIN
            {
                self.buttons = buttons;
                self.point(true);
                self.buttons = 0;
                self.point(true);
            }
            return;
        }
        if self.live() {
            self.held.clear();
            if self.buttons != 0 {
                self.left_down = Some((std::mem::take(&mut self.buttons), Instant::now()));
            }
            self.board_shape = CursorIcon::Default.into();
        }
        if self.pressed == Pressed::Retry {
            self.pressed = Pressed::Nothing;
        }
        self.state = state;
        self.hover();
    }

    fn redraw(&mut self, fonts: &Fonts) -> Result<(), softbuffer::SoftBufferError> {
        // The dashboard is over everything.
        if self.page != Page::Screen {
            return Ok(());
        }
        let size = self.window.inner_size();
        let (Some(w), Some(h)) = (
            std::num::NonZeroU32::new(size.width),
            std::num::NonZeroU32::new(size.height),
        ) else {
            return Ok(());
        };
        let size = (size.width as usize, size.height as usize);
        #[expect(clippy::cast_possible_truncation, reason = "1.0 to 5.0")]
        let scale = self.window.scale_factor() as f32;
        let full = self.window.fullscreen().is_some();
        let layout = Layout::new(size, scale, self.desk.is_some(), full);
        self.update_canvas(layout);
        let time = self.animated.then(|| self.started.elapsed());
        if self.bar.dirty {
            let state = match self.state {
                State::Live => ("Tahtaya bağlı", GREEN),
                State::Connecting | State::Receiving => ("Bağlanıyor", AMBER),
                State::Lost { .. } => ("Bağlantı yok", RED),
            };
            let large = self.window.is_maximized();
            let mut painter = Painter::new(&mut self.canvas, size, fonts, scale);
            self.bar.draw(&mut painter, layout.bar, state, large);
        }
        let strip = self.strip();
        self.surface.resize(w, h)?;
        let mut buffer = self.surface.buffer_mut()?;
        buffer.copy_from_slice(&self.canvas);
        let mut painter = Painter::new(&mut buffer, size, fonts, scale);
        painter.area = layout.picture;
        self.button = None;
        if self.state == State::Live {
            if self.hint_until.is_some() {
                painter.hint(HINT);
            }
        } else {
            if self.seen {
                painter.fade();
            } else {
                painter.fill(layout.picture, (0.0, 0.0), PAGE);
            }
            let note;
            let panel = match &self.state {
                State::Connecting | State::Live => Panel {
                    chip: "Bağlanıyor",
                    waiting: true,
                    text: "Tahtaya güvenli bağlantı kuruluyor.",
                    note: None,
                    button: None,
                    pressed: false,
                },
                State::Receiving => Panel {
                    chip: "Bağlandı",
                    waiting: true,
                    text: "Tahtanın ekranı alınıyor.",
                    note: None,
                    button: None,
                    pressed: false,
                },
                State::Lost { reason, retry_at } => {
                    let left = retry_at.saturating_duration_since(Instant::now());
                    let seconds = left.as_secs() + 1;
                    note = format!("{seconds} saniye sonra yeniden denenecek.");
                    Panel {
                        chip: "Bağlantı yok",
                        waiting: false,
                        text: reason,
                        note: Some(&note),
                        button: Some("Şimdi dene"),
                        pressed: self.pressed == Pressed::Retry,
                    }
                }
            };
            self.button = painter.panel(&panel, time);
        }
        let pressed = match self.pressed {
            Pressed::Strip(button) => button,
            _ => None,
        };
        self.strip = strip.map_or_else(Drawn::default, |s| painter.strip(&s, pressed, time));
        if self.hovered {
            painter.drop_here(DROP_HINT);
        }
        self.window.pre_present_notify();
        buffer.present()
    }

    /// What has to be said now, and by whom.
    fn strip(&mut self) -> Option<Strip> {
        // An offer can wait, files on their way are shown.
        let first = self.record.warns() || !self.files.busy();
        let adding = self.adding.as_ref().and_then(Held::strip);
        let doing = self.doing.as_ref().and_then(Held::strip);
        let strips = [
            (Of::Files, adding),
            (Of::Files, doing),
            (Of::Record, self.record.strip().filter(|_| first)),
            (Of::Files, self.files.strip()),
            (Of::Record, self.record.strip()),
            (Of::Video, self.video.strip()),
            (Of::Sound, self.sound.strip()),
        ];
        let found = strips.into_iter().find_map(|(of, s)| Some((of, s?)));
        let (of, strip) = found.unzip();
        self.strip_of = of.unwrap_or(Of::Files);
        let leave = self.leave;
        strip.map(|s| Strip {
            text: s.text.replace(LEAVE, leave),
            ..s
        })
    }

    /// Whether the window can close; what would be lost warns first.
    fn may_close(&mut self) -> bool {
        self.files.may_close()
            & self.record.may_close()
            & self.adding.as_mut().is_none_or(Held::may_close)
            & self.doing.as_mut().is_none_or(Held::may_close)
    }

    fn warns(&self) -> bool {
        let mut held = [&self.adding, &self.doing].into_iter().flatten();
        self.files.warns() || self.record.warns() || held.any(|h| h.until().is_some())
    }

    fn press_strip(&mut self, i: usize) {
        match self.strip_of {
            Of::Files => self.files.press(i),
            Of::Sound => self.toggle_sound(),
            Of::Video => self.toggle_video(),
            Of::Record => {
                self.record.press(i);
                self.recording_changed();
            }
        }
        self.strip_changed();
    }

    /// Tells the dashboard how everything on this side is, if that changed.
    fn sync(&mut self) {
        self.told.old = false;
        let strip = self.strip();
        let Some(desk) = &self.desk else { return };
        let (link, why) = match &self.state {
            State::Connecting => ("connecting", ""),
            State::Receiving => ("receiving", ""),
            State::Live => ("live", ""),
            State::Lost { reason, .. } => ("lost", reason.as_str()),
        };
        let strip = strip.map(|s| {
            let (tone, part) = match s.tone {
                Tone::Plain => ("plain", None),
                Tone::Busy(part) => ("busy", part),
                Tone::Done => ("done", None),
                Tone::Failed => ("failed", None),
            };
            json!({ "text": s.text, "tone": tone, "part": part, "buttons": s.buttons })
        });
        let recording = match self.bar.recording {
            Recording::Off => Value::Null,
            Recording::On(seconds) => json!(seconds),
            Recording::Ending => json!("ending"),
        };
        let now = json!({
            "tell": "pc",
            "data": {
                "link": link,
                "why": why,
                "down": self.down,
                "strip": strip,
                "sound": self.sound.is_on(),
                "smooth": self.video.is_on(),
                "recording": recording,
                "held": self.hovered,
                "seen": self.seen,
                "board": self.boards["now"],
                "boards": self.boards["all"],
                "waking": self.waking,
                "adding": self.adding.as_ref().map_or("", |a| &a.id),
            },
        });
        let now = now.to_string();
        if now != self.told.last {
            desk.tell(&now);
            self.told.last = now;
        }
    }

    fn agent_says(&mut self, news: agent::News) {
        match news {
            agent::News::Line(line) => {
                if self.down.take().is_some() {
                    if let Some(agent) = &self.agent {
                        agent.send(wake::question());
                    }
                    self.sync();
                }
                if let Some(desk) = &self.desk {
                    desk.tell(&line);
                }
            }
            agent::News::Down(why) => {
                self.down = Some(why);
                self.sync();
            }
        }
    }

    /// The dashboard wants something of the board, or of this window.
    fn asked(&mut self, text: &str) {
        let Ok(message) = serde_json::from_str::<Value>(text) else {
            return;
        };
        let with = &message["with"];
        let what = message["do"].as_str().unwrap_or_default();
        let Some(own) = what.strip_prefix("pc.") else {
            match &self.agent {
                Some(agent) if self.down.is_none() => agent.send(message.to_string()),
                _ => self.tell(&json!({ "id": message["id"], "error": "baglanti", "detail": "" })),
            }
            return;
        };
        let yes = |key: &str| with[key].as_bool().unwrap_or(false);
        match own {
            // It has just been loaded, perhaps again.
            "ready" => {
                self.told.last.clear();
                // A page that begins anew has chosen none.
                self.targets.clear();
            }
            "page" => {
                self.show(if yes("screen") {
                    Page::Screen
                } else if yes("look") {
                    Page::Look
                } else {
                    Page::Other
                });
            }
            "folder" => {
                let path = with["path"].as_str();
                self.folder = path.map(|p| (p.to_owned(), yes("asks")));
                self.unasked.clear();
            }
            "drop" => {
                let paths = std::mem::take(&mut self.unasked);
                if yes("go") && !paths.is_empty() {
                    self.files.send(paths, self.folder_path());
                }
            }
            // What the system's frame did before the window lost it.
            "drag" => {
                if self.window.fullscreen().is_none() {
                    let _ = self.window.drag_window();
                }
            }
            "resize" => {
                let free = self.window.fullscreen().is_none() && !self.window.is_maximized();
                if let Some(edge) = with["edge"].as_str().and_then(edge_named).filter(|_| free) {
                    let _ = self.window.drag_resize_window(edge);
                }
            }
            "small" => self.window.set_minimized(true),
            "large" => {
                if self.window.fullscreen().is_none() {
                    self.window.set_maximized(!self.window.is_maximized());
                }
            }
            "full" => self.toggle_fullscreen(),
            "sound" => self.toggle_sound(),
            "video" => self.toggle_video(),
            "record" => self.toggle_record(),
            "shot" => {
                let said = match self.link.canvas().shot() {
                    Some(jpeg) if self.live() => save_shot(&files::pictures(), &jpeg),
                    _ => Err("goruntu-yok"),
                };
                let id = &message["id"];
                self.tell(&match said {
                    Ok(name) => json!({ "id": id, "ok": name }),
                    Err(why) => json!({ "id": id, "error": why, "detail": "" }),
                });
            }
            "retry" => {
                if matches!(self.state, State::Lost { .. }) {
                    self.link.retry_now();
                }
                if let Some(agent) = self.agent.as_ref().filter(|_| self.down.is_some()) {
                    agent.retry_now();
                }
            }
            "strip" => {
                // It may have other buttons by now.
                let button = self.strip().and_then(|s| {
                    let mut all = s.buttons.iter();
                    all.position(|&label| with["button"] == *label)
                });
                if let Some(button) = button {
                    self.press_strip(button);
                }
            }
            "upload" => self.pick(yes("folders"), Vec::new()),
            "download" => {
                let paths = with["paths"].as_array().into_iter().flatten();
                let paths: Vec<String> =
                    paths.filter_map(Value::as_str).map(str::to_owned).collect();
                if !paths.is_empty() {
                    self.files.fetch(paths);
                }
            }
            _ => {}
        }
        self.strip_changed();
    }

    /// To the desktops of these boards; without any to a folder of this
    /// window's board, or its desktop.
    fn send(&mut self, paths: Vec<PathBuf>, folder: Option<String>, boards: Vec<Target>) {
        if boards.is_empty() {
            self.files.send(paths, folder);
        } else {
            self.files.send_to(&paths, boards);
        }
        self.strip_changed();
    }

    fn folder_path(&self) -> Option<String> {
        self.folder.as_ref().map(|f| f.0.clone())
    }

    fn tell(&self, message: &Value) {
        if let Some(desk) = &self.desk {
            desk.tell(&message.to_string());
        }
    }

    /// Windows' own dialog, on a thread of its own: the picture goes on. A
    /// second press opens no second one.
    #[cfg(windows)]
    fn pick(&self, folders: bool, boards: Vec<Target>) {
        if self.picking.swap(true, Ordering::Relaxed) {
            return;
        }
        let picking = Arc::clone(&self.picking);
        let folder = self.folder_path();
        let proxy = self.proxy.clone();
        let dialog = rfd::FileDialog::new()
            .set_title(if boards.is_empty() {
                "Tahtaya gönderilecekleri seçin"
            } else {
                "Seçili tahtalara gönderilecekleri seçin"
            })
            .set_parent(&*self.window);
        std::thread::spawn(move || {
            // Also when the dialog panics: else no other one would ever open.
            let _over = DropGuard::new((), move |()| picking.store(false, Ordering::Relaxed));
            let chosen = if folders {
                dialog.pick_folders()
            } else {
                dialog.pick_files()
            };
            if let Some(paths) = chosen {
                let _ = proxy.send_event(News::Picked(paths, folder, boards));
            }
        });
    }

    #[cfg(not(windows))]
    fn pick(&self, _: bool, boards: Vec<Target>) {
        let _ = self
            .proxy
            .send_event(News::Picked(Vec::new(), None, boards));
    }

    fn show(&mut self, page: Page) {
        let Some(desk) = &self.desk else { return };
        if page != self.page {
            // Between the other pages it has the keyboard already.
            if Page::Screen == page || Page::Screen == self.page {
                desk.focus(page != Page::Screen);
            }
            self.page = page;
            self.layout = Layout::default();
        }
        if page != Page::Screen {
            self.let_go();
            if self.window.fullscreen().is_some() {
                self.window.set_fullscreen(None);
                self.hint_until = None;
            }
        }
        self.place_desk();
        self.rest();
    }

    /// The dashboard covers the window, or only its part beside the picture.
    fn place_desk(&mut self) {
        let size = self.window.inner_size();
        // A minimised window keeps the size of a small plate: its dashboard
        // rests until it is back, and asks the board for nothing.
        let small = self.window.is_minimized() == Some(true);
        if small || size.width == 0 || size.height == 0 {
            if let Some(desk) = &mut self.desk {
                let (x, y, w, h) = (0, 0, 0, 0);
                desk.place(Rect { x, y, w, h });
            }
            return;
        }
        let size = (size.width as usize, size.height as usize);
        #[expect(clippy::cast_possible_truncation, reason = "1.0 to 5.0")]
        let scale = self.window.scale_factor() as f32;
        let full = self.window.fullscreen().is_some();
        let page = self.page;
        if let Some(desk) = &mut self.desk {
            let back = desk.place(if page == Page::Screen {
                Layout::new(size, scale, true, full).pages
            } else {
                let (w, h) = size;
                Rect { x: 0, y: 0, w, h }
            });
            // The keyboard may have come to the window before its dashboard did.
            if back && page != Page::Screen && self.window.has_focus() {
                desk.focus(true);
            }
        }
    }

    /// Brings the scaled picture up to date with the board's.
    fn update_canvas(&mut self, layout: Layout) {
        let mut frame = self.link.frame();
        let size = layout.size;
        let place = Place::fit((frame.w, frame.h), layout.picture);
        if layout != self.layout || place != self.place {
            self.layout = layout;
            self.bar.dirty = true;
            self.canvas.clear();
            self.canvas.resize(size.0 * size.1, PAGE);
            self.place = place;
            frame.touch_all();
        }
        let (Some(place), Some(changed)) = (place, frame.dirty.take()) else {
            return;
        };
        if !self.scaler.as_ref().is_some_and(|s| s.fits(place)) {
            self.scaler = Some(Scaler::new(place));
        }
        if let Some(scaler) = &self.scaler {
            scaler.draw(&frame, changed, place, &mut self.canvas, size.0);
        }
    }

    /// The board's own pointer shape, drawn here so it never lags.
    fn show_cursor(&mut self, event_loop: &ActiveEventLoop, cursor: &Cursor) {
        let side = |n| u16::try_from(n).unwrap_or(0);
        // The touch screen's session hides its pointer; the mouse here
        // still needs one.
        let empty = cursor.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 0);
        let source = CustomCursor::from_rgba(
            cursor.rgba.clone(),
            side(cursor.w),
            side(cursor.h),
            side(cursor.hot_x.min(cursor.w.saturating_sub(1))),
            side(cursor.hot_y.min(cursor.h.saturating_sub(1))),
        );
        self.board_shape = match source {
            Ok(source) if !empty => event_loop.create_custom_cursor(source).into(),
            _ => CursorIcon::Default.into(),
        };
        self.hover();
    }

    /// Where the pointer is on the toolbar.
    fn around(&self) -> Option<(usize, usize)> {
        if !self.over(self.layout.bar) {
            return None;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "it is inside the window"
        )]
        Some((self.pointer.x as usize, self.pointer.y as usize))
    }

    /// Marks what the pointer is on and gives it its shape there.
    fn hover(&mut self) {
        let around = self.around();
        let beside = self.outside() && self.buttons == 0;
        let shape = if self.bar.hover(around) {
            CursorIcon::Pointer.into()
        } else if beside {
            CursorIcon::Default.into()
        } else {
            self.board_shape.clone()
        };
        if shape != self.shape {
            self.window.set_cursor(shape.clone());
            self.shape = shape;
        }
        if self.bar.dirty {
            self.window.request_redraw();
        }
    }

    /// A click on the toolbar; true when it was its own. What
    /// went down on the board's picture comes up there.
    fn click_around(&mut self, button: MouseButton, down: bool) -> bool {
        let around = self.around();
        if button != MouseButton::Left {
            return down && around.is_some();
        }
        if down {
            match around.filter(|_| self.buttons == 0) {
                // The toolbar is the window's title bar too: its bare part moves the window.
                Some(at) if self.bar.bare(at) => {
                    self.bar.leave();
                    if self.window.fullscreen().is_none() {
                        let _ = self.window.drag_window();
                    }
                }
                Some(at) => self.bar.press(at),
                None => self.bar.leave(),
            }
            self.window.request_redraw();
            return around.is_some();
        }
        match self.bar.release(around) {
            Release::Passed => return false,
            Release::Do(Do::Sound) => self.toggle_sound(),
            Release::Do(Do::Video) => self.toggle_video(),
            Release::Do(Do::Record) => self.toggle_record(),
            Release::Do(Do::FullScreen) => self.toggle_fullscreen(),
            Release::Do(Do::Small) => self.window.set_minimized(true),
            Release::Do(Do::Large) => self.window.set_maximized(!self.window.is_maximized()),
            Release::Do(Do::Close) => {
                let _ = self.proxy.send_event(News::Desk(Said::Message(
                    json!({ "do": "pc.close" }).to_string(),
                )));
            }
            Release::Nothing => {}
        }
        self.strip_changed();
        true
    }

    fn toggle_sound(&mut self) {
        self.sound.toggle();
        self.bar.sound = self.sound.is_on();
        self.bar.dirty = true;
        self.strip_changed();
    }

    fn toggle_video(&mut self) {
        self.video.toggle();
        if !self.video.is_on() {
            self.link.take_back();
            self.rest();
        }
        self.bar.video = self.video.is_on();
        self.bar.dirty = true;
        self.strip_changed();
    }

    /// The recording has the smooth picture in it, so that one makes room.
    fn toggle_record(&mut self) {
        if self.record.ending() {
            return;
        }
        let smooth = !self.record.is_on() && self.video.is_on();
        if smooth {
            self.toggle_video();
        }
        self.record.toggle(smooth);
        self.recording_changed();
    }

    fn record_step(&mut self, number: u64, step: record::Step) {
        self.record.step(number, step);
        self.rest();
        self.recording_changed();
    }

    /// The connection's own picture rests while another one is shown, or
    /// none.
    fn rest(&self) {
        let unseen = self.page == Page::Other;
        self.link
            .rest(unseen || self.video.plays() || self.record.plays());
    }

    fn recording_changed(&mut self) {
        if let Some(smooth) = self.record.just_ended() {
            self.link.take_back();
            self.rest();
            if smooth && !self.video.is_on() {
                self.toggle_video();
            }
        }
        self.show_recording();
        self.strip_changed();
    }

    fn show_recording(&mut self) {
        let recording = match self.record.length() {
            Some(length) => Recording::On(length.as_secs()),
            None if self.record.ending() => Recording::Ending,
            None => Recording::Off,
        };
        self.bar.dirty |= self.bar.recording != recording;
        self.bar.recording = recording;
    }

    /// Sends the pointer; beside the picture only while a button is held.
    fn point(&self, always: bool) {
        if !self.live() {
            return;
        }
        if let Some(place) = self.place {
            let (x, y, outside) = place.to_board(self.pointer.x, self.pointer.y);
            let covered = outside || self.strip.at.is_some_and(|r| self.over(r));
            if always || !covered || self.buttons != 0 {
                self.link.send(Out::Pointer {
                    buttons: self.buttons,
                    x,
                    y,
                });
            }
        }
    }

    /// The window's edge under the pointer where the window paints itself:
    /// without the system's frame this is where it is sized.
    fn edge(&self) -> Option<ResizeDirection> {
        if self.window.fullscreen().is_some() || self.window.is_maximized() {
            return None;
        }
        let size = self.window.inner_size();
        edge_at(
            (self.pointer.x, self.pointer.y),
            (f64::from(size.width), f64::from(size.height)),
            6.0 * self.window.scale_factor(),
        )
    }

    fn outside(&self) -> bool {
        self.place
            .is_none_or(|p| p.to_board(self.pointer.x, self.pointer.y).2)
    }

    /// The pointer is in this part of the window.
    fn over(&self, r: Rect) -> bool {
        let inside = |p: f64, start: usize, len: usize| {
            let range = u32::try_from(start).unwrap_or(0)..u32::try_from(start + len).unwrap_or(0);
            p >= f64::from(range.start) && p < f64::from(range.end)
        };
        inside(self.pointer.x, r.x, r.w) && inside(self.pointer.y, r.y, r.h)
    }

    /// A click on the strip is not for the board. A button that went down on
    /// the board's picture comes up there too, wherever the pointer is.
    fn click_strip(&mut self, button: MouseButton, down: bool) -> bool {
        let on_strip = self.strip.at.is_some_and(|r| self.over(r));
        if button != MouseButton::Left {
            return down && on_strip;
        }
        let at = self.strip.buttons.iter().position(|r| self.over(*r));
        let held = self.buttons != 0;
        match self.pressed.click_strip(down, on_strip, at, held) {
            Click::Passed => return false,
            Click::Strip => {}
            Click::Button(i) => self.press_strip(i),
        }
        self.strip_changed();
        true
    }

    fn click(&mut self, button: MouseButton, down: bool) {
        // The keyboard follows the mouse from the dashboard to the board.
        if let Some(desk) = self.desk.as_ref().filter(|_| down) {
            desk.focus(false);
        }
        if self.click_strip(button, down) || self.click_around(button, down) {
            return;
        }
        if !self.live() {
            if button == MouseButton::Left {
                let on_button = self.button.is_some_and(|r| self.over(r));
                if !down && on_button && self.pressed == Pressed::Retry {
                    self.link.retry_now();
                }
                self.pressed = if down && on_button {
                    Pressed::Retry
                } else {
                    Pressed::Nothing
                };
                self.window.request_redraw();
            }
            return;
        }
        let bit = match button {
            MouseButton::Left => 1,
            MouseButton::Middle => 2,
            MouseButton::Right => 4,
            _ => return,
        };
        if down && self.outside() {
            return;
        }
        let was = self.buttons;
        self.buttons = if down { was | bit } else { was & !bit };
        if self.buttons != was {
            self.point(true);
        }
    }

    fn scroll(&mut self, delta: MouseScrollDelta) {
        if !self.live() || self.outside() || self.strip.at.is_some_and(|r| self.over(r)) {
            return;
        }
        let (x, y) = match delta {
            MouseScrollDelta::LineDelta(x, y) => (f64::from(x), f64::from(y)),
            MouseScrollDelta::PixelDelta(p) => (p.x / 40.0, p.y / 40.0),
        };
        self.wheel.0 += x;
        self.wheel.1 += y;
        // RFB has one button for each direction; a notch is a click of it.
        for (bit, turned) in [
            (8, take_notches(&mut self.wheel.1, 1.0)),
            (16, take_notches(&mut self.wheel.1, -1.0)),
            (32, take_notches(&mut self.wheel.0, 1.0)),
            (64, take_notches(&mut self.wheel.0, -1.0)),
        ] {
            for _ in 0..turned {
                self.buttons |= bit;
                self.point(true);
                self.buttons &= !bit;
                self.point(true);
            }
        }
    }

    fn key(&mut self, event: &KeyEvent, clipboard: &mut Option<Clipboard>) {
        let down = event.state == ElementState::Pressed;
        if event.logical_key == Key::Named(NamedKey::F11) {
            if down && !event.repeat {
                self.toggle_fullscreen();
            }
            return;
        }
        if event.logical_key == Key::Named(NamedKey::F12) {
            if down && !event.repeat {
                self.tell(&json!({ "tell": "back", "data": null }));
            }
            return;
        }
        if !self.live() {
            if down && event.logical_key == Key::Named(NamedKey::Enter) {
                self.link.retry_now();
            }
            return;
        }
        if !down {
            for sym in self.held.remove(&event.physical_key).unwrap_or_default() {
                self.link.send(Out::Key { down: false, sym });
            }
            return;
        }
        let ctrl = self.modifiers.control_key();
        let alt = self.modifiers.alt_key();
        // Alt+F4 closes this window, not the program on the board.
        if alt && event.logical_key == Key::Named(NamedKey::F4) {
            return;
        }
        // Windows reports AltGr as Ctrl and Alt: the character is ready here
        // and the board must not see a Ctrl.
        if event.logical_key == Key::Named(NamedKey::AltGraph) {
            self.release(&[keys::CONTROL_LEFT]);
            return;
        }
        let pastes = ctrl && event.physical_key == PhysicalKey::Code(KeyCode::KeyV)
            || self.modifiers.shift_key() && event.logical_key == Key::Named(NamedKey::Insert);
        // A typed paste sent no V. Its repeats must not send one either: the
        // board would paste its own, older text each time.
        if pastes && event.repeat && !self.held.contains_key(&event.physical_key) {
            return;
        }
        if pastes && !event.repeat && self.paste(clipboard) {
            return;
        }
        let copies = ctrl
            && matches!(
                event.physical_key,
                PhysicalKey::Code(KeyCode::KeyC | KeyCode::KeyX)
            );
        if copies && !event.repeat {
            // From now on the board's copy is the newer one, even when it is
            // a picture, of which nothing arrives here.
            self.shared_text = plain_text(clipboard);
        }
        // winit reports no modifier for AltGr, so both mean a real Ctrl+Alt,
        // which Windows also turns into the AltGr character.
        let key = if ctrl && alt {
            keys::shifted(event.key_without_modifiers(), self.modifiers.shift_key())
        } else {
            event.logical_key.clone()
        };
        let syms = match self.held.get(&event.physical_key) {
            // A repeated key repeats what it sent.
            Some(syms) if event.repeat => syms.clone(),
            _ => keys::of_press(&key, event.location, event.text.as_deref(), ctrl || alt),
        };
        for out in keys::to_send(&syms, event.repeat) {
            self.link.send(out);
        }
        if !syms.is_empty() {
            self.held.insert(event.physical_key, syms);
        }
    }

    /// Hands this computer's newer text over before the board pastes.
    /// It goes only when the user pastes: whatever else is copied here,
    /// a password for one, never reaches the classroom. Returns whether the
    /// text was typed, and the key is done.
    fn paste(&mut self, clipboard: &mut Option<Clipboard>) -> bool {
        let Some(text) = plain_text(clipboard) else {
            return false;
        };
        match handover(
            &text,
            self.shared_text.as_deref(),
            self.live_since.elapsed(),
        ) {
            Handover::Nothing => return false,
            Handover::Clipboard(latin1) => {
                self.link.send(Out::Clipboard(latin1));
                self.shared_text = Some(text);
                return false;
            }
            Handover::Typed => {}
        }
        let modifiers: Vec<u32> = self.held.values().flatten().copied().collect();
        for sym in &modifiers {
            self.link.send(Out::Key {
                down: false,
                sym: *sym,
            });
        }
        for c in text.chars() {
            let sym = keys::of_char(c);
            self.link.send(Out::Key { down: true, sym });
            self.link.send(Out::Key { down: false, sym });
        }
        for sym in modifiers {
            self.link.send(Out::Key { down: true, sym });
        }
        true
    }

    fn release(&mut self, only: &[u32]) {
        for syms in self.held.values_mut() {
            for sym in syms.extract_if(.., |s| only.contains(s)) {
                self.link.send(Out::Key { down: false, sym });
            }
        }
    }

    /// Releases every key and button on the board.
    fn let_go(&mut self) {
        self.pressed = Pressed::Nothing;
        for sym in self.held.drain().flat_map(|(_, syms)| syms) {
            self.link.send(Out::Key { down: false, sym });
        }
        if self.buttons != 0 {
            self.buttons = 0;
            self.point(true);
        }
    }

    fn toggle_fullscreen(&mut self) {
        let full = self.window.fullscreen().is_none();
        if full && self.page != Page::Screen {
            self.tell(&json!({ "tell": "screen", "data": null }));
            self.show(Page::Screen);
        }
        self.window
            .set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
        self.hint_until = full.then(|| Instant::now() + HINT_TIME);
        self.place_desk();
        self.strip_changed();
    }
}

/// The edge or corner within `near` of the window's border, if any.
fn edge_at(at: (f64, f64), size: (f64, f64), near: f64) -> Option<ResizeDirection> {
    let (west, east) = (at.0 < near, at.0 >= size.0 - near);
    let (north, south) = (at.1 < near, at.1 >= size.1 - near);
    Some(match (north, south, west, east) {
        (true, _, true, _) => ResizeDirection::NorthWest,
        (true, _, _, true) => ResizeDirection::NorthEast,
        (_, true, true, _) => ResizeDirection::SouthWest,
        (_, true, _, true) => ResizeDirection::SouthEast,
        (true, ..) => ResizeDirection::North,
        (_, true, ..) => ResizeDirection::South,
        (_, _, true, _) => ResizeDirection::West,
        (_, _, _, true) => ResizeDirection::East,
        _ => return None,
    })
}

/// The page's own key, or the toolbar's, asks the window to close.
fn closes(message: &str) -> bool {
    serde_json::from_str::<Value>(message).is_ok_and(|m| m["do"] == "pc.close")
}

/// A message about the list of boards: it is the program's, not the window's.
fn about_boards(message: &str) -> Option<Value> {
    let message: Value = serde_json::from_str(message).ok()?;
    let ours = message["do"].as_str()?.starts_with("pc.boards.");
    ours.then_some(message)
}

/// An edge as the page names it.
fn edge_named(name: &str) -> Option<ResizeDirection> {
    Some(match name {
        "n" => ResizeDirection::North,
        "s" => ResizeDirection::South,
        "e" => ResizeDirection::East,
        "w" => ResizeDirection::West,
        "ne" => ResizeDirection::NorthEast,
        "nw" => ResizeDirection::NorthWest,
        "se" => ResizeDirection::SouthEast,
        "sw" => ResizeDirection::SouthWest,
        _ => return None,
    })
}

/// The pointer that says which way an edge pulls.
fn grip(edge: ResizeDirection) -> CursorIcon {
    match edge {
        ResizeDirection::North | ResizeDirection::South => CursorIcon::NsResize,
        ResizeDirection::East | ResizeDirection::West => CursorIcon::EwResize,
        ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::NwseResize,
        ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::NeswResize,
    }
}

/// The taskbar tells two boards' windows apart by it.
fn title(board: &str) -> String {
    format!("{board} · {TITLE}")
}

/// The first window: in the middle of the screen, as large as is useful.
fn attributes(event_loop: &ActiveEventLoop, board: &str) -> WindowAttributes {
    let mut attributes = Window::default_attributes()
        .with_title(title(board))
        // The window is a machine's panel: it carries its own keys and edges.
        .with_decorations(false)
        // A trial must not take the keyboard from whoever is typing.
        .with_active(std::env::var_os("TP_EKRAN_QUIET").is_none())
        .with_min_inner_size(LogicalSize::new(1080, 640));
    let monitor = event_loop
        .primary_monitor()
        .or_else(|| event_loop.available_monitors().next());
    if let Some(monitor) = monitor {
        let screen = monitor.size();
        #[expect(clippy::cast_possible_truncation, reason = "1.0 to 5.0")]
        let bar = u(Painter::TOOLBAR * monitor.scale_factor() as f32);
        let bar = u32::try_from(bar).unwrap_or(0);
        #[expect(clippy::cast_possible_truncation, reason = "1.0 to 5.0")]
        let pages = u(PAGES * monitor.scale_factor() as f32);
        let pages = u32::try_from(pages).unwrap_or(0);
        let (w, h) = first_size((screen.width, screen.height), (pages, bar));
        let origin = monitor.position();
        attributes = attributes
            .with_inner_size(PhysicalSize::new(w, h))
            .with_position(PhysicalPosition::new(
                origin.x + (screen.width.saturating_sub(w) / 2).cast_signed(),
                origin.y + (screen.height.saturating_sub(h) / 3).cast_signed(),
            ));
    }
    #[cfg(windows)]
    {
        use winit::{
            platform::windows::{IconExtWindows as _, WindowAttributesExtWindows as _},
            window::Icon,
        };
        attributes = attributes
            .with_window_icon(Icon::from_resource(1, None).ok())
            .with_undecorated_shadow(true);
    }
    attributes
}

/// The board's sound, its smooth picture and the recording, all off.
fn streams(app: &App, link: &Link) -> (Feed, Feed, Record) {
    let proxy = app.proxy.clone();
    let sound = Feed::new(
        app.shell.clone(),
        &sound::WORDS,
        || Box::new(Sound),
        Arc::new(move |number, state| {
            let _ = proxy.send_event(News::Sound(number, state));
        }),
    );
    let proxy = app.proxy.clone();
    let source = || {
        let (canvas, drawn) = (link.canvas(), app.proxy.clone());
        move || {
            let drawn = drawn.clone();
            let changed = move || {
                let _ = drawn.send_event(News::Link(Event::Frame));
            };
            Video::new(canvas.next(), Box::new(changed))
        }
    };
    let make = source();
    let video = Feed::new(
        app.shell.clone(),
        &video::WORDS,
        move || Box::new(make()),
        Arc::new(move |number, state| {
            let _ = proxy.send_event(News::Video(number, state));
        }),
    );
    let proxy = app.proxy.clone();
    let record = Record::new(
        app.shell.clone(),
        (record::work(), files::recordings()),
        source(),
        Arc::new(move |number, step| {
            let _ = proxy.send_event(News::Record(number, step));
        }),
    );
    (sound, video, record)
}

/// Keeps a picture of the board's screen; returns the file's name.
fn save_shot(into: &Path, jpeg: &[u8]) -> Result<String, &'static str> {
    let name = chrono::Local::now().format("Tahta görüntüsü %Y-%m-%d %H.%M.%S");
    let saved = std::fs::create_dir_all(into)
        .and_then(|()| record::take_name(into, &name.to_string(), "jpg"))
        .and_then(|path| {
            std::fs::write(&path, jpeg).inspect_err(|_| {
                let _ = std::fs::remove_file(&path);
            })?;
            Ok(path)
        });
    match saved {
        Ok(path) => Ok(path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()),
        Err(e) => {
            log::write(&format!("picture not saved: {e}"));
            Err("goruntu-yazilamadi")
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Handover {
    /// The board has it already.
    Nothing,
    Clipboard(Vec<u8>),
    Typed,
}

/// How this computer's `text` reaches the board before a paste. RFB's
/// clipboard knows only Latin-1; ı, ş and ğ are not in it.
fn handover(text: &str, shared: Option<&str>, live_for: Duration) -> Handover {
    if shared == Some(text) {
        return Handover::Nothing;
    }
    let latin1: Option<Vec<u8>> = text.chars().map(|c| u8::try_from(c).ok()).collect();
    match latin1 {
        Some(latin1) if live_for > CLIPBOARD_AFTER => Handover::Clipboard(latin1),
        _ => Handover::Typed,
    }
}

/// Windows' "animation effects" setting.
#[cfg(windows)]
fn animations_on() -> bool {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let mask = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Control Panel\\Desktop")
        .and_then(|key| key.get_raw_value("UserPreferencesMask"));
    // Bit 33: client area animation.
    mask.map_or(true, |mask| mask.bytes.get(4).is_none_or(|b| b & 2 != 0))
}

#[cfg(not(windows))]
const fn animations_on() -> bool {
    true
}

/// The first window: the picture's shape beside the dashboard's pages and
/// under the toolbar, as large as it
/// fits with some desktop left around it, and never larger than the picture
/// itself.
fn first_size((w, h): (u32, u32), (pages, bar): (u32, u32)) -> (u32, u32) {
    let (pw, ph) = PICTURE;
    let (w, h) = (
        (w * 9 / 10).saturating_sub(pages),
        (h * 17 / 20).saturating_sub(bar),
    );
    let (w, h) = if w >= pw && h >= ph {
        PICTURE
    } else if w * ph <= h * pw {
        (w, w * ph / pw)
    } else {
        (h * pw / ph, h)
    };
    (w + pages, h + bar)
}

/// Takes the whole notches of one direction out of `wheel`.
fn take_notches(wheel: &mut f64, direction: f64) -> u32 {
    let mut n = 0;
    while *wheel * direction >= 1.0 && n < 20 {
        *wheel -= direction;
        n += 1;
    }
    n
}

fn plain_text(clipboard: &mut Option<Clipboard>) -> Option<String> {
    let text = clipboard.as_mut()?.get_text().ok()?;
    Some(text.replace("\r\n", "\n")).filter(|t| !t.is_empty())
}

/// Text copied on the board. x11vnc passes on what the program there gave
/// it as Latin-1: Chrome's is UTF-8 all the same, and GTK writes a letter
/// outside Latin-1 as `\u0131`.
fn from_board(bytes: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return unescape(text);
    }
    unescape(&bytes.iter().copied().map(char::from).collect::<String>())
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let digits = match rest.as_bytes().get(1) {
            Some(b'u') => 4,
            Some(b'U') => 8,
            _ => 0,
        };
        // GTK never escapes what Latin-1 has.
        let letter = rest
            .get(2..2 + digits)
            .filter(|hex| hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .and_then(char::from_u32)
            .filter(|c| *c > '\u{FF}');
        let used = letter.map_or(1, |_| 2 + digits);
        out.push(letter.unwrap_or('\\'));
        rest = &rest[used..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_window_keeps_the_shape() {
        assert_eq!(first_size((3840, 2160), (0, 0)), PICTURE);
        assert_eq!(first_size((3840, 2160), (348, 72)), (2268, 1152));
        assert_eq!(first_size((1920, 1080), (0, 0)), (1632, 918));
        assert_eq!(first_size((1080, 1920), (0, 0)), (972, 546));
    }

    #[test]
    fn the_window_is_sized_from_its_edges_only() {
        let size = (1000.0, 600.0);
        let at = |x, y| edge_at((x, y), size, 6.0);
        assert_eq!(at(500.0, 300.0), None);
        assert_eq!(at(6.0, 300.0), None);
        assert_eq!(at(5.9, 300.0), Some(ResizeDirection::West));
        assert_eq!(at(994.0, 300.0), Some(ResizeDirection::East));
        assert_eq!(at(500.0, 0.0), Some(ResizeDirection::North));
        assert_eq!(at(500.0, 599.0), Some(ResizeDirection::South));
        assert_eq!(at(2.0, 2.0), Some(ResizeDirection::NorthWest));
        assert_eq!(at(998.0, 2.0), Some(ResizeDirection::NorthEast));
        assert_eq!(at(2.0, 598.0), Some(ResizeDirection::SouthWest));
        assert_eq!(at(998.0, 598.0), Some(ResizeDirection::SouthEast));
    }

    #[test]
    fn only_its_own_key_closes_the_window() {
        assert!(closes(r#"{"do":"pc.close","with":{}}"#));
        // A file may be called so.
        assert!(!closes(r#"{"do":"files.rename","with":{"to":"pc.close"}}"#));
        assert!(!closes("pc.close"));
    }

    #[test]
    fn the_boards_are_the_programs_own_matter() {
        assert!(about_boards(r#"{"id":1,"do":"pc.boards.find","with":{}}"#).is_some());
        assert!(about_boards(r#"{"do":"files.list","with":{"path":"pc.boards.find"}}"#).is_none());
        assert!(about_boards("pc.boards.find").is_none());
    }

    #[test]
    fn the_page_names_each_edge() {
        for (name, edge) in [
            ("n", ResizeDirection::North),
            ("s", ResizeDirection::South),
            ("e", ResizeDirection::East),
            ("w", ResizeDirection::West),
            ("ne", ResizeDirection::NorthEast),
            ("nw", ResizeDirection::NorthWest),
            ("se", ResizeDirection::SouthEast),
            ("sw", ResizeDirection::SouthWest),
        ] {
            assert_eq!(edge_named(name), Some(edge));
        }
        assert_eq!(edge_named("up"), None);
        assert_eq!(edge_named(""), None);
    }

    #[test]
    fn a_picture_never_takes_the_place_of_another() {
        let into = std::env::temp_dir().join(format!("tp-resim-{}", std::process::id()));
        let names: Vec<String> = (0..3).map(|_| save_shot(&into, b"x").unwrap()).collect();
        assert_eq!(std::fs::read_dir(&into).unwrap().count(), 3, "{names:?}");
        assert!(
            names[0].starts_with("Tahta görüntüsü 2")
                && Path::new(&names[0]).extension().is_some_and(|e| e == "jpg")
        );
        std::fs::remove_dir_all(&into).unwrap();
        // A file stands where the folder would be.
        std::fs::write(&into, b"").unwrap();
        assert_eq!(save_shot(&into, b"x"), Err("goruntu-yazilamadi"));
        std::fs::remove_file(&into).unwrap();
    }

    #[test]
    fn a_click_belongs_to_where_it_began() {
        let mut p = Pressed::Nothing;
        // A whole click on a button, and one that slid off it.
        assert_eq!(p.click_strip(true, true, Some(1), false), Click::Strip);
        assert_eq!(p.click_strip(false, true, Some(1), false), Click::Button(1));
        assert_eq!(p.click_strip(true, true, Some(1), false), Click::Strip);
        assert_eq!(p.click_strip(false, false, None, false), Click::Strip);
        // Pulled from the board onto the strip: both ends are the board's.
        assert_eq!(p.click_strip(true, false, None, false), Click::Passed);
        assert_eq!(p.click_strip(false, true, Some(0), true), Click::Passed);
        // The release on the strip got lost; the board still gets its own.
        assert_eq!(p.click_strip(true, true, None, false), Click::Strip);
        assert_eq!(p.click_strip(true, false, None, false), Click::Passed);
        assert_eq!(p.click_strip(false, false, None, true), Click::Passed);
    }

    #[test]
    fn text_travels_the_way_it_survives() {
        let late = CLIPBOARD_AFTER + Duration::from_secs(1);
        assert_eq!(handover("a", Some("a"), Duration::ZERO), Handover::Nothing);
        assert_eq!(
            handover("çö", Some("a"), late),
            Handover::Clipboard(vec![0xE7, 0xF6])
        );
        // x11vnc would drop it, and ı is not in Latin-1.
        assert_eq!(handover("çö", None, Duration::ZERO), Handover::Typed);
        assert_eq!(handover("ışık", None, late), Handover::Typed);
    }

    #[test]
    fn copied_text_keeps_its_turkish_letters() {
        assert_eq!(from_board(b"plain"), "plain");
        assert_eq!(from_board(b"\xe7\xf6\xfc"), "çöü");
        assert_eq!(from_board("ışık çö".as_bytes()), "ışık çö");
        assert_eq!(
            from_board(b"\\u0131\\u015f\\u0131k \\U0001f600 \xe7"),
            "ışık 😀 ç"
        );
        // Not GTK's escapes: these stay as they are.
        for same in [
            "C:\\users\\ali",
            "\\u0041",
            "\\u01",
            "\\",
            "\\u+131",
            "a\\uç",
        ] {
            assert_eq!(from_board(same.as_bytes()), same);
        }
    }

    #[test]
    fn files_go_only_to_boards_that_are_chosen() {
        let board = |id: &str, name: &str| Board {
            id: id.into(),
            name: name.into(),
            host: Some(format!("root@{name}")),
            cards: Vec::new(),
        };
        // The first board of an old list may have no id.
        let boards = Boards::of(vec![board("", "Benim"), board("b", "B"), board("c", "C")]);
        let words = |all: &[&str]| all.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        let go = |chosen: &[&str]| {
            let (shell, ssh) = (words(&["kendi"]), words(&["ssh", "-T"]));
            targets(&boards, &words(chosen), "", &shell, &ssh)
        };
        let to = |name: &str, shell: &[&str]| Target {
            name: name.into(),
            shell: words(shell),
        };
        assert_eq!(go(&[]), None);
        assert_eq!(
            go(&["c", ""]).unwrap(),
            [to("Benim", &["kendi"]), to("C", &["ssh", "-T", "root@C"])]
        );
        assert_eq!(
            go(&["yok", "b"]).unwrap(),
            [to("B", &["ssh", "-T", "root@B"])]
        );
        // Gone from the list: nobody gets it, this window's board neither.
        assert_eq!(go(&["yok"]), Some(Vec::new()));
    }

    #[test]
    fn touchpads_add_up_to_notches() {
        let mut wheel = 0.0;
        let mut turned = 0;
        for _ in 0..10 {
            wheel += 0.25;
            turned += take_notches(&mut wheel, 1.0);
        }
        assert_eq!(turned, 2);
        assert_eq!(take_notches(&mut wheel, -1.0), 0);
        wheel = -3.0;
        assert_eq!(take_notches(&mut wheel, -1.0), 3);
    }
}
