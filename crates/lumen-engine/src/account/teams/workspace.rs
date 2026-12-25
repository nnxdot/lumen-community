//! No remote addresses or checkout paths come from a room. A run gets a fresh
//! repository containing only the selected, locally available Git revision.
use super::*;
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn git(dir: &Path, args: &[&str], input: Option<&str>) -> ApiResult<String> {
    let mut cmd = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            cmd.env_remove(name);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let fail = || ApiError::bad("Could not prepare this revision. Check Git, the project and the shared changes.");
    let mut child = cmd
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", null)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ALLOW_PROTOCOL", "file")
        .args(["-c", &format!("core.hooksPath={null}"), "-c", "core.autocrlf=false", "-c", "core.fsmonitor=false"])
        .args(args)
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| fail())?;
    if let Some(text) = input {
        let _ = child.stdin.take().unwrap().write_all(text.as_bytes());
    }
    let out = child.wait_with_output().map_err(|_| fail())?;
    if !out.status.success() {
        return Err(fail());
    }
    String::from_utf8(out.stdout).map_err(|_| ApiError::bad("Only UTF-8 text changes can be shared."))
}

pub(super) fn head(dir: &Path) -> ApiResult<String> {
    if !dir.join(".git").exists() || !git(dir, &["rev-parse", "--show-prefix"], None)?.trim().is_empty() {
        return Err(ApiError::bad("Select a Git project root with a committed revision."));
    }
    Ok(git(dir, &["rev-parse", "--verify", "HEAD^{commit}"], None)?.trim().into())
}

pub(super) fn checkout(source: &Path, dir: &Path, base: &str, patch: &str) -> ApiResult<()> {
    if head(source)? != base {
        return Err(ApiError::conflict("Different commit. Check out the room’s commit locally and reconnect."));
    }
    if !patch.is_empty()
        && (!patch.starts_with("diff --git ")
            || patch.len() > 12000
            || patch.lines().any(|line| {
                line.starts_with("GIT binary patch") || line.ends_with(" 120000") || line.ends_with(" 160000")
            }))
    {
        return Err(ApiError::bad("Unsupported shared change. Use a regular text diff."));
    }
    std::fs::create_dir_all(dir.parent().unwrap()).map_err(|_| ApiError::bad("Cannot create the Teams folder."))?;
    std::fs::create_dir(dir).map_err(|_| ApiError::bad("Cannot create the Teams folder."))?;
    let source = source.canonicalize().map_err(|_| ApiError::bad("Project unavailable."))?;
    let path = source.to_str().ok_or_else(|| ApiError::bad("Invalid project path."))?;
    let init = if base.len() == 64 {
        vec!["init", "--quiet", "--template=", "--object-format=sha256"]
    } else {
        vec!["init", "--quiet", "--template="]
    };
    git(dir, &init, None)?;
    git(dir, &["fetch", "--quiet", "--depth=1", "--no-tags", "--no-write-fetch-head", "--", path, base], None)?;
    git(dir, &["checkout", "--quiet", "--detach", base], None)?;
    if head(dir)? != base {
        return Err(ApiError::conflict("Project revision changed."));
    }
    if !patch.is_empty() {
        git(dir, &["apply", "--index", "--whitespace=nowarn", "-"], Some(patch))?;
    }
    Ok(())
}

pub(super) fn diff(dir: &Path, base: &str) -> ApiResult<String> {
    if !dir.join(".git").is_dir() {
        return Err(ApiError::bad("Run workspace unavailable."));
    }
    let text = git(dir, &["diff", "--no-ext-diff", "--no-textconv", "--no-color", "--no-renames", base, "--"], None)?;
    if text.len() > 12000
        || json!(text).to_string().len() > 14000
        || text.lines().any(|l| l.starts_with("Binary files ") || l.ends_with(" 120000") || l.ends_with(" 160000"))
    {
        return Err(ApiError::bad("Share a smaller text change (up to 12,000 bytes), without links or binary files."));
    }
    Ok(text)
}
