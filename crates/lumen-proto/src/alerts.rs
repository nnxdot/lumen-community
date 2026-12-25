//! Notifications (`docs/NOTIFY.md`): what the engine says is worth a notice, once for every client, and the person's
//! choices about them, kept by the engine.

use serde::{Deserialize, Serialize};

use crate::*;

/// The feature name an engine with alerts sends in `EngineInfo.features`.
pub const FEATURE_ALERTS: &str = "alerts";

string_enum!(
    /// What an alert is about.
    AlertKind { Request = "request", Question = "question", Failure = "failure", Review = "review",
        // BOTS.md: only from a bot that watches: a run that ended with nothing to review, an agent's limit.
        Finished = "finished", Limit = "limit",
        // TOOLS.md: an agent's `notify_user`, its words in `detail`.
        Note = "note" }
);

/// Something worth a notice, as facts. Sent once, in an `alert` event; the UI and the shell word it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    pub id: Id,
    pub thread_id: Id,
    pub kind: AlertKind,
    pub at: Time,
    /// The thread's title now; `""` until it has one.
    pub title: String,
    pub agent_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    /// request, question: the Pending to answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<RequestTool>,
    /// A request to run: the whole command, never shortened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// question: its text; failure: the failing line; review: the first sentence; a request for another tool: its
    /// name. At most 2,000 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// review: the files changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<u32>,
    /// BOTS.md: the bot that tells of it (it watches the thread, or the agents' limits).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_id: Option<Id>,
    /// The bot's name then, for the notice's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_name: Option<String>,
    /// limit: how much of the window is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pct: Option<u32>,
    /// request: the add-on that asks (ADDONS.md §1.4), by its name, for the notice's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addon: Option<String>,
}

/// Which kinds are worth a notice. All on at first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AlertKinds {
    pub request: bool,
    pub question: bool,
    pub failure: bool,
    pub review: bool,
}

impl Default for AlertKinds {
    fn default() -> Self {
        AlertKinds { request: true, question: true, failure: true, review: true }
    }
}

impl AlertKinds {
    pub fn on(&self, kind: AlertKind) -> bool {
        match kind {
            AlertKind::Request => self.request,
            AlertKind::Question => self.question,
            AlertKind::Failure => self.failure,
            AlertKind::Review => self.review,
            // A bot's own: its watch decides.
            AlertKind::Finished | AlertKind::Limit => true,
            // TOOLS.md: an agent's note, which it sends only now and then (`notify_user`, six an hour).
            AlertKind::Note => true,
            AlertKind::Unknown => false,
        }
    }
}

/// Do not disturb: minutes after midnight on the engine's computer, 0 to 1439. `from` later than `to` crosses
/// midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AlertQuiet {
    pub from: u32,
    pub to: u32,
}

impl AlertQuiet {
    /// Whether a minute of the day falls inside the quiet hours (`from` inclusive, `to` not).
    pub fn holds(&self, minute: u32) -> bool {
        if self.from <= self.to {
            (self.from..self.to).contains(&minute)
        } else {
            minute >= self.from || minute < self.to
        }
    }
}

/// The person's choices about notices. The same for every device.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AlertSettings {
    #[serde(default)]
    pub kinds: AlertKinds,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet: Option<AlertQuiet>,
    #[serde(default)]
    pub paused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone_idle_minutes: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub always_phone: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desktop_active: Option<bool>,
    /// Recent non-actionable alerts suppressed on the desktop, for Android catch-up.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phone_muted: Vec<String>,
}

/// `alerts.set`'s kinds: each changed only when given.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AlertKindsSet {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<bool>,
}

/// `alerts.set`. `quiet: null` takes the quiet hours away; absent leaves them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AlertsSetParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<AlertKindsSet>,
    #[serde(default, deserialize_with = "some_or_null", skip_serializing_if = "Option::is_none")]
    pub quiet: Option<Option<AlertQuiet>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone_idle_minutes: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub always_phone: Option<bool>,
}

/// A field that is absent (`None`), `null` (`Some(None)`) or a value.
fn some_or_null<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

/// The reply of `alerts.get` and `alerts.set`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AlertsReply {
    pub settings: AlertSettings,
}

/// `alert`: to every connection that has called `sync`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AlertEvent {
    pub alert: Alert,
}

/// `alerts`: the settings changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AlertsEvent {
    pub settings: AlertSettings,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_hours_cross_midnight() {
        let night = AlertQuiet { from: 22 * 60, to: 7 * 60 };
        assert!(night.holds(23 * 60));
        assert!(night.holds(0));
        assert!(night.holds(7 * 60 - 1));
        assert!(!night.holds(7 * 60));
        assert!(!night.holds(12 * 60));
        let day = AlertQuiet { from: 9 * 60, to: 17 * 60 };
        assert!(day.holds(9 * 60));
        assert!(!day.holds(17 * 60));
        assert!(!day.holds(8 * 60));
    }

    #[test]
    fn quiet_null_and_absent_differ() {
        let p: AlertsSetParams = serde_json::from_str(r#"{"quiet":null}"#).unwrap();
        assert_eq!(p.quiet, Some(None));
        let p: AlertsSetParams = serde_json::from_str(r#"{}"#).unwrap();
        assert_eq!(p.quiet, None);
        let p: AlertsSetParams = serde_json::from_str(r#"{"quiet":{"from":1,"to":2}}"#).unwrap();
        assert_eq!(p.quiet, Some(Some(AlertQuiet { from: 1, to: 2 })));
    }
}
