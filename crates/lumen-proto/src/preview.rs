//! The Preview pane (`docs/PREVIEW.md`): a thread's preview address, the judge's verdict on it, and the forward that
//! carries a page from the thread's computer to a device over the device's own connection. Objects, event data and
//! method params and replies; the methods are listed with the others in [`crate::methods`].

use serde::{Deserialize, Serialize};

use crate::*;

/// The `features` name of an engine with the Preview pane.
pub const PREVIEW_FEATURE: &str = "preview";
/// Addresses a thread keeps as noticed in its agent's output, newest first.
pub const PREVIEW_NOTICED: usize = 100;
/// The longest address taken, in bytes.
pub const PREVIEW_URL_MAX: usize = 2048;
/// Forwards one connection may have open at once.
pub const PREVIEW_FORWARDS_PER_CONN: usize = 8;
/// Forwards one engine may have open at once.
pub const PREVIEW_FORWARDS_TOTAL: usize = 64;
/// Requests one forward may have waiting on the page's server at once (`preview.fetch` and `preview.more`).
pub const PREVIEW_IN_FLIGHT: usize = 16;
/// The most bytes of a request's body.
pub const PREVIEW_REQUEST_MAX: usize = 2 * 1024 * 1024;
/// The most bytes of an answer's body sent in one reply (`preview.fetch`, `preview.more`).
pub const PREVIEW_CHUNK: usize = 512 * 1024;
/// The most bytes of one answer's body in all. A bigger answer is refused.
pub const PREVIEW_ANSWER_MAX: u64 = 32 * 1024 * 1024;
/// WebSockets one forward may have open at once.
pub const PREVIEW_SOCKETS_PER_FORWARD: usize = 8;
/// The most bytes of one WebSocket message, either way.
pub const PREVIEW_WS_MESSAGE_MAX: usize = 1024 * 1024;
/// The `features` name of an engine that tells a pane when the thread's files change (`preview.watch`).
pub const PREVIEW_WATCH_FEATURE: &str = "preview-watch";
/// Threads one connection may watch at once.
pub const PREVIEW_WATCHES_PER_CONN: usize = 8;
/// Threads one engine may watch at once, for every connection together.
pub const PREVIEW_WATCHES_TOTAL: usize = 64;

string_enum!(
    /// Who chose a thread's preview address.
    PreviewBy { Agent = "agent", Person = "person" }
);

string_enum!(
    /// The judge's verdict on a thread's preview address, with whether its server answers.
    PreviewState { Nothing = "none", Ok = "ok", Down = "down", Refused = "refused" }
);

/// A thread's preview: the address its pane shows, and the addresses its agent's runs printed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThreadPreview {
    /// The address the pane shows, as the judge wrote it (`http://localhost:5173/`). Absent when there is none yet
    /// or the person cleared it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub by: PreviewBy,
    /// When it was last chosen.
    pub at: Time,
    /// Addresses the agent opened or printed, newest first, at most [`PREVIEW_NOTICED`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub noticed: Vec<String>,
}

/// The judge's verdict, now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewCheck {
    pub state: PreviewState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Why, in words: for `down` and `refused`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewSetParams {
    pub thread_id: Id,
    /// `None` (JSON null) clears it.
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewReply {
    pub preview: ThreadPreview,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewOpenReply {
    pub forward_id: Id,
    /// The origin the forward reaches now (`http://localhost:5173`), for the forwarder to write its own origin as in
    /// a request's `Origin` and `Referer`. Absent while there is nothing to reach.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    pub check: PreviewCheck,
}

/// One HTTP request through a forward.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewFetchParams {
    pub forward_id: Id,
    /// `GET`, `POST`…
    pub method: String,
    /// The path and query, starting with `/`.
    pub path: String,
    /// Name and value, as the page sent them (the engine sets `Host` and drops the hop-by-hop ones).
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    /// base64url without padding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewFetchReply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    /// The body's first part, at most [`PREVIEW_CHUNK`] bytes, base64url without padding.
    pub body: String,
    /// More of the body waits: ask for it with `preview.more`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<Id>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewMoreReply {
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<Id>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewWsOpenParams {
    pub forward_id: Id,
    pub path: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub protocols: Vec<String>,
    /// `Origin`, cookies and the like, as the page sent them.
    #[serde(default)]
    pub headers: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewWsOpenReply {
    pub socket_id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocol: Option<String>,
}

/// A WebSocket message, either way: `text`, or `data` (base64url without padding) for a binary one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewWsSendParams {
    pub socket_id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewSocketParams {
    pub socket_id: Id,
}

/// `preview.ws.message`: sent only to the connection that opened the socket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewWsMessageEvent {
    pub socket_id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
}

/// `preview.ws.closed`: the page's server closed it, or it failed; sent only to the connection that opened it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewWsClosedEvent {
    pub socket_id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// `preview.watch`: tell this connection when a file in the thread's folder changes, or stop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewWatchParams {
    pub thread_id: Id,
    /// True to watch, false to stop. Each `true` is counted, and the watch ends when as many `false` came.
    pub on: bool,
}

/// `preview.changed`: a file in the thread's folder changed (a few at once are one event). Sent only to the
/// connections that watch the thread.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewChangedEvent {
    pub thread_id: Id,
}
