//! The Windows board's own SSH server (ADR 0041, point 4).
//!
//! The tunnel (`tunnel.rs`) carries the owner's `ssh` to a server on this
//! computer; on Pardus that is OpenSSH on loopback, here it is this one, and
//! it has no port at all: the tunnel talks to it through memory. It lets in
//! the owner's key only (`authorized_keys`
//! in the state folder, which only SYSTEM and the administrators can write)
//! and runs nothing but fixed programs: no shell, no terminal, no forwarding.
//! Anything else the client asks for is refused, and said so.
#![expect(
    clippy::unused_async_trait_impl,
    reason = "the library calls these as async methods; most answer at once"
)]

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use russh::keys::ssh_key::private::Ed25519Keypair;
use russh::keys::ssh_key::{Algorithm, HashAlg, LineEnding, PrivateKey, PublicKey};
use russh::server::{Auth, Config, Handler, Msg, PublicKeyOffer, Session, VerifiedPublicKey};
use russh::{Channel, ChannelId, MethodKind, MethodSet};
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt as _, DuplexStream};
use tokio_util::sync::{CancellationToken, DropGuard};

use crate::{winmgmt, winscreen};

/// The server's private key, in the state folder.
const HOST_KEY: &str = "ssh_host_ed25519_key";
/// Its public half, for `prepare` to hand to the owner's computer.
const HOST_KEY_PUBLIC: &str = "ssh_host_ed25519_key.pub";
/// The owner's computer's public keys, one a line.
const AUTHORIZED: &str = "authorized_keys";
/// A bound on the file: a handful of keys, never a megabyte.
const AUTHORIZED_MAX: u64 = 64 * 1024;
/// The wait before a refusal is answered.
const REJECTION: Duration = Duration::from_secs(1);
/// A session that said nothing this long is gone; the tunnel pings anyway.
const SILENT_LIMIT: Duration = Duration::from_secs(90);
/// What one connection may hold unread before the writer waits.
const PIPE: usize = 64 * 1024;

/// What a client may start.
#[derive(Debug, PartialEq, Eq)]
enum Program {
    /// `ssh … true`: the computer's check that the way to the board is open.
    Nothing,
    /// The dashboard's `exec /opt/tahtapilot/bin/tahtapilot-yonetim`.
    Management,
    /// The computer program's `nc -N -U /run/tahtapilot-vnc.sock`: the
    /// picture of the screen (W.4), from the helper in a user's session.
    Screen,
    /// The computer program's files: its shell commands for Pardus begin with
    /// a comment that says, for a Windows board, what they are for.
    Files(winscreen::Way),
    /// A program only Pardus has.
    Unknown(String),
}

impl Program {
    fn of(command: &[u8]) -> Self {
        let text = String::from_utf8_lossy(command);
        let text = text.trim();
        let first = text.lines().next().unwrap_or_default();
        if first == "# tahtapilot-al" {
            return Self::Files(winscreen::Way::Give);
        }
        if let Some(folder) = first.strip_prefix("# tahtapilot-koy") {
            let folder = folder.trim();
            let folder = (!folder.is_empty()).then(|| folder.to_owned());
            return Self::Files(winscreen::Way::Take(folder));
        }
        let text = text.strip_prefix("exec ").map_or(text, str::trim_start);
        match text {
            "true" => Self::Nothing,
            "/opt/tahtapilot/bin/tahtapilot-yonetim" | "tahtapilot-yonetim" => Self::Management,
            "nc -N -U /run/tahtapilot-vnc.sock" => Self::Screen,
            other => Self::Unknown(other.chars().take(60).collect()),
        }
    }
}

/// The server, with nothing for the network to reach: the tunnel hands each
/// connection over as one end of an in-memory pipe (ADR 0044). No port is
/// ever open on this computer (AGENTS.md 6.1), so there is nothing to
/// guess, scan or share with an OpenSSH of the school's own.
#[derive(Clone)]
pub struct Inside {
    config: Arc<Config>,
    dir: PathBuf,
}

impl Inside {
    /// Makes the host key the first time and publishes its public half.
    pub fn new(dir: PathBuf) -> io::Result<Self> {
        let config = Arc::new(configuration(&dir)?);
        // The helper that shows the screen runs in the users' sessions; this
        // sees to its logon task whenever the service starts. A test makes
        // no task on the developer's computer.
        #[cfg(not(test))]
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(winscreen::keep_helper());
        }
        Ok(Self { config, dir })
    }

    /// One more connection: the end the tunnel carries; the server holds
    /// the other.
    pub fn connect(&self) -> DuplexStream {
        let (outer, inner) = tokio::io::duplex(PIPE);
        self.serve(inner);
        outer
    }

    /// Serves one connection until it ends.
    fn serve<S>(&self, stream: S)
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let config = self.config.clone();
        let gone = CancellationToken::new();
        let client = Client {
            dir: self.dir.clone(),
            channels: HashMap::new(),
            _over: gone.clone().drop_guard(),
            gone,
        };
        tokio::spawn(async move {
            match russh::server::run_stream(config, stream, client).await {
                Ok(running) => {
                    if let Err(e) = running.await {
                        tracing::info!(err = %e, "ssh session ended");
                    }
                }
                Err(e) => tracing::info!(err = %e, "ssh session not started"),
            }
        });
    }
}

fn configuration(dir: &Path) -> io::Result<Config> {
    let key = host_key(dir)?;
    Ok(Config {
        keys: vec![key],
        methods: MethodSet::from(&[MethodKind::PublicKey][..]),
        auth_rejection_time: REJECTION,
        auth_rejection_time_initial: Some(Duration::ZERO),
        max_auth_attempts: 3,
        inactivity_timeout: None,
        keepalive_interval: Some(SILENT_LIMIT / 3),
        keepalive_max: 3,
        ..Config::default()
    })
}

/// The key kept in the state folder, made the first time. A file that is
/// there but cannot be read right now (a scanner holds it) is waited for,
/// never replaced: the computer has pinned this key.
fn host_key(dir: &Path) -> io::Result<PrivateKey> {
    let path = dir.join(HOST_KEY);
    let mut tries = 0;
    loop {
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                if let Ok(key) = PrivateKey::from_openssh(&text) {
                    publish(dir, &key)?;
                    return Ok(key);
                }
                break;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => break,
            Err(e) if tries < 5 => {
                tracing::warn!(err = %e, "ssh host key not readable yet");
                tries += 1;
                std::thread::sleep(Duration::from_millis(400));
            }
            Err(e) => return Err(e),
        }
    }
    let mut seed = [0_u8; 32];
    getrandom::fill(&mut seed).map_err(io::Error::other)?;
    let key = PrivateKey::from(Ed25519Keypair::from_seed(&seed));
    let pem = key.to_openssh(LineEnding::LF).map_err(io::Error::other)?;
    write_replacing(&path, pem.as_bytes())?;
    publish(dir, &key)?;
    Ok(key)
}

/// `ssh-ed25519 AAAA…` in a file of its own, as `prepare` and a person read it.
fn publish(dir: &Path, key: &PrivateKey) -> io::Result<()> {
    let line = key.public_key().to_openssh().map_err(io::Error::other)?;
    let path = dir.join(HOST_KEY_PUBLIC);
    if std::fs::read_to_string(&path).is_ok_and(|text| text.trim() == line) {
        return Ok(());
    }
    write_replacing(&path, format!("{line}\n").as_bytes())
}

/// Written beside the file, flushed to the disk and moved over it, so a
/// reader never sees half and a power cut never leaves an empty key.
fn write_replacing(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".new");
    let temp = path.with_file_name(name);
    {
        let mut file = std::fs::File::create(&temp)?;
        io::Write::write_all(&mut file, bytes)?;
        file.sync_all()?;
    }
    std::fs::rename(&temp, path)
}

/// The keys the owner's computer was prepared with.
fn authorized(dir: &Path) -> Vec<PublicKey> {
    let path = dir.join(AUTHORIZED);
    let Ok(file) = std::fs::File::open(&path) else {
        return Vec::new();
    };
    let mut text = String::new();
    if io::Read::read_to_string(&mut io::Read::take(file, AUTHORIZED_MAX), &mut text).is_err() {
        return Vec::new();
    }
    text.lines()
        .filter_map(|line| PublicKey::from_openssh(line.trim()).ok())
        .collect()
}

fn is_authorized(dir: &Path, offered: &PublicKey) -> bool {
    // ADR 0044: the owner's computer uses an ed25519 key.
    offered.algorithm() == Algorithm::Ed25519
        && authorized(dir)
            .iter()
            .any(|known| known.key_data() == offered.key_data())
}

struct Client {
    dir: PathBuf,
    channels: HashMap<ChannelId, Channel<Msg>>,
    /// Cancelled when the session is over. A write that waits for room on a
    /// channel never hears of that, and would keep its helper's pipe open.
    gone: CancellationToken,
    _over: DropGuard,
}

impl Client {
    fn refuse(session: &mut Session, channel: ChannelId) -> Result<(), russh::Error> {
        session.channel_failure(channel)
    }

    /// The program's end: its status, then the channel.
    fn finish(session: &mut Session, channel: ChannelId, code: u32) -> Result<(), russh::Error> {
        session.exit_status_request(channel, code)?;
        session.eof(channel)?;
        session.close(channel)
    }
}

impl Handler for Client {
    type Error = russh::Error;

    async fn auth_publickey_offered(
        &mut self,
        _user: &str,
        offer: PublicKeyOffer<'_>,
    ) -> Result<Auth, Self::Error> {
        // A client always offers a key before it signs: this is where a
        // refusal happens, so this is where it is written down.
        let fingerprint = offer.public_key.fingerprint(HashAlg::Sha256);
        Ok(if is_authorized(&self.dir, offer.public_key) {
            Auth::Accept
        } else {
            tracing::warn!(%fingerprint, "ssh key refused");
            Auth::reject()
        })
    }

    async fn auth_publickey(
        &mut self,
        _user: &str,
        key: VerifiedPublicKey<'_>,
    ) -> Result<Auth, Self::Error> {
        if is_authorized(&self.dir, key.public_key) {
            tracing::info!(fingerprint = %key.public_key.fingerprint(HashAlg::Sha256), "ssh key accepted");
            Ok(Auth::Accept)
        } else {
            tracing::warn!(fingerprint = %key.public_key.fingerprint(HashAlg::Sha256), "ssh key refused");
            Ok(Auth::reject())
        }
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: russh::server::ChannelOpenHandle,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.channels.insert(channel.id(), channel);
        reply.accept().await;
        Ok(())
    }

    async fn exec_request(
        &mut self,
        channel: ChannelId,
        command: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let program = Program::of(command);
        tracing::info!(?program, "ssh exec");
        match program {
            Program::Nothing => {
                // Nothing will read this channel: do not keep it.
                self.channels.remove(&channel);
                session.channel_success(channel)?;
                Self::finish(session, channel, 0)
            }
            Program::Management => {
                let Some(opened) = self.channels.remove(&channel) else {
                    return Self::refuse(session, channel);
                };
                session.channel_success(channel)?;
                let handle = session.handle();
                tokio::spawn(async move {
                    let code = winmgmt::serve(opened.into_stream()).await;
                    let _ = handle.exit_status_request(channel, code).await;
                    let _ = handle.eof(channel).await;
                    let _ = handle.close(channel).await;
                });
                Ok(())
            }
            Program::Screen => {
                let Some(opened) = self.channels.remove(&channel) else {
                    return Self::refuse(session, channel);
                };
                session.channel_success(channel)?;
                let handle = session.handle();
                let gone = self.gone.clone();
                tokio::spawn(gone.run_until_cancelled_owned(async move {
                    let code = match winscreen::connect().await {
                        Ok((pipe, banner)) => {
                            let stream = opened.into_stream();
                            let (mut from_ssh, mut to_ssh) = tokio::io::split(stream);
                            let (mut from_pipe, mut to_pipe) = tokio::io::split(pipe);
                            if to_ssh.write_all(&banner).await.is_ok() {
                                // Either end going ends both: the helper must
                                // see the pipe close to let the keys up.
                                tokio::select! {
                                    _ = tokio::io::copy(&mut from_ssh, &mut to_pipe) => {}
                                    _ = tokio::io::copy(&mut from_pipe, &mut to_ssh) => {}
                                }
                            }
                            0
                        }
                        Err(e) => {
                            tracing::info!(err = %e, "no screen to show");
                            // The program names this file in its own words.
                            let said = "/run/tahtapilot-vnc.sock: ekran yardımcısı çalışmıyor\n";
                            let _ = handle.extended_data(channel, 1, said).await;
                            1
                        }
                    };
                    let _ = handle.exit_status_request(channel, code).await;
                    let _ = handle.eof(channel).await;
                    let _ = handle.close(channel).await;
                }));
                Ok(())
            }
            Program::Files(way) => {
                let Some(opened) = self.channels.remove(&channel) else {
                    return Self::refuse(session, channel);
                };
                session.channel_success(channel)?;
                let handle = session.handle();
                let gone = self.gone.clone();
                tokio::spawn(gone.run_until_cancelled_owned(async move {
                    let stream = opened.into_stream();
                    // What is kept until the end was said keeps the channel.
                    let (ended, _open) = match winscreen::files_pipe().await {
                        Ok(pipe) => {
                            let (ended, to_computer) = winscreen::bridge(way, stream, pipe).await;
                            (ended, Ok(to_computer))
                        }
                        Err(e) => {
                            tracing::info!(err = %e, "nobody to carry files");
                            (winscreen::Ended::failed("tp:oturum"), Err(stream))
                        }
                    };
                    if !ended.said.is_empty() {
                        let _ = handle.extended_data(channel, 1, ended.said).await;
                    }
                    let _ = handle.exit_status_request(channel, ended.code).await;
                    let _ = handle.eof(channel).await;
                    let _ = handle.close(channel).await;
                }));
                Ok(())
            }
            Program::Unknown(name) => {
                self.channels.remove(&channel);
                session.channel_success(channel)?;
                session.extended_data(
                    channel,
                    1,
                    format!("desteklenmiyor: {name}\n").into_bytes(),
                )?;
                Self::finish(session, channel, 127)
            }
        }
    }

    async fn shell_request(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        Self::refuse(session, channel)
    }

    async fn pty_request(
        &mut self,
        channel: ChannelId,
        _term: &str,
        _col_width: u32,
        _row_height: u32,
        _pix_width: u32,
        _pix_height: u32,
        _modes: &[(russh::Pty, u32)],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        Self::refuse(session, channel)
    }

    async fn subsystem_request(
        &mut self,
        channel: ChannelId,
        _name: &str,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        Self::refuse(session, channel)
    }

    async fn env_request(
        &mut self,
        channel: ChannelId,
        _name: &str,
        _value: &str,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        // What a client sends before a command (`LANG`): harmless, not kept.
        session.channel_success(channel)
    }

    async fn channel_close(
        &mut self,
        channel: ChannelId,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.channels.remove(&channel);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
