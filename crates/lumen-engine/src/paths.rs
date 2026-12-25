//! Round 16 (lane ghlinks): paths an agent wrote in a reply, a step's output or a card. The app asks once per message
//! which of them are there (`paths.check`), and links only those; a click opens one (`paths.open`, or the Files panel
//! for one inside the thread's folder).
//!
//! **Who may know what.** The computer's own app (a connection with no device) is told of any path on the computer,
//! as the agents that wrote them see it. Any other connection (a phone, another computer of the set, a guest) is told
//! only of paths inside the thread's own folder, every link followed (what the Files panel would show it anyway);
//! anything else is `none`, as if it were not there. `paths.open` is the computer's own app's alone: nothing is
//! opened or run on a computer from another device. A program is never run by `how: "app"` (the app's click shows
//! it in its folder); `how: "run"` runs one, and the app asks first, naming it.

use std::path::{Path, PathBuf};

use lumen_proto::*;

use crate::{
    engine::{ApiError, ApiResult, Engine},
    files::{runs, start_detached},
};

const LONGEST: usize = 1024;

/// A path as an agent wrote it, read on this computer: absolute (a drive or a share on Windows, `/` elsewhere), from
/// the home folder (`~/` or `~\`), or relative to the thread's folder. A path that is absolute only on another kind
/// of computer (`C:\…` on a Mac, `/…` on Windows) is nothing here.
pub(crate) fn resolve(given: &str, root: &Path, home: Option<&Path>) -> Option<PathBuf> {
    let g = given.trim();
    if g.is_empty() || g.len() > LONGEST || g.contains('\0') || g.contains("://") {
        return None;
    }
    if let Some(rest) = g.strip_prefix("~/").or_else(|| if cfg!(windows) { g.strip_prefix("~\\") } else { None }) {
        return home.map(|h| h.join(rest));
    }
    let p = Path::new(g);
    if p.is_absolute() {
        return Some(p.to_path_buf());
    }
    let drive = g.len() >= 2 && g.as_bytes()[0].is_ascii_alphabetic() && g.as_bytes()[1] == b':';
    if g.starts_with('/') || g.starts_with('\\') || drive || g.starts_with('~') {
        return None;
    }
    Some(root.join(g))
}

/// What one path is, for this connection: `local` is the computer's own app.
pub(crate) fn check_one(given: &str, root: &Path, home: Option<&Path>, local: bool) -> PathFound {
    let none = PathFound { path: given.to_string(), kind: PathKind::Missing, rel: None, text: false };
    let Some(p) = resolve(given, root, home) else { return none };
    let Ok(real) = crate::proc::real_path(&p) else { return none };
    let rel = crate::proc::real_path(root).ok().and_then(|r| {
        real.strip_prefix(&r).ok().map(|x| x.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"))
    });
    if rel.is_none() && !local {
        return none;
    }
    let Ok(meta) = std::fs::metadata(&real) else { return none };
    let bundle = meta.is_dir() && real.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"));
    let kind = if bundle || (meta.is_file() && runs(&real)) {
        PathKind::Program
    } else if meta.is_dir() {
        PathKind::Folder
    } else {
        PathKind::File
    };
    let text = meta.is_file() && meta.len() <= FILES_TEXT_BYTES && looks_text(&real);
    PathFound { path: given.to_string(), kind, rel: rel.filter(|r| !r.is_empty() || kind == PathKind::Folder), text }
}

/// Its first 8 KB hold no NUL and read as UTF-8 (a cut last character aside).
fn looks_text(p: &Path) -> bool {
    use std::io::Read;
    let mut buf = [0u8; 8192];
    let Ok(mut f) = std::fs::File::open(p) else { return false };
    let Ok(n) = f.read(&mut buf) else { return false };
    let b = &buf[..n];
    if b.contains(&0) {
        return false;
    }
    match std::str::from_utf8(b) {
        Ok(_) => true,
        Err(e) => e.error_len().is_none() && e.valid_up_to() + 4 > n,
    }
}

impl Engine {
    /// The thread's folder, and whether the connection is the computer's own app.
    fn paths_root(&self, conn: u64, tid: &str) -> ApiResult<(PathBuf, bool)> {
        let local = self.conn_device(conn).is_none();
        let st = self.lock();
        if !st.threads.contains_key(tid) {
            return Err(ApiError::not_found("no such thread"));
        }
        Ok((self.thread_folder(&st, tid), local))
    }

    pub(crate) async fn paths_check(&self, conn: u64, p: PathsCheckParams) -> ApiResult<PathsCheckReply> {
        if p.paths.len() > PATHS_CHECK_MOST {
            return Err(ApiError::bad(format!("at most {PATHS_CHECK_MOST} paths at once")));
        }
        let (root, local) = self.paths_root(conn, &p.thread_id)?;
        let home = home_dir();
        tokio::task::spawn_blocking(move || PathsCheckReply {
            paths: p.paths.iter().map(|g| check_one(g, &root, home.as_deref(), local)).collect(),
        })
        .await
        .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))
    }

    pub(crate) async fn paths_open(&self, conn: u64, p: PathsOpenParams) -> ApiResult<serde_json::Value> {
        let (root, local) = self.paths_root(conn, &p.thread_id)?;
        if !local {
            return Err(ApiError::new(ErrorCode::Unauthorized, "Only the computer's own app opens a path there."));
        }
        let gone = || ApiError::not_found("There is no such file or folder.");
        let real = resolve(&p.path, &root, home_dir().as_deref()).and_then(|x| crate::proc::real_path(x).ok()).ok_or_else(gone)?;
        let found = check_one(&p.path, &root, home_dir().as_deref(), true);
        if matches!(found.kind, PathKind::Missing | PathKind::Unknown) {
            return Err(gone());
        }
        let program = found.kind == PathKind::Program;
        let (cmd, args, dir) = match p.how {
            PathOpenHow::Reveal => self.system_open(&real, true).map(|(a, b)| (a, b, None))?,
            PathOpenHow::App if program => {
                return Err(ApiError::bad("Lumen doesn't open a program with a click: it would run. Run it from its menu."));
            }
            PathOpenHow::App => self.system_open(&real, false).map(|(a, b)| (a, b, None))?,
            PathOpenHow::Run if program => self.run_program(&real).map(|(a, b)| (a, b, real.parent().map(Path::to_path_buf)))?,
            PathOpenHow::Run => return Err(ApiError::bad("Only a program is run.")),
            PathOpenHow::Unknown => return Err(ApiError::bad("open how?")),
        };
        start_detached_in(&cmd, &args, dir.as_deref())?;
        Ok(serde_json::json!({}))
    }

    /// A program run as a double-click in the system's file manager would: a Mac's app with `open`, anything on
    /// Windows through File Explorer (its own choice of what runs it), elsewhere the file itself (a script that may
    /// not be run by itself through `sh`).
    fn run_program(&self, real: &Path) -> ApiResult<(PathBuf, Vec<std::ffi::OsString>)> {
        if cfg!(target_os = "macos") && real.is_dir() {
            return self.system_open(real, false);
        }
        if cfg!(windows) {
            return self.system_open(real, false);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let may = std::fs::metadata(real).is_ok_and(|m| m.permissions().mode() & 0o111 != 0);
            if !may {
                let sh = self.search.find("sh").unwrap_or_else(|| PathBuf::from("/bin/sh"));
                return Ok((sh, vec![real.as_os_str().to_os_string()]));
            }
        }
        Ok((real.to_path_buf(), vec![]))
    }
}

fn start_detached_in(program: &Path, args: &[std::ffi::OsString], dir: Option<&Path>) -> ApiResult<()> {
    match dir {
        None => start_detached(program, args),
        Some(d) => crate::files::start_detached_at(program, args, d),
    }
}

/// The home folder of the person the engine runs as.
fn home_dir() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).filter(|p| p.is_absolute())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_read_as_this_computer_reads_them() {
        let root = std::env::temp_dir().join("lumen-paths-root");
        let home = std::env::temp_dir().join("lumen-paths-home");
        assert_eq!(resolve("src/app.ts", &root, Some(&home)), Some(root.join("src/app.ts")));
        assert_eq!(resolve("~/notes.md", &root, Some(&home)), Some(home.join("notes.md")));
        assert_eq!(resolve("~/x", &root, None), None);
        for nothing in ["", "   ", "~", "~other/x", "file:///etc/passwd", "https://x.example/a", "a\0b"] {
            assert_eq!(resolve(nothing, &root, Some(&home)), None, "{nothing:?}");
        }
        if cfg!(windows) {
            assert_eq!(resolve(r"C:\Users\dev\demo-app.exe", &root, None), Some(PathBuf::from(r"C:\Users\dev\demo-app.exe")));
            assert_eq!(resolve("C:/Users/dev/demo-app.exe", &root, None), Some(PathBuf::from("C:/Users/dev/demo-app.exe")));
            assert_eq!(resolve(r"\\server\share\x.txt", &root, None), Some(PathBuf::from(r"\\server\share\x.txt")));
            assert_eq!(resolve(r"src\app.ts", &root, None), Some(root.join(r"src\app.ts")));
            assert_eq!(resolve("/Users/dev/x", &root, None), None);
            assert_eq!(resolve(r"C:x", &root, None), None);
        } else {
            assert_eq!(resolve("/Users/dev/x", &root, None), Some(PathBuf::from("/Users/dev/x")));
            // Absolute on Windows only: nothing on this computer, never a name inside the thread's folder.
            for win in [r"C:\Users\dev\Documents\REPOS\demo\build\operator\Live\DEMO\demo-app.exe", "C:/Users/dev/x", r"\\server\share\x", r"\x", "D:x"] {
                assert_eq!(resolve(win, &root, None), None, "{win}");
            }
        }
    }

    #[test]
    fn a_device_is_told_only_of_the_threads_folder() {
        let base = std::env::temp_dir().join(format!("lumen-paths-{}", std::process::id()));
        let root = base.join("proj");
        let out = base.join("outside");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(root.join("src/app.ts"), "export {}\n").unwrap();
        std::fs::write(root.join("logo.png"), [0x89, b'P', b'N', b'G', 0, 0]).unwrap();
        std::fs::write(root.join("setup.exe"), "MZ").unwrap();
        std::fs::write(out.join("secret.md"), "SECRET").unwrap();
        let abs = |p: &Path| p.to_string_lossy().into_owned();
        let f = check_one("src/app.ts", &root, None, false);
        assert_eq!((f.kind, f.rel.as_deref(), f.text), (PathKind::File, Some("src/app.ts"), true));
        let f = check_one(&abs(&root.join("src/app.ts")), &root, None, false);
        assert_eq!((f.kind, f.rel.as_deref()), (PathKind::File, Some("src/app.ts")));
        assert_eq!(check_one("src", &root, None, false).kind, PathKind::Folder);
        let f = check_one("logo.png", &root, None, true);
        assert_eq!((f.kind, f.text), (PathKind::File, false));
        assert_eq!(check_one("setup.exe", &root, None, true).kind, PathKind::Program);
        // Outside the folder: the computer's own app is told; a device never.
        let secret = abs(&out.join("secret.md"));
        assert_eq!(check_one(&secret, &root, None, true).kind, PathKind::File);
        assert_eq!(check_one(&secret, &root, None, true).rel, None);
        assert_eq!(check_one(&secret, &root, None, false).kind, PathKind::Missing);
        assert_eq!(check_one("../outside/secret.md", &root, None, false).kind, PathKind::Missing);
        assert_eq!(check_one("src/nothing.ts", &root, None, true).kind, PathKind::Missing);
        #[cfg(unix)]
        {
            // A link out of the folder is followed: outside, so a device is not told.
            std::os::unix::fs::symlink(out.join("secret.md"), root.join("link.md")).unwrap();
            assert_eq!(check_one("link.md", &root, None, false).kind, PathKind::Missing);
            assert_eq!(check_one("link.md", &root, None, true).kind, PathKind::File);
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
