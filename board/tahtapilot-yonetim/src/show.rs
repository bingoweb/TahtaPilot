//! Puts something on the board's screen for those in the room: a message in
//! the desktop's own notification, or a page of the internet.

use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure, Session, as_user, desktop, session},
    xfce,
};

/// What can be shown, without the space around it.
pub fn message(text: &str) -> Result<&str, Failure> {
    tp_plan::scenes::message(text).ok_or_else(|| Failure::wrong("text"))
}

pub fn answer(board: &impl Board, what: &str, with: &Value) -> Answer {
    match what {
        "message" => {
            let text = message(with["text"].as_str().unwrap_or_default())?;
            let session = seen(board)?;
            // One that is critical stays until somebody closes it.
            let how = if with["stays"] == true {
                "--urgency=critical"
            } else {
                "--urgency=normal"
            };
            let text = plain(text);
            let app = "--app-name=TahtaPilot";
            let icon = "--icon=dialog-information";
            let command = ["notify-send", app, how, icon, "--", "Mesaj", &text];
            as_user(board, &session, &command).map(|_| Value::Null)
        }
        "page" => {
            let address = address(with["address"].as_str().unwrap_or_default())?;
            let session = seen(board)?;
            launch(board, &session, address)
        }
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

/// Whoever is logged in, when their desktop is what the screen shows.
fn seen(board: &impl Board) -> Result<Session, Failure> {
    let session = session(board)?;
    if session.active {
        Ok(session)
    } else {
        Err(Failure::new("ekran-kilitli", ""))
    }
}

/// The notification's text may hold tags, and `notify-send` turns `\n` into a
/// new line; what was typed holds neither.
fn plain(text: &str) -> String {
    text.replace('\\', r"\\")
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A web page's address the board may open.
pub fn address(text: &str) -> Result<&str, Failure> {
    tp_plan::scenes::address(text).ok_or_else(|| Failure::wrong("address"))
}

/// Opens a file or an address in the board's default program.
pub fn launch(board: &impl Board, session: &Session, target: &str) -> Answer {
    if session.xfce {
        let ask = json!({ "do": "launch", "target": target });
        let said = xfce::ask(board, session, &ask).map_err(|e| e.or_late("acilmadi"));
        return said.map(|_| Value::Null);
    }
    let uri = if target.starts_with('/') {
        format!("G.File.new_for_path({}).get_uri()", json!(target))
    } else {
        json!(target).to_string()
    };
    // LibreOffice would first ask about a document it lost (D141).
    let ask = format!(
        "(() => {{ const G = imports.gi.Gio, c = global.create_app_launch_context(0, -1); \
         c.setenv('OOO_DISABLE_RECOVERY', '1'); \
         try {{ return G.AppInfo.launch_default_for_uri({uri}, c); }} \
         catch (e) {{ return String(e.message); }} }})()",
    );
    match desktop(board, session, &ask)? {
        Value::Bool(true) => Ok(Value::Null),
        said => Err(Failure::new("acilmadi", said.as_str().unwrap_or_default())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    fn open() -> Fake {
        Fake::on_screen("ogretmen", 1001)
    }

    fn code(answer: Answer) -> &'static str {
        answer.unwrap_err().code
    }

    #[test]
    fn a_message_is_text_and_never_an_option_or_a_tag() {
        let board = open();
        let with = json!({"text": " --help <b>5 & 3</b>\n", "stays": true});
        answer(&board, "message", &with).unwrap();
        let said = "--urgency=critical --icon=dialog-information -- Mesaj --help &lt;b&gt;5 &amp; 3&lt;/b&gt;";
        assert_eq!(board.called(said), 1, "{:?}", board.calls.lock().unwrap());
        assert_eq!(board.called("runuser -u ogretmen"), 1);
        for bad in ["", "  \n", "a\u{1b}[2J", &"ş".repeat(301)] {
            let said = answer(&board, "message", &json!({ "text": bad }));
            assert_eq!(code(said), "istek", "{bad}");
        }
        // `notify-send` would make a tag of the first and a new line of the second.
        let with = json!({"text": r"\74b\76 C:\notlar"});
        answer(&board, "message", &with).unwrap();
        assert_eq!(board.called(r"Mesaj \\74b\\76 C:\\notlar"), 1);
        let longest = json!({"text": "ş".repeat(300)});
        assert!(answer(&board, "message", &longest).is_ok());
    }

    #[test]
    fn only_pages_of_the_internet_are_opened() {
        for good in ["https://www.eba.gov.tr", "HTTP://a.b/c?d=e#f"] {
            assert!(address(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "eba.gov.tr",
            "file:///etc/passwd",
            "https://",
            "https:///a",
            "https://a b",
            "javascript:1",
        ] {
            assert!(address(bad).is_err(), "{bad}");
        }
        let board = open().on("Eval", &["(true, '\"true\"')", "(true, '\"%22yok%22\"')"]);
        let page = json!({"address": "https://a.b/'\"+x"});
        assert_eq!(answer(&board, "page", &page), Ok(Value::Null));
        assert_eq!(code(answer(&board, "page", &page)), "acilmadi");
    }

    #[test]
    fn nothing_is_shown_behind_the_lock() {
        let locked = Fake::logged_in();
        let said = answer(&locked, "message", &json!({"text": "Merhaba"}));
        assert_eq!(code(said), "ekran-kilitli");
        let page = json!({"address": "https://a.b"});
        assert_eq!(code(answer(&locked, "page", &page)), "ekran-kilitli");
        assert_eq!(code(answer(&Fake::default(), "page", &page)), "oturum");
    }
}
