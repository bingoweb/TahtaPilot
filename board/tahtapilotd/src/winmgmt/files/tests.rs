use super::*;

fn ask(what: &str, with: &Value) -> Answer {
    work(what, with, None)
}

/// A folder in the user's own part of the disk (what the page calls its own,
/// where a change needs no second confirmation).
fn room() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("tp-dosya-")
        .tempdir_in(std::env::temp_dir())
        .unwrap()
}

fn on_page(path: &Path) -> String {
    shown(path)
}

#[test]
fn a_path_of_the_page_is_a_drive_and_slashes() {
    assert_eq!(local("/").unwrap(), None);
    assert_eq!(local("C:").unwrap().unwrap(), PathBuf::from("C:\\"));
    assert_eq!(local("/C:").unwrap().unwrap(), PathBuf::from("C:\\"));
    assert_eq!(local("c:/").unwrap().unwrap(), PathBuf::from("C:\\"));
    assert_eq!(
        local("D:/Dersler/Matematik").unwrap().unwrap(),
        PathBuf::from("D:\\Dersler\\Matematik")
    );
    assert_eq!(local("C").unwrap().unwrap(), PathBuf::from("C:\\"));
    for bad in [
        "",
        "relative/x",
        "C:/a/../b",
        "C:\\x",
        "//host/share",
        "C:/a:b",
        "C:/a*b",
        "C:/a\0b",
        "CD:/x",
        "C:/a./b",
        "C:/nul?",
        "\\\\?\\C:\\x",
    ] {
        assert!(local(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_path_is_shown_with_slashes_and_a_drive_without_one() {
    assert_eq!(shown(Path::new("C:\\Users\\a")), "C:/Users/a");
    assert_eq!(shown(Path::new("C:\\")), "C:");
    assert_eq!(shown(Path::new("\\\\?\\D:\\x")), "D:/x");
}

#[test]
fn windows_and_the_profiles_are_never_changed() {
    for path in [
        "C:/",
        "C:/Windows",
        "C:/Windows/System32/cmd.exe",
        "C:/Program Files",
        "C:/Program Files/X/y.dll",
        "C:/Program Files (x86)/A",
        "C:/Users",
        "C:/Users/ayse",
        "C:/ProgramData/TahtaPilot/board.env",
        "D:/",
        "C:/pagefile.sys",
        "C:/Users/ayse/$Recycle.Bin/x",
        "C:/System Volume Information/a",
    ] {
        let at = local(path).unwrap().unwrap();
        assert_eq!(movable(&at).unwrap_err().code, "korunan", "{path}");
    }
    for path in [
        "C:/Users/ayse/Belgeler/x.txt",
        "D:/Dersler",
        "D:/Dersler/a.txt",
        "C:/Users/ayse/Desktop",
    ] {
        let at = local(path).unwrap().unwrap();
        assert!(movable(&at).is_ok(), "{path}");
    }
    // A folder to put into is no folder of the system's.
    assert!(movable_inside(Path::new("C:\\Windows\\Temp")).is_err());
    assert!(movable_inside(Path::new("C:\\Users\\ayse")).is_ok());
}

#[test]
fn a_new_name_may_not_be_one_windows_refuses() {
    for bad in [
        "", " ", ".", "..", "a/b", "a\\b", "a:b", "a*", "a?", "nul", "CON.txt", "aux", "a.", "x|y",
    ] {
        assert!(name(&json!({ "name": bad })).is_err(), "{bad}");
    }
    assert_eq!(
        name(&json!({ "name": " Ödev 1.docx " })).unwrap(),
        "Ödev 1.docx"
    );
}

#[test]
fn the_system_part_is_what_is_neither_a_profile_nor_another_drive() {
    assert!(is_system(Path::new("C:\\Windows")));
    assert!(is_system(Path::new("C:\\ProgramData")));
    assert!(is_system(Path::new("C:\\")));
    assert!(!is_system(Path::new("C:\\Users\\ayse")));
    assert!(!is_system(Path::new("D:\\x")));
}

#[test]
fn a_folder_is_listed_with_its_rows_and_a_made_thing_is_found() {
    let dir = room();
    fs::write(dir.path().join("Ödev.txt"), "abc").unwrap();
    fs::create_dir(dir.path().join("Resimler")).unwrap();
    let at = on_page(dir.path());
    let said = ask("list", &json!({ "path": at })).unwrap();
    assert_eq!(said["more"], false);
    let rows = said["rows"].as_array().unwrap();
    let file = rows.iter().find(|r| r["name"] == "Ödev.txt").unwrap();
    assert_eq!(
        (file["folder"].clone(), file["size"].clone()),
        (json!(false), json!(3))
    );
    assert!(file["changed"].as_u64().unwrap() > 1_700_000_000);
    let folder = rows.iter().find(|r| r["name"] == "Resimler").unwrap();
    assert_eq!(
        (folder["folder"].clone(), folder["size"].clone()),
        (json!(true), Value::Null)
    );
    // The Turkish letters are found without their marks.
    let found = ask("find", &json!({ "path": at, "text": "odev" })).unwrap();
    assert_eq!(found["rows"][0]["name"], "Ödev.txt");
    assert_eq!(found["rows"][0]["in"], at);
    assert!(ask("list", &json!({ "path": format!("{at}/yok") })).is_err());
}

#[test]
fn the_list_of_drives_is_the_root() {
    let said = ask("list", &json!({ "path": "/" })).unwrap();
    assert_eq!(said["path"], "/");
    let rows = said["rows"].as_array().unwrap();
    assert!(
        rows.iter()
            .any(|r| r["name"] == "C:" && r["folder"] == true)
    );
    let drive = ask("list", &json!({ "path": "C:" })).unwrap();
    assert_eq!(drive["path"], "C:");
    assert!(
        drive["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["name"] == "Windows")
    );
}

#[test]
fn things_are_made_renamed_copied_moved_and_thrown_away() {
    let dir = room();
    let at = on_page(dir.path());
    let new = ask(
        "new",
        &json!({ "path": at, "name": "Sınıf", "system": true }),
    )
    .unwrap();
    assert_eq!(new, "Sınıf");
    // The same name again is a free one.
    let again = ask(
        "new",
        &json!({ "path": at, "name": "Sınıf", "system": true }),
    )
    .unwrap();
    assert_eq!(again, "Sınıf (2)");
    let made = ask(
        "new-file",
        &json!({ "path": at, "name": "not.txt", "system": true }),
    )
    .unwrap();
    assert_eq!(made, "not.txt");
    let file = format!("{at}/not.txt");
    ask(
        "rename",
        &json!({ "path": file, "name": "not2.txt", "system": true }),
    )
    .unwrap();
    assert!(dir.path().join("not2.txt").exists());
    // Not onto another.
    fs::write(dir.path().join("b.txt"), "b").unwrap();
    let onto = ask(
        "rename",
        &json!({ "path": format!("{at}/b.txt"), "name": "NOT2.TXT", "system": true }),
    );
    assert_eq!(onto.unwrap_err().code, "var");

    let copied = ask(
        "copy",
        &json!({ "paths": [format!("{at}/b.txt"), format!("{at}/Sınıf")], "to": format!("{at}/Sınıf (2)"), "system": true }),
    )
    .unwrap();
    assert_eq!(copied["done"], 2, "{copied}");
    assert!(dir.path().join("Sınıf (2)").join("b.txt").exists());
    assert!(dir.path().join("b.txt").exists());
    let moved = ask(
        "move",
        &json!({ "paths": [format!("{at}/b.txt")], "to": format!("{at}/Sınıf"), "system": true }),
    )
    .unwrap();
    assert_eq!(moved["done"], 1);
    assert!(!dir.path().join("b.txt").exists());
    assert!(dir.path().join("Sınıf").join("b.txt").exists());
    // A folder cannot go into itself.
    let into = ask(
        "move",
        &json!({ "paths": [format!("{at}/Sınıf")], "to": format!("{at}/Sınıf/b.txt"), "system": true }),
    );
    assert!(
        into.is_err()
            || into.unwrap()["failed"]
                .as_array()
                .is_some_and(|f| !f.is_empty())
    );
    // What stayed is told as it was asked for, or the program would not know
    // it again: the list of drives writes `/C:`.
    let asked = format!("/{at}/yok.txt");
    let gone = json!({ "paths": [asked], "to": format!("{at}/Sınıf"), "system": true });
    assert_eq!(ask("move", &gone).unwrap()["failed"][0]["path"], asked);
    let size = ask("size", &json!({ "paths": [format!("{at}/Sınıf")] })).unwrap();
    assert_eq!(size, 1);
    let thrown = ask(
        "trash",
        &json!({ "paths": [format!("{at}/Sınıf")], "system": true }),
    )
    .unwrap();
    assert_eq!(thrown["done"], 1, "{thrown}");
    assert!(!dir.path().join("Sınıf").exists());
}

#[test]
fn a_change_in_a_system_folder_asks_for_the_dashboards_word() {
    let wrong = ask("new", &json!({ "path": "C:/ProgramData", "name": "x" }));
    assert_eq!(wrong.unwrap_err().code, "degisti");
    let held = ask(
        "trash",
        &json!({ "paths": ["C:/Windows/notepad.exe"], "system": true }),
    )
    .unwrap();
    assert_eq!(held["done"], 0);
    assert_eq!(held["failed"][0]["error"], "korunan");
    let inside = ask(
        "new",
        &json!({ "path": "C:/Windows", "name": "x", "system": true }),
    );
    assert_eq!(inside.unwrap_err().code, "korunan");
}

#[test]
fn a_text_is_read_whole_and_written_only_when_it_is_the_one_that_was_read() {
    let dir = room();
    let file = dir.path().join("a.txt");
    fs::write(&file, "Merhaba dünya\nşğıİ").unwrap();
    let at = on_page(&file);
    let read = ask("text", &json!({ "path": at })).unwrap();
    assert_eq!(read["text"], "Merhaba dünya\nşğıİ");
    let stamp = read["stamp"].clone();
    let wrote = ask(
        "write",
        &json!({ "path": at, "text": "yeni", "stamp": stamp, "system": true }),
    )
    .unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "yeni");
    assert_ne!(wrote["stamp"], stamp);
    // The old stamp is of a text that is gone.
    let late = ask(
        "write",
        &json!({ "path": at, "text": "eski", "stamp": stamp, "system": true }),
    );
    assert_eq!(late.unwrap_err().code, "metin-degisti");
    assert_eq!(fs::read_to_string(&file).unwrap(), "yeni");
    // A file that is no text, or too big.
    fs::write(dir.path().join("b.bin"), [0u8, 1, 2]).unwrap();
    let bin = ask(
        "text",
        &json!({ "path": on_page(&dir.path().join("b.bin")) }),
    );
    assert_eq!(bin.unwrap_err().code, "metin-degil");
    fs::write(dir.path().join("big.txt"), vec![b'a'; 2 << 20]).unwrap();
    let big = ask(
        "text",
        &json!({ "path": on_page(&dir.path().join("big.txt")) }),
    );
    assert_eq!(big.unwrap_err().code, "metin-buyuk");
}

#[test]
fn a_file_is_looked_at_as_text_a_picture_or_nothing() {
    let dir = room();
    fs::write(dir.path().join("a.txt"), "Selam").unwrap();
    fs::write(dir.path().join("b.png"), [137u8, 80, 78, 71]).unwrap();
    fs::write(dir.path().join("c.dat"), [0u8, 159, 146]).unwrap();
    let look =
        |name: &str| ask("read", &json!({ "path": on_page(&dir.path().join(name)) })).unwrap();
    assert_eq!(
        look("a.txt"),
        json!({ "kind": "text", "text": "Selam", "cut": false })
    );
    assert_eq!(look("b.png")["kind"], "picture");
    assert_eq!(look("c.dat")["kind"], "none");
    assert_eq!(
        ask("read", &json!({ "path": on_page(dir.path()) })).unwrap()["kind"],
        "none"
    );
}

#[test]
fn the_places_name_the_profiles_and_the_drives() {
    let home = PathBuf::from("C:\\Users\\Public");
    let places = places(Some(&home));
    assert!(
        places["drives"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["path"] == "C:")
    );
    let own = places["own"].as_array().unwrap();
    assert!(
        own.iter()
            .all(|p| p["path"].as_str().unwrap().starts_with("C:/Users/Public"))
    );
    let homes = places["homes"].as_array().unwrap();
    assert!(!homes.iter().any(|h| h["name"] == "Public"));
}

#[test]
fn short_names_and_junctions_do_not_get_round_the_protected_places() {
    let short = PathBuf::from(r"C:\PROGRA~1\x");
    if Path::new(r"C:\PROGRA~1").exists() {
        assert_eq!(movable(&short).unwrap_err().code, "korunan");
        assert_eq!(movable_inside(&short).unwrap_err().code, "korunan");
    }
    let dir = tempfile::Builder::new()
        .prefix("tp-junction")
        .tempdir()
        .unwrap();
    let link = dir.path().join("kisayol");
    let root = std::env::var_os("SystemRoot").unwrap();
    let made = std::process::Command::new("cmd.exe")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(&root)
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    let inside = link.join("System32").join("config");
    assert_eq!(movable(&inside).unwrap_err().code, "korunan");
    assert_eq!(movable_inside(&link).unwrap_err().code, "korunan");
    assert!(is_system(&inside));
    // Taking the link away is not taking Windows away.
    let _ = std::fs::remove_dir(&link);
    assert!(Path::new(&root).join("System32").exists());
}

/// Between two drives a thing is copied and then taken away; said as any other
/// failure, it would be pasted and copied again and again.
#[test]
fn what_cannot_be_taken_away_has_its_own_word() {
    let dir = room();
    let why = take_away(&dir.path().join("a.txt"), "a.txt").unwrap_err();
    assert_eq!(why.code, "kaynak-kaldi");
}
