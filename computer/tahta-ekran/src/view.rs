//! The board's picture in the window: where it lies and how it is scaled.

use std::thread;

use crate::rfb::Rect;

/// The decoded screen of the board.
#[derive(Default)]
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
    /// What changed since the window last drew it.
    pub dirty: Option<Rect>,
}

impl Frame {
    /// After a reconnect the old picture stays until the new one arrives.
    pub fn resize(&mut self, w: usize, h: usize) {
        if (self.w, self.h) != (w, h) {
            *self = Self {
                w,
                h,
                px: vec![0; w * h],
                dirty: None,
            };
        }
    }

    pub fn touch(&mut self, r: Rect) {
        self.dirty = Some(self.dirty.map_or(r, |d| d.union(r)));
    }

    pub fn touch_all(&mut self) {
        self.dirty = (!self.px.is_empty()).then_some(Rect {
            x: 0,
            y: 0,
            w: self.w,
            h: self.h,
        });
    }
}

/// The picture's place in its part of the window: as large as fits, centred,
/// in shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub at: Rect,
    frame: (usize, usize),
}

impl Place {
    /// `None` while there is no picture or no room.
    pub fn fit(frame: (usize, usize), room: Rect) -> Option<Self> {
        let (fw, fh) = frame;
        let (ww, wh) = (room.w, room.h);
        if fw == 0 || fh == 0 || ww == 0 || wh == 0 {
            return None;
        }
        let (w, h) = if ww * fh <= wh * fw {
            (ww, (ww * fh + fw / 2) / fw)
        } else {
            ((wh * fw + fh / 2) / fh, wh)
        };
        let (w, h) = (w.clamp(1, ww), h.clamp(1, wh));
        Some(Self {
            at: Rect {
                x: room.x + (ww - w) / 2,
                y: room.y + (wh - h) / 2,
                w,
                h,
            },
            frame,
        })
    }

    /// The board's pixel under a window position; positions beside the
    /// picture are moved to its edge, and the flag says they were.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "clamped to the frame, whose sides fit 16 bits"
    )]
    pub fn to_board(self, x: f64, y: f64) -> (u16, u16, bool) {
        let one = |p: f64, start: usize, len: usize, frame: usize| {
            let t = (p - start as f64) / len as f64;
            let n = (t * frame as f64).floor().clamp(0.0, (frame - 1) as f64);
            (n as u16, !(0.0..1.0).contains(&t))
        };
        let (bx, out_x) = one(x, self.at.x, self.at.w, self.frame.0);
        let (by, out_y) = one(y, self.at.y, self.at.h, self.frame.1);
        (bx, by, out_x || out_y)
    }
}

/// Fixed-point one: the weights of one pixel add up to this.
const ONE: u32 = 1 << 8;

/// The source pixels one output pixel is made of, and their weights.
struct Mix {
    start: usize,
    weights: Vec<u32>,
}

/// A triangle filter, as wide as the reduction: sharp when the picture
/// grows, and no line is lost when it shrinks.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "positions inside a picture, whose sides fit 16 bits"
)]
fn mixes(from: usize, to: usize) -> Vec<Mix> {
    let step = from as f64 / to as f64;
    let reach = step.max(1.0);
    (0..to)
        .map(|i| {
            let centre = (i as f64 + 0.5) * step - 0.5;
            let first = (centre - reach).ceil().max(0.0) as usize;
            let last = ((centre + reach).floor() as usize).min(from - 1);
            let raw: Vec<f64> = (first..=last)
                .map(|s| (1.0 - (s as f64 - centre).abs() / reach).max(0.0))
                .collect();
            let sum: f64 = raw.iter().sum();
            let mut weights: Vec<u32> = raw
                .iter()
                .map(|w| (w / sum * f64::from(ONE)).round() as u32)
                .collect();
            // Rounding must not change the brightness.
            let total: u32 = weights.iter().sum();
            let biggest = (0..weights.len()).max_by_key(|j| weights[*j]).unwrap_or(0);
            weights[biggest] = weights[biggest] + ONE - total;
            Mix {
                start: first,
                weights,
            }
        })
        .collect()
}

/// Scales pictures of one size to another; the tables are kept between
/// updates.
pub struct Scaler {
    from: (usize, usize),
    to: (usize, usize),
    cols: Vec<Mix>,
    rows: Vec<Mix>,
}

impl Scaler {
    pub fn new(place: Place) -> Self {
        Self {
            from: place.frame,
            to: (place.at.w, place.at.h),
            cols: mixes(place.frame.0, place.at.w),
            rows: mixes(place.frame.1, place.at.h),
        }
    }

    pub fn fits(&self, place: Place) -> bool {
        self.from == place.frame && self.to == (place.at.w, place.at.h)
    }

    /// Draws the changed part of `frame` at `place` into `canvas`, whose
    /// lines are `stride` long.
    pub fn draw(
        &self,
        frame: &Frame,
        changed: Rect,
        place: Place,
        canvas: &mut [u32],
        stride: usize,
    ) {
        let touched = |mixes: &[Mix], start: usize, len: usize| {
            let a = mixes.partition_point(|m| m.start + m.weights.len() <= start);
            let b = mixes.partition_point(|m| m.start < start + len);
            a..b.max(a)
        };
        let cols = touched(&self.cols, changed.x, changed.w);
        let rows = touched(&self.rows, changed.y, changed.h);
        if cols.is_empty() || rows.is_empty() {
            return;
        }
        let first = (place.at.y + rows.start) * stride;
        let lines = &mut canvas[first..first + rows.len() * stride];
        let left = place.at.x + cols.start;
        if self.from == self.to {
            for (y, line) in rows.zip(lines.chunks_exact_mut(stride)) {
                let source = &frame.px[y * frame.w..][cols.clone()];
                line[left..left + source.len()].copy_from_slice(source);
            }
            return;
        }
        let cols = &self.cols[cols];
        let rows = &self.rows[rows];
        // A full screen is worth several threads, a blinking cursor is not.
        let threads = if cols.len() * rows.len() < 200_000 {
            1
        } else {
            thread::available_parallelism().map_or(1, |n| n.get().min(8))
        };
        let band = rows.len().div_ceil(threads);
        thread::scope(|s| {
            let mut bands = rows
                .chunks(band)
                .zip(lines.chunks_mut(band * stride))
                .collect::<Vec<_>>();
            let own = bands.pop();
            for (rows, lines) in bands {
                s.spawn(move || scale(frame, cols, rows, lines, left, stride));
            }
            if let Some((rows, lines)) = own {
                scale(frame, cols, rows, lines, left, stride);
            }
        });
    }
}

/// First every needed source line is scaled sideways, then the lines are
/// mixed.
fn scale(frame: &Frame, cols: &[Mix], rows: &[Mix], lines: &mut [u32], left: usize, stride: usize) {
    let (Some(a), Some(b)) = (rows.first(), rows.last()) else {
        return;
    };
    let first = a.start;
    let last = b.start + b.weights.len();
    let width = cols.len();
    let mut wide = vec![0_u32; (last - first) * width];
    for (line, out) in (first..last).zip(wide.chunks_exact_mut(width)) {
        let source = &frame.px[line * frame.w..(line + 1) * frame.w];
        for (mix, px) in cols.iter().zip(out) {
            *px = blend(
                &source[mix.start..mix.start + mix.weights.len()],
                &mix.weights,
            );
        }
    }
    // A whole line at a time, so that the compiler can do several pixels at
    // once.
    let mut sums = vec![(0, 0); width];
    for (mix, line) in rows.iter().zip(lines.chunks_mut(stride)) {
        sums.fill((HALVES, HALF));
        let sources = wide[(mix.start - first) * width..].chunks_exact(width);
        for (source, weight) in sources.zip(&mix.weights) {
            for (sum, p) in sums.iter_mut().zip(source) {
                add(sum, *p, *weight);
            }
        }
        for (px, sum) in line[left..left + width].iter_mut().zip(&sums) {
            *px = whole(*sum);
        }
    }
}

const HALF: u32 = ONE / 2;
const HALVES: u32 = HALF << 16 | HALF;

/// Red and blue share the first number, 16 bits apart: with weights that add
/// up to `ONE` neither reaches the other.
const fn add(sum: &mut (u32, u32), p: u32, weight: u32) {
    sum.0 += (p & 0x00FF_00FF) * weight;
    sum.1 += (p >> 8 & 0xFF) * weight;
}

const fn whole((red_blue, green): (u32, u32)) -> u32 {
    red_blue >> 8 & 0x00FF_00FF | green & 0xFF00
}

fn blend(pixels: &[u32], weights: &[u32]) -> u32 {
    let mut sum = (HALVES, HALF);
    for (p, w) in pixels.iter().zip(weights) {
        add(&mut sum, *p, *w);
    }
    whole(sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(frame: (usize, usize), window: (usize, usize)) -> Place {
        Place::fit(frame, room(window)).unwrap()
    }

    fn room((w, h): (usize, usize)) -> Rect {
        Rect { x: 0, y: 0, w, h }
    }

    #[test]
    fn the_picture_is_centred_in_shape() {
        let p = place((1920, 1080), (1920, 1080));
        assert_eq!((p.at.x, p.at.y, p.at.w, p.at.h), (0, 0, 1920, 1080));
        let p = place((1920, 1080), (1000, 1000));
        assert_eq!((p.at.x, p.at.y, p.at.w, p.at.h), (0, 218, 1000, 563));
        let p = place((1920, 1080), (3000, 1080));
        assert_eq!((p.at.x, p.at.y, p.at.w, p.at.h), (540, 0, 1920, 1080));
        assert_eq!(Place::fit((0, 0), room((10, 10))), None);
        assert_eq!(Place::fit((10, 10), room((0, 5))), None);
        let part = Rect {
            x: 100,
            y: 40,
            w: 960,
            h: 600,
        };
        let p = Place::fit((1920, 1080), part).unwrap();
        assert_eq!((p.at.x, p.at.y, p.at.w, p.at.h), (100, 70, 960, 540));
        assert_eq!(p.to_board(100.0, 70.0), (0, 0, false));
        assert_eq!(p.to_board(1060.0, 70.0), (1919, 0, true));
    }

    #[test]
    fn positions_reach_every_board_pixel() {
        let p = place((1920, 1080), (960, 600)); // half size, 30 lines above
        assert_eq!(p.to_board(0.0, 30.0), (0, 0, false));
        assert_eq!(p.to_board(959.9, 569.9), (1919, 1079, false));
        assert_eq!(p.to_board(480.0, 300.0), (960, 540, false));
        assert_eq!(p.to_board(-5.0, 10.0), (0, 0, true));
        assert_eq!(p.to_board(2000.0, 599.0), (1919, 1079, true));
    }

    fn picture(w: usize, h: usize, f: impl Fn(usize, usize) -> u32) -> Frame {
        let mut frame = Frame {
            w,
            h,
            px: (0..w * h).map(|i| f(i % w, i / w)).collect(),
            dirty: None,
        };
        frame.touch_all();
        frame
    }

    fn draw(frame: &Frame, window: (usize, usize)) -> Vec<u32> {
        let p = place((frame.w, frame.h), window);
        let mut canvas = vec![0; window.0 * window.1];
        Scaler::new(p).draw(frame, frame.dirty.unwrap(), p, &mut canvas, window.0);
        canvas
    }

    #[test]
    fn the_same_size_is_exact_and_flat_colours_stay() {
        let noise =
            |x: usize, y: usize| u32::try_from((x * 7919 + y * 104_729) & 0x00FF_FFFF).unwrap();
        let frame = picture(37, 23, noise);
        assert_eq!(draw(&frame, (37, 23)), frame.px);
        let flat = picture(1920, 1080, |_, _| 0x00FE_8001);
        for window in [(1366, 768), (700, 394), (2560, 1440)] {
            let canvas = draw(&flat, window);
            let shown = canvas.iter().filter(|p| **p == 0x00FE_8001).count();
            assert!(canvas.iter().all(|p| *p == 0x00FE_8001 || *p == 0));
            assert!(shown >= window.0 * (window.1 - 1));
        }
    }

    #[test]
    fn a_thin_line_survives_shrinking() {
        let frame = picture(300, 300, |x, _| if x == 151 { 0x00FF_FFFF } else { 0 });
        let canvas = draw(&frame, (100, 100));
        assert!(canvas[..100].iter().any(|p| p & 0xFF > 60));
    }

    #[test]
    fn drawing_the_change_equals_drawing_everything() {
        for window in [(411, 300), (1111, 700)] {
            let mut frame = picture(640, 360, |x, y| u32::try_from(x * y).unwrap());
            let p = place((640, 360), window);
            let scaler = Scaler::new(p);
            let mut canvas = draw(&frame, window);
            let r = Rect {
                x: 100,
                y: 50,
                w: 33,
                h: 21,
            };
            for y in r.y..r.y + r.h {
                for x in r.x..r.x + r.w {
                    frame.px[y * 640 + x] = 0x00AB_CDEF;
                }
            }
            scaler.draw(&frame, r, p, &mut canvas, window.0);
            assert!(canvas == draw(&frame, window), "{window:?}");
        }
    }
}
