//! Cloud (`docs/CLOUD.md`): a Lumen engine on a server in her own Hetzner or DigitalOcean account, made from the app,
//! and the upkeep of a machine nobody sits at (its restarts for security updates). Objects, event data and method
//! params and replies; the methods are listed with the others in [`crate::methods`].

use serde::{Deserialize, Serialize};

use crate::*;

/// The `features` name of an engine that makes cloud servers (`cloud.*`).
pub const FEATURE_CLOUD: &str = "cloud";
/// The `features` name of an engine that has `machine.upkeep` and `machine.restart`.
pub const FEATURE_MACHINE_UPKEEP: &str = "machine-upkeep";

string_enum!(
    /// Whose cloud a server is made in.
    CloudProvider { Hetzner = "hetzner", Digitalocean = "digitalocean", Azure = "azure" }
);

string_enum!(
    /// Whether this computer can make cloud servers: `not-built` when this build names no update base or key (the
    /// set-up script could not be checked), `no-keystore` where no token can be kept.
    CloudReady { Yes = "yes", NotBuilt = "not-built", NoKeystore = "no-keystore" }
);

string_enum!(
    /// How far a server has come: asked (the record is kept, the provider is being asked), making (the provider is
    /// making it), setting up (it runs and sets itself up), joined (it is a computer of her set), failed (in words),
    /// gone (the provider no longer has it).
    CloudStage {
        Asked = "asked",
        Making = "making",
        SettingUp = "setting-up",
        Joined = "joined",
        Failed = "failed",
        Gone = "gone",
    }
);

string_enum!(
    /// What the provider says of its power.
    CloudPower { On = "on", Off = "off", Starting = "starting", Stopping = "stopping" }
);

string_enum!(
    /// A press that is with the provider now.
    CloudBusy { On = "on", Off = "off", Delete = "delete" }
);

string_enum!(
    /// A step of a new server's setting itself up (CLOUD.md, "Seeing it set itself up"), in order: the set-up script
    /// and the engine downloaded, their signatures checked, the engine installed as a service, started, joined to her
    /// set, and ready (her computer holds a link with it).
    CloudStepId {
        Downloaded = "downloaded",
        Checked = "checked",
        Installed = "installed",
        Started = "started",
        Joined = "joined",
        Ready = "ready",
    }
);

string_enum!(
    /// Where a step stands: not begun, on its way, done, failed (the machine said so), or late (past its time limit
    /// with no word that it is done).
    CloudStepState { Waiting = "waiting", Working = "working", Done = "done", Failed = "failed", Late = "late" }
);

/// One step of a server's setting up, as the machine reported it and her computer timed it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudStep {
    pub id: CloudStepId,
    pub state: CloudStepState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<Time>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Time>,
    /// Its time limit from when it began, in seconds.
    pub limit_secs: u32,
    /// Why it failed or is late, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// How a server's setting up stands: its steps and the last lines of its set-up log (no secret, code or token in
/// them: the machine takes them out before it sends, and her computer again before it keeps them).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudSetup {
    pub steps: Vec<CloudStep>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub log: Vec<String>,
    /// When the machine was last heard from; absent while it hasn't been.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard_at: Option<Time>,
    /// The set-up script's version and the engine's build, as the machine said them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_build: Option<u64>,
}

/// An amount a month, in the provider's own currency.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Money {
    pub amount: f64,
    pub currency: String,
}

/// A size a provider offers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudSize {
    /// The provider's own name for it (`cx33`, `s-4vcpu-8gb`).
    pub id: String,
    pub cpus: u32,
    pub memory_gb: f64,
    pub disk_gb: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly: Option<Money>,
    /// The places it can be ordered in now, by their ids.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub suggested: bool,
}

/// A place a provider has machines in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudPlace {
    pub id: String,
    pub name: String,
}

/// A provider as this computer has it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudProviderState {
    pub provider: CloudProvider,
    /// A token for it is kept in this computer's keystore.
    pub token: bool,
    /// What is wrong with it, in words (an ended token, the provider out of reach).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    /// Azure (r17): who is signed in with Microsoft, and the subscription servers are made in ("Sam · Pay-As-You-Go").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    /// Azure: a sign-in is open in the browser and the engine waits for its answer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signing_in: bool,
    /// Azure: signed in, and more than one subscription to choose from (none chosen yet).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subscriptions: Vec<CloudSubscription>,
}

/// An Azure subscription the sign-in can see.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudSubscription {
    pub id: String,
    pub name: String,
    /// Why nothing can be made in it, in words; absent when it can be used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// `cloud.signIn`: the page to open in the system browser (Microsoft's sign-in), and the engine waits at this
/// computer's loopback for its answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudSignInReply {
    pub address: String,
}

/// `cloud.subscription`: the subscription servers are made in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudSubscriptionParams {
    pub provider: CloudProvider,
    pub id: String,
}

/// One server this computer made, or asked for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudServer {
    pub id: Id,
    pub provider: CloudProvider,
    pub name: String,
    pub size: CloudSize,
    pub place: CloudPlace,
    pub asked_at: Time,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running_at: Option<Time>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joined_at: Option<Time>,
    pub stage: CloudStage,
    /// What the provider last said of its power; absent while that isn't known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<CloudPower>,
    /// Its member id in the set, once joined.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member: Option<Id>,
    /// Its engine's machine id, once joined.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busy: Option<CloudBusy>,
    /// Its setting up, step by step, from when the provider started it (absent for a server made before).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<CloudSetup>,
    /// Round 22: a machine of hers that Lumen didn't make, which Lumen was set up on. Lumen never deletes, rebuilds or
    /// changes its firewall; Switch Off and Switch On ask first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub existing: bool,
    /// Round 22: how Lumen was set up on it (an existing machine only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<CloudWay>,
}

string_enum!(
    /// Round 22: how Lumen is set up on a machine she already has. `ssh`: over SSH from this computer, with her own
    /// keys and agent; `command`: a line she pastes into the machine's console; `run-command`: Azure's Run Command.
    CloudWay { Ssh = "ssh", Command = "command", RunCommand = "run-command" }
);

string_enum!(
    /// Round 22: what runs a machine, as its provider says it.
    CloudOs { Linux = "linux", Windows = "windows", Other = "other" }
);

/// Round 22: a machine in her account that Lumen didn't make and isn't setting up: listed beside Lumen's own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudMachine {
    pub provider: CloudProvider,
    /// The provider's own id for it (Azure: the machine's whole resource id).
    pub provider_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// The provider's name for its size (`cx22`, `s-2vcpu-4gb`, `Standard_B2s`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpus: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_gb: Option<f64>,
    /// What it costs a month, where the provider's API says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly: Option<Money>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<CloudPower>,
    /// What runs it, when the provider says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<CloudOs>,
    /// Its system in words, as the provider names it ("Ubuntu 24.04").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// Its public address, for SSH (IPv4 when it has one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<Time>,
    /// Lumen is on it: the member of her set it is (matched by name, or by a set-up of this computer's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member: Option<Id>,
    /// The ways Lumen can be set up on it; empty when it can't (and `why` says so).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ways: Vec<CloudWay>,
    /// Why Lumen can't be set up on it, in words (not Linux, Arm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// The provider's console page for this machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub console: Option<String>,
}

/// `cloud.hostKey` (round 22): the machine's SSH host key, read before anything is sent to it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudHostKeyParams {
    pub provider: CloudProvider,
    pub provider_id: String,
    /// Another address than the provider's (her own name for it); absent, the provider's public address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudHostKey {
    /// `ED25519`, `ECDSA`, `RSA`.
    pub kind: String,
    /// `SHA256:…`, as `ssh` itself shows it.
    pub fingerprint: String,
    /// This computer's `~/.ssh/known_hosts` already knows the machine by this key: nothing new to accept.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub known: bool,
    /// The address and port it was read at.
    pub address: String,
    pub port: u16,
}

/// `cloud.setUp` (round 22): Lumen set up on a machine she already has, one of `ways`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudSetUpParams {
    pub provider: CloudProvider,
    pub provider_id: String,
    pub way: CloudWay,
    /// SSH: who to sign in as (`root`, or a user with sudo that asks no password).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    /// SSH: the host key's fingerprint she was shown and accepted (`cloud.hostKey`); the connection takes no other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudSetUpReply {
    pub server: CloudServer,
    /// `command`: the line to paste into the machine's console, with its one-time code (given once: a new one voids
    /// it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// When the code in `command` stops working.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Time>,
}

/// A machine labelled as Lumen's at a provider this computer keeps a token for, with no record here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudOther {
    pub provider: CloudProvider,
    pub provider_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<Time>,
}

/// `cloud.get`, and the event `cloud`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudState {
    pub ready: CloudReady,
    /// This computer has a relay a server can reach it through.
    pub relay: bool,
    pub providers: Vec<CloudProviderState>,
    pub servers: Vec<CloudServer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<CloudOther>,
    /// Round 22: every other machine in her accounts (made by her, not by Lumen).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub machines: Vec<CloudMachine>,
}

/// `cloud.offers`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudOffers {
    pub provider: CloudProvider,
    pub sizes: Vec<CloudSize>,
    pub places: Vec<CloudPlace>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudTokenParams {
    pub provider: CloudProvider,
    /// Empty: forget the one kept.
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudProviderParams {
    pub provider: CloudProvider,
    /// `cloud.offers` for Azure: the sizes in this place (Azure's sizes differ by place); absent, its first place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// `cloud.signIn` for Azure: the directory (Tenant ID or domain) to sign in to; absent, any account's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tenant: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudCreateParams {
    pub provider: CloudProvider,
    pub size: String,
    pub place: String,
    /// Round 26: her name for the server (lowercase letters, numbers and dashes, a letter first, at most 40); absent,
    /// Lumen gives it one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudServerReply {
    pub server: CloudServer,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudPowerParams {
    pub id: Id,
    pub on: bool,
}

/// `cloud.delete`: a server of this computer's by its `id`, or a machine labelled as Lumen's with no record here by
/// its provider and the provider's own id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudDeleteParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<CloudProvider>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CloudEvent {
    pub cloud: CloudState,
}

/// `machine.upkeep`: a machine's restarts for its security updates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MachineUpkeep {
    /// The restart helper Cloud's set-up puts in is there.
    pub helper: bool,
    /// The system says a restart is needed (`/run/reboot-required`).
    pub needed: bool,
    /// The packages that need it, as the system lists them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub packages: Vec<String>,
    /// Since when it has been needed (as this engine first saw it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<Time>,
    /// How much works there now (turns, terminal commands, sign-ins and installs, bots' jobs).
    pub running: u32,
    /// A restart was asked for at this time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restarting_at: Option<Time>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MachineParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine_id: Option<Id>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MachineRestartParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine_id: Option<Id>,
    /// How much the device said a restart would stop; more running than this is `conflict`.
    pub stops: u32,
}
