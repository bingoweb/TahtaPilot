//! The RFB 3.8 client side (RFC 6143) as far as the board's x11vnc uses it:
//! no password (SSH is the lock), Tight with JPEG, `CopyRect`, Raw, and the
//! cursor, resize and last-rectangle pseudo-encodings.

use std::io::{self, Read, Write};

use crate::tight;

/// No board is larger; a bigger size means the stream is out of step.
const MAX_SIDE: usize = 8192;
const MAX_TEXT: usize = 1 << 20;

const RAW: i32 = 0;
const COPY_RECT: i32 = 1;
const TIGHT: i32 = 7;
const DESKTOP_SIZE: i32 = -223;
const LAST_RECT: i32 = -224;
const CURSOR: i32 = -239;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Rect {
    pub fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Self {
            x,
            y,
            w: (self.x + self.w).max(other.x + other.w) - x,
            h: (self.y + self.h).max(other.y + other.h) - y,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cursor {
    pub w: usize,
    pub h: usize,
    pub hot_x: usize,
    pub hot_y: usize,
    /// Straight (not premultiplied) RGBA.
    pub rgba: Vec<u8>,
}

/// Where decoded updates go. Pixels are `0x00RRGGBB`.
pub trait Screen {
    fn resize(&mut self, w: usize, h: usize);
    /// `pixels` holds exactly `r.w * r.h` values, inside the screen.
    fn draw(&mut self, r: Rect, pixels: &[u32]);
    /// Both rectangles lie inside the screen and may overlap.
    fn copy(&mut self, to: Rect, from_x: usize, from_y: usize);
    fn cursor(&mut self, cursor: Cursor);
    fn clipboard(&mut self, latin1: &[u8]);
}

/// What the viewer sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    /// Ask for the changes since the last update, or for everything.
    Request {
        changes_only: bool,
        w: usize,
        h: usize,
    },
    Key {
        down: bool,
        sym: u32,
    },
    Pointer {
        buttons: u8,
        x: u16,
        y: u16,
    },
    Clipboard(Vec<u8>),
    /// Nothing more is sent: the connection closes from this side.
    End,
}

impl Out {
    pub fn encode(&self, to: &mut Vec<u8>) {
        match self {
            Self::Request { changes_only, w, h } => {
                to.extend([3, u8::from(*changes_only), 0, 0, 0, 0]);
                to.extend(side(*w).to_be_bytes());
                to.extend(side(*h).to_be_bytes());
            }
            Self::Key { down, sym } => {
                to.extend([4, u8::from(*down), 0, 0]);
                to.extend(sym.to_be_bytes());
            }
            Self::Pointer { buttons, x, y } => {
                to.extend([5, *buttons]);
                to.extend(x.to_be_bytes());
                to.extend(y.to_be_bytes());
            }
            Self::Clipboard(latin1) => {
                let text = &latin1[..latin1.len().min(MAX_TEXT)];
                to.extend([6, 0, 0, 0]);
                to.extend(u32::try_from(text.len()).unwrap_or(0).to_be_bytes());
                to.extend(text);
            }
            Self::End => {}
        }
    }
}

fn side(n: usize) -> u16 {
    u16::try_from(n).unwrap_or(u16::MAX)
}

pub fn bad(what: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.into())
}

pub fn bytes<const N: usize>(from: &mut impl Read) -> io::Result<[u8; N]> {
    let mut b = [0; N];
    from.read_exact(&mut b)?;
    Ok(b)
}

fn be16(from: &mut impl Read) -> io::Result<usize> {
    Ok(usize::from(u16::from_be_bytes(bytes(from)?)))
}

fn be32(from: &mut impl Read) -> io::Result<u32> {
    Ok(u32::from_be_bytes(bytes(from)?))
}

fn take(from: &mut impl Read, n: usize) -> io::Result<Vec<u8>> {
    let mut b = vec![0; n];
    from.read_exact(&mut b)?;
    Ok(b)
}

fn size(w: usize, h: usize) -> io::Result<(usize, usize)> {
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(bad(format!("screen size {w}x{h}")));
    }
    Ok((w, h))
}

/// The server's reason text after a refusal.
fn refusal(from: &mut impl Read) -> io::Error {
    let reason = be32(from)
        .ok()
        .and_then(|n| take(from, usize::try_from(n).ok()?.min(4096)).ok())
        .unwrap_or_default();
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        String::from_utf8_lossy(&reason).into_owned(),
    )
}

/// Opens the session and returns the screen's size.
pub fn handshake(
    from: &mut impl Read,
    to: &mut impl Write,
    jpeg_quality: i32,
) -> io::Result<(usize, usize)> {
    let version: [u8; 12] = bytes(from)?;
    if !version.starts_with(b"RFB 003.") {
        return Err(bad("not an RFB server"));
    }
    to.write_all(b"RFB 003.008\n")?;
    to.flush()?;
    let [n] = bytes(from)?;
    if n == 0 {
        return Err(refusal(from));
    }
    if !take(from, usize::from(n))?.contains(&1) {
        return Err(bad("the server wants a password"));
    }
    // Security type None, answered by the result; then ClientInit, shared.
    to.write_all(&[1])?;
    to.flush()?;
    if be32(from)? != 0 {
        return Err(refusal(from));
    }
    to.write_all(&[1])?;
    to.flush()?;
    let (w, h) = (be16(from)?, be16(from)?);
    let (w, h) = size(w, h)?;
    let _pixel_format: [u8; 16] = bytes(from)?;
    let name = be32(from)?;
    if name > 4096 {
        return Err(bad("desktop name too long"));
    }
    take(from, name as usize)?;

    // 32 bits, depth 24, little endian, true colour, 8 bits each, R at 16.
    let mut m = vec![0, 0, 0, 0];
    m.extend([32, 24, 0, 1, 0, 255, 0, 255, 0, 255, 16, 8, 0, 0, 0, 0]);
    let encodings = [
        TIGHT,
        COPY_RECT,
        RAW,
        CURSOR,
        DESKTOP_SIZE,
        LAST_RECT,
        // Tight's JPEG quality 0–9 and zlib level 0–9 (6: the board's
        // processor is not the bottleneck, the tunnel is).
        -32 + jpeg_quality.clamp(0, 9),
        -256 + 6,
    ];
    m.extend([2, 0]);
    m.extend(side(encodings.len()).to_be_bytes());
    for e in encodings {
        m.extend(e.to_be_bytes());
    }
    to.write_all(&m)?;
    to.flush()?;
    Ok((w, h))
}

/// Reads the server's messages and draws them.
pub struct Reader<R> {
    from: R,
    w: usize,
    h: usize,
    tight: tight::Decoder,
    pixels: Vec<u32>,
}

impl<R: Read> Reader<R> {
    pub fn new(from: R, w: usize, h: usize) -> Self {
        Self {
            from,
            w,
            h,
            tight: tight::Decoder::new(),
            pixels: Vec::new(),
        }
    }

    pub const fn size(&self) -> (usize, usize) {
        (self.w, self.h)
    }

    /// Reads one message. Returns whether it was a screen update, after
    /// which the server waits for the next request.
    pub fn message(&mut self, screen: &mut impl Screen) -> io::Result<bool> {
        match bytes(&mut self.from)? {
            [0] => {
                self.update(screen)?;
                return Ok(true);
            }
            // Colour map entries: never with true colour, but skippable.
            [1] => {
                let _: [u8; 3] = bytes(&mut self.from)?;
                let n = be16(&mut self.from)?;
                take(&mut self.from, n * 6)?;
            }
            // Bell.
            [2] => {}
            [3] => {
                let _: [u8; 3] = bytes(&mut self.from)?;
                let n = be32(&mut self.from)? as usize;
                if n > MAX_TEXT {
                    return Err(bad("clipboard text too long"));
                }
                let text = take(&mut self.from, n)?;
                screen.clipboard(&text);
            }
            [other] => return Err(bad(format!("server message {other}"))),
        }
        Ok(false)
    }

    fn update(&mut self, screen: &mut impl Screen) -> io::Result<()> {
        let _: [u8; 1] = bytes(&mut self.from)?;
        let count = be16(&mut self.from)?;
        // 0xFFFF: the server did not count; a LastRect ends the update.
        let mut left = (count != 0xFFFF).then_some(count);
        while left != Some(0) {
            let x = be16(&mut self.from)?;
            let y = be16(&mut self.from)?;
            let w = be16(&mut self.from)?;
            let h = be16(&mut self.from)?;
            let encoding = i32::from_be_bytes(bytes(&mut self.from)?);
            let r = Rect { x, y, w, h };
            match encoding {
                LAST_RECT => break,
                DESKTOP_SIZE => {
                    (self.w, self.h) = size(w, h)?;
                    screen.resize(w, h);
                }
                CURSOR => screen.cursor(self.cursor(r)?),
                _ => self.draw(encoding, r, screen)?,
            }
            if let Some(n) = &mut left {
                *n -= 1;
            }
        }
        Ok(())
    }

    fn draw(&mut self, encoding: i32, r: Rect, screen: &mut impl Screen) -> io::Result<()> {
        self.inside(r)?;
        match encoding {
            COPY_RECT => {
                let from_x = be16(&mut self.from)?;
                let from_y = be16(&mut self.from)?;
                self.inside(Rect {
                    x: from_x,
                    y: from_y,
                    ..r
                })?;
                screen.copy(r, from_x, from_y);
            }
            RAW => {
                let raw = take(&mut self.from, r.w * r.h * 4)?;
                self.pixels.clear();
                self.pixels.extend(
                    raw.as_chunks::<4>()
                        .0
                        .iter()
                        .map(|p| u32::from_le_bytes(*p) & 0x00FF_FFFF),
                );
                screen.draw(r, &self.pixels);
            }
            TIGHT if r.w == 0 || r.h == 0 => return Err(bad("empty Tight rectangle")),
            TIGHT => {
                self.pixels.clear();
                self.pixels.resize(r.w * r.h, 0);
                self.tight
                    .decode(&mut self.from, r.w, r.h, &mut self.pixels)?;
                screen.draw(r, &self.pixels);
            }
            other => return Err(bad(format!("encoding {other}"))),
        }
        Ok(())
    }

    fn inside(&self, r: Rect) -> io::Result<()> {
        if r.x + r.w > self.w || r.y + r.h > self.h {
            return Err(bad("rectangle outside the screen"));
        }
        Ok(())
    }

    /// The cursor's picture and its one-bit mask; x and y are its hot spot.
    fn cursor(&mut self, r: Rect) -> io::Result<Cursor> {
        if r.w > 256 || r.h > 256 {
            return Err(bad("cursor too large"));
        }
        let pixels = take(&mut self.from, r.w * r.h * 4)?;
        let stride = r.w.div_ceil(8);
        let mask = take(&mut self.from, stride * r.h)?;
        let mut rgba = Vec::with_capacity(pixels.len());
        for (i, [blue, green, red, _]) in pixels.as_chunks::<4>().0.iter().enumerate() {
            let (col, row) = (i % r.w, i / r.w);
            let shown = mask[row * stride + col / 8] & (0x80 >> (col % 8)) != 0;
            rgba.extend([*red, *green, *blue, if shown { 255 } else { 0 }]);
        }
        Ok(Cursor {
            w: r.w,
            h: r.h,
            hot_x: r.x,
            hot_y: r.y,
            rgba,
        })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A screen in memory that remembers what it was told.
    #[derive(Default)]
    pub struct Memory {
        pub w: usize,
        pub h: usize,
        pub px: Vec<u32>,
        pub cursors: Vec<Cursor>,
        pub texts: Vec<Vec<u8>>,
    }

    impl Screen for Memory {
        fn resize(&mut self, w: usize, h: usize) {
            (self.w, self.h) = (w, h);
            self.px = vec![0; w * h];
        }
        fn draw(&mut self, r: Rect, pixels: &[u32]) {
            for (row, line) in pixels.chunks_exact(r.w).enumerate() {
                let at = (r.y + row) * self.w + r.x;
                self.px[at..at + r.w].copy_from_slice(line);
            }
        }
        fn copy(&mut self, to: Rect, from_x: usize, from_y: usize) {
            let old = self.px.clone();
            for row in 0..to.h {
                let a = (from_y + row) * self.w + from_x;
                let b = (to.y + row) * self.w + to.x;
                self.px[b..b + to.w].copy_from_slice(&old[a..a + to.w]);
            }
        }
        fn cursor(&mut self, cursor: Cursor) {
            self.cursors.push(cursor);
        }
        fn clipboard(&mut self, latin1: &[u8]) {
            self.texts.push(latin1.to_vec());
        }
    }

    pub fn rect(x: u16, y: u16, w: u16, h: u16, encoding: i32) -> Vec<u8> {
        let mut b = Vec::new();
        for n in [x, y, w, h] {
            b.extend(n.to_be_bytes());
        }
        b.extend(encoding.to_be_bytes());
        b
    }

    fn run(stream: &[u8], w: usize, h: usize) -> io::Result<Memory> {
        let mut screen = Memory::default();
        screen.resize(w, h);
        let mut r = Reader::new(stream, w, h);
        loop {
            match r.message(&mut screen) {
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(screen),
                Err(e) => return Err(e),
            }
        }
    }

    #[test]
    fn opens_a_session() {
        let mut server = b"RFB 003.008\n".to_vec();
        server.extend([2, 2, 1]); // VNC password or none
        server.extend([0, 0, 0, 0]);
        server.extend([7, 128, 4, 56]); // 1920x1080
        server.extend([0; 16]);
        server.extend([0, 0, 0, 4]);
        server.extend(b"etap");
        let mut sent = Vec::new();
        let size = handshake(&mut server.as_slice(), &mut sent, 6).unwrap();
        assert_eq!(size, (1920, 1080));
        assert!(sent.starts_with(b"RFB 003.008\n\x01\x01\x00\x00\x00\x00\x20\x18\x00\x01"));
        // SetEncodings: eight, the first is Tight, JPEG quality 6 is -26.
        let encodings = &sent[12 + 2 + 20..];
        assert_eq!(encodings[..8], [2, 0, 0, 8, 0, 0, 0, 7]);
        assert!(
            encodings
                .windows(4)
                .any(|w| w == (-26_i32).to_be_bytes().as_slice())
        );
    }

    #[test]
    fn refusals_carry_the_reason() {
        let mut server = b"RFB 003.008\n\x00\x00\x00\x00\x04".to_vec();
        server.extend(b"busy");
        let e = handshake(&mut server.as_slice(), &mut Vec::new(), 6).unwrap_err();
        assert_eq!(e.to_string(), "busy");
        let mut locked = b"RFB 003.008\n".to_vec();
        locked.extend([1, 2]);
        assert!(handshake(&mut locked.as_slice(), &mut Vec::new(), 6).is_err());
    }

    #[test]
    fn raw_copy_and_resize() {
        let mut s = vec![0, 0, 0, 2];
        s.extend(rect(0, 0, 2, 1, RAW));
        s.extend([0x33, 0x22, 0x11, 0xFF, 0x66, 0x55, 0x44, 0xFF]);
        s.extend(rect(1, 1, 2, 1, COPY_RECT));
        s.extend([0, 0, 0, 0]);
        let m = run(&s, 3, 2).unwrap();
        assert_eq!(
            m.px,
            [0x0011_2233, 0x0044_5566, 0, 0, 0x0011_2233, 0x0044_5566]
        );

        // A resize, then a rectangle that only fits the new size, ended by
        // LastRect instead of a count.
        let mut s = vec![0, 0, 0xFF, 0xFF];
        s.extend(rect(0, 0, 4, 1, DESKTOP_SIZE));
        s.extend(rect(3, 0, 1, 1, RAW));
        s.extend([3, 2, 1, 0]);
        s.extend(rect(0, 0, 0, 0, LAST_RECT));
        s.extend([2]); // a bell after it: the stream is still in step
        let m = run(&s, 1, 1).unwrap();
        assert_eq!((m.w, m.h), (4, 1));
        assert_eq!(m.px, [0, 0, 0, 0x0001_0203]);
    }

    #[test]
    fn a_rectangle_outside_the_screen_ends_the_session() {
        for (x, y, w, h) in [(1, 0, 2, 1), (0, 1, 1, 2)] {
            let mut s = vec![0, 0, 0, 1];
            s.extend(rect(x, y, w, h, RAW));
            s.extend([0; 8]);
            assert!(run(&s, 2, 2).is_err());
        }
        let mut s = vec![0, 0, 0, 1];
        s.extend(rect(0, 0, 2, 1, COPY_RECT));
        s.extend([0, 1, 0, 0]);
        assert!(run(&s, 2, 2).is_err());
        let mut s = vec![0, 0, 0, 1];
        s.extend(rect(0, 0, 0, 4, DESKTOP_SIZE));
        assert!(run(&s, 2, 2).is_err());
        let mut s = vec![0, 0, 0, 1];
        s.extend(rect(0, 0, 0, 1, TIGHT));
        s.extend([0; 8]);
        assert!(run(&s, 2, 2).is_err());
    }

    #[test]
    fn cursor_and_clipboard() {
        let mut s = vec![0, 0, 0, 1];
        s.extend(rect(1, 0, 2, 1, CURSOR));
        s.extend([1, 2, 3, 0, 4, 5, 6, 0]);
        s.extend([0b1000_0000]);
        s.extend([3, 0, 0, 0, 0, 0, 0, 2]);
        s.extend([0xE7, b'a']);
        let m = run(&s, 2, 1).unwrap();
        assert_eq!(
            m.cursors,
            [Cursor {
                w: 2,
                h: 1,
                hot_x: 1,
                hot_y: 0,
                rgba: vec![3, 2, 1, 255, 6, 5, 4, 0],
            }]
        );
        assert_eq!(m.texts, [vec![0xE7, b'a']]);
    }

    #[test]
    fn messages_to_the_server() {
        let enc = |o: Out| {
            let mut b = Vec::new();
            o.encode(&mut b);
            b
        };
        assert_eq!(
            enc(Out::Request {
                changes_only: true,
                w: 1920,
                h: 1080
            }),
            [3, 1, 0, 0, 0, 0, 7, 128, 4, 56]
        );
        assert_eq!(
            enc(Out::Key {
                down: true,
                sym: 0x2B9
            }),
            [4, 1, 0, 0, 0, 0, 2, 0xB9]
        );
        assert_eq!(
            enc(Out::Pointer {
                buttons: 1,
                x: 258,
                y: 3
            }),
            [5, 1, 1, 2, 0, 3]
        );
        assert_eq!(enc(Out::Clipboard(vec![65])), [6, 0, 0, 0, 0, 0, 0, 1, 65]);
    }
}
