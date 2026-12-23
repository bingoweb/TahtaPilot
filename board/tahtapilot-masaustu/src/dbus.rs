//! [`Bus`] over the real session and system buses (zbus): the
//! notification server, MPRIS players, logind, and the agent's own name for
//! the menu shortcuts.

use std::collections::HashMap;

use futures_util::StreamExt;
use tokio::sync::{mpsc, watch};
use tp_protocol::v2::{Action, Media, PowerAction};
use zbus::proxy::CacheProperties;
use zbus::{Connection, MatchRule, MessageStream, OwnedVariant, Variant};

use crate::bus::{
    Bus, BusEvent, Menu, NO_PLAYER, Note, Rights, escape, logind_allows, media_status, micros_to_ms,
};

/// The agent's name on the session bus, its object and interface.
pub const NAME: &str = "tr.org.tahtapilot.Masaustu";
pub const PATH: &str = "/tr/org/tahtapilot/Masaustu";
pub const INTERFACE: &str = "tr.org.tahtapilot.Masaustu1";
/// Shown as the sender of every notification.
const APP: &str = "TahtaPilot";
const MPRIS: &str = "org.mpris.MediaPlayer2.";

#[zbus::proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications"
)]
trait Notifications {
    #[expect(clippy::too_many_arguments, reason = "the D-Bus method's signature")]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: &[&str],
        hints: &HashMap<&str, Variant<'_>>,
        expire_timeout: i32,
    ) -> zbus::Result<u32>;
    fn close_notification(&self, id: u32) -> zbus::Result<()>;
    #[zbus(signal)]
    fn action_invoked(&self, id: u32, action_key: String) -> zbus::Result<()>;
    #[zbus(signal)]
    fn notification_closed(&self, id: u32, reason: u32) -> zbus::Result<()>;
}

#[zbus::proxy(
    interface = "org.mpris.MediaPlayer2.Player",
    default_path = "/org/mpris/MediaPlayer2"
)]
trait Player {
    fn play(&self) -> zbus::Result<()>;
    fn pause(&self) -> zbus::Result<()>;
    fn play_pause(&self) -> zbus::Result<()>;
    fn next(&self) -> zbus::Result<()>;
    fn previous(&self) -> zbus::Result<()>;
    #[zbus(property)]
    fn playback_status(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn position(&self) -> zbus::Result<i64>;
    #[zbus(property)]
    fn metadata(&self) -> zbus::Result<HashMap<String, OwnedVariant>>;
}

#[zbus::proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
trait Login {
    fn can_power_off(&self) -> zbus::Result<String>;
    fn can_reboot(&self) -> zbus::Result<String>;
    fn power_off(&self, interactive: bool) -> zbus::Result<()>;
    fn reboot(&self, interactive: bool) -> zbus::Result<()>;
}

/// The menu shortcuts' methods; each only passes the press to the agent.
struct Shortcuts {
    events: mpsc::Sender<BusEvent>,
}

#[zbus::interface(name = "tr.org.tahtapilot.Masaustu1")]
impl Shortcuts {
    fn connect(&self) {
        let _ = self.events.try_send(BusEvent::Menu(Menu::Connect));
    }
    fn forget(&self) {
        let _ = self.events.try_send(BusEvent::Menu(Menu::Forget));
    }
    fn release(&self) {
        let _ = self.events.try_send(BusEvent::Menu(Menu::Release));
    }
}

pub struct DBus {
    session: Option<Connection>,
    names: Option<zbus::fdo::DBusProxy<'static>>,
    notes: Option<NotificationsProxy<'static>>,
    login: Option<LoginProxy<'static>>,
}

/// Another desktop agent already owns the agent's bus name in this session.
#[derive(Debug)]
pub struct Taken;

impl DBus {
    /// Joins both buses; a bus that cannot be reached leaves its parts off
    /// (no notifications, no power) instead of stopping the agent.
    /// Notification buttons and menu presses go to `events`; `media` is
    /// bumped when a player appears, goes or changes.
    ///
    /// # Errors
    /// `Taken` when another agent already serves this session: two agents
    /// would take the service's single agent slot from each other forever.
    pub async fn connect(
        events: mpsc::Sender<BusEvent>,
        media: watch::Sender<u64>,
    ) -> Result<Self, Taken> {
        let session = match session(events.clone()).await {
            Ok(c) => Some(c),
            Err(zbus::Error::NameTaken) => return Err(Taken),
            Err(e) => {
                tracing::warn!(err = %e, "session bus not reachable");
                None
            }
        };
        let login = match Connection::system().await {
            Ok(c) => LoginProxy::new(&c).await.ok(),
            Err(e) => {
                tracing::warn!(err = %e, "system bus not reachable");
                None
            }
        };
        let (mut names, mut notes) = (None, None);
        if let Some(conn) = &session {
            names = zbus::fdo::DBusProxy::new(conn).await.ok();
            notes = NotificationsProxy::new(conn).await.ok();
            if let Some(notes) = &notes {
                tokio::spawn(watch_notes(notes.clone(), events));
            }
            tokio::spawn(watch_media(conn.clone(), media));
        }
        Ok(Self {
            session,
            names,
            notes,
            login,
        })
    }

    /// The MPRIS player that process `pid` (the media window's) owns: a
    /// browser tab playing elsewhere is never the one acted on.
    async fn player(&self, pid: Option<u32>) -> Option<(PlayerProxy<'static>, String)> {
        let (pid, conn, names) = (pid?, self.session.as_ref()?, self.names.as_ref()?);
        for name in names.list_names().await.ok()? {
            if !name.starts_with(MPRIS)
                || names
                    .get_connection_unix_process_id(name.as_ref())
                    .await
                    .ok()
                    != Some(pid)
            {
                continue;
            }
            let player = PlayerProxy::builder(conn)
                .destination(name.to_string())
                .cache_properties(CacheProperties::No)
                .build()
                .await
                .ok()?;
            let status = player.playback_status().await.ok()?;
            return Some((player, status));
        }
        None
    }
}

async fn session(events: mpsc::Sender<BusEvent>) -> zbus::Result<Connection> {
    let named = zbus::connection::Builder::session()
        .name(NAME)
        .serve_at(PATH, Shortcuts { events })
        .build()
        .await;
    match named {
        Ok(c) => Ok(c),
        Err(zbus::Error::NameTaken) => Err(zbus::Error::NameTaken),
        Err(e) => {
            // The name could not be asked for: work on, without the shortcuts.
            tracing::warn!(err = %e, "menu name not taken");
            Connection::session().await
        }
    }
}

/// Passes notification signals on; a full queue drops them rather than
/// stall the bus connection (zbus waits for every signal stream).
async fn watch_notes(proxy: NotificationsProxy<'static>, events: mpsc::Sender<BusEvent>) {
    let (Ok(mut actions), Ok(mut closed)) = (
        proxy.receive_action_invoked().await,
        proxy.receive_notification_closed().await,
    ) else {
        tracing::warn!("notification signals not available");
        return;
    };
    loop {
        let event = tokio::select! {
            Some(s) = actions.next() => match s.args() {
                Ok(a) => BusEvent::Action { note: a.id, key: a.action_key },
                Err(_) => continue,
            },
            Some(s) = closed.next() => match s.args() {
                Ok(a) => BusEvent::Closed { note: a.id },
                Err(_) => continue,
            },
            else => return,
        };
        match events.try_send(event) {
            Err(mpsc::error::TrySendError::Closed(_)) => return,
            Err(mpsc::error::TrySendError::Full(_)) => tracing::warn!("notification event dropped"),
            Ok(()) => {}
        }
    }
}

async fn watch_media(conn: Connection, media: watch::Sender<u64>) {
    let rules = [
        MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface("org.freedesktop.DBus.Properties")
            .member("PropertiesChanged")
            .path("/org/mpris/MediaPlayer2")
            .build(),
        // A jump inside the film changes no property.
        MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface("org.mpris.MediaPlayer2.Player")
            .member("Seeked")
            .path("/org/mpris/MediaPlayer2")
            .build(),
        MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .sender("org.freedesktop.DBus")
            .interface("org.freedesktop.DBus")
            .member("NameOwnerChanged")
            .arg0ns("org.mpris.MediaPlayer2")
            .build(),
    ];
    let mut streams = Vec::new();
    for rule in rules {
        match rule {
            Ok(rule) => match MessageStream::for_match_rule(rule, &conn, None).await {
                Ok(s) => streams.push(s),
                Err(e) => tracing::warn!(err = %e, "media signals not available"),
            },
            Err(e) => tracing::warn!(err = %e, "media rule"),
        }
    }
    let mut all = futures_util::stream::select_all(streams);
    while all.next().await.is_some() {
        media.send_modify(|n| *n = n.wrapping_add(1));
    }
}

impl Bus for DBus {
    async fn notify(&self, note: Note) -> Result<u32, String> {
        let proxy = self.notes.as_ref().ok_or("no_bus")?;
        let actions: Vec<&str> = note.actions.iter().flat_map(|(k, l)| [*k, *l]).collect();
        let mut hints = HashMap::new();
        hints.insert("urgency", Variant::from(if note.urgent { 2_u8 } else { 1 }));
        let timeout = note
            .timeout
            .map_or(0, |t| i32::try_from(t.as_millis()).unwrap_or(i32::MAX));
        proxy
            .notify(
                APP,
                note.replaces,
                "",
                &note.summary,
                &escape(&note.body),
                &actions,
                &hints,
                timeout,
            )
            .await
            .map_err(|e| e.to_string())
    }

    async fn close(&self, note: u32) {
        if let Some(proxy) = &self.notes {
            let _ = proxy.close_notification(note).await;
        }
    }

    async fn media(&self, pid: Option<u32>) -> Option<Media> {
        let (player, status) = self.player(pid).await?;
        let length = player.metadata().await.ok().and_then(|m| {
            let v = m.get("mpris:length")?;
            i64::try_from(v)
                .ok()
                .or_else(|| u64::try_from(v).ok().and_then(|u| i64::try_from(u).ok()))
        });
        Some(Media {
            status: media_status(&status)?,
            position_ms: player.position().await.ok().and_then(micros_to_ms),
            length_ms: length.and_then(micros_to_ms),
        })
    }

    async fn media_act(&self, action: Action, pid: Option<u32>) -> Result<(), String> {
        let (player, _) = self.player(pid).await.ok_or(NO_PLAYER)?;
        match action {
            Action::Play => player.play().await,
            Action::Pause => player.pause().await,
            Action::Toggle => player.play_pause().await,
            Action::Next => player.next().await,
            Action::Prev => player.previous().await,
            _ => return Err("unsupported".into()),
        }
        .map_err(|e| e.to_string())
    }

    async fn rights(&self) -> Rights {
        let Some(login) = &self.login else {
            return Rights::default();
        };
        Rights {
            power_off: login.can_power_off().await.is_ok_and(|a| logind_allows(&a)),
            reboot: login.can_reboot().await.is_ok_and(|a| logind_allows(&a)),
        }
    }

    async fn power(&self, action: PowerAction) -> Result<(), String> {
        let login = self.login.as_ref().ok_or("no_bus")?;
        match action {
            PowerAction::Off => login.power_off(false).await,
            PowerAction::Reboot => login.reboot(false).await,
        }
        .map_err(|e| e.to_string())
    }
}

/// A menu shortcut: passes the press to the running agent. Without one it
/// says so in a notification, since a menu entry has no terminal.
pub async fn press(menu: Menu) -> Result<(), String> {
    let method = menu.method();
    let conn = Connection::session().await.map_err(|e| e.to_string())?;
    let sent = conn
        .call_method(Some(NAME), PATH, Some(INTERFACE), method, &())
        .await;
    if sent.is_err() {
        if let Ok(proxy) = NotificationsProxy::new(&conn).await {
            let hints = HashMap::new();
            let _ = proxy
                .notify(
                    APP,
                    0,
                    "",
                    "TahtaPilot çalışmıyor",
                    "Tahtayı yeniden başlatın; sorun sürerse okul yöneticisine bildirin.",
                    &[],
                    &hints,
                    10_000,
                )
                .await;
        }
        return Err("the agent is not running".into());
    }
    Ok(())
}
