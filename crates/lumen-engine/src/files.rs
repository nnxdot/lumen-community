//! The Files panel (PROTOCOL-2.md, "The Files panel", round 9): the thread's own folder (its worktree, its project, or
//! its own folder in the engine's data) as a tree read one folder at a time, a file read whole as text, the agents'
//! instruction files and Markdown written back, and a file opened on this computer.
//!
//! **Nothing here leaves the thread's folder.** Every path is first a plain relative one (`reply_files::plain`: no
//! absolute path, no drive, no `..`, no `\`), then judged by the one judge the engine has (`reply_files::inside_or`,
//! the same that guards a reply's pictures): followed through every link and must still lie inside the thread's
//! folder. A link that leads out is listed as a link and never followed. Only Markdown and `.mcp.json` at the top
//! are written, and only over the very file the edit began from.

use std::path::{Path, PathBuf};

use lumen_proto::*;

use crate::{
    engine::{ApiError, ApiResult, Engine},
    reply_files::{inside_new, inside_or, plain},
};

const OUTSIDE: &str = "Lumen opens only the files inside the thread's own folder.";
const NOT_EDITABLE: &str = "Lumen edits only Markdown files and .mcp.json here.";

/// Code editors Lumen opens a file in, if one is found: its id, its name, its programs on the search path, and its
/// app on a Mac.
const EDITORS: &[(&str, &str, &[&str], &str)] = &[
    ("vscode", "Visual Studio Code", &["code"], "Visual Studio Code.app"),
    ("cursor", "Cursor", &["cursor"], "Cursor.app"),
    ("windsurf", "Windsurf", &["windsurf"], "Windsurf.app"),
    ("zed", "Zed", &["zed", "zeditor"], "Zed.app"),
];

/// Kinds of file that would start a program when opened "in their own app": never opened that way.
const RUNS: &[&str] = &[
    "app",
    "command",
    "tool",
    "terminal",
    "sh",
    "bash",
    "zsh",
    "fish",
    "csh",
    "ksh",
    "exe",
    "bat",
    "cmd",
    "com",
    "msi",
    "msix",
    "msp",
    "appx",
    "appxbundle",
    "ps1",
    "psm1",
    "psd1",
    "vbs",
    "vbe",
    "js",
    "jse",
    "mjs",
    "wsf",
    "wsh",
    "hta",
    "scr",
    "pif",
    "cpl",
    "msc",
    "jar",
    "py",
    "pyw",
    "pyc",
    "pl",
    "rb",
    "php",
    "scpt",
    "applescript",
    "workflow",
    "action",
    "pkg",
    "mpkg",
    "dmg",
    "desktop",
    "appimage",
    "run",
    "bin",
    "lnk",
    "url",
    "webloc",
    "reg",
    "inf",
    "deb",
    "rpm",
    "apk",
    "ipa",
    "dll",
    "so",
    "dylib",
    "gadget",
    "application",
    "library-ms",
    "settingcontent-ms",
    "xpi",
    "crx",
    "prefpane",
    "kext",
    "service",
    "mobileconfig",
    "plugin",
];

/// The `version` of a file's bytes: given back to `files.write`.
pub fn version_of(bytes: &[u8]) -> String {
    let d = ring::digest::digest(&ring::digest::SHA256, bytes);
    d.as_ref()[..16].iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether the panel may write a file with this relative path: Markdown anywhere, `.mcp.json` at the top.
pub fn editable(rel: &Path) -> bool {
    if rel == Path::new(".mcp.json") {
        return true;
    }
    rel.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("md"))
}

fn not_found(_: std::io::Error) -> ApiError {
    ApiError::not_found("There is no such file.")
}

impl Engine {
    /// The thread's folder, and whether this connection may write and open there (the computer's own app, or a
    /// member device of the set; never a guest).
    fn files_root(&self, conn: u64, tid: &str) -> ApiResult<(PathBuf, bool)> {
        let device = self.conn_device(conn);
        let st = self.lock();
        if !st.threads.contains_key(tid) {
            return Err(ApiError::not_found("no such thread"));
        }
        let full = device.as_deref().is_none_or(|d| st.set.is_member(d));
        let root = self.thread_folder(&st, tid);
        drop(st);
        if !root.is_dir() {
            return Err(ApiError::not_found("This thread has no folder on its computer yet."));
        }
        Ok((root, full))
    }

    pub(crate) async fn files_list(&self, conn: u64, p: FilesListParams) -> ApiResult<FilesListReply> {
        let (root, full) = self.files_root(conn, &p.thread_id)?;
        let rel = plain(&p.dir, OUTSIDE)?;
        let from = p.from.unwrap_or(0) as usize;
        let mut reply = tokio::task::spawn_blocking(move || list(&root, &rel, from))
            .await
            .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))??;
        if full && p.dir.is_empty() {
            reply.editors =
                self.editors().into_iter().map(|e| FileEditor { id: e.0.into(), name: e.1.into() }).collect();
        }
        Ok(reply)
    }

    pub(crate) async fn files_read(&self, conn: u64, p: FilesReadParams) -> ApiResult<FilesReadReply> {
        let (root, full) = self.files_root(conn, &p.thread_id)?;
        let rel = plain(&p.path, OUTSIDE)?;
        if rel.as_os_str().is_empty() {
            return Err(ApiError::bad("That is a folder, not a file."));
        }
        tokio::task::spawn_blocking(move || read(&root, &rel, full))
            .await
            .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?
    }

    pub(crate) async fn files_write(&self, conn: u64, p: FilesWriteParams) -> ApiResult<FilesWriteReply> {
        let (root, full) = self.files_root(conn, &p.thread_id)?;
        if !full {
            return Err(ApiError::new(ErrorCode::Unauthorized, "A guest cannot change files here."));
        }
        let rel = plain(&p.path, OUTSIDE)?;
        if !editable(&rel) {
            return Err(ApiError::bad(NOT_EDITABLE));
        }
        if p.text.len() as u64 > FILES_TEXT_BYTES {
            return Err(ApiError::bad("Lumen saves files of at most 1 MB here."));
        }
        tokio::task::spawn_blocking(move || write(&root, &rel, &p.text, p.version.as_deref()))
            .await
            .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?
    }

    pub(crate) async fn files_open(&self, conn: u64, p: FilesOpenParams) -> ApiResult<serde_json::Value> {
        let (root, full) = self.files_root(conn, &p.thread_id)?;
        if !full {
            return Err(ApiError::new(ErrorCode::Unauthorized, "A guest cannot open files on this computer."));
        }
        let rel = plain(&p.path, OUTSIDE)?;
        let real = if rel.as_os_str().is_empty() {
            crate::proc::real_path(&root).map_err(not_found)?
        } else {
            inside_or(&rel.to_string_lossy(), &root, std::slice::from_ref(&root), OUTSIDE)?
        };
        let folder = real.is_dir();
        // A Mac's app is a folder that opening would start: it is only ever shown in its folder.
        let bundle = folder && real.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"));
        let (program, args): (PathBuf, Vec<std::ffi::OsString>) = match p.how {
            FileOpenHow::Editor => {
                let found = self.editors();
                let pick = match &p.editor {
                    Some(id) => found.iter().find(|e| e.0 == id.as_str()),
                    None => found.first(),
                };
                let e = pick.ok_or_else(|| {
                    ApiError::new(ErrorCode::Unavailable, "No code editor was found on this computer.")
                })?;
                e.2.clone()
                    .map(|cli| (cli, vec![real.clone().into_os_string()]))
                    .or_else(|| {
                        e.3.clone().map(|app| {
                            (
                                PathBuf::from("/usr/bin/open"),
                                vec!["-a".into(), app.into_os_string(), real.clone().into_os_string()],
                            )
                        })
                    })
                    .ok_or_else(|| {
                        ApiError::new(ErrorCode::Unavailable, "No code editor was found on this computer.")
                    })?
            }
            FileOpenHow::App if !folder => {
                if runs(&real) {
                    return Err(ApiError::bad(
                        "Lumen does not open a program or a script in its own app: it would run. Show it in its folder instead.",
                    ));
                }
                self.system_open(&real, false)?
            }
            FileOpenHow::App if !bundle => self.system_open(&real, false)?,
            FileOpenHow::App | FileOpenHow::Reveal => self.system_open(&real, true)?,
            FileOpenHow::Unknown => return Err(ApiError::bad("open how?")),
        };
        start_detached(&program, &args)?;
        Ok(serde_json::json!({}))
    }

    /// The editors this computer has: (id, name, its program, its app on a Mac).
    fn editors(&self) -> Vec<(&'static str, &'static str, Option<PathBuf>, Option<PathBuf>)> {
        let forced = self.search.path.is_some();
        EDITORS
            .iter()
            .filter_map(|(id, name, clis, app)| {
                let cli = clis.iter().find_map(|c| self.search.find(c));
                let app = (cfg!(target_os = "macos") && !forced)
                    .then(|| {
                        let home = std::env::var_os("HOME").map(PathBuf::from);
                        [Some(PathBuf::from("/Applications")), home.map(|h| h.join("Applications"))]
                            .into_iter()
                            .flatten()
                            .map(|d| d.join(app))
                            .find(|p| p.is_dir())
                    })
                    .flatten();
                (cli.is_some() || app.is_some()).then_some((*id, *name, cli, app))
            })
            .collect()
    }

    /// The system's own way to open a thing, or to show it in its folder: `open` on a Mac, `explorer` on Windows,
    /// `xdg-open` elsewhere (which shows the folder it is in).
    pub(crate) fn system_open(&self, real: &Path, reveal: bool) -> ApiResult<(PathBuf, Vec<std::ffi::OsString>)> {
        let none = || ApiError::new(ErrorCode::Unavailable, "This computer has no program that opens files.");
        let path = real.as_os_str().to_os_string();
        if cfg!(target_os = "macos") {
            let open = self.search.find("open").ok_or_else(none)?;
            Ok((open, if reveal { vec!["-R".into(), path] } else { vec![path] }))
        } else if cfg!(windows) {
            let explorer = self.search.find("explorer").ok_or_else(none)?;
            if reveal {
                let mut arg = std::ffi::OsString::from("/select,");
                arg.push(&path);
                Ok((explorer, vec![arg]))
            } else {
                Ok((explorer, vec![path]))
            }
        } else {
            let open = self.search.find("xdg-open").ok_or_else(none)?;
            let what =
                if reveal && !real.is_dir() { real.parent().unwrap_or(real).as_os_str().to_os_string() } else { path };
            Ok((open, vec![what]))
        }
    }
}

/// Whether opening this file would run it: a kind that runs, or (on Unix) a file that may be run.
pub(crate) fn runs(real: &Path) -> bool {
    let ext = real.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
    if RUNS.contains(&ext.as_str()) {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if std::fs::metadata(real).is_ok_and(|m| m.permissions().mode() & 0o111 != 0) {
            return true;
        }
    }
    false
}

/// Starts a program that is left to run by itself; its end is waited for, so it leaves nothing behind.
pub(crate) fn start_detached(program: &Path, args: &[std::ffi::OsString]) -> ApiResult<()> {
    start(program, args, None)
}

/// Round 16 (ghlinks): the same, in a folder of its own (a program run from a reply's path, in the folder it is in).
pub(crate) fn start_detached_at(program: &Path, args: &[std::ffi::OsString], dir: &Path) -> ApiResult<()> {
    start(program, args, Some(dir))
}

fn start(program: &Path, args: &[std::ffi::OsString], dir: Option<&Path>) -> ApiResult<()> {
    let mut cmd = tokio::process::Command::new(program);
    if let Some(d) = dir {
        cmd.current_dir(d);
    }
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let mut child =
        cmd.spawn().map_err(|e| ApiError::new(ErrorCode::Unavailable, format!("It could not be opened: {e}.")))?;
    tokio::spawn(async move {
        let _ = child.wait().await;
    });
    Ok(())
}

fn list(root: &Path, rel: &Path, from: usize) -> ApiResult<FilesListReply> {
    let real_root = crate::proc::real_path(root).map_err(not_found)?;
    let dir = if rel.as_os_str().is_empty() {
        real_root.clone()
    } else {
        inside_or(&rel.to_string_lossy(), root, std::slice::from_ref(&real_root), OUTSIDE)?
    };
    if !dir.is_dir() {
        return Err(ApiError::bad("That is a file, not a folder."));
    }
    let rd = std::fs::read_dir(&dir).map_err(|_| ApiError::not_found("There is no such folder."))?;
    // Every name and kind first (no file is read for it), then only the page's files are looked at for their size.
    let mut all: Vec<(String, std::fs::FileType)> = Vec::new();
    for e in rd.filter_map(|e| e.ok()) {
        let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
        if name == ".git" {
            continue;
        }
        let Ok(ft) = e.file_type() else { continue };
        all.push((name, ft));
    }
    let folder_first = |ft: &std::fs::FileType| !ft.is_dir();
    all.sort_by(|a, b| {
        folder_first(&a.1)
            .cmp(&folder_first(&b.1))
            .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
            .then_with(|| a.0.cmp(&b.0))
    });
    let total = all.len() as u32;
    let entries = all
        .into_iter()
        .skip(from)
        .take(FILES_PAGE as usize)
        .map(|(name, ft)| {
            let path = dir.join(&name);
            if ft.is_symlink() {
                // A link is followed only to see where it leads: inside, it is what it leads to; outside, a link.
                return match crate::proc::real_path(&path) {
                    Ok(t) if t.starts_with(&real_root) => {
                        let m = std::fs::metadata(&t).ok();
                        let folder = m.as_ref().is_some_and(|m| m.is_dir());
                        FileEntry {
                            name,
                            kind: if folder { FileKind::Folder } else { FileKind::File },
                            size: m.filter(|m| m.is_file()).map(|m| m.len()),
                            link: true,
                        }
                    }
                    _ => FileEntry { name, kind: FileKind::Link, size: None, link: false },
                };
            }
            if ft.is_dir() {
                FileEntry { name, kind: FileKind::Folder, size: None, link: false }
            } else {
                let size = std::fs::symlink_metadata(&path).ok().map(|m| m.len());
                FileEntry { name, kind: FileKind::File, size, link: false }
            }
        })
        .collect();
    Ok(FilesListReply { entries, total, root: real_root.to_string_lossy().into_owned(), editors: vec![] })
}

fn read(root: &Path, rel: &Path, full: bool) -> ApiResult<FilesReadReply> {
    let real = inside_or(&rel.to_string_lossy(), root, &[root.to_path_buf()], OUTSIDE)?;
    let meta = std::fs::metadata(&real).map_err(not_found)?;
    if !meta.is_file() {
        return Err(ApiError::bad("That is a folder, not a file."));
    }
    let path = real.to_string_lossy().into_owned();
    let may = full && editable(rel) && real.file_name().is_some_and(|n| editable(Path::new(n)));
    let size = meta.len();
    if size > FILES_TEXT_BYTES {
        let at = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        return Ok(FilesReadReply {
            kind: FileTextKind::Big,
            text: None,
            size,
            version: format!("s{size}-m{at}"),
            path,
            editable: false,
        });
    }
    let bytes = std::fs::read(&real).map_err(not_found)?;
    let version = version_of(&bytes);
    let text = (!bytes[..bytes.len().min(8192)].contains(&0)).then(|| String::from_utf8(bytes).ok()).flatten();
    Ok(match text {
        Some(text) => FilesReadReply { kind: FileTextKind::Text, text: Some(text), size, version, path, editable: may },
        None => FilesReadReply { kind: FileTextKind::Binary, text: None, size, version, path, editable: false },
    })
}

fn write(root: &Path, rel: &Path, text: &str, version: Option<&str>) -> ApiResult<FilesWriteReply> {
    let roots = [root.to_path_buf()];
    // A file that is there (followed through its links, which must stay inside), or a new one in a folder that is.
    let there = std::fs::symlink_metadata(root.join(rel)).is_ok();
    let (real, old) = if there {
        let real = inside_or(&rel.to_string_lossy(), root, &roots, OUTSIDE)?;
        let meta = std::fs::metadata(&real).map_err(not_found)?;
        if !meta.is_file() {
            return Err(ApiError::bad("That is a folder, not a file."));
        }
        // A link from CLAUDE.md to AGENTS.md is written through; a link to anything else is not.
        if !real.file_name().is_some_and(|n| editable(Path::new(n))) {
            return Err(ApiError::bad(NOT_EDITABLE));
        }
        if meta.len() > FILES_TEXT_BYTES {
            return Err(ApiError::bad("Lumen saves files of at most 1 MB here."));
        }
        let old = std::fs::read(&real).map_err(not_found)?;
        (real, Some((old, meta.permissions())))
    } else {
        (inside_new(rel, root, &roots, OUTSIDE)?, None)
    };
    let changed = || ApiError::conflict("The file changed since you began editing it.");
    match (&old, version) {
        (Some((bytes, _)), Some(v)) if version_of(bytes) == v => {}
        (Some(_), Some(_)) => return Err(changed()),
        (Some(_), None) => return Err(ApiError::conflict("There is such a file already.")),
        (None, Some(_)) => return Err(ApiError::conflict("The file is not there any more.")),
        (None, None) => {}
    }
    // A file written with Windows line ends keeps them.
    let crlf = old.as_ref().is_some_and(|(b, _)| {
        let n = b.windows(2).filter(|w| w == b"\r\n").count();
        n > 0 && n * 2 >= b.iter().filter(|&&c| c == b'\n').count()
    });
    let body = if crlf { text.replace("\r\n", "\n").replace('\n', "\r\n") } else { text.to_string() };
    let dir = real.parent().ok_or_else(|| ApiError::bad(OUTSIDE))?;
    let name = real.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = dir.join(format!(".{name}.lumen-{}", crate::util::new_id("w")));
    let done = (|| -> std::io::Result<()> {
        {
            let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
            std::io::Write::write_all(&mut f, body.as_bytes())?;
            f.sync_all()?;
        }
        if let Some((_, perms)) = &old {
            std::fs::set_permissions(&tmp, perms.clone())?;
        }
        std::fs::rename(&tmp, &real)
    })();
    if let Err(e) = done {
        let _ = std::fs::remove_file(&tmp);
        return Err(ApiError::new(ErrorCode::Internal, format!("It could not be saved: {e}.")));
    }
    Ok(FilesWriteReply { version: version_of(body.as_bytes()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_files_are_edited() {
        for ok in ["CLAUDE.md", "AGENTS.md", "docs/guide.md", "README.MD", ".mcp.json"] {
            assert!(editable(Path::new(ok)), "{ok}");
        }
        for no in ["src/main.rs", "docs/.mcp.json", "package.json", "md", ".env", "notes.md.txt"] {
            assert!(!editable(Path::new(no)), "{no}");
        }
    }

    #[test]
    fn what_runs_when_opened() {
        let d = std::env::temp_dir().join(format!("lumen-files-runs-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (name, yes) in [("a.png", false), ("b.md", false), ("c.sh", true), ("d.EXE", true), ("e.command", true)] {
            std::fs::write(d.join(name), "x").unwrap();
            assert_eq!(runs(&d.join(name)), yes, "{name}");
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(d.join("tool"), "#!/bin/sh").unwrap();
            std::fs::set_permissions(d.join("tool"), std::fs::Permissions::from_mode(0o755)).unwrap();
            assert!(runs(&d.join("tool")));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn plain_paths_only() {
        for ok in ["", "src", "src/a.rs", ".mcp.json", "a b/c.md"] {
            assert!(plain(ok, OUTSIDE).is_ok(), "{ok}");
        }
        for no in [
            "/etc/passwd",
            "../x",
            "a/../../x",
            "a/./b",
            "a//b",
            "C:/x",
            "C:\\x",
            "a\\..\\b",
            "~/x",
            "file:///etc",
            "a\0b",
            "/",
        ] {
            assert!(plain(no, OUTSIDE).is_err(), "{no:?}");
        }
    }
}
