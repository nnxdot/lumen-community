//! AGENTS-36, choosing an agent's program path (AGENTSETUP.md), in a process of its own: the chosen paths are the
//! process's, and the other tests of `agent_setup.rs` must not see them. As there, on the real engine through the
//! client, against stand-ins only: `curl`, `bash`, `npm`, `claude` and `codex` written here as small shell scripts
//! that print what the real ones print and wait as they wait. The engine's search path is the test's own folders, so
//! no real program is ever found, and the "person's home" the installers write into is the test's own folder. Nothing
//! reaches a network. Unix only: the stand-ins are shell scripts (the tables for Windows are tested in `plans.rs`).
#![cfg(unix)]
#![allow(dead_code)]

mod common;

use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use common::*;
use lumen_client::Client;
use lumen_engine::proc::Search;
use lumen_proto::*;

/// The stand-ins' folder, the person's home and the folders an installer puts programs in.
struct Rig {
    bin: PathBuf,
    person: PathBuf,
    _tmp: TempDir,
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A stand-in Claude Code: its version, its sign-in status, its own sign-in (an address, then a prompt for the code
/// the page gives, which must be `GOOD-CODE-123`), its updater, and the probe's `initialize`. Its state is files
/// beside it (`claude.version`, `claude.signed-in`), never the person's.
const CLAUDE: &str = r#"#!/bin/sh
export PATH=/usr/bin:/bin
d=$(cd "$(dirname "$0")" && pwd)
v=$(cat "$d/claude.version" 2>/dev/null || echo 2.1.40)
case "$1" in
  --version) echo "$v (Claude Code)" ;;
  auth)
    case "$2" in
      status) if [ -f "$d/claude.signed-in" ]; then echo '{"loggedIn":true,"authMethod":"claude.ai"}'; else echo '{"loggedIn":false}'; exit 1; fi ;;
      login)
        echo "Opening the sign-in page in your browser..."
        echo "If it didn't open, visit: https://claude.ai/oauth/authorize?code=true&client_id=standin&state=x"
        printf 'Paste code here if prompted > '
        read code
        if [ "$code" = "GOOD-CODE-123" ]; then echo "Login successful."; touch "$d/claude.signed-in"; exit 0; fi
        echo "Invalid code: $code"; exit 1 ;;
    esac ;;
  update) echo "Current version: $v"; echo "Checking for updates..."; sleep 0.2; echo 2.1.41 > "$d/claude.version"; echo "Successfully updated from $v to version 2.1.41" ;;
  -p) read line; echo '{"type":"control_response","response":{"response":{"commands":[],"models":[]}}}' ;;
esac
"#;

/// A stand-in `curl` that prints the stand-in installer for the address it is given. `curl.fail` beside it: a 404.
const CURL: &str = r#"#!/bin/sh
export PATH=/usr/bin:/bin
d=$(cd "$(dirname "$0")" && pwd)
if [ -f "$d/curl.fail" ]; then echo "curl: (22) The requested URL returned error: 404" >&2; exit 22; fi
for a in "$@"; do case "$a" in https://*) url="$a" ;; esac; done
case "$url" in
  https://claude.ai/install.sh) cat "$d/install-claude.sh" ;;
  *) echo "curl: (6) Could not resolve host" >&2; exit 6 ;;
esac
"#;

/// The stand-in installer `curl` gives: it puts a Claude Code in `~/.local/bin` and its files in
/// `~/.local/share/claude`, saying so as it goes. `install.fail`: it fails after putting them in; `install.slow`: it
/// waits (for Stop); `install.nowhere`: it ends well and puts nothing where Lumen looks.
fn installer(bin: &Path) -> String {
    format!(
        r#"export PATH=/usr/bin:/bin
d='{bin}'
echo "Setting up Claude Code..."
mkdir -p "$HOME/.local/bin" "$HOME/.local/share/claude/versions"
echo "Downloading 2.1.40 for linux-x64"
if [ -f "$d/install.nowhere" ]; then echo "Installed to /opt/elsewhere"; exit 0; fi
cp "$d/claude.template" "$HOME/.local/share/claude/versions/2.1.40"
cp "$d/claude.template" "$HOME/.local/bin/claude"
chmod 755 "$HOME/.local/bin/claude"
if [ -f "$d/install.slow" ]; then echo "Verifying"; echo $$ > "$d/install.pid"; sleep 30; fi
if [ -f "$d/install.fail" ]; then echo "Checksum verification failed" >&2; exit 1; fi
echo "Claude Code successfully installed!"
"#,
        bin = bin.display()
    )
}

/// A stand-in `npm`: `install -g [--prefix P] @openai/codex` puts a Codex in P/bin, `uninstall` takes it out.
/// `npm.fail`: EACCES after it put part of it in.
const NPM: &str = r#"#!/bin/sh
export PATH=/usr/bin:/bin
d=$(cd "$(dirname "$0")" && pwd)
cmd="$1"; shift
prefix="$HOME/.npm-global"
while [ $# -gt 0 ]; do case "$1" in -g) ;; --prefix) shift; prefix="$1" ;; *) pkg="$1" ;; esac; shift; done
case "$cmd" in
  install)
    echo "npm warn deprecated something@1.0.0"
    mkdir -p "$prefix/bin"
    cp "$d/codex.template" "$prefix/bin/codex"; chmod 755 "$prefix/bin/codex"
    if [ -f "$d/npm.fail" ]; then echo "npm error code EACCES" >&2; echo "npm error path $prefix/lib/node_modules" >&2; exit 243; fi
    echo "added 1 package in 2s" ;;
  uninstall) rm -f "$prefix/bin/codex"; echo "removed 1 package in 1s" ;;
esac
"#;

const CODEX: &str = r#"#!/bin/sh
case "$1" in --version) echo "codex-cli 0.56.1" ;; login) echo "Not logged in"; exit 1 ;; esac
"#;

impl Rig {
    fn new(tmp: TempDir) -> Rig {
        let bin = tmp.path().join("stand-ins");
        let person = tmp.path().join("person");
        std::fs::create_dir_all(&person).unwrap();
        write(&bin.join("bash"), "#!/bin/sh\nexec /bin/bash \"$@\"\n");
        write(&bin.join("curl"), CURL);
        write(&bin.join("npm"), NPM);
        write(&bin.join("claude.template"), CLAUDE);
        write(&bin.join("codex.template"), CODEX);
        write(&bin.join("install-claude.sh"), &installer(&bin));
        Rig { bin, person, _tmp: tmp }
    }

    /// The search path: the stand-ins, and where their installers put programs.
    fn search(&self) -> Search {
        let dirs = [self.bin.clone(), self.person.join(".local/bin"), self.person.join(".npm-global/bin")];
        Search { path: Some(std::env::join_paths(dirs).unwrap()), instance: None }
    }

    fn mark(&self, name: &str) {
        std::fs::write(self.bin.join(name), "").unwrap();
    }

    /// A Claude Code there already, in the stand-ins' folder.
    fn claude_here(&self) {
        write(&self.bin.join("claude"), CLAUDE);
    }
}

async fn rig(tag: &str, before: impl FnOnce(&Rig)) -> (Rig, Harness) {
    let r = Rig::new(TempDir::new(tag));
    before(&r);
    let (search, person) = (r.search(), r.person.clone());
    let h = Harness::with(move |c| {
        c.search = search;
        c.setup_home = Some(person);
    })
    .await;
    (r, h)
}

/// Waits for the job's event that `f` accepts.
async fn job_until(ev: &mut Events, id: &str, f: impl Fn(&AgentJob) -> bool) -> AgentJob {
    let evs = ev.until(|e| matches!(e, Event::AgentJob(j) if j.job.id == id && f(&j.job))).await;
    match evs.into_iter().last() {
        Some(Event::AgentJob(j)) => j.job,
        _ => unreachable!(),
    }
}

async fn ended(ev: &mut Events, id: &str) -> AgentJob {
    job_until(ev, id, |j| j.state != AgentJobState::Working).await
}

fn agent(snap_or: &[Agent], id: &str) -> Agent {
    snap_or.iter().find(|a| a.id == id).cloned().unwrap_or_else(|| panic!("no agent {id}"))
}

async fn agents_now(c: &Client) -> Vec<Agent> {
    c.call::<Sync>(Empty {}).await.unwrap().agents
}

#[tokio::test]
async fn a_chosen_path_is_where_the_agent_is_found_until_it_is_taken_back() {
    let (r, mut h) = rig("setup-path", |_| {}).await;
    let (c, _, _ev) = h.client().await;
    let elsewhere = r.person.join("tools").join("claude");
    write(&elsewhere, CLAUDE);
    let bad = c
        .call::<AgentPath>(AgentPathParams { agent_id: "claude".into(), path: Some("claude".into()) })
        .await
        .unwrap_err();
    assert!(bad.to_string().contains("full path"), "{bad}");
    assert!(
        c.call::<AgentPath>(AgentPathParams {
            agent_id: "claude".into(),
            path: Some(r.person.join("nothing").display().to_string())
        })
        .await
        .is_err()
    );
    let plan = c
        .call::<AgentPath>(AgentPathParams { agent_id: "claude".into(), path: Some(elsewhere.display().to_string()) })
        .await
        .unwrap();
    assert_eq!(plan.chosen.as_deref(), Some(elsewhere.display().to_string().as_str()));
    assert_eq!(plan.found_at.as_deref(), Some("~/tools/claude"));
    assert!(agent(&agents_now(&c).await, "claude").installed);
    let kept = std::fs::read_to_string(h.home().join("agent-paths.json")).unwrap();
    assert!(kept.contains("tools/claude"), "{kept}");
    let plan = c.call::<AgentPath>(AgentPathParams { agent_id: "claude".into(), path: None }).await.unwrap();
    assert!(plan.chosen.is_none() && plan.found_at.is_none());
    assert!(!agent(&agents_now(&c).await, "claude").installed);
    assert!(!h.home().join("agent-paths.json").exists());
    h.shutdown().await;
}
