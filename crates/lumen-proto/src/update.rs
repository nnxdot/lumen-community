//! Updates (`docs/UPDATES.md`): what a computer's engine says about its own updates, and the person's two settings.
//! On a computer with the app, the app carries the engine and installs both together; a lone engine on a server
//! updates itself. A phone only shows a computer's state: its own app updates through its store.

use serde::{Deserialize, Serialize};

use crate::*;

/// The feature name an engine that speaks `update.*` sends in `EngineInfo.features`.
pub const FEATURE_UPDATES: &str = "updates";

string_enum!(
    /// Who installs an update on this computer: the app (which carries the engine) or the engine itself.
    UpdateCarrier { App = "app", Engine = "engine" }
);

string_enum!(
    /// Where an update is. `ready`: downloaded and checked, waiting for a restart (the app) or for no agent to be
    /// working (a lone engine). `installing`: being put in place; the engine or the app restarts next.
    UpdatePhase {
        Idle = "idle", Checking = "checking", Downloading = "downloading", Ready = "ready",
        Installing = "installing", Failed = "failed",
    }
);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum UpdateChannel {
    Stable,
    Beta,
}

/// A release this computer will take.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UpdateOffer {
    pub version: String,
    pub build: u64,
    pub notes: String,
    /// From a staged release (to a share of computers, or to this one because "Get updates first" is on).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub staged: bool,
    /// The download's size in bytes.
    pub size: u64,
}

/// What changed in the update this computer last took, until the person has seen it (`update.seen`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UpdateChanged {
    pub from_build: u64,
    pub version: String,
    pub build: u64,
    pub notes: String,
}

/// The guard put an older build back: `from` stopped twice in its first minutes, and `to` came back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UpdateWentBack {
    pub from: u64,
    pub to: u64,
    pub at: Time,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    /// This installation only. Absent in replies from older engines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<UpdateChannel>,
    /// False: this build was made without a key or an address ("Updates are not set up in this build").
    pub set_up: bool,
    pub carrier: UpdateCarrier,
    /// This computer's version and build.
    pub version: String,
    pub build: u64,
    /// "Update Lumen by itself".
    pub auto: bool,
    /// "Get updates first".
    pub first: bool,
    pub phase: UpdatePhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<UpdateOffer>,
    /// A newer build is staged to this share of computers, and this one is not among them yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staged_share: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_at: Option<Time>,
    /// The last check's or download's failure, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<UpdateChanged>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub went_back: Option<UpdateWentBack>,
    /// R22 (the update key): another computer of the set asked this computer's app to install its update and restart
    /// once its turns end (`update.set {restart: true}`); when. Kept in memory only: the restarted app has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restart_asked: Option<Time>,
    /// Build 16 (Sam: "theres no progress bar"): how much of the app's download has come, while it downloads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<UpdateProgress>,
}

/// How much of a download has come: bytes so far and, where the server says it, of how many.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub done: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
}

/// `update.set`: each field changes one setting; absent leaves it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UpdateSetParams {
    /// This installation only. Absent in replies from older engines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<UpdateChannel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<bool>,
    /// R22: ask the app on this computer to install its update and restart once its turns end (a computer's app;
    /// a lone engine installs with `update.apply`). False takes the ask back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restart: Option<bool>,
}

/// `update.report`: the app tells its engine where the app's download is, so every device sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UpdateReportParams {
    pub build: u64,
    pub phase: UpdatePhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Build 16: while downloading, how much has come (older apps send none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<UpdateProgress>,
}

/// `update`: sent to every connection that has called `sync` when the state changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UpdateEvent {
    pub update: UpdateState,
}

/// `update.download`'s params: how this app was installed (`appimage`, `deb`, `app.tar.gz`, `nsis`), which picks
/// the download (a release names one per platform and format).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UpdateDownloadParams {
    pub format: String,
}

/// `update.download`, for the app on this computer only: the app's download for this platform from the release
/// the engine chose, with what the app checks it against.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UpdateDownload {
    pub version: String,
    pub build: u64,
    pub notes: String,
    /// The whole address.
    pub url: String,
    pub sha256: String,
    pub size: u64,
    /// Minisign's signature, in base64, as Tauri's updater checks it.
    pub signature: String,
    /// `appimage`, `deb`, `app.tar.gz` or `nsis`.
    pub format: String,
}
