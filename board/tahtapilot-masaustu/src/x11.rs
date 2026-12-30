//! The teacher's X11 desktop (Step 5.1: X11, Cinnamon/Muffin, EWMH, XTEST;
//! no `xdotool`, no `wmctrl`): windows through EWMH client messages, keys
//! through XTEST, the screen through `GetImage`. A window's title is read only
//! for the owner's dashboard (`ask`), never for a phone.

use std::collections::HashMap;

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::res::{ClientIdMask, ClientIdSpec, ConnectionExt as _};
use x11rb::protocol::screensaver::ConnectionExt as _;
use x11rb::protocol::xproto::{
    self, Atom, AtomEnum, BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ChangeWindowAttributesAux,
    ClientMessageEvent, ConnectionExt as _, EventMask, ImageFormat, ImageOrder, KEY_PRESS_EVENT,
    KEY_RELEASE_EVENT, KeyButMask, Keycode, MOTION_NOTIFY_EVENT, Setup, VisualClass, Window,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

use crate::capture::{Jpeg, Purpose, Scaler};
use crate::desk::{Client, Desk, Screen, WindowRole, pixel};
use crate::kind::strokes;
use crate::pairing_window::PairingWindow;
use crate::poster::Picture;

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_CLIENT_LIST_STACKING,
        _NET_CLOSE_WINDOW,
        _NET_WM_NAME,
        _NET_SHOWING_DESKTOP,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_STATE_SKIP_TASKBAR,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_NORMAL,
        _NET_WM_WINDOW_TYPE_DIALOG,
        WM_CHANGE_STATE,
    }
}

/// `_NET_WM_STATE` takes a hint away or adds it.
const STATE_REMOVE: u32 = 0;
const STATE_ADD: u32 = 1;
/// Requests from a pager (the user), per EWMH.
const SOURCE_PAGER: u32 = 2;
/// The screen is read in strips of this many rows, so a picture never holds
/// the whole screen in memory (1 MB a strip at 1920 px).
const STRIP_ROWS: u16 = 128;
/// ICCCM `IconicState`.
const ICONIC: u32 = 3;

/// The first mouse button; a finger on the board is one too (ADR 0008).
const LEFT: u8 = 1;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub struct X11 {
    conn: RustConnection,
    root: Window,
    atoms: Atoms,
    pairing: Option<PairingWindow>,
}

/// Whether the screen's pixels are the four bytes everything here reads and
/// writes: blue, green, red and one unused.
pub fn is_usual(setup: &Setup, screen: &xproto::Screen) -> bool {
    let depth = screen.root_depth;
    let mut visuals = screen
        .allowed_depths
        .iter()
        .filter(|d| d.depth == depth)
        .flat_map(|d| &d.visuals);
    let mut formats = setup.pixmap_formats.iter();
    matches!(depth, 24 | 32)
        && setup.image_byte_order == ImageOrder::LSB_FIRST
        && visuals.any(|v| {
            v.visual_id == screen.root_visual
                && v.class == VisualClass::TRUE_COLOR
                && v.red_mask == 0x00ff_0000
        })
        && formats.any(|f| f.depth == depth && f.bits_per_pixel == 32)
}

impl X11 {
    /// Connects to `$DISPLAY`.
    ///
    /// # Errors
    /// No X server, or it refused the connection.
    pub fn connect() -> Result<Self, String> {
        let (conn, screen) = x11rb::connect(None).map_err(err)?;
        let root = conn.setup().roots[screen].root;
        let atoms = Atoms::new(&conn).map_err(err)?.reply().map_err(err)?;
        Ok(Self {
            conn,
            root,
            atoms,
            pairing: None,
        })
    }

    /// The window the pairing pages go to (ADR 0052).
    #[must_use]
    pub fn with_pairing_window(mut self, window: PairingWindow) -> Self {
        self.pairing = Some(window);
        self
    }

    fn atoms_of(&self, window: Window, property: Atom) -> Vec<u32> {
        self.conn
            .get_property(false, window, property, AtomEnum::ANY, 0, 64)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| r.value32().map(Iterator::collect))
            .unwrap_or_default()
    }

    fn client(&self, id: Window) -> Client {
        let a = &self.atoms;
        let class = self
            .conn
            .get_property(false, id, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 64)
            .ok()
            .and_then(|c| c.reply().ok())
            .map_or_else(Vec::new, |r| r.value);
        let mut parts = class
            .split(|b| *b == 0)
            .map(|p| String::from_utf8_lossy(p).into_owned());
        let instance = parts.next().unwrap_or_default();
        let class = parts.next().unwrap_or_default();
        let types = self.atoms_of(id, a._NET_WM_WINDOW_TYPE);
        let state = self.atoms_of(id, a._NET_WM_STATE);
        let role = if state.contains(&a._NET_WM_STATE_SKIP_TASKBAR) {
            WindowRole::Hidden
        } else if types.is_empty() || types.contains(&a._NET_WM_WINDOW_TYPE_NORMAL) {
            WindowRole::Program
        } else if types.contains(&a._NET_WM_WINDOW_TYPE_DIALOG) {
            WindowRole::Dialog
        } else {
            WindowRole::Hidden
        };
        Client {
            id,
            instance,
            class,
            role,
            minimized: state.contains(&a._NET_WM_STATE_HIDDEN),
            fullscreen: state.contains(&a._NET_WM_STATE_FULLSCREEN),
            pid: self.atoms_of(id, a._NET_WM_PID).first().copied(),
            shows: None,
        }
    }

    /// What stands on its title bar.
    pub fn title(&self, id: Window) -> String {
        let read = |property: Atom| {
            let ask = self
                .conn
                .get_property(false, id, property, AtomEnum::ANY, 0, 256);
            let said = ask.ok().and_then(|c| c.reply().ok());
            said.map(|r| String::from_utf8_lossy(&r.value).into_owned())
                .filter(|t| !t.is_empty())
        };
        read(self.atoms._NET_WM_NAME)
            .or_else(|| read(AtomEnum::WM_NAME.into()))
            .unwrap_or_default()
    }

    /// The process whose window it is, as the X server knows it: a window may
    /// name another one, or the one of a container.
    pub fn process(&self, id: Window) -> Option<u32> {
        let ask = ClientIdSpec {
            client: id,
            mask: ClientIdMask::LOCAL_CLIENT_PID,
        };
        let said = self.conn.res_query_client_ids(&[ask]).ok()?.reply().ok()?;
        said.ids.iter().find_map(|i| i.value.first().copied())
    }

    /// Takes the window's program off the screen, also one that hangs.
    ///
    /// # Errors
    /// The X server went away.
    pub fn cut(&self, id: Window) -> Result<(), String> {
        self.conn.kill_client(id).map_err(err)?;
        self.settle()
    }

    /// For how many milliseconds nobody has touched the board.
    ///
    /// # Errors
    /// The X server does not count them.
    pub fn idle(&self) -> Result<u32, String> {
        let ask = self.conn.screensaver_query_info(self.root).map_err(err)?;
        Ok(ask.reply().map_err(err)?.ms_since_user_input)
    }

    /// Everything sent before has reached the X server.
    ///
    /// # Errors
    /// The X server went away.
    pub fn settle(&self) -> Result<(), String> {
        let ask = self.conn.get_input_focus().map_err(err)?;
        ask.reply().map(drop).map_err(err)
    }

    fn message(&self, window: Window, kind: Atom, data: [u32; 5]) -> Result<(), String> {
        let event = ClientMessageEvent::new(32, window, kind, data);
        self.conn
            .send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                event,
            )
            .map_err(err)?;
        self.conn.flush().map_err(err)
    }

    /// Every keysym reachable alone or with Shift: its keycode and whether
    /// Shift goes with it. Asked each time: the layout can change meanwhile.
    fn keyboard(&self) -> Result<HashMap<u32, (Keycode, bool)>, x11rb::errors::ReplyError> {
        let setup = self.conn.setup();
        let (min, max) = (setup.min_keycode, setup.max_keycode);
        let reply = self
            .conn
            .get_keyboard_mapping(min, max - min + 1)?
            .reply()?;
        let per = usize::from(reply.keysyms_per_keycode).max(1);
        let mut map = HashMap::new();
        for shift in [false, true] {
            for (syms, code) in reply.keysyms.chunks(per).zip(min..=max) {
                if let Some(sym) = syms.get(usize::from(shift)).filter(|s| **s != 0) {
                    map.entry(*sym).or_insert((code, shift));
                }
            }
        }
        Ok(map)
    }

    /// Calls `changed` whenever the active window, the client list or a
    /// client's state changes; returns when the X server goes away.
    ///
    /// # Errors
    /// The connection failed.
    pub fn watch(&self, changed: &dyn Fn()) -> Result<(), String> {
        let a = &self.atoms;
        let mask = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
        self.conn
            .change_window_attributes(self.root, &mask)
            .map_err(err)?;
        let follow = || {
            for id in self.atoms_of(self.root, a._NET_CLIENT_LIST) {
                let _ = self.conn.change_window_attributes(id, &mask);
            }
            let _ = self.conn.flush();
        };
        follow();
        loop {
            let event = self.conn.wait_for_event().map_err(err)?;
            if let Event::PropertyNotify(e) = event {
                if e.atom == a._NET_CLIENT_LIST {
                    follow();
                }
                // LibreOffice names the program only after its window shows.
                let told = [
                    a._NET_ACTIVE_WINDOW,
                    a._NET_CLIENT_LIST,
                    a._NET_CLIENT_LIST_STACKING,
                    a._NET_WM_STATE,
                    AtomEnum::WM_CLASS.into(),
                ];
                if told.contains(&e.atom) {
                    changed();
                }
            }
        }
    }
}

impl Screen for X11 {
    fn desk(&self) -> Result<Desk, String> {
        let a = &self.atoms;
        let ids = |list: Atom| -> Result<Vec<u32>, String> {
            let reply = self
                .conn
                .get_property(false, self.root, list, AtomEnum::WINDOW, 0, 1024)
                .map_err(err)?
                .reply()
                .map_err(err)?;
            Ok(reply.value32().map_or_else(Vec::new, Iterator::collect))
        };
        let active = self
            .atoms_of(self.root, a._NET_ACTIVE_WINDOW)
            .first()
            .copied()
            .filter(|id| *id != 0);
        Ok(Desk {
            clients: ids(a._NET_CLIENT_LIST)?
                .into_iter()
                .map(|id| self.client(id))
                .collect(),
            active,
            stack: ids(a._NET_CLIENT_LIST_STACKING)?,
        })
    }

    fn activate(&self, id: u32) -> Result<(), String> {
        self.message(
            id,
            self.atoms._NET_ACTIVE_WINDOW,
            [SOURCE_PAGER, 0, 0, 0, 0],
        )
    }

    fn minimize(&self, id: u32) -> Result<(), String> {
        self.message(id, self.atoms.WM_CHANGE_STATE, [ICONIC, 0, 0, 0, 0])
    }

    fn close(&self, id: u32) -> Result<(), String> {
        self.message(id, self.atoms._NET_CLOSE_WINDOW, [0, SOURCE_PAGER, 0, 0, 0])
    }

    fn show_desktop(&self) -> Result<(), String> {
        self.message(self.root, self.atoms._NET_SHOWING_DESKTOP, [1, 0, 0, 0, 0])
    }

    fn set_fullscreen(&self, id: u32, on: bool) -> Result<(), String> {
        let a = &self.atoms;
        let change = if on { STATE_ADD } else { STATE_REMOVE };
        self.message(
            id,
            a._NET_WM_STATE,
            [change, a._NET_WM_STATE_FULLSCREEN, 0, SOURCE_PAGER, 0],
        )
    }

    fn maximize(&self, id: u32) -> Result<(), String> {
        let a = &self.atoms;
        let (across, down) = (
            a._NET_WM_STATE_MAXIMIZED_HORZ,
            a._NET_WM_STATE_MAXIMIZED_VERT,
        );
        self.message(
            id,
            a._NET_WM_STATE,
            [STATE_ADD, across, down, SOURCE_PAGER, 0],
        )
    }

    fn show_pairing(&self, picture: Picture) -> Result<u64, String> {
        self.pairing
            .as_ref()
            .ok_or("no pairing window")?
            .show(picture)
    }

    fn raise_pairing(&self) {
        if let Some(window) = &self.pairing {
            window.raise();
        }
    }

    fn close_pairing(&self) {
        if let Some(window) = &self.pairing {
            window.close();
        }
    }

    fn keys(&self, keysyms: &[u32]) -> Result<(), String> {
        let codes = strokes(keysyms, &self.keyboard().map_err(err)?)?;
        let fake = |kind: u8, code: Keycode| {
            self.conn
                .xtest_fake_input(kind, code, 0, x11rb::NONE, 0, 0, 0)
                .map(drop)
                .map_err(err)
        };
        for code in &codes {
            fake(KEY_PRESS_EVENT, *code)?;
        }
        for code in codes.iter().rev() {
            fake(KEY_RELEASE_EVENT, *code)?;
        }
        // Every key has reached the server before we answer.
        self.settle()
    }

    fn tap(&self, x: u16, y: u16) -> Result<bool, String> {
        let roots = &self.conn.setup().roots;
        let screen = roots
            .iter()
            .find(|s| s.root == self.root)
            .ok_or("no_screen")?;
        let pointer = self
            .conn
            .query_pointer(self.root)
            .map_err(err)?
            .reply()
            .map_err(err)?;
        let pressed = KeyButMask::BUTTON1 | KeyButMask::BUTTON2 | KeyButMask::BUTTON3;
        // A click now would end the stroke or the drag of whoever is at the board.
        if u16::from(pointer.mask) & u16::from(pressed) != 0 {
            return Ok(false);
        }
        let (x, y) = (
            pixel(x, screen.width_in_pixels),
            pixel(y, screen.height_in_pixels),
        );
        let fake = |kind: u8, button: u8| {
            self.conn
                .xtest_fake_input(kind, button, 0, self.root, x, y, 0)
                .map_err(err)
        };
        // All three are on their way before the first answer is read.
        let sent = [
            fake(MOTION_NOTIFY_EVENT, 0)?,
            fake(BUTTON_PRESS_EVENT, LEFT)?,
            fake(BUTTON_RELEASE_EVENT, LEFT)?,
        ];
        for request in sent {
            request.check().map_err(err)?;
        }
        Ok(true)
    }

    fn capture(&self, purpose: Purpose) -> Result<Jpeg, String> {
        let setup = self.conn.setup();
        let screen = setup
            .roots
            .iter()
            .find(|s| s.root == self.root)
            .ok_or("capture_failed")?;
        let (width, height) = (screen.width_in_pixels, screen.height_in_pixels);
        if !is_usual(setup, screen) {
            return Err("unsupported_visual".into());
        }
        let mut picture = Scaler::new(width, height, purpose.max_width())?;
        let mut top = 0;
        while top < height {
            let rows = STRIP_ROWS.min(height - top);
            let y = i16::try_from(top).map_err(|_| "capture_failed")?;
            let strip = self
                .conn
                .get_image(ImageFormat::Z_PIXMAP, self.root, 0, y, width, rows, !0)
                .map_err(|_| "capture_failed")?
                .reply()
                .map_err(|_| "capture_failed")?;
            if strip.depth != screen.root_depth || strip.visual != screen.root_visual {
                return Err("unsupported_visual".into());
            }
            picture.push(&strip.data)?;
            top += rows;
        }
        Ok(picture.encode(purpose)?)
    }
}
