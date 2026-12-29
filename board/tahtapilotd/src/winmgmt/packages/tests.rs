//! What the store and the job say, from what winget prints.

use super::*;

/// As the board printed it, with the spinner before the table.
const LIST: &str = "\r   - \r   \\ \r\
Name                         Id                    Version         Available\r\n\
----------------------------------------------------------------------------------\r\n\
Google Chrome                Google.Chrome.EXE     159.0.8154.113\r\n\
Microsoft.UI.Xaml.2.7        Microsoft.UI.Xaml.2.7 7.2409.9001.0\r\n\
Microsoft.UI.Xaml.2.7        Microsoft.UI.Xaml.2.7 7.2409.9001.0\r\n\
Notepad++ (64-bit x64)       Notepad++.Notepad++   8.9.9.1\r\n\
WinRAR 7.13 (64 bit)         RARLab.WinRAR         7.13.0          7.30.0\r\n\
Öğretmen Aracı               Ornek.Arac            1.0\r\n";

fn offer<'a>(offers: &'a Value, name: &str) -> &'a Value {
    let all = offers.as_array().unwrap();
    all.iter().find(|o| o["name"] == name).unwrap()
}

#[test]
fn the_table_is_read_by_the_columns_of_its_heading() {
    let found = table(LIST).unwrap();
    let ids: Vec<&str> = found.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "Google.Chrome.EXE",
            "Microsoft.UI.Xaml.2.7",
            "Notepad++.Notepad++",
            "RARLab.WinRAR",
            "Ornek.Arac"
        ]
    );
    assert_eq!(found[3].1, "WinRAR 7.13 (64 bit)");
    assert_eq!(found[4].1, "Öğretmen Aracı");
    // The words of the heading are the board's language.
    let turkish = LIST
        .replace("Name   ", "Ad     ")
        .replace("Id                    ", "Kimlik                ");
    assert_eq!(table(&turkish), Some(found));
    assert_eq!(table("No installed package found."), None);
}

#[test]
fn the_store_says_what_is_there_and_leaves_windows_own_parts_out() {
    let offers = offers(&table(LIST).unwrap());
    let chrome = offer(&offers, "Google Chrome");
    // Removed under the id it is installed with.
    assert_eq!(chrome["package"], "Google.Chrome.EXE");
    assert_eq!(chrome["installed"], true);
    assert_eq!(offer(&offers, "VLC")["installed"], false);
    assert_eq!(offer(&offers, "VLC")["package"], "VideoLAN.VLC");
    let other = offer(&offers, "WinRAR 7.13 (64 bit)");
    assert_eq!(
        (other["installed"] == true, other["package"].as_str()),
        (true, Some("RARLab.WinRAR"))
    );
    let names = offers.to_string();
    assert!(!names.contains("Xaml"), "{names}");
    assert_eq!(offers.as_array().unwrap().len(), CATALOGUE.len() + 2);
    assert!(same("Mozilla.Firefox", "Mozilla.Firefox.tr"));
    assert!(!same("Mozilla.FirefoxNightly", "Mozilla.Firefox.tr"));
}

#[test]
fn an_id_is_never_an_option_and_the_listed_ones_are_ids() {
    for bad in ["", "--all", "-x", "a b", "a\"b", "C:\\x", "a/b", "ğ"] {
        assert!(!is_id(bad), "{bad}");
    }
    assert!(CATALOGUE.iter().all(|(id, ..)| is_id(id) && removable(id)));
    assert!(!removable("Microsoft.DesktopAppInstaller"));
}

#[test]
fn the_job_follows_what_winget_writes() {
    // As the board printed it.
    let found = "Found VLC media player [VideoLAN.VLC] Version 3.0.24\r\n";
    assert_eq!(step(found), "starting");
    let loading = format!("{found}Downloading https://download.videolan.org/vlc.msi\r\n");
    assert_eq!(step(&loading), "downloading");
    assert_eq!(
        step(&format!(
            "{loading}Successfully verified installer hash\r\n"
        )),
        "installing"
    );
    assert_eq!(
        version("Microsoft.DesktopAppInstaller_1.30.310.0_x64__8wekyb3d8bbwe"),
        Some(vec![1, 30, 310, 0])
    );
    assert_eq!(
        version("Microsoft.DesktopAppInstaller_1.30.310.0_neutral_~_8wekyb3d8bbwe"),
        None
    );
    assert_eq!(NONE_FOUND, -1_978_335_212);
    assert_eq!(why(0x8A15_0105), "dolu");
    assert_eq!(why(0x8A15_0008), "program-indirilemedi");
    assert_eq!(why(1603), "olmadi");
}

/// A winget that writes down what it was asked, prints the table and ends as
/// it is told to.
fn pretend(dir: &std::path::Path, ends_with: i32) -> Winget {
    let list = dir.join("list.txt");
    std::fs::write(&list, LIST).unwrap();
    let script = dir.join("winget.cmd");
    let lines = format!(
        "@echo off\r\n\
         echo %*>>\"{asked}\"\r\n\
         if \"%1\"==\"list\" if exist \"{gone}\" exit /b -1978335212\r\n\
         if \"%1\"==\"list\" (type \"{list}\" & exit /b 0)\r\n\
         if \"%1\"==\"uninstall\" if exist \"{vanish}\" echo.>\"{gone}\"\r\n\
         echo Downloading https://example\r\n\
         echo The installer said no\r\n\
         exit /b {ends_with}\r\n",
        asked = dir.join("asked.txt").display(),
        list = list.display(),
        gone = dir.join("gone").display(),
        vanish = dir.join("vanish").display(),
    );
    std::fs::write(&script, lines).unwrap();
    Winget(script)
}

async fn over(slot: &Slot) -> Value {
    for _ in 0..300 {
        let job = told(slot);
        if matches!(job["state"].as_str(), Some("done" | "failed")) {
            return job;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the job did not end: {}", told(slot));
}

#[tokio::test]
async fn an_installation_is_followed_to_its_end() {
    let dir = tempfile::tempdir().unwrap();
    let winget = pretend(dir.path(), 0);
    let slot = Slot::default();
    // Only what is listed.
    let refused = install(&winget, &slot, "Evil.Program");
    assert_eq!(refused.unwrap_err().code, "yok");
    assert_eq!(told(&slot), Value::Null);
    install(&winget, &slot, "VideoLAN.VLC").unwrap();
    // One at a time.
    let second = install(&winget, &slot, "7zip.7zip");
    assert_eq!(second.unwrap_err().code, "kurulum");
    assert!(works(&slot));
    let job = over(&slot).await;
    assert!(!works(&slot));
    assert_eq!(
        (
            job["work"].as_str(),
            job["state"].as_str(),
            job["why"].as_str()
        ),
        (Some("install"), Some("done"), None)
    );
    let asked = std::fs::read_to_string(dir.path().join("asked.txt")).unwrap();
    assert!(
        asked.contains("install --id VideoLAN.VLC --exact --source winget --scope machine"),
        "{asked}"
    );
}

#[tokio::test]
async fn a_removal_wants_the_program_there_and_a_failure_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let winget = pretend(dir.path(), 3);
    let slot = Slot::default();
    let script = winget.0.clone();
    let soon = Duration::from_millis(500);
    let system = remove(winget, &slot, "Microsoft.UI.Xaml.2.7", soon).await;
    assert_eq!(system.unwrap_err().code, "sistem");
    let absent = remove(Winget(script.clone()), &slot, "VideoLAN.VLC", soon).await;
    assert_eq!(absent.unwrap_err().code, "yok");
    remove(Winget(script), &slot, "RARLab.WinRAR", soon)
        .await
        .unwrap();
    let job = over(&slot).await;
    assert_eq!(
        (
            job["work"].as_str(),
            job["state"].as_str(),
            job["why"].as_str()
        ),
        (Some("remove"), Some("failed"), Some("olmadi"))
    );
    assert_eq!(job["detail"], "The installer said no (0x00000003)");
}

#[tokio::test]
async fn a_removal_is_done_only_when_the_program_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let script = pretend(dir.path(), 0).0;
    let soon = Duration::from_millis(500);
    let slot = Slot::default();
    // winget says yes, the program stays listed: the uninstaller still runs.
    remove(Winget(script.clone()), &slot, "RARLab.WinRAR", soon)
        .await
        .unwrap();
    let job = over(&slot).await;
    assert_eq!(job["why"], "kaldirma-bitmedi");
    std::fs::write(dir.path().join("vanish"), "").unwrap();
    remove(Winget(script), &slot, "RARLab.WinRAR", soon)
        .await
        .unwrap();
    assert_eq!(over(&slot).await["state"], "done");
}

#[tokio::test]
async fn already_the_newest_is_done_and_only_a_finished_job_is_forgotten() {
    let dir = tempfile::tempdir().unwrap();
    // "No applicable update found."
    let winget = pretend(dir.path(), 0x8A15_002B_u32.cast_signed());
    let slot = Slot::default();
    install(&winget, &slot, "VideoLAN.VLC").unwrap();
    seen(&slot);
    assert_ne!(told(&slot), Value::Null, "a running job was forgotten");
    assert_eq!(over(&slot).await["state"], "done");
    seen(&slot);
    assert_eq!(told(&slot), Value::Null);
}

#[test]
fn a_job_never_goes_back() {
    let mut job = Job {
        work: "install",
        package: "x".into(),
        state: "starting",
        failed: None,
    };
    job.advance("installing");
    job.advance("downloading");
    assert_eq!(job.state, "installing");
    job.state = "done";
    job.advance("starting");
    assert_eq!(job.state, "done");
}

#[tokio::test]
async fn what_takes_too_long_is_ended_with_all_it_started() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("slow.cmd");
    let late = dir.path().join("late.txt");
    // A child of the command, as an installer is of winget.
    let lines = format!(
        "@echo off\r\ncmd /c \"ping -n 4 127.0.0.1 >nul & echo x>{}\"\r\n",
        late.display()
    );
    std::fs::write(&script, lines).unwrap();
    let slot = Slot::default();
    let command = Winget(script).command(&[]);
    let within = Duration::from_millis(500);
    start(&slot, "remove", "x", command, within, None).unwrap();
    let job = over(&slot).await;
    assert_eq!(job["state"], "failed");
    assert_eq!(job["detail"], "süresinde bitmedi");
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(!late.exists(), "the child went on");
}

#[tokio::test]
async fn what_an_uninstaller_leaves_to_finish_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("leaves.cmd");
    let late = dir.path().join("late.txt");
    // It ends at once and leaves a child that goes on, as some uninstallers do.
    let lines = format!(
        "@echo off\r\nstart \"\" /b cmd /c \"ping -n 4 127.0.0.1 >nul & echo x>{}\"\r\nexit /b 0\r\n",
        late.display()
    );
    std::fs::write(&script, lines).unwrap();
    let slot = Slot::default();
    let command = Winget(script).command(&[]);
    start(&slot, "remove", "x", command, Duration::from_secs(30), None).unwrap();
    assert_eq!(over(&slot).await["state"], "done");
    for _ in 0..200 {
        if late.exists() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("what was left to finish was ended");
}
