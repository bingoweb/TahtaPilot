//! The service's bridge and the helper's side together, over an in-memory
//! pipe, with the tar stream the computer writes.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use tokio_util::sync::CancellationToken;

use super::*;
use crate::winscreen::control;
use tokio::net::windows::named_pipe::{
    ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions,
};

/// A folder as the pages write it.
fn shown(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// The computer's stream: these files and, unless `whole` is false, the last
/// entry.
fn stream(files: &[(&str, &[u8])], folders: &[&str], whole: bool) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    for name in folders {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Directory);
        header.set_size(0);
        header.set_mode(0o755);
        tar.append_data(&mut header, name, io::empty()).unwrap();
    }
    for (name, bytes) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(1_700_000_000);
        tar.append_data(&mut header, name, *bytes).unwrap();
    }
    if whole {
        let mut header = tar::Header::new_gnu();
        header.set_size(0);
        header.set_mode(0o644);
        tar.append_data(&mut header, COMPLETE, io::empty()).unwrap();
    }
    tar.into_inner().unwrap()
}

/// The helper's second pipe as it really is: what one end does when the
/// other is closed is Windows' own.
async fn pipe() -> (NamedPipeClient, NamedPipeServer) {
    let mut random = [0u8; 8];
    getrandom::fill(&mut random).unwrap();
    let name = tp_protocol::hex_lower(&random);
    let path = format!(r"\\.\pipe\tahtapilot-sinama-{name}");
    let server = ServerOptions::new().create(&path).unwrap();
    let client = ClientOptions::new().open(&path).unwrap();
    server.connect().await.unwrap();
    (client, server)
}

/// What the computer gets for what it sends: its standard output and the end.
async fn talk(way: Way, sent: Vec<u8>) -> (Vec<u8>, Ended) {
    let (computer, channel) = tokio::io::duplex(1 << 16);
    let (service, helper) = pipe().await;
    let helper = tokio::spawn(control::serve_one(helper));
    let carried = tokio::spawn(async move {
        let (ended, _open) = bridge(way, channel, service).await;
        ended
    });
    let (mut from, mut to) = tokio::io::split(computer);
    let writer = tokio::spawn(async move {
        let _ = to.write_all(&sent).await;
        let _ = to.shutdown().await;
    });
    let mut got = Vec::new();
    from.read_to_end(&mut got).await.unwrap();
    let ended = carried.await.unwrap();
    writer.await.unwrap();
    helper.await.unwrap();
    (got, ended)
}

#[tokio::test]
async fn files_land_in_the_folder_under_free_names() {
    let dir = tempfile::tempdir().unwrap();
    let into = dir.path();
    fs::write(into.join("ödev.txt"), "eski").unwrap();
    fs::create_dir(into.join("klasör ş")).unwrap();
    let sent = stream(
        &[("ödev.txt", b"yeni"), ("klasör ş/iç.txt", b"i\xc3\xa7")],
        &["klasör ş"],
        true,
    );
    let (got, ended) = talk(Way::Take(Some(shown(into))), sent).await;
    assert_eq!(ended, Ended::well(""));
    assert_eq!(
        String::from_utf8(got).unwrap(),
        "klasör ş (2)\nödev (2).txt\n"
    );
    assert_eq!(fs::read_to_string(into.join("ödev.txt")).unwrap(), "eski");
    assert_eq!(
        fs::read_to_string(into.join("ödev (2).txt")).unwrap(),
        "yeni"
    );
    assert_eq!(
        fs::read_to_string(into.join("klasör ş (2)/iç.txt")).unwrap(),
        "iç"
    );
    // Nothing of our own is left.
    assert_eq!(fs::read_dir(into).unwrap().count(), 4);
}

#[tokio::test]
async fn half_a_stream_or_a_name_that_leads_out_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let into = dir.path().join("iç");
    fs::create_dir(&into).unwrap();
    let (_, ended) = talk(
        Way::Take(Some(shown(&into))),
        stream(&[("a.txt", b"a")], &[], false),
    )
    .await;
    assert_eq!(ended.code, 3, "{ended:?}");
    assert!(ended.said.starts_with("tar: "), "{ended:?}");

    let mut tar = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.as_old_mut().name[..7].copy_from_slice(b"../kaca");
    header.set_size(1);
    header.set_mode(0o644);
    header.set_cksum();
    tar.append(&header, &b"x"[..]).unwrap();
    let (_, ended) = talk(Way::Take(Some(shown(&into))), tar.into_inner().unwrap()).await;
    assert_eq!(ended.code, 3, "{ended:?}");
    assert!(!dir.path().join("kaca").exists());
    assert_eq!(fs::read_dir(&into).unwrap().count(), 0);

    let gone = shown(&into.join("yok"));
    let (_, ended) = talk(Way::Take(Some(gone)), stream(&[], &[], true)).await;
    assert_eq!(ended, Ended::failed("tp:klasor"));
}

#[tokio::test]
async fn a_connection_that_breaks_off_frees_the_helper() {
    let dir = tempfile::tempdir().unwrap();
    let mut sent = stream(&[("a.bin", &[1; 5000])], &[], true);
    sent.truncate(700);
    let way = Way::Take(Some(shown(dir.path())));
    let within = Duration::from_secs(10);
    // `talk` also waits for the helper's side to end.
    let (_, ended) = tokio::time::timeout(within, talk(way, sent)).await.unwrap();
    assert_eq!(ended.code, 3, "{ended:?}");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn files_of_the_board_come_with_their_size() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("klasör ğ");
    fs::create_dir_all(folder.join("boş")).unwrap();
    fs::write(folder.join("ışık.txt"), "içerik").unwrap();
    let big = dir.path().join("büyük.bin");
    fs::write(&big, vec![7; 300_000]).unwrap();
    let asked = format!("{}\n{}\n", shown(&folder), shown(&big));
    let (got, ended) = talk(Way::Give, asked.into_bytes()).await;
    assert_eq!(ended, Ended::well(""));

    let line = got.iter().position(|b| *b == b'\n').unwrap();
    assert_eq!(&got[..line], b"300007");
    let mut tar = tar::Archive::new(&got[line + 1..]);
    let mut came = Vec::new();
    for entry in tar.entries().unwrap() {
        let mut entry = entry.unwrap();
        let name = String::from_utf8(entry.path_bytes().into_owned()).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        came.push((name, bytes.len()));
    }
    // As the computer looks for them: the path without the drive's colon.
    let named = |p: &Path| shown(p).replacen(':', "", 1);
    let want = [
        (named(&folder), 0),
        (format!("{}/boş", named(&folder)), 0),
        (format!("{}/ışık.txt", named(&folder)), 7),
        (named(&big), 300_000),
    ];
    assert_eq!(came, want);
}

#[tokio::test]
async fn a_file_that_is_gone_is_said_so() {
    let dir = tempfile::tempdir().unwrap();
    let asked = format!("{}\n", shown(&dir.path().join("yok.txt")));
    let (got, ended) = talk(Way::Give, asked.into_bytes()).await;
    assert_eq!(got, b"");
    assert_eq!(ended, Ended::failed("tp:yok"));
}

#[tokio::test]
async fn two_names_that_differ_only_in_case_or_not_at_all_stay_two() {
    let dir = tempfile::tempdir().unwrap();
    let mut tar = tar::Builder::new(Vec::new());
    for (name, bytes) in [
        ("Ödev.txt", "bir"),
        ("ödev.txt", "iki"),
        ("ödev.txt", "üç"),
        (COMPLETE, ""),
    ] {
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o644);
        tar.append_data(&mut header, name, bytes.as_bytes())
            .unwrap();
    }
    let sent = tar.into_inner().unwrap();
    let (got, ended) = talk(Way::Take(Some(shown(dir.path()))), sent).await;
    assert_eq!(ended, Ended::well(""));
    let got = String::from_utf8(got).unwrap();
    assert_eq!(got, "Ödev.txt\nödev (2).txt\nödev (3).txt\n");
    let read = |name: &str| fs::read_to_string(dir.path().join(name)).unwrap();
    assert_eq!(
        [read("Ödev.txt"), read("ödev (2).txt"), read("ödev (3).txt")],
        ["bir", "iki", "üç"]
    );
}

#[tokio::test]
async fn a_file_another_program_holds_is_left_out_or_said_so() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("klasör");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("açık.txt"), "kilitli").unwrap();
    fs::write(folder.join("boş.txt"), "").unwrap();
    let _held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(folder.join("açık.txt"))
        .unwrap();

    let asked = format!("{}\n", shown(&folder));
    let (_, ended) = talk(Way::Give, asked.into_bytes()).await;
    assert_eq!(ended, Ended::well("tar: bazı dosyalar okunamadı\n"));

    let asked = format!("{}\n", shown(&folder.join("açık.txt")));
    let (got, ended) = talk(Way::Give, asked.into_bytes()).await;
    assert_eq!(got, b"");
    assert_eq!(ended, Ended::failed("tp:okunamadi"));
}

#[tokio::test]
async fn a_download_nobody_reads_any_more_frees_the_helper() {
    let dir = tempfile::tempdir().unwrap();
    let big = dir.path().join("büyük.bin");
    fs::write(&big, vec![7; 2_000_000]).unwrap();
    // The computer's window is full and stays full.
    let (mut computer, channel) = tokio::io::duplex(64);
    let (service, helper) = pipe().await;
    let helper = tokio::spawn(control::serve_one(helper));
    let gone = CancellationToken::new();
    let carried = tokio::spawn(
        gone.clone()
            .run_until_cancelled_owned(async move { bridge(Way::Give, channel, service).await.0 }),
    );
    let asked = format!("{}\n", shown(&big));
    computer.write_all(asked.as_bytes()).await.unwrap();
    computer.shutdown().await.unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!helper.is_finished());
    gone.cancel();
    let within = Duration::from_secs(10);
    tokio::time::timeout(within, helper).await.unwrap().unwrap();
    assert!(carried.await.unwrap().is_none());
}

#[test]
fn what_was_left_behind_is_swept_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    // No process has 1 or 2; this one's own folder is never its leftover.
    let own = format!(".tahtapilot-{}-999", std::process::id());
    for name in [
        ".tahtapilot-1-0",
        ".tahtapilot-2-0",
        ".tahtapilot-notlar",
        &own,
    ] {
        fs::create_dir(dir.path().join(name)).unwrap();
    }
    let old = SystemTime::now() - STALE - Duration::from_secs(60);
    for name in [".tahtapilot-1-0", ".tahtapilot-notlar", &own] {
        use std::os::windows::fs::OpenOptionsExt as _;
        // A folder's time is set through a handle that may open folders.
        fs::OpenOptions::new()
            .write(true)
            .custom_flags(0x0200_0000)
            .open(dir.path().join(name))
            .unwrap()
            .set_modified(old)
            .unwrap();
    }
    let staging = Staging::new(dir.path()).unwrap();
    assert!(staging.0.is_dir());
    assert!(!dir.path().join(".tahtapilot-1-0").exists());
    assert!(dir.path().join(".tahtapilot-2-0").exists());
    assert!(dir.path().join(".tahtapilot-notlar").exists());
    assert!(dir.path().join(&own).exists());
}

#[tokio::test]
async fn the_desktop_is_a_folder() {
    assert!(desktop().await.is_some_and(|d| d.is_dir()));
}
