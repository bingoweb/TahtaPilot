//! The RFB 3.8 server side (RFC 6143) of a Windows board's picture (W.4,
//! ADR 0045): what the computer program's client (`computer/tahta-ekran/src/
//! rfb.rs`) speaks with a Pardus board's x11vnc, from this end.
//!
//! It does the least that client needs: no password (the SSH key was the
//! lock and the way here is a pipe, never a port), the one pixel format it
//! announces, Raw and Tight/JPEG rectangles of what changed, desktop size
//! changes, pointer and key events handed on. What looks at the screen and
//! presses keys is a [`Desktop`], so this part runs against a fake in tests.

use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::sync::mpsc;

/// The pseudo-encodings and encodings this server knows of.
const RAW: i32 = 0;
const TIGHT: i32 = 7;
const DESKTOP_SIZE: i32 = -223;
/// `-32..=-23` ask for a JPEG quality of 0..=9.
const QUALITY: std::ops::RangeInclusive<i32> = -32..=-23;
/// How often the desktop's clipboard is looked at for a change.
const CLIPBOARD_EVERY: Duration = Duration::from_millis(500);
/// More separate changes than this go as one box.
const MOST_PIECES: usize = 12;
/// The pause between two looks at a screen that has not changed.
const LOOK_EVERY: Duration = Duration::from_millis(50);
/// A change is looked for in squares of this many pixels.
const TILE: usize = 64;
/// Rectangles smaller than this go as Raw: a JPEG would be bigger.
const SMALL: usize = 1024;
/// How long a client has to get through the handshake.
const HANDSHAKE_WITHIN: Duration = Duration::from_secs(10);
/// A Tight length is 22 bits: a larger JPEG goes as Raw.
const JPEG_LIMIT: usize = 1 << 22;
/// The longest text a client may hand over for the clipboard.
const CUT_TEXT_LIMIT: usize = 1 << 20;

/// What the server looks at and acts on.
pub trait Desktop: Send + 'static {
    /// The screen as `0x00RRGGBB` pixels, row by row, with its width and
    /// height.
    fn grab(&mut self) -> io::Result<Frame>;
    /// The pointer moved to a place of the picture with these buttons down
    /// (bit 0 left, 1 middle, 2 right, 3 and 4 the wheel).
    fn pointer(&mut self, x: u16, y: u16, buttons: u8);
    /// A key (an X11 keysym) went down or up.
    fn key(&mut self, symbol: u32, down: bool);
    /// The text on the desktop's clipboard, if it holds text.
    fn clipboard(&mut self) -> Option<String> {
        None
    }
    /// A number that changes whenever the clipboard does, where the desktop
    /// has one: the text is then read only when it changed.
    fn clipboard_stamp(&mut self) -> Option<u32> {
        None
    }
    /// Puts text on the desktop's clipboard.
    fn set_clipboard(&mut self, _text: &str) {}
}

/// One look at the screen.
pub struct Frame {
    pub w: u16,
    pub h: u16,
    pub pixels: Vec<u32>,
}

/// What a client asked, read apart from what is answered.
enum Event {
    Encodings {
        jpeg: u8,
        tight: bool,
        resize: bool,
    },
    Update {
        incremental: bool,
    },
    Pointer {
        x: u16,
        y: u16,
        buttons: u8,
    },
    Key {
        symbol: u32,
        down: bool,
    },
    /// The client's clipboard text (Latin-1 on the wire).
    CutText(String),
}

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_owned())
}

/// Serves one client until it goes, or the screen cannot be seen.
pub async fn serve<S, D>(stream: S, desktop: D) -> io::Result<()>
where
    S: AsyncRead + AsyncWrite + Send + 'static,
    D: Desktop,
{
    let (mut from, mut to) = tokio::io::split(stream);
    let desktop = Arc::new(Mutex::new(desktop));
    // A client that does not get through the handshake is let go: nobody
    // can hold a picture for nothing. The screen is looked at before the
    // banner goes out, so a screen that cannot be seen (a locked session)
    // never says "ready" to the service that is choosing a helper.
    let first = tokio::time::timeout(HANDSHAKE_WITHIN, async {
        let first = look(&desktop).await?;
        greet(&mut from, &mut to).await?;
        introduce(&mut to, first.w, first.h).await?;
        io::Result::Ok(first)
    })
    .await
    .map_err(|_| bad("the handshake took too long"))??;

    let (tell, events) = mpsc::channel(256);
    let reader = tokio::spawn(read_events(from, tell));
    let ended = run(&mut to, events, &desktop, first).await;
    reader.abort();
    ended
}

/// Runs something on the desktop off the runtime's own thread: a look at the
/// screen takes tens of milliseconds, a key press a few.
async fn with<D, T>(
    desktop: &Arc<Mutex<D>>,
    act: impl FnOnce(&mut D) -> T + Send + 'static,
) -> io::Result<T>
where
    D: Desktop,
    T: Send + 'static,
{
    let desktop = desktop.clone();
    tokio::task::spawn_blocking(move || {
        let mut desktop = desktop
            .lock()
            .map_err(|_| io::Error::other("desktop lock"))?;
        Ok(act(&mut desktop))
    })
    .await
    .map_err(io::Error::other)?
}

async fn look<D: Desktop>(desktop: &Arc<Mutex<D>>) -> io::Result<Frame> {
    with(desktop, Desktop::grab).await?
}

/// The versions, the security and `ClientInit`.
async fn greet<R, W>(from: &mut R, to: &mut W) -> io::Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    to.write_all(b"RFB 003.008\n").await?;
    let mut version = [0u8; 12];
    from.read_exact(&mut version).await?;
    if !version.starts_with(b"RFB 003.") {
        return Err(bad("not an RFB client"));
    }
    // One security type: none.
    to.write_all(&[1, 1]).await?;
    let mut chosen = [0u8; 1];
    from.read_exact(&mut chosen).await?;
    if chosen != [1] {
        return Err(bad("security type"));
    }
    to.write_all(&0u32.to_be_bytes()).await?;
    // ClientInit: shared or not, one server for each client either way.
    let mut shared = [0u8; 1];
    from.read_exact(&mut shared).await?;
    Ok(())
}

/// `ServerInit`: the size, the pixel format, the name.
async fn introduce<W: AsyncWrite + Unpin>(to: &mut W, w: u16, h: u16) -> io::Result<()> {
    let name = b"TahtaPilot Windows";
    let mut init = Vec::new();
    init.extend(w.to_be_bytes());
    init.extend(h.to_be_bytes());
    // 32 bits, depth 24, little endian, true colour, 8 bits each, R at 16.
    init.extend([32, 24, 0, 1, 0, 255, 0, 255, 0, 255, 16, 8, 0, 0, 0, 0]);
    init.extend(u32::try_from(name.len()).unwrap_or(0).to_be_bytes());
    init.extend(name);
    to.write_all(&init).await?;
    to.flush().await
}

/// Reads the client's messages and passes on the ones that matter.
async fn read_events<R: AsyncRead + Unpin>(mut from: R, tell: mpsc::Sender<io::Result<Event>>) {
    loop {
        match read_event(&mut from).await {
            Ok(Some(event)) => {
                if tell.send(Ok(event)).await.is_err() {
                    return;
                }
            }
            Ok(None) => {}
            Err(e) => {
                let _ = tell.send(Err(e)).await;
                return;
            }
        }
    }
}

async fn read_event<R: AsyncRead + Unpin>(from: &mut R) -> io::Result<Option<Event>> {
    let kind = from.read_u8().await?;
    Ok(match kind {
        0 => {
            // SetPixelFormat: the client sends back the one announced.
            let mut message = [0u8; 19];
            from.read_exact(&mut message).await?;
            let format = &message[3..];
            if format[0] != 32 || format[3] != 1 || format[1] != 24 {
                return Err(bad("pixel format"));
            }
            None
        }
        2 => {
            from.read_u8().await?;
            let count = from.read_u16().await?;
            let (mut jpeg, mut tight, mut resize) = (6u8, false, false);
            for _ in 0..count {
                let code = from.read_i32().await?;
                if QUALITY.contains(&code) {
                    jpeg = u8::try_from(code - QUALITY.start()).unwrap_or(6);
                }
                tight |= code == TIGHT;
                resize |= code == DESKTOP_SIZE;
            }
            Some(Event::Encodings {
                jpeg,
                tight,
                resize,
            })
        }
        3 => {
            let mut message = [0u8; 9];
            from.read_exact(&mut message).await?;
            Some(Event::Update {
                incremental: message[0] != 0,
            })
        }
        4 => {
            let mut message = [0u8; 7];
            from.read_exact(&mut message).await?;
            Some(Event::Key {
                down: message[0] != 0,
                symbol: u32::from_be_bytes([message[3], message[4], message[5], message[6]]),
            })
        }
        5 => {
            let mut message = [0u8; 5];
            from.read_exact(&mut message).await?;
            Some(Event::Pointer {
                buttons: message[0],
                x: u16::from_be_bytes([message[1], message[2]]),
                y: u16::from_be_bytes([message[3], message[4]]),
            })
        }
        6 => {
            let mut skip = [0u8; 3];
            from.read_exact(&mut skip).await?;
            let length = from.read_u32().await? as usize;
            if length > CUT_TEXT_LIMIT {
                return Err(bad("clipboard text too long"));
            }
            let mut text = vec![0u8; length];
            from.read_exact(&mut text).await?;
            Some(Event::CutText(
                text.iter().map(|b| char::from(*b)).collect(),
            ))
        }
        _ => return Err(bad("unknown client message")),
    })
}

/// What the client may take, and what it has been given.
struct Session {
    jpeg: u8,
    tight: bool,
    resize: bool,
    /// What the client has on its screen.
    shown: Option<Frame>,
    /// It asked for an update and has not had one.
    waiting: Option<bool>,
}

async fn run<W: AsyncWrite + Unpin, D: Desktop>(
    to: &mut W,
    mut events: mpsc::Receiver<io::Result<Event>>,
    desktop: &Arc<Mutex<D>>,
    first: Frame,
) -> io::Result<()> {
    let mut now = Session {
        jpeg: 6,
        tight: false,
        resize: false,
        shown: None,
        waiting: None,
    };
    let mut seen = Some(first);
    let mut tick = tokio::time::interval(LOOK_EVERY);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // What was on the clipboard when the client came is not news to it.
    let mut known = with(desktop, Desktop::clipboard).await?;
    let mut stamp = with(desktop, Desktop::clipboard_stamp).await?;
    let mut clip = tokio::time::interval(CLIPBOARD_EVERY);
    clip.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            event = events.recv() => match event {
                None => return Ok(()),
                Some(Err(e)) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
                Some(Err(e)) => return Err(e),
                Some(Ok(Event::Encodings { jpeg, tight, resize })) => {
                    (now.jpeg, now.tight, now.resize) = (jpeg, tight, resize);
                }
                Some(Ok(Event::Update { incremental })) => {
                    // A full request outranks an incremental one.
                    now.waiting = Some(now.waiting.unwrap_or(true) && incremental);
                }
                Some(Ok(Event::Pointer { x, y, buttons })) => {
                    with(desktop, move |d| d.pointer(x, y, buttons)).await?;
                }
                Some(Ok(Event::Key { symbol, down })) => {
                    with(desktop, move |d| d.key(symbol, down)).await?;
                }
                Some(Ok(Event::CutText(text))) => {
                    known = Some(text.clone());
                    with(desktop, move |d| d.set_clipboard(&text)).await?;
                }
            },
            _ = clip.tick() => {
                let now_stamp = with(desktop, Desktop::clipboard_stamp).await?;
                if now_stamp.is_some() && now_stamp == stamp {
                    continue;
                }
                stamp = now_stamp;
                let now = with(desktop, Desktop::clipboard).await?;
                if let Some(text) = now.filter(|t| known.as_ref() != Some(t) && !t.is_empty()) {
                    known = Some(text.clone());
                    to.write_all(&cut_text(&text)).await?;
                    to.flush().await?;
                }
            }
            _ = tick.tick(), if now.waiting.is_some() => {
                let frame = match seen.take() {
                    Some(frame) => frame,
                    None => look(desktop).await?,
                };
                if update(to, &mut now, frame).await? {
                    now.waiting = None;
                }
            }
        }
    }
}

/// A `ServerCutText` message: the text as Latin-1, what is not in it a `?`.
fn cut_text(text: &str) -> Vec<u8> {
    let bytes: Vec<u8> = text
        .chars()
        .take(CUT_TEXT_LIMIT)
        .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
        .collect();
    let mut message = vec![3, 0, 0, 0];
    message.extend(u32::try_from(bytes.len()).unwrap_or(0).to_be_bytes());
    message.extend(bytes);
    message
}

/// Sends what changed since the client's last picture, if anything did.
/// True when an answer went out.
async fn update<W: AsyncWrite + Unpin>(
    to: &mut W,
    now: &mut Session,
    frame: Frame,
) -> io::Result<bool> {
    let shown = now.shown.take();
    let full = now.waiting == Some(false) || shown.is_none();
    let (tight, level, resize) = (now.tight, now.jpeg, now.resize);
    // Comparing and packing a picture is work for another thread.
    let (message, frame) = tokio::task::spawn_blocking(move || {
        build(frame, shown.as_ref(), full, (tight, level), resize)
    })
    .await
    .map_err(io::Error::other)??;
    now.shown = Some(frame);
    let Some(message) = message else {
        return Ok(false);
    };
    to.write_all(&message).await?;
    to.flush().await?;
    Ok(true)
}

/// The update message for what changed, and the picture it brings the
/// client to; no message when nothing changed.
fn build(
    frame: Frame,
    shown: Option<&Frame>,
    full: bool,
    (tight, level): (bool, u8),
    resize: bool,
) -> io::Result<(Option<Vec<u8>>, Frame)> {
    let (w, h) = (usize::from(frame.w), usize::from(frame.h));
    let resized = shown.is_some_and(|s| (s.w, s.h) != (frame.w, frame.h));
    let whole = Area {
        left: 0,
        top: 0,
        width: w,
        height: h,
    };
    let areas = if resized || full {
        if resized && !resize {
            return Err(bad("the screen changed size and the client cannot follow"));
        }
        vec![whole]
    } else {
        changed_areas(shown.map_or(&[], |s| &s.pixels), &frame)
    };
    if areas.is_empty() {
        return Ok((None, frame));
    }
    let mut body = Vec::new();
    let mut rects = 0u16;
    if resized {
        let size = Area {
            left: 0,
            top: 0,
            width: w,
            height: h,
        };
        header(&mut body, &size, DESKTOP_SIZE);
        rects += 1;
    }
    for area in &areas {
        let (encoding, data) = encode(&frame, area, tight, level);
        header(&mut body, area, encoding);
        body.extend(data);
        rects += 1;
    }
    let mut message = vec![0, 0];
    message.extend(rects.to_be_bytes());
    message.extend(body);
    Ok((Some(message), frame))
}

/// A rectangle of the picture, in pixels.
#[derive(Debug, PartialEq, Eq)]
struct Area {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

fn header(to: &mut Vec<u8>, area: &Area, encoding: i32) {
    for value in [area.left, area.top, area.width, area.height] {
        to.extend(u16::try_from(value).unwrap_or(u16::MAX).to_be_bytes());
    }
    to.extend(encoding.to_be_bytes());
}

/// Which squares of the screen are not as they were: how many columns and
/// rows of squares there are, and for each whether it changed.
fn dirty_tiles(before: &[u32], now: &Frame) -> (usize, usize, Vec<bool>) {
    let (w, h) = (usize::from(now.w), usize::from(now.h));
    let (columns, rows) = (w.div_ceil(TILE), h.div_ceil(TILE));
    let mut dirty = vec![false; columns * rows];
    for (row, top) in (0..h).step_by(TILE).enumerate() {
        for (column, left) in (0..w).step_by(TILE).enumerate() {
            let (across, down) = (TILE.min(w - left), TILE.min(h - top));
            let same = (top..top + down).all(|line| {
                let at = line * w + left;
                before.get(at..at + across) == now.pixels.get(at..at + across)
            });
            dirty[row * columns + column] = !same;
        }
    }
    (columns, rows, dirty)
}

/// The box round the squares that are not as they were; none when nothing
/// changed.
#[cfg(test)]
fn changed(before: &[u32], now: &Frame) -> Option<Area> {
    let (columns, rows, dirty) = dirty_tiles(before, now);
    bounding(now, columns, rows, &dirty)
}

fn bounding(now: &Frame, columns: usize, rows: usize, dirty: &[bool]) -> Option<Area> {
    let (w, h) = (usize::from(now.w), usize::from(now.h));
    let (mut first, mut last) = ((usize::MAX, usize::MAX), (0, 0));
    for row in 0..rows {
        for column in 0..columns {
            if dirty[row * columns + column] {
                first = (first.0.min(column), first.1.min(row));
                last = (last.0.max(column + 1), last.1.max(row + 1));
            }
        }
    }
    (first.0 != usize::MAX).then(|| Area {
        left: first.0 * TILE,
        top: first.1 * TILE,
        width: (last.0 * TILE).min(w) - first.0 * TILE,
        height: (last.1 * TILE).min(h) - first.1 * TILE,
    })
}

/// The rectangles to send: one round each separate change, so that a cursor
/// at one corner and a clock at the other are not a whole screen of JPEG.
/// Where the pieces are many, or nearly fill their box, one box is cheaper.
fn changed_areas(before: &[u32], now: &Frame) -> Vec<Area> {
    let (w, h) = (usize::from(now.w), usize::from(now.h));
    let (columns, rows, dirty) = dirty_tiles(before, now);
    let Some(all) = bounding(now, columns, rows, &dirty) else {
        return Vec::new();
    };
    // Runs of squares along each row, joined with the same run above.
    let mut areas: Vec<Area> = Vec::new();
    let mut open: Vec<(usize, usize, usize)> = Vec::new();
    let close = |areas: &mut Vec<Area>, (from, to, top): (usize, usize, usize), bottom: usize| {
        areas.push(Area {
            left: from * TILE,
            top: top * TILE,
            width: (to * TILE).min(w) - from * TILE,
            height: (bottom * TILE).min(h) - top * TILE,
        });
    };
    for row in 0..rows {
        let mut next = Vec::new();
        let mut column = 0;
        while column < columns {
            if !dirty[row * columns + column] {
                column += 1;
                continue;
            }
            let from = column;
            while column < columns && dirty[row * columns + column] {
                column += 1;
            }
            match open.iter().position(|o| o.0 == from && o.1 == column) {
                Some(at) => next.push(open.remove(at)),
                None => next.push((from, column, row)),
            }
        }
        for gone in open.drain(..) {
            close(&mut areas, gone, row);
        }
        open = next;
    }
    for gone in open {
        close(&mut areas, gone, rows);
    }
    let pieces: usize = areas.iter().map(|a| a.width * a.height).sum();
    if areas.len() > MOST_PIECES || pieces * 10 >= all.width * all.height * 7 {
        return vec![all];
    }
    areas
}

/// A length as Tight writes it: one to three bytes, seven bits each, the
/// last one eight.
fn compact(length: usize) -> Vec<u8> {
    let part = |shift: u32| u8::try_from((length >> shift) & 0x7F).unwrap_or(0);
    match length {
        0..0x80 => vec![part(0)],
        0x80..0x4000 => vec![part(0) | 0x80, part(7)],
        _ => vec![
            part(0) | 0x80,
            part(7) | 0x80,
            u8::try_from((length >> 14).min(255)).unwrap_or(255),
        ],
    }
}

/// The encoding and bytes of one rectangle.
fn encode(frame: &Frame, area: &Area, tight: bool, level: u8) -> (i32, Vec<u8>) {
    let Area {
        left,
        top,
        width,
        height,
    } = *area;
    let stride = usize::from(frame.w);
    let rows = top..top + height;
    let columns = |row: usize| row * stride + left..row * stride + left + width;
    if tight && width * height >= SMALL {
        let mut rgb = Vec::with_capacity(width * height * 3);
        for row in rows.clone() {
            for pixel in &frame.pixels[columns(row)] {
                let [_, red, green, blue] = pixel.to_be_bytes();
                rgb.extend([red, green, blue]);
            }
        }
        let quality = 30 + level.min(9) * 7;
        let mut jpeg = Vec::new();
        let encoder = jpeg_encoder::Encoder::new(&mut jpeg, quality);
        let done = u16::try_from(width)
            .ok()
            .zip(u16::try_from(height).ok())
            .map(|(across, down)| encoder.encode(&rgb, across, down, jpeg_encoder::ColorType::Rgb));
        if matches!(done, Some(Ok(()))) && jpeg.len() < JPEG_LIMIT {
            // Control byte: JPEG; then its length, seven bits at a time.
            let mut data = vec![0x90];
            data.extend(compact(jpeg.len()));
            data.extend(jpeg);
            return (TIGHT, data);
        }
    }
    let mut raw = Vec::with_capacity(width * height * 4);
    for row in rows {
        for pixel in &frame.pixels[columns(row)] {
            raw.extend(pixel.to_le_bytes());
        }
    }
    (RAW, raw)
}

#[cfg(test)]
mod tests;
