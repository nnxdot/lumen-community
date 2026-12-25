//! Push to a phone whose app is closed (`docs/PUSH.md`): a device gives the engine its push token and a key of its
//! own; the engine a thread lives on seals each notice to that key and asks the relay to deliver the sealed bytes.

use serde::{Deserialize, Serialize};

use crate::*;

/// The feature name an engine with push sends in `EngineInfo.features`.
pub const FEATURE_PUSH: &str = "push";

string_enum!(
    /// The push service a token belongs to. `apns` is written into the contract for the iPhone app later; no engine
    /// or relay of this round sends through it.
    PushService { Fcm = "fcm", Apns = "apns" }
);

string_enum!(
    /// Why pushes are not going out, in a word the UI words.
    PushProblem {
        NoRelay = "no-relay",
        RelayHasNoPush = "relay-has-no-push",
        Unreachable = "unreachable",
        Limited = "limited",
        Refused = "refused"
    }
);

/// `push.register`: from a device, its token and its key. One registration per device; a new one replaces it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PushRegisterParams {
    pub service: PushService,
    /// The system's push token: at most 4,096 printable ASCII characters.
    pub token: String,
    /// 32 random bytes the device made for this token, base64url without padding: every notice is sealed with it.
    pub key: String,
    /// LIVE.md (round 23): the device shows live cards, so it takes `live` pushes. Absent (older phones): it never
    /// gets one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub live: bool,
}

/// A device's own standing, the reply to its `push.register`, `push.unregister` and `push.get`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PushMine {
    /// This device gets pushes from this computer.
    pub registered: bool,
    /// The computer has a relay set (pushes need one).
    pub relay: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<PushProblem>,
}

/// One device that gets pushes, as a computer's own app sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PushDevice {
    pub device_id: Id,
    pub service: PushService,
    pub since: Time,
    /// The last push that went to it, when one has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_at: Option<Time>,
}

/// `push.get` from a local connection, and the `push` event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PushState {
    pub relay: bool,
    pub devices: Vec<PushDevice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<PushProblem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem_at: Option<Time>,
}

/// `push`: to local connections that have called `sync`, when the list or its problem changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PushEvent {
    pub push: PushState,
}

/// What a sealed push says once the device opens it. Never seen by the relay or the push service.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "camelCase")]
#[allow(clippy::large_enum_variant)]
pub enum PushMessage {
    /// A notice to show: the alert's facts, as the engine sent them in its `alert` event (long fields shortened to
    /// fit a push), with the agent's and the computer's names, so the device words it as the in-app notice is.
    #[serde(rename_all = "camelCase")]
    Alert { alert: Alert, agent: String, machine: String, machine_id: Id, sent: Time },
    /// Take a shown notice down: the thing was answered, or no longer needs the person.
    #[serde(rename_all = "camelCase")]
    Gone { alert_id: Id, thread_id: Id, machine_id: Id, sent: Time },
    /// LIVE.md (round 23): the computer's live threads, whole (only to a device that asked for them and is not
    /// connected to that computer).
    #[serde(rename_all = "camelCase")]
    Live { live: LiveSet, sent: Time },
}
