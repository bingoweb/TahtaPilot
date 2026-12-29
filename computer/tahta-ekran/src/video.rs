//! The board's screen as a video: 30 pictures a second for films, lessons
//! with animations and scrolling, where x11vnc sends a few. The mouse and
//! the keyboard keep going through the remote-desktop connection, which
//! rests its own picture meanwhile.

use std::{
    io::{self, Read},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use openh264::{decoder::Decoder, formats::YUVSource as _};

use crate::{
    feed::{End, Source, Words},
    link::{Canvas, lock},
    rfb::bad,
};

pub const WORDS: Words = Words {
    name: "video",
    opening: "Akıcı görüntü açılıyor.",
    lost: "Akıcı görüntü alınamıyor.",
    here: "Bu bilgisayarda akıcı görüntü gösterilemiyor.",
    said: ("ekran-yok", "Tahtanın ekranı bulunamadı."),
};

/// Kilobits a second, tried in this order. The tunnel carries about 1900
/// (measured 2026-12-19), the sound and the files want their share.
const RATES: [u32; 3] = [1200, 700, 400];
/// A picture this late, for this long, asks for the next rate.
const LATE: Duration = Duration::from_millis(1200);
const LATE_FOR: Duration = Duration::from_secs(3);
/// The quickest way here is remembered for one to two of these: the board's
/// clock and this one drift apart, and the network's way may get longer.
const REMEMBERED: Duration = Duration::from_secs(60);
/// A picture that took less waiting than this was here already.
const READY: Duration = Duration::from_millis(2);
/// No picture is here sooner after it was taken.
const WAY: Duration = Duration::from_millis(400);
/// With more pictures ready, one is still shown this often.
const SHOW_EVERY: Duration = Duration::from_millis(100);

/// The size is x11vnc's, so a click means the same place in both pictures.
/// The first picture is blurred for a moment instead of late (`-bufsize`).
const ON_THE_BOARD: &str = r"x=/var/run/lightdm/root/:0
[ -e $x ] || { echo ekran-yok >&2; exit 3; }
exec env DISPLAY=:0 XAUTHORITY=$x ffmpeg -nostdin -hide_banner -loglevel error \
  -f x11grab -draw_mouse 0 -framerate 30 -i :0 \
  -vf scale=1920:1080:flags=bilinear:out_color_matrix=bt709:out_range=tv,format=yuv420p \
  -c:v libx264 -preset veryfast -tune zerolatency -threads 4 -g 600 \
  -crf 23 -maxrate RATEk -bufsize BUFFERk \
  -f flv -flvflags no_duration_filesize -flush_packets 1 -";

/// The board's script and the recordings have this size.
pub const SIZE: (u16, u16) = (1920, 1080);

/// When the user had enough. The stream ends once it has shown that moment.
pub type Stop = Arc<Mutex<Option<Instant>>>;

pub struct Video {
    canvas: Canvas,
    /// Draws the window again.
    changed: Box<dyn Fn() + Send>,
    rate: usize,
    stop: Stop,
}

impl Video {
    pub fn new(canvas: Canvas, changed: Box<dyn Fn() + Send>) -> Self {
        Self {
            canvas,
            changed,
            rate: 0,
            stop: Stop::default(),
        }
    }

    pub fn until(self, stop: Stop) -> Self {
        Self { stop, ..self }
    }

    /// Kilobits a second.
    pub const fn rate(&self) -> u32 {
        RATES[self.rate]
    }
}

impl Source for Video {
    fn script(&self) -> String {
        let rate = self.rate();
        ON_THE_BOARD
            .replace("RATE", &rate.to_string())
            .replace("BUFFER", &(rate / 3).to_string())
    }

    fn play(&mut self, mut from: &mut dyn Read, started: &dyn Fn()) -> Result<!, End> {
        let wrong = |e: openh264::Error| End::Here(e.to_string());
        let mut decoder = Decoder::new().map_err(wrong)?;
        let mut flv = Flv::open(&mut from)?;
        let mut late = Late::default();
        let mut picture = Vec::new();
        let mut first = true;
        let mut quickest = None;
        let mut pace = Pace::default();
        loop {
            let asked = Instant::now();
            let (time, nals) = flv.next(&mut from)?;
            let arrived = Instant::now();
            let yuv = decoder.decode(&nals).map_err(wrong)?;
            // Every picture has to be decoded, but a busy computer catches
            // up by showing only some of them.
            if let Some(yuv) = yuv
                && pace.shows(arrived - asked, arrived)
            {
                let size = yuv.dimensions();
                to_rgb(
                    (yuv.y(), yuv.u(), yuv.v()),
                    yuv.strides(),
                    size,
                    &mut picture,
                );
                if std::mem::take(&mut first) {
                    started();
                }
                if self.canvas.show(size, &picture) {
                    (self.changed)();
                }
            }
            let quickest = quickest.get_or_insert((time, arrived));
            if sooner(*quickest, (time, arrived)) {
                *quickest = (time, arrived);
            }
            let stop = *lock(&self.stop);
            if stop.is_some_and(|stop| covers(*quickest, time, stop)) {
                return Err(End::Done);
            }
            if stop.is_none() && late.lasts(time, arrived) && self.rate + 1 < RATES.len() {
                self.rate += 1;
                return Err(End::Slow);
            }
        }
    }
}

/// The way here of the second picture was shorter than that of the first.
fn sooner(one: (Duration, Instant), two: (Duration, Instant)) -> bool {
    two.1.saturating_duration_since(one.1) < two.0.saturating_sub(one.0)
}

/// Whether the picture taken at `time` is not older than `stop`, by the one
/// that came the quickest way; `WAY` is for that way itself.
fn covers((taken, arrived): (Duration, Instant), time: Duration, stop: Instant) -> bool {
    time.saturating_sub(taken) >= (stop + WAY).saturating_duration_since(arrived)
}

/// Leaves out pictures while more of them wait here already.
#[derive(Default)]
struct Pace {
    shown: Option<Instant>,
}

impl Pace {
    fn shows(&mut self, waited: Duration, now: Instant) -> bool {
        let shows = waited >= READY || self.shown.is_none_or(|at| now - at >= SHOW_EVERY);
        if shows {
            self.shown = Some(now);
        }
        shows
    }
}

/// How far the pictures fall behind the time they were taken at.
#[derive(Default)]
struct Late {
    begun: Option<Instant>,
    /// When the remembering began, the quickest way since, and the one of
    /// the time before.
    best: Option<(Instant, Duration, Duration)>,
    /// Too late since then.
    since: Option<Instant>,
}

impl Late {
    fn lasts(&mut self, taken: Duration, now: Instant) -> bool {
        // An hour, so that the difference never falls below zero.
        let begun = *self.begun.get_or_insert(now);
        let way = (now - begun + Duration::from_hours(1)).saturating_sub(taken);
        let (from, best, before) = match self.best {
            None => (now, way, way),
            Some((from, best, _)) if now - from >= REMEMBERED => (now, way, best),
            Some((from, best, before)) => (from, best.min(way), before),
        };
        self.best = Some((from, best, before));
        let late = way.saturating_sub(best.min(before)) >= LATE;
        self.since = late.then(|| self.since.unwrap_or(now));
        self.since.is_some_and(|since| now - since > LATE_FOR)
    }
}

/// Threads that turn a picture into the window's colours.
const BANDS: usize = 4;
/// What stands in front of every part of a bare H.264 stream.
const START: [u8; 4] = [0, 0, 0, 1];

/// Reads H.264 pictures with their times out of an FLV stream. Unlike a bare
/// H.264 stream it says where a picture ends, so none waits for the next.
struct Flv {
    /// The stream's parameters, which the decoder wants in front of the
    /// first picture.
    head: Vec<u8>,
}

impl Flv {
    fn open(from: &mut impl Read) -> io::Result<Self> {
        let mut head = [0; 13];
        from.read_exact(&mut head)?;
        if !head.starts_with(b"FLV") {
            return Err(bad("not an FLV stream"));
        }
        Ok(Self { head: Vec::new() })
    }

    /// The next picture and when it was taken.
    fn next(&mut self, from: &mut impl Read) -> io::Result<(Duration, Vec<u8>)> {
        loop {
            let mut tag = [0; 11];
            from.read_exact(&mut tag)?;
            let [kind, a, b, c, t1, t2, t3, t0, ..] = tag;
            // The size of the tag comes once more behind it.
            let mut body = vec![0; u32::from_be_bytes([0, a, b, c]) as usize + 4];
            from.read_exact(&mut body)?;
            body.truncate(body.len() - 4);
            if kind != 9 {
                continue;
            }
            let (Some(what), Some(data)) = (body.get(1), body.get(5..)) else {
                return Err(bad("a short video tag"));
            };
            match what {
                0 => self.head = parameters(data).ok_or_else(|| bad("wrong parameters"))?,
                1 => {
                    let time = u32::from_be_bytes([t0, t1, t2, t3]);
                    let mut nals = std::mem::take(&mut self.head);
                    let mut rest = data;
                    while !rest.is_empty() {
                        let nal = sized(&mut rest, 4).ok_or_else(|| bad("a short picture"))?;
                        nals.extend(START);
                        nals.extend(nal);
                    }
                    return Ok((Duration::from_millis(time.into()), nals));
                }
                _ => {}
            }
        }
    }
}

/// Takes a piece with its size, `bytes` long, in front of it.
fn sized<'a>(from: &mut &'a [u8], bytes: usize) -> Option<&'a [u8]> {
    let (size, rest) = from.split_at_checked(bytes)?;
    let size = size.iter().fold(0, |n, b| n << 8 | usize::from(*b));
    let (piece, rest) = rest.split_at_checked(size)?;
    *from = rest;
    Some(piece)
}

/// The parameter sets in an `avcC` record (ISO/IEC 14496-15).
fn parameters(record: &[u8]) -> Option<Vec<u8>> {
    // Sizes in front of the pictures' parts are four bytes long.
    if record.get(4)? & 3 != 3 {
        return None;
    }
    let mut all = Vec::new();
    let mut rest = record.get(5..)?;
    for mask in [0x1f, 0xff] {
        let (count, after) = rest.split_first()?;
        rest = after;
        for _ in 0..count & mask {
            all.extend(START);
            all.extend(sized(&mut rest, 2)?);
        }
    }
    Some(all)
}

/// BT.709 with video levels, as the board's ffmpeg is told to make it.
fn to_rgb(
    (y, u, v): (&[u8], &[u8], &[u8]),
    (y_line, u_line, v_line): (usize, usize, usize),
    (w, h): (usize, usize),
    to: &mut Vec<u32>,
) {
    to.resize(w * h, 0);
    if to.is_empty() {
        return;
    }
    // Two lines share their colours, so a band has an even number of them.
    let band = h.div_ceil(2 * BANDS) * 2;
    thread::scope(|s| {
        for (i, lines) in to.chunks_mut(band * w).enumerate() {
            s.spawn(move || {
                let mut colour = vec![(0, 0, 0); w];
                for (row, line) in (i * band..).zip(lines.chunks_exact_mut(w)) {
                    if row % 2 == 0 {
                        let u = &u[row / 2 * u_line..][..w.div_ceil(2)];
                        let v = &v[row / 2 * v_line..][..w.div_ceil(2)];
                        for (two, (u, v)) in colour.chunks_mut(2).zip(u.iter().zip(v)) {
                            let (u, v) = (i32::from(*u) - 128, i32::from(*v) - 128);
                            two.fill((117_489 * v, -13_975 * u - 34_925 * v, 138_438 * u));
                        }
                    }
                    let y = &y[row * y_line..][..w];
                    for ((px, y), (r, g, b)) in line.iter_mut().zip(y).zip(&colour) {
                        let y = 76_309 * (i32::from(*y) - 16) + (1 << 15);
                        *px = byte(y + r) << 16 | byte(y + g) << 8 | byte(y + b);
                    }
                }
            });
        }
    });
}

/// The whole part of a number with 16 bits behind the point.
fn byte(n: i32) -> u32 {
    (n >> 16).clamp(0, 255).cast_unsigned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(kind: u8, time: u32, body: &[u8]) -> Vec<u8> {
        let size = u32::try_from(body.len()).unwrap().to_be_bytes();
        let t = time.to_be_bytes();
        let mut tag = vec![kind, size[1], size[2], size[3], t[1], t[2], t[3], t[0]];
        tag.extend([0; 3]);
        tag.extend(body);
        tag.extend([0; 4]);
        tag
    }

    #[test]
    fn pictures_come_out_with_their_parameters_once() {
        let mut all = b"FLV\x01\x01\0\0\0\x09\0\0\0\0".to_vec();
        all.extend(tag(18, 0, b"onMetaData"));
        let record = [1, 100, 0, 40, 0xff, 0xe1, 0, 2, 7, 70, 1, 0, 1, 8];
        all.extend(tag(9, 0, &[&[0x17, 0, 0, 0, 0][..], &record].concat()));
        let two = [0x17, 1, 0, 0, 0, 0, 0, 0, 1, 5, 0, 0, 0, 2, 6, 6];
        all.extend(tag(9, 40, &two));
        // Past the 24 bits of the time.
        all.extend(tag(9, 0x0100_0000, &[0x27, 1, 0, 0, 0, 0, 0, 0, 1, 9]));
        let mut from = &all[..];
        let mut flv = Flv::open(&mut from).unwrap();
        let (time, nals) = flv.next(&mut from).unwrap();
        assert_eq!(time, Duration::from_millis(40));
        let head = [0, 0, 0, 1, 7, 70, 0, 0, 0, 1, 8];
        assert_eq!(
            nals,
            [&head[..], &[0, 0, 0, 1, 5, 0, 0, 0, 1, 6, 6]].concat()
        );
        let (time, nals) = flv.next(&mut from).unwrap();
        assert_eq!((time.as_millis(), nals), (0x0100_0000, vec![0, 0, 0, 1, 9]));
        assert!(flv.next(&mut from).is_err());
        // A part longer than its picture.
        let mut wrong = &tag(9, 0, &[0x27, 1, 0, 0, 0, 0, 0, 0, 9, 9])[..];
        assert!(flv.next(&mut wrong).is_err());
    }

    #[test]
    fn colours_come_back_as_they_were() {
        let one = |y, u, v| {
            let mut px = Vec::new();
            to_rgb((&[y; 3], &[u; 2], &[v; 2]), (3, 2, 2), (3, 1), &mut px);
            px
        };
        assert_eq!(one(16, 128, 128), [0; 3]);
        assert_eq!(one(235, 128, 128), [0x00FF_FFFF; 3]);
        assert_eq!(one(126, 128, 128), [0x0080_8080; 3]);
        // Pure red, green and blue.
        assert_eq!(one(63, 102, 240)[0] >> 16, 0xFF);
        assert_eq!(one(173, 42, 26)[0] >> 8 & 0xFF, 0xFF);
        assert_eq!(one(32, 240, 118)[0] & 0xFF, 0xFF);
    }

    #[test]
    fn the_end_waits_for_what_is_on_its_way() {
        let begun = Instant::now();
        let ms = Duration::from_millis;
        let stop = begun + ms(5000);
        assert!(!covers((ms(300), begun), ms(5600), stop));
        assert!(covers((ms(300), begun), ms(5700), stop));
        // Asked for before the first picture.
        assert!(covers((ms(300), begun + ms(6000)), ms(300), stop));
        // The first picture is a large one and takes longer than the next.
        let first = (ms(0), begun + ms(900));
        assert!(sooner(first, (ms(1000), begun + ms(1200))));
        assert!(!sooner(first, (ms(1000), begun + ms(2000))));
    }

    #[test]
    fn only_a_lasting_delay_asks_for_less() {
        let begun = Instant::now();
        let ms = Duration::from_millis;
        let mut late = Late::default();
        let mut at = |taken, arrived| late.lasts(ms(taken), begun + ms(arrived));
        assert!(!at(0, 0));
        assert!(!at(1000, 1000));
        // A stall that is made up for.
        assert!(!at(1100, 4000));
        assert!(!at(4100, 4200));
        // Falling behind for good.
        for n in 0..4 {
            assert!(!at(5000 + n * 500, 7000 + n * 900), "{n}");
        }
        assert!(at(7000, 10_100));
    }

    #[test]
    fn clocks_that_drift_apart_are_not_a_delay() {
        let begun = Instant::now();
        let mut late = Late::default();
        // Two hours, and the board's clock loses 2 seconds in them.
        for second in 0..7200 {
            let taken = Duration::from_millis(second * 1000 - second * 2000 / 7200);
            let now = begun + Duration::from_secs(second);
            assert!(!late.lasts(taken, now), "{second}");
        }
    }

    #[test]
    fn pictures_are_left_out_only_while_more_wait_here() {
        let begun = Instant::now();
        let ms = Duration::from_millis;
        let mut pace = Pace::default();
        let mut shows = |waited, at| pace.shows(ms(waited), begun + ms(at));
        assert!(shows(0, 0));
        // However late it is, one that had to be waited for is the newest.
        assert!(shows(33, 33) && shows(33, 66));
        assert!(!shows(0, 82) && !shows(0, 98) && !shows(1, 150));
        assert!(shows(1, 166) && !shows(0, 180) && shows(5, 200));
    }
}
