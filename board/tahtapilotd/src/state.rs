//! The owner of the board's state, model 2 (ADR 0020 §2). The desktop agent
//! reports facts, the service adds what only it knows (controller, incoming
//! file, opened file, screen frames) and publishes whole snapshots. Every
//! published snapshot passed [`State::check`], so the phone never gets what
//! it would refuse.

use serde::{Deserialize, Deserializer};
use serde_json::Value;
use tp_protocol::v2::{
    Audio, Controller, Focus, IncomingState, Media, OpenFile, Power, STATE_MODEL, Screen, State,
    Window,
};

pub struct Owner {
    state: State,
    dirty: bool,
}

/// A fact report from the agent: each present key replaces that part of the
/// state; `null` clears a nullable part.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Facts {
    #[serde(default)]
    focus: Part<Focus>,
    #[serde(default)]
    windows: Option<Vec<Window>>,
    #[serde(default)]
    media: Part<Media>,
    #[serde(default)]
    audio: Part<Audio>,
    #[serde(default)]
    power: Option<Power>,
    /// The agent may only clear `open` (the program closed); setting it is
    /// the service's, after a `file.open` the agent confirmed.
    #[serde(default)]
    open: Part<Never>,
}

/// Matches only `null`.
#[derive(Debug, Deserialize)]
enum Never {}

/// A nullable part of a report: absent keeps it, present (even `null`) sets it.
#[derive(Debug, Default)]
enum Part<T> {
    #[default]
    Keep,
    Set(Option<T>),
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Part<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Option::<T>::deserialize(d).map(Part::Set)
    }
}

impl Owner {
    /// An empty state at `rev`; the agent fills it in once it connects.
    #[must_use]
    pub fn new(rev: u64) -> Self {
        Self {
            state: State {
                model: STATE_MODEL,
                rev,
                controller: None,
                incoming: None,
                open: None,
                focus: None,
                windows: Vec::new(),
                media: None,
                audio: None,
                screen: None,
                power: Power {
                    can_power_off: false,
                    can_reboot: false,
                    pending: None,
                },
            },
            dirty: true,
        }
    }

    #[must_use]
    pub fn state(&self) -> &State {
        &self.state
    }

    /// Applies an agent report; nothing changes when any part breaks a rule.
    ///
    /// # Errors
    /// Why the report was refused.
    #[cfg(test)]
    pub fn apply_facts(&mut self, facts: &str) -> Result<(), String> {
        self.apply(serde_json::from_str(facts).map_err(|e| e.to_string())?)
    }

    /// Applies an agent report (`facts`), whole or not at all.
    ///
    /// # Errors
    /// A report that breaks the schema or the state's rules.
    pub fn apply(&mut self, facts: serde_json::Value) -> Result<(), String> {
        let facts: Facts = serde_json::from_value(facts).map_err(|e| e.to_string())?;
        let mut next = self.state.clone();
        if let Part::Set(focus) = facts.focus {
            next.focus = focus;
        }
        if let Some(windows) = facts.windows {
            next.windows = windows;
        }
        if let Part::Set(media) = facts.media {
            next.media = media;
        }
        if let Part::Set(audio) = facts.audio {
            next.audio = audio;
        }
        if let Some(power) = facts.power {
            next.power = power;
        }
        if let Part::Set(_) = facts.open {
            next.open = None;
        }
        next.check()?;
        self.replace(next);
        Ok(())
    }

    fn replace(&mut self, next: State) {
        if next != self.state {
            self.state = next;
            self.dirty = true;
        }
    }

    /// Sets a part only the service knows; a value breaking a rule is a bug
    /// in the caller and is refused.
    fn set(&mut self, change: impl FnOnce(&mut State)) -> Result<(), String> {
        let mut next = self.state.clone();
        change(&mut next);
        next.check()?;
        self.replace(next);
        Ok(())
    }

    /// # Errors
    /// When the badge breaks a rule (the server checked it already).
    pub fn set_controller(&mut self, controller: Option<Controller>) -> Result<(), String> {
        self.set(|s| s.controller = controller)
    }

    /// # Errors
    /// When the material id is malformed.
    pub fn set_incoming(&mut self, incoming: Option<IncomingState>) -> Result<(), String> {
        self.set(|s| s.incoming = incoming)
    }

    /// # Errors
    /// When the material id is malformed.
    pub fn set_open(&mut self, open: Option<OpenFile>) -> Result<(), String> {
        self.set(|s| s.open = open)
    }

    /// # Errors
    /// When `seq` is 0.
    pub fn set_screen(&mut self, screen: Option<Screen>) -> Result<(), String> {
        self.set(|s| s.screen = screen)
    }

    /// Forgets what only the agent knows, when it disconnects; `open` too,
    /// since a new agent cannot tell when that program closes.
    pub fn agent_gone(&mut self) {
        let mut next = self.state.clone();
        next.open = None;
        next.focus = None;
        next.windows.clear();
        next.media = None;
        next.audio = None;
        next.power = Power {
            can_power_off: false,
            can_reboot: false,
            pending: None,
        };
        if let Some(screen) = &mut next.screen {
            screen.live = false;
        }
        self.replace(next);
    }

    /// The next state envelope when something changed since the last one.
    pub fn publish(&mut self) -> Option<Value> {
        if !self.dirty {
            return None;
        }
        self.dirty = false;
        self.state.rev += 1;
        Some(self.envelope())
    }

    /// The current state as a snapshot envelope (for a `sync`).
    pub fn snapshot(&mut self) -> Value {
        self.publish().unwrap_or_else(|| self.envelope())
    }

    #[must_use]
    pub fn rev(&self) -> u64 {
        self.state.rev
    }

    fn envelope(&self) -> Value {
        serde_json::json!({
            "v": tp_protocol::VERSION,
            "kind": "state",
            "rev": self.state.rev,
            "snapshot": self.state,
        })
    }
}

#[cfg(test)]
mod tests {
    use tp_protocol::v2::{FailReason, ProgramKind};

    use super::*;

    fn published(owner: &mut Owner) -> Value {
        owner.publish().expect("a change to publish")
    }

    #[test]
    fn starts_empty_and_valid() {
        let mut owner = Owner::new(41);
        let env = published(&mut owner);
        assert_eq!(env["rev"], 42);
        let raw = serde_json::to_string(&env).unwrap();
        let decoded = tp_protocol::decode(raw.as_bytes()).unwrap();
        let snapshot = decoded.snapshot.unwrap();
        let state = State::parse(&snapshot).unwrap();
        assert_eq!(state.rev, 42);
        assert!(owner.publish().is_none(), "nothing changed");
        assert_eq!(
            owner.snapshot()["rev"],
            42,
            "a sync repeats the current rev"
        );
    }

    #[test]
    fn facts_replace_their_parts_and_null_clears() {
        let mut owner = Owner::new(0);
        owner.publish();
        owner
            .apply_facts(r#"{"focus":{"window":"4a0000c","kind":"pdf","fullscreen":true},"windows":[{"id":"4a0000c","kind":"pdf","app":"evince","minimized":false}],"audio":{"volume":100,"muted":false},"power":{"canPowerOff":true,"canReboot":true,"pending":null}}"#)
            .unwrap();
        assert_eq!(published(&mut owner)["snapshot"]["focus"]["kind"], "pdf");
        owner.apply_facts(r#"{"focus":null}"#).unwrap();
        let env = published(&mut owner);
        assert_eq!(env["snapshot"]["focus"], Value::Null);
        assert_eq!(env["snapshot"]["audio"]["volume"], 100, "absent keys stay");
        owner
            .apply_facts(r#"{"audio":{"volume":100,"muted":false}}"#)
            .unwrap();
        assert!(owner.publish().is_none(), "the same facts change nothing");
    }

    #[test]
    fn a_bad_report_changes_nothing() {
        let mut owner = Owner::new(0);
        owner.publish();
        for bad in [
            r#"{"audio":{"volume":151,"muted":false}}"#,
            r#"{"focus":{"window":"xyz","kind":"pdf","fullscreen":false}}"#,
            r#"{"windows":[{"id":"1","kind":"pdf","app":"Belge — Ali.pdf","minimized":false}]}"#,
            r#"{"title":"x"}"#,
            r#"{"open":{"materialId":"TWF0ZXJpYWxNYXRlcmlhbA","kind":"pdf"}}"#,
            r#"{"focus":{"window":"1","kind":"pdf","fullscreen":false},"audio":{"volume":999,"muted":false}}"#,
        ] {
            assert!(owner.apply_facts(bad).is_err(), "{bad}");
        }
        assert!(owner.publish().is_none());
        assert_eq!(
            owner.state().focus,
            None,
            "a half-valid report is refused whole"
        );
    }

    #[test]
    fn service_parts_and_agent_loss() {
        let mut owner = Owner::new(0);
        let id = "TWF0ZXJpYWxNYXRlcmlhbA".to_owned();
        owner
            .set_incoming(Some(IncomingState::Failed {
                material_id: id.clone(),
                reason: FailReason::Checksum,
            }))
            .unwrap();
        owner
            .set_open(Some(OpenFile {
                material_id: id,
                kind: ProgramKind::Pdf,
            }))
            .unwrap();
        assert!(
            owner
                .set_screen(Some(Screen {
                    seq: 0,
                    at: 1,
                    live: false
                }))
                .is_err()
        );
        owner
            .set_screen(Some(Screen {
                seq: 3,
                at: 1,
                live: true,
            }))
            .unwrap();
        owner
            .apply_facts(r#"{"audio":{"volume":20,"muted":true}}"#)
            .unwrap();
        owner.apply_facts(r#"{"open":null}"#).unwrap();
        assert_eq!(owner.state().open, None);
        owner
            .set_open(Some(OpenFile {
                material_id: "M".repeat(22),
                kind: ProgramKind::Pdf,
            }))
            .unwrap();
        owner.agent_gone();
        let s = owner.state();
        assert_eq!(
            (s.audio.as_ref(), s.screen.as_ref().map(|x| x.live)),
            (None, Some(false))
        );
        assert_eq!(s.open, None, "a new agent cannot clear it");
        assert!(s.incoming.is_some(), "the service's parts stay");
    }
}
