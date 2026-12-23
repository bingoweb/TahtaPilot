#![expect(
    clippy::unused_async_trait_impl,
    reason = "the library calls this as an async method"
)]

use std::assert_matches;
use std::net::SocketAddr;
use std::sync::Arc;

use russh::ChannelMsg;
use russh::client;
use russh::keys::ssh_key::PrivateKey;
use russh::keys::{PrivateKeyWithHashAlg, PublicKeyOrCertificate};

use super::*;

struct Owner {
    seen: Arc<std::sync::Mutex<Option<String>>>,
}

impl client::Handler for Owner {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        if let PublicKeyOrCertificate::PublicKey { key, .. } = key {
            *self.seen.lock().unwrap() = key.to_openssh().ok();
        }
        Ok(true)
    }
}

fn new_key() -> PrivateKey {
    let mut seed = [0_u8; 32];
    getrandom::fill(&mut seed).unwrap();
    PrivateKey::from(Ed25519Keypair::from_seed(&seed))
}

/// The server behind a test-only loopback port (the real one has none), and
/// the folder it keeps its files in.
async fn started() -> (SocketAddr, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let inside = Inside::new(dir.path().to_owned()).unwrap();
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = socket.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = socket.accept().await {
            inside.serve(stream);
        }
    });
    (addr, dir)
}

fn allow(dir: &Path, key: &PrivateKey) {
    let line = key.public_key().to_openssh().unwrap();
    std::fs::write(
        dir.join(AUTHORIZED),
        format!("# the owner\n{line} tahta-ekrani\n"),
    )
    .unwrap();
}

async fn connect(
    addr: SocketAddr,
    key: &PrivateKey,
) -> (
    client::Handle<Owner>,
    bool,
    Arc<std::sync::Mutex<Option<String>>>,
) {
    let seen = Arc::default();
    let owner = Owner {
        seen: Arc::clone(&seen),
    };
    let mut session = client::connect(Arc::new(client::Config::default()), addr, owner)
        .await
        .unwrap();
    let result = session
        .authenticate_publickey(
            "root",
            PrivateKeyWithHashAlg::new(Arc::new(key.clone()), None),
        )
        .await
        .unwrap();
    (session, result.success(), seen)
}

/// What a program wrote, on which stream, and how it ended.
async fn call(session: &client::Handle<Owner>, command: &str) -> (String, String, Option<u32>) {
    let mut channel = session.channel_open_session().await.unwrap();
    channel.exec(true, command).await.unwrap();
    let (mut out, mut err, mut code) = (String::new(), String::new(), None);
    while let Some(message) = channel.wait().await {
        match message {
            ChannelMsg::Data { data } => out.push_str(&String::from_utf8_lossy(&data)),
            ChannelMsg::ExtendedData { data, .. } => err.push_str(&String::from_utf8_lossy(&data)),
            ChannelMsg::ExitStatus { exit_status } => code = Some(exit_status),
            _ => {}
        }
    }
    (out, err, code)
}

#[test]
fn the_dashboards_command_lines_are_told_apart() {
    for command in [
        "exec /opt/tahtapilot/bin/tahtapilot-yonetim",
        "/opt/tahtapilot/bin/tahtapilot-yonetim",
        "  exec   tahtapilot-yonetim ",
    ] {
        assert_eq!(
            Program::of(command.as_bytes()),
            Program::Management,
            "{command}"
        );
    }
    assert_eq!(Program::of(b"true"), Program::Nothing);
    // The computer program's files: the first line of its shell commands.
    let take =
        |folder: Option<&str>| Program::Files(winscreen::Way::Take(folder.map(str::to_owned)));
    assert_eq!(Program::of(b"# tahtapilot-koy\nd=$(x)"), take(None));
    assert_eq!(
        Program::of(b"# tahtapilot-koy C:/Users/a/Yeni klasor\nd='x'"),
        take(Some("C:/Users/a/Yeni klasor"))
    );
    assert_eq!(
        Program::of(b"# tahtapilot-al\ncd / || exit 1"),
        Program::Files(winscreen::Way::Give)
    );
    assert_eq!(
        Program::of(b"cd /; exec runuser -u x -- sh -c 'id'"),
        Program::Unknown("cd /; exec runuser -u x -- sh -c 'id'".into())
    );
    // Nothing after a known name makes it that program.
    assert_matches!(Program::of(b"true; whoami"), Program::Unknown(_));
    assert_matches!(
        Program::of(b"tahtapilot-yonetim && calc"),
        Program::Unknown(_)
    );
}

#[test]
fn the_host_key_is_made_once_and_published() {
    let dir = tempfile::tempdir().unwrap();
    let first = host_key(dir.path()).unwrap();
    let second = host_key(dir.path()).unwrap();
    assert_eq!(
        first.public_key().key_data(),
        second.public_key().key_data()
    );
    let published = std::fs::read_to_string(dir.path().join(HOST_KEY_PUBLIC)).unwrap();
    assert_eq!(published.trim(), first.public_key().to_openssh().unwrap());
    assert!(published.starts_with("ssh-ed25519 AAAA"));
    // A key file that cannot be read is replaced, never served as it is.
    std::fs::write(dir.path().join(HOST_KEY), "broken").unwrap();
    let third = host_key(dir.path()).unwrap();
    assert_ne!(third.public_key().key_data(), first.public_key().key_data());
    assert!(
        PrivateKey::from_openssh(std::fs::read_to_string(dir.path().join(HOST_KEY)).unwrap())
            .is_ok()
    );
}

#[test]
fn only_the_listed_keys_count_and_a_bad_line_costs_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mine, other) = (new_key(), new_key());
    assert!(!is_authorized(dir.path(), mine.public_key()));
    let line = mine.public_key().to_openssh().unwrap();
    std::fs::write(
        dir.path().join(AUTHORIZED),
        format!("garbage\n\n{line} tahta-ekrani\nssh-ed25519 AAAA\n"),
    )
    .unwrap();
    assert!(is_authorized(dir.path(), mine.public_key()));
    assert!(!is_authorized(dir.path(), other.public_key()));
}

#[tokio::test]
async fn the_owners_key_gets_in_and_true_ends_well() {
    let (addr, dir) = started().await;
    let owner = new_key();
    allow(dir.path(), &owner);
    let (session, allowed, seen) = connect(addr, &owner).await;
    assert!(allowed);
    // What the computer pins in `known_hosts_tahtalar` is what was published.
    let published = std::fs::read_to_string(dir.path().join(HOST_KEY_PUBLIC)).unwrap();
    assert_eq!(seen.lock().unwrap().as_deref(), Some(published.trim()));
    let (out, err, code) = call(&session, "true").await;
    assert_eq!((out.as_str(), err.as_str(), code), ("", "", Some(0)));
}

#[tokio::test]
async fn a_key_that_is_not_listed_is_refused() {
    let (addr, dir) = started().await;
    allow(dir.path(), &new_key());
    let (_, allowed, _) = connect(addr, &new_key()).await;
    assert!(!allowed);
}

#[tokio::test]
async fn without_a_list_nobody_gets_in() {
    let (addr, _dir) = started().await;
    let (_, allowed, _) = connect(addr, &new_key()).await;
    assert!(!allowed);
}

#[tokio::test]
async fn a_key_added_later_works_without_a_restart() {
    let (addr, dir) = started().await;
    let owner = new_key();
    assert!(!connect(addr, &owner).await.1);
    allow(dir.path(), &owner);
    assert!(connect(addr, &owner).await.1);
}

#[tokio::test]
async fn a_program_pardus_has_is_refused_and_said_so() {
    let (addr, dir) = started().await;
    let owner = new_key();
    allow(dir.path(), &owner);
    let (session, _, _) = connect(addr, &owner).await;
    let (out, err, code) = call(&session, "cd /; exec runuser -u x -- sh -c 'id'").await;
    assert_eq!(out, "");
    assert!(err.starts_with("desteklenmiyor: "), "{err}");
    assert_eq!(code, Some(127));
    let (_, _, code) = call(&session, "true; calc").await;
    assert_eq!(code, Some(127));
}

#[tokio::test]
async fn no_shell_no_terminal_no_subsystem() {
    let (addr, dir) = started().await;
    let owner = new_key();
    allow(dir.path(), &owner);
    let (session, _, _) = connect(addr, &owner).await;
    let mut channel = session.channel_open_session().await.unwrap();
    assert!(
        channel
            .request_pty(true, "xterm", 80, 24, 0, 0, &[])
            .await
            .is_ok()
    );
    assert_matches!(channel.wait().await, Some(ChannelMsg::Failure));
    channel.request_shell(true).await.unwrap();
    assert_matches!(channel.wait().await, Some(ChannelMsg::Failure));
    channel.request_subsystem(true, "sftp").await.unwrap();
    assert_matches!(channel.wait().await, Some(ChannelMsg::Failure));
    // And no door to anything else on this computer.
    let forward = session
        .channel_open_direct_tcpip("127.0.0.1", 445, "127.0.0.1", 1)
        .await;
    assert!(forward.is_err());
}

#[tokio::test]
async fn the_dashboards_program_answers_over_ssh() {
    let (addr, dir) = started().await;
    let owner = new_key();
    allow(dir.path(), &owner);
    let (session, _, _) = connect(addr, &owner).await;
    let mut channel = session.channel_open_session().await.unwrap();
    channel
        .exec(true, "exec /opt/tahtapilot/bin/tahtapilot-yonetim")
        .await
        .unwrap();
    channel
        .data(&b"{\"id\":3,\"do\":\"bluetooth.find\"}\n"[..])
        .await
        .unwrap();
    let mut text = String::new();
    while !(text.contains("\"tell\":\"status\"") && text.contains("\"id\":3")) {
        match channel.wait().await {
            Some(ChannelMsg::Data { data }) => text.push_str(&String::from_utf8_lossy(&data)),
            Some(_) => {}
            None => break,
        }
    }
    assert!(text.contains("\"error\":\"desteklenmiyor\""), "{text}");
    assert!(text.contains("\"tell\":\"status\""), "{text}");
    channel.eof().await.unwrap();
    let mut code = None;
    while let Some(message) = channel.wait().await {
        if let ChannelMsg::ExitStatus { exit_status } = message {
            code = Some(exit_status);
        }
    }
    assert_eq!(code, Some(0));
}

#[test]
fn a_session_that_is_over_is_heard_of() {
    let gone = CancellationToken::new();
    let client = Client {
        dir: PathBuf::new(),
        channels: HashMap::new(),
        _over: gone.clone().drop_guard(),
        gone: gone.clone(),
    };
    drop(client);
    assert!(gone.is_cancelled());
}

/// With nobody at the console there is nobody to carry files, and the
/// computer hears that with an end of its own.
#[tokio::test]
async fn files_without_a_session_end_with_the_reason() {
    let (addr, dir) = started().await;
    let owner = new_key();
    allow(dir.path(), &owner);
    let (session, _, _) = connect(addr, &owner).await;
    let (out, err, code) = call(&session, "# tahtapilot-al").await;
    assert_eq!(
        (out.as_str(), err.as_str(), code),
        ("", "tp:oturum\n", Some(3))
    );
}

/// The `ssh` Windows ships, not only this library's own client: the
/// algorithms the computer's program will meet are the ones that must agree.
#[tokio::test]
async fn the_ssh_program_of_windows_gets_in_too() {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let ssh = PathBuf::from(root).join("System32/OpenSSH/ssh.exe");
    if !ssh.is_file() {
        return;
    }
    let (addr, dir) = started().await;
    let owner = new_key();
    allow(dir.path(), &owner);
    let keys = tempfile::tempdir().unwrap();
    let slashes = |path: &Path| path.display().to_string().replace('\\', "/");
    let identity = keys.path().join("owner");
    let private = owner
        .to_openssh(russh::keys::ssh_key::LineEnding::LF)
        .unwrap();
    std::fs::write(&identity, private.as_bytes()).unwrap();
    // `ssh` takes a key only its owner can read; a temporary folder may
    // pass on more (a sandbox group, for one).
    let user = std::env::var("USERNAME").unwrap();
    let locked = std::process::Command::new("icacls")
        .arg(&identity)
        .args(["/inheritance:r", "/grant:r"])
        .arg(format!("{user}:F"))
        .output()
        .unwrap();
    assert!(
        locked.status.success(),
        "{}",
        String::from_utf8_lossy(&locked.stdout)
    );
    // As the computer keeps it: the host key it was told, nothing else.
    let published = std::fs::read_to_string(dir.path().join(HOST_KEY_PUBLIC)).unwrap();
    let known = keys.path().join("known");
    std::fs::write(&known, format!("[127.0.0.1]:{} {published}", addr.port())).unwrap();
    let out = tokio::process::Command::new(&ssh)
        .args([
            "-F",
            "none",
            "-oBatchMode=yes",
            "-oStrictHostKeyChecking=yes",
        ])
        .args(["-oIdentitiesOnly=yes", "-oConnectTimeout=20"])
        .arg(format!("-oUserKnownHostsFile={}", slashes(&known)))
        .arg(format!("-oIdentityFile={}", slashes(&identity)))
        .args(["-p", &addr.port().to_string(), "root@127.0.0.1", "true"])
        .output()
        .await
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The way the tunnel reaches it: through memory, never a port.
#[tokio::test]
async fn the_tunnel_reaches_it_through_memory() {
    let dir = tempfile::tempdir().unwrap();
    let inside = Inside::new(dir.path().to_owned()).unwrap();
    let owner = new_key();
    allow(dir.path(), &owner);
    let seen = Arc::default();
    let mut session = client::connect_stream(
        Arc::new(client::Config::default()),
        inside.connect(),
        Owner { seen },
    )
    .await
    .unwrap();
    let result = session
        .authenticate_publickey("root", PrivateKeyWithHashAlg::new(Arc::new(owner), None))
        .await
        .unwrap();
    assert!(result.success());
    let (_, _, code) = call(&session, "true").await;
    assert_eq!(code, Some(0));
}
