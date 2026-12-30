//! What the agent sees of the desktop and what it may do to it. The X11
//! side ([`crate::x11`]) fills these in; the state facts come from here,
//! so tests drive them without an X server.

use tp_protocol::v2::{Action, Focus, MAX_WINDOWS, ProgramKind, TAP_STEPS, Window, window_id};

use crate::capture::{Jpeg, Purpose};
use crate::kind::{self, Plan};
use crate::poster::Picture;

/// What a window is to the teacher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowRole {
    /// `_NET_WM_WINDOW_TYPE` is normal or unset.
    Program,
    /// `_NET_WM_WINDOW_TYPE_DIALOG`: a program's question.
    Dialog,
    /// Another type, or marked `_NET_WM_STATE_SKIP_TASKBAR`.
    Hidden,
}

/// One client window as X11 reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    pub id: u32,
    pub instance: String,
    pub class: String,
    pub role: WindowRole,
    pub minimized: bool,
    pub fullscreen: bool,
    /// `_NET_WM_PID`: matches the window to its MPRIS player.
    pub pid: Option<u32>,
    /// What the agent knows of an `ONLYOFFICE` window's file.
    pub shows: Option<ProgramKind>,
}

impl Client {
    #[must_use]
    pub fn kind(&self) -> ProgramKind {
        // Impress shows its slides in a window of their own, which names
        // only the suite (measured 2026-12-17).
        if self.fullscreen && self.class.eq_ignore_ascii_case("soffice") {
            return ProgramKind::Slides;
        }
        self.shows
            .unwrap_or_else(|| kind::of_class(&self.instance, &self.class))
    }

    #[must_use]
    pub fn is_onlyoffice(&self) -> bool {
        kind::is_onlyoffice(&self.instance) || kind::is_onlyoffice(&self.class)
    }

    /// How `action` is done in this window.
    #[must_use]
    pub fn plan(&self, action: Action) -> Option<Plan> {
        match (self.kind(), action) {
            (ProgramKind::Slides, Action::Fullscreen) => {
                Some(Plan::Keys(kind::slideshow(&self.instance, self.fullscreen)))
            }
            // The keypad's signs zoom here, and the window manager fills the
            // screen (measured with 10.0, 2026-12-30).
            (
                ProgramKind::Document | ProgramKind::Sheet,
                Action::ZoomIn | Action::ZoomOut | Action::Fullscreen,
            ) if self.is_onlyoffice() => kind::plan(ProgramKind::Other, action),
            // Gwenview (measured on a board, 2026-12-23) and Eye of GNOME.
            (ProgramKind::Image, Action::ZoomFit) if !kind::is_ristretto(&self.class) => {
                Some(Plan::Keys(vec![kind::sym::F]))
            }
            (ProgramKind::Image, Action::ZoomIn | Action::ZoomOut)
                if !kind::is_ristretto(&self.class) =>
            {
                kind::plan(ProgramKind::Other, action)
            }
            (kind, action) => kind::plan(kind, action),
        }
    }

    pub(crate) fn listed(&self) -> bool {
        self.role != WindowRole::Hidden
    }

    pub(crate) fn overlay(&self) -> bool {
        kind::is_overlay(&self.instance, &self.class)
    }
}

/// The desktop at one moment: clients in the order they opened, the active
/// one, and what lies over what.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Desk {
    pub clients: Vec<Client>,
    pub active: Option<u32>,
    /// Window ids from the bottom to the top of the screen.
    pub stack: Vec<u32>,
}

impl Desk {
    /// The windows of the state: listed clients only, newest last, at most
    /// [`MAX_WINDOWS`]. Never titles.
    #[must_use]
    pub fn windows(&self) -> Vec<Window> {
        let listed: Vec<&Client> = self.clients.iter().filter(|c| c.listed()).collect();
        let skip = listed.len().saturating_sub(MAX_WINDOWS);
        listed
            .into_iter()
            .skip(skip)
            .map(|c| Window {
                id: window_id(c.id),
                kind: c.kind(),
                app: kind::app_name(&c.class),
                minimized: c.minimized,
            })
            .collect()
    }

    /// The active window when it is a listed client.
    fn focused(&self) -> Option<&Client> {
        let id = self.active?;
        self.clients.iter().find(|c| c.id == id && c.listed())
    }

    /// The window the phone's keys go to: it shows the keys of the program
    /// behind Pardus Kalem, not those of the pen.
    #[must_use]
    pub fn focus(&self) -> Option<Focus> {
        self.target().map(|c| Focus {
            window: window_id(c.id),
            kind: c.kind(),
            fullscreen: c.fullscreen,
        })
    }

    /// The window a program action goes to: the active one, unless that is
    /// Pardus Kalem; then the uppermost visible window behind it, the one the
    /// class sees.
    #[must_use]
    pub fn target(&self) -> Option<&Client> {
        // No active window: the desktop is showing.
        let focused = self.focused()?;
        if !focused.overlay() {
            return Some(focused);
        }
        self.clients
            .iter()
            .filter(|c| c.listed() && !c.minimized && !c.overlay())
            .max_by_key(|c| self.stack.iter().position(|id| *id == c.id))
            .or(Some(focused))
    }

    /// The process of the media window a media action or fact is about:
    /// the target when it is one, else the newest visible media window.
    #[must_use]
    pub fn media_pid(&self) -> Option<u32> {
        let media = |c: &&Client| c.listed() && c.kind() == ProgramKind::Media;
        self.target()
            .filter(media)
            .or_else(|| self.clients.iter().rev().find(|c| media(c) && !c.minimized))
            .and_then(|c| c.pid)
    }

    /// A listed client by id: the phone may only touch these.
    #[must_use]
    pub fn listed(&self, id: u32) -> Option<&Client> {
        self.clients.iter().find(|c| c.id == id && c.listed())
    }

    #[must_use]
    pub fn has_kind(&self, kind: ProgramKind) -> bool {
        self.clients.iter().any(|c| c.listed() && c.kind() == kind)
    }
}

/// The middle of step `step` of [`TAP_STEPS`] on a side of `length` pixels.
#[must_use]
pub fn pixel(step: u16, length: u16) -> i16 {
    let steps = u32::from(TAP_STEPS);
    let at = (2 * u32::from(step.min(TAP_STEPS - 1)) + 1) * u32::from(length) / (2 * steps);
    i16::try_from(at).unwrap_or(i16::MAX)
}

/// The desktop's controls. Every call blocks (X11 round trips), so the
/// agent runs them off the async runtime.
pub trait Screen: Send + Sync + 'static {
    /// # Errors
    /// The X server failed or went away.
    fn desk(&self) -> Result<Desk, String>;
    /// # Errors
    /// As [`Screen::desk`].
    fn activate(&self, id: u32) -> Result<(), String>;
    /// # Errors
    /// As [`Screen::desk`].
    fn minimize(&self, id: u32) -> Result<(), String>;
    /// # Errors
    /// As [`Screen::desk`].
    fn close(&self, id: u32) -> Result<(), String>;
    /// # Errors
    /// As [`Screen::desk`].
    fn show_desktop(&self) -> Result<(), String>;
    /// # Errors
    /// As [`Screen::desk`].
    fn set_fullscreen(&self, id: u32, on: bool) -> Result<(), String>;
    /// Lets the window fill the screen beside the panel.
    ///
    /// # Errors
    /// As [`Screen::desk`].
    fn maximize(&self, id: u32) -> Result<(), String>;
    /// Presses the keysyms in order and releases them in reverse (XTEST).
    ///
    /// # Errors
    /// A keysym with no key on this keyboard, or the X server failed.
    fn keys(&self, keysyms: &[u32]) -> Result<(), String>;
    /// Clicks once at a place on the screen, in steps of
    /// [`TAP_STEPS`] (XTEST). `false`: somebody is touching
    /// the board right now, so nothing was done.
    ///
    /// # Errors
    /// As [`Screen::desk`].
    fn tap(&self, x: u16, y: u16) -> Result<bool, String>;
    /// Opens the pairing window on `picture`, or changes its page, and brings
    /// it to the front (ADR 0052).
    ///
    /// # Errors
    /// It could not be drawn.
    fn show_pairing(&self, picture: Picture) -> Result<u64, String>;
    /// Brings the pairing window to the front, if it is up.
    fn raise_pairing(&self);
    /// Takes the pairing window away, if it is up.
    fn close_pairing(&self);
    /// The whole screen as a JPEG for `purpose`.
    ///
    /// # Errors
    /// A short error code (`capture_failed`, `unsupported_visual`).
    fn capture(&self, purpose: Purpose) -> Result<Jpeg, String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client(id: u32, class: &str, listed: bool) -> Client {
        Client {
            id,
            instance: class.to_lowercase(),
            class: class.into(),
            role: if listed {
                WindowRole::Program
            } else {
                WindowRole::Hidden
            },
            minimized: false,
            fullscreen: false,
            pid: None,
            shows: None,
        }
    }

    #[test]
    fn only_listed_windows_reach_the_state() {
        let mut desk = Desk {
            clients: vec![
                client(1, "Nemo-desktop", false),
                client(2, "Evince", true),
                client(3, "Google-chrome", true),
            ],
            active: Some(1),
            ..Desk::default()
        };
        let windows = desk.windows();
        assert_eq!(windows.len(), 2);
        assert_eq!(windows[0].id, "2");
        assert_eq!(windows[0].kind, ProgramKind::Pdf);
        assert_eq!(desk.focus(), None, "the desktop is not a window");
        desk.active = Some(3);
        assert_eq!(desk.focus().unwrap().kind, ProgramKind::Browser);
        assert!(desk.listed(1).is_none());
        assert!(desk.has_kind(ProgramKind::Pdf));
    }

    #[test]
    fn a_slideshow_starts_and_ends_in_both_programs() {
        use crate::kind::sym::{CONTROL, ESCAPE, F5};
        let keys = |c: &Client| c.plan(Action::Fullscreen).unwrap();
        let mut office = client(1, "DesktopEditors", true);
        assert_eq!(keys(&office), Plan::Keys(vec![CONTROL, F5]));
        office.fullscreen = true;
        assert_eq!(keys(&office), Plan::Keys(vec![ESCAPE]));
        let impress = client(2, "libreoffice-impress", true);
        assert_eq!(keys(&impress), Plan::Keys(vec![F5]));
        let mut show = client(3, "Soffice", true);
        assert_eq!(show.kind(), ProgramKind::Other, "a window still starting");
        show.fullscreen = true;
        assert_eq!(show.kind(), ProgramKind::Slides);
        assert_eq!(keys(&show), Plan::Keys(vec![ESCAPE]));
    }

    #[test]
    fn every_picture_viewer_has_its_zoom_keys() {
        use crate::kind::sym::{CONTROL, EQUAL, F, KP_ADD, PLUS};
        let fit = |class| client(1, class, true).plan(Action::ZoomFit);
        assert_eq!(fit("Ristretto"), Some(Plan::Keys(vec![CONTROL, EQUAL])));
        let larger = |class| client(1, class, true).plan(Action::ZoomIn);
        assert_eq!(larger("Ristretto"), Some(Plan::Keys(vec![CONTROL, PLUS])));
        for class in ["eog", "gwenview"] {
            assert_eq!(fit(class), Some(Plan::Keys(vec![F])));
            assert_eq!(larger(class), Some(Plan::Keys(vec![CONTROL, KP_ADD])));
        }
    }

    #[test]
    fn an_unknown_program_in_front_is_the_one_acted_on() {
        let desk = Desk {
            clients: vec![
                client(1, "DesktopEditors", true),
                client(2, "gnome-calculator", true),
            ],
            active: Some(2),
            ..Desk::default()
        };
        assert_eq!(desk.target().unwrap().id, 2);
    }

    #[test]
    fn actions_pass_an_overlay_to_the_program_behind() {
        let mut desk = Desk {
            clients: vec![
                client(1, "Evince", true),
                client(2, "Google-chrome", true),
                client(3, "Pardus Kalem", true),
            ],
            active: Some(3),
            stack: vec![2, 1, 3],
        };
        assert_eq!(
            desk.target().unwrap().id,
            1,
            "the program the class sees, not the one opened last"
        );
        assert_eq!(
            desk.focus().unwrap().kind,
            ProgramKind::Pdf,
            "the phone shows its keys"
        );
        desk.stack = vec![1, 2, 3];
        assert_eq!(desk.target().unwrap().id, 2);
        desk.clients[1].minimized = true;
        assert_eq!(desk.target().unwrap().id, 1);
        desk.active = Some(1);
        assert_eq!(desk.target().unwrap().id, 1);
        desk.clients.clear();
        desk.clients.push(client(4, "gnome-calculator", true));
        desk.clients.push(client(3, "Pardus Kalem", true));
        desk.active = Some(3);
        desk.clients.insert(0, client(5, "Evince", true));
        desk.stack = vec![5, 4, 3];
        assert_eq!(
            desk.target().unwrap().id,
            4,
            "an unknown program over a known one"
        );
        desk.clients.remove(0);
        desk.clients.remove(0);
        desk.active = Some(3);
        assert_eq!(
            desk.target().unwrap().id,
            3,
            "nothing else: the overlay itself"
        );
        desk.active = None;
        assert_eq!(desk.target(), None, "the desktop is showing");
    }

    #[test]
    fn a_step_is_a_pixel_inside_the_screen() {
        assert_eq!((pixel(0, 3840), pixel(9999, 3840)), (0, 3839));
        assert_eq!((pixel(5000, 1920), pixel(5000, 1080)), (960, 540));
        // On a small screen as well, and for a step that should not come.
        assert_eq!((pixel(9999, 768), pixel(u16::MAX, 768)), (767, 767));
    }

    #[test]
    fn at_most_thirty_newest_windows() {
        let desk = Desk {
            clients: (1..=40).map(|i| client(i, "Evince", true)).collect(),
            ..Desk::default()
        };
        let windows = desk.windows();
        assert_eq!(windows.len(), MAX_WINDOWS);
        assert_eq!(windows[0].id, window_id(11));
    }
}
