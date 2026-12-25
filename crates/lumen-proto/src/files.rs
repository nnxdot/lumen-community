//! The Files panel (PROTOCOL-2.md, "The Files panel", round 9): a thread's checkout as a tree read one folder at a
//! time, a file read whole as text, the agents' instruction files and Markdown written back, and a file opened on the
//! computer it is on. Every path is relative to the thread's own folder (its worktree, its project, or its own folder)
//! and never leaves it.

use serde::{Deserialize, Serialize};

use crate::*;

/// The feature name an engine with `files.list`, `files.read`, `files.write` and `files.open` sends.
pub const FEATURE_FILES_PANEL: &str = "files-panel";
/// The most entries one `files.list` gives; the rest come with `from`.
pub const FILES_PAGE: u32 = 1000;
/// The largest file `files.read` gives as text, and `files.write` writes.
pub const FILES_TEXT_BYTES: u64 = 1024 * 1024;

string_enum!(
    /// What an entry of a folder is. `link`: a link that leads outside the thread's folder, or nowhere; it is
    /// listed and never opened.
    FileKind { File = "file", Folder = "folder", Link = "link" }
);

string_enum!(
    /// What `files.read` found: text (read whole), a file that is not text, or one too big to read here.
    FileTextKind { Text = "text", Binary = "binary", Big = "big" }
);

string_enum!(
    /// How `files.open` opens a file on its computer: in the app the system gives it, shown in its folder in the
    /// file manager (Finder, File Explorer), or in a code editor.
    FileOpenHow { App = "app", Reveal = "reveal", Editor = "editor" }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub name: String,
    pub kind: FileKind,
    /// A file's size in bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    /// True for a link that leads to a file or a folder inside the thread's folder (listed as what it leads to).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub link: bool,
}

/// A code editor found on the computer, for `files.open` with `how: "editor"`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FileEditor {
    /// `vscode`, `cursor`, `windsurf`, `zed`.
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FilesListParams {
    pub thread_id: Id,
    /// The folder, relative to the thread's folder with `/` between names; `""` for the thread's folder itself.
    pub dir: String,
    /// The first entry to give (default 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FilesListReply {
    /// Folders first, then files, each by name; at most [`FILES_PAGE`].
    pub entries: Vec<FileEntry>,
    /// How many entries the folder has.
    pub total: u32,
    /// Where the thread's folder is on its computer, every link followed.
    pub root: String,
    /// The code editors found on the computer; only for `dir: ""` and a caller that may open files there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub editors: Vec<FileEditor>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FilesReadParams {
    pub thread_id: Id,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FilesReadReply {
    pub kind: FileTextKind,
    /// The whole file, for `kind: "text"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub size: u64,
    /// What the file is now: given back to `files.write`, which writes only over this very file.
    pub version: String,
    /// Where it is on its computer, every link followed.
    pub path: String,
    /// True when this caller may write it with `files.write`.
    pub editable: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FilesWriteParams {
    pub thread_id: Id,
    pub path: String,
    pub text: String,
    /// The `version` the edit began from; absent to make a file that is not there yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FilesWriteReply {
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FilesOpenParams {
    pub thread_id: Id,
    /// A file or a folder; `""` for the thread's folder itself.
    pub path: String,
    pub how: FileOpenHow,
    /// For `how: "editor"`: one of `files.list`'s `editors` (the first when absent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editor: Option<String>,
}

// ---------------------------------------------------------------------------------------------
// Round 16 (lane ghlinks): paths an agent wrote in a reply, a step's output or a card, made links where they are.

/// The feature name an engine with `paths.check` and `paths.open` sends.
pub const FEATURE_REPLY_PATHS: &str = "reply-paths";
/// The most paths one `paths.check` reads.
pub const PATHS_CHECK_MOST: usize = 64;

string_enum!(
    /// What a path is on the thread's computer: a file, a folder, a program (a file or a Mac's app that opening
    /// would run), or nothing this connection may know of (not there, or outside the thread's folder for a device
    /// that isn't the computer itself).
    PathKind { File = "file", Folder = "folder", Program = "program", Missing = "none" }
);

string_enum!(
    /// How `paths.open` opens a path on its computer: shown in its folder, opened with the system (a folder in the
    /// file manager, a file in the app the system gives it; never a program), or a program run as a double-click
    /// would (asked first by the app).
    PathOpenHow { Reveal = "reveal", App = "app", Run = "run" }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PathsCheckParams {
    pub thread_id: Id,
    /// As the agent wrote them, without a `:line` or `:line:col`: absolute (a drive, a share, `/`), from the home
    /// folder (`~/`), or relative to the thread's folder. At most [`PATHS_CHECK_MOST`].
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PathFound {
    /// As given.
    pub path: String,
    pub kind: PathKind,
    /// Inside the thread's folder: its place there, with `/` between names (the Files panel's own path).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rel: Option<String>,
    /// A file the Files panel shows as text.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub text: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PathsCheckReply {
    /// One for each path asked, in the same order.
    pub paths: Vec<PathFound>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PathsOpenParams {
    pub thread_id: Id,
    /// As `paths.check` was given it.
    pub path: String,
    pub how: PathOpenHow,
}
