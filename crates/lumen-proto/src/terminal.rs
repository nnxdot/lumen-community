//! A terminal in a thread (`docs/PROTOCOL-2.md`, "A terminal in a thread"): the person's own shell, run by the
//! engine in the thread's folder. Objects, event data and method params and replies; the methods are listed with
//! the others in [`crate::methods`].

use serde::{Deserialize, Serialize};

use crate::*;

/// The `features` name of an engine with terminals.
pub const TERMINAL_FEATURE: &str = "terminal";
/// Terminals one thread may have, running or ended.
pub const TERMINALS_PER_THREAD: usize = 4;
/// Running terminals on one engine.
pub const TERMINALS_TOTAL: usize = 16;
/// The most bytes of text one `terminal.write` takes.
pub const TERMINAL_WRITE_MAX: usize = 64 * 1024;
/// The output a terminal keeps for a client that attaches later, in bytes of UTF-8.
pub const TERMINAL_SCROLLBACK: usize = 256 * 1024;
/// Output a connection may have been sent and not acknowledged (`terminal.ack`) before the engine stops sending it
/// and later sends it the kept output again with `reset`.
pub const TERMINAL_WINDOW: u64 = 2 * 1024 * 1024;
/// The sizes a terminal takes: columns and rows.
pub const TERMINAL_COLS: std::ops::RangeInclusive<u16> = 2..=500;
pub const TERMINAL_ROWS: std::ops::RangeInclusive<u16> = 1..=300;

/// A terminal: a shell the engine runs for the person in a thread's folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Terminal {
    pub id: Id,
    pub thread_id: Id,
    /// The shell's program name, without its folder or extension: "zsh", "bash", "pwsh", "cmd".
    pub shell: String,
    /// The folder it started in.
    pub cwd: String,
    pub cols: u16,
    pub rows: u16,
    pub started_at: Time,
    /// Set when the shell has ended. The terminal stays, with its output, until `terminal.close`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit: Option<TerminalExit>,
    /// PROJECTS.md: the project's script it runs, by name; absent for her shell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TerminalExit {
    pub at: Time,
    /// The shell's exit code; absent when it was ended by a signal or by `terminal.close`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TerminalOpenParams {
    pub thread_id: Id,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TerminalReply {
    pub terminal: Terminal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TerminalsReply {
    /// Oldest first.
    pub terminals: Vec<Terminal>,
}

/// `terminal.attach`'s reply: the output kept so far, then `terminal.output` events carry on from `offset`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TerminalAttachReply {
    pub terminal: Terminal,
    /// The kept output, at most [`TERMINAL_SCROLLBACK`] bytes, as the terminal wrote it (escape sequences and all).
    pub data: String,
    /// Bytes of output the terminal has written since it started, up to the end of `data`.
    pub offset: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TerminalWriteParams {
    pub id: Id,
    /// What the person typed or pasted, as the terminal sends it (Enter is "\r").
    pub data: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TerminalResizeParams {
    pub id: Id,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TerminalAckParams {
    pub id: Id,
    /// The `offset` of the last output the client has drawn.
    pub offset: u64,
}

/// `terminal`: a thread's terminal is new or changed (its size, its end). To connections with the thread open.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TerminalEvent {
    pub terminal: Terminal,
}

/// `terminal.gone`: a terminal was closed. To connections with the thread open.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TerminalGoneEvent {
    pub thread_id: Id,
    pub id: Id,
}

/// `terminal.output`: more output. Only to connections that attached the terminal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TerminalOutputEvent {
    pub thread_id: Id,
    pub terminal_id: Id,
    pub data: String,
    /// Bytes of output since the terminal started, up to the end of `data`.
    pub offset: u64,
    /// The client fell behind: clear the screen and draw `data`, the kept output, in its place.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reset: bool,
}
