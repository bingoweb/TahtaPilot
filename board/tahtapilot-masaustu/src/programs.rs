//! The session's own programs (Step 5.1: `gio`, `xdg-mime`, `pactl`,
//! `cinnamon-screensaver-command` present): opening files and links in
//! their default programs, launching installed programs, the volume, the
//! screen lock. Every program runs from a fixed argument list, never a
//! shell.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;
use tp_protocol::v2::Audio;

/// A helper that does not answer in this time is killed.
const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_OUTPUT: usize = 8 * 1024;

/// What the agent asks of the session; tests replace it.
pub trait Programs: Send + Sync + 'static {
    /// Opens a file or an http(s) URL in its default program.
    fn open(&self, target: &str) -> impl Future<Output = Result<(), String>> + Send;
    /// The `.desktop` id that opens `mime`.
    fn default_for(&self, mime: &str) -> impl Future<Output = Option<String>> + Send;
    /// Starts an installed program by its `.desktop` file.
    fn launch(&self, desktop: &Path) -> impl Future<Output = Result<(), String>> + Send;
    /// Where `<id>.desktop` is installed, if it is.
    fn find_app(&self, id: &str) -> impl Future<Output = Option<PathBuf>> + Send;
    fn audio(&self) -> impl Future<Output = Option<Audio>> + Send;
    fn set_volume(&self, percent: u8) -> impl Future<Output = Result<(), String>> + Send;
    fn set_muted(&self, muted: bool) -> impl Future<Output = Result<(), String>> + Send;
    fn lock(&self) -> impl Future<Output = Result<(), String>> + Send;
    /// Writes the pairing QR where only this user reads it and returns its
    /// path; a newer QR replaces the file in one step.
    fn save_qr(&self, png: Vec<u8>) -> impl Future<Output = Result<String, String>> + Send;
}

/// The real session.
pub struct Session {
    /// Where `.desktop` files are looked for, in order.
    pub app_dirs: Vec<PathBuf>,
    /// `$XDG_RUNTIME_DIR/tahtapilot`: the QR goes there.
    pub runtime: Option<PathBuf>,
    /// `$XDG_CONFIG_HOME` or `~/.config`.
    pub config: Option<PathBuf>,
}

impl Session {
    /// `$XDG_DATA_HOME` (or `~/.local/share`) first, then `$XDG_DATA_DIRS`
    /// (or `/usr/local/share:/usr/share`), each with `applications`.
    #[must_use]
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Self {
        let mut dirs = Vec::new();
        let home = get("XDG_DATA_HOME")
            .filter(|d| d.starts_with('/'))
            .or_else(|| get("HOME").map(|h| format!("{h}/.local/share")));
        dirs.extend(home);
        let data = get("XDG_DATA_DIRS")
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        dirs.extend(
            data.split(':')
                .filter(|d| d.starts_with('/'))
                .map(str::to_owned),
        );
        Self {
            app_dirs: dirs
                .into_iter()
                .map(|d| Path::new(&d).join("applications"))
                .collect(),
            runtime: get("XDG_RUNTIME_DIR")
                .filter(|d| d.starts_with('/'))
                .map(|d| Path::new(&d).join("tahtapilot")),
            config: get("XDG_CONFIG_HOME")
                .filter(|d| d.starts_with('/'))
                .or_else(|| get("HOME").map(|h| format!("{h}/.config")))
                .map(PathBuf::from),
        }
    }

    /// Answers VLC's first-run question for a user who has no VLC settings
    /// yet. It is a modal English dialog over the video that takes every key,
    /// so the phone can neither fill the screen nor close the program
    /// (measured 2026-12-17). VLC's network lookups stay off, its default;
    /// settings the user already has are never touched.
    ///
    /// # Errors
    /// The settings folder cannot be written.
    pub fn settle_vlc(&self) -> std::io::Result<()> {
        use std::io::Write as _;
        let Some(dir) = self.config.as_ref().map(|c| c.join("vlc")) else {
            return Ok(());
        };
        std::fs::create_dir_all(&dir)?;
        match std::fs::File::create_new(dir.join("vlcrc")) {
            Ok(mut file) => file.write_all(b"[qt]\nqt-privacy-ask=0\n"),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
            Err(e) => Err(e),
        }
    }
}

/// Opens a sent file or a link in its default program. `LibreOffice` asks about
/// the documents an earlier power cut left open before it shows the new one,
/// and that window takes the phone's keys; with this variable it goes straight
/// to the file and asks at its next ordinary start (measured on the board
/// with 7.4, 2026-12-19). Other programs do not know the variable.
fn opener(target: &str) -> Command {
    let mut gio = Command::new("gio");
    gio.args(["open", target]).env("OOO_DISABLE_RECOVERY", "1");
    gio
}

/// Runs a program that starts another one (`gio open`, `gio launch`) and
/// waits for its exit only: the started program would inherit a stdout pipe
/// and keep it open, so nothing is read from it. The started program keeps
/// the session's language.
async fn start(command: &mut Command) -> Result<(), String> {
    let program = command
        .as_std()
        .get_program()
        .to_string_lossy()
        .into_owned();
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("{program}: {e}"))?;
    let status = tokio::time::timeout(TIMEOUT, child.wait())
        .await
        .map_err(|_| format!("{program}: timed out"))?
        .map_err(|e| format!("{program}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program}: {status}"))
    }
}

/// Runs a program and returns its output when it succeeds in time.
async fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let child = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("{program}: {e}"))?;
    let out = tokio::time::timeout(TIMEOUT, child.wait_with_output())
        .await
        .map_err(|_| format!("{program}: timed out"))?
        .map_err(|e| format!("{program}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{program}: {}", out.status));
    }
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.truncate(text.floor_char_boundary(MAX_OUTPUT));
    Ok(text)
}

impl Programs for Session {
    async fn open(&self, target: &str) -> Result<(), String> {
        start(&mut opener(target)).await
    }

    async fn default_for(&self, mime: &str) -> Option<String> {
        let id = run("xdg-mime", &["query", "default", mime]).await.ok()?;
        let id = id.trim();
        (!id.is_empty()).then(|| id.to_owned())
    }

    async fn launch(&self, desktop: &Path) -> Result<(), String> {
        let path = desktop.to_str().ok_or("path not UTF-8")?;
        start(Command::new("gio").args(["launch", path])).await
    }

    async fn find_app(&self, id: &str) -> Option<PathBuf> {
        let name = format!("{id}.desktop");
        for dir in &self.app_dirs {
            let path = dir.join(&name);
            if tokio::fs::metadata(&path).await.is_ok_and(|m| m.is_file()) {
                return Some(path);
            }
        }
        None
    }

    async fn audio(&self) -> Option<Audio> {
        let volume = run("pactl", &["get-sink-volume", "@DEFAULT_SINK@"])
            .await
            .ok()?;
        let muted = run("pactl", &["get-sink-mute", "@DEFAULT_SINK@"])
            .await
            .ok()?;
        Some(Audio {
            volume: parse_volume(&volume)?,
            muted: parse_muted(&muted)?,
        })
    }

    async fn set_volume(&self, percent: u8) -> Result<(), String> {
        let value = format!("{percent}%");
        run("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &value])
            .await
            .map(drop)
    }

    async fn set_muted(&self, muted: bool) -> Result<(), String> {
        let value = if muted { "1" } else { "0" };
        run("pactl", &["set-sink-mute", "@DEFAULT_SINK@", value])
            .await
            .map(drop)
    }

    async fn lock(&self) -> Result<(), String> {
        start(Command::new("cinnamon-screensaver-command").arg("--lock"))
            .await
            .map(drop)
    }

    async fn save_qr(&self, png: Vec<u8>) -> Result<String, String> {
        let dir = self.runtime.clone().ok_or("no runtime directory")?;
        tokio::task::spawn_blocking(move || write_private(&dir, "baglan.png", &png))
            .await
            .map_err(|e| e.to_string())?
    }
}

/// Writes `name` in `dir` (made 0700) through a 0600 temporary file and a
/// rename, so a viewer never reads half a file. A file already there is
/// written over in place: Ristretto shows the new picture only then, and
/// after a rename it keeps the old QR (seen on the board, 2026-12-17).
fn write_private(dir: &Path, name: &str, bytes: &[u8]) -> Result<String, String> {
    use std::io::Write;
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir).map_err(|e| e.to_string())?;
    let target = dir.join(name);
    let mut options = std::fs::OpenOptions::new();
    options.write(true);
    if let Ok(mut file) = options.open(&target) {
        file.write_all(bytes).map_err(|e| e.to_string())?;
        file.set_len(bytes.len() as u64)
            .map_err(|e| e.to_string())?;
    } else {
        let temp = dir.join(format!(".{name}.yeni"));
        options.create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&temp).map_err(|e| e.to_string())?;
        file.write_all(bytes).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        std::fs::rename(&temp, &target).map_err(|e| e.to_string())?;
    }
    target
        .into_os_string()
        .into_string()
        .map_err(|_| "path".into())
}

/// The first channel's percentage of `pactl get-sink-volume`:
/// `Volume: front-left: 65536 / 100% / 0,00 dB, …`; at most 150.
#[must_use]
pub fn parse_volume(text: &str) -> Option<u8> {
    let line = text
        .lines()
        .find(|l| l.trim_start().starts_with("Volume:"))?;
    let percent = line.split('/').nth(1)?.trim().strip_suffix('%')?;
    percent
        .trim()
        .parse::<u16>()
        .ok()
        .map(|v| u8::try_from(v.min(150)).unwrap_or(150))
}

/// `Mute: yes` or `Mute: no`.
#[must_use]
pub fn parse_muted(text: &str) -> Option<bool> {
    match text.trim().strip_prefix("Mute:")?.trim() {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

/// Watches `pactl subscribe` and calls `changed` on every sink or server
/// event; returns when `pactl` ends.
pub async fn watch_audio(changed: impl Fn()) {
    use tokio::io::AsyncBufReadExt as _;
    let child = Command::new("pactl")
        .arg("subscribe")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn();
    let Ok(mut child) = child else {
        tracing::warn!("pactl subscribe could not start");
        return;
    };
    let Some(out) = child.stdout.take() else {
        return;
    };
    let mut lines = tokio::io::BufReader::new(out).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if line.contains(" on sink ") || line.contains(" on server") {
            changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pactl_answers_parse() {
        let v = "Volume: front-left: 65536 / 100% / 0,00 dB,   front-right: 65536 / 100% / 0,00 dB\n        balance 0,00\n";
        assert_eq!(parse_volume(v), Some(100));
        assert_eq!(
            parse_volume("Volume: mono: 98304 / 150% / 10,57 dB"),
            Some(150)
        );
        assert_eq!(
            parse_volume("Volume: mono: 99000 / 151% / 10,57 dB"),
            Some(150)
        );
        assert_eq!(parse_volume("nothing"), None);
        assert_eq!(parse_muted("Mute: yes\n"), Some(true));
        assert_eq!(parse_muted("Mute: no"), Some(false));
        assert_eq!(parse_muted("Mute: maybe"), None);
    }

    #[test]
    fn a_sent_file_opens_past_libreoffice_recovery() {
        let gio = opener("/vault/a.docx");
        let gio = gio.as_std();
        assert!(gio.get_args().eq(["open", "/vault/a.docx"]));
        let set = (
            "OOO_DISABLE_RECOVERY".as_ref(),
            Some(std::ffi::OsStr::new("1")),
        );
        assert!(gio.get_envs().any(|e| e == set));
    }

    #[test]
    fn app_dirs_follow_xdg() {
        let session = Session::from_env(|k| match k {
            "HOME" => Some("/home/ogretmen".into()),
            "XDG_DATA_DIRS" => Some("/usr/share:relative:/opt/share".into()),
            _ => None,
        });
        let dirs: Vec<String> = session
            .app_dirs
            .iter()
            .map(|d| d.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/"))
            .collect();
        assert_eq!(
            dirs,
            [
                "/home/ogretmen/.local/share/applications",
                "/usr/share/applications",
                "/opt/share/applications"
            ]
        );
    }

    #[test]
    fn vlc_asks_nothing_and_keeps_the_users_settings() {
        let home = tempfile::tempdir().unwrap();
        let mut session = Session::from_env(|_| None);
        session.settle_vlc().unwrap();
        session.config = Some(home.path().join(".config"));
        let file = home.path().join(".config/vlc/vlcrc");
        session.settle_vlc().unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "[qt]\nqt-privacy-ask=0\n"
        );
        std::fs::write(&file, "[core]\nvolume-save=0\n").unwrap();
        session.settle_vlc().unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "[core]\nvolume-save=0\n"
        );
    }

    #[test]
    fn the_qr_replaces_the_last_one_in_place() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("tahtapilot");
        let first = write_private(&dir, "baglan.png", b"one").unwrap();
        let mut open = std::fs::File::open(&first).unwrap();
        let second = write_private(&dir, "baglan.png", b"two").unwrap();
        let mut seen = String::new();
        std::io::Read::read_to_string(&mut open, &mut seen).unwrap();
        assert_eq!(seen, "two", "the viewer holds on to the file it opened");
        assert_eq!(first, second);
        assert_eq!(std::fs::read(&second).unwrap(), b"two");
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            1,
            "no temporary file left"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!((mode(&dir), mode(Path::new(&second))), (0o700, 0o600));
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_started_program_does_not_hold_the_caller() {
        let begun = std::time::Instant::now();
        let sh = |script| {
            let mut sh = Command::new("sh");
            sh.args(["-c", script]);
            sh
        };
        start(&mut sh("sleep 30 &")).await.unwrap();
        assert!(begun.elapsed() < Duration::from_secs(5));
        assert!(start(&mut sh("exit 3")).await.is_err());
        let mut own = sh("test $LC_ALL = tr_TR.UTF-8");
        start(own.env("LC_ALL", "tr_TR.UTF-8")).await.unwrap();
        assert_eq!(run("sh", &["-c", "echo hi"]).await.unwrap(), "hi\n");
        assert!(
            start(&mut Command::new("no-such-program-tp"))
                .await
                .is_err()
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn apps_are_found_in_order() {
        let home = tempfile::tempdir().unwrap();
        let share = tempfile::tempdir().unwrap();
        let home_apps = home.path().join(".local/share/applications");
        let share_apps = share.path().join("applications");
        std::fs::create_dir_all(&home_apps).unwrap();
        std::fs::create_dir_all(&share_apps).unwrap();
        std::fs::write(share_apps.join("vlc.desktop"), "x").unwrap();
        std::fs::write(share_apps.join("nemo.desktop"), "x").unwrap();
        std::fs::write(home_apps.join("nemo.desktop"), "x").unwrap();
        let (h, s) = (
            home.path().to_string_lossy().into_owned(),
            share.path().to_string_lossy().into_owned(),
        );
        let session = Session::from_env(|k| match k {
            "HOME" => Some(h.clone()),
            "XDG_DATA_DIRS" => Some(s.clone()),
            _ => None,
        });
        assert_eq!(
            session.find_app("nemo").await,
            Some(home_apps.join("nemo.desktop"))
        );
        assert_eq!(
            session.find_app("vlc").await,
            Some(share_apps.join("vlc.desktop"))
        );
        assert_eq!(session.find_app("gimp").await, None);
        assert_eq!(session.app_dirs.len(), 2);
    }
}
