//! The connection to the board: `ssh tahta` joined to the board's
//! remote-desktop socket, opened again whenever it ends. No port is opened on
//! either side; SSH itself travels through the server tunnel (`tp-tunel`).

use std::{
    io::{self, BufRead as _, BufReader, BufWriter},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use crate::{
    log,
    rfb::{self, Cursor, Out, Rect, Screen},
    view::{Frame, Place, Scaler},
};

/// SSH through the tunnel takes about 3 s; after this it will not come.
const OPEN_LIMIT: Duration = Duration::from_secs(40);
/// Pointer moves are sent at most this often.
const MOVE_EVERY: Duration = Duration::from_millis(12);
const CLOSE_LIMIT: Duration = Duration::from_secs(2);
const WAITS: [u64; 5] = [2, 5, 10, 20, 30];
/// Of 0–9: text stays readable and a full screen is about 750 KB.
const JPEG_QUALITY: i32 = 6;
/// The dashboard's small picture fits in this.
const LOOK: (usize, usize) = (1280, 720);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Connecting,
    /// Connected; the first picture is on its way.
    Receiving,
    Live,
    Lost {
        reason: String,
        retry_at: Instant,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    State(State),
    /// The shared frame has changes to draw.
    Frame,
    Cursor(Cursor),
    Clipboard(Vec<u8>),
}

#[derive(Default)]
struct Shared {
    /// Locked before the others.
    frame: Mutex<Frame>,
    out: Mutex<Option<Sender<Out>>>,
    child: Mutex<Option<Child>>,
    closing: AtomicBool,
    /// The picture comes another way; only the pointer's shape is wanted.
    resting: AtomicBool,
    /// The size of the connection's own picture.
    screen: Mutex<(usize, usize)>,
    /// The frame lacks something the connection has sent.
    missed: AtomicBool,
    /// The only `Canvas` that may draw.
    turn: AtomicU64,
}

/// A panic elsewhere must not take the window down with it.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Link {
    shared: Arc<Shared>,
    retry: Sender<()>,
}

impl Link {
    /// Starts connecting; `tell` is called from the connection's threads.
    pub fn open(command: Vec<String>, tell: impl Fn(Event) + Send + Sync + 'static) -> Self {
        let shared = Arc::new(Shared::default());
        let (retry, wake) = mpsc::channel();
        let link = Self {
            shared: Arc::clone(&shared),
            retry,
        };
        thread::spawn(move || keep_open(&command, &shared, &tell, &wake));
        link
    }

    pub fn frame(&self) -> MutexGuard<'_, Frame> {
        lock(&self.shared.frame)
    }

    /// Where another source of the picture draws.
    pub fn canvas(&self) -> Canvas {
        Canvas {
            shared: Arc::clone(&self.shared),
            turn: 0,
        }
    }

    /// Stops the picture of this connection, or brings all of it again.
    pub fn rest(&self, rests: bool) {
        {
            // A picture is drawn either before this or not at all.
            let _frame = self.frame();
            self.shared.resting.store(rests, Ordering::Relaxed);
        }
        let out = lock(&self.shared.out);
        // Without a connection the next one sees what is missing.
        if let Some(sender) = out.as_ref().filter(|_| !rests)
            && self.shared.missed.swap(false, Ordering::Relaxed)
        {
            let (w, h) = *lock(&self.shared.screen);
            let _ = sender.send(Out::Request {
                changes_only: false,
                w,
                h,
            });
        }
    }

    /// The other source is closed: what it still holds is not drawn.
    pub fn take_back(&self) {
        {
            let _frame = self.frame();
            self.shared.turn.fetch_add(1, Ordering::Relaxed);
        }
        self.rest(false);
    }

    /// Sends while connected; without a connection there is nobody to tell.
    pub fn send(&self, out: Out) {
        if let Some(sender) = &*lock(&self.shared.out) {
            let _ = sender.send(out);
        }
    }

    pub fn retry_now(&self) {
        let _ = self.retry.send(());
    }

    /// Ends the session: what was sent still goes out (the released keys),
    /// then the board sees the end of the connection.
    pub fn close(&self) {
        self.shared.closing.store(true, Ordering::Relaxed);
        let Some(sender) = lock(&self.shared.out).take() else {
            return kill(&self.shared);
        };
        let _ = sender.send(Out::End);
        let until = Instant::now() + CLOSE_LIMIT;
        while Instant::now() < until {
            match lock(&self.shared.child).as_mut().map(Child::try_wait) {
                None | Some(Ok(Some(_)) | Err(_)) => return,
                Some(Ok(None)) => {}
            }
            thread::sleep(Duration::from_millis(20));
        }
        kill(&self.shared);
    }
}

/// The shared picture, for a source other than the connection itself.
#[derive(Clone, Default)]
pub struct Canvas {
    shared: Arc<Shared>,
    turn: u64,
}

impl Canvas {
    /// For a new source; the ones before it draw no more.
    pub fn next(&self) -> Self {
        let _frame = lock(&self.shared.frame);
        Self {
            shared: Arc::clone(&self.shared),
            turn: self.shared.turn.fetch_add(1, Ordering::Relaxed) + 1,
        }
    }

    /// The whole picture as it came, as a JPEG to be kept.
    pub fn shot(&self) -> Option<Vec<u8>> {
        let (px, w, h) = {
            let frame = lock(&self.shared.frame);
            (frame.px.clone(), frame.w, frame.h)
        };
        jpeg(&px, (w, h), 93)
    }

    /// The whole picture as a small JPEG.
    pub fn look(&self) -> Option<Vec<u8>> {
        let (w, h) = LOOK;
        let (small, at) = {
            let frame = lock(&self.shared.frame);
            let fit = |w, h| Place::fit((frame.w, frame.h), Rect { x: 0, y: 0, w, h });
            let Rect { w, h, .. } = fit(w, h)?.at;
            // Without the room beside it.
            let place = fit(w, h)?;
            let all = Rect {
                x: 0,
                y: 0,
                w: frame.w,
                h: frame.h,
            };
            let mut small = vec![0; w * h];
            Scaler::new(place).draw(&frame, all, place, &mut small, w);
            (small, place.at)
        };
        jpeg(&small, (at.w, at.h), 80)
    }

    /// Takes over the lines that changed. Returns whether the window has to
    /// be told; one time is enough until it has drawn.
    pub fn show(&self, (w, h): (usize, usize), picture: &[u32]) -> bool {
        let mut frame = lock(&self.shared.frame);
        if self.shared.turn.load(Ordering::Relaxed) != self.turn {
            return false;
        }
        self.shared.missed.store(true, Ordering::Relaxed);
        frame.resize(w, h);
        let told = frame.dirty.is_some();
        let lines = frame.px.chunks_exact_mut(w).zip(picture.chunks_exact(w));
        let (mut first, mut end) = (h, 0);
        for (y, (line, new)) in lines.enumerate() {
            if line != new {
                line.copy_from_slice(new);
                first = first.min(y);
                end = y + 1;
            }
        }
        if first < end {
            frame.touch(Rect {
                x: 0,
                y: first,
                w,
                h: end - first,
            });
        }
        !told && first < end
    }
}

fn kill(shared: &Shared) {
    if let Some(child) = lock(&shared.child).as_mut() {
        let _ = child.kill();
    }
}

fn keep_open(command: &[String], shared: &Arc<Shared>, tell: &impl Fn(Event), wake: &Receiver<()>) {
    let mut failures = 0;
    loop {
        while wake.try_recv().is_ok() {}
        tell(Event::State(State::Connecting));
        let end = session(command, shared, tell);
        lock(&shared.out).take();
        if shared.closing.load(Ordering::Relaxed) {
            return;
        }
        if end.was_live {
            failures = 0;
        }
        let wait = Duration::from_secs(WAITS[failures.min(WAITS.len() - 1)]);
        failures += 1;
        log::write(&format!(
            "connection ended, live: {}, error: {:?}, said:\n{}",
            end.was_live, end.error, end.said
        ));
        tell(Event::State(State::Lost {
            reason: explain(&end),
            retry_at: Instant::now() + wait,
        }));
        if wake.recv_timeout(wait) == Err(RecvTimeoutError::Disconnected) {
            return;
        }
    }
}

/// How a session ended.
#[derive(Debug, Default)]
struct End {
    was_live: bool,
    /// The last lines `ssh` and `tp-tunel` wrote.
    said: String,
    error: Option<io::Error>,
}

fn session(command: &[String], shared: &Arc<Shared>, tell: &impl Fn(Event)) -> End {
    let mut end = End::default();
    let mut child = match start(command) {
        Ok(child) => child,
        Err(e) => {
            end.error = Some(e);
            return end;
        }
    };
    let (Some(to), Some(from), Some(errors)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        return end;
    };
    lock(&shared.child).replace(child);
    let said = Said::listen(errors);
    // Nothing else bounds the wait for a board that never answers.
    let (opened, opening) = mpsc::channel::<()>();
    let watched = Arc::clone(shared);
    thread::spawn(move || {
        if opening.recv_timeout(OPEN_LIMIT) == Err(RecvTimeoutError::Timeout) {
            kill(&watched);
        }
    });

    let result = talk(
        BufReader::with_capacity(64 * 1024, from),
        to,
        shared,
        tell,
        || {
            let _ = opened.send(());
        },
    );
    end.was_live = result.was_live;
    end.error = result.error;
    lock(&shared.out).take();
    kill(shared);
    let child = lock(&shared.child).take();
    if let Some(mut child) = child {
        let _ = child.wait();
    }
    end.said = said.all();
    end
}

/// What a program writes on its standard error.
pub struct Said {
    text: Arc<Mutex<String>>,
    ended: Receiver<()>,
}

impl Said {
    pub fn listen(errors: impl io::Read + Send + 'static) -> Self {
        let text = Arc::new(Mutex::new(String::new()));
        let heard = Arc::clone(&text);
        let (end, ended) = mpsc::channel::<()>();
        thread::spawn(move || {
            for line in BufReader::new(errors).split(b'\n').map_while(Result::ok) {
                let mut said = lock(&heard);
                if said.len() < 16 * 1024 {
                    said.push_str(&String::from_utf8_lossy(&line));
                    said.push('\n');
                }
            }
            drop(end);
        });
        Self { text, ended }
    }

    /// All of it, once the program has ended. Its last words may still be on
    /// the way, but `tp-tunel`, which `ssh` started, can hold the pipe open
    /// after it; that is not waited for.
    pub fn all(&self) -> String {
        let _ = self.ended.recv_timeout(Duration::from_millis(300));
        lock(&self.text).clone()
    }
}

/// A program that opens no console window of its own.
pub fn quiet(program: &str) -> Command {
    #[cfg_attr(not(windows), expect(unused_mut, reason = "only Windows has one"))]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

pub fn start(command: &[String]) -> io::Result<Child> {
    let (program, args) = command
        .split_first()
        .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    quiet(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
}

/// The program at the other end of a connection that is opened again and
/// again, until it is closed.
#[derive(Default)]
pub struct Running {
    child: Mutex<Option<Child>>,
    closed: AtomicBool,
}

impl Running {
    /// Holds a program that was just started. It ends at once when the
    /// connection was closed meanwhile.
    pub fn hold(&self, child: Child) {
        lock(&self.child).replace(child);
        if self.is_closed() {
            self.end();
        }
    }

    pub fn end(&self) {
        if let Some(mut child) = lock(&self.child).take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    pub fn close(&self) {
        self.closed.store(true, Ordering::Relaxed);
        self.end();
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Relaxed)
    }
}

fn talk(
    mut from: impl io::Read,
    to: impl io::Write + Send + 'static,
    shared: &Arc<Shared>,
    tell: &impl Fn(Event),
    opened: impl FnOnce(),
) -> End {
    let mut end = End::default();
    let mut to = BufWriter::new(to);
    let (w, h) = match rfb::handshake(&mut from, &mut to, JPEG_QUALITY) {
        Ok(size) => size,
        Err(e) => {
            end.error = Some(e);
            return end;
        }
    };
    opened();
    tell(Event::State(State::Receiving));
    let (sender, queue) = mpsc::channel();
    thread::spawn(move || write_out(&queue, &mut to));
    let ask = |changes_only, (w, h)| sender.send(Out::Request { changes_only, w, h });
    let mut screen = Shown { shared, tell };
    screen.resize(w, h);
    let mut reader = rfb::Reader::new(from, w, h);
    let mut asked = ask(false, (w, h));
    // Keys and clicks go out only once there is a picture to aim at.
    while asked.is_ok() {
        match reader.message(&mut screen) {
            // The next request waits for the whole update: the server never
            // has more than one on the way, so the tunnel's buffers do not
            // fill up and a click is answered at once.
            Ok(true) => {
                // First, so that `Link::rest` can ask before this does.
                if !end.was_live {
                    end.was_live = true;
                    if !shared.closing.load(Ordering::Relaxed) {
                        lock(&shared.out).replace(sender.clone());
                    }
                    tell(Event::State(State::Live));
                }
                asked = if shared.resting.load(Ordering::Relaxed) {
                    ask(true, (1, 1))
                } else {
                    let missed = shared.missed.swap(false, Ordering::Relaxed);
                    ask(!missed, reader.size())
                };
            }
            Ok(false) => {}
            Err(e) => {
                end.error = Some(e);
                break;
            }
        }
    }
    end
}

/// Draws into the shared frame.
struct Shown<'a, F> {
    shared: &'a Shared,
    tell: &'a F,
}

impl<F: Fn(Event)> Shown<'_, F> {
    /// One event is enough until the window has drawn.
    fn change(&self, r: Rect, draw: impl FnOnce(&mut Frame)) {
        let first = {
            let mut frame = lock(&self.shared.frame);
            if self.shared.resting.load(Ordering::Relaxed) {
                self.shared.missed.store(true, Ordering::Relaxed);
                return;
            }
            let first = frame.dirty.is_none();
            // The other source's picture may have had another size.
            let (w, h) = *lock(&self.shared.screen);
            if (frame.w, frame.h) != (w, h) {
                frame.resize(w, h);
                frame.touch_all();
            }
            draw(&mut frame);
            frame.touch(r);
            first
        };
        if first {
            (self.tell)(Event::Frame);
        }
    }
}

impl<F: Fn(Event)> Screen for Shown<'_, F> {
    fn resize(&mut self, w: usize, h: usize) {
        let mut frame = lock(&self.shared.frame);
        *lock(&self.shared.screen) = (w, h);
        if !self.shared.resting.load(Ordering::Relaxed) {
            frame.resize(w, h);
        }
    }

    fn draw(&mut self, r: Rect, pixels: &[u32]) {
        if r.w == 0 || r.h == 0 {
            return;
        }
        self.change(r, |frame| {
            let width = frame.w;
            let lines = frame.px[r.y * width..].chunks_mut(width);
            for (line, new) in lines.zip(pixels.chunks_exact(r.w)) {
                line[r.x..r.x + r.w].copy_from_slice(new);
            }
        });
    }

    fn copy(&mut self, to: Rect, from_x: usize, from_y: usize) {
        self.change(to, |frame| {
            let width = frame.w;
            let mut line = |row: usize| {
                let from = (from_y + row) * width + from_x;
                let at = (to.y + row) * width + to.x;
                frame.px.copy_within(from..from + to.w, at);
            };
            if from_y < to.y {
                (0..to.h).rev().for_each(&mut line);
            } else {
                (0..to.h).for_each(&mut line);
            }
        });
    }

    fn cursor(&mut self, cursor: Cursor) {
        (self.tell)(Event::Cursor(cursor));
    }

    fn clipboard(&mut self, latin1: &[u8]) {
        (self.tell)(Event::Clipboard(latin1.to_vec()));
    }
}

/// Writes until the session ends or `Out::End` closes it from this side.
fn write_out(queue: &Receiver<Out>, to: &mut impl io::Write) {
    let mut held = 0;
    while let Ok(first) = queue.recv() {
        let batch = squeeze(std::iter::once(first).chain(queue.try_iter()), &mut held);
        let mut b = Vec::new();
        for out in &batch {
            out.encode(&mut b);
        }
        if to.write_all(&b).and_then(|()| to.flush()).is_err() || batch.contains(&Out::End) {
            return;
        }
        if matches!(batch.last(), Some(Out::Pointer { .. })) {
            thread::sleep(MOVE_EVERY);
        }
    }
}

/// Of moves in a row only the last one matters; a press or a release, which
/// changes the `held` buttons, keeps its own place.
fn squeeze(queue: impl Iterator<Item = Out>, held: &mut u8) -> Vec<Out> {
    let mut kept: Vec<Out> = Vec::new();
    let mut after_move = false;
    for out in queue {
        let is_move = matches!(out, Out::Pointer { buttons, .. } if buttons == *held);
        if let Out::Pointer { buttons, .. } = out {
            *held = buttons;
        }
        if is_move && after_move {
            kept.pop();
        }
        kept.push(out);
        after_move = is_move;
    }
    kept
}

/// One plain sentence for the window.
fn explain(end: &End) -> String {
    let said = |what: &str| end.said.contains(what);
    let text = if said("/run/tahtapilot-vnc.sock") {
        "Tahtada uzak masaüstü hizmeti çalışmıyor."
    } else if let Some(reason) = reason(end.error.as_ref(), &end.said) {
        reason
    } else if end.was_live {
        "Tahtayla bağlantı kesildi."
    } else {
        "Tahtaya bağlanılamadı."
    };
    text.to_owned()
}

/// What `ssh` and `tp-tunel` said, if they are the reason.
pub fn reason(error: Option<&io::Error>, all: &str) -> Option<&'static str> {
    let said = |what: &str| all.contains(what);
    let text = if error.is_some_and(|e| e.kind() == io::ErrorKind::NotFound) {
        "Bu bilgisayarda ssh programı bulunamadı."
    } else if said("host key is known for") {
        "Tahta bu bilgisayar için hazırlanıyor. Bağlantı birazdan kurulacak."
    } else if said("IDENTIFICATION HAS CHANGED") || said("Host key verification failed") {
        "Tahtanın kimliği kayıtlı olanla aynı değil. Bağlantı, güvenlik için kurulmadı."
    } else if said("Permission denied") {
        "Tahta, bu bilgisayarın SSH anahtarını kabul etmedi."
    } else if said("Could not resolve hostname") {
        "Bu bilgisayarda tahtanın SSH ayarı bulunamadı."
    } else if said("tünele bağlı değil") {
        "Tahta kapalı ya da internete bağlı değil."
    } else if said("tahta yanıt vermedi") {
        "Tahta yanıt vermiyor."
    } else if said("saati yanlış") {
        "Bu bilgisayarın saati yanlış. Saati düzeltin, bağlantı kendiliğinden kurulur."
    } else if said("lab anahtarı") {
        "Sunucu, bu bilgisayarın anahtarını kabul etmedi."
    } else if said("sunucu HTTP") {
        "Sunucu şu an yanıt vermiyor."
    } else if said("bağlantı kurulamadı") {
        "Sunucuya ulaşılamıyor. İnternet bağlantınızı denetleyin."
    } else {
        return None;
    };
    Some(text)
}

fn jpeg(px: &[u32], (w, h): (usize, usize), quality: u8) -> Option<Vec<u8>> {
    let rgb: Vec<u8> = px
        .iter()
        .flat_map(|p| {
            let [_, r, g, b] = p.to_be_bytes();
            [r, g, b]
        })
        .collect();
    let (w, h) = (u16::try_from(w).ok()?, u16::try_from(h).ok()?);
    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, quality)
        .encode(&rgb, w, h, jpeg_encoder::ColorType::Rgb)
        .ok()?;
    Some(jpeg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rfb::tests::rect;

    #[test]
    fn only_the_last_of_a_row_of_moves_is_sent() {
        let p = |buttons, x| Out::Pointer { buttons, x, y: 0 };
        let key = Out::Key {
            down: true,
            sym: 65,
        };
        let mut held = 0;
        let sent = squeeze(
            [
                p(0, 1),
                p(0, 2),
                p(1, 2), // press
                p(1, 3),
                p(1, 4),
                p(0, 4), // release
                p(0, 5),
                key.clone(),
                p(0, 6),
                p(0, 7),
            ]
            .into_iter(),
            &mut held,
        );
        assert_eq!(
            sent,
            [p(0, 2), p(1, 2), p(1, 4), p(0, 4), p(0, 5), key, p(0, 7)]
        );
        // A press that opens a batch is a press, not a move.
        let sent = squeeze([p(4, 8), p(4, 9), p(0, 9)].into_iter(), &mut held);
        assert_eq!(sent, [p(4, 8), p(4, 9), p(0, 9)]);
    }

    /// The bytes the link wrote.
    struct Pipe(Arc<Mutex<Vec<u8>>>);

    impl io::Write for Pipe {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            lock(&self.0).extend(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn shared() -> Arc<Shared> {
        Arc::default()
    }

    #[test]
    fn a_session_draws_and_asks_for_more() {
        let mut server = b"RFB 003.008\n\x01\x01\x00\x00\x00\x00".to_vec();
        server.extend([0, 2, 0, 1]);
        server.extend([0; 20]);
        for colour in [7, 8] {
            server.extend([0, 0, 0, 1]);
            server.extend(rect(1, 0, 1, 1, 0));
            server.extend([colour, 0, 0, 0]);
        }
        let shared = shared();
        let told = Mutex::new(Vec::new());
        let written = Arc::new(Mutex::new(Vec::new()));
        let end = talk(
            server.as_slice(),
            Pipe(Arc::clone(&written)),
            &shared,
            &|e| lock(&told).push(e),
            || (),
        );
        assert!(end.was_live);
        assert_eq!(lock(&shared.frame).px, [0, 8]);
        // The window has not drawn yet, so the second change told nothing.
        assert_eq!(
            *lock(&told),
            [
                Event::State(State::Receiving),
                Event::Frame,
                Event::State(State::Live)
            ]
        );
        let asks = |changes_only: u8| [3, changes_only, 0, 0, 0, 0, 0, 2, 0, 1];
        let want = [asks(0), asks(1), asks(1)].concat();
        let until = Instant::now() + Duration::from_secs(5);
        while !lock(&written).ends_with(&want) {
            assert!(Instant::now() < until, "{:?}", lock(&written));
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn the_sharp_picture_comes_back_whole() {
        let shared = shared();
        let (retry, _) = mpsc::channel();
        let link = Link {
            shared: Arc::clone(&shared),
            retry,
        };
        let (sender, sent) = mpsc::channel();
        lock(&shared.out).replace(sender);
        let mut screen = Shown {
            shared: &shared,
            tell: &|_| (),
        };
        screen.resize(2, 1);
        let all = Rect {
            x: 0,
            y: 0,
            w: 2,
            h: 1,
        };
        screen.draw(all, &[1, 2]);
        // Nothing was drawn over it.
        link.rest(false);
        assert!(sent.try_recv().is_err());

        let video = link.canvas().next();
        assert!(!link.canvas().show((1, 1), &[9]));
        video.show((3, 1), &[7, 7, 7]);
        link.rest(true);
        screen.draw(all, &[3, 4]);
        assert_eq!(link.frame().px, [7, 7, 7]);

        link.take_back();
        // What the closed video still had.
        assert!(!video.show((3, 1), &[8, 8, 8]));
        assert_eq!(link.frame().px, [7, 7, 7]);
        let whole = Out::Request {
            changes_only: false,
            w: 2,
            h: 1,
        };
        assert_eq!(sent.try_recv(), Ok(whole));
        screen.draw(Rect { w: 1, ..all }, &[5]);
        assert_eq!(link.frame().px, [5, 0]);
        link.rest(false);
        assert!(sent.try_recv().is_err());
    }

    #[test]
    fn copies_may_overlap() {
        let shared = shared();
        let mut screen = Shown {
            shared: &shared,
            tell: &|_| (),
        };
        screen.resize(1, 4);
        let column = |y, h| Rect { x: 0, y, w: 1, h };
        screen.draw(column(0, 4), &[1, 2, 3, 4]);
        screen.copy(column(1, 3), 0, 0);
        assert_eq!(lock(&shared.frame).px, [1, 1, 2, 3]);
        screen.copy(column(0, 3), 0, 1);
        assert_eq!(lock(&shared.frame).px, [1, 2, 3, 3]);
    }

    #[test]
    fn reasons_are_plain_sentences() {
        let end = |was_live, said: &str| End {
            was_live,
            said: said.to_owned(),
            error: None,
        };
        for (end, want) in [
            (
                end(false, "tp-tunel: tahta şu an tünele bağlı değil\n"),
                "Tahta kapalı",
            ),
            (end(true, "Connection reset"), "Tahtayla bağlantı kesildi."),
            (end(false, ""), "Tahtaya bağlanılamadı."),
            (
                end(
                    false,
                    "nc: unix connect failed: No such file or directory\nnc: /run/tahtapilot-vnc.sock: No such file",
                ),
                "Tahtada uzak masaüstü",
            ),
        ] {
            assert!(explain(&end).starts_with(want), "{end:?}");
        }
        let missing = session(
            &["tahta-ekran-olmayan-program".to_owned()],
            &shared(),
            &|_| (),
        );
        assert!(explain(&missing).contains("ssh programı"));
    }

    #[test]
    fn closing_while_connecting_leaves_no_process() {
        // Says nothing for a while, like a board that does not answer.
        let command = if cfg!(windows) {
            ["ping", "-n", "30", "192.0.2.1"].as_slice()
        } else {
            ["sleep", "30"].as_slice()
        };
        let (told, states) = mpsc::channel();
        let link = Link::open(
            command.iter().map(|s| (*s).to_owned()).collect(),
            move |e| {
                let _ = told.send(e);
            },
        );
        while lock(&link.shared.child).is_none() {
            thread::sleep(Duration::from_millis(5));
        }
        link.close();
        // The connection's thread ends, and its sender with it.
        let until = Instant::now() + Duration::from_secs(5);
        while states.recv_timeout(Duration::from_secs(5)).is_ok() {
            assert!(Instant::now() < until);
        }
        assert!(lock(&link.shared.child).is_none());
    }
}
