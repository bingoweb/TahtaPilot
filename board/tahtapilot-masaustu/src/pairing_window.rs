//! The pairing window (ADR 0052). `TahtaPilot` draws it itself, so it looks and
//! behaves the same whatever image viewer the board has, always shows the
//! current page, comes to the front and goes with the pairing. It runs on its
//! own thread and X connection; the X server paints it from a pixmap, so a
//! window that was covered needs no redraw.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::time::Duration;

use tokio::sync::mpsc;
use x11rb::connection::{Connection, RequestConnection as _};
use x11rb::properties::{WmSizeHints, WmSizeHintsSpecification};
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ClientMessageEvent, ConnectionExt as _, CreateGCAux,
    CreateWindowAux, EventMask, ImageFormat, ImageOrder, PropMode, VisualClass, Window,
    WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::bus::BusEvent;
use crate::poster::{Picture, Rect};

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        UTF8_STRING,
        WM_PROTOCOLS,
        WM_DELETE_WINDOW,
        _NET_ACTIVE_WINDOW,
        _NET_WM_NAME,
        _NET_WM_STATE,
        _NET_WM_STATE_ABOVE,
        _NET_WM_STATE_SKIP_TASKBAR,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_NORMAL,
    }
}

const TITLE: &str = "TahtaPilot: Telefonla bağlan";
/// About the height of a Cinnamon title bar, in pixels.
const TITLE_BAR: i32 = 30;
/// A zoom of one, in thousandths.
const ONE: usize = 1000;
/// Events are looked for this often while the window is up.
const LOOK: Duration = Duration::from_millis(40);
/// The thread has this long to draw.
const DRAW: Duration = Duration::from_secs(10);

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

enum Command {
    Show(Picture, SyncSender<Result<u64, String>>),
    Raise,
    Close,
}

/// The handle to the window's thread.
pub struct PairingWindow(Sender<Command>);

impl PairingWindow {
    /// Taps and closing by the teacher arrive on `events`.
    pub fn start(events: mpsc::Sender<BusEvent>) -> Self {
        let (commands, inbox) = channel();
        std::thread::spawn(move || run(&inbox, &events));
        Self(commands)
    }

    /// Opens the window or changes its page; returns once it is drawn, with
    /// the number of this drawing: what the teacher does to it carries it.
    ///
    /// # Errors
    /// No X server, a screen it cannot draw on, or a refused request.
    pub fn show(&self, picture: Picture) -> Result<u64, String> {
        let (done, drawn) = sync_channel(1);
        self.0
            .send(Command::Show(picture, done))
            .map_err(|_| "window thread gone")?;
        drawn.recv_timeout(DRAW).map_err(err)?
    }

    pub fn raise(&self) {
        let _ = self.0.send(Command::Raise);
    }

    pub fn close(&self) {
        let _ = self.0.send(Command::Close);
    }
}

fn run(commands: &Receiver<Command>, events: &mpsc::Sender<BusEvent>) {
    let mut open: Option<Open> = None;
    let mut drawing = 0;
    loop {
        let command = if open.is_some() {
            commands.recv_timeout(LOOK)
        } else {
            commands.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match command {
            Ok(Command::Show(picture, done)) => {
                // What was done to the page before belongs to it.
                taps(&mut open, drawing, events);
                let result = match &mut open {
                    Some(window) => window.draw(&picture).and_then(|()| window.raise()),
                    None => Open::new(&picture).map(|window| open = Some(window)),
                };
                if result.is_err() {
                    open = None;
                }
                drawing += 1;
                let _ = done.send(result.map(|()| drawing));
            }
            Ok(Command::Raise) => {
                if let Some(Err(e)) = open.as_ref().map(Open::raise) {
                    tracing::warn!(err = e, "pairing window not raised");
                }
            }
            // Dropping the connection destroys the window and its pixmap.
            Ok(Command::Close) => open = None,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        taps(&mut open, drawing, events);
    }
}

/// Passes on what the teacher did to the window.
fn taps(open: &mut Option<Open>, drawing: u64, events: &mpsc::Sender<BusEvent>) {
    let Some(window) = open else { return };
    let tap = window.tap().unwrap_or_else(|e| {
        tracing::warn!(err = e, "pairing window lost");
        Some(Tap::Close)
    });
    match tap {
        Some(Tap::Close) => {
            *open = None;
            let _ = events.try_send(BusEvent::WindowClosed(drawing));
        }
        Some(Tap::Reject) => {
            let _ = events.try_send(BusEvent::WindowReject(drawing));
        }
        None => {}
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Tap {
    Close,
    Reject,
}

struct Open {
    conn: RustConnection,
    root: Window,
    window: Window,
    pixmap: u32,
    gc: u32,
    depth: u8,
    atoms: Atoms,
    /// Screen pixels per picture pixel, in thousandths.
    zoom: usize,
    reject: Option<Rect>,
}

impl Open {
    fn new(picture: &Picture) -> Result<Self, String> {
        let (conn, screen) = x11rb::connect(None).map_err(err)?;
        let screen = conn.setup().roots[screen].clone();
        let depth = screen.root_depth;
        let true_color = screen.allowed_depths.iter().any(|d| {
            d.depth == depth
                && d.visuals.iter().any(|v| {
                    v.visual_id == screen.root_visual
                        && v.class == VisualClass::TRUE_COLOR
                        && v.red_mask == 0x00ff_0000
                })
        });
        let packed = conn
            .setup()
            .pixmap_formats
            .iter()
            .any(|f| f.depth == depth && f.bits_per_pixel == 32);
        let lsb = conn.setup().image_byte_order == ImageOrder::LSB_FIRST;
        if !matches!(depth, 24 | 32) || !true_color || !packed || !lsb {
            return Err("unsupported_visual".into());
        }
        let atoms = Atoms::new(&conn).map_err(err)?.reply().map_err(err)?;
        let (screen_w, screen_h) = (screen.width_in_pixels, screen.height_in_pixels);
        let zoom = zoom(picture.width, picture.height, screen_w, screen_h);
        let (width, height) = size(picture.width, picture.height, zoom)?;
        let x = i16::try_from((i32::from(screen_w) - i32::from(width)) / 2).map_err(err)?;
        // Room for the title bar above the window and the panel below the screen.
        let y = (i32::from(screen_h) - i32::from(height)) / 2 - TITLE_BAR;
        let y = i16::try_from(y.max(0)).map_err(err)?;

        let window = conn.generate_id().map_err(err)?;
        let gc = conn.generate_id().map_err(err)?;
        let aux = CreateWindowAux::new()
            .background_pixel(screen.white_pixel)
            .event_mask(
                EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::STRUCTURE_NOTIFY,
            );
        conn.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            screen.root,
            x,
            y,
            width,
            height,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &aux,
        )
        .map_err(err)?
        .check()
        .map_err(err)?;
        conn.create_gc(gc, window, &CreateGCAux::new())
            .map_err(err)?;

        describe(&conn, window, atoms, (x, y), (width, height))?;

        let pixmap = conn.generate_id().map_err(err)?;
        let mut open = Self {
            conn,
            root: screen.root,
            window,
            pixmap,
            gc,
            depth,
            atoms,
            zoom,
            reject: None,
        };
        open.put(picture, pixmap)?;
        open.background(pixmap)?;
        open.reject = picture.reject;
        open.conn
            .map_window(window)
            .map_err(err)?
            .check()
            .map_err(err)?;
        open.raise()?;
        Ok(open)
    }

    /// Changes the page of an open window.
    fn draw(&mut self, picture: &Picture) -> Result<(), String> {
        let pixmap = self.conn.generate_id().map_err(err)?;
        self.put(picture, pixmap)?;
        self.background(pixmap)?;
        self.conn.free_pixmap(self.pixmap).map_err(err)?;
        self.pixmap = pixmap;
        self.reject = picture.reject;
        self.conn.flush().map_err(err)
    }

    /// Draws `picture`, scaled, into a new pixmap `pixmap`.
    fn put(&self, picture: &Picture, pixmap: u32) -> Result<(), String> {
        let (width, height) = size(picture.width, picture.height, self.zoom)?;
        self.conn
            .create_pixmap(self.depth, pixmap, self.window, width, height)
            .map_err(err)?
            .check()
            .map_err(err)?;
        let pixels = bgrx(picture, self.zoom, usize::from(width), usize::from(height));
        let row = usize::from(width) * 4;
        // A request holds only so much.
        let rows = (self.conn.maximum_request_bytes().saturating_sub(64) / row).clamp(1, 128);
        let mut top: usize = 0;
        for strip in pixels.chunks(row * rows) {
            let lines = u16::try_from(strip.len() / row).map_err(err)?;
            self.conn
                .put_image(
                    ImageFormat::Z_PIXMAP,
                    pixmap,
                    self.gc,
                    width,
                    lines,
                    0,
                    i16::try_from(top).map_err(err)?,
                    0,
                    self.depth,
                    strip,
                )
                .map_err(err)?
                .check()
                .map_err(err)?;
            top += usize::from(lines);
        }
        Ok(())
    }

    fn background(&self, pixmap: u32) -> Result<(), String> {
        let aux = ChangeWindowAttributesAux::new().background_pixmap(pixmap);
        self.conn
            .change_window_attributes(self.window, &aux)
            .map_err(err)?;
        self.conn
            .clear_area(false, self.window, 0, 0, 0, 0)
            .map(drop)
            .map_err(err)
    }

    /// Asks the window manager to bring the window to the front, as a pager
    /// does, and waits until the server has all of it.
    fn raise(&self) -> Result<(), String> {
        let event = ClientMessageEvent::new(
            32,
            self.window,
            self.atoms._NET_ACTIVE_WINDOW,
            [2, 0, 0, 0, 0],
        );
        self.conn
            .send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                event,
            )
            .map_err(err)?;
        self.conn.sync().map_err(err)
    }

    /// What the teacher did since the last look.
    fn tap(&self) -> Result<Option<Tap>, String> {
        while let Some(event) = self.conn.poll_for_event().map_err(err)? {
            match event {
                Event::ClientMessage(e) if e.data.as_data32()[0] == self.atoms.WM_DELETE_WINDOW => {
                    return Ok(Some(Tap::Close));
                }
                Event::DestroyNotify(e) if e.window == self.window => return Ok(Some(Tap::Close)),
                Event::ButtonRelease(e) if e.detail == 1 => {
                    let (x, y) = (
                        from_screen(e.event_x, self.zoom),
                        from_screen(e.event_y, self.zoom),
                    );
                    if let (Some(x), Some(y), Some(reject)) = (x, y, self.reject)
                        && reject.holds(x, y)
                    {
                        return Ok(Some(Tap::Reject));
                    }
                }
                Event::Error(e) => tracing::warn!(err = ?e, "pairing window request refused"),
                _ => {}
            }
        }
        Ok(None)
    }
}

/// Tells the window manager what the window is: fixed size, centred, above
/// the lesson's windows and not one of the windows the phone lists.
fn describe(
    conn: &RustConnection,
    window: Window,
    atoms: Atoms,
    (x, y): (i16, i16),
    (width, height): (u16, u16),
) -> Result<(), String> {
    let text = |property: u32, kind: u32, value: &[u8]| {
        conn.change_property8(PropMode::REPLACE, window, property, kind, value)
            .map(drop)
            .map_err(err)
    };
    text(
        AtomEnum::WM_NAME.into(),
        AtomEnum::STRING.into(),
        b"TahtaPilot",
    )?;
    text(atoms._NET_WM_NAME, atoms.UTF8_STRING, TITLE.as_bytes())?;
    text(
        AtomEnum::WM_CLASS.into(),
        AtomEnum::STRING.into(),
        b"tahtapilot\0TahtaPilot\0",
    )?;
    let list = |property: u32, values: &[u32]| {
        conn.change_property32(PropMode::REPLACE, window, property, AtomEnum::ATOM, values)
            .map(drop)
            .map_err(err)
    };
    list(atoms.WM_PROTOCOLS, &[atoms.WM_DELETE_WINDOW])?;
    list(
        atoms._NET_WM_WINDOW_TYPE,
        &[atoms._NET_WM_WINDOW_TYPE_NORMAL],
    )?;
    list(
        atoms._NET_WM_STATE,
        &[atoms._NET_WM_STATE_ABOVE, atoms._NET_WM_STATE_SKIP_TASKBAR],
    )?;
    let fixed = Some((i32::from(width), i32::from(height)));
    WmSizeHints {
        position: Some((
            WmSizeHintsSpecification::UserSpecified,
            i32::from(x),
            i32::from(y),
        )),
        min_size: fixed,
        max_size: fixed,
        ..WmSizeHints::new()
    }
    .set_normal_hints(conn, window)
    .map(drop)
    .map_err(err)
}

/// Screen pixels per picture pixel, in thousandths: double on a 4K board, as it is on a full
/// HD one, smaller where it would not fit with the window's frame and the
/// panel.
fn zoom(width: usize, height: usize, screen_w: u16, screen_h: u16) -> usize {
    let fit = (usize::from(screen_w) * 920 / width).min(usize::from(screen_h) * 860 / height);
    if fit >= 2 * ONE {
        2 * ONE
    } else {
        fit.min(ONE)
    }
}

fn size(width: usize, height: usize, zoom: usize) -> Result<(u16, u16), String> {
    let side = |n: usize| {
        u16::try_from(n * zoom / ONE)
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| "no room for the pairing window".to_string())
    };
    Ok((side(width)?, side(height)?))
}

/// A window coordinate back on the picture.
fn from_screen(at: i16, zoom: usize) -> Option<usize> {
    usize::try_from(at).ok().map(|at| at * ONE / zoom)
}

/// The picture at `zoom` as the server's little-endian BGRX rows: each screen
/// pixel is the average of the picture pixels it covers.
fn bgrx(picture: &Picture, zoom: usize, width: usize, height: usize) -> Vec<u8> {
    let span = |at: usize, limit: usize| {
        let from = (at * ONE / zoom).min(limit - 1);
        let to = ((at + 1) * ONE).div_ceil(zoom).clamp(from + 1, limit);
        from..to
    };
    let columns: Vec<_> = (0..width).map(|x| span(x, picture.width)).collect();
    let mut out = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        let rows = span(y, picture.height);
        for xs in &columns {
            let mut sum = [0u32; 3];
            let mut n = 0;
            for sy in rows.clone() {
                let start = (sy * picture.width + xs.start) * 3;
                for p in picture.rgb[start..start + xs.len() * 3].as_chunks::<3>().0 {
                    sum[0] += u32::from(p[0]);
                    sum[1] += u32::from(p[1]);
                    sum[2] += u32::from(p[2]);
                    n += 1;
                }
            }
            let [r, g, b] = sum.map(|s| u8::try_from(s / n).unwrap_or(u8::MAX));
            out.extend_from_slice(&[b, g, r, 0]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::poster::Page;

    #[test]
    fn the_window_fits_the_board() {
        assert_eq!(zoom(1600, 900, 1920, 1080), ONE);
        assert_eq!(zoom(1600, 900, 3840, 2160), 2 * ONE);
        let small = zoom(1600, 900, 1366, 768);
        assert!(small < ONE);
        let (w, h) = size(1600, 900, small).unwrap();
        assert!(w < 1366 && h < 768 * 9 / 10);
    }

    fn two_by_one() -> Picture {
        Picture {
            page: Page::Qr,
            rgb: vec![10, 20, 30, 50, 60, 70],
            width: 2,
            height: 1,
            reject: None,
        }
    }

    #[test]
    fn pixels_double_or_average() {
        let doubled = bgrx(&two_by_one(), 2 * ONE, 4, 2);
        let row = [30, 20, 10, 0, 30, 20, 10, 0, 70, 60, 50, 0, 70, 60, 50, 0];
        assert_eq!(doubled, [row, row].concat());
        assert_eq!(
            bgrx(&two_by_one(), ONE, 2, 1),
            [30, 20, 10, 0, 70, 60, 50, 0]
        );
        assert_eq!(bgrx(&two_by_one(), ONE / 2, 1, 1), [50, 40, 30, 0]);
    }

    #[test]
    fn a_tap_lands_back_on_the_picture() {
        assert_eq!(from_screen(1700, 2 * ONE), Some(850));
        assert_eq!(from_screen(-1, ONE), None);
    }
}
