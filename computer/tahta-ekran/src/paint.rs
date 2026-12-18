//! What the window shows besides the board's picture: the toolbar, the status
//! panel and short hints; the management panel (`side`) draws with the same
//! tools. Colours, type and sizes are `docs/DESIGN.md` §2–§5.

use std::{ops::Range, time::Duration};

use ab_glyph::{Font as _, FontRef, PxScale, ScaleFont as _, point};

use crate::rfb::Rect;

pub const PAGE: u32 = 0x00DD_E4EC;
pub const INK: u32 = 0x0015_212C;
pub const PANEL: u32 = 0x00FF_FFFF;
pub const HEAD: u32 = 0x00F2_F5F8;
pub const LINE: u32 = 0x00C9_D3DD;
pub const MUTED: u32 = 0x0046_525F;
pub const FIELD: u32 = 0x008A_98A7;
pub const NAVY: u32 = 0x0014_3F6B;
pub const NAVY_DARK: u32 = 0x000E_2E50;
pub const NAVY_SOFT: u32 = 0x00E6_EDF5;
const ON_NAVY: u32 = 0x00FF_FFFF;
const ON_NAVY_MUTED: u32 = 0x00C9_D6E4;
pub const RED: u32 = 0x00A3_302E;
const RED_SOFT: u32 = 0x00F8_E9E8;
pub const GREEN: u32 = 0x0011_653F;
pub const AMBER: u32 = 0x0083_5400;
const AMBER_SOFT: u32 = 0x00FB_F1DC;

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
    /// IBM Plex Sans, cut to the Turkish and Latin letters in use.
    pub fn load() -> Result<Self, ab_glyph::InvalidFont> {
        Ok(Self {
            regular: FontRef::try_from_slice(include_bytes!("../assets/plex-400.ttf"))?,
            semibold: FontRef::try_from_slice(include_bytes!("../assets/plex-600.ttf"))?,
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
            size: size * 1.3,
            colour,
        }
    }

    pub const fn bold(size: f32, colour: u32) -> Self {
        Self {
            weight: Weight::SemiBold,
            size: size * 1.3,
            colour,
        }
    }
}

/// The text size of the window's own buttons, and of those in a row.
pub const LARGE: f32 = 16.0;
pub const SMALL: f32 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Navy: what is most likely wanted.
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
    /// A scrolled list: everything is drawn this much higher, and only on
    /// these lines.
    pub lift: usize,
    pub lines: Range<usize>,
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
            lift: 0,
            lines: 0..h,
        }
    }
}

impl Painter<'_> {
    /// Logical pixels to physical ones.
    pub fn s(&self, n: f32) -> usize {
        u(n * self.scale)
    }

    /// A filled rectangle with smooth corners: `radius` for the four corners
    /// in the order top, bottom.
    pub fn fill(&mut self, r: Rect, (top, bottom): (f32, f32), colour: u32) {
        let half_h = f(r.h) / 2.0;
        let half_w = f(r.w) / 2.0;
        let (first, last) = (self.lines.start + self.lift, self.lines.end + self.lift);
        for y in r.y.max(first)..(r.y + r.h).min(last) {
            let dy = f(y - r.y) + 0.5 - half_h;
            let radius = if dy < 0.0 { top } else { bottom };
            for x in r.x..(r.x + r.w).min(self.w) {
                let dx = f(x - r.x) + 0.5 - half_w;
                // The signed distance to the rounded edge.
                let qx = dx.abs() - half_w + radius;
                let qy = dy.abs() - half_h + radius;
                let edge = qx.max(qy).min(0.0) + qx.max(0.0).hypot(qy.max(0.0)) - radius;
                let inside = (0.5 - edge).clamp(0.0, 1.0);
                let px = &mut self.px[(y - self.lift) * self.w + x];
                *px = mix(*px, colour, inside);
            }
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
        let reach = u(style.size * self.scale);
        let (first, last) = (self.lines.start + self.lift, self.lines.end + self.lift);
        if y + reach < first || y >= last + reach {
            return;
        }
        let lift = self.lift;
        let face = self.fonts.get(style.weight);
        let font = face.as_scaled(PxScale::from(style.size * self.scale));
        // Capital height of IBM Plex Sans: 0.698 em; ab_glyph scales by the
        // line height (1.3 em).
        let baseline = (f(y) + style.size * self.scale / 1.3 * 0.698 / 2.0).round();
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
                let (w, px) = (self.w, &mut *self.px);
                outline.draw(|gx, gy, cover| {
                    let (gx, gy) = (gx as usize + u(bounds.min.x), gy as usize + u(bounds.min.y));
                    if gx < w && (first..last).contains(&gy) {
                        let px = &mut px[(gy - lift) * w + gx];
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
        let pad = self.s(24.0);
        let w = self.s(440.0).min(self.area.w.saturating_sub(self.s(16.0)));
        let inner = w.saturating_sub(2 * pad);
        let lines = self.wrap(panel.text, text, inner);
        let note = panel.note.map(|n| self.wrap(n, text, inner));
        let line_h = self.s(16.0 * 1.45);
        let (band, rule, chip_h) = (self.s(64.0), self.s(3.0), self.s(28.0));
        let gap = self.s(16.0);
        let button_h = self.s(48.0);
        let mut h = band + rule + pad + chip_h + gap + lines.len() * line_h + pad;
        if let Some(note) = &note {
            h += self.s(4.0) + note.len() * line_h;
        }
        if panel.button.is_some() {
            h += gap + button_h;
        }
        let x = self.area.x + self.area.w.saturating_sub(w) / 2;
        let y = self.area.y + self.area.h.saturating_sub(h) / 2;
        let radius = 6.0 * self.scale;
        let hair = self.s(1.0).max(1);
        self.fill(
            Rect {
                x: x.saturating_sub(hair),
                y: y.saturating_sub(hair),
                w: w + 2 * hair,
                h: h + 2 * hair,
            },
            (radius + 1.0, radius + 1.0),
            LINE,
        );
        self.fill(Rect { x, y, w, h }, (radius, radius), PANEL);
        self.band(Rect { x, y, w, h: band }, pad, radius, "Tahta ekranı");

        let mut at = y + band + rule + pad;
        self.chip(panel, x + pad, at, chip_h);
        at += chip_h + gap;
        for line in lines {
            self.write(line, x + pad, at + line_h / 2, text);
            at += line_h;
        }
        if let Some(note) = note {
            at += self.s(4.0);
            for line in note {
                self.write(line, x + pad, at + line_h / 2, text);
                at += line_h;
            }
        }
        if panel.waiting
            && let Some(time) = time
        {
            let track = Rect {
                x,
                y: y + band,
                w,
                h: rule,
            };
            self.waiting_line(track, time, RED);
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

    pub fn button_width(&self, label: &str, size: f32) -> usize {
        let style = Style::bold(size, ON_NAVY);
        u(self.width(label, style)) + 2 * self.s(size * 1.25)
    }

    pub fn button(&mut self, label: &str, size: f32, r: Rect, kind: Kind, touch: Touch) {
        let radius = 4.0 * self.scale;
        let colour = match (kind, touch) {
            (Kind::Danger, _) => RED,
            (_, Touch::None) => NAVY,
            _ => NAVY_DARK,
        };
        self.fill(r, (radius, radius), colour);
        let mut ink = ON_NAVY;
        if kind != Kind::Main {
            let line = self.s(1.0).max(1);
            let inside = Rect {
                x: r.x + line,
                y: r.y + line,
                w: r.w.saturating_sub(2 * line),
                h: r.h.saturating_sub(2 * line),
            };
            let radius = (radius - f(line)).max(0.0);
            let ground = match (kind, touch) {
                (_, Touch::None) => PANEL,
                (Kind::Danger, _) => RED_SOFT,
                (_, Touch::Over) => NAVY_SOFT,
                (_, Touch::Down) => PAGE,
            };
            self.fill(inside, (radius, radius), ground);
            ink = colour;
        }
        let style = Style::bold(size, ink);
        let free = r.w.saturating_sub(u(self.width(label, style)));
        self.write(label, r.x + free / 2, r.y + r.h / 2, style);
    }

    /// How high the toolbar is, in logical pixels.
    pub const TOOLBAR: f32 = 48.0;

    /// The white line over the picture: how the connection is, and the
    /// buttons, from the right; returns where each was drawn.
    pub fn toolbar(
        &mut self,
        state: &str,
        colour: u32,
        buttons: &[(&str, Kind)],
        over: Option<usize>,
        pressed: Option<usize>,
    ) -> Vec<Rect> {
        let (w, h, hair) = (self.w, self.s(Self::TOOLBAR), self.s(1.0).max(1));
        let (pad, dot, button_h) = (self.s(16.0), self.s(8.0), self.s(34.0));
        self.fill(Rect { x: 0, y: 0, w, h }, (0.0, 0.0), PANEL);
        let foot = Rect {
            x: 0,
            y: h.saturating_sub(hair),
            w,
            h: hair,
        };
        self.fill(foot, (0.0, 0.0), LINE);
        let middle = h.saturating_sub(hair) / 2;
        let mark = Rect {
            x: pad,
            y: middle.saturating_sub(dot / 2),
            w: dot,
            h: dot,
        };
        self.fill(mark, (f(dot) / 2.0, f(dot) / 2.0), colour);
        let style = Style::bold(SMALL, colour);
        self.write(state, pad + dot + self.s(8.0), middle, style);
        let mut right = w.saturating_sub(pad);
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
        let (h, rule, button_h) = (self.s(67.0), self.s(3.0), self.s(40.0));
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
        let radius = 6.0 * self.scale;
        let hair = self.s(1.0).max(1);
        let edge = Rect {
            x: at.x.saturating_sub(hair),
            y: at.y.saturating_sub(hair),
            w: w + 2 * hair,
            h: h + 2 * hair,
        };
        self.fill(edge, (radius + 1.0, radius + 1.0), LINE);
        self.fill(at, (radius, radius), PANEL);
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
            // Only what the user is asked for is navy.
            let kind = if i == 0 && strip.buttons.len() > 1 {
                Kind::Main
            } else {
                Kind::Quiet
            };
            self.button(label, LARGE, r, kind, Touch::down(pressed == Some(i)));
            drawn.push(r);
            x += w + gap;
        }

        // Inside the rounded corners.
        let track = Rect {
            x: at.x + self.s(6.0),
            y: at.y + h - rule,
            w: w.saturating_sub(2 * self.s(6.0)),
            h: rule,
        };
        let full = |p: &mut Self, colour| p.fill(track, (0.0, 0.0), colour);
        match strip.tone {
            Tone::Plain => full(self, NAVY),
            Tone::Done => full(self, GREEN),
            Tone::Failed => full(self, RED),
            Tone::Busy(None) => match time {
                Some(time) => self.waiting_line(track, time, NAVY),
                None => full(self, LINE),
            },
            Tone::Busy(Some(part)) => {
                full(self, LINE);
                let w = u(f(track.w) * part.clamp(0.0, 1.0));
                self.fill(Rect { w, ..track }, (0.0, 0.0), NAVY);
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
        let Rect { x, y, w, h } = self.area;
        for r in [
            Rect { x, y, w, h: line },
            Rect {
                x,
                y: (y + h).saturating_sub(line),
                w,
                h: line,
            },
            Rect { x, y, w: line, h },
            Rect {
                x: (x + w).saturating_sub(line),
                y,
                w: line,
                h,
            },
        ] {
            self.fill(r, (0.0, 0.0), NAVY);
        }
        self.hint(text);
    }

    /// The navy title band and the red rule under it.
    pub fn band(&mut self, r: Rect, pad: usize, radius: f32, title: &str) {
        self.fill(r, (radius, 0.0), NAVY_DARK);
        self.fill(
            Rect {
                y: r.y + r.h,
                h: self.s(3.0),
                ..r
            },
            (0.0, 0.0),
            RED,
        );
        self.write(
            "TahtaPilot · Uzak masaüstü",
            r.x + pad,
            r.y + self.s(21.0),
            Style::regular(13.0, ON_NAVY_MUTED),
        );
        self.write(
            title,
            r.x + pad,
            r.y + self.s(42.0),
            Style::bold(20.0, ON_NAVY),
        );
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
        let radius = 4.0 * self.scale;
        self.fill(Rect { x, y, w, h }, (radius, radius), soft);
        self.fill(
            Rect {
                x: x + side,
                y: y + (h - dot) / 2,
                w: dot,
                h: dot,
            },
            (f(dot) / 2.0, f(dot) / 2.0),
            ink,
        );
        self.write(panel.chip, x + side + dot + self.s(8.0), y + h / 2, style);
    }

    /// The red rule under the band turns into a track with a moving piece
    /// while something is awaited (`docs/DESIGN.md` §6, "Waiting").
    pub fn waiting_line(&mut self, track: Rect, time: Duration, colour: u32) {
        self.fill(track, (0.0, 0.0), LINE);
        let piece = track.w / 4;
        let turn = time.as_secs_f32() / 1.6 % 1.0;
        let end = u(turn * f(track.w + piece));
        let from = end.saturating_sub(piece);
        let to = end.min(track.w);
        self.fill(
            Rect {
                x: track.x + from,
                w: to - from.min(to),
                ..track
            },
            (0.0, 0.0),
            colour,
        );
    }

    /// One sentence near the top edge, over the picture.
    pub fn hint(&mut self, text: &str) {
        let style = Style::bold(LARGE, ON_NAVY);
        let w = u(self.width(text, style)) + 2 * self.s(20.0);
        let r = Rect {
            x: self.area.x + self.area.w.saturating_sub(w) / 2,
            y: self.area.y + self.s(24.0),
            w,
            h: self.s(44.0),
        };
        let radius = 6.0 * self.scale;
        self.fill(r, (radius, radius), NAVY_DARK);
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
    fn fills_are_solid_to_their_square_edges() {
        let r = Rect {
            x: 10,
            y: 10,
            w: 40,
            h: 20,
        };
        let (px, ()) = paint(1.0, |p| p.fill(r, (6.0, 0.0), NAVY));
        let at = |x: usize, y: usize| px[y * W + x];
        for (x, y) in [(10, 29), (49, 29), (30, 10), (30, 20), (10, 20), (30, 29)] {
            assert_eq!(at(x, y), NAVY, "{x},{y}");
        }
        for (x, y) in [(10, 10), (9, 20), (50, 20), (30, 30), (30, 9)] {
            assert_eq!(at(x, y), PAGE, "{x},{y}");
        }
    }

    #[test]
    fn a_lifted_list_stays_on_its_lines() {
        let (px, ()) = paint(1.0, |p| {
            p.lift = 100;
            p.lines = 50..60;
            let r = Rect {
                x: 0,
                y: 120,
                w: W,
                h: 600,
            };
            p.fill(r, (0.0, 0.0), NAVY);
            for y in [148, 155, 162, 5000] {
                p.write("ĞÜŞİÖÇ", 10, y, Style::bold(20.0, RED));
            }
        });
        for y in 0..H {
            let untouched = px[y * W..(y + 1) * W].iter().all(|p| *p == PAGE);
            assert_eq!(untouched, !(50..60).contains(&y), "line {y}");
        }
    }

    #[test]
    fn the_button_is_where_it_is_drawn() {
        for scale in [1.0, 1.5] {
            let (px, r) = paint(scale, |p| p.panel(&panel("Tahta yanıt vermiyor."), None));
            let r = r.unwrap();
            assert_eq!(px[(r.y + r.h / 2) * W + r.x + 3], NAVY);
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
        let right = usize::midpoint(W, 440);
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
        let foot = (at.y + at.h - 2) * W;
        assert_eq!(px[foot + at.x + at.w / 4], NAVY);
        assert_eq!(px[foot + at.x + at.w * 3 / 4], LINE);
        let [main, other] = drawn.buttons[..] else {
            panic!("{drawn:?}")
        };
        let inside = |r: Rect| px[(r.y + r.h / 2) * W + r.x + 5];
        assert_eq!((inside(main), inside(other)), (NAVY, PANEL));
        assert!(other.x + other.w < at.x + at.w);
    }

    #[test]
    fn a_long_text_never_reaches_the_buttons() {
        let long = "Üçüncü sınıf ".repeat(30);
        let (px, drawn) = paint(1.5, |p| p.strip(&strip(&long), None, None));
        let (at, first) = (drawn.at.unwrap(), drawn.buttons[0]);
        assert!(at.x + at.w <= W);
        for y in at.y + 2..at.y + at.h - 6 {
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
            p.toolbar("Bağlı", GREEN, &[("Tam ekran", Kind::Quiet)], None, None);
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
