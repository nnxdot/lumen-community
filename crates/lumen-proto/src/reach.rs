//! r22-reach: a thread whose agent reaches her other computers (`docs/REACH.md`). Its Lumen tools list the set's
//! computers, read their threads, send to one and start an agent there; a reach asks her first unless she allowed it
//! (`ReachAsk` on a request), and an agent started there is a card in the asking thread (`StepRemote` on a step).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::*;

/// The `features` name of an engine with these tools and link methods.
pub const FEATURE_REACH: &str = "reach-computers";
/// The link method a computer asks another with (never a device's): `ReachCallParams`, answered with words or data.
pub const REACH_CALL: &str = "reach.call";
/// The link method the computer an agent was started on tells the asking one with: `ReachMovedParams`.
pub const REACH_MOVED: &str = "reach.moved";

string_enum!(
    /// Settings → Tools, "Reach your other computers": a thread's agent may not (off), asks her first each time unless
    /// allowed for the thread or the computer (ask, the default), or may without asking (allowed; a cloud computer's
    /// default).
    ReachMode { Off = "off", Ask = "ask", Allowed = "allowed" }
);

string_enum!(
    /// A bot's "Let <name> reach your other computers": not at all, read their threads (the default), or read, send and
    /// start agents there.
    BotReach { Off = "off", Read = "read", Full = "full" }
);

impl BotReach {
    pub fn read() -> BotReach {
        BotReach::Read
    }
    pub fn is_read(&self) -> bool {
        *self == BotReach::Read
    }
}

string_enum!(
    /// What a reach does on the other computer: read its threads, send to one of them, or start an agent there.
    ReachAction { Read = "read", Send = "send", Start = "start" }
);

/// A request to reach another computer, as the request card shows it (R1).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReachAsk {
    pub action: ReachAction,
    /// The other computer: its machine id and name, whether it is linked now, and how (`direct`: the same network or
    /// a direct route; `relay`: through the Lumen Relay).
    pub machine_id: Id,
    pub computer: String,
    pub online: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<Os>,
    /// start: the agent, its model, the project's folder there (absent: a folder of its own), its level, and the words
    /// it will be told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<Access>,
    /// start and send: the words it will be told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    /// send and read: the thread there, when one is named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_title: Option<String>,
}

impl Default for ReachAction {
    fn default() -> Self {
        ReachAction::Read
    }
}

string_enum!(
    /// How an agent started on another computer stands, as its card says it.
    RemoteRun {
        Starting = "starting", Working = "working", Asks = "asks", Finished = "finished", Failed = "failed",
        Stopped = "stopped", Offline = "offline",
    }
);

/// What waits on her in an agent started on another computer: answered there, or here on its card (`pending.answer`
/// with this id is passed on to that computer).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RemotePending {
    pub id: Id,
    pub tool: RequestTool,
    /// The command, file or address, or the question.
    pub what: String,
}

/// An agent this thread's agent started on another computer, on its card (C).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct StepRemote {
    pub machine_id: Id,
    pub computer: String,
    /// Its thread there (a side thread of kind `reached`, in no list).
    pub thread_id: Id,
    pub agent_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub level: Access,
    pub state: RemoteRun,
    /// When it was started, and when it last changed (offline: since when).
    pub at: Time,
    pub since: Time,
    /// The step it is on, its last words, or why it failed: one line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending: Option<RemotePending>,
}

/// Who reaches: the asking computer's thread (or bot), sent with every `reach.call`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReachFrom {
    pub machine_id: Id,
    pub computer: String,
    /// The asking thread (a bot's: its conversation) and the reply whose card shows what it starts.
    pub thread_id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<Id>,
    pub title: String,
    /// The level the asking call is judged at there; nothing here goes above it.
    pub level: Access,
    /// A bot's name, when a bot reaches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot: Option<String>,
}

string_enum!(
    /// What one `reach.call` asks of the other computer.
    ReachOp { Threads = "threads", Read = "read", Status = "status", Send = "send", Start = "start", Stop = "stop" }
);

/// `reach.call` (computer to computer, over the set's link only).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReachCallParams {
    pub op: ReachOp,
    pub from: ReachFrom,
    #[serde(default)]
    pub args: Value,
}

/// `reach.call`'s answer: words for the agent, and for `start` the card.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReachCallReply {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<StepRemote>,
    /// Refused there: the refusal's name (`ToolRefusal`'s words).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

/// `reach.moved`: an agent started for a thread of the asking computer moved on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReachMovedParams {
    pub thread_id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<Id>,
    pub remote: StepRemote,
}

// ---------------------------------------------------------------------------------------------
// r24-tailscale (docs/TAILSCALE.md): Tailscale the way T3 Code does it. This computer's tailnet as the engine reads it,
// the routes each computer of the set is reached by, and why the relay fails.

/// The `features` name of an engine with `RemoteState.tailscale`, `remote.set {tailscale}`, `set.routes` and a
/// relay's `stage` and `hint`.
pub const FEATURE_TAILSCALE: &str = "tailscale";
/// A direct route's head start: the direct routes are all tried at once and share it; when none answered within it,
/// the relay is tried at once beside them (T3 Code's 500 ms).
pub const ROUTE_HEAD_START_MS: u64 = 500;
/// How long one direct route may take to answer, TLS included (T3 Code's 2.5 s).
pub const ROUTE_CHECK_MS: u64 = 2_500;

string_enum!(
    /// How the engine knows this computer's tailnet: from Tailscale's own `tailscale status --json` (app), or, with
    /// the program missing or failing, by a network adapter that only Tailscale makes (adapter).
    TailnetHow { App = "app", Adapter = "adapter" }
);

string_enum!(
    /// What a route is: an address on a network of this computer's (network), a Tailscale address or MagicDNS name
    /// (tailscale), a name or address she typed (added), the relay.
    RouteKind { Network = "network", Tailscale = "tailscale", Added = "added", Relay = "relay" }
);

string_enum!(
    /// How a computer's routes are tried: all direct ones at once with a shared head start, the first to answer in
    /// order winning (fastest, the default); or each in her order, waiting for each one's check (saved).
    RouteOrder { Fastest = "fastest", Saved = "saved" }
);

string_enum!(
    /// Where a try to reach the relay stopped: its name did not resolve, nothing answered at its address, its TLS
    /// failed, it answered but is not a relay or refused this computer, or it did not answer in time.
    RelayStage { Name = "name", Connect = "connect", Secure = "secure", Relay = "relay", Answer = "answer" }
);

string_enum!(
    /// What on this computer most likely stops the relay: a Tailscale exit node it sends everything through, or
    /// another VPN.
    ReachHintKind { ExitNode = "exit-node", Vpn = "vpn" }
);

/// A Tailscale exit node this computer sends its traffic through, while one is in use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ExitNode {
    /// Its name in the tailnet (the first label of its MagicDNS name, else its host name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub online: bool,
}

/// `RemoteState.tailscale`: this computer on a tailnet, as the engine last read it. Absent when no Tailscale is seen
/// here at all (no program that answers, no Tailscale adapter).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TailnetState {
    /// Tailscale is running and connected here. A stopped Tailscale still reports the addresses it had; they are
    /// not used, so `addresses` is empty while this is false.
    pub on: bool,
    /// Her switch (Settings → Devices, Tailscale): links and the set carry this computer's Tailscale routes. On by
    /// default.
    #[serde(rename = "use")]
    pub use_it: bool,
    /// The MagicDNS name, without its last dot: `workpc.tail1234.ts.net`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its tailnet addresses: IPv4 in 100.64.0.0/10 first, then IPv6 in fd7a:115c:a1e0::/48.
    #[serde(default)]
    pub addresses: Vec<String>,
    pub how: TailnetHow,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_node: Option<ExitNode>,
    /// When it was read.
    pub at: Time,
}

/// Why the relay most likely fails, where this computer can tell, with what fixes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReachHint {
    pub kind: ReachHintKind,
    /// exit-node: its name, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// One way to reach a computer of the set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PeerRoute {
    /// `host:port`: an address, a MagicDNS name, a `.local` name or one she typed. The relay is not listed here: it is
    /// always tried after these.
    pub address: String,
    pub kind: RouteKind,
    /// She typed it (`set.routes`); the others come from what that computer says of itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub added: bool,
}

/// `set.routes`: a computer's routes in her order, and how they are tried. Every route given that the computer does
/// not say of itself is one she added; a route it says that is left out stays, at the end. Reply: `SetState`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SetRoutesParams {
    pub machine_id: Id,
    pub routes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<RouteOrder>,
}

/// The route a link to a computer of the set came up on, while it is up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RouteInUse {
    /// `host:port`, or the relay's address.
    pub address: String,
    pub kind: RouteKind,
}

/// `remote.tailscale`: her Tailscale switch (Settings → Devices). Reply: `RemoteState`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TailscaleSwitchParams {
    pub on: bool,
}
