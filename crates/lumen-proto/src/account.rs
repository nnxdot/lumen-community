//! The account (`docs/ACCOUNT.md`): signing in lists the person's computers so a device can find them; it never
//! pairs or approves anything. The engine is its client; these are what it says about it.

use serde::{Deserialize, Serialize};

use crate::*;

/// The feature name an engine with the account sends in `EngineInfo.features`.
pub const FEATURE_ACCOUNT: &str = "account";

string_enum!(
    /// What last went wrong with the account, until something goes right.
    AccountProblem {
        Unreachable = "unreachable",
        NotAService = "not-a-service",
        Refused = "refused",
        TooMany = "too-many",
        Ended = "ended",
        Denied = "denied",
        Expired = "expired",
        Full = "full",
        Provider = "provider"
    }
);

string_enum!(
    /// Who asks for a code.
    AskKind { Computer = "computer", Phone = "phone" }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AccountSignedIn {
    /// Display only. Business operations must check membership on the service.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub business: bool,
    /// Display only. The relay verifies Pro access when issuing a ticket.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub founder: bool,
    pub login: String,
    pub provider: String,
    pub since: Time,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AccountSigningIn {
    pub user_code: String,
    pub verify_at: String,
    pub expires_at: Time,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FoundRelay {
    pub address: String,
    pub host_id: String,
}

/// A computer as found through the account.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FoundComputer {
    pub entry_id: String,
    pub at: Time,
    /// Not of this computer's set: nothing else about it can be read.
    pub locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<FoundRelay>,
    #[serde(rename = "self")]
    pub is_self: bool,
    pub joined: bool,
}

/// A request for a code, from a device signed in to the account.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AccountAsk {
    pub id: String,
    pub kind: AskKind,
    pub code: String,
    pub at: Time,
    pub expires_at: Time,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AccountAsking {
    pub entry_id: String,
    pub code: String,
    pub expires_at: Time,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AccountState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_in: Option<AccountSignedIn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signing_in: Option<AccountSigningIn>,
    pub listed: bool,
    pub computers: Vec<FoundComputer>,
    pub asks: Vec<AccountAsk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asking: Option<AccountAsking>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<AccountProblem>,
    /// JOIN.md: the requests from new phones her devices may approve, and the one under way here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joins: Vec<AccountJoin>,
    /// r12-settings: `service` is the one this build comes with (Lumen's own), not an address she gave: a problem
    /// with it is the service's, not her address's. Left out otherwise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub built_in: bool,
}

string_enum!(
    /// JOIN.md, "In the engine": where a request to join stands as this computer sees it.
    AccountJoinState {
        Asks = "asks",
        Elsewhere = "elsewhere",
        Waiting = "waiting",
        Typing = "typing",
        Signing = "signing",
        Confirm = "confirm",
        Ended = "ended"
    }
);

string_enum!(
    /// Why a join ended.
    AccountJoinWhy { Digits = "digits", Expired = "expired", Refused = "refused", Ended = "ended", Mismatch = "mismatch" }
);

/// A request from a new phone to join her devices (JOIN.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AccountJoin {
    pub id: String,
    pub at: Time,
    pub expires_at: Time,
    pub state: AccountJoinState,
    /// `typing` onwards: what the phone says it is called and is (a claim; the digits are the check).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<DeviceOs>,
    /// `confirm`: the four digits to type on the new phone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirm: Option<String>,
    /// `signing`: the statement a member device's shell signs with its own key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign: Option<Statement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<AccountJoinWhy>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AccountJoinApproveParams {
    pub id: String,
    pub digits: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AccountJoinSignedParams {
    pub id: String,
    /// The approving device's Ed25519 signature over the statement's signed bytes, base64url.
    pub sig: String,
    /// R20-PQ-IDS: its ML-DSA-65 signature over the same bytes (`lumen-set-statement-pq-v1`), when it has that key. An
    /// engine before round 20 ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pqsig: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AccountSigninParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AccountSignoutParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub everywhere: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AccountListParams {
    pub listed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AccountAskParams {
    pub entry_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AccountAnswerParams {
    pub id: String,
    pub show: bool,
}

/// `account`: to every synced connection whenever the account's state changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AccountEvent {
    pub account: AccountState,
}

/// The account's methods only the computer itself may call (ACCOUNT.md): a device gets `unauthorized`.
pub const ACCOUNT_LOCAL_ONLY: &[&str] = &[AccountBusiness::NAME, AccountDelete::NAME, AccountListSet::NAME, AccountAnswer::NAME];

/// Bound to the sign-in shown when the workspace opened. The relay parses the
/// versioned collaboration commands independently of personal account state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(deny_unknown_fields)]
pub struct BusinessParams {
    pub since: Time,
    pub command: serde_json::Value,
}

/// The signed-in owner's optional profile. No client-provided token counts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(deny_unknown_fields)]
pub struct ProfileParams {
    /// Include the measured outside usage visible in Spending in this request.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub outside: bool,
    pub since: Time,
    pub command: ProfileCommand,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum ProfileCommand {
    Get,
    Save {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        revision: Option<String>,
        identity: serde_json::Value,
    },
    Publish {
        revision: String,
        total: bool,
        daily: bool,
        agents: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        top: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        named: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        live: bool,
    },
    Unpublish { revision: String },
    Delete { revision: String },
}
