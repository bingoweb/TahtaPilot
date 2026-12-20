//! What the window shows besides the board's picture: the toolbar, the status
//! panel, the strip and short hints. Colours, type and sizes are
//! `docs/DESIGN.md` §9, the same as in `ui/src/terminal.css`.

use std::time::Duration;

use ab_glyph::{Font as _, FontRef, PxScale, ScaleFont as _, point};

use crate::rfb::Rect;

pub const PAGE: u32 = 0x0000_0000;
const INK: u32 = 0x00E9_DFC9;
const PANEL: u32 = 0x0017_080B;
const KEY: u32 = 0x002A_0D12;
const LINE: u32 = 0x0052_1C23;
const LINE_STRONG: u32 = 0x0097_615F;
/// Blood: what a button, a hint and a progress line fill with.
const ACCENT: u32 = 0x00A8_0F1C;
const ACCENT_LIT: u32 = 0x00C0_1726;
/// The lower edge of a key filled with it.
const ACCENT_EDGE: u32 = 0x005E_0A12;
const ON_ACCENT: u32 = 0x00F5_ECD9;
/// The same as letters on black.
const LIT: u32 = 0x00F4_434A;
pub const RED: u32 = 0x00FF_5147;
const RED_SOFT: u32 = 0x003A_0C0E;
const ON_RED: u32 = 0x0014_0306;
pub const GREEN: u32 = 0x008F_A862;
pub const AMBER: u32 = 0x00D8_C27A;
const AMBER_SOFT: u32 = 0x002E_2614;

/// The line height of Iosevka and the height of its capitals, in em;
/// `ab_glyph` scales by the line height.
const LINE_EM: f32 = 1.18;
const CAPITAL_EM: f32 = 0.735;

#[derive(Clone, Copy)]
enum Weight {
    Regular,
    SemiBold,
}

pub struct Fonts {
    regular: FontRef<'static>,
    semibold: FontRef<'static>,
}

impl Fonts {
    /// Iosevka, cut to the Turkish and Latin letters in use.
    pub fn load() -> Result<Self, ab_glyph::InvalidFont> {
        Ok(Self {
            regular: FontRef::try_from_slice(include_bytes!("../assets/iosevka-400.ttf"))?,
            semibold: FontRef::try_from_slice(include_bytes!("../assets/iosevka-600.ttf"))?,
        })
    }

    const fn get(&self, weight: Weight) -> &FontRef<'static> {
        match weight {
            Weight::Regular => &self.regular,
            Weight::SemiBold => &self.semibold,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Style {
    weight: Weight,
    size: f32,
    colour: u32,
}

impl Style {
    /// `size` in logical pixels.
    pub const fn regular(size: f32, colour: u32) -> Self {
        Self {
            weight: Weight::Regular,
            size: size * LINE_EM,
            colour,
        }
    }

    pub const fn bold(size: f32, colour: u32) -> Self {
        Self {
            weight: Weight::SemiBold,
            size: size * LINE_EM,
            colour,
        }
    }
}

/// The text size of the window's own buttons, and of those in a row.
pub const LARGE: f32 = 16.0;
pub const SMALL: f32 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Filled: what is most likely wanted.
    Main,
    Quiet,
    Danger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touch {
    None,
    Over,
    Down,
}

impl Touch {
    const fn down(is: bool) -> Self {
        if is { Self::Down } else { Self::None }
    }
}

/// The status panel's words.
pub struct Panel<'a> {
    pub chip: &'a str,
    /// Waiting (amber, with the moving line) or stopped (red).
    pub waiting: bool,
    pub text: &'a str,
    pub note: Option<&'a str>,
    pub button: Option<&'a str>,
    pub pressed: bool,
}

/// The strip over the picture's lower edge.
pub struct Strip {
    pub text: String,
    pub tone: Tone,
    /// The first one is the main one.
    pub buttons: &'static [&'static str],
}

/// What the line at the strip's foot shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tone {
    Plain,
    /// The share that is done, once it is known.
    Busy(Option<f32>),
    Done,
    Failed,
}

/// Where the strip and its buttons were drawn.
#[derive(Debug, Clone, Default)]
pub struct Drawn {
    pub at: Option<Rect>,
    pub buttons: Vec<Rect>,
}

pub struct Painter<'a> {
    px: &'a mut [u32],
    w: usize,
    fonts: &'a Fonts,
    /// Physical pixels per logical one.
    scale: f32,
    /// Where the status panel and the hints go: the board's picture.
    pub area: Rect,
    h: usize,
}

fn mix(under: u32, over: u32, alpha: f32) -> u32 {
    let a = to_byte(alpha * 255.0);
    let one = |shift: u32| {
        let (u, o) = (under >> shift & 0xFF, over >> shift & 0xFF);
        ((u * (255 - a) + o * a + 127) / 255) << shift
    };
    one(16) | one(8) | one(0)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to a byte"
)]
fn to_byte(n: f32) -> u32 {
    n.round().clamp(0.0, 255.0) as u32
}

#[expect(clippy::cast_precision_loss, reason = "window sides are small")]
pub const fn f(n: usize) -> f32 {
    n as f32
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "never negative, and a window's side at most"
)]
pub const fn u(n: f32) -> usize {
    n.round().max(0.0) as usize
}

impl<'a> Painter<'a> {
    pub const fn new(
        px: &'a mut [u32],
        (w, h): (usize, usize),
        fonts: &'a Fonts,
        scale: f32,
    ) -> Self {
        Self {
            px,
            w,
            fonts,
            scale,
            area: Rect { x: 0, y: 0, w, h },
            h,
        }
    }
}

impl Painter<'_> {
    /// Logical pixels to physical ones.
    pub fn s(&self, n: f32) -> usize {
        u(n * self.scale)
    }

    pub fn fill(&mut self, r: Rect, colour: u32) {
        let (from, to) = (r.x.min(self.w), (r.x + r.w).min(self.w));
        let lines = self.px.chunks_exact_mut(self.w.max(1));
        for line in lines.skip(r.y).take(r.h) {
            line[from..to].fill(colour);
        }
    }

    /// Four lines around the inside of `r`.
    fn frame(&mut self, r: Rect, line: usize, colour: u32) {
        let Rect { x, y, w, h } = r;
        for side in [
            Rect {
                h: line.min(h),
                ..r
            },
            Rect {
                y: (y + h).saturating_sub(line),
                h: line.min(h),
                ..r
            },
            Rect {
                w: line.min(w),
                ..r
            },
            Rect {
                x: (x + w).saturating_sub(line),
                w: line.min(w),
                ..r
            },
        ] {
            self.fill(side, colour);
        }
    }

    pub fn width(&self, text: &str, style: Style) -> f32 {
        let font = self
            .fonts
            .get(style.weight)
            .as_scaled(PxScale::from(style.size * self.scale));
        let mut previous = None;
        text.chars()
            .map(|c| {
                let glyph = font.glyph_id(c);
                let kern = previous.map_or(0.0, |p| font.kern(p, glyph));
                previous = Some(glyph);
                kern + font.h_advance(glyph)
            })
            .sum()
    }

    /// Writes one line; `y` is the middle of its capital letters.
    pub fn write(&mut self, text: &str, x: usize, y: usize, style: Style) {
        let face = self.fonts.get(style.weight);
        let font = face.as_scaled(PxScale::from(style.size * self.scale));
        let capital = style.size * self.scale / LINE_EM * CAPITAL_EM;
        let baseline = (f(y) + capital / 2.0).round();
        let mut at = f(x);
        let mut previous = None;
        for c in text.chars() {
            let id = font.glyph_id(c);
            at += previous.map_or(0.0, |p| font.kern(p, id));
            previous = Some(id);
            let advance = font.h_advance(id);
            let glyph = id.with_scale_and_position(font.scale(), point(at, baseline));
            if let Some(outline) = face.outline_glyph(glyph) {
                let bounds = outline.px_bounds();
                let (w, h, px) = (self.w, self.h, &mut *self.px);
                outline.draw(|gx, gy, cover| {
                    let (gx, gy) = (gx as usize + u(bounds.min.x), gy as usize + u(bounds.min.y));
                    if gx < w && gy < h {
                        let px = &mut px[gy * w + gx];
                        *px = mix(*px, style.colour, cover);
                    }
                });
            }
            at += advance;
        }
    }

    pub fn wrap<'t>(&self, text: &'t str, style: Style, width: usize) -> Vec<&'t str> {
        let mut lines = Vec::new();
        let mut start = 0;
        let mut end = 0;
        for (i, word) in text.split(' ').scan(0, |at, word| {
            let i = *at;
            *at += word.len() + 1;
            Some((i, word))
        }) {
            let next = i + word.len();
            if end > start && self.width(&text[start..next], style) > f(width) {
                lines.push(&text[start..end]);
                start = i;
            }
            end = next;
        }
        lines.push(&text[start..end]);
        lines
    }

    /// The last picture of a lost connection, pale enough not to be taken
    /// for a live one.
    pub fn fade(&mut self) {
        let Rect { x, y, w, h } = self.area;
        for line in self.px.chunks_exact_mut(self.w.max(1)).skip(y).take(h) {
            for px in line.iter_mut().skip(x).take(w) {
                let grey = ((*px >> 16 & 0xFF) * 3 + (*px >> 8 & 0xFF) * 6 + (*px & 0xFF)) / 10;
                let flat = grey << 16 | grey << 8 | grey;
                *px = mix(flat, PAGE, 0.6);
            }
        }
    }

    /// Draws the panel in the middle; returns where its button is. Without a
    /// `time` nothing moves.
    pub fn panel(&mut self, panel: &Panel, time: Option<Duration>) -> Option<Rect> {
        let text = Style::regular(LARGE, INK);
        let pad = self.s(32.0);
        let w = self.s(480.0).min(self.area.w.saturating_sub(self.s(16.0)));
        let inner = w.saturating_sub(2 * pad);
        let lines = self.wrap(panel.text, text, inner);
        let note = panel.note.map(|n| self.wrap(n, text, inner));
        let line_h = self.s(24.0);
        let (track_h, chip_h, button_h) = (self.s(8.0), self.s(32.0), self.s(48.0));
        let gap = self.s(16.0);
        let mut h = pad + self.s(8.0) + chip_h + gap + lines.len() * line_h + pad;
        if let Some(note) = &note {
            h += self.s(8.0) + note.len() * line_h;
        }
        if panel.waiting {
            h += gap + track_h;
        }
        if panel.button.is_some() {
            h += gap + button_h;
        }
        let x = self.area.x + self.area.w.saturating_sub(w) / 2;
        let y = self.area.y + self.area.h.saturating_sub(h) / 2;
        self.fill(Rect { x, y, w, h }, PANEL);
        self.titled(Rect { x, y, w, h }, "Tahta ekranı");

        let mut at = y + pad + self.s(8.0);
        self.chip(panel, x + pad, at, chip_h);
        at += chip_h + gap;
        for line in lines {
            self.write(line, x + pad, at + line_h / 2, text);
            at += line_h;
        }
        if let Some(note) = note {
            at += self.s(8.0);
            for line in note {
                self.write(line, x + pad, at + line_h / 2, text);
                at += line_h;
            }
        }
        if panel.waiting {
            at += gap;
            let track = Rect {
                x: x + pad,
                y: at,
                w: inner,
                h: track_h,
            };
            self.waiting_line(track, time);
            at += track_h;
        }
        let label = panel.button?;
        at += gap;
        let r = Rect {
            x: x + pad,
            y: at,
            w: self.button_width(label, LARGE),
            h: button_h,
        };
        self.button(label, LARGE, r, Kind::Main, Touch::down(panel.pressed));
        Some(r)
    }

    /// The line around a part, with the part's name in it.
    fn titled(&mut self, r: Rect, title: &str) {
        let inset = self.s(8.0);
        let frame = Rect {
            x: r.x + inset,
            y: r.y + inset,
            w: r.w.saturating_sub(2 * inset),
            h: r.h.saturating_sub(2 * inset),
        };
        let line = self.s(1.0).max(1);
        self.frame(frame, line, LINE_STRONG);
        let style = Style::bold(LARGE, LIT);
        let name = Rect {
            x: r.x + self.s(24.0),
            w: u(self.width(title, style)) + 2 * self.s(8.0),
            h: line,
            ..frame
        };
        self.fill(name, PANEL);
        self.write(title, name.x + self.s(8.0), frame.y, style);
    }

    pub fn button_width(&self, label: &str, size: f32) -> usize {
        let style = Style::bold(size, ON_ACCENT);
        u(self.width(label, style)) + 2 * self.s(size * 1.25)
    }

    pub fn button(&mut self, label: &str, size: f32, r: Rect, kind: Kind, touch: Touch) {
        let (ground, edge, ink) = match (kind, touch) {
            (Kind::Main, Touch::None) => (ACCENT, ACCENT_EDGE, ON_ACCENT),
            (Kind::Main, _) => (ACCENT_LIT, ACCENT_EDGE, ON_ACCENT),
            (Kind::Quiet, Touch::None) => (KEY, LINE, INK),
            (Kind::Quiet, _) => (ACCENT, ACCENT_EDGE, ON_ACCENT),
            (Kind::Danger, Touch::None) => (KEY, LINE, RED),
            (Kind::Danger, _) => (RED, RED, ON_RED),
        };
        self.fill(r, ground);
        // A key that is held down has no lower edge left.
        let foot = self.s(3.0).min(r.h);
        if touch != Touch::Down {
            let edge_at = Rect {
                y: r.y + r.h - foot,
                h: foot,
                ..r
            };
            self.fill(edge_at, edge);
        }
        // Every button stands on a panel.
        self.bite(r, self.s(6.0), PANEL);
        let style = Style::bold(size, ink);
        let free = r.w.saturating_sub(u(self.width(label, style)));
        self.write(label, r.x + free / 2, r.y + r.h / 2, style);
    }

    /// Takes a quarter of a circle out of each corner of `r`.
    fn bite(&mut self, r: Rect, radius: usize, under: u32) {
        let reach = radius.min(r.w / 2).min(r.h / 2);
        for (dx, dy) in (0..reach).flat_map(|dy| (0..reach).map(move |dx| (dx, dy))) {
            let far = (f(dx) + 0.5).hypot(f(dy) + 0.5);
            let cover = (f(reach) - far + 0.5).clamp(0.0, 1.0);
            let (right, foot) = (r.x + r.w - 1 - dx, r.y + r.h - 1 - dy);
            for (x, y) in [
                (r.x + dx, r.y + dy),
                (right, r.y + dy),
                (r.x + dx, foot),
                (right, foot),
            ] {
                if x < self.w && y < self.h {
                    let px = &mut self.px[y * self.w + x];
                    *px = mix(*px, under, cover);
                }
            }
        }
    }

    /// How high the toolbar is, in logical pixels.
    pub const TOOLBAR: f32 = 48.0;

    /// The line over the picture, `at` the window's top: how the connection is, and the
    /// buttons, from the right; returns where each was drawn.
    pub fn toolbar(
        &mut self,
        at: Rect,
        state: &str,
        colour: u32,
        buttons: &[(&str, Kind)],
        over: Option<usize>,
        pressed: Option<usize>,
    ) -> Vec<Rect> {
        let (Rect { x, w, h, .. }, hair) = (at, self.s(1.0).max(1));
        let (pad, dot, button_h) = (self.s(16.0), self.s(8.0), self.s(34.0));
        self.fill(at, PANEL);
        let foot = Rect {
            x,
            y: h.saturating_sub(hair),
            w,
            h: hair,
        };
        self.fill(foot, LINE);
        let middle = h.saturating_sub(hair) / 2;
        let mark = Rect {
            x: x + pad,
            y: middle.saturating_sub(dot / 2),
            w: dot,
            h: dot,
        };
        self.fill(mark, colour);
        let style = Style::bold(SMALL, colour);
        self.write(state, x + pad + dot + self.s(8.0), middle, style);
        let mut right = (x + w).saturating_sub(pad);
        let mut drawn = Vec::new();
        for (i, (label, kind)) in buttons.iter().enumerate() {
            let w = self.button_width(label, SMALL);
            let r = Rect {
                x: right.saturating_sub(w),
                y: middle.saturating_sub(button_h / 2),
                w,
                h: button_h,
            };
            let touch = match (pressed == Some(i), over == Some(i)) {
                (true, _) => Touch::Down,
                (_, true) => Touch::Over,
                _ => Touch::None,
            };
            self.button(label, SMALL, r, *kind, touch);
            drawn.push(r);
            right = r.x.saturating_sub(self.s(8.0));
        }
        drawn
    }

    /// Draws the strip above the board's own task bar. `pressed` is the
    /// number of a held button; without a `time` nothing moves.
    pub fn strip(
        &mut self,
        strip: &Strip,
        pressed: Option<usize>,
        time: Option<Duration>,
    ) -> Drawn {
        let text = Style::regular(LARGE, INK);
        let (pad, gap) = (self.s(20.0), self.s(8.0));
        let (h, rule, button_h) = (self.s(72.0), self.s(8.0), self.s(40.0));
        let widths: Vec<usize> = strip
            .buttons
            .iter()
            .map(|b| self.button_width(b, LARGE))
            .collect();
        let buttons: usize = widths.iter().map(|w| w + gap).sum();
        let most = self.area.w.saturating_sub(2 * self.s(16.0));
        let room = most.saturating_sub(2 * pad + buttons + gap);
        let line = self.cut(&strip.text, text, room);
        let text_w = u(self.width(&line, text).ceil());
        // Steady while the numbers in the text change.
        let text_w = match strip.tone {
            Tone::Busy(_) => text_w.max(self.s(560.0)).min(room),
            _ => text_w,
        };
        let w = (2 * pad + text_w + gap + buttons).min(most);
        let at = Rect {
            x: self.area.x + self.area.w.saturating_sub(w) / 2,
            y: (self.area.y + self.area.h).saturating_sub(h + self.s(84.0)),
            w,
            h,
        };
        self.fill(at, PANEL);
        let hair = self.s(1.0).max(1);
        self.frame(at, hair, LINE_STRONG);
        let middle = at.y + (h - rule) / 2;
        self.write(&line, at.x + pad, middle, text);

        let mut x = (at.x + w).saturating_sub(pad + buttons) + gap;
        let mut drawn = Vec::new();
        for (i, (label, w)) in strip.buttons.iter().zip(widths).enumerate() {
            let r = Rect {
                x,
                y: middle.saturating_sub(button_h / 2),
                w,
                h: button_h,
            };
            // Only what the user is asked for is filled.
            let kind = if i == 0 && strip.buttons.len() > 1 {
                Kind::Main
            } else {
                Kind::Quiet
            };
            self.button(label, LARGE, r, kind, Touch::down(pressed == Some(i)));
            drawn.push(r);
            x += w + gap;
        }

        let track = Rect {
            x: at.x,
            y: at.y + h - rule,
            w,
            h: rule,
        };
        match strip.tone {
            Tone::Plain => self.fill(track, ACCENT),
            Tone::Done => self.fill(track, GREEN),
            Tone::Failed => self.fill(track, RED),
            Tone::Busy(None) => self.waiting_line(track, time),
            Tone::Busy(Some(part)) => {
                let done = u(f(track.w) * part.clamp(0.0, 1.0));
                self.blocks(track, |x| x < done);
            }
        }
        Drawn {
            at: Some(at),
            buttons: drawn,
        }
    }

    /// The text, or as much of it as fits.
    pub fn cut(&self, text: &str, style: Style, width: usize) -> String {
        let mut line = text.to_owned();
        while self.width(&line, style) > f(width) {
            let Some((end, _)) = line.trim_end_matches('…').char_indices().next_back() else {
                break;
            };
            line.truncate(end);
            line.truncate(line.trim_end().len());
            line.push('…');
        }
        line
    }

    /// Files are held over the window: a frame, and what dropping them does.
    pub fn drop_here(&mut self, text: &str) {
        let line = self.s(4.0).max(1);
        self.frame(self.area, line, ACCENT);
        self.hint(text);
    }

    fn chip(&mut self, panel: &Panel, x: usize, y: usize, h: usize) {
        let (ink, soft) = if panel.waiting {
            (AMBER, AMBER_SOFT)
        } else {
            (RED, RED_SOFT)
        };
        let style = Style::bold(14.0, ink);
        let dot = self.s(8.0);
        let side = self.s(10.0);
        let w = side + dot + self.s(8.0) + u(self.width(panel.chip, style)) + side;
        self.fill(Rect { x, y, w, h }, soft);
        self.fill(
            Rect {
                x: x + side,
                y: y + (h - dot) / 2,
                w: dot,
                h: dot,
            },
            ink,
        );
        self.write(panel.chip, x + side + dot + self.s(8.0), y + h / 2, style);
    }

    /// A row of blocks, the red ones where `lit` says so of the distance
    /// from the row's start.
    fn blocks(&mut self, track: Rect, lit: impl Fn(usize) -> bool) {
        let step = self.s(8.0).max(2);
        let gap = self.s(2.0).max(1);
        self.fill(track, PANEL);
        for at in (0..track.w).step_by(step) {
            let block = Rect {
                x: track.x + at,
                w: (step - gap).min(track.w - at),
                ..track
            };
            self.fill(block, if lit(at) { ACCENT } else { LINE });
        }
    }

    /// Something is awaited: a lit piece goes along the blocks
    /// (`docs/DESIGN.md` §6, "Waiting"). Without a `time` none is lit.
    pub fn waiting_line(&mut self, track: Rect, time: Option<Duration>) {
        let piece = track.w / 4;
        let end = time.map_or(0, |time| {
            u(time.as_secs_f32() / 1.6 % 1.0 * f(track.w + piece))
        });
        self.blocks(track, |x| x < end && x + piece >= end);
    }

    /// One sentence near the top edge, over the picture.
    pub fn hint(&mut self, text: &str) {
        let style = Style::bold(LARGE, ON_ACCENT);
        let w = u(self.width(text, style)) + 2 * self.s(20.0);
        let r = Rect {
            x: self.area.x + self.area.w.saturating_sub(w) / 2,
            y: self.area.y + self.s(24.0),
            w,
            h: self.s(44.0),
        };
        self.fill(r, ACCENT);
        self.write(text, r.x + self.s(20.0), r.y + r.h / 2, style);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 900;
    const H: usize = 700;

    fn paint<T>(scale: f32, f: impl FnOnce(&mut Painter) -> T) -> (Vec<u32>, T) {
        let mut px = vec![PAGE; W * H];
        let fonts = Fonts::load().unwrap();
        let got = f(&mut Painter::new(&mut px, (W, H), &fonts, scale));
        (px, got)
    }

    fn panel(text: &str) -> Panel<'_> {
        Panel {
            chip: "Bağlantı yok",
            waiting: false,
            text,
            note: Some("8 saniye sonra yeniden denenecek."),
            button: Some("Şimdi dene"),
            pressed: false,
        }
    }

    #[test]
    fn every_letter_of_the_texts_is_in_the_font() {
        let fonts = Fonts::load().unwrap();
        for c in "AaBbCcÇçDdEeFfGgĞğHhIıİiJjKkLlMmNnOoÖöPpRrSsŞşTtUuÜüVvYyZz0123456789.,:%…·“”’âîûé"
            .chars()
        {
            for font in [&fonts.regular, &fonts.semibold] {
                assert_ne!(font.glyph_id(c).0, 0, "{c}");
            }
        }
    }

    #[test]
    fn fills_are_solid_to_their_edges() {
        let r = Rect {
            x: 10,
            y: 10,
            w: 40,
            h: 20,
        };
        let (px, ()) = paint(1.0, |p| p.fill(r, ACCENT));
        let at = |x: usize, y: usize| px[y * W + x];
        for (x, y) in [(10, 10), (10, 29), (49, 29), (49, 10), (30, 20)] {
            assert_eq!(at(x, y), ACCENT, "{x},{y}");
        }
        for (x, y) in [(9, 20), (50, 20), (30, 30), (30, 9)] {
            assert_eq!(at(x, y), PAGE, "{x},{y}");
        }
    }

    #[test]
    fn a_buttons_corners_are_bitten_out() {
        let r = Rect {
            x: 10,
            y: 10,
            w: 80,
            h: 40,
        };
        let (px, ()) = paint(1.0, |p| {
            p.button("", LARGE, r, Kind::Main, Touch::Down);
        });
        let at = |x: usize, y: usize| px[y * W + x];
        for (x, y) in [(10, 10), (89, 10), (10, 49), (89, 49)] {
            assert_eq!(at(x, y), PANEL, "{x},{y}");
        }
        for (x, y) in [(17, 10), (10, 17), (82, 49), (89, 42)] {
            assert_eq!(at(x, y), ACCENT_LIT, "{x},{y}");
        }
    }

    #[test]
    fn the_button_is_where_it_is_drawn() {
        for scale in [1.0, 1.5] {
            let (px, r) = paint(scale, |p| p.panel(&panel("Tahta yanıt vermiyor."), None));
            let r = r.unwrap();
            assert_eq!(px[(r.y + r.h / 2) * W + r.x + 3], ACCENT);
            assert_eq!(px[(r.y + r.h / 2) * W + r.x - 3], PANEL);
            assert_eq!(px[0], PAGE);
        }
    }

    #[test]
    fn long_sentences_wrap_inside_the_panel() {
        let long = "Tahtanın kimliği kayıtlı olanla aynı değil. Bağlantı, güvenlik için kurulmadı.";
        let (px, short_button) = paint(1.0, |p| {
            let lines = p.wrap(long, Style::regular(16.0, INK), 392);
            assert!(lines.len() >= 2);
            assert_eq!(lines.join(" "), long);
            p.panel(&panel(long), None)
        });
        assert!(short_button.is_some());
        // Nothing dark touches the panel's inner margin on the right.
        let right = usize::midpoint(W, 480);
        for y in 330..H / 2 + 100 {
            assert_eq!(px[y * W + right - 12], PANEL, "line {y}");
        }
    }

    fn strip(text: &str) -> Strip {
        Strip {
            text: text.to_owned(),
            tone: Tone::Busy(Some(0.5)),
            buttons: &["Bilgisayara indir", "Kapat"],
        }
    }

    #[test]
    fn the_strip_shows_how_much_is_done() {
        let (px, drawn) = paint(1.0, |p| p.strip(&strip("ödev.pdf"), None, None));
        let at = drawn.at.unwrap();
        let foot = (at.y + at.h - 2) * W + at.x;
        let blocks = px[foot..foot + at.w].chunks(8);
        let lit = blocks.clone().filter(|b| b[0] == ACCENT).count();
        assert!(lit.abs_diff(blocks.len() / 2) <= 1, "{lit}");
        assert!(blocks.clone().skip(lit).all(|b| b[0] == LINE));
        let [main, other] = drawn.buttons[..] else {
            panic!("{drawn:?}")
        };
        let inside = |r: Rect| px[(r.y + r.h / 2) * W + r.x + 5];
        assert_eq!((inside(main), inside(other)), (ACCENT, KEY));
        assert!(other.x + other.w < at.x + at.w);
    }

    #[test]
    fn a_long_text_never_reaches_the_buttons() {
        let long = "Üçüncü sınıf ".repeat(30);
        let (px, drawn) = paint(1.5, |p| p.strip(&strip(&long), None, None));
        let (at, first) = (drawn.at.unwrap(), drawn.buttons[0]);
        assert!(at.x + at.w <= W);
        for y in at.y + 2..at.y + at.h - 14 {
            assert_eq!(px[y * W + first.x - 4], PANEL, "line {y}");
        }
    }

    #[test]
    fn a_tiny_window_does_not_panic() {
        let fonts = Fonts::load().unwrap();
        for (w, h) in [(1, 1), (40, 900), (900, 20)] {
            let mut px = vec![0; w * h];
            let mut p = Painter::new(&mut px, (w, h), &fonts, 2.0);
            p.fade();
            let bar = Rect { x: 0, y: 0, w, h };
            let buttons = [("Tam ekran", Kind::Quiet)];
            p.toolbar(bar, "Bağlı", GREEN, &buttons, None, None);
            p.panel(
                &panel("Tahta yanıt vermiyor."),
                Some(Duration::from_secs(1)),
            );
            p.hint("Tam ekrandan çıkmak için F11’e basın.");
            p.strip(&strip("ödev.pdf"), Some(0), Some(Duration::ZERO));
            p.drop_here("Bırakın");
        }
    }
}
