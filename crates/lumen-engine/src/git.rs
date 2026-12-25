//! What a folder's git says: whether it is a repository, its branch, and what has changed against
//! HEAD (files, counts and paged diff lines). Runs the `git` program; everything is read as a
//! stream and nothing large is kept.

use std::{
    path::{Path, PathBuf},
    process::Stdio,
};

use lumen_proto::{ChangeCount, DiffKind, DiffLine, FileStatus, REVIEW_FILES, ReviewFile};
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::{proc, util::Fnv};

/// The empty tree, to diff against in a repository with no commit yet.
pub(crate) const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
/// The most characters one diff line keeps.
pub const LINE_CHARS: usize = 20_000;
/// Untracked files larger than this are counted as binary rather than read.
const UNTRACKED_READ: u64 = 8 * 1024 * 1024;

pub(crate) fn git(cwd: &Path) -> tokio::process::Command {
    let mut c = proc::command(Path::new("git"));
    c.current_dir(cwd)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .args(["-c", "core.quotepath=off", "-c", "color.ui=false", "-c", "diff.noprefix=false"])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    c
}

/// Runs git with more environment and, if given, standard input. Its output when it succeeds; otherwise what it said
/// (standard error, then standard output), for a person to read.
pub(crate) async fn exec(
    cwd: &Path,
    args: &[&str],
    env: &[(&str, &std::ffi::OsStr)],
    input: Option<Vec<u8>>,
) -> Result<Vec<u8>, String> {
    use tokio::io::AsyncWriteExt;
    let mut c = git(cwd);
    c.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    for (k, v) in env {
        c.env(k, v);
    }
    if input.is_some() {
        c.stdin(Stdio::piped());
    }
    let mut child = c.spawn().map_err(|e| format!("git: {e}"))?;
    if let (Some(data), Some(mut sin)) = (input, child.stdin.take()) {
        tokio::spawn(async move {
            let _ = sin.write_all(&data).await;
            let _ = sin.shutdown().await;
        });
    }
    let out = child.wait_with_output().await.map_err(|e| format!("git: {e}"))?;
    if out.status.success() {
        return Ok(out.stdout);
    }
    let said = [out.stderr, out.stdout]
        .iter()
        .map(|b| String::from_utf8_lossy(b).trim().to_string())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    Err(if said.is_empty() {
        format!("git {} failed", args.first().unwrap_or(&""))
    } else {
        crate::util::cap_chars(&said, 4000)
    })
}

/// Runs git and returns its output when it succeeds.
pub(crate) async fn run(cwd: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let out = git(cwd).args(args).stdout(Stdio::piped()).output().await.ok()?;
    out.status.success().then_some(out.stdout)
}

pub(crate) fn trim_line(b: &[u8]) -> String {
    String::from_utf8_lossy(b).trim_end_matches(['\r', '\n']).to_string()
}

/// Whether the folder is in a repository, and its branch.
pub async fn folder_state(cwd: &Path) -> (bool, Option<String>) {
    let inside = run(cwd, &["rev-parse", "--is-inside-work-tree"]).await.is_some_and(|o| trim_line(&o) == "true");
    if !inside {
        return (false, None);
    }
    (true, branch(cwd).await)
}

/// The branch, or the short commit when it is detached; `None` outside a repository.
pub async fn branch(cwd: &Path) -> Option<String> {
    if let Some(o) = run(cwd, &["symbolic-ref", "--short", "-q", "HEAD"]).await {
        let b = trim_line(&o);
        if !b.is_empty() {
            return Some(b);
        }
    }
    run(cwd, &["rev-parse", "--short", "HEAD"]).await.map(|o| trim_line(&o)).filter(|s| !s.is_empty())
}

/// What the change is measured against: HEAD, or the empty tree before the first commit.
/// `None` outside a repository.
pub(crate) async fn base(cwd: &Path) -> Option<(&'static str, String)> {
    let inside = run(cwd, &["rev-parse", "--is-inside-work-tree"]).await.is_some_and(|o| trim_line(&o) == "true");
    if !inside {
        return None;
    }
    if run(cwd, &["rev-parse", "--verify", "-q", "HEAD"]).await.is_some() {
        Some(("HEAD", "HEAD".to_string()))
    } else {
        Some(("", EMPTY_TREE.to_string()))
    }
}

/// One changed file before its diff is counted.
#[derive(Debug, Clone)]
pub(crate) struct Changed {
    pub path: String,
    pub from: Option<String>,
    pub status: FileStatus,
    pub add: u32,
    pub del: u32,
    pub binary: bool,
    pub untracked: bool,
}

pub(crate) fn split_z(b: &[u8]) -> Vec<String> {
    b.split(|c| *c == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf8_lossy(s).into_owned()).collect()
}

/// Tracked changes (staged and not) against `rev`, in git's order, and untracked files.
pub(crate) async fn changed(cwd: &Path, rev: &str) -> Option<Vec<Changed>> {
    counted_changes(cwd, rev, usize::MAX).await
}

async fn counted_changes(cwd: &Path, rev: &str, limit: usize) -> Option<Vec<Changed>> {
    let mut out = change_paths(cwd, rev, limit).await?;
    let num = run(cwd, &["diff", "--relative", "--no-ext-diff", "-M", "--numstat", "-z", rev, "--"]).await?;
    // numstat -z: "add\tdel\tpath\0", or for a rename "add\tdel\t\0from\0to\0".
    let tracked = out.partition_point(|f| !f.untracked);
    let mut n = 0;
    let mut k = 0;
    let fields: Vec<&[u8]> = num.split(|c| *c == 0).collect();
    while k < fields.len() && n < tracked {
        let f = fields[k];
        if f.is_empty() {
            k += 1;
            continue;
        }
        let s = String::from_utf8_lossy(f);
        let mut it = s.splitn(3, '\t');
        let (a, d, p) = (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next().unwrap_or(""));
        let c = &mut out[n];
        if a == "-" && d == "-" {
            c.binary = true;
        } else {
            c.add = a.parse().unwrap_or(0);
            c.del = d.parse().unwrap_or(0);
        }
        k += if p.is_empty() { 3 } else { 1 };
        n += 1;
    }
    for file in out.iter_mut().filter(|f| f.untracked) {
        count_new_file(cwd, file).await;
    }
    Some(out)
}

async fn count_new_file(cwd: &Path, file: &mut Changed) {
    let full = cwd.join(&file.path);
    (file.add, file.binary) = tokio::task::spawn_blocking(move || count_untracked(&full)).await.unwrap_or((0, true));
}

/// Names and status only. Listing a checkout or checking membership must not open
/// every untracked file or materialize a patch. Keep Git's tracked-first order.
pub(crate) async fn change_paths(cwd: &Path, rev: &str, limit: usize) -> Option<Vec<Changed>> {
    let mut out = Vec::new();
    for (untracked, args) in [
        (false, &["diff", "--relative", "--no-ext-diff", "-M", "--name-status", "-z", rev, "--"][..]),
        (true, &["ls-files", "--others", "--exclude-standard", "-z"][..]),
    ] {
        let mut child = git(cwd).args(args).stdout(Stdio::piped()).spawn().ok()?;
        let mut fields = BufReader::new(child.stdout.take()?).split(0);
        // Git emits status, optional source, path for tracked entries. Untracked
        // entries have only a path. Stop at the caller's limit even for huge trees.
        while let Some(first) = fields.next_segment().await.ok()? {
            let (status, from, name) = if untracked {
                (FileStatus::Added, None, first)
            } else {
                let code = *first.first()?;
                let source = if matches!(code, b'R' | b'C') {
                    let old = fields.next_segment().await.ok()??;
                    (code == b'R').then(|| String::from_utf8_lossy(&old).into_owned())
                } else {
                    None
                };
                let status = match code {
                    b'A' | b'C' => FileStatus::Added,
                    b'D' => FileStatus::Deleted,
                    b'R' => FileStatus::Renamed,
                    _ => FileStatus::Modified,
                };
                (status, source, fields.next_segment().await.ok()??)
            };
            out.push(Changed {
                path: String::from_utf8_lossy(&name).into_owned(),
                from,
                status,
                add: 0,
                del: 0,
                binary: false,
                untracked,
            });
            if out.len() == limit {
                let _ = child.kill().await;
                return Some(out);
            }
        }
        if !child.wait().await.ok()?.success() {
            return None;
        }
    }
    Some(out)
}

/// Lines and whether a new file is binary (a NUL in its first 8,000 bytes, or too large to read).
fn count_untracked(p: &Path) -> (u32, bool) {
    let Ok(meta) = std::fs::symlink_metadata(p) else { return (0, false) };
    if !meta.is_file() || meta.len() > UNTRACKED_READ {
        return (0, true);
    }
    let Ok(bytes) = std::fs::read(p) else { return (0, false) };
    if bytes[..bytes.len().min(8000)].contains(&0) {
        return (0, true);
    }
    let mut n = bytes.iter().filter(|b| **b == b'\n').count() as u32;
    if !bytes.is_empty() && !bytes.ends_with(b"\n") {
        n += 1;
    }
    (n, false)
}

/// The files of a folder in a repository, relative with `/`: tracked and untracked, without what git ignores.
/// `None` outside a repository.
pub async fn list_files(cwd: &Path) -> Option<Vec<String>> {
    let out = run(cwd, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"]).await?;
    let mut v = split_z(&out);
    v.dedup();
    Some(v)
}

/// What a thread has changed and not committed; `None` when nothing has, or outside a repository.
pub async fn change_count(cwd: &Path) -> Option<ChangeCount> {
    let (_, rev) = base(cwd).await?;
    let files = changed(cwd, &rev).await?;
    if files.is_empty() {
        return None;
    }
    Some(ChangeCount {
        files: files.len() as u32,
        add: files.iter().map(|f| f.add).sum(),
        del: files.iter().map(|f| f.del).sum(),
    })
}

/// The review's files: base, files (at most 2,000) and whether more changed. `None` outside a
/// repository.
pub async fn review_files(cwd: &Path) -> Option<(String, Vec<ReviewFile>, bool)> {
    let (label, rev) = base(cwd).await?;
    let mut files = counted_changes(cwd, &rev, REVIEW_FILES + 1).await?;
    let truncated = files.len() > REVIEW_FILES;
    files.truncate(REVIEW_FILES);
    // Count each tracked file's diff lines from one diff, in the same order git listed them.
    let tracked = files.iter().filter(|f| !f.untracked).count();
    let mut counts = vec![0u32; tracked];
    if tracked > 0 {
        let mut child = git(cwd)
            .args(["diff", "--relative", "--no-ext-diff", "-M", "--no-color", &rev, "--"])
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        let mut rd = BufReader::new(child.stdout.take()?);
        let mut buf = Vec::new();
        let mut idx: isize = -1;
        let mut in_hunks = false;
        loop {
            buf.clear();
            match rd.read_until(b'\n', &mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            if buf.starts_with(b"diff --git ") {
                idx += 1;
                in_hunks = false;
                continue;
            }
            if idx < 0 || idx as usize >= counts.len() {
                continue;
            }
            if buf.starts_with(b"@@") {
                in_hunks = true;
                counts[idx as usize] += 1;
            } else if in_hunks && matches!(buf.first(), Some(b' ' | b'+' | b'-')) {
                counts[idx as usize] += 1;
            }
        }
        let _ = child.wait().await;
    }
    let mut t = 0;
    let out = files
        .into_iter()
        .map(|f| {
            let lines = if f.untracked {
                if f.binary || f.add == 0 { 0 } else { f.add + 1 }
            } else {
                t += 1;
                counts[t - 1]
            };
            ReviewFile {
                path: f.path,
                status: f.status,
                from: f.from,
                add: f.add,
                del: f.del,
                binary: f.binary,
                viewed: false,
                lines,
                staged: None,
            }
        })
        .collect();
    Some((label.to_string(), out, truncated))
}

/// One page of a file's diff, and how many lines it has in all.
pub async fn file_lines(cwd: &Path, path: &str, from: u32, limit: u32) -> Option<(Vec<DiffLine>, u32)> {
    let (_, rev) = base(cwd).await?;
    let files = change_paths(cwd, &rev, usize::MAX).await?;
    let file = files.into_iter().find(|f| f.path == path)?;
    changed_lines(cwd, &rev, file, from, limit).await
}

pub(crate) async fn changed_lines(
    cwd: &Path,
    rev: &str,
    mut f: Changed,
    from: u32,
    limit: u32,
) -> Option<(Vec<DiffLine>, u32)> {
    if f.untracked {
        count_new_file(cwd, &mut f).await;
    }
    let mut page = Vec::new();
    let mut total = 0u32;
    let mut take = |line: DiffLine| {
        if total >= from && (page.len() as u32) < limit {
            page.push(line);
        }
        total += 1;
    };
    if f.untracked {
        if f.binary {
            return Some((vec![], 0));
        }
        let full = cwd.join(&f.path);
        let file = tokio::fs::File::open(&full).await.ok()?;
        let mut rd = BufReader::new(file);
        take(DiffLine { kind: DiffKind::Hunk, old: None, new: None, text: format!("@@ -0,0 +1,{} @@", f.add) });
        let mut buf = Vec::new();
        let mut n = 0;
        loop {
            buf.clear();
            match rd.read_until(b'\n', &mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            n += 1;
            take(DiffLine { kind: DiffKind::Add, old: None, new: Some(n), text: line_text(&buf) });
        }
        return Some((page, total));
    }
    if f.binary {
        return Some((vec![], 0));
    }
    let mut args = vec!["--literal-pathspecs", "diff", "--relative", "--no-ext-diff", "-M", "--no-color", rev, "--"];
    if let Some(from) = &f.from {
        args.push(from.as_str());
    }
    args.push(f.path.as_str());
    let mut child = git(cwd).args(&args).stdout(Stdio::piped()).spawn().ok()?;
    let mut rd = BufReader::new(child.stdout.take()?);
    let mut buf = Vec::new();
    let (mut old, mut new) = (0u32, 0u32);
    let mut in_hunks = false;
    let mut files_seen = 0;
    loop {
        buf.clear();
        match rd.read_until(b'\n', &mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        if buf.starts_with(b"diff --git ") {
            files_seen += 1;
            if files_seen > 1 {
                break;
            }
            in_hunks = false;
            continue;
        }
        if buf.starts_with(b"@@") {
            in_hunks = true;
            let text = line_text(&buf);
            if let Some((o, n)) = hunk_starts(&text) {
                old = o;
                new = n;
            }
            take(DiffLine { kind: DiffKind::Hunk, old: None, new: None, text });
            continue;
        }
        if !in_hunks {
            continue;
        }
        match buf.first() {
            Some(b' ') => {
                take(DiffLine { kind: DiffKind::Context, old: Some(old), new: Some(new), text: line_text(&buf[1..]) });
                old += 1;
                new += 1;
            }
            Some(b'-') => {
                take(DiffLine { kind: DiffKind::Del, old: Some(old), new: None, text: line_text(&buf[1..]) });
                old += 1;
            }
            Some(b'+') => {
                take(DiffLine { kind: DiffKind::Add, old: None, new: Some(new), text: line_text(&buf[1..]) });
                new += 1;
            }
            _ => {} // "\ No newline at end of file"
        }
    }
    let _ = child.kill().await;
    let _ = child.wait().await;
    Some((page, total))
}

/// A diff line's text: without its line end (LF or CRLF), at most [`LINE_CHARS`] characters.
pub(crate) fn line_text(b: &[u8]) -> String {
    let mut b = b;
    if b.ends_with(b"\n") {
        b = &b[..b.len() - 1];
    }
    if b.ends_with(b"\r") {
        b = &b[..b.len() - 1];
    }
    let s = String::from_utf8_lossy(b);
    if s.len() > LINE_CHARS { crate::util::cap_chars(&s, LINE_CHARS) } else { s.into_owned() }
}

/// `@@ -10,4 +10,7 @@` -> (10, 10)
pub(crate) fn hunk_starts(h: &str) -> Option<(u32, u32)> {
    let mut it = h.split_whitespace().skip(1);
    let o = it.next()?.trim_start_matches('-');
    let n = it.next()?.trim_start_matches('+');
    let num = |s: &str| s.split(',').next().and_then(|x| x.parse::<u32>().ok());
    Some((num(o)?, num(n)?))
}

/// A fingerprint of a file as it is now, for Viewed: its bytes, or "deleted".
pub async fn fingerprint(cwd: &Path, path: &str) -> String {
    let full: PathBuf = cwd.join(path);
    tokio::task::spawn_blocking(move || {
        let Ok(meta) = std::fs::metadata(&full) else { return "deleted".to_string() };
        if meta.len() > 64 * 1024 * 1024 {
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            return format!("size:{}:{mtime}", meta.len());
        }
        let mut h = Fnv::default();
        let Ok(mut f) = std::fs::File::open(&full) else { return "unreadable".to_string() };
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            match std::io::Read::read(&mut f, &mut buf) {
                Ok(0) => break,
                Ok(n) => h.write(&buf[..n]),
                Err(_) => return "unreadable".to_string(),
            }
        }
        h.hex()
    })
    .await
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hunk_headers() {
        assert_eq!(hunk_starts("@@ -10,4 +10,7 @@ fn x()"), Some((10, 10)));
        assert_eq!(hunk_starts("@@ -0,0 +1 @@"), Some((0, 1)));
    }

    #[test]
    fn line_ends() {
        assert_eq!(line_text(b"abc\r\n"), "abc");
        assert_eq!(line_text(b"abc\n"), "abc");
        assert_eq!(line_text(b"abc"), "abc");
    }
}
