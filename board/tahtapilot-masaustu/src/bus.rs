//! The session's D-Bus side, behind a trait so the agent can be tested
//! without a bus: notifications with buttons, MPRIS media players and
//! logind power (docs/PROTOCOL.md §13, ADR 0020 §5 and §6).

use std::future::Future;
use std::time::Duration;

use tp_protocol::v2::{Action, Media, MediaStatus, PowerAction};

/// One desktop notification; `replaces` is 0 for a new one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub replaces: u32,
    pub summary: String,
    /// Plain text: the bus side escapes it, since servers may read markup.
    pub body: String,
    /// `(key, label)` of each button.
    pub actions: Vec<(&'static str, &'static str)>,
    /// Shown above everything and not hidden by do-not-disturb.
    pub urgent: bool,
    /// `None` keeps the notification until it is closed.
    pub timeout: Option<Duration>,
}

impl Note {
    /// A notification that goes away by itself after the server's time.
    #[must_use]
    pub fn info(summary: &str, body: &str) -> Self {
        Self {
            replaces: 0,
            summary: summary.to_owned(),
            body: body.to_owned(),
            actions: Vec::new(),
            urgent: false,
            timeout: Some(Duration::from_secs(10)),
        }
    }
}

/// The menu shortcuts (`tahtapilot-masaustu baglan|unut|birak`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    /// "Telefonla bağlan": show the pairing QR.
    Connect,
    /// "Telefonları unut": ask, then revoke every paired phone.
    Forget,
    /// "Denetimi bitir": end the phone's lease.
    Release,
}

impl Menu {
    /// The command-line word of each shortcut.
    pub const ALL: [(&'static str, Self); 3] = [
        ("baglan", Self::Connect),
        ("unut", Self::Forget),
        ("birak", Self::Release),
    ];

    /// The agent's bus method for it.
    #[must_use]
    pub fn method(self) -> &'static str {
        match self {
            Self::Connect => "Connect",
            Self::Forget => "Forget",
            Self::Release => "Release",
        }
    }
}

/// What arrives from the bus by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BusEvent {
    /// A notification's button was pressed.
    Action {
        note: u32,
        key: String,
    },
    /// A notification went away (closed, expired or dismissed).
    Closed {
        note: u32,
    },
    Menu(Menu),
    /// The teacher closed the pairing window while it showed this drawing.
    WindowClosed(u64),
    /// "Reddet" on the pairing window's drawing of that number.
    WindowReject(u64),
}

/// What logind lets this session do without asking for a password.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rights {
    pub power_off: bool,
    pub reboot: bool,
}

impl Rights {
    #[must_use]
    pub fn allows(self, action: PowerAction) -> bool {
        match action {
            PowerAction::Off => self.power_off,
            PowerAction::Reboot => self.reboot,
        }
    }
}

/// The error `media_act` gives when no player is on the bus.
pub const NO_PLAYER: &str = "no_player";

pub trait Bus: Send + Sync + 'static {
    /// Shows or replaces a notification and returns its id.
    fn notify(&self, note: Note) -> impl Future<Output = Result<u32, String>> + Send;
    fn close(&self, note: u32) -> impl Future<Output = ()> + Send;
    /// The state of the MPRIS player that process `pid` owns.
    fn media(&self, pid: Option<u32>) -> impl Future<Output = Option<Media>> + Send;
    /// Play, pause, toggle, next or previous on that player; [`NO_PLAYER`]
    /// when it has none.
    fn media_act(
        &self,
        action: Action,
        pid: Option<u32>,
    ) -> impl Future<Output = Result<(), String>> + Send;
    fn rights(&self) -> impl Future<Output = Rights> + Send;
    fn power(&self, action: PowerAction) -> impl Future<Output = Result<(), String>> + Send;
}

/// MPRIS `PlaybackStatus`.
#[must_use]
pub fn media_status(status: &str) -> Option<MediaStatus> {
    match status {
        "Playing" => Some(MediaStatus::Playing),
        "Paused" => Some(MediaStatus::Paused),
        "Stopped" => Some(MediaStatus::Stopped),
        _ => None,
    }
}

/// An MPRIS time (microseconds) in milliseconds; players report -1 or 0
/// for unknown.
#[must_use]
pub fn micros_to_ms(us: i64) -> Option<u64> {
    u64::try_from(us).ok().filter(|&v| v > 0).map(|v| v / 1000)
}

/// logind's `CanPowerOff`/`CanReboot`: only "yes" works without a password
/// prompt nobody at the board asked for.
#[must_use]
pub fn logind_allows(answer: &str) -> bool {
    answer == "yes"
}

/// Text a phone chose (a device name), safe to show: no control
/// characters and no bidirectional overrides that could disguise it.
#[must_use]
pub fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
        })
        .collect()
}

/// Notification body text with the markup characters escaped.
#[must_use]
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bus_values_are_read_strictly() {
        assert_eq!(media_status("Playing"), Some(MediaStatus::Playing));
        assert_eq!(media_status("playing"), None);
        assert_eq!(micros_to_ms(83_500_000), Some(83_500));
        assert_eq!(micros_to_ms(-1), None);
        assert_eq!(micros_to_ms(0), None);
        assert!(logind_allows("yes"));
        assert!(
            !logind_allows("challenge"),
            "a password prompt is not a right"
        );
        assert!(!logind_allows("na"));
        assert_eq!(
            escape("<b>Ali & Can</b>"),
            "&lt;b&gt;Ali &amp; Can&lt;/b&gt;"
        );
        assert_eq!(clean("Ali\n\u{202E}naC\u{7}"), "AlinaC");
        let rights = Rights {
            power_off: true,
            reboot: false,
        };
        assert!(rights.allows(PowerAction::Off) && !rights.allows(PowerAction::Reboot));
    }

    #[test]
    fn menu_words_are_unique() {
        let words: std::collections::HashSet<_> = Menu::ALL.iter().map(|m| m.0).collect();
        let methods: std::collections::HashSet<_> =
            Menu::ALL.iter().map(|m| m.1.method()).collect();
        assert_eq!(methods.len(), Menu::ALL.len());
        assert_eq!(words.len(), Menu::ALL.len());
    }

    #[test]
    fn each_menu_entry_runs_its_shortcut() {
        let entries = [
            include_str!("../menu/tahtapilot-baglan.desktop"),
            include_str!("../menu/tahtapilot-unut.desktop"),
            include_str!("../menu/tahtapilot-birak.desktop"),
        ];
        for (entry, (word, _)) in entries.iter().zip(Menu::ALL) {
            let exec = entry.lines().find_map(|l| l.strip_prefix("Exec=")).unwrap();
            assert_eq!(exec, format!("/usr/bin/tahtapilot-masaustu {word}"));
            // ADR 0022: each entry names its own icon, shipped beside it.
            let icon = entry.lines().find_map(|l| l.strip_prefix("Icon=")).unwrap();
            assert_eq!(icon, format!("tahtapilot-{word}"));
            let svg = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("menu/icons")
                .join(format!("{icon}.svg"));
            assert!(std::fs::read_to_string(svg).unwrap().starts_with("<svg"));
        }
    }
}
