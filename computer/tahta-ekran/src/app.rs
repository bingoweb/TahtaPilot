//! The window: shows the board's picture and passes on the mouse, the
//! keyboard, the clipboard and files.

use std::{
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use arboard::Clipboard;
use softbuffer::{Context, Surface};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey},
    platform::modifier_supplement::KeyEventExtModifierSupplement as _,
    window::{CursorIcon, CustomCursor, Fullscreen, Window, WindowId},
};

use crate::{
    carry::{self, Step},
    files::{self, Files},
    keys,
    link::{Event, Link, State},
    paint::{Drawn, Fonts, INK, PAGE, Painter, Panel},
    rfb::{Cursor, Out, Rect},
    view::{Place, Scaler},
};

const TITLE: &str = "Tahta ekranı – tam ekran için F11";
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
}

pub fn run(command: Vec<String>, shell: Vec<String>) -> Result<(), Failure> {
    let event_loop = EventLoop::<News>::with_user_event().build()?;
    let mut app = App {
        command,
        shell,
        proxy: event_loop.create_proxy(),
        fonts: Fonts::load()?,
        clipboard: Clipboard::new().ok(),
        open: None,
        failed: None,
    };
    event_loop.run_app(&mut app)?;
    app.failed.map_or(Ok(()), Err)
}

struct App {
    command: Vec<String>,
    shell: Vec<String>,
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

/// Everything that exists while the window does.
struct Open {
    window: Rc<Window>,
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

    /// The scaled picture without anything over it.
    canvas: Vec<u32>,
    size: (usize, usize),
    place: Option<Place>,
    scaler: Option<Scaler>,

    pointer: PhysicalPosition<f64>,
    buttons: u8,
    /// Buttons that were down when the connection broke.
    left_down: Option<(u8, Instant)>,
    wheel: (f64, f64),
    button: Option<Rect>,
    pressed: Pressed,

    files: Files,
    strip: Drawn,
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
        let Some(open) = &mut self.open else { return };
        let event = match news {
            News::Link(event) => event,
            News::Files(number, step) => {
                open.files.step(number, step);
                return open.strip_changed();
            }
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
            WindowEvent::CloseRequested if !open.files.may_close() => open.strip_changed(),
            WindowEvent::CloseRequested => {
                open.let_go();
                open.window.set_visible(false);
                open.files.end();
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
                open.window.request_redraw();
            }
            // Alt+Tab would leave Alt held on the board.
            WindowEvent::Focused(false) => open.let_go(),
            WindowEvent::ModifiersChanged(m) => open.modifiers = m.state(),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => open.key(&event, &mut self.clipboard),
            WindowEvent::CursorMoved { position, .. } => {
                open.pointer = position;
                open.point(false);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                open.click(button, state == ElementState::Pressed);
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
        if !open.dropped.is_empty() {
            open.files.send(std::mem::take(&mut open.dropped));
            open.strip_changed();
        }
        let now = Instant::now();
        // Checked here and not on the timer's own event: a moving mouse
        // would keep cancelling that one.
        if open.wake.is_some_and(|t| t <= now) {
            open.wake = None;
            open.hint_until = open.hint_until.filter(|t| *t > now);
            open.files.expire(now);
            open.window.request_redraw();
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
            let moves = open.animated && open.files.waiting();
            let line = moves.then(|| now + ANIMATE_EVERY);
            open.wake = [own, line, open.files.until()].into_iter().flatten().min();
        }
        event_loop.set_control_flow(open.wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

impl Open {
    fn new(event_loop: &ActiveEventLoop, app: &App) -> Result<Self, Failure> {
        let mut attributes = Window::default_attributes()
            .with_title(TITLE)
            .with_min_inner_size(LogicalSize::new(640, 360));
        let monitor = event_loop
            .primary_monitor()
            .or_else(|| event_loop.available_monitors().next());
        if let Some(monitor) = monitor {
            let screen = monitor.size();
            let (w, h) = first_size((screen.width, screen.height));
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
            use winit::{platform::windows::IconExtWindows as _, window::Icon};
            attributes = attributes.with_window_icon(Icon::from_resource(1, None).ok());
        }
        let window = Rc::new(event_loop.create_window(attributes)?);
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
            canvas: Vec::new(),
            size: (0, 0),
            place: None,
            scaler: None,
            pointer: PhysicalPosition::default(),
            buttons: 0,
            left_down: None,
            wheel: (0.0, 0.0),
            button: None,
            pressed: Pressed::Nothing,
            files,
            strip: Drawn::default(),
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
        self.window.request_redraw();
    }

    fn enter(&mut self, state: State) {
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
            self.window.set_cursor(CursorIcon::Default);
        }
        if self.pressed == Pressed::Retry {
            self.pressed = Pressed::Nothing;
        }
        self.state = state;
    }

    fn redraw(&mut self, fonts: &Fonts) -> Result<(), softbuffer::SoftBufferError> {
        let size = self.window.inner_size();
        let (Some(w), Some(h)) = (
            std::num::NonZeroU32::new(size.width),
            std::num::NonZeroU32::new(size.height),
        ) else {
            return Ok(());
        };
        let size = (size.width as usize, size.height as usize);
        self.update_canvas(size);
        self.surface.resize(w, h)?;
        let mut buffer = self.surface.buffer_mut()?;
        buffer.copy_from_slice(&self.canvas);
        #[expect(clippy::cast_possible_truncation, reason = "1.0 to 5.0")]
        let mut painter = Painter {
            px: &mut buffer,
            w: size.0,
            h: size.1,
            fonts,
            scale: self.window.scale_factor() as f32,
        };
        self.button = None;
        if self.state == State::Live {
            if self.hint_until.is_some() {
                painter.hint(HINT);
            }
        } else {
            if self.seen {
                painter.fade();
            } else {
                painter.px.fill(PAGE);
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
            self.button = painter.panel(&panel, self.animated.then(|| self.started.elapsed()));
        }
        let pressed = match self.pressed {
            Pressed::Strip(button) => button,
            _ => None,
        };
        let time = self.animated.then(|| self.started.elapsed());
        self.strip = self
            .files
            .strip()
            .map_or_else(Drawn::default, |strip| painter.strip(&strip, pressed, time));
        if self.hovered {
            painter.drop_here(DROP_HINT);
        }
        self.window.pre_present_notify();
        buffer.present()
    }

    /// Brings the scaled picture up to date with the board's.
    fn update_canvas(&mut self, size: (usize, usize)) {
        let mut frame = self.link.frame();
        let place = Place::fit((frame.w, frame.h), size);
        if size != self.size || place != self.place {
            self.size = size;
            self.canvas.clear();
            self.canvas.resize(size.0 * size.1, INK);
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
    fn show_cursor(&self, event_loop: &ActiveEventLoop, cursor: &Cursor) {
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
        match source {
            Ok(source) if !empty => self
                .window
                .set_cursor(event_loop.create_custom_cursor(source)),
            _ => self.window.set_cursor(CursorIcon::Default),
        }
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
            Click::Button(i) => self.files.press(i),
        }
        self.strip_changed();
        true
    }

    fn click(&mut self, button: MouseButton, down: bool) {
        if self.click_strip(button, down) {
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
        self.window
            .set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
        self.hint_until = full.then(|| Instant::now() + HINT_TIME);
        self.wake = None;
        self.window.request_redraw();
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

/// The first window: the picture's shape, as large as it fits with some
/// desktop left around it, and never larger than the picture itself.
fn first_size((w, h): (u32, u32)) -> (u32, u32) {
    let (pw, ph) = PICTURE;
    let (w, h) = (w * 9 / 10, h * 17 / 20);
    if w >= pw && h >= ph {
        PICTURE
    } else if w * ph <= h * pw {
        (w, w * ph / pw)
    } else {
        (h * pw / ph, h)
    }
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
        assert_eq!(first_size((3840, 2160)), PICTURE);
        assert_eq!(first_size((1920, 1080)), (1632, 918));
        let (w, h) = first_size((1080, 1920));
        assert_eq!((w, h), (972, 546));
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
