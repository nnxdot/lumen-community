//! `docs/SET.md`: the set of the person's own devices and computers. Its members, the signed statements the list is
//! worked out from, how each computer is reached, and the methods and event that show it.

use serde::{Deserialize, Serialize};

use crate::*;

/// The feature an engine with the set has (`EngineInfo.features`).
pub const FEATURE_SET: &str = "set";
/// Guest codes grant watch and comment access, optionally to one local conversation.
pub const FEATURE_GUEST_SCOPE: &str = "guest-scope";

/// `remote.pair.guest` returns the ordinary RemoteState. Only omission grants all local conversations.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemotePairGuestParams {
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "guest_thread")]
    pub thread_id: Option<Id>,
}

fn guest_thread<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Id>, D::Error> {
    let id = String::deserialize(d)?;
    if id.trim().is_empty() {
        return Err(serde::de::Error::custom("threadId must name a conversation"));
    }
    Ok(Some(id))
}

string_enum!(MemberKind { Device = "device", Computer = "computer" });
string_enum!(StatementKind {
    Add = "add",
    Remove = "remove",
    Name = "name",
    Key = "key",
    /// R20-PQ-IDS (CRYPTO.md, "Identities"): a member's ML-DSA-65 key, signed by the member itself with both keys.
    /// An engine before round 20 reads it as `unknown` and drops that one statement.
    PqKey = "pqkey"
});
string_enum!(
    /// How this computer reaches another of the set now.
    LinkHow { This = "this", Direct = "direct", Relay = "relay", Connecting = "connecting", Unreachable = "unreachable" }
);

/// A member of the set, as a statement names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub id: Id,
    pub kind: MemberKind,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<DeviceOs>,
    /// Its Ed25519 public key, base64url.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// A device: the SHA-256 (hex) of its device token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_hash: Option<String>,
    /// A computer: its engine's machine id (`Machine.id`, a thread's `machineId`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<Id>,
    /// R20-PQ-IDS: its ML-DSA-65 public key, base64url. Only ever in a `pqkey` statement (an older engine would drop
    /// the field and then fail the signature of any other statement that carried it), and in the list worked out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq: Option<String>,
}

/// One signed change to the list. Its signed bytes are `"lumen-set-statement-v1\n"` and this statement without `sig`
/// as JSON, in this field order; its id is the SHA-256 of those bytes, base64url.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Statement {
    pub v: u32,
    /// The set's id: its first statement's id (that one has `""`).
    pub set: String,
    pub kind: StatementKind,
    pub member: Member,
    pub by: Id,
    pub at: Time,
    /// A removal: the ids of the statements the removed member signed that stay.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keep: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sig: String,
    /// R20-PQ-IDS: the signer's ML-DSA-65 signature, base64url, over the same bytes as `sig` under the context
    /// `lumen-set-statement-pq-v1`. Outside the signed bytes, like `sig`: an engine before round 20 drops it and
    /// still checks `sig` the same.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pqsig: String,
}

/// What a statement's signature is over: `"lumen-set-statement-v1\n"` and the statement without `sig` as JSON. One
/// function for the engine and a phone's shell, which signs with its own key (JOIN.md).
pub fn statement_signed_bytes(s: &Statement) -> Vec<u8> {
    let mut c = s.clone();
    c.sig.clear();
    c.pqsig.clear();
    let mut out = b"lumen-set-statement-v1\n".to_vec();
    out.extend(serde_json::to_vec(&c).expect("a statement serializes"));
    out
}

/// One line of the set's history (JOIN.md, CONNECT-29): a statement, by whom, with names as the list knows them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub at: Time,
    pub kind: StatementKind,
    pub member: HistoryWho,
    pub by: HistoryWho,
    /// A removal: which computers of the set have it, and which don't yet (CONNECT-62).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<Heard>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HistoryWho {
    pub id: Id,
    pub name: String,
    pub kind: MemberKind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Heard {
    pub yes: Vec<Id>,
    pub not_yet: Vec<Id>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SetHistoryReply {
    pub entries: Vec<HistoryEntry>,
}

/// A relay a computer can be reached through.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReachRelay {
    pub address: String,
    pub host_id: String,
}

/// How a computer can be reached, as it last said.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Reach {
    #[serde(default)]
    pub addresses: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<ReachRelay>,
    /// Its remote listener's certificate fingerprint, base64url (REMOTE.md's `f=`), for a device to connect.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fingerprint: String,
    pub at: Time,
}

/// A member as `set.get` shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SetMember {
    pub id: Id,
    pub kind: MemberKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<DeviceOs>,
    pub added_at: Time,
    pub added_by: Id,
    /// A computer: its machine id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<Id>,
    /// A device: connected to this computer now. A computer: this one, or linked now.
    pub online: bool,
    /// A computer: how this one reaches it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<LinkHow>,
    /// Unreachable: since when.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<Time>,
    /// Unreachable: why, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// A device: when it was last connected to this computer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen_at: Option<Time>,
    /// A computer: how a device reaches it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<Reach>,
    /// This computer's own row.
    #[serde(default, rename = "self", skip_serializing_if = "std::ops::Not::not")]
    pub is_self: bool,
    /// CRYPTO.md "Links": while linked (a computer) or connected here (a device), whether that connection is
    /// post-quantum protected. Left out otherwise, for this computer's own row, and by an older engine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq: Option<bool>,
    /// It has connected post-quantum at least once, so a classic connection from it is refused from then on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pq_seen: bool,
    /// The last time a classic connection from it was refused for that reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq_refused_at: Option<Time>,
    /// r24-tailscale: a computer linked now that this one dialled: the route it came up on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<RouteInUse>,
    /// r24-tailscale: a computer: its routes in the order they are tried (the relay after them).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<PeerRoute>,
    /// r24-tailscale: a computer: how its routes are tried, when she chose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_order: Option<RouteOrder>,
}

/// A device or computer asking to join, waiting for a member's answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct JoinAsk {
    pub id: Id,
    pub kind: MemberKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<DeviceOs>,
    /// Four words both screens show, to tell it is the same one.
    pub words: String,
    pub at: Time,
}

/// `set.get`'s reply and the `set` event's data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SetState {
    pub set_id: String,
    /// The computer that answers.
    pub me: Id,
    pub members: Vec<SetMember>,
    /// This computer's guests only.
    pub guests: Vec<Device>,
    /// Joins that wait for an answer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asks: Vec<JoinAsk>,
    /// The code shown now is a guest's.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub guest_code: bool,
    /// Present only while a code for one thread is waiting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guest_thread_id: Option<Id>,
    /// The last time this computer joined another's set, how it went (`set.join`'s outcome), for the screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joining: Option<Joining>,
}

/// A join this computer is making now, or the last one's outcome.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Joining {
    pub state: JoiningState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    pub at: Time,
}

string_enum!(JoiningState { Trying = "trying", Joined = "joined", Failed = "failed" });

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SetEvent {
    pub set: SetState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SetKeyParams {
    pub key: String,
}

/// R20-PQ-IDS: `set.pqkey`, a member device's ML-DSA-65 key into the set. Without `statement` the computer answers
/// with the `pqkey` statement to sign (it knows the set and which statements the device signed before); with it,
/// signed by the device with both its keys, the computer checks it and keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SetPqKeyParams {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statement: Option<Statement>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SetPqKeyReply {
    /// The statement to sign; absent once kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statement: Option<Statement>,
}

/// `set.join`: this computer joins the set of the computer whose pairing link this is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SetJoinParams {
    pub link: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SetAnswerParams {
    pub id: Id,
    pub allow: bool,
}

/// `set.folders`: the folders in a folder of a computer of the set, for adding a project there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SetFoldersParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine_id: Option<Id>,
    /// Absent: the person's home folder there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FolderItem {
    pub name: String,
    pub path: String,
    /// A git repository.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub git: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SetFoldersReply {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub folders: Vec<FolderItem>,
    /// There were more than shown.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub more: bool,
}

/// `set.machine`: what a computer of the set offers, for New thread's "On".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MachineIdParams {
    pub machine_id: Id,
    /// Ask just this installed provider for current models before returning the snapshot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_agent: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SetMachineReply {
    pub agents: Vec<Agent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_agent: Option<String>,
    /// R22: the computer can't be reached now; this is its list as it last said, kept here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cached: bool,
    /// R22: when this computer last heard from it (with `cached`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen_at: Option<Time>,
}

/// `set.ask`: this computer asks the computer at these addresses (or its relay) to let it join its set. A member there
/// answers on any device connected to it (`set.answer`), within five minutes; both screens show the same four words.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SetAskParams {
    pub addresses: Vec<String>,
    /// Its certificate's fingerprint, base64url (REMOTE.md's `f=`).
    pub fingerprint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<ReachRelay>,
}
