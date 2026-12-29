use std::fs;

use super::*;

fn unique(name: &str) -> PathBuf {
    let at = std::env::temp_dir().join(format!("tp-ekran-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&at);
    fs::create_dir_all(&at).unwrap();
    at
}

const PIPE: &str = "tahtapilot-ekran-0123456789abcdef0123456789abcdef";

/// A user's local application data with a helper's notice in it.
fn leave(local: &Path, pipe: &str, pid: u32) {
    let folder = user_folder(local);
    fs::create_dir_all(&folder).unwrap();
    let text = serde_json::json!({ "pipe": pipe, "pid": pid }).to_string();
    fs::write(folder.join(FILE), text).unwrap();
}

const TEACHER: &str = "S-1-5-21-1-2-3-1001";
const STUDENT: &str = "S-1-5-21-1-2-3-1002";

fn found(pid: u32, user: &str, program: &str, local: &Path) -> Found {
    Found {
        pid,
        user: Some(user.to_owned()),
        program: Some(PathBuf::from(program)),
        command: vec![program.to_owned(), "screen-helper".to_owned()],
        local: Some(local.to_owned()),
    }
}

const PROGRAM: &str = r"C:\Program Files\TahtaPilot\tahtapilot-ekran.exe";

#[test]
fn characters_are_found_from_keysyms_the_way_the_computer_program_names_them() {
    let of = |symbol| xkeysym::Keysym::new(symbol).key_char();
    // The names keys.rs sends for the Turkish letters, and the euro.
    assert_eq!(of(0x1BA), Some('ş'));
    assert_eq!(of(0x1AA), Some('Ş'));
    assert_eq!(of(0x2BB), Some('ğ'));
    assert_eq!(of(0x2AB), Some('Ğ'));
    assert_eq!(of(0x2B9), Some('ı'));
    assert_eq!(of(0x2A9), Some('İ'));
    assert_eq!(of(0x20AC), Some('€'));
    assert_eq!(of(0xE7), Some('ç'));
    assert_eq!(of(0x0100_20BA), Some('₺'));
    assert_eq!(of(0x61), Some('a'));
}

#[test]
fn keys_without_a_character_are_virtual_keys() {
    assert_eq!(virtual_key(0xFF0D), Some(0x0D));
    assert_eq!(virtual_key(0xFFE1), Some(0xA0));
    assert_eq!(virtual_key(0xFFBE), Some(0x70));
    assert_eq!(virtual_key(0xFFC9), Some(0x7B));
    assert_eq!(virtual_key(0xFFB5), Some(0x65));
    assert_eq!(virtual_key(0xFF51), Some(0x25));
    assert_eq!(virtual_key(0x61), None);
    assert_eq!(virtual_key(0x1BA), None);
    assert!(is_shortcut_modifier(0xFFE3));
    assert!(is_shortcut_modifier(0xFFEB));
    assert!(!is_shortcut_modifier(0xFFE1));
    assert!(!is_shortcut_modifier(0x61));
}

#[test]
fn a_pipe_name_must_be_the_helpers_own_shape() {
    let ok = |pipe: &str| {
        Notice {
            pipe: pipe.to_owned(),
            pid: 1,
        }
        .valid()
    };
    assert!(ok(PIPE));
    assert!(!ok("tahtapilot-ekran-short"));
    assert!(!ok(&format!("..\\{PIPE}")));
    assert!(!ok(&PIPE.replace("tahtapilot-ekran", "other")));
}

#[test]
fn a_notice_is_read_when_good_and_never_beyond_its_bound() {
    let local = unique("notice");
    assert!(Notice::read(&local).is_none());
    leave(&local, PIPE, 7);
    let notice = Notice::read(&local).unwrap();
    assert_eq!((notice.pipe.as_str(), notice.pid), (PIPE, 7));
    // A bad name, and a file that is a megabyte of nothing.
    leave(&local, "tahtapilot-ekran-x", 7);
    assert!(Notice::read(&local).is_none());
    fs::write(user_folder(&local).join(FILE), vec![b' '; 1 << 20]).unwrap();
    assert!(Notice::read(&local).is_none());
    let _ = fs::remove_dir_all(local);
}

#[test]
fn only_the_real_helper_of_the_console_user_is_chosen() {
    let mine = unique("mine");
    let theirs = unique("theirs");
    let copy = unique("copy");
    leave(&mine, PIPE, 100);
    leave(&theirs, PIPE, 200);
    leave(&copy, PIPE, 300);
    let program = Path::new(PROGRAM);
    let all = [
        // The teacher's helper, at the console.
        found(100, TEACHER, PROGRAM, &mine),
        // A student's, in another account.
        found(200, STUDENT, PROGRAM, &theirs),
        // The teacher's account but another copy of the program, run from a
        // place a student can write.
        found(
            300,
            TEACHER,
            r"C:\Users\student\tahtapilot-ekran.exe",
            &copy,
        ),
    ];
    let chosen = choose(&all, program, TEACHER);
    assert_eq!(chosen.len(), 1);
    assert_eq!(chosen[0].pid, 100);
    assert!(choose(&all, program, "S-1-5-21-1-2-3-1003").is_empty());

    // The notice must be of that very process, and the process must have
    // been started as a helper.
    let mut wrong_pid = found(101, TEACHER, PROGRAM, &mine);
    assert!(choose(std::slice::from_ref(&wrong_pid), program, TEACHER).is_empty());
    wrong_pid.pid = 100;
    wrong_pid.command = vec![PROGRAM.to_owned()];
    assert!(choose(&[wrong_pid], program, TEACHER).is_empty());
    for folder in [mine, theirs, copy] {
        let _ = fs::remove_dir_all(folder);
    }
}

#[test]
fn a_profile_that_is_not_on_a_drive_is_never_opened() {
    use crate::winroot::on_a_drive;
    assert!(on_a_drive(Path::new(r"C:\Users\a\AppData\Local")));
    assert!(!on_a_drive(Path::new(r"\\host\share\x")));
    assert!(!on_a_drive(Path::new(r"\\.\pipe\x")));
    assert!(!on_a_drive(Path::new(r"\\?\UNC\host\share")));
    assert!(!on_a_drive(Path::new(r"C:relative")));
    assert!(!on_a_drive(Path::new("relative")));
    assert!(!on_a_drive(Path::new(r"C:\Users\..\Windows")));
    // A found helper whose environment points at a share is passed over.
    let mut f = found(1, TEACHER, PROGRAM, Path::new("."));
    f.local = Some(PathBuf::from(r"\\host\share"));
    assert!(choose(&[f], Path::new(PROGRAM), TEACHER).is_empty());
}

#[test]
fn a_sid_is_taken_only_in_the_systems_own_form() {
    assert_eq!(
        parse_sid("S-1-5-21-123-456-789-1001\r\n").as_deref(),
        Some("S-1-5-21-123-456-789-1001")
    );
    assert_eq!(parse_sid(""), None);
    assert_eq!(parse_sid("tayla"), None);
    assert_eq!(parse_sid("S-1-5-21-1 ; calc"), None);
    assert_eq!(parse_sid(&format!("S-1-{}", "9".repeat(200))), None);
}

#[test]
fn keys_become_text_unless_a_shortcut_modifier_is_down() {
    assert_eq!(plan(0x1BA, false), Plan::Type('ş'));
    assert_eq!(plan(0x20AC, false), Plan::Type('€'));
    assert_eq!(plan(0x63, true), Plan::Shortcut('c'));
    assert_eq!(plan(0xFF0D, true), Plan::Virtual(0x0D));
    assert_eq!(plan(0xFFE3, false), Plan::Virtual(0xA2));
    assert_eq!(plan(0xFE03, false), Plan::Nothing);
    assert_eq!(plan(0x00FF_FFFF, false), Plan::Nothing);
}

fn notice(name: &str) -> Notice {
    Notice {
        pipe: name.to_owned(),
        pid: std::process::id(),
    }
}

#[tokio::test]
async fn the_service_reaches_a_helper_that_shows_its_banner() {
    let name = format!("tahtapilot-ekran-{:032x}", std::process::id());
    let server = ServerOptions::new()
        .first_pipe_instance(true)
        .reject_remote_clients(true)
        .create(format!(r"\\.\pipe\{name}"))
        .unwrap();
    let serving = tokio::spawn(async move {
        server.connect().await.unwrap();
        let mut server = server;
        server.write_all(b"RFB 003.008\n").await.unwrap();
        let mut said = [0u8; 4];
        server.read_exact(&mut said).await.unwrap();
        said
    });
    let (mut pipe, banner) = connect_any(&[notice(&name)]).await.unwrap();
    assert_eq!(&banner, b"RFB 003.008\n");
    pipe.write_all(b"ping").await.unwrap();
    assert_eq!(serving.await.unwrap(), *b"ping");
}

#[tokio::test]
async fn a_helper_that_says_nothing_is_given_up_on_for_the_next() {
    let silent = format!("tahtapilot-ekran-{:032x}", std::process::id() + 1);
    let server = ServerOptions::new()
        .first_pipe_instance(true)
        .create(format!(r"\\.\pipe\{silent}"))
        .unwrap();
    // It accepts and closes at once, as a helper of a locked session does.
    tokio::spawn(async move {
        server.connect().await.unwrap();
        drop(server);
    });
    assert!(connect_any(&[notice(&silent)]).await.is_err());

    let good = format!("tahtapilot-ekran-{:032x}", std::process::id() + 2);
    let server = ServerOptions::new()
        .first_pipe_instance(true)
        .create(format!(r"\\.\pipe\{good}"))
        .unwrap();
    tokio::spawn(async move {
        server.connect().await.unwrap();
        let mut server = server;
        server.write_all(b"RFB 003.008\n").await.unwrap();
        tokio::time::sleep(Duration::from_secs(1)).await;
    });
    // The first fails, the second answers.
    let silent_again = format!("tahtapilot-ekran-{:032x}", std::process::id() + 3);
    let both = [notice(&silent_again), notice(&good)];
    assert!(connect_any(&both).await.is_ok());
}

#[tokio::test]
async fn nothing_to_connect_to_is_an_error() {
    let err = connect_any(&[]).await.unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::NotFound);
}

#[test]
fn the_pointer_is_drawn_inside_the_picture_and_never_outside() {
    let mut pixels = vec![0x0012_3456; 40 * 30];
    draw_pointer(&mut pixels, (40, 30), (5, 5));
    assert_eq!(pixels[5 * 40 + 5], 0);
    assert_eq!(pixels[7 * 40 + 6], 0x00FF_FFFF);
    assert_eq!(pixels[0], 0x0012_3456);
    // Half outside on every side: no panic, nothing written out of range.
    for at in [(-6, -6), (38, 28), (-3, 20), (30, -4)] {
        draw_pointer(&mut pixels, (40, 30), at);
    }
}

/// Only read: the desktop of the one running the tests is not changed.
#[tokio::test]
async fn the_helper_reads_the_desktop_it_sits_on() {
    let said = control::handle(&serde_json::json!({ "do": "wallpaper" })).await;
    let now = &said["ok"];
    assert_eq!(now["user"], std::env::var("USERNAME").unwrap(), "{said}");
    assert!(
        now["wallpaper"].is_string() && now["fit"].is_string(),
        "{said}"
    );
}
