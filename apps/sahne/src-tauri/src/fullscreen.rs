// Tells the handle window when another application covers the whole screen,
// so the handle can step aside (ADR 0016). Read-only X11 queries; no input,
// no window changes. Without X11 (or on any error) the handle simply stays.

/// Emitted to the "handle" window with `true`/`false` whenever the answer changes.
#[cfg(unix)]
pub const EVT_FULLSCREEN: &str = "tp://fullscreen";
/// The handle asks for the current answer once it is listening.
#[cfg(unix)]
pub const EVT_FULLSCREEN_REQUEST: &str = "tp://fullscreen-request";

/// What the watcher learned about the active window.
#[cfg(any(unix, test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveWindow {
    pub own: bool,
    pub desktop_or_dock: bool,
    pub fullscreen_state: bool,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// `None` means "keep the previous answer" (our own window took focus).
#[cfg(any(unix, test))]
pub fn covers_screen(active: Option<ActiveWindow>, screen_w: u32, screen_h: u32) -> Option<bool> {
    let Some(w) = active else { return Some(false) };
    if w.own {
        return None;
    }
    if w.desktop_or_dock {
        return Some(false);
    }
    if w.fullscreen_state {
        return Some(true);
    }
    Some(w.x <= 0 && w.y <= 0 && w.x + w.width.cast_signed() >= screen_w.cast_signed() && w.y + w.height.cast_signed() >= screen_h.cast_signed())
}

#[cfg(unix)]
pub fn start(app: &tauri::AppHandle) {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use tauri::{Emitter, Listener};

    let current = Arc::new(AtomicBool::new(false));
    let asked = Arc::clone(&current);
    let reply = app.clone();
    app.listen_any(EVT_FULLSCREEN_REQUEST, move |_| {
        let _ = reply.emit_to("handle", EVT_FULLSCREEN, asked.load(Ordering::Relaxed));
    });

    let app = app.clone();
    std::thread::spawn(move || {
        let Ok(mut probe) = x11::Probe::connect() else {
            eprintln!("fullscreen watch: no X11 display, handle stays visible");
            return;
        };
        loop {
            std::thread::sleep(std::time::Duration::from_millis(700));
            let Ok((active, w, h)) = probe.active() else {
                // The X server went away (session ending). Try once to reconnect later.
                std::thread::sleep(std::time::Duration::from_secs(5));
                match x11::Probe::connect() {
                    Ok(p) => probe = p,
                    Err(_) => return,
                }
                continue;
            };
            if let Some(full) = covers_screen(active, w, h) {
                if current.swap(full, Ordering::Relaxed) != full {
                    let _ = app.emit_to("handle", EVT_FULLSCREEN, full);
                }
            }
        }
    });
}

#[cfg(not(unix))]
pub fn start(_app: &tauri::AppHandle) {}

#[cfg(unix)]
mod x11 {
    use super::ActiveWindow;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt, Window};
    use x11rb::rust_connection::RustConnection;

    pub struct Probe {
        conn: RustConnection,
        root: Window,
        active: Atom,
        state: Atom,
        fullscreen: Atom,
        kind: Atom,
        desktop: Atom,
        dock: Atom,
        pid: Atom,
        own_pid: u32,
    }

    type Fail = Box<dyn std::error::Error>;

    impl Probe {
        pub fn connect() -> Result<Self, Fail> {
            let (conn, screen) = x11rb::connect(None)?;
            let root = conn.setup().roots[screen].root;
            let atom = |name: &str| -> Result<Atom, Fail> { Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom) };
            Ok(Self {
                root,
                active: atom("_NET_ACTIVE_WINDOW")?,
                state: atom("_NET_WM_STATE")?,
                fullscreen: atom("_NET_WM_STATE_FULLSCREEN")?,
                kind: atom("_NET_WM_WINDOW_TYPE")?,
                desktop: atom("_NET_WM_WINDOW_TYPE_DESKTOP")?,
                dock: atom("_NET_WM_WINDOW_TYPE_DOCK")?,
                pid: atom("_NET_WM_PID")?,
                own_pid: std::process::id(),
                conn,
            })
        }

        fn atoms(&self, window: Window, property: Atom, kind: AtomEnum) -> Result<Vec<u32>, Fail> {
            let reply = self.conn.get_property(false, window, property, kind, 0, 64)?.reply()?;
            Ok(reply.value32().map(|v| v.collect()).unwrap_or_default())
        }

        /// The active window and the root size.
        pub fn active(&mut self) -> Result<(Option<ActiveWindow>, u32, u32), Fail> {
            let root_geo = self.conn.get_geometry(self.root)?.reply()?;
            let (sw, sh) = (u32::from(root_geo.width), u32::from(root_geo.height));
            let id = self.atoms(self.root, self.active, AtomEnum::WINDOW)?.first().copied().unwrap_or(0);
            if id == 0 || id == self.root {
                return Ok((None, sw, sh));
            }
            // A window can close between the two requests; treat that as "no fullscreen".
            let Ok(geo) = self.conn.get_geometry(id)?.reply() else { return Ok((None, sw, sh)) };
            let Ok(pos) = self.conn.translate_coordinates(id, self.root, 0, 0)?.reply() else { return Ok((None, sw, sh)) };
            let pid = self.atoms(id, self.pid, AtomEnum::CARDINAL).unwrap_or_default();
            let types = self.atoms(id, self.kind, AtomEnum::ATOM).unwrap_or_default();
            let states = self.atoms(id, self.state, AtomEnum::ATOM).unwrap_or_default();
            Ok((
                Some(ActiveWindow {
                    own: pid.first() == Some(&self.own_pid),
                    desktop_or_dock: types.iter().any(|t| *t == self.desktop || *t == self.dock),
                    fullscreen_state: states.contains(&self.fullscreen),
                    x: i32::from(pos.dst_x),
                    y: i32::from(pos.dst_y),
                    width: u32::from(geo.width),
                    height: u32::from(geo.height),
                }),
                sw,
                sh,
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win() -> ActiveWindow {
        ActiveWindow { own: false, desktop_or_dock: false, fullscreen_state: false, x: 0, y: 0, width: 1920, height: 1080 }
    }

    #[test]
    fn no_active_window_is_not_fullscreen() {
        assert_eq!(covers_screen(None, 1920, 1080), Some(false));
    }

    #[test]
    fn fullscreen_state_hides_the_handle() {
        assert_eq!(covers_screen(Some(ActiveWindow { width: 800, height: 600, fullscreen_state: true, ..win() }), 1920, 1080), Some(true));
    }

    #[test]
    fn window_covering_the_screen_counts_as_fullscreen() {
        assert_eq!(covers_screen(Some(win()), 1920, 1080), Some(true));
    }

    #[test]
    fn maximized_window_above_the_panel_is_not_fullscreen() {
        assert_eq!(covers_screen(Some(ActiveWindow { height: 1040, ..win() }), 1920, 1080), Some(false));
    }

    #[test]
    fn desktop_and_dock_never_hide_the_handle() {
        assert_eq!(covers_screen(Some(ActiveWindow { desktop_or_dock: true, fullscreen_state: true, ..win() }), 1920, 1080), Some(false));
    }

    #[test]
    fn our_own_windows_keep_the_previous_answer() {
        assert_eq!(covers_screen(Some(ActiveWindow { own: true, ..win() }), 1920, 1080), None);
    }
}
