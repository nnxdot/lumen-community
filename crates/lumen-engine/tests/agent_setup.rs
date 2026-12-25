//! Installing, updating and signing in agents from inside the app (AGENTSETUP.md), on the real engine through the
//! client, against stand-ins only: `curl`, `bash`, `npm`, `claude` and `codex` written here as small shell scripts
//! that print what the real ones print and wait as they wait. The engine's search path is the test's own folders, so
//! no real program is ever found, and the "person's home" the installers write into is the test's own folder. Nothing
//! reaches a network. Unix only: the stand-ins are shell scripts (the tables for Windows are tested in `plans.rs`).
#![cfg(unix)]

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
  https://astral.sh/uv/install.sh) cat "$d/install-uv.sh" ;;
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

/// The stand-in uv installer: a `uvx` in `~/.local/bin`, and what `UV_NO_MODIFY_PATH` it was given, beside it.
const UV: &str = r#"export PATH=/usr/bin:/bin
echo "downloading uv 0.9.9 x86_64-unknown-linux-gnu"
mkdir -p "$HOME/.local/bin"
printf '#!/bin/sh\necho uvx 0.9.9\n' > "$HOME/.local/bin/uvx"
chmod 755 "$HOME/.local/bin/uvx"
echo "$UV_NO_MODIFY_PATH" > '{bin}/uv.env'
echo "everything's installed!"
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
        write(&bin.join("sh"), "#!/bin/sh\nexec /bin/sh \"$@\"\n");
        write(&bin.join("curl"), CURL);
        write(&bin.join("npm"), NPM);
        write(&bin.join("claude.template"), CLAUDE);
        write(&bin.join("codex.template"), CODEX);
        write(&bin.join("install-claude.sh"), &installer(&bin));
        write(&bin.join("install-uv.sh"), &UV.replace("{bin}", &bin.display().to_string()));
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
async fn an_install_runs_the_vendors_own_line_shows_its_output_and_finds_the_agent() {
    let (r, mut h) = rig("setup-install", |_| {}).await;
    let (c, snap, mut ev) = h.client().await;
    assert!(!agent(&snap.agents, "claude").installed);
    let plan = c.call::<AgentPlanGet>(AgentIdParams { agent_id: "claude".into() }).await.unwrap();
    assert_eq!(plan.install.as_ref().unwrap().commands, ["curl -fsSL https://claude.ai/install.sh | bash"]);
    assert_eq!(plan.site, "https://code.claude.com/docs");
    assert!(plan.found_at.is_none());

    let job = c.call::<AgentInstall>(AgentInstallParams { agent_id: "claude".into(), way: None }).await.unwrap().job;
    assert_eq!(job.state, AgentJobState::Working);
    assert_eq!(job.steps.len(), 2);
    assert_eq!(job.steps[0].command.as_deref(), Some("curl -fsSL https://claude.ai/install.sh | bash"));
    let done = ended(&mut ev, &job.id).await;
    assert_eq!(done.state, AgentJobState::Done, "{done:#?}");
    let out = &done.steps[0].output;
    assert!(out.iter().any(|l| l == "Downloading 2.1.40 for linux-x64"), "{out:?}");
    assert!(out.iter().any(|l| l == "Claude Code successfully installed!"), "{out:?}");
    assert_eq!(done.steps[0].exit_code, Some(0));
    assert_eq!(done.steps[1].state, AgentJobStepState::Done);
    assert_eq!(done.steps[1].output, ["Found at ~/.local/bin/claude"]);
    assert_eq!(done.after.as_deref(), Some("2.1.40"));
    assert!(done.words.as_deref().unwrap().starts_with("Claude Code 2.1.40 is installed on "), "{:?}", done.words);
    assert!(r.person.join(".local/bin/claude").is_file());
    let a = agent(&agents_now(&c).await, "claude");
    assert!(a.installed && a.version.as_deref() == Some("2.1.40"), "{a:?}");
    // Installed already: a second install is refused, and the plan offers none.
    assert!(c.call::<AgentInstall>(AgentInstallParams { agent_id: "claude".into(), way: None }).await.is_err());
    let plan = c.call::<AgentPlanGet>(AgentIdParams { agent_id: "claude".into() }).await.unwrap();
    assert!(plan.install.is_none() && plan.update.is_some());
    assert_eq!(plan.found_at.as_deref(), Some("~/.local/bin/claude"));
    // It is listed for a device that opens the page later.
    let jobs = c.call::<AgentJobs>(Empty {}).await.unwrap().jobs;
    assert!(jobs.iter().any(|j| j.id == job.id && j.state == AgentJobState::Done));
    h.shutdown().await;
}

#[tokio::test]
async fn an_install_that_fails_takes_out_what_it_put_in_and_says_so() {
    let (r, mut h) = rig("setup-fail", |r| r.mark("install.fail")).await;
    let (c, _, mut ev) = h.client().await;
    let job = c.call::<AgentInstall>(AgentInstallParams { agent_id: "claude".into(), way: None }).await.unwrap().job;
    let done = ended(&mut ev, &job.id).await;
    assert_eq!(done.state, AgentJobState::Failed);
    assert_eq!(done.steps[0].state, AgentJobStepState::Failed);
    assert_eq!(done.steps[0].exit_code, Some(1));
    assert!(done.steps[0].output.iter().any(|l| l == "Checksum verification failed"), "{:?}", done.steps[0].output);
    assert_eq!(done.steps[1].state, AgentJobStepState::Skipped);
    assert_eq!(
        done.words.as_deref(),
        Some("The installer stopped with an error (exit code 1). Nothing was left behind.")
    );
    assert!(done.left.is_empty());
    assert!(!r.person.join(".local/bin/claude").exists());
    assert!(!r.person.join(".local/share/claude").exists());
    // What was there before an install is never taken out.
    std::fs::remove_file(r.bin.join("install.fail")).unwrap();
    h.shutdown().await;
}

#[tokio::test]
async fn a_download_that_fails_is_a_failure_and_what_was_there_before_stays() {
    let (r, mut h) = rig("setup-404", |r| {
        r.mark("curl.fail");
        std::fs::create_dir_all(r.person.join(".local/share/claude")).unwrap();
        std::fs::write(r.person.join(".local/share/claude/keep"), "mine").unwrap();
    })
    .await;
    let (c, _, mut ev) = h.client().await;
    let job = c.call::<AgentInstall>(AgentInstallParams { agent_id: "claude".into(), way: None }).await.unwrap().job;
    let done = ended(&mut ev, &job.id).await;
    assert_eq!(done.state, AgentJobState::Failed);
    assert!(done.steps[0].output.iter().any(|l| l.contains("returned error: 404")), "{:?}", done.steps[0].output);
    assert_eq!(
        done.words.as_deref(),
        Some("The installer stopped with an error (exit code 22). Nothing was left behind.")
    );
    assert_eq!(std::fs::read_to_string(r.person.join(".local/share/claude/keep")).unwrap(), "mine");
    h.shutdown().await;
}

#[tokio::test]
async fn stop_ends_the_installer_and_takes_out_what_it_put_in() {
    let (r, mut h) = rig("setup-stop", |r| r.mark("install.slow")).await;
    let (c, _, mut ev) = h.client().await;
    let job = c.call::<AgentInstall>(AgentInstallParams { agent_id: "claude".into(), way: None }).await.unwrap().job;
    job_until(&mut ev, &job.id, |j| j.steps[0].output.iter().any(|l| l == "Verifying")).await;
    let pid: u64 = std::fs::read_to_string(r.bin.join("install.pid")).unwrap().trim().parse().unwrap();
    assert!(alive(pid));
    c.call::<AgentStop>(IdParams { id: job.id.clone() }).await.unwrap();
    let done = ended(&mut ev, &job.id).await;
    assert_eq!(done.state, AgentJobState::Stopped);
    assert_eq!(done.words.as_deref(), Some("Stopped. Nothing was left behind."));
    until_gone(&[pid]).await;
    assert!(!r.person.join(".local/bin/claude").exists());
    h.shutdown().await;
}

#[tokio::test]
async fn an_installer_that_puts_it_nowhere_lumen_looks_says_so() {
    let (_r, mut h) = rig("setup-nowhere", |r| r.mark("install.nowhere")).await;
    let (c, _, mut ev) = h.client().await;
    let job = c.call::<AgentInstall>(AgentInstallParams { agent_id: "claude".into(), way: None }).await.unwrap().job;
    let done = ended(&mut ev, &job.id).await;
    assert_eq!(done.state, AgentJobState::Failed);
    assert_eq!(done.steps[0].state, AgentJobStepState::Done);
    assert_eq!(done.steps[1].state, AgentJobStepState::Failed);
    assert!(done.words.as_deref().unwrap().contains("can't find Claude Code"), "{:?}", done.words);
    assert!(done.words.as_deref().unwrap().contains("choose its program's path"));
    h.shutdown().await;
}

#[tokio::test]
async fn codex_installs_with_npm_and_a_failed_npm_install_is_taken_out_with_npm() {
    let (r, mut h) = rig("setup-npm", |r| r.mark("npm.fail")).await;
    let (c, _, mut ev) = h.client().await;
    let plan = c.call::<AgentPlanGet>(AgentIdParams { agent_id: "codex".into() }).await.unwrap();
    let line = &plan.install.as_ref().unwrap().commands[0];
    assert!(line.starts_with("npm install -g") && line.ends_with("@openai/codex"), "{line}");
    let job = c.call::<AgentInstall>(AgentInstallParams { agent_id: "codex".into(), way: None }).await.unwrap().job;
    let done = ended(&mut ev, &job.id).await;
    assert_eq!(done.state, AgentJobState::Failed, "{done:#?}");
    assert_eq!(done.steps[0].exit_code, Some(243));
    let undo = done.steps.iter().find(|s| s.id == "undo").expect("an undo step");
    assert_eq!(undo.state, AgentJobStepState::Done);
    assert!(undo.command.as_deref().unwrap().starts_with("npm uninstall -g"));
    assert!(!r.person.join(".npm-global/bin/codex").exists());

    std::fs::remove_file(r.bin.join("npm.fail")).unwrap();
    let job = c.call::<AgentInstall>(AgentInstallParams { agent_id: "codex".into(), way: None }).await.unwrap().job;
    let done = ended(&mut ev, &job.id).await;
    assert_eq!(done.state, AgentJobState::Done, "{done:#?}");
    assert!(done.steps[0].output.iter().any(|l| l == "added 1 package in 2s"));
    assert!(r.person.join(".npm-global/bin/codex").is_file());
    h.shutdown().await;
}

#[tokio::test]
async fn a_sign_in_shows_its_address_takes_the_pasted_code_and_never_shows_it_back() {
    let (r, mut h) = rig("setup-signin", |r| r.claude_here()).await;
    let (c, _, mut ev) = h.client_for("claude").await;
    // The probe found it signed out.
    let a = loop {
        let a = agent(&agents_now(&c).await, "claude");
        if a.problem.is_some() {
            break a;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    };
    assert_eq!(a.problem, Some(AgentProblem::NotSignedIn));
    let plan = c.call::<AgentPlanGet>(AgentIdParams { agent_id: "claude".into() }).await.unwrap();
    assert_eq!(plan.sign_in.iter().map(|w| w.id.as_str()).collect::<Vec<_>>(), ["plan", "console"]);

    let job = c.call::<AgentSignIn>(AgentSignInParams { agent_id: "claude".into(), way: None }).await.unwrap().job;
    assert_eq!(job.way.as_deref(), Some("plan"));
    assert_eq!(job.steps[0].command.as_deref(), Some("claude auth login --claudeai"));
    let asked = job_until(&mut ev, &job.id, |j| j.asks.is_some() && j.link.is_some()).await;
    assert_eq!(asked.link.as_deref(), Some("https://claude.ai/oauth/authorize?code=true&client_id=standin&state=x"));
    assert_eq!(asked.asks.as_deref(), Some("Paste code here if prompted"));
    // Only one line at a time, and nothing else.
    assert!(c.call::<AgentInput>(AgentInputParams { id: job.id.clone(), text: "a\nb".into() }).await.is_err());
    c.call::<AgentInput>(AgentInputParams { id: job.id.clone(), text: "GOOD-CODE-123".into() }).await.unwrap();
    let done = ended(&mut ev, &job.id).await;
    assert_eq!(done.state, AgentJobState::Done, "{done:#?}");
    assert!(done.words.as_deref().unwrap().starts_with("Signed in to Claude Code on "));
    assert!(done.asks.is_none());
    let text = serde_json::to_string(&done).unwrap();
    assert!(!text.contains("GOOD-CODE-123"), "the code is never shown back: {text}");
    assert!(done.steps[0].output.iter().any(|l| l == "Login successful."));
    assert!(r.bin.join("claude.signed-in").exists());
    let a = agent(&agents_now(&c).await, "claude");
    assert_eq!(a.problem, None);
    assert_eq!(a.sign_in, None);
    // Nothing of it was written to the engine's data folder.
    let mut found = vec![];
    for e in walk(&h.home()) {
        if std::fs::read(&e).is_ok_and(|b| b.windows(13).any(|w| w == b"GOOD-CODE-123")) {
            found.push(e);
        }
    }
    assert!(found.is_empty(), "{found:?}");
    h.shutdown().await;
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { out.extend(walk(&p)) } else { out.push(p) }
    }
    out
}

#[tokio::test]
async fn a_wrong_code_fails_in_the_agents_own_words_and_a_sign_in_can_be_stopped() {
    let (_r, mut h) = rig("setup-signin-bad", |r| r.claude_here()).await;
    let (c, _, mut ev) = h.client_for("claude").await;
    let job = c
        .call::<AgentSignIn>(AgentSignInParams { agent_id: "claude".into(), way: Some("console".into()) })
        .await
        .unwrap()
        .job;
    assert_eq!(job.steps[0].command.as_deref(), Some("claude auth login --console"));
    job_until(&mut ev, &job.id, |j| j.asks.is_some()).await;
    c.call::<AgentInput>(AgentInputParams { id: job.id.clone(), text: "nope-wrong".into() }).await.unwrap();
    let done = ended(&mut ev, &job.id).await;
    assert_eq!(done.state, AgentJobState::Failed);
    assert_eq!(done.words.as_deref(), Some("The sign-in stopped with an error (exit code 1)."));
    assert!(done.steps[0].output.iter().any(|l| l == "Invalid code: ••••"), "{:?}", done.steps[0].output);

    let job = c.call::<AgentSignIn>(AgentSignInParams { agent_id: "claude".into(), way: None }).await.unwrap().job;
    job_until(&mut ev, &job.id, |j| j.asks.is_some()).await;
    // One job per agent at a time.
    assert!(c.call::<AgentSignIn>(AgentSignInParams { agent_id: "claude".into(), way: None }).await.is_err());
    c.call::<AgentStop>(IdParams { id: job.id.clone() }).await.unwrap();
    let done = ended(&mut ev, &job.id).await;
    assert_eq!(done.state, AgentJobState::Stopped);
    assert!(c.call::<AgentInput>(AgentInputParams { id: job.id.clone(), text: "late".into() }).await.is_err());
    h.shutdown().await;
}

#[tokio::test]
async fn an_update_runs_the_agents_own_updater_and_says_what_changed() {
    let (_r, mut h) = rig("setup-update", |r| r.claude_here()).await;
    let (c, _, mut ev) = h.client_for("claude").await;
    let job = c.call::<AgentUpdate>(AgentIdParams { agent_id: "claude".into() }).await.unwrap().job;
    assert_eq!(job.before.as_deref(), Some("2.1.40"));
    assert_eq!(job.steps[0].command.as_deref(), Some("claude update"));
    let done = ended(&mut ev, &job.id).await;
    assert_eq!(done.state, AgentJobState::Done, "{done:#?}");
    assert_eq!(done.words.as_deref(), Some("Updated Claude Code from 2.1.40 to 2.1.41."));
    assert!(done.steps[0].output.iter().any(|l| l.starts_with("Successfully updated")));
    let job = c.call::<AgentUpdate>(AgentIdParams { agent_id: "claude".into() }).await.unwrap().job;
    let done = ended(&mut ev, &job.id).await;
    assert_eq!(done.words.as_deref(), Some("Claude Code was up to date already (2.1.41)."));
    assert!(c.call::<AgentUpdate>(AgentIdParams { agent_id: "codex".into() }).await.is_err(), "not installed");
    h.shutdown().await;
}

#[tokio::test]
async fn opencode_and_antigravity_say_why_lumen_cant_sign_them_in() {
    let (_r, mut h) = rig("setup-notes", |_| {}).await;
    let (c, _, _ev) = h.client().await;
    for id in ["opencode", "antigravity"] {
        let plan = c.call::<AgentPlanGet>(AgentIdParams { agent_id: id.into() }).await.unwrap();
        assert!(plan.sign_in.is_empty(), "{id}");
        assert!(plan.sign_in_note.as_deref().unwrap().contains("in a terminal on "), "{id}");
    }
    assert!(c.call::<AgentPlanGet>(AgentIdParams { agent_id: "fake".into() }).await.is_err());
    assert!(c.call::<AgentPlanGet>(AgentIdParams { agent_id: "nobody".into() }).await.is_err());
    h.shutdown().await;
}

/// AGENTS-06: a reply refused because the agent's sign-in stopped working marks when, for every device to say so;
/// it goes once the agent works again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reply_refused_for_its_sign_in_marks_when_it_stopped_working() {
    let tmp = TempDir::new("setup-signedout");
    let dir = tmp.path().join("agents bin");
    std::fs::create_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_lumen-standin-cli"), dir.join("cursor-agent")).unwrap();
    std::fs::write(dir.join("cursor-agent.state.json"), r#"{"signedIn": true}"#).unwrap();
    let mut h = Harness::with_agents(&StandIn { dir: dir.clone() }, tmp).await;
    let (c, _, mut ev) = h.client_for("cursor").await;
    // The probe has looked: it is signed in, with no warning.
    let cur = loop {
        let a = agent(&agents_now(&c).await, "cursor");
        if !a.models.is_empty() {
            break a;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    };
    assert_eq!((cur.problem, cur.signed_out_at), (None, None));
    let mut p = create(None, Access::Auto, "signedout");
    p.agent_id = "cursor".into();
    let tid = c.create_thread(p).await.unwrap();
    ev.until_run_ends(&tid).await;
    let cur = agent(&agents_now(&c).await, "cursor");
    assert_eq!(cur.problem, Some(AgentProblem::NotSignedIn));
    let at = cur.signed_out_at.expect("when its sign-in stopped working");
    // A refresh keeps it.
    c.call::<AgentsRefresh>(Empty {}).await.unwrap();
    ev.until(|e| matches!(e, Event::Agents(_))).await;
    assert_eq!(agent(&agents_now(&c).await, "cursor").signed_out_at, Some(at));
    h.shutdown().await;
}

/// AGENTS-29: an ACP agent started with `uvx` where uv is missing gets uv, by Astral's own installer, which is told to
/// leave the person's shell files alone; one started with anything else is said to install its own way.
#[tokio::test]
async fn an_acp_agent_started_with_uvx_gets_uv() {
    let r = Rig::new(TempDir::new("setup-uv"));
    let (search, person) = (r.search(), r.person.clone());
    let mut h = Harness::with(move |c| {
        c.search = search;
        c.setup_home = Some(person);
        std::fs::create_dir_all(&c.home).unwrap();
        std::fs::write(
            c.home.join("acp-agents.json"),
            r#"[{"id":"gem","name":"Gemini CLI","command":"uvx","arguments":["gemini-acp"]},{"id":"goose","name":"Goose","command":"goose","arguments":["acp"]}]"#,
        )
        .unwrap();
    })
    .await;
    let (c, snap, mut ev) = h.client().await;
    assert!(!agent(&snap.agents, "acp:gem").installed);
    let plan = c.call::<AgentPlanGet>(AgentIdParams { agent_id: "acp:gem".into() }).await.unwrap();
    assert_eq!(plan.install.as_ref().unwrap().commands, ["curl -LsSf https://astral.sh/uv/install.sh | sh"]);
    assert_eq!(plan.site, "https://docs.astral.sh/uv/");
    assert!(plan.sign_in.is_empty() && plan.sign_in_note.is_some());
    let goose = c.call::<AgentPlanGet>(AgentIdParams { agent_id: "acp:goose".into() }).await.unwrap();
    assert!(
        goose.install.is_none() && goose.install_note.as_deref().unwrap().contains("starts with goose"),
        "{goose:?}"
    );
    assert!(c.call::<AgentInstall>(AgentInstallParams { agent_id: "acp:goose".into(), way: None }).await.is_err());

    let job = c.call::<AgentInstall>(AgentInstallParams { agent_id: "acp:gem".into(), way: None }).await.unwrap().job;
    assert_eq!(job.steps[0].title, "Download and run uv's installer");
    let done = ended(&mut ev, &job.id).await;
    assert_eq!(done.state, AgentJobState::Done, "{done:#?}");
    assert!(done.words.as_deref().unwrap().starts_with("uv is installed on "), "{:?}", done.words);
    assert_eq!(std::fs::read_to_string(r.bin.join("uv.env")).unwrap().trim(), "1");
    assert!(agent(&agents_now(&c).await, "acp:gem").installed);
    h.shutdown().await;
}
