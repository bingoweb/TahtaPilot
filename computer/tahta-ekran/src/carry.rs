//! Carries files between this computer and the board, each time through an
//! `ssh tahta` of its own, so the screen's connection is not held up.
//! Nothing is installed on the board for it: the command below does the work
//! there, as the user whose session is on its screen. A Windows board has no
//! such shell: it reads the first line of the command, a comment to Pardus.

use std::{
    io::{self, BufRead as _, BufReader, BufWriter, Read, Write},
    path::PathBuf,
    process::Child,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use crate::{
    link::{self, Said, lock},
    log,
    pack::{self, Error, Staging, short},
};

const TELL_EVERY: Duration = Duration::from_millis(150);

/// Unpacks standard input on the desktop of whoever is logged in. Files
/// appear there only whole: first all of them in a hidden folder, then each
/// under a free name. Writes the names it gave. `mv -n` also keeps a file that
/// appeared a moment ago; it then leaves ours where it was, so the next name is
/// tried.
const TO_DESKTOP: &str = r#"s=$(loginctl show-seat seat0 -p ActiveSession --value); u=
[ "$(loginctl show-session "$s" -p Class --value)" = user ] && u=$(loginctl show-session "$s" -p Name --value)
[ -n "$u" ] || { echo tp:oturum >&2; exit 3; }
cd /; exec runuser -u "$u" -- sh -c '"#;

/// The same into the folder `$d`, as whom it belongs to.
const TO_FOLDER: &str = r#"[ -d "$d" ] || { echo tp:klasor >&2; exit 4; }
u=$(stat -Lc %U -- "$d"); id -u "$u" >/dev/null 2>&1 || u=root
cd /; exec runuser -u "$u" -- sh -c '"#;

const UNPACK: &str = r#"set -eu
d=${1:-}
[ -n "$d" ] || d=$(xdg-user-dir DESKTOP 2>/dev/null) || d=
[ -n "$d" ] || d=$HOME/Desktop
mkdir -p "$d"; cd "$d"
t=$(mktemp -d .tahtapilot-XXXXXX)
clean() { rm -rf "$t"; }
trap clean EXIT; trap "exit 1" HUP INT TERM PIPE
LC_ALL=C.UTF-8 tar -x --no-same-owner -C "$t"
[ -e "$t/.tp-tamam" ] || { echo tp:yarim >&2; exit 5; }
rm "$t/.tp-tamam"
for p in "$t"/* "$t"/.[!.]* "$t"/..?*; do
  [ -e "$p" ] || [ -L "$p" ] || continue
  n=${p##*/}; b=$n; e=; i=1
  if [ ! -d "$p" ]; then case $n in ?*.*) b=${n%.*}; e=.${n##*.};; esac; fi
  while [ -e "$p" ] || [ -L "$p" ]; do
    while [ -e "$n" ] || [ -L "$n" ]; do i=$((i+1)); n="$b ($i)$e"; done
    mv -nT -- "$p" "$n" || [ -e "$n" ] || exit 1
  done
  printf "%s\n" "$n"
done"#;

/// Reads paths from standard input, one a line and without the first slash;
/// writes their size on a line and then the files as a tar stream. Links are
/// followed; `find` leaves out the broken ones, at which tar would give up.
const FROM_BOARD: &str = r#"# tahtapilot-al
cd / || exit 1; l=$(cat)
printf '%s\n' "$l" | while IFS= read -r p; do [ -e "./$p" ] || exit 4; done || { echo tp:yok >&2; exit 4; }
printf '%s\n' "$l" | tr '\n' '\0' | du -scbL --files0-from=- 2>/dev/null | tail -n 1 | cut -f 1
export LC_ALL=C.UTF-8
printf '%s\n' "$l" | tr '\n' '\0' | find -L -files0-from - \( -type f -o -type d \) -print0 |
  tar -c -h --no-recursion --hard-dereference --ignore-failed-read --null -T -"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// These files of this computer, to a folder of the board or else its
    /// desktop.
    ToBoard(Vec<PathBuf>, Option<String>),
    /// These files of this computer to the desktop of one of several boards.
    ToOther {
        paths: Vec<PathBuf>,
        to: Target,
        /// Which sending it is of: one has a job for each board.
        sending: u64,
    },
    /// These paths on the board, to this computer's downloads.
    FromBoard(Vec<String>),
}

/// A board that is chosen on the page of all boards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub name: String,
    /// Runs a command there; it is given as the last argument.
    pub shell: Vec<String>,
}

impl Job {
    /// The file's name, or how many there are.
    pub fn title(&self) -> String {
        let (count, first) = match self {
            Self::ToBoard(paths, _) | Self::ToOther { paths, .. } => {
                (paths.len(), paths.first().map(|p| pack::display_name(p)))
            }
            Self::FromBoard(paths) => (
                paths.len(),
                paths
                    .first()
                    .and_then(|p| p.rsplit('/').next())
                    .map(str::to_owned),
            ),
        };
        match first {
            Some(name) if count == 1 => short(&name),
            _ => format!("{count} öğe"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Moved {
        done: u64,
        total: u64,
    },
    Arrived {
        /// Names on the board's desktop, or paths here.
        files: Vec<PathBuf>,
        /// Something inside a folder was left out.
        partly: bool,
    },
    Failed(String),
}

#[derive(Default)]
struct Shared {
    child: Mutex<Option<Child>>,
    cancelled: AtomicBool,
}

/// A running transfer; it ends when this is dropped.
pub struct Carrier {
    shared: Arc<Shared>,
    thread: thread::JoinHandle<()>,
}

impl Carrier {
    /// `shell` runs a command on the board; it is given as the last argument.
    /// After `Arrived` or `Failed` nothing more is told.
    pub fn start(
        shell: Vec<String>,
        job: Job,
        into: PathBuf,
        tell: impl Fn(Step) + Send + Sync + 'static,
    ) -> Self {
        let shared = Arc::new(Shared::default());
        let for_window = Arc::clone(&shared);
        let thread = thread::spawn(move || {
            let outcome = match job {
                Job::ToBoard(paths, to) => to_board(shell, &paths, to.as_deref(), &shared, &tell),
                Job::ToOther { paths, to, .. } => to_board(to.shell, &paths, None, &shared, &tell),
                Job::FromBoard(paths) => from_board(shell, &paths, &into, &shared, &tell),
            };
            if shared.cancelled.load(Ordering::Relaxed) {
                return;
            }
            tell(match outcome {
                Ok((files, partly)) => Step::Arrived { files, partly },
                Err(why) => Step::Failed(why),
            });
        });
        Self {
            shared: for_window,
            thread,
        }
    }

    /// Waits until it has cleared away what was half done, but not past
    /// `until`.
    pub fn wait(&self, until: Instant) {
        while !self.finished() && Instant::now() < until {
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// Nothing of it runs any more.
    pub fn finished(&self) -> bool {
        self.thread.is_finished()
    }

    pub fn cancel(&self) {
        self.shared.cancelled.store(true, Ordering::Relaxed);
        kill(&self.shared);
    }
}

impl Drop for Carrier {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn kill(shared: &Shared) {
    if let Some(child) = lock(&shared.child).as_mut() {
        let _ = child.kill();
    }
}

/// Counts the bytes that pass and tells of them now and then.
struct Counted<'a, T> {
    inner: T,
    done: u64,
    total: u64,
    told: Instant,
    tell: &'a dyn Fn(Step),
}

impl<'a, T> Counted<'a, T> {
    fn new(inner: T, total: u64, tell: &'a dyn Fn(Step)) -> Self {
        Self {
            inner,
            done: 0,
            total,
            told: Instant::now(),
            tell,
        }
    }

    fn count(&mut self, n: usize) {
        self.done += n as u64;
        if self.told.elapsed() >= TELL_EVERY {
            self.told = Instant::now();
            (self.tell)(Step::Moved {
                done: self.done.min(self.total),
                total: self.total,
            });
        }
    }
}

impl<T: Write> Write for Counted<'_, T> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(b)?;
        self.count(n);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl<T: Read> Read for Counted<'_, T> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(b)?;
        self.count(n);
        Ok(n)
    }
}

/// The command that takes the files in on the board.
fn receiver(into: Option<&str>) -> String {
    // A name with a line break would leave the comment.
    let folder = into.filter(|f| !f.chars().any(char::is_control));
    let folder = folder.map_or_else(String::new, |f| format!(" {f}"));
    let script = into.map_or_else(
        || format!("{TO_DESKTOP}{UNPACK}'"),
        |folder| {
            let folder = folder.replace('\'', r"'\''");
            format!("d='{folder}'\n{TO_FOLDER}{UNPACK}' sh \"$d\"")
        },
    );
    format!("# tahtapilot-koy{folder}\n{script}")
}

fn to_board(
    shell: Vec<String>,
    paths: &[PathBuf],
    into: Option<&str>,
    shared: &Shared,
    tell: &dyn Fn(Step),
) -> Result<(Vec<PathBuf>, bool), String> {
    let (items, skipped) = match pack::collect(paths, &shared.cancelled) {
        Ok(collected) => collected,
        Err(Error::File(why)) => return Err(why),
        Err(Error::Stream(e)) => return Err(e.to_string()),
    };
    let total = items.iter().map(|i| i.size).sum();
    let sent = items.iter().filter(|i| i.is_top()).count();
    // Its tar also warns of things that cost nothing, such as a clock that
    // runs behind; a file it could not write is a failure there.
    let (names, _) = over(
        shell,
        &receiver(into),
        shared,
        |to, from| {
            // Dropping the pipe ends the stream; only then the names come.
            let to = Counted::new(BufWriter::with_capacity(64 * 1024, to), total, tell);
            pack::pack(&items, to)?;
            let names = from.lines().collect::<io::Result<Vec<_>>>();
            Ok(names
                .map_err(Error::Stream)?
                .into_iter()
                .map(PathBuf::from)
                .collect::<Vec<_>>())
        },
        |names| {
            if names.len() == sent {
                return Ok(names);
            }
            log::write(&format!("{sent} sent, arrived: {names:?}"));
            Err("Tahtada dosya işlemi yapılamadı.".to_owned())
        },
    )?;
    Ok((names, skipped))
}

fn from_board(
    shell: Vec<String>,
    paths: &[String],
    into: &std::path::Path,
    shared: &Shared,
    tell: &dyn Fn(Step),
) -> Result<(Vec<PathBuf>, bool), String> {
    let chosen = outermost(paths);
    let names = entry_names(&chosen);
    let unwritable = |e: io::Error| {
        log::write(&format!("{}: {e}", into.display()));
        "İndirilenler klasörüne yazılamadı.".to_owned()
    };
    let staging = Staging::new(into).map_err(unwritable)?;
    over(
        shell,
        FROM_BOARD,
        shared,
        |mut to, mut from| {
            to.write_all((chosen.join("\n") + "\n").as_bytes())
                .map_err(Error::Stream)?;
            drop(to);
            let mut size = String::new();
            from.read_line(&mut size).map_err(Error::Stream)?;
            let total = size.trim().parse().unwrap_or(0);
            pack::unpack(Counted::new(from, total, tell), &names, &staging)
        },
        // Only now is it certain that nothing is missing.
        |()| staging.deliver(&names, into).map_err(unwritable),
    )
}

/// What the `chosen` paths are called in the board's stream. A Windows path
/// has no first slash, and tar leaves out the drive's colon.
fn entry_names(chosen: &[String]) -> Vec<String> {
    let name = |p: &String| match p.as_bytes() {
        [letter, b':'] | [letter, b':', b'/', ..] if letter.is_ascii_alphabetic() => {
            p.replacen(':', "", 1)
        }
        _ => p.clone(),
    };
    chosen.iter().map(name).collect()
}

/// The paths without their slashes at both ends, and without those that lie
/// in another one: they come with it.
fn outermost(paths: &[String]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for path in paths.iter().map(|p| p.trim_matches('/')) {
        let lies_in = |inner: &str, outer: &str| {
            inner
                .strip_prefix(outer)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        if !kept.iter().any(|k| lies_in(path, k)) {
            kept.retain(|k| !lies_in(k, path));
            kept.push(path.to_owned());
        }
    }
    kept
}

type Output = BufReader<std::process::ChildStdout>;

/// Runs `script` on the board and lets `work` talk to it; `finish` comes
/// after the board has said that all went well. The flag is whether its tar
/// had something to complain about all the same.
fn over<T, U>(
    mut shell: Vec<String>,
    script: &str,
    shared: &Shared,
    work: impl FnOnce(std::process::ChildStdin, Output) -> Result<T, Error>,
    finish: impl FnOnce(T) -> Result<U, String>,
) -> Result<(U, bool), String> {
    // A carriage return would become part of a command there.
    shell.push(script.replace('\r', ""));
    let mut child = link::start(&shell).map_err(|e| explain(Some(&e), ""))?;
    let (Some(to), Some(from), Some(errors)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        return Err(explain(None, ""));
    };
    lock(&shared.child).replace(child);
    // Cancelled while the program was starting.
    if shared.cancelled.load(Ordering::Relaxed) {
        kill(shared);
    }
    let said = Said::listen(errors);
    let worked = work(to, BufReader::with_capacity(64 * 1024, from));
    if matches!(worked, Err(Error::File(_))) {
        // This side gives up: the board would wait for the rest.
        kill(shared);
    }
    let status = wait(shared);
    let said = said.all();
    match worked {
        Err(Error::File(why)) => Err(why),
        Ok(done) if status.is_some_and(|s| s.success()) => {
            let partly = said.contains("tar: ") || said.contains("find: ");
            if partly {
                log::write(&format!("files carried in part, said:\n{said}"));
            }
            finish(done).map(|done| (done, partly))
        }
        worked => {
            let error = worked.err().and_then(|e| match e {
                Error::Stream(e) => Some(e),
                Error::File(_) => None,
            });
            if !shared.cancelled.load(Ordering::Relaxed) {
                log::write(&format!(
                    "files not carried, {status:?}, error: {error:?}, said:\n{said}"
                ));
            }
            Err(explain(None, &said))
        }
    }
}

/// Waits without holding the lock, so that cancelling still works.
fn wait(shared: &Shared) -> Option<std::process::ExitStatus> {
    loop {
        let status = lock(&shared.child).as_mut()?.try_wait();
        match status {
            Ok(Some(status)) => {
                lock(&shared.child).take();
                return Some(status);
            }
            Ok(None) => {}
            Err(_) => return None,
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn explain(error: Option<&io::Error>, said: &str) -> String {
    let text = if said.contains("tp:oturum") {
        "Tahtada oturum açık değil."
    } else if said.contains("tp:klasor") {
        "Klasör artık tahtada değil."
    } else if said.contains("tp:yok") {
        "Dosya artık tahtada değil."
    } else if said.contains("tp:okunamadi") {
        "Tahtada açılamadı: başka bir programda açık ya da izin yok."
    } else if said.contains("No space left") {
        "Tahtada yer kalmadı."
    } else if ["tar: ", "mktemp: ", "mkdir: ", "mv: "]
        .iter()
        .any(|tool| said.contains(tool))
    {
        // Its "Permission denied" is not about this computer's key.
        "Tahtada dosya işlemi yapılamadı."
    } else {
        link::reason(error, said).unwrap_or("Tahtayla bağlantı kesildi.")
    };
    text.to_owned()
}

/// The paths in text copied on the board: its file manager copies files as
/// their full paths, one a line. Anything else is only text.
pub fn copied_paths(text: &str) -> Option<Vec<String>> {
    let lines: Vec<&str> = text.lines().collect();
    let all = lines.iter().all(|line| {
        let parts: Vec<&str> = line.split('/').collect();
        // `/home/…/ödev.pdf`, but not `/`, `/etc`, `//` or `/a/../b`.
        parts.len() >= 3
            && parts[0].is_empty()
            && parts[1..]
                .iter()
                .all(|p| !p.is_empty() && *p != "." && *p != "..")
    });
    (all && !lines.is_empty() && lines.len() <= 1000)
        .then(|| lines.into_iter().map(str::to_owned).collect())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn only_paths_are_taken_for_files() {
        let paths = copied_paths("/home/a/Masaüstü/ödev 1.pdf\n/home/a/b").unwrap();
        assert_eq!(paths, ["/home/a/Masaüstü/ödev 1.pdf", "/home/a/b"]);
        for text in [
            "",
            "ödev",
            "/",
            "/etc",
            "//a/b",
            "/a/../b",
            "/a/b/",
            "/home/a\nve sonra",
            "ve/veya/ya",
        ] {
            assert_eq!(copied_paths(text), None, "{text:?}");
        }
    }

    #[test]
    fn a_windows_board_is_told_in_the_first_line_what_is_meant() {
        let first = |s: &str| s.lines().next().unwrap().to_owned();
        assert_eq!(first(&receiver(None)), "# tahtapilot-koy");
        assert_eq!(
            first(&receiver(Some("C:/Users/a/Desktop"))),
            "# tahtapilot-koy C:/Users/a/Desktop"
        );
        // Nothing of a folder's name ever runs on Pardus.
        assert_eq!(
            first(&receiver(Some("/tmp/a\nrm -rf x"))),
            "# tahtapilot-koy"
        );
        assert_eq!(first(FROM_BOARD), "# tahtapilot-al");
        // As the Files page writes it: from the sidebar and from the drives.
        let paths = vec!["C:/a/b.txt".to_owned(), "/D:/c".to_owned()];
        assert_eq!(entry_names(&outermost(&paths)), ["C/a/b.txt", "D/c"]);
        let paths = vec!["/home/a/b:c".to_owned()];
        assert_eq!(entry_names(&outermost(&paths)), ["home/a/b:c"]);
    }

    #[test]
    fn what_lies_in_a_copied_folder_is_not_fetched_twice() {
        let kept = |paths: &[&str]| {
            let paths: Vec<_> = paths.iter().map(|p| (*p).to_owned()).collect();
            outermost(&paths)
        };
        assert_eq!(kept(&["/h/k/b", "/h/k", "/h/k2"]), ["h/k", "h/k2"]);
        assert_eq!(kept(&["/h/k", "/h/k/b", "/h/k"]), ["h/k"]);
    }

    #[test]
    fn jobs_are_named_by_their_file_or_their_number() {
        let to = |names: &[&str]| Job::ToBoard(names.iter().map(PathBuf::from).collect(), None);
        assert_eq!(to(&["x/ödev.pdf"]).title(), "ödev.pdf");
        assert_eq!(to(&["a", "b", "c"]).title(), "3 öğe");
        let from = Job::FromBoard(vec!["/home/a/ödev.pdf".to_owned()]);
        assert_eq!(from.title(), "ödev.pdf");
    }

    #[test]
    fn failures_are_plain_sentences() {
        for (said, want) in [
            ("tp:oturum\n", "Tahtada oturum açık değil."),
            ("tp:yok\n", "Dosya artık tahtada değil."),
            (
                "tp:okunamadi\n",
                "Tahtada açılamadı: başka bir programda açık ya da izin yok.",
            ),
            (
                "tar: a: Cannot write: No space left on device",
                "Tahtada yer kalmadı.",
            ),
            (
                "tar: a: Cannot open: Permission denied",
                "Tahtada dosya işlemi yapılamadı.",
            ),
            (
                "tp-tunel: tahta şu an tünele bağlı değil",
                "Tahta kapalı ya da internete bağlı değil.",
            ),
            ("", "Tahtayla bağlantı kesildi."),
        ] {
            assert_eq!(explain(None, said), want);
        }
        let missing = io::Error::from(io::ErrorKind::NotFound);
        assert!(explain(Some(&missing), "").contains("ssh programı"));
    }

    /// The scripts themselves, where there is a shell with GNU tools.
    #[cfg(target_os = "linux")]
    mod on_linux {
        use super::*;
        use crate::pack::tests::scratch;
        use std::{fs, sync::mpsc};

        fn finish(shell: &[&str], job: Job, into: PathBuf) -> Step {
            let (told, steps) = mpsc::channel();
            let shell = shell.iter().map(|s| (*s).to_owned()).collect();
            let carrier = Carrier::start(shell, job, into, move |step| {
                let _ = told.send(step);
            });
            let last = steps
                .iter()
                .find(|s| !matches!(s, Step::Moved { .. }))
                .unwrap();
            drop(carrier);
            last
        }

        /// What runs as the logged-in user, with a home of its own.
        fn unpack(home: &std::path::Path, stream: &[u8]) -> (bool, String) {
            let mut child = std::process::Command::new("sh")
                .args(["-c", UNPACK])
                .env("HOME", home)
                .env("PATH", "/usr/bin:/bin")
                .env_remove("XDG_CONFIG_HOME")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap();
            child.stdin.take().unwrap().write_all(stream).unwrap();
            let out = child.wait_with_output().unwrap();
            (out.status.success(), String::from_utf8(out.stdout).unwrap())
        }

        #[test]
        fn the_desktop_gets_whole_files_under_free_names() {
            let (from, home) = (scratch(), scratch());
            let config = home.path().join(".config");
            fs::create_dir(&config).unwrap();
            fs::write(
                config.join("user-dirs.dirs"),
                "XDG_DESKTOP_DIR=\"$HOME/Desktop\"\n",
            )
            .unwrap();
            let desktop = home.path().join("Desktop");
            fs::create_dir(&desktop).unwrap();
            fs::write(desktop.join("ödev ı.pdf"), "older").unwrap();
            let folder = from.path().join("3.sınıf");
            fs::create_dir(&folder).unwrap();
            fs::write(folder.join("a"), "a").unwrap();
            fs::write(from.path().join("ödev ı.pdf"), "newer").unwrap();
            fs::write(from.path().join(".gizli"), "").unwrap();
            fs::write(from.path().join("..notlar.pdf"), "").unwrap();
            fs::write(from.path().join("-a b.txt"), "").unwrap();
            let paths = [
                "3.sınıf",
                "ödev ı.pdf",
                ".gizli",
                "..notlar.pdf",
                "-a b.txt",
            ]
            .map(|n| from.path().join(n));
            let (items, _) = pack::collect(&paths, &AtomicBool::new(false)).unwrap();
            let mut stream = Vec::new();
            pack::pack(&items, &mut stream).unwrap();

            let (ok, names) = unpack(home.path(), &stream);
            assert!(ok);
            assert_eq!(
                names,
                "-a b.txt\n3.sınıf\nödev ı (2).pdf\n.gizli\n..notlar.pdf\n"
            );
            let read = |name: &str| fs::read_to_string(desktop.join(name)).unwrap();
            assert_eq!(read("ödev ı.pdf"), "older");
            assert_eq!(read("ödev ı (2).pdf"), "newer");
            assert_eq!(read("3.sınıf/a"), "a");

            // Cut anywhere, even between two files: nothing appears.
            let count = || fs::read_dir(&desktop).unwrap().count();
            let before = count();
            for cut in [0, 512, 1024, 1536, 2048, 2100, stream.len() / 2] {
                assert!(!unpack(home.path(), &stream[..cut]).0, "{cut}");
                assert_eq!(count(), before, "{cut}");
            }
        }

        /// The whole way to the desktop, with stand-ins for the two programs
        /// that need a real login. Nobody is logged in without `user`.
        fn send(
            home: &std::path::Path,
            user: &str,
            paths: Vec<PathBuf>,
            to: Option<&std::path::Path>,
        ) -> Step {
            use std::os::unix::fs::PermissionsExt as _;
            let bin = scratch();
            for (name, script) in [
                (
                    "loginctl",
                    format!(
                        "case \"$*\" in *ActiveSession*) echo 4;; \
                         'show-session 4 -p Class --value') echo {};; \
                         'show-session 4 -p Name --value') echo {user};; esac",
                        if user.is_empty() { "greeter" } else { "user" }
                    ),
                ),
                (
                    "runuser",
                    format!("[ \"$1 $2 $3\" = '-u {user} --' ] || exit 9; shift 3; exec \"$@\""),
                ),
            ] {
                let path = bin.path().join(name);
                fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            }
            let path = format!("PATH={}:/usr/bin:/bin", bin.path().display());
            let home = format!("HOME={}", home.display());
            let shell = ["env", &path, &home, "sh", "-c"];
            let to = to.map(|t| t.to_str().unwrap().to_owned());
            finish(&shell, Job::ToBoard(paths, to), PathBuf::new())
        }

        #[test]
        fn files_go_to_the_chosen_folder_as_its_owner() {
            let (from, home) = (scratch(), scratch());
            let file = from.path().join("ödev.pdf");
            fs::write(&file, "yeni").unwrap();
            let folder = home.path().join("Ali'nin $HOME \"klasörü\"");
            fs::create_dir(&folder).unwrap();
            fs::write(folder.join("ödev.pdf"), "eski").unwrap();
            let me = std::process::Command::new("id")
                .arg("-un")
                .output()
                .unwrap();
            let me = String::from_utf8(me.stdout).unwrap();
            let step = send(home.path(), me.trim(), vec![file.clone()], Some(&folder));
            assert!(matches!(step, Step::Arrived { .. }), "{step:?}");
            let read = |name: &str| fs::read_to_string(folder.join(name)).unwrap();
            assert_eq!(
                (read("ödev (2).pdf"), read("ödev.pdf")),
                ("yeni".into(), "eski".into())
            );
            let gone = home.path().join("yok");
            let step = send(home.path(), me.trim(), vec![file], Some(&gone));
            assert_eq!(step, Step::Failed("Klasör artık tahtada değil.".to_owned()));
            assert!(!gone.exists());
        }

        #[test]
        fn files_go_to_the_desktop_of_who_is_logged_in() {
            let (from, home) = (scratch(), scratch());
            let file = from.path().join("ödev.pdf");
            fs::write(&file, "içerik").unwrap();
            // The board's clock runs behind: tar warns, nothing is missing.
            let later = std::time::SystemTime::now() + Duration::from_hours(24);
            let opened = fs::File::options().write(true).open(&file).unwrap();
            opened.set_modified(later).unwrap();
            let arrived = |partly, name: &str| Step::Arrived {
                files: vec![name.into()],
                partly,
            };
            let step = send(home.path(), "etapadmin", vec![file.clone()], None);
            assert_eq!(step, arrived(false, "ödev.pdf"));
            let there = home.path().join("Desktop/ödev.pdf");
            assert_eq!(fs::read_to_string(there).unwrap(), "içerik");

            let folder = from.path().join("k");
            fs::create_dir(&folder).unwrap();
            std::os::unix::fs::symlink("..", folder.join("geri")).unwrap();
            let step = send(home.path(), "etapadmin", vec![folder], None);
            assert_eq!(step, arrived(true, "k"));

            // A board that ends well but names nothing has delivered nothing.
            let silent = ["sh", "-c", "cat >/dev/null"];
            let step = finish(
                &silent,
                Job::ToBoard(vec![file.clone()], None),
                PathBuf::new(),
            );
            assert!(matches!(step, Step::Failed(_)));

            let step = send(home.path(), "", vec![file], None);
            assert_eq!(step, Step::Failed("Tahtada oturum açık değil.".to_owned()));
        }

        #[test]
        fn the_boards_files_arrive_here() {
            let (board, into) = (scratch(), scratch());
            let folder = board.path().join("klasör ş");
            fs::create_dir(&folder).unwrap();
            fs::write(folder.join("ışık.txt"), "içerik").unwrap();
            fs::write(board.path().join("-a b.txt"), "tire").unwrap();
            let path = |n: &str| board.path().join(n).to_str().unwrap().to_owned();
            let job = Job::FromBoard(vec![path("klasör ş"), path("-a b.txt")]);
            let step = finish(&["sh", "-c"], job, into.path().to_owned());
            let here = |n: &str| into.path().join(n);
            assert_eq!(
                step,
                Step::Arrived {
                    files: vec![here("klasör ş"), here("-a b.txt")],
                    partly: false
                }
            );
            assert_eq!(
                fs::read_to_string(here("klasör ş/ışık.txt")).unwrap(),
                "içerik"
            );

            std::os::unix::fs::symlink("nowhere", folder.join("kopuk")).unwrap();
            let job = Job::FromBoard(vec![path("klasör ş")]);
            let step = finish(&["sh", "-c"], job, into.path().to_owned());
            let files = vec![here("klasör ş (2)")];
            assert_eq!(
                step,
                Step::Arrived {
                    files,
                    partly: false
                }
            );
            assert!(here("klasör ş (2)/ışık.txt").is_file());

            // A link back to its own folder is left out, and that is said.
            fs::create_dir(board.path().join("d")).unwrap();
            std::os::unix::fs::symlink(".", board.path().join("d/geri")).unwrap();
            let job = Job::FromBoard(vec![path("d")]);
            let step = finish(&["sh", "-c"], job, into.path().to_owned());
            let files = vec![here("d")];
            assert_eq!(
                step,
                Step::Arrived {
                    files,
                    partly: true
                }
            );

            let gone = Job::FromBoard(vec![path("yok"), path("-a b.txt")]);
            let step = finish(&["sh", "-c"], gone, into.path().to_owned());
            assert_eq!(step, Step::Failed("Dosya artık tahtada değil.".to_owned()));
            assert_eq!(fs::read_dir(into.path()).unwrap().count(), 4);
        }
    }

    /// It goes to the board between single quotes.
    #[test]
    fn the_script_has_no_single_quote() {
        assert!(!UNPACK.contains('\''));
    }

    /// Not a test: a program that runs for a while, whatever it is told.
    #[test]
    #[ignore = "only for the tests that start it"]
    fn sleeper() {
        thread::sleep(Duration::from_secs(30));
    }

    /// The command that runs it.
    pub fn sleeping() -> Vec<String> {
        let own = std::env::current_exe().unwrap();
        let own = own.to_str().unwrap();
        [own, "--ignored", "--exact", "carry::tests::sleeper"]
            .map(str::to_owned)
            .to_vec()
    }

    #[test]
    fn cancelling_ends_the_program_and_says_nothing() {
        let into = pack::tests::scratch();
        let (told, steps) = std::sync::mpsc::channel();
        let carrier = Carrier::start(
            sleeping(),
            Job::FromBoard(vec!["/a/b".to_owned()]),
            into.path().to_owned(),
            move |step| {
                let _ = told.send(step);
            },
        );
        while lock(&carrier.shared.child).is_none() {
            thread::sleep(Duration::from_millis(5));
        }
        let half_done = || std::fs::read_dir(into.path()).unwrap().count();
        assert_eq!(half_done(), 1);
        carrier.cancel();
        carrier.wait(Instant::now() + Duration::from_secs(10));
        assert_eq!(half_done(), 0);
        let end = steps.try_recv();
        assert_eq!(end, Err(std::sync::mpsc::TryRecvError::Disconnected));
    }
}
