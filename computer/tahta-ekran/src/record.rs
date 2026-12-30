//! Records the board's screen and what it plays into a video file on this
//! computer. The stream is written down as it comes, in a piece for each
//! connection, and shown in the window at the same time, so it takes the
//! tunnel only once. At the end `mp4.rs` makes one file of the pieces. What
//! a crash leaves behind is finished at the next start.

use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{self, BufWriter, Read, Write as _},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime},
};

use crate::{
    feed::{self, End, Feed, Source, Words},
    files::{self, LEAVE, WARNED_TIME},
    link::lock,
    log,
    mp4::{self, Sound},
    paint::{Strip, Tone},
    sound,
    video::{self, Video},
};

const WORDS: Words = Words {
    name: "recording",
    opening: "Ekran kaydı başlıyor.",
    lost: "Kayda ara verildi, tahtanın görüntüsü alınamıyor.",
    here: "Kayıt bu bilgisayara yazılamıyor, diskte yer kalmamış olabilir.",
    said: ("ekran-yok", "Tahtanın ekranı bulunamadı."),
};

/// The sound is taken as in `sound.rs`: never a microphone. Both inputs are
/// timed by the board's clock, so they stay together, and both end when
/// another login takes the screen: a sound that left it may never come
/// again, and would hold the recording open. Silence fills what is
/// missing. Without a session, with another sound server or where no sound
/// arrives (`ffmpeg` would wait for it for ever) only the picture comes.
const ON_THE_BOARD: &str = r#"SCREEN
t=$(date +%s) u=
SESSION
as() { runuser -u "$u" -- env "XDG_RUNTIME_DIR=/run/user/$(id -u "$u")" "$@"; }
rec() {
  exec sh -c "$WATCH" sh ffmpeg -nostdin -hide_banner -loglevel error -copyts -f x11grab -draw_mouse 1 -framerate 30 -thread_queue_size 64 -i "$DISPLAY" "$@" \
    -vf "setpts=PTS-$t/TB,scale=1920:1080:flags=bilinear:out_color_matrix=bt709:out_range=tv,format=yuv420p" \
    -c:v libx264 -preset veryfast -tune zerolatency -threads 4 -g 300 \
    -crf 23 -maxrate RATEk -bufsize RATEk \
    -max_interleave_delta 1000000 -f flv -flvflags no_duration_filesize -flush_packets 1 -
}
cd /
if [ -n "$u" ] && as REAL && [ "$(as timeout 3 PLAYED | head -c 4 | wc -c)" = 4 ]; then
  sh -c "$WATCH" sh runuser -u "$u" -- env "XDG_RUNTIME_DIR=/run/user/$(id -u "$u")" PLAYED |
  rec -use_wallclock_as_timestamps 1 -thread_queue_size 512 -f s16le -ar 48000 -ac 2 -i pipe:0 \
    -map 0:v -map 1:a -af "asetpts=PTS-$t/TB,aresample=async=1000:first_pts=0" -c:a aac -b:a 128k
else
  rec
fi"#;

pub fn script(rate: u32) -> String {
    ON_THE_BOARD
        .replace("SCREEN", &video::screen())
        .replace("SESSION", sound::SESSION)
        .replace("REAL", sound::REAL)
        .replace("PLAYED", sound::PLAYED)
        .replace("RATE", &rate.to_string())
}

/// The end waits this long for the pictures still on their way.
const END_LIMIT: Duration = Duration::from_secs(10);
const SAVED_TIME: Duration = Duration::from_secs(20);
const FAILED_TIME: Duration = Duration::from_secs(30);

/// News of a recording.
pub enum Step {
    Feed(feed::State),
    /// The end has waited long enough.
    Late,
    Saved(Result<Saved, String>),
    /// What an earlier run of the program left behind.
    Found(Vec<Result<Saved, String>>),
}

pub enum Saved {
    File(PathBuf, Sound),
    /// It ended before the first picture.
    Empty,
}

type Tell = Arc<dyn Fn(u64, Step) + Send + Sync>;

enum Show {
    Nothing,
    Running(Box<Take>),
    Saving,
    Saved {
        path: PathBuf,
        text: String,
        until: Instant,
    },
    Failed {
        text: String,
        until: Instant,
    },
}

/// A recording while it runs.
struct Take {
    feed: Feed,
    tape: Tape,
    /// Recorded before the last break, and since when after it.
    before: Duration,
    since: Option<Instant>,
    /// The window was asked to close in the meantime.
    warned: Option<Instant>,
    _awake: Awake,
}

impl Take {
    fn length(&self) -> Duration {
        self.before + self.since.map_or(Duration::ZERO, |s| s.elapsed())
    }

    fn stopping(&self) -> bool {
        lock(&self.tape.stop).is_some()
    }
}

pub struct Record {
    shell: Vec<String>,
    /// For the pieces, and for the finished files.
    work: PathBuf,
    into: PathBuf,
    /// Makes a picture source that draws in the window.
    video: Box<dyn Fn() -> Video>,
    tell: Tell,
    number: u64,
    show: Show,
    /// The smooth picture was shown before, and comes back.
    smooth: bool,
    /// Until `just_ended` is asked.
    ended: bool,
    saver: Option<JoinHandle<()>>,
}

impl Record {
    pub fn new(
        shell: Vec<String>,
        (work, into): (PathBuf, PathBuf),
        video: impl Fn() -> Video + 'static,
        tell: Tell,
    ) -> Self {
        Self {
            shell,
            work,
            into,
            video: Box::new(video),
            tell,
            number: 0,
            show: Show::Nothing,
            smooth: false,
            ended: false,
            saver: None,
        }
    }

    /// Finishes what an earlier run left behind.
    pub fn recover(&self) {
        let (work, into) = (self.work.clone(), self.into.clone());
        let tell = Arc::clone(&self.tell);
        thread::spawn(move || {
            let ids = left_behind(&work).into_iter();
            // Another window may be recording just now.
            let tapes = ids.filter_map(|id| Tape::open(&work, id));
            tell(0, Step::Found(tapes.map(|tape| tape.save(&into)).collect()));
        });
    }

    /// The board's picture comes from here.
    pub fn plays(&self) -> bool {
        matches!(&self.show, Show::Running(take) if take.feed.plays())
    }

    pub const fn is_on(&self) -> bool {
        matches!(self.show, Show::Running(_))
    }

    /// Once after each recording, whose picture is not shown any more:
    /// whether the smooth one was there before it.
    pub fn just_ended(&mut self) -> Option<bool> {
        std::mem::take(&mut self.ended).then_some(self.smooth)
    }

    /// How long the recording is, until its end is asked for.
    pub fn length(&self) -> Option<Duration> {
        match &self.show {
            Show::Running(take) if !take.stopping() => Some(take.length()),
            _ => None,
        }
    }

    /// Neither a start nor an end can be asked for now.
    pub fn ending(&self) -> bool {
        match &self.show {
            Show::Running(take) => take.stopping(),
            Show::Saving => true,
            _ => false,
        }
    }

    /// `smooth`: the smooth picture made room for this recording.
    pub fn toggle(&mut self, smooth: bool) {
        match &self.show {
            Show::Running(_) => self.stop(),
            Show::Saving => {}
            _ => {
                self.smooth = smooth;
                self.start();
            }
        }
    }

    fn start(&mut self) {
        self.number += 1;
        let (number, tell) = (self.number, Arc::clone(&self.tell));
        let Some(tape) = Tape::begin(&self.work) else {
            self.ended = true;
            return self.failed(WORDS.here.to_owned());
        };
        let recorder = Recorder {
            video: (self.video)().until(Arc::clone(&tape.stop)),
            tape: tape.clone(),
        };
        // Turned on once, and at once.
        let recorder = Mutex::new(Some(recorder));
        let mut feed = Feed::new(
            self.shell.clone(),
            &WORDS,
            move || match lock(&recorder).take() {
                Some(recorder) => Box::new(recorder),
                None => unreachable!("a recording is turned on once"),
            },
            Arc::new(move |_, state| tell(number, Step::Feed(state))),
        );
        feed.toggle();
        self.show = Show::Running(Box::new(Take {
            feed,
            tape,
            before: Duration::ZERO,
            since: None,
            warned: None,
            _awake: Awake::keep(),
        }));
    }

    /// What the board showed until now still has to arrive.
    fn stop(&mut self) {
        let Show::Running(take) = &self.show else {
            return;
        };
        if take.stopping() {
            return;
        }
        if !take.feed.plays() {
            return self.finish();
        }
        lock(&take.tape.stop).replace(Instant::now());
        let (number, tell) = (self.number, Arc::clone(&self.tell));
        thread::spawn(move || {
            thread::sleep(END_LIMIT);
            tell(number, Step::Late);
        });
    }

    /// Closes the stream and makes the file.
    fn finish(&mut self) {
        let Show::Running(mut take) = std::mem::replace(&mut self.show, Show::Saving) else {
            return;
        };
        take.feed.close();
        self.ended = true;
        let (number, tell) = (self.number, Arc::clone(&self.tell));
        let (pieces, into) = (take.tape.clone(), self.into.clone());
        self.saver = Some(thread::spawn(move || {
            tell(number, Step::Saved(pieces.save(&into)));
        }));
    }

    pub fn step(&mut self, number: u64, step: Step) {
        if let Step::Found(found) = step {
            // Only told while there is nothing newer to tell.
            if matches!(self.show, Show::Nothing) {
                self.found(found);
            }
            return;
        }
        if number != self.number {
            return;
        }
        match (step, &mut self.show) {
            (Step::Feed(feed::State::Ended) | Step::Late, Show::Running(_)) => self.finish(),
            (Step::Feed(state), Show::Running(take)) => {
                let plays = state == feed::State::Playing;
                if plays {
                    take.since.get_or_insert_with(Instant::now);
                } else if let Some(since) = take.since.take() {
                    take.before += since.elapsed();
                }
                let broke = !plays && take.stopping();
                take.feed.renew(state);
                // What was on its way will not come any more.
                if broke {
                    self.finish();
                }
            }
            (Step::Saved(saved), Show::Saving) => match saved {
                Ok(Saved::File(path, sound)) => self.saved(path, "Kayıt hazır", sound),
                Ok(Saved::Empty) => {
                    self.failed("Kayıt başlamadan bitirildi, video oluşmadı.".to_owned());
                }
                Err(why) => self.failed(why),
            },
            _ => {}
        }
    }

    fn found(&mut self, found: Vec<Result<Saved, String>>) {
        let mut files = Vec::new();
        for one in found {
            match one {
                Ok(Saved::File(path, sound)) => files.push((path, sound)),
                Ok(Saved::Empty) => {}
                Err(why) => self.failed(why),
            }
        }
        let count = files.len();
        let Some((path, sound)) = files.pop() else {
            return;
        };
        self.saved(path, "Yarım kalan kayıt kurtarıldı", sound);
        if let Show::Saved { text, .. } = &mut self.show
            && count > 1
        {
            *text = format!("Yarım kalan {count} kayıt kurtarıldı.");
        }
    }

    fn saved(&mut self, path: PathBuf, what: &str, sound: Sound) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let missing = match sound {
            Sound::Whole => "",
            Sound::Partly => " · sesin bir bölümü eksik",
            Sound::None => " · tahtanın sesi alınamadı",
        };
        self.show = Show::Saved {
            text: format!("{what}: {name}{missing}"),
            path,
            until: Instant::now() + SAVED_TIME,
        };
    }

    fn failed(&mut self, text: String) {
        let until = Instant::now() + FAILED_TIME;
        self.show = Show::Failed { text, until };
    }

    /// Whether closing the window can go on; the first time it would end a
    /// recording it only warns.
    pub fn may_close(&mut self) -> bool {
        match &mut self.show {
            Show::Running(take) if take.warned.is_none() => {
                take.warned = Some(Instant::now() + WARNED_TIME);
                false
            }
            _ => true,
        }
    }

    /// Its row says that closing the window ends it.
    pub fn warns(&self) -> bool {
        matches!(&self.show, Show::Running(take) if take.warned.is_some())
    }

    /// The window closes: the file is finished first.
    pub fn end(&mut self) {
        if self.is_on() {
            self.finish();
        }
        if let Some(saver) = self.saver.take() {
            let _ = saver.join();
        }
    }

    /// When something of it next changes by itself.
    pub fn until(&self) -> Option<Instant> {
        match &self.show {
            Show::Running(take) => {
                // The next change of the seconds shown.
                let left = 1_001_000_000 - take.length().subsec_nanos();
                let next = Instant::now() + Duration::from_nanos(left.into());
                let next = take.since.map(|_| next);
                [next, take.warned].into_iter().flatten().min()
            }
            Show::Saved { until, .. } | Show::Failed { until, .. } => Some(*until),
            Show::Nothing | Show::Saving => None,
        }
    }

    pub fn expire(&mut self, now: Instant) {
        match &mut self.show {
            Show::Running(take) => take.warned = take.warned.filter(|until| *until > now),
            Show::Saved { until, .. } | Show::Failed { until, .. } if *until <= now => {
                self.show = Show::Nothing;
            }
            _ => {}
        }
    }

    /// Something of its row moves by itself.
    pub fn waiting(&self) -> bool {
        match &self.show {
            Show::Running(take) => take.feed.waiting() || take.stopping(),
            Show::Saving => true,
            _ => false,
        }
    }

    pub fn strip(&self) -> Option<Strip> {
        let busy = |text: &str| Strip {
            text: text.to_owned(),
            tone: Tone::Busy(None),
            buttons: &[],
        };
        match &self.show {
            Show::Nothing => None,
            Show::Running(take) if take.warned.is_some() => Some(Strip {
                text: format!("Kayıt sürüyor. Kaydı bitirip {LEAVE}."),
                tone: Tone::Failed,
                buttons: &[],
            }),
            Show::Running(take) if take.stopping() => Some(busy("Kayıt tamamlanıyor.")),
            Show::Running(take) => take.feed.strip().map(|strip| Strip {
                buttons: &["Kaydı bitir"],
                ..strip
            }),
            Show::Saving => Some(busy("Kayıt video dosyasına dönüştürülüyor.")),
            Show::Saved { text, .. } => Some(Strip {
                text: text.clone(),
                tone: Tone::Done,
                buttons: &["Klasörü aç", "Kapat"],
            }),
            Show::Failed { text, .. } => Some(Strip {
                text: text.clone(),
                tone: Tone::Failed,
                buttons: &["Kapat"],
            }),
        }
    }

    /// The strip's button number `i` was pressed.
    pub fn press(&mut self, i: usize) {
        match &self.show {
            Show::Running(_) => return self.stop(),
            Show::Saving => return,
            Show::Saved { path, .. } if i == 0 => files::show_in_folder(path),
            _ => {}
        }
        self.show = Show::Nothing;
    }
}

/// Writes the stream down while the window shows it.
struct Recorder {
    video: Video,
    tape: Tape,
}

impl Source for Recorder {
    fn script(&self) -> String {
        script(self.video.rate())
    }

    fn play(&mut self, from: &mut dyn Read, started: &dyn Fn()) -> Result<!, End> {
        let here = |e: io::Error| End::Here(e.to_string());
        // Held to the end: the file is made only after the last byte.
        let mut pieces = lock(&self.tape.pieces);
        // The end came while this connection was being opened.
        if self.tape.saved.load(Ordering::Relaxed) {
            return Err(End::Done);
        }
        let path = self.tape.piece(pieces.len());
        let file = File::create_new(&path).map_err(here)?;
        pieces.push(path);
        let mut tee = Tee {
            from,
            to: BufWriter::new(file),
            failed: None,
        };
        let Err(end) = self.video.play(&mut tee, started);
        let failed = tee.failed.take().or_else(|| tee.to.flush().err());
        Err(failed.map_or(end, here))
    }
}

struct Tee<'a> {
    from: &'a mut dyn Read,
    to: BufWriter<File>,
    failed: Option<io::Error>,
}

impl Read for Tee<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.from.read(buf)?;
        if let Err(e) = self.to.write_all(&buf[..n]) {
            self.failed = Some(e);
            return Err(io::ErrorKind::Other.into());
        }
        Ok(n)
    }
}

/// The pieces of one recording on this computer's disk.
#[derive(Clone)]
struct Tape {
    work: PathBuf,
    /// When it began, in seconds since 1970.
    id: u64,
    pieces: Arc<Mutex<Vec<PathBuf>>>,
    stop: video::Stop,
    /// Nothing may be added any more.
    saved: Arc<AtomicBool>,
    /// Locked as long as this program works on it.
    _held: Arc<File>,
}

impl Tape {
    fn begin(work: &Path) -> Option<Self> {
        if let Err(e) = fs::create_dir_all(work) {
            log::write(&format!("{}: {e}", work.display()));
        }
        let id = SystemTime::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs());
        // Two in a second, or two windows.
        (id..id + 5).find_map(|id| Self::open(work, id).filter(|t| lock(&t.pieces).is_empty()))
    }

    /// Nothing while another window has it.
    fn open(work: &Path, id: u64) -> Option<Self> {
        let held = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(work.join(format!("{id}.lock")))
            .inspect_err(|e| log::write(&format!("{}: {e}", work.display())))
            .ok()?;
        held.try_lock().ok()?;
        let tape = Self {
            work: work.to_owned(),
            id,
            pieces: Arc::default(),
            stop: Arc::default(),
            saved: Arc::default(),
            _held: Arc::new(held),
        };
        let there = (0..).map(|n| tape.piece(n)).take_while(|p| p.exists());
        let there = there.collect();
        *lock(&tape.pieces) = there;
        Some(tape)
    }

    fn piece(&self, n: usize) -> PathBuf {
        self.work.join(format!("{}-{n}.flv", self.id))
    }

    /// Makes the video file; the pieces go only once it is complete.
    fn save(&self, into: &Path) -> Result<Saved, String> {
        let pieces = lock(&self.pieces);
        self.saved.store(true, Ordering::Relaxed);
        let saved = self.write(&pieces, into).map_err(|e| {
            log::write(&format!("recording {} not saved: {e}", self.id));
            let why = if e.kind() == io::ErrorKind::StorageFull {
                "Diskte yer kalmadığı için kayıt videoya dönüştürülemedi. Yer açıp programı yeniden başlatın, kayıt duruyor."
            } else {
                "Kayıt videoya dönüştürülemedi. Kayıt duruyor, program yeniden açılınca bir daha denenecek."
            };
            why.to_owned()
        })?;
        // The first one last: the others are found by it.
        for piece in pieces.iter().rev() {
            let _ = fs::remove_file(piece);
        }
        let _ = fs::remove_file(self.work.join(format!("{}.lock", self.id)));
        Ok(saved)
    }

    fn write(&self, pieces: &[PathBuf], into: &Path) -> io::Result<Saved> {
        fs::create_dir_all(into)?;
        let part = into.join(format!("{}.yarim", self.id));
        let result = File::create(&part).and_then(|file| {
            let mut to = BufWriter::with_capacity(1 << 20, file);
            let sound = mp4::join(pieces, video::SIZE, &mut to)?;
            to.into_inner()?.sync_all()?;
            Ok(sound)
        });
        let Ok(Some(sound)) = result else {
            let _ = fs::remove_file(&part);
            return result.map(|_| Saved::Empty);
        };
        let path = take_name(into, &name(self.id), "mp4")?;
        fs::rename(&part, &path).inspect_err(|_| {
            let _ = fs::remove_file(&path);
        })?;
        Ok(Saved::File(path, sound))
    }
}

/// The recordings with pieces or a lock still there.
fn left_behind(work: &Path) -> BTreeSet<u64> {
    let names = fs::read_dir(work).into_iter().flatten().flatten();
    let ids = names.filter_map(|entry| {
        let name = entry.file_name().into_string().ok()?;
        name.split(['-', '.']).next()?.parse().ok()
    });
    ids.collect()
}

/// By this computer's clock.
fn name(id: u64) -> String {
    let at = chrono::DateTime::from_timestamp(id.cast_signed(), 0).unwrap_or_default();
    let at = at.with_timezone(&chrono::Local);
    format!("Tahta kaydı {}", at.format("%Y-%m-%d %H.%M"))
}

/// Takes a free name with an empty file, so that no other window gets the
/// same one and nothing is ever overwritten.
pub fn take_name(into: &Path, name: &str, kind: &str) -> io::Result<PathBuf> {
    let mut path = into.join(format!("{name}.{kind}"));
    for n in 2.. {
        match File::create_new(&path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            made => return made.map(|_| path),
        }
        path = into.join(format!("{name} ({n}).{kind}"));
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

/// `%LOCALAPPDATA%\TahtaPilot\kayit`, beside the log.
pub fn work() -> PathBuf {
    log::path().with_file_name("kayit")
}

/// Keeps the computer from falling asleep as long as it lives.
struct Awake {
    #[cfg(windows)]
    _awake: Option<keepawake::KeepAwake>,
}

impl Awake {
    fn keep() -> Self {
        Self {
            #[cfg(windows)]
            _awake: keepawake::Builder::default()
                .idle(true)
                .reason("Ekran kaydı")
                .app_name("Tahta ekranı")
                .create()
                .ok(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        link::Canvas,
        pack::{Staging, tests::scratch},
    };

    /// The folder goes away with the first of them.
    fn record() -> (Staging, Record) {
        let (folder, canvas) = (scratch(), Canvas::default());
        let record = Record::new(
            vec!["olmayan-program".to_owned()],
            (folder.path().join("is"), folder.path().join("video")),
            move || Video::new(canvas.next(), Box::new(|| ())),
            Arc::new(|_, _| ()),
        );
        (folder, record)
    }

    fn text(record: &Record) -> String {
        record.strip().map_or_default(|s| s.text)
    }

    #[test]
    fn a_recording_is_stopped_then_saved() {
        let (_folder, mut r) = record();
        r.toggle(true);
        assert!(r.is_on() && !r.plays() && r.length().is_some());
        r.step(1, Step::Feed(feed::State::Playing));
        assert!(r.plays() && r.strip().is_none());
        r.toggle(false);
        assert!(
            r.ending() && r.plays(),
            "the last pictures are on their way"
        );
        assert_eq!(text(&r), "Kayıt tamamlanıyor.");
        assert_eq!(r.just_ended(), None);
        r.step(1, Step::Feed(feed::State::Ended));
        assert!(!r.is_on() && r.ending());
        assert_eq!((r.just_ended(), r.just_ended()), (Some(true), None));
        let path = PathBuf::from("Tahta kaydı.mp4");
        // An older recording's news.
        r.step(0, Step::Saved(Ok(Saved::Empty)));
        r.step(1, Step::Saved(Ok(Saved::File(path, Sound::None))));
        let said = "Kayıt hazır: Tahta kaydı.mp4 · tahtanın sesi alınamadı";
        assert_eq!(text(&r), said);
        assert!(!r.ending());
        r.expire(Instant::now() + SAVED_TIME);
        assert!(r.strip().is_none());
    }

    #[test]
    fn a_break_at_the_end_is_not_waited_for() {
        let (_folder, mut r) = record();
        r.toggle(false);
        r.step(1, Step::Feed(feed::State::Playing));
        r.step(1, Step::Feed(feed::State::Lost("Koptu.".to_owned())));
        assert!(r.is_on() && text(&r).starts_with("Koptu."));
        r.step(1, Step::Feed(feed::State::Playing));
        r.toggle(false);
        r.step(1, Step::Feed(feed::State::Lost("Koptu.".to_owned())));
        assert!(!r.is_on() && r.ending());
        // Without a picture there is nothing to wait for either.
        let (_folder, mut r) = record();
        r.toggle(false);
        r.toggle(false);
        assert!(!r.is_on() && r.ending());
    }

    #[test]
    fn closing_the_window_warns_once_and_then_finishes() {
        let (_folder, mut r) = record();
        assert!(r.may_close());
        r.toggle(false);
        assert!(!r.may_close() && r.warns());
        assert!(text(&r).starts_with("Kayıt sürüyor."));
        assert!(r.may_close());
        r.expire(Instant::now() + WARNED_TIME);
        assert!(!r.may_close());
        r.end();
        assert!(left_behind(&r.work).is_empty());
    }

    #[test]
    fn what_is_left_behind_is_saved_and_cleared_away() {
        let folder = scratch();
        let (work, into) = (folder.path().join("is"), folder.path().join("video"));
        let tape = Tape::begin(&work).unwrap();
        fs::write(tape.piece(0), crate::mp4::tests::piece(&[0, 33, 66], &[])).unwrap();
        assert!(Tape::open(&work, tape.id).is_none(), "in use");
        let id = tape.id;
        drop(tape);
        assert!(left_behind(&work).into_iter().eq([id]));
        let again = Tape::open(&work, id).unwrap();
        let Ok(Saved::File(path, Sound::None)) = again.save(&into) else {
            panic!("not saved");
        };
        assert_eq!(path, into.join(format!("{}.mp4", name(id))));
        assert!(left_behind(&work).is_empty());
        assert_eq!(fs::read_dir(&into).unwrap().count(), 1);
        // The next one in the same minute.
        let next = take_name(&into, &name(id), "mp4").unwrap();
        assert!(next.to_string_lossy().ends_with(" (2).mp4"));
    }

    /// Whatever the decoder says to it, what came is on the disk.
    #[test]
    fn the_stream_is_written_down_as_it_comes() {
        let work = scratch();
        let tape = Tape::begin(work.path()).unwrap();
        let mut recorder = Recorder {
            video: Video::new(Canvas::default(), Box::new(|| ())),
            tape: tape.clone(),
        };
        let script = recorder.script();
        assert_eq!(
            script
                .matches("--property=stream.capture.sink=true |")
                .count(),
            2
        );
        assert_eq!(script.matches("parec").count(), 2);
        assert!(script.find("grep -q PipeWire") < script.find("parec"));
        assert!(script.contains("-maxrate 1200k -bufsize 1200k"));
        assert!(!script.contains(" -i :0") && script.contains("\"$WATCH\" sh ffmpeg"));
        for word in [
            "--device",
            " -d ",
            "MONITOR",
            "SOURCE",
            "SESSION\n",
            "SCREEN\n",
        ] {
            assert!(!script.contains(word), "{word}");
        }
        let sent = crate::mp4::tests::piece(&[0, 33, 66], &[0, 21]);
        for _ in 0..2 {
            let Err(end) = recorder.play(&mut &sent[..], &|| ());
            assert!(!matches!(end, End::Done));
        }
        for n in 0..2 {
            let written = fs::read(tape.piece(n)).unwrap();
            assert!(sent.starts_with(&written));
            assert!(written.windows(3).any(|w| w == b"SET"));
        }
        // Once it is saved nothing is added.
        let _ = tape.save(&work.path().join("video"));
        let Err(end) = recorder.play(&mut &sent[..], &|| ());
        assert!(matches!(end, End::Done) && !tape.piece(0).exists());
    }

    #[test]
    fn a_disk_that_takes_nothing_is_told() {
        let folder = scratch();
        let path = folder.path().join("dosya");
        fs::write(&path, "").unwrap();
        let mut tee = Tee {
            from: &mut &[1; 9][..],
            to: BufWriter::with_capacity(1, File::open(&path).unwrap()),
            failed: None,
        };
        assert!(tee.read(&mut [0; 9]).is_err() && tee.failed.is_some());
    }

    #[test]
    fn recovered_recordings_are_told_together() {
        let (_folder, mut r) = record();
        r.step(0, Step::Found(vec![Ok(Saved::Empty)]));
        assert!(r.strip().is_none());
        let one = || Ok(Saved::File(PathBuf::from("a.mp4"), Sound::Whole));
        r.step(
            0,
            Step::Found(vec![one(), Err("Olmadı.".to_owned()), one()]),
        );
        assert_eq!(text(&r), "Yarım kalan 2 kayıt kurtarıldı.");
    }

    #[test]
    fn a_failure_keeps_the_pieces() {
        let dir = scratch();
        let folder = dir.path();
        let tape = Tape::begin(folder).unwrap();
        fs::write(tape.piece(0), crate::mp4::tests::piece(&[0], &[])).unwrap();
        *lock(&tape.pieces) = vec![tape.piece(0)];
        // A file where the folder should be.
        fs::write(folder.join("dolu"), "").unwrap();
        assert!(tape.save(&folder.join("dolu")).is_err());
        assert!(tape.piece(0).exists());
    }
}
