//! A computer beside the owner's own (ADR 0059). The first start shows a code;
//! once the owner has let that code in, the server tells the boards. Each
//! board then gets this computer's SSH key the way a new board does, as soon
//! as it is on.

use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    process::Output,
    time::{Duration, Instant},
};

use serde_json::Value;

use crate::{
    boards::{self, Boards},
    log,
};

const TITLE: &str = "Tahta ekranı";
/// Boards that were off are looked for so often.
const LOOK: Duration = Duration::from_mins(1);
/// A board that could not be made ready is left alone this long.
const LEFT_ALONE: Duration = Duration::from_mins(30);

fn is_owners(home: &Path) -> bool {
    std::env::var("TP_LAB_TOKEN").is_ok_and(|t| !t.trim().is_empty())
        || home.join(".tahtapilot/lab-token.txt").is_file()
}

/// Neither the owner's token nor a list of boards: nobody let it in yet.
pub fn is_new(home: &Path) -> bool {
    !is_owners(home) && !boards::file(home).is_file()
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    /// Let in, with the list of boards.
    Ready(String),
    /// The code the owner has to let in.
    Waiting(String),
    Failed(&'static str),
}

/// What `tp-lab computer hello` came back with.
fn step(out: &Output) -> Step {
    let errors = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        log::write(&format!("hello: {errors}"));
        return Step::Failed(if errors.contains("clock_skew") {
            "Bu bilgisayarın saati yanlış. Saati düzeltip Tamam'a basın."
        } else if errors.contains("rate_limited") || errors.contains("computers_full") {
            "Sunucu şu an yeni istek almıyor. Biraz bekleyip Tamam'a basın."
        } else {
            "Sunucuya ulaşılamadı. İnternet bağlantınızı denetleyip Tamam'a basın."
        });
    }
    let said: Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
    match (said["status"].as_str(), said["code"].as_str()) {
        (Some("ready"), _) => boards::list(&said["boards"]).map_or(
            Step::Failed(
                "Bilgisayar onaylandı ama tahta listesi boş geldi. Tamam'a basıp yeniden deneyin.",
            ),
            Step::Ready,
        ),
        (Some("waiting"), Some(code)) => Step::Waiting(code.to_owned()),
        _ => Step::Failed("Sunucudan beklenmeyen bir yanıt geldi. Tamam'a basıp yeniden deneyin."),
    }
}

/// Asks the server once. The first time makes this computer's key.
#[cfg(windows)]
fn hello(home: &Path) -> Step {
    let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Bilgisayar".to_owned());
    let name: String = name.chars().take(40).collect();
    let lab = boards::tool(home, "tp-lab");
    let said = boards::run(&lab, &["computer", "hello", "--name", &name]);
    said.map_or_else(
        |_| Step::Failed("Program eksik kurulmuş. Kurulum dosyasını yeniden çalıştırın."),
        |out| step(&out),
    )
}

/// Shows the code again on a computer whose access was taken away, beside
/// the open window. Never on the owner's own.
#[cfg(windows)]
pub fn keep(home: &Path) {
    if is_owners(home) {
        return;
    }
    let home = home.to_owned();
    std::thread::spawn(move || {
        if matches!(hello(&home), Step::Waiting(_)) {
            wait(&home);
        }
    });
}

/// Asks until the owner has let this computer in; `false` when the person
/// gives up.
#[cfg(windows)]
pub fn wait(home: &Path) -> bool {
    let ask = |text: &str| {
        let answer = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Info)
            .set_title(TITLE)
            .set_description(text)
            .set_buttons(rfd::MessageButtons::OkCancel)
            .show();
        answer == rfd::MessageDialogResult::Ok
    };
    let mut asked = false;
    loop {
        let again = match hello(home) {
            Step::Ready(list) => match settle(home, &list) {
                Ok(()) => return true,
                Err(e) => {
                    log::write(&format!("joining: {e}"));
                    ask("Ayarlar bu bilgisayara yazılamadı. Yeniden denemek için Tamam'a basın.")
                }
            },
            Step::Waiting(code) => {
                let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(code.clone()));
                let first = if asked {
                    "Kod henüz onaylanmadı.\n\n"
                } else {
                    ""
                };
                asked = true;
                ask(&format!(
                    "{first}Bu bilgisayarın kodu:\n\n{code}\n\nKod panoya da kopyalandı. Tahtaları görebilmek için bu kodun onaylanması gerekiyor. Onaylandıktan sonra Tamam'a basın."
                ))
            }
            Step::Failed(why) => ask(why),
        };
        if !again {
            return false;
        }
    }
}

/// The SSH key first: a list without it would look like a finished start.
fn settle(home: &Path, list: &str) -> io::Result<()> {
    let key = home.join(".ssh/tahta_ed25519");
    if !key.with_extension("pub").is_file() {
        fs::create_dir_all(home.join(".ssh"))?;
        let path = key.display().to_string();
        let args = ["-q", "-t", "ed25519", "-N", "", "-C", "tahta-ekrani", "-f"];
        let args: Vec<&str> = args.into_iter().chain([path.as_str()]).collect();
        let made = boards::run(&keygen(), &args).map_err(|(why, _)| io::Error::other(why))?;
        if !made.status.success() {
            let said = String::from_utf8_lossy(&made.stderr).into_owned();
            return Err(io::Error::other(said));
        }
    }
    let file = boards::file(home);
    // The names and the order given here stay when it is let in again.
    if file.is_file() {
        return Ok(());
    }
    boards::replace(&file, list)
}

/// Beside the `ssh` that the program uses.
fn keygen() -> String {
    let ssh = PathBuf::from(crate::ssh());
    let mut keygen = ssh.with_file_name("ssh-keygen");
    keygen.set_extension(std::env::consts::EXE_EXTENSION);
    keygen.display().to_string()
}

/// Gives this computer's key to the listed boards that do not have it, behind
/// the window: `now` first, those that are off once they are on. The window
/// connects by itself as soon as its board is ready.
pub fn introduce(boards: &Boards, now: &str, ssh: &[String]) {
    if boards.strangers().is_empty() {
        return;
    }
    let (boards, now, ssh) = (boards.clone(), now.to_owned(), ssh.to_vec());
    std::thread::spawn(move || {
        let mut failed: HashMap<String, Instant> = HashMap::new();
        loop {
            // As the list is now: a board may have been taken off it.
            let mut left = boards.again().strangers();
            if left.is_empty() {
                return;
            }
            let online = boards::online(&boards).unwrap_or_default();
            left.retain(|id| {
                online.contains(id) && failed.get(id).is_none_or(|at| at.elapsed() > LEFT_ALONE)
            });
            left.sort_by_key(|id| *id != now);
            for id in left {
                if let Err((why, _)) = boards::prepare(&boards, &id, &ssh) {
                    log::write(&format!("board {id:.8} does not know this computer: {why}"));
                    failed.insert(id, Instant::now());
                }
            }
            std::thread::sleep(LOOK);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn out(ok: bool, said: &str, errors: &str) -> Output {
        // A command that ends with 0 or 1 on every system.
        let mut out = std::process::Command::new(std::env::current_exe().unwrap())
            .arg(if ok { "--list" } else { "--no-such-option" })
            .output()
            .unwrap();
        out.stdout = said.into();
        out.stderr = errors.into();
        out
    }

    #[test]
    fn an_answer_is_a_code_a_list_or_a_plain_reason() {
        let waiting = out(true, r#"{"status":"waiting","code":"ABCDE-FGHJK"}"#, "");
        assert_eq!(step(&waiting), Step::Waiting("ABCDE-FGHJK".to_owned()));
        let id = "0".repeat(64);
        let ready = format!(r#"{{"status":"ready","boards":[{{"id":"{id}","name":"3-A"}}]}}"#);
        assert!(matches!(step(&out(true, &ready, "")), Step::Ready(list) if list.contains(&id)));
        let empty = out(true, r#"{"status":"ready","boards":[]}"#, "");
        assert!(matches!(step(&empty), Step::Failed(_)));
        assert!(matches!(step(&out(true, "<html>", "")), Step::Failed(_)));
        let clock = step(&out(false, "", "clock_skew"));
        assert!(matches!(clock, Step::Failed(why) if why.contains("saati")));
        let net = step(&out(false, "", "lab request failed: connect"));
        assert!(matches!(net, Step::Failed(why) if why.contains("İnternet")));
    }

    #[test]
    fn a_computer_with_a_token_or_a_list_is_not_new() {
        let home = std::env::temp_dir().join(format!("tp-katil-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join(".tahtapilot")).unwrap();
        assert!(is_new(&home));
        fs::write(home.join(".tahtapilot/lab-token.txt"), "t").unwrap();
        assert!(!is_new(&home));
        fs::remove_file(home.join(".tahtapilot/lab-token.txt")).unwrap();
        fs::write(boards::file(&home), "[]").unwrap();
        assert!(!is_new(&home));
        fs::remove_dir_all(&home).unwrap();
    }
}
