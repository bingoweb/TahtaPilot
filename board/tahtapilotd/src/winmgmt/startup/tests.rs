//! Entries in a key and folders of the test's own.

use windows_registry::CURRENT_USER;

use super::*;

struct Fake {
    board: Board,
    root: String,
    _dir: tempfile::TempDir,
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = CURRENT_USER.remove_tree(&self.root);
    }
}

fn fake(name: &str) -> Fake {
    let dir = tempfile::tempdir().unwrap();
    let root = format!(
        r"Software\TahtaPilotTest\start-{}-{name}",
        std::process::id()
    );
    let common = dir.path().join("common");
    let own = dir.path().join("own");
    fs::create_dir_all(&common).unwrap();
    fs::create_dir_all(&own).unwrap();
    fs::write(common.join("desktop.ini"), "").unwrap();
    fs::write(common.join("Not Defteri.lnk"), "").unwrap();
    fs::write(own.join("Zoom.lnk"), "").unwrap();
    let run = |software: &str, value: &str| {
        CURRENT_USER
            .create(format!(r"{software}\{RUN}"))
            .unwrap()
            .set_string(value, format!(r"C:\{value}.exe"))
            .unwrap();
    };
    let software = format!(r"{root}\machine");
    let account = format!(r"{root}\account");
    run(&software, "Ses");
    run(&format!(r"{software}\WOW6432Node"), "Eski");
    run(&account, "Sohbet");
    let board = Board {
        machine: CURRENT_USER,
        software,
        common,
        account: Some((CURRENT_USER, account, own)),
    };
    Fake {
        board,
        root,
        _dir: dir,
    }
}

impl Fake {
    fn on(&self, id: &str) -> bool {
        let all = get(&self.board);
        let entry = all.as_array().unwrap().iter().find(|e| e["id"] == id);
        entry.unwrap_or_else(|| panic!("{id} in {all}"))["on"] == true
    }
}

#[test]
fn every_place_is_listed_and_the_names_of_files_without_their_ending() {
    let fake = fake("list");
    let all = get(&fake.board);
    let ids: Vec<&str> = all
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "hklm:Ses",
            "hklm32:Eski",
            "klasor:Not Defteri.lnk",
            "kisi:Sohbet",
            "kisiklasor:Zoom.lnk",
        ]
    );
    assert_eq!(all[0]["command"], r"C:\Ses.exe");
    assert_eq!(all[2]["name"], "Not Defteri");
    assert!(all.as_array().unwrap().iter().all(|e| e["on"] == true));
}

#[test]
fn an_entry_is_switched_off_and_on_as_task_manager_does_it() {
    let fake = fake("switch");
    for id in ["hklm:Ses", "klasor:Not Defteri.lnk", "kisiklasor:Zoom.lnk"] {
        set(&fake.board, &json!({ "id": id, "on": false })).unwrap();
        assert!(!fake.on(id), "{id}");
    }
    assert!(fake.on("hklm32:Eski") && fake.on("kisi:Sohbet"));
    let approved = format!(r"{}\{APPROVED}\Run", fake.board.software);
    let written = CURRENT_USER
        .open(approved)
        .unwrap()
        .get_value("Ses")
        .unwrap();
    assert_eq!((written.len(), written[0]), (12, 3));
    assert!(written[4..].iter().any(|&b| b != 0), "since when");

    set(&fake.board, &json!({ "id": "hklm:Ses", "on": true })).unwrap();
    assert!(fake.on("hklm:Ses"));
}

#[test]
fn only_what_is_there_is_switched() {
    let fake = fake("only");
    for id in ["hklm:Yok", "baska:Ses", "klasor:desktop.ini", r"hklm:..\x"] {
        let refused = set(&fake.board, &json!({ "id": id, "on": false })).unwrap_err();
        assert_eq!(refused.code, "yok", "{id}");
    }
    let wrong = set(&fake.board, &json!({ "id": "hklm:Ses" })).unwrap_err();
    assert_eq!(wrong.code, "istek");
}

#[test]
fn the_account_who_runs_this_has_a_number() {
    let user = std::env::var("USERNAME").unwrap();
    let sid = sid(&user).unwrap();
    assert!(sid.starts_with("S-1-5-21-"), "{sid}");
}

#[tokio::test]
async fn the_computers_own_entries_are_read() {
    let said = answer("get", &json!({ "user": "nobody-here" }))
        .await
        .unwrap();
    assert!(said.is_array(), "{said}");
}
