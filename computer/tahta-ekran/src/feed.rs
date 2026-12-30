//! A stream that flows from the board until it is turned off: the sound and
//! the smooth picture. Each has an `ssh tahta` of its own, opened again
//! whenever it ends.

use std::{
    io::{self, Read},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use crate::{
    link::{self, Running, Said},
    log,
    paint::{Strip, Tone},
};

const AGAIN_AFTER: Duration = Duration::from_secs(5);

/// `sh -c "$WATCH" sh program…` runs a program in its own place and ends it
/// when `$ASK` no longer says `$WAS`: another login has the board's screen,
/// and the next connection takes that one. No answer changes nothing.
pub const WATCH: &str = r#"export WATCH='
  while sleep 2 && kill -0 $$ 2>/dev/null; do
    now=$(eval "$ASK")
    [ "${now:-$WAS}" = "$WAS" ] || { echo ekran-degisti >&2; kill $$; break; }
  done </dev/null >/dev/null &
  exec "$@"'"#;
/// What it says then.
const MOVED: &str = "ekran-degisti";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Off,
    Opening,
    Playing,
    /// Tried again by itself.
    Lost(String),
    /// It came to the end it was given; it only has to be closed.
    Ended,
}

/// What stopped a stream; the texts are for the log.
pub enum End {
    Board(String),
    /// This computer cannot play it.
    Here(String),
    /// The next connection asks for less at once.
    Slow,
    /// All that was wanted is here.
    Done,
}

/// What follows a connection.
enum Next {
    AtOnce,
    Later(String),
    Nothing,
}

impl From<io::Error> for End {
    fn from(e: io::Error) -> Self {
        Self::Board(e.to_string())
    }
}

/// What flows, and what is done with it here.
pub trait Source: Send {
    /// The shell command that makes it on the board.
    fn script(&self) -> String;
    /// Plays until the stream ends; `started` is called once it plays.
    fn play(&mut self, from: &mut dyn Read, started: &dyn Fn()) -> Result<!, End>;
}

/// The sentences of the row over the picture.
pub struct Words {
    /// For the log.
    pub name: &'static str,
    pub opening: &'static str,
    pub lost: &'static str,
    /// This computer cannot play it.
    pub here: &'static str,
    /// What the script says on its standard error, and what that means.
    pub said: (&'static str, &'static str),
}

pub type Tell = Arc<dyn Fn(u64, State) + Send + Sync>;

pub struct Feed {
    shell: Vec<String>,
    words: &'static Words,
    source: Box<dyn Fn() -> Box<dyn Source>>,
    tell: Tell,
    /// News of an earlier stream is not for this one.
    number: u64,
    running: Option<Arc<Running>>,
    state: State,
}

impl Feed {
    pub fn new(
        shell: Vec<String>,
        words: &'static Words,
        source: impl Fn() -> Box<dyn Source> + 'static,
        tell: Tell,
    ) -> Self {
        Self {
            shell,
            words,
            source: Box::new(source),
            tell,
            number: 0,
            running: None,
            state: State::Off,
        }
    }

    pub const fn is_on(&self) -> bool {
        self.running.is_some()
    }

    pub fn plays(&self) -> bool {
        self.state == State::Playing
    }

    /// Something of its row moves by itself.
    pub fn waiting(&self) -> bool {
        self.state == State::Opening
    }

    pub fn toggle(&mut self) {
        if self.is_on() {
            return self.close();
        }
        self.number += 1;
        self.state = State::Opening;
        let shared = Arc::new(Running::default());
        self.running = Some(Arc::clone(&shared));
        let (tell, number) = (Arc::clone(&self.tell), self.number);
        let (shell, words) = (self.shell.clone(), self.words);
        let mut source = (self.source)();
        thread::spawn(move || {
            let tell = |state| {
                if !shared.is_closed() {
                    tell(number, state);
                }
            };
            keep_open(&shell, words, &mut *source, &shared, &tell);
        });
    }

    pub fn close(&mut self) {
        self.state = State::Off;
        if let Some(shared) = self.running.take() {
            shared.close();
        }
    }

    pub fn news(&mut self, number: u64, state: State) {
        if self.is_on() && number == self.number {
            self.state = state;
        }
    }

    /// For an owner that has checked already whose news it is.
    pub fn renew(&mut self, state: State) {
        self.news(self.number, state);
    }

    pub fn strip(&self) -> Option<Strip> {
        let (text, tone) = match &self.state {
            State::Off | State::Playing | State::Ended => return None,
            State::Opening => (self.words.opening.to_owned(), Tone::Busy(None)),
            State::Lost(why) => (
                format!("{why} Birkaç saniyede bir yeniden denenecek."),
                Tone::Failed,
            ),
        };
        Some(Strip {
            text,
            tone,
            buttons: &["Vazgeç"],
        })
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.close();
    }
}

fn keep_open(
    shell: &[String],
    words: &Words,
    source: &mut dyn Source,
    shared: &Running,
    tell: &dyn Fn(State),
) {
    let closed = || shared.is_closed();
    while !closed() {
        let why = match session(shell, words, source, shared, tell) {
            Next::AtOnce => {
                tell(State::Opening);
                continue;
            }
            Next::Nothing => return tell(State::Ended),
            Next::Later(why) => why,
        };
        tell(State::Lost(why));
        let until = Instant::now() + AGAIN_AFTER;
        while Instant::now() < until && !closed() {
            thread::sleep(Duration::from_millis(100));
        }
    }
}

/// One connection.
fn session(
    shell: &[String],
    words: &Words,
    source: &mut dyn Source,
    shared: &Running,
    tell: &dyn Fn(State),
) -> Next {
    let mut command = shell.to_vec();
    // A carriage return would become part of a command there.
    command.push(source.script().replace('\r', ""));
    let mut child = match link::start(&command) {
        Ok(child) => child,
        Err(e) => return Next::Later(explain(words, Some(&e), "")),
    };
    let (Some(from), Some(errors)) = (child.stdout.take(), child.stderr.take()) else {
        return Next::Later(explain(words, None, ""));
    };
    drop(child.stdin.take());
    shared.hold(child);
    let said = Said::listen(errors);
    let mut from = io::BufReader::with_capacity(64 * 1024, from);
    let Err(end) = source.play(&mut from, &|| tell(State::Playing));
    shared.end();
    let said = said.all();
    let why = match &end {
        End::Board(why) | End::Here(why) => why,
        End::Slow => "too slow",
        End::Done => "done",
    };
    if !shared.is_closed() {
        log::write(&format!("{} ended: {why}, said:\n{said}", words.name));
    }
    follows(&end, words, &said)
}

fn follows(end: &End, words: &Words, said: &str) -> Next {
    match end {
        End::Slow => Next::AtOnce,
        End::Done => Next::Nothing,
        End::Here(_) => Next::Later(words.here.to_owned()),
        // The next one shows whoever is on the screen now.
        End::Board(_) if said.contains(MOVED) => Next::AtOnce,
        End::Board(_) => Next::Later(explain(words, None, said)),
    }
}

fn explain(words: &Words, error: Option<&io::Error>, all: &str) -> String {
    let (said, means) = words.said;
    if all.contains(said) {
        return means.to_owned();
    }
    link::reason(error, all).unwrap_or(words.lost).to_owned()
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::link::lock;

    const WORDS: Words = Words {
        name: "test",
        opening: "Açılıyor.",
        lost: "Alınamıyor.",
        here: "Burada olmuyor.",
        said: ("oturum-yok", "Açık oturum yok."),
    };

    /// Slow the first time, then broken here.
    struct Twice(bool);

    impl Source for Twice {
        fn script(&self) -> String {
            String::new()
        }

        fn play(&mut self, _: &mut dyn Read, started: &dyn Fn()) -> Result<!, End> {
            started();
            if std::mem::replace(&mut self.0, true) {
                return Err(End::Here(String::new()));
            }
            Err(End::Slow)
        }
    }

    fn feed(command: &[&str], tell: Tell) -> Feed {
        let command = command.iter().map(|s| (*s).to_owned()).collect();
        let source = || Box::new(Twice(false)) as Box<dyn Source>;
        Feed::new(command, &WORDS, source, tell)
    }

    #[test]
    fn a_slow_stream_comes_back_at_once_and_a_broken_one_says_why() {
        let (heard, news) = std::sync::mpsc::channel();
        let heard = Mutex::new(heard);
        let program = std::env::current_exe().unwrap();
        // Any program that starts will do: this one, listing no tests.
        let command = [program.to_str().unwrap(), "--list", "--exact"];
        let tell = move |_, state| {
            let _ = lock(&heard).send(state);
        };
        let mut feed = feed(&command, Arc::new(tell));
        feed.toggle();
        let next = || news.recv_timeout(Duration::from_secs(20)).unwrap();
        let all: Vec<State> = std::iter::repeat_with(next).take(4).collect();
        let lost = State::Lost("Burada olmuyor.".to_owned());
        assert_eq!(all, [State::Playing, State::Opening, State::Playing, lost]);
        feed.close();
    }

    #[test]
    fn another_login_on_the_screen_is_no_failure() {
        let next = |said| follows(&End::Board("the end".to_owned()), &WORDS, said);
        assert!(matches!(next("ekran-degisti\n"), Next::AtOnce));
        assert!(matches!(next(""), Next::Later(why) if why == "Alınamıyor."));
    }

    #[test]
    fn old_news_changes_nothing_and_the_row_says_what_is_wrong() {
        let mut feed = feed(&["yok-boyle-bir-program"], Arc::new(|_, _| {}));
        assert!(feed.strip().is_none());
        feed.news(0, State::Playing);
        assert_eq!(feed.state, State::Off);
        feed.toggle();
        assert!(feed.is_on() && feed.waiting());
        feed.news(1, State::Lost(explain(&WORDS, None, "oturum-yok\n")));
        let text = feed.strip().unwrap().text;
        assert!(text.starts_with("Açık oturum yok."), "{text}");
        feed.news(1, State::Playing);
        assert!(feed.strip().is_none() && feed.plays());
        feed.toggle();
        assert!(!feed.is_on());
        feed.toggle();
        feed.news(1, State::Playing);
        assert_eq!(feed.state, State::Opening);
    }
}
