//! r26-helpers (item 11, Sam: "Always Allow still asks for permissions"): what an Always answer covers.
//!
//! An Allow with a lasting scope (this thread, or the thread's project) is kept as a grant (`store.rs` `grants`).
//! Before this round its key was the request's whole text: the whole command line, the one file, the one address, or
//! the title an agent gave its call. A later request of the same kind asked again whenever any of it differed, and
//! for Antigravity (and Gemini) over ACP it always did: their permission requests carry no `rawInput`, so the key was
//! the call's title, which ends with the agent's own description of that call ("npm test [current working directory
//! /p] (Run the tests)"). Now a grant is kept under the request's shape:
//!
//! - **A command**: its program and its subcommand (`npm test`, `git status`, `cargo build`; `npm run build` with its
//!   script's name), whatever follows. A chain (`&&`, `;`, a pipe, a redirect, a substitution) is allowed always only
//!   as that exact line, and so is a program that deletes, moves, raises its rights, reaches the network or runs
//!   other code (`rm`, `mv`, `sudo`, `curl`, `ssh`, `bash`, `python`, `node`, …): see [`EXACT_ONLY`]. A program whose
//!   next word is a flag or a path is the program alone only where it only looks (`ls -la`, `cat`, `grep`).
//! - **A file** (an edit, a write, a read): every file in the same folder. A file right in the home folder or the
//!   root (two folders deep or less) is allowed always only as that file.
//! - **An address**: its site (`https://github.com`).
//! - **Anything else** (an MCP tool, an agent's own tool): the tool by its name, without what it was called with.
//!
//! A grant an older engine kept (the whole text) still matches as it did; one whose text is a shape (`npm test`)
//! now covers what has that shape. A helper Lumen started beside a thread (`spawn.rs`) is covered by its thread's
//! grants as well as its own. A request she answers with a lasting scope is given back to its driver as
//! `remembered`, so an ACP agent is answered with its own "always" option and stops asking by itself too
//! (`agents/acp.rs`). The words for what Always covers go to the app as `RequestPending.always`.

use std::path::{Component, Path};

use lumen_proto::*;

use crate::{engine::State, run::Ask};

/// Programs Always never widens: each is allowed always only as the exact line she saw.
#[rustfmt::skip]
pub const EXACT_ONLY: &[&str] = &[
    "rm", "rmdir", "del", "erase", "rd", "unlink", "shred", "trash", "mv", "move", "ren", "rename", "dd", "mkfs",
    "format", "diskutil", "sudo", "su", "doas", "runas", "chmod", "chown", "chgrp", "icacls", "takeown", "kill",
    "killall", "pkill", "taskkill", "shutdown", "reboot", "halt", "poweroff", "launchctl", "systemctl", "curl",
    "wget", "ssh", "scp", "sftp", "rsync", "nc", "ncat", "netcat", "telnet", "ftp", "sh", "bash", "zsh", "fish",
    "dash", "ksh", "csh", "tcsh", "pwsh", "powershell", "cmd", "eval", "exec", "source", "xargs", "env", "nohup",
    "nice", "timeout", "time", "watch", "find", "python", "python3", "py", "node", "deno", "ruby", "perl", "php",
    "lua", "osascript", "open", "start", "remove-item", "move-item", "invoke-expression", "iex", "invoke-webrequest",
    "iwr", "start-process",
    // Round 26, at the merge: programs that act on an account, a cluster, a keychain or the system's own settings,
    // whose subcommands differ too much for one Always to stand for the next (`gh pr view` is not `gh pr merge`).
    "gh", "glab", "docker", "podman", "kubectl", "helm", "aws", "gcloud", "az", "doctl", "hcloud", "terraform", "tofu",
    "pulumi", "ansible", "ansible-playbook", "heroku", "fly", "flyctl", "vercel", "netlify", "wrangler", "firebase",
    "supabase", "railway", "boat", "tailscale", "security", "defaults", "crontab", "ssh-keygen", "ssh-add", "gpg",
    "reg", "sc", "net", "netsh", "schtasks", "wsl",
];

/// Subcommands Always never widens, by program (round 26, at the merge): each is allowed always only as the exact
/// line she saw. An Always for `git push origin topic` must not allow a later forced push to another branch, and
/// one for `git checkout topic` must not allow `git checkout .` over her uncommitted work.
#[rustfmt::skip]
const EXACT_SUBS: &[(&[&str], &[&str])] = &[
    (&["git"], &[
        "push", "reset", "clean", "checkout", "restore", "switch", "rebase", "branch", "tag", "stash", "rm",
        "filter-branch", "update-ref", "reflog", "gc", "prune", "config", "remote", "worktree", "submodule",
    ]),
    (&["npm", "pnpm", "yarn", "bun"], &[
        "publish", "unpublish", "login", "logout", "adduser", "token", "owner", "access", "deprecate", "dist-tag",
        "config",
    ]),
    (&["cargo"], &["publish", "yank", "login", "logout", "owner", "install", "uninstall"]),
    (&["pip", "pip3", "pipx", "uv", "gem", "brew", "apt", "apt-get", "dnf", "yum", "pacman", "winget", "choco", "scoop"], &[
        "install", "uninstall", "remove", "upgrade", "update", "add",
    ]),
];

/// Programs that only look, which Always may widen to the program alone (`ls -la` is every `ls`). Any other program
/// whose next word is a flag or a path is allowed always only as that exact line (`git -c … push`).
#[rustfmt::skip]
const LOOKS_ONLY: &[&str] = &[
    "ls", "dir", "cat", "head", "tail", "wc", "grep", "rg", "ag", "pwd", "echo", "which", "where", "stat", "file", "tree",
    "du", "df", "date", "whoami", "uname", "less", "more", "diff", "jq",
];

/// Subcommands that name what they run next: `npm run build` is `npm run build`, not `npm run`.
const RUNNERS: &[&str] = &["run", "exec", "x", "dlx", "run-script", "script"];

/// The request's whole text, as every grant was kept before (the command, the path, the address or the title).
pub(crate) fn exact(ask: &Ask) -> String {
    ask.command
        .clone()
        .or_else(|| ask.path.clone())
        .or_else(|| ask.url.clone())
        .or_else(|| ask.title.clone())
        .unwrap_or_default()
}

/// A command as Gemini and Antigravity title it, without what they add after it: ` [in <folder>]`,
/// ` [current working directory <folder>]` and its description in brackets at the end.
pub fn bare_command(title: &str) -> String {
    let mut t = title.trim().to_string();
    if t.ends_with(')')
        && let Some(i) = t.rfind(" (")
    {
        t.truncate(i);
    }
    for mark in [" [current working directory ", " [in "] {
        if let Some(i) = t.rfind(mark)
            && t.ends_with(']')
        {
            t.truncate(i);
        }
    }
    t.trim().to_string()
}

fn plain_word(w: &str) -> bool {
    w.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && w.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.' | '@'))
}

/// A command's shape: its program and its subcommand. `None`: a chain, a program [`EXACT_ONLY`] names, or a program
/// other than [`LOOKS_ONLY`] whose next word is a flag or a path.
pub fn command_shape(command: &str) -> Option<String> {
    let c = command.trim();
    if c.is_empty() || c.contains(['\n', '\r', ';', '|', '&', '>', '<', '`']) || c.contains("$(") {
        return None;
    }
    let words: Vec<&str> = c.split_whitespace().collect();
    let first = *words.first()?;
    if first.contains('=') {
        return None;
    }
    let program = first.rsplit(['/', '\\']).next().unwrap_or(first).to_ascii_lowercase();
    let program = program.strip_suffix(".exe").unwrap_or(&program);
    if EXACT_ONLY.contains(&program) {
        return None;
    }
    let mut shape = vec![first];
    for w in words.iter().skip(1).take(2) {
        if !plain_word(w) {
            break;
        }
        shape.push(*w);
        if !RUNNERS.contains(w) {
            break;
        }
    }
    if shape.len() == 1 && words.len() > 1 && !LOOKS_ONLY.contains(&program) {
        return None;
    }
    if let Some(sub) = shape.get(1).map(|w| w.to_ascii_lowercase())
        && EXACT_SUBS.iter().any(|(programs, subs)| programs.contains(&program) && subs.contains(&sub.as_str()))
    {
        return None;
    }
    Some(shape.join(" "))
}

/// A file's folder, where it is deep enough to stand for a project's own folder: two named folders or more from the
/// root (`/Users/dev` is not), or any folder of a path given from the project (`src/a.rs` is `src`).
pub fn file_folder(path: &str) -> Option<String> {
    let p = Path::new(path.trim());
    let parent = p.parent()?;
    let named = parent.components().filter(|c| matches!(c, Component::Normal(_))).count();
    if p.has_root() && named < 3 {
        return None;
    }
    Some(parent.to_string_lossy().into_owned())
}

/// An address's site: its scheme and host (`https://github.com`).
pub fn site(url: &str) -> Option<String> {
    let u = url.trim();
    let (scheme, rest) = u.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    (!scheme.is_empty() && !host.is_empty())
        .then(|| format!("{}://{}", scheme.to_ascii_lowercase(), host.to_ascii_lowercase()))
}

/// A tool's name, from the title an agent gives its call (`mcp__github__get_issue`, `Run mcp_x_y`, `fetch_page(…)`),
/// where the title begins with one.
pub fn tool_name(title: &str) -> Option<String> {
    let t = title.trim();
    let t = t.strip_prefix("Run ").or_else(|| t.strip_prefix("Call ")).unwrap_or(t);
    let name = t.split(|c: char| c.is_whitespace() || c == '(' || c == ':' || c == '{').next().unwrap_or("");
    let tool_like = name.contains('_') || name.contains('.') || name.contains('/') || name.contains('-');
    (tool_like && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-')))
        .then(|| name.to_string())
}

/// What Always covers for a request, in its own terms (the command's shape, the folder, the site, the tool), or
/// `None` where it covers only this exact request.
pub fn covers(tool: RequestTool, ask: &Ask) -> Option<String> {
    match tool {
        RequestTool::Run => ask.command.as_deref().and_then(command_shape),
        RequestTool::Edit | RequestTool::Write | RequestTool::Read => ask.path.as_deref().and_then(file_folder),
        RequestTool::Fetch => ask.url.as_deref().and_then(site),
        RequestTool::Plan | RequestTool::Reach | RequestTool::Computer => None,
        _ => match (&ask.command, &ask.path, &ask.url) {
            (Some(c), _, _) => command_shape(c),
            (None, Some(p), _) => file_folder(p),
            (None, None, Some(u)) => site(u),
            (None, None, None) => ask.title.as_deref().and_then(tool_name),
        },
    }
}

/// The key a request's Always is kept under: its shape where it has one, else its whole text. Kept as it reads
/// (`npm test`, a folder, a site), since a project's answers are listed with it (`project.grants`).
pub(crate) fn key(tool: RequestTool, ask: &Ask) -> String {
    covers(tool, ask).unwrap_or_else(|| exact(ask))
}

/// Whether a grant covers this request in thread `tid`: kept for the thread, for the helper's own thread, or for the
/// thread's project; under the request's shape or its whole text.
pub(crate) fn covered(st: &State, tid: &str, tool: RequestTool, ask: &Ask) -> bool {
    // A primary project's command grants do not authorize it in a second checkout.
    if st.threads.get(tid).and_then(|t| t.run.as_ref()).is_some_and(|r| !r.linked_dirs.is_empty()) {
        return false;
    }
    let keys = [exact(ask), key(tool, ask)];
    let shell = st.threads.get(tid).map(|t| &t.rec.shell);
    let project = shell.and_then(|s| s.project_id.clone());
    let owner =
        shell.and_then(|s| s.side_of.as_ref()).filter(|o| o.kind == SideKind::Helper).map(|o| o.thread_id.clone());
    let has = |scope: &str, who: &str, k: &str| {
        st.grants.contains(&(scope.to_string(), who.to_string(), tool.as_str().to_string(), k.to_string()))
    };
    keys.iter().any(|k| {
        has("thread", tid, k)
            || owner.as_deref().is_some_and(|o| has("thread", o, k))
            || project.as_deref().is_some_and(|p| has("project", p, k))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(c: &str) -> Ask {
        Ask { tool: Some(RequestTool::Run), command: Some(c.into()), ..Ask::default() }
    }

    #[test]
    fn a_command_is_kept_by_its_program_and_subcommand() {
        assert_eq!(command_shape("npm test -- --watch").as_deref(), Some("npm test"));
        assert_eq!(command_shape("npm run build").as_deref(), Some("npm run build"));
        assert_eq!(command_shape("git status --short").as_deref(), Some("git status"));
        assert_eq!(command_shape("cargo build --release").as_deref(), Some("cargo build"));
        assert_eq!(command_shape("ls -la src").as_deref(), Some("ls"));
        assert_eq!(command_shape("/usr/bin/git log").as_deref(), Some("/usr/bin/git log"));
        // Never widened: a chain, a redirect, an assignment, and the programs that delete, raise or run other code.
        for c in [
            "npm test && rm -rf /",
            "ls | sh",
            "echo x > a",
            "echo $(whoami)",
            "FOO=1 npm test",
            "rm -rf build",
            "sudo make",
            "git -c core.pager=x push",
            "curl https://x",
            "bash -c ls",
            "python3 -m pytest",
            "Remove-Item x",
        ] {
            assert_eq!(command_shape(c), None, "{c}");
        }
        // Round 26, at the merge: what publishes, rewrites or discards, and the tools of an account or a cluster.
        for c in [
            "git push origin topic",
            "git push --force origin main",
            "git reset --hard",
            "git checkout .",
            "git clean -fdx",
            "npm publish",
            "cargo install ripgrep",
            "brew install wget",
            "gh pr merge 12",
            "gh pr view 12",
            "docker run alpine",
            "kubectl delete pod x",
            "security find-generic-password -s x",
        ] {
            assert_eq!(command_shape(c), None, "{c}");
        }
        assert_eq!(command_shape("git commit -m x").as_deref(), Some("git commit"));
        assert_eq!(command_shape("npm install").as_deref(), Some("npm install"));
        assert_eq!(key(RequestTool::Run, &run("npm test -- a")), key(RequestTool::Run, &run("npm test -- b")));
        assert_ne!(key(RequestTool::Run, &run("rm -rf a")), key(RequestTool::Run, &run("rm -rf b")));
    }

    #[test]
    fn antigravitys_titles_are_the_command_alone() {
        assert_eq!(bare_command("npm test [current working directory /Users/dev/IDA] (Run the tests)"), "npm test");
        assert_eq!(bare_command("git status [in /Users/dev/IDA/app]"), "git status");
        assert_eq!(bare_command("ls -la"), "ls -la");
        assert_eq!(bare_command("[ -f a ]"), "[ -f a ]");
    }

    #[test]
    fn files_sites_and_tools() {
        assert_eq!(file_folder("/Users/dev/IDA/src/a.rs").as_deref(), Some("/Users/dev/IDA/src"));
        assert_eq!(file_folder("src/a.rs").as_deref(), Some("src"));
        assert_eq!(file_folder("/Users/dev/.zshrc"), None);
        assert_eq!(file_folder("/etc/hosts"), None);
        assert_eq!(site("https://GitHub.com/a/b?c").as_deref(), Some("https://github.com"));
        assert_eq!(site("github.com"), None);
        assert_eq!(tool_name("mcp__github__get_issue").as_deref(), Some("mcp__github__get_issue"));
        assert_eq!(tool_name("Run mcp_ida_decompile").as_deref(), Some("mcp_ida_decompile"));
        assert_eq!(tool_name("{\"address\": 4096}"), None);
        assert_eq!(tool_name("Read the file"), None);
        let other =
            Ask { tool: Some(RequestTool::Other), title: Some("mcp_ida_decompile: 0x1000".into()), ..Ask::default() };
        let again = Ask { title: Some("mcp_ida_decompile: 0x2000".into()), ..other.clone() };
        assert_eq!(key(RequestTool::Other, &other), key(RequestTool::Other, &again));
        assert_eq!(covers(RequestTool::Plan, &run("npm test")), None);
    }
}
