//! A lone engine's own program replaced, and put back (docs/UPDATES.md, "A lone engine").
//!
//! Every file is beside the program, so each step is a rename within one folder:
//! - `<program>.new`: the download, checked and tried (`--self-check`) before anything else moves;
//! - `<program>.previous`: the build it replaced, kept until the next update;
//! - `<program>.failed`: a build the guard put aside.
//!
//! A running program can be renamed on every system (on Windows too, though not deleted), so the engine that does
//! the update is the one renamed to `.previous`, and the service manager starts the new one in its place.

use std::{
    io,
    path::{Path, PathBuf},
    time::Duration,
};

pub fn new_path(exe: &Path) -> PathBuf {
    with_suffix(exe, ".new")
}
pub fn previous_path(exe: &Path) -> PathBuf {
    with_suffix(exe, ".previous")
}
pub fn failed_path(exe: &Path) -> PathBuf {
    with_suffix(exe, ".failed")
}

fn with_suffix(exe: &Path, s: &str) -> PathBuf {
    let mut n = exe.as_os_str().to_owned();
    n.push(s);
    PathBuf::from(n)
}

/// Makes a downloaded program runnable.
pub fn make_runnable(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// The program at `exe` becomes `.previous`, and `.new` takes its place. If the second rename fails, the first is
/// undone.
pub fn swap_in(exe: &Path) -> io::Result<()> {
    let new = new_path(exe);
    let previous = previous_path(exe);
    if previous.exists() {
        // Windows will not rename over a file; on Unix this is harmless.
        let _ = std::fs::remove_file(&previous);
    }
    std::fs::rename(exe, &previous)?;
    if let Err(e) = std::fs::rename(&new, exe) {
        let _ = std::fs::rename(&previous, exe);
        return Err(e);
    }
    Ok(())
}

/// The guard's way back: the program at `exe` is put aside as `.failed`, and `.previous` comes back.
pub fn go_back(exe: &Path) -> io::Result<()> {
    let previous = previous_path(exe);
    if !previous.exists() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "no build before this one is kept"));
    }
    let failed = failed_path(exe);
    let _ = std::fs::remove_file(&failed);
    std::fs::rename(exe, &failed)?;
    if let Err(e) = std::fs::rename(&previous, exe) {
        let _ = std::fs::rename(&failed, exe);
        return Err(e);
    }
    Ok(())
}

/// What `--self-check` says when it passes: `lumen-engine self-check: ok build <n>`.
pub const SELF_CHECK_OK: &str = "lumen-engine self-check: ok build ";

/// Runs `path --self-check` (it starts an engine in an empty folder of its own, on a free port on 127.0.0.1, and
/// asks it one question) and reads the build it says it is. Nothing of the person's is in its reach.
pub async fn self_check(path: &Path, timeout: Duration) -> Result<u64, String> {
    let home = std::env::temp_dir().join(format!("lumen-self-check-{}-{}", std::process::id(), crate::now_ms()));
    let mut cmd = tokio::process::Command::new(path);
    cmd.arg("--self-check")
        .env("LUMEN_COMMUNITY_HOME", &home)
        .env_remove("LUMEN_COMMUNITY_PORT")
        .env_remove("LUMEN_COMMUNITY_REMOTE_PORT")
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
    let out = tokio::time::timeout(timeout, cmd.output()).await;
    let _ = std::fs::remove_dir_all(&home);
    let out = out
        .map_err(|_| "it did not finish its self-check in time".to_string())?
        .map_err(|e| format!("it could not be run: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() {
        return Err(format!("its self-check failed ({})", out.status));
    }
    text.lines()
        .find_map(|l| l.trim().strip_prefix(SELF_CHECK_OK))
        .and_then(|n| n.trim().parse().ok())
        .ok_or_else(|| "its self-check did not say which build it is".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swapped_in_and_back() {
        let d = std::env::temp_dir().join(format!("lumen-swap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join("lumen-engine");
        std::fs::write(&exe, b"old").unwrap();
        std::fs::write(new_path(&exe), b"new").unwrap();
        swap_in(&exe).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert_eq!(std::fs::read(previous_path(&exe)).unwrap(), b"old");
        go_back(&exe).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
        assert_eq!(std::fs::read(failed_path(&exe)).unwrap(), b"new");
        assert!(go_back(&exe).is_err(), "nothing further back");
        let _ = std::fs::remove_dir_all(&d);
    }
}
