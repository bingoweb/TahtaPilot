//! Where the dashboard, the toolbar and the board's picture go in the
//! window, and the toolbar over the picture.

use crate::{
    paint::{Kind, Painter, u},
    rfb::Rect,
};

/// The dashboard's list of pages, which stays beside the picture; the same
/// number is in `ui/src/app.css`.
pub const PAGES: f32 = 92.0;

/// Where everything goes in the window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Layout {
    pub size: (usize, usize),
    /// The dashboard's part.
    pub pages: Rect,
    pub bar: Rect,
    pub picture: Rect,
}

impl Layout {
    /// `pages`: there is a dashboard beside the picture. `full`: there is
    /// nothing but the picture.
    pub fn new((w, h): (usize, usize), scale: f32, pages: bool, full: bool) -> Self {
        let x = if pages && !full {
            u(PAGES * scale).min(w)
        } else {
            0
        };
        let bar = if full {
            0
        } else {
            u(Painter::TOOLBAR * scale).min(h)
        };
        let part = |x, y, w, h| Rect { x, y, w, h };
        Self {
            size: (w, h),
            pages: part(0, 0, x, h),
            bar: part(x, 0, w - x, bar),
            picture: part(x, bar, w - x, h - bar),
        }
    }
}

/// What a click on the toolbar does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    FullScreen,
    /// Turns the board's sound on or off.
    Sound,
    /// Between the smooth and the sharp picture.
    Video,
    /// Starts or ends the recording.
    Record,
    /// What the system's frame did: the page beside the picture is too narrow for these keys.
    Small,
    Large,
    Close,
}

/// Whose the end of a click was.
#[derive(Debug, PartialEq, Eq)]
pub enum Release {
    /// No press began here.
    Passed,
    /// It slid off what it began on.
    Nothing,
    Do(Do),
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

#[derive(Default)]
pub struct Bar {
    pub sound: bool,
    /// The smooth picture.
    pub video: bool,
    pub recording: Recording,
    /// Has to be drawn again.
    pub dirty: bool,
    drawn: Vec<(Rect, Do)>,
    over: Option<Do>,
    pressed: Option<Do>,
}

impl Bar {
    fn at(&self, (x, y): (usize, usize)) -> Option<Do> {
        let inside = |r: &Rect| (r.x..r.x + r.w).contains(&x) && (r.y..r.y + r.h).contains(&y);
        let mut all = self.drawn.iter();
        all.find(|(r, _)| inside(r)).map(|(_, what)| *what)
    }

    /// No button is here.
    pub fn bare(&self, pointer: (usize, usize)) -> bool {
        self.at(pointer).is_none()
    }

    /// The pointer is here, or not on the toolbar; true on a button.
    pub fn hover(&mut self, pointer: Option<(usize, usize)>) -> bool {
        let over = pointer.and_then(|p| self.at(p));
        self.dirty |= over != self.over;
        self.over = over;
        over.is_some()
    }

    pub fn press(&mut self, pointer: (usize, usize)) {
        self.pressed = self.at(pointer);
        self.dirty = true;
    }

    /// Something else was clicked: the release of the last press got lost,
    /// to a lock screen for one.
    pub const fn leave(&mut self) {
        self.pressed = None;
    }

    pub fn release(&mut self, pointer: Option<(usize, usize)>) -> Release {
        let Some(pressed) = self.pressed.take() else {
            return Release::Passed;
        };
        self.dirty = true;
        if pointer.and_then(|p| self.at(p)) == Some(pressed) {
            return Release::Do(pressed);
        }
        Release::Nothing
    }

    /// `large`: the window fills the screen.
    pub fn draw(&mut self, p: &mut Painter, at: Rect, (state, colour): (&str, u32), large: bool) {
        self.dirty = false;
        self.drawn.clear();
        if at.h == 0 {
            return;
        }
        let large = if large { "Eski boyut" } else { "Büyüt" };
        let mut buttons = vec![
            ("Kapat", Kind::Quiet, Do::Close),
            (large, Kind::Quiet, Do::Large),
            ("Küçült", Kind::Quiet, Do::Small),
            ("Tam ekran", Kind::Quiet, Do::FullScreen),
        ];
        // The recording brings the smooth picture with it.
        if self.recording == Recording::Off {
            let label = if self.video {
                "Net görüntü"
            } else {
                "Akıcı görüntü"
            };
            buttons.push((label, Kind::Quiet, Do::Video));
        }
        let label = if self.sound { "Sesi kapat" } else { "Sesi aç" };
        buttons.push((label, Kind::Quiet, Do::Sound));
        let end;
        match self.recording {
            Recording::Off => buttons.push(("Ekranı kaydet", Kind::Quiet, Do::Record)),
            Recording::On(seconds) => {
                end = format!("Kaydı bitir · {}", clock(seconds));
                buttons.push((&end, Kind::Danger, Do::Record));
            }
            Recording::Ending => {}
        }
        let index = |what: Option<Do>| buttons.iter().position(|b| Some(b.2) == what);
        let (over, pressed) = (index(self.over), index(self.pressed));
        let labels: Vec<_> = buttons.iter().map(|b| (b.0, b.1)).collect();
        let places = p.toolbar(at, state, colour, &labels, over, pressed);
        self.drawn = places
            .into_iter()
            .zip(buttons.iter().map(|b| b.2))
            .collect();
    }
}

fn clock(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        return format!("{hours}:{minutes:02}:{seconds:02}");
    }
    format!("{minutes:02}:{seconds:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::{Fonts, GREEN};

    const SIZE: (usize, usize) = (1300, 900);

    fn drawn(bar: &mut Bar) -> Vec<Do> {
        let fonts = Fonts::load().unwrap();
        let mut px = vec![0; SIZE.0 * SIZE.1];
        let mut p = Painter::new(&mut px, SIZE, &fonts, 1.0);
        let at = Layout::new(SIZE, 1.0, true, false).bar;
        bar.draw(&mut p, at, ("Bağlı", GREEN), false);
        // Nothing of it is drawn over the dashboard.
        assert!(px.chunks(SIZE.0).all(|l| l[..92].iter().all(|p| *p == 0)));
        bar.drawn.iter().map(|d| d.1).collect()
    }

    #[test]
    fn the_picture_gets_what_is_left() {
        let l = Layout::new(SIZE, 1.0, true, false);
        assert_eq!((l.picture.x, l.picture.y), (92, 48));
        assert_eq!((l.picture.w, l.picture.h), (1208, 852));
        assert_eq!((l.pages.w, l.pages.h), (92, 900));
        for pages in [true, false] {
            let l = Layout::new(SIZE, 2.0, pages, true);
            assert_eq!((l.picture.w, l.picture.h, l.pages.w), (1300, 900, 0));
        }
        // Too small for anything.
        let l = Layout::new((80, 20), 1.0, true, false);
        assert_eq!((l.picture.w, l.picture.h), (0, 0));
    }

    #[test]
    fn a_recording_changes_the_toolbar() {
        let mut bar = Bar::default();
        let shown = drawn(&mut bar);
        assert!(shown.contains(&Do::Record) && shown.contains(&Do::Video));
        // The window's own keys are at the far right, as a frame's would be.
        assert_eq!(shown[..3], [Do::Close, Do::Large, Do::Small]);
        let (close, _) = bar.drawn[0];
        assert!(
            !bar.bare((close.x + 1, close.y + 1)) && bar.bare((close.x + close.w + 2, close.y))
        );
        bar.recording = Recording::On(5);
        let shown = drawn(&mut bar);
        assert!(shown.contains(&Do::Record) && !shown.contains(&Do::Video));
        bar.recording = Recording::Ending;
        let shown = drawn(&mut bar);
        assert!(!shown.contains(&Do::Record) && shown.contains(&Do::Sound));
        assert_eq!([clock(125), clock(3725)], ["02:05", "1:02:05"]);
    }

    #[test]
    fn a_click_is_a_press_and_a_release_on_the_same_button() {
        let mut bar = Bar::default();
        drawn(&mut bar);
        let middle = |bar: &Bar, what| {
            let (r, _) = bar.drawn.iter().find(|d| d.1 == what).unwrap();
            (r.x + r.w / 2, r.y + r.h / 2)
        };
        let (full, sound) = (middle(&bar, Do::FullScreen), middle(&bar, Do::Sound));
        assert_eq!(bar.release(Some(full)), Release::Passed);
        bar.press(full);
        assert_eq!(bar.release(Some(full)), Release::Do(Do::FullScreen));
        bar.press(full);
        assert_eq!(bar.release(Some(sound)), Release::Nothing);
        // Its release got lost; the next one is the board's.
        bar.press(sound);
        bar.leave();
        assert_eq!(bar.release(Some(sound)), Release::Passed);
        assert!(bar.hover(Some(sound)) && !bar.hover(None));
    }
}
