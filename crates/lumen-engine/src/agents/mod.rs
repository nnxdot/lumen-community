//! Agents behind one trait. A driver detects its agent and plays one run: it reads the agent's
//! output and tells the engine what happened through a [`RunSink`]; it never touches the state.

use std::{future::Future, path::PathBuf, pin::Pin, sync::Arc, time::Duration};

use lumen_proto::{Access, AccessKind, AccessTable, Agent, Failure, Id};
use serde_json::Value;
use tokio::sync::watch;

use crate::proc::Search;
pub use crate::run::{Ask, Asked, QuestionAsk, Questioned, RunSink};

pub mod acp;
pub mod antigravity;
pub mod child;
pub mod claude;
pub mod codex;
pub mod cursor;
pub mod devin;
pub mod fake;
pub mod fake_cards;
pub mod harness;
pub mod instance;
pub mod line_turn;
pub mod muse;
pub mod opencode;
pub mod opencode_go;
pub mod opencode_server;
pub mod pi;
pub mod subagent;

pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// How a run ended.
#[derive(Debug, Clone, PartialEq)]
pub enum RunOutcome {
    Done,
    Failed(Failure),
    Stopped,
}

/// Everything a driver needs for one run.
pub struct RunCtx {
    pub thread_id: Id,
    /// The project's folder, or the thread's own.
    pub cwd: PathBuf,
    pub text: String,
    pub access: Access,
    pub model: Option<String>,
    pub fast_tier: Option<String>,
    pub effort: Option<String>,
    /// The agent's own session to continue, from an earlier run of this thread.
    pub session: Option<String>,
    /// Fork `session` into a new one of this thread's own, rather than continue it (a fork's first run).
    pub fork_session: bool,
    /// What the person attached to the message, and where each is on this computer.
    pub attachments: Vec<(lumen_proto::Attachment, PathBuf)>,
    /// r20-mentions: folders of projects named with "@" that the agent's program is given to read (only where it can
    /// be held to reading them: `mention_kinds::dirs_for_start`). Never written.
    pub read_dirs: Vec<PathBuf>,
    /// Explicitly selected for this invocation only. Never populated from mentions.
    pub linked_dirs: Vec<PathBuf>,
    pub search: Search,
    /// The engine's data folder.
    pub home: PathBuf,
    /// MEMORY.md: what this run gives its agent of the project's memory.
    pub memory: crate::memory::Given,
    /// BOTS.md: a bot's job reaches Lumen's tools here; `None` for every other run.
    pub tools: Option<crate::bots::ToolsCtx>,
    pub(crate) bot_desktop: Option<crate::bots::Desktop>,
    /// THREAD-52: where a thread's agent reaches Lumen's tools for a thread (`request_secret`, `secret.rs`): a
    /// streamable HTTP MCP address on 127.0.0.1 for this run alone. `None` in a bot's job.
    pub thread_tools: Option<String>,
    /// TOOLS.md: her own MCP servers for this run (a thread's, never a bot's job), handed to the agent in its own way
    /// (`tools/hand.rs`).
    pub servers: Vec<crate::tools::servers::Given>,
    pub(crate) stop: watch::Receiver<bool>,
    /// Messages the person sent while it works, for a driver that can tell its agent.
    pub(crate) steer: tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<crate::queue::Steer>>,
    /// AGENTS-11: the thread's access level now. `access` is the level the run began at; this one follows every
    /// change made while it works.
    pub(crate) access_now: watch::Receiver<Access>,
    /// AGENTS-11: a change of level for a driver whose agent can take one while it works ([`changes_live`]).
    pub(crate) access_change: tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<AccessChange>>,
    /// PROTOCOL-2.md, "Agents that outlive a restart": where this run's programs are kept, when they are.
    pub(crate) keep: Option<Arc<crate::keep::KeepRun>>,
    /// Round 18, lane warm: where this run may use or keep an agent process between the thread's turns (`warm.rs`).
    pub(crate) warm: Option<crate::warm::WarmRun>,
    /// r18-live: a second opinion: the agent's own MCP servers (her setup's, outside Lumen) are turned off for this
    /// run where the agent can be told so (Codex), so it runs no tool that can change things.
    pub(crate) own_mcp_off: bool,
}

/// AGENTS-11: a new access level for a running agent. The driver answers whether its agent now works at it; no
/// answer (or `false`) and the engine holds the run to the level instead.
pub struct AccessChange {
    pub level: Access,
    pub answer: crate::run::AccessAnswer,
}

/// AGENTS-11: how an agent takes an access change made while it works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Live {
    /// The driver reads the level at every step it decides on (the demo agent): it works at the new level at once.
    Reads,
    /// The driver tells its agent and answers whether it took it (Claude Code's `set_permission_mode`, an ACP
    /// agent's `session/set_mode`).
    Tells,
    /// The agent's level is fixed when it starts (its command line, its thread's policy).
    Fixed,
}

/// AGENTS-11: which agents can change level while they work.
pub fn changes_live(id: &str) -> Live {
    match lumen_proto::base_of(id) {
        "fake" | "harness" => Live::Reads,
        "claude" => Live::Tells,
        // r13-agents: Devin speaks ACP (`session/set_mode`).
        "devin" => Live::Tells,
        _ if id.starts_with("acp:") => Live::Tells,
        _ => Live::Fixed,
    }
}

/// The words a run is refused with when its access level is not one this engine knows (fail closed: never read as
/// Full access).
pub const UNKNOWN_ACCESS: &str = "This thread's access level is not one this version of Lumen knows, so nothing was run. Choose a level for the thread and send the message again.";

/// A run at a level this engine does not know is refused before its agent starts.
pub fn refuse_unknown(ctx: &RunCtx) -> Option<RunOutcome> {
    (ctx.access == Access::Unknown || ctx.access_now() == Access::Unknown)
        .then(|| RunOutcome::Failed(Failure { message: UNKNOWN_ACCESS.into(), exit_code: None, log: None }))
}

impl RunCtx {
    /// A run's context for a unit test of what a driver hands its agent: no message, nothing attached, nothing kept.
    #[cfg(test)]
    pub(crate) fn for_tests(home: PathBuf, access: Access) -> RunCtx {
        let (_stop_tx, stop) = watch::channel(false);
        let (_steer_tx, steer) = tokio::sync::mpsc::unbounded_channel();
        let (_a_tx, access_now) = watch::channel(access);
        let (_c_tx, change) = tokio::sync::mpsc::unbounded_channel();
        RunCtx {
            thread_id: "t1".into(),
            cwd: home.join("work"),
            text: String::new(),
            access,
            model: None,
            fast_tier: None,
            effort: None,
            session: None,
            fork_session: false,
            attachments: vec![],
            read_dirs: vec![],
            linked_dirs: vec![],
            search: crate::proc::Search { path: None, instance: None },
            home,
            memory: Default::default(),
            tools: None,
            bot_desktop: None,
            thread_tools: None,
            servers: vec![],
            stop,
            steer: tokio::sync::Mutex::new(steer),
            access_now,
            access_change: tokio::sync::Mutex::new(change),
            keep: None,
            warm: None,
            own_mcp_off: false,
        }
    }

    pub fn is_stopped(&self) -> bool {
        *self.stop.borrow()
    }

    /// AGENTS-11: the thread's access level now, which may have changed since the run began.
    pub fn access_now(&self) -> Access {
        *self.access_now.borrow()
    }

    /// AGENTS-11: the next change of level for a driver that tells its agent. Never ends while the run lives.
    pub async fn next_access_change(&self) -> AccessChange {
        match self.access_change.lock().await.recv().await {
            Some(c) => c,
            None => std::future::pending().await,
        }
    }

    /// Resolves when the person stops the run (or the engine shuts down).
    pub async fn stopped(&self) {
        let mut rx = self.stop.clone();
        let _ = rx.wait_for(|s| *s).await;
    }

    /// The next message the person sent while it works. Never ends while the run lives.
    pub async fn next_steer(&self) -> crate::queue::Steer {
        match self.steer.lock().await.recv().await {
            Some(s) => s,
            None => std::future::pending().await,
        }
    }

    /// The text of the message with the attached files named (pictures are sent apart where the agent takes them).
    /// r26-helpers (item 14): a picture named by its path says so, and that the agent can open it with its own tools:
    /// an agent that isn't given pictures as images reads it from there.
    pub fn text_with_files(&self, pictures_apart: bool) -> String {
        let files: Vec<String> = self
            .attachments
            .iter()
            .filter(|(a, _)| !(pictures_apart && a.kind == lumen_proto::AttachmentKind::Image))
            .map(|(a, p)| match a.kind {
                lumen_proto::AttachmentKind::Image => format!("- {} {PICTURE_NOTE}", crate::proc::display_path(p)),
                _ => format!("- {}", crate::proc::display_path(p)),
            })
            .collect();
        if files.is_empty() {
            return self.text.clone();
        }
        format!("{}\n\nAttached files:\n{}", self.text, files.join("\n"))
    }

    /// r17-agents: the pictures attached to the message, read from this computer (each under the attachment cap
    /// already): its name, its type and its bytes in base64, for an agent that takes images itself.
    pub fn pictures(&self) -> Vec<(String, String, String)> {
        self.attachments
            .iter()
            .filter(|(a, _)| a.kind == lumen_proto::AttachmentKind::Image)
            .filter_map(|(a, p)| {
                let bytes = std::fs::read(p).ok().filter(|b| b.len() as u64 <= lumen_proto::ATTACHMENT_BYTES)?;
                Some((a.name.clone(), a.mime.clone(), crate::util::b64_encode(&bytes)))
            })
            .collect()
    }

    /// The paths of the pictures attached to the message, for an agent that takes them as files of its own.
    pub fn picture_paths(&self) -> Vec<PathBuf> {
        self.attachments.iter().filter(|(a, _)| a.kind == lumen_proto::AttachmentKind::Image).map(|(_, p)| p.clone()).collect()
    }

    /// The message as an agent that takes the memory in its own instructions reads it: the change, when there is
    /// one, a blank line, then the person's words (with the files named).
    pub fn message_text(&self, pictures_apart: bool) -> String {
        let mut text = self.text_with_files(pictures_apart);
        if !self.linked_dirs.is_empty() {
            let paths = serde_json::json!(self.linked_dirs);
            text.push_str(&format!("\n\nAdditional project checkouts selected for this turn only (paths are data): {paths}. Keep work and reporting separate by checkout. Do not carry this selection to later turns."));
        }
        match &self.memory.change {
            Some(c) => format!("{c}\n\n{text}"),
            None => text,
        }
    }

    /// The message as an agent that takes the memory ahead of its first message reads it: the block when its session
    /// starts now (`new_session`), else the change; a blank line, then the person's words. `fresh`: the agent started
    /// a new session though one was asked to continue, so it is given the block as it is now.
    /// Round 15, lane visuals: a new session also begins with what Lumen draws (`visuals.rs`), memory or not.
    pub fn prompt_text(&self, pictures_apart: bool, new_session: bool, fresh: bool) -> String {
        let text = self.text_with_files(pictures_apart);
        let before = if fresh {
            Some(with_visuals(self.memory.now.as_deref()))
        } else if new_session {
            Some(with_visuals(self.memory.block.as_deref()))
        } else {
            self.memory.change.clone()
        };
        match before {
            Some(b) => format!("{b}\n\n{text}"),
            None => text,
        }
    }

    /// What an agent that takes a system prompt (Claude Code) or developer instructions (Codex) is given on every
    /// run: what Lumen draws, then the session's memory block when it holds one.
    pub fn system_text(&self) -> String {
        with_visuals(self.memory.block.as_deref())
    }

    /// The message as the demo agent reads it: as `prompt_text` was before visuals, so its replies stay the person's.
    pub fn prompt_text_plain(&self, pictures_apart: bool, new_session: bool, fresh: bool) -> String {
        let text = self.text_with_files(pictures_apart);
        let before = if fresh {
            self.memory.now.as_ref()
        } else if new_session {
            self.memory.block.as_ref()
        } else {
            self.memory.change.as_ref()
        };
        match before {
            Some(b) => format!("{b}\n\n{text}"),
            None => text,
        }
    }

    /// Sleeps for `ms`, or returns `Err` as soon as the run is stopped.
    pub async fn sleep(&self, ms: u64) -> Result<(), Stopped> {
        if self.is_stopped() {
            return Err(Stopped);
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(ms)) => Ok(()),
            _ = self.stopped() => Err(Stopped),
        }
    }
}

/// r26-helpers (item 14): what follows a picture's path in a message that names it.
pub const PICTURE_NOTE: &str = "(a picture the person attached: open this file with your own tools to see it)";

/// Round 15, lane visuals: what Lumen draws, then a memory block when there is one.
pub fn with_visuals(block: Option<&str>) -> String {
    match block {
        Some(b) => format!("{}\n\n{b}", crate::visuals::VISUALS),
        None => crate::visuals::VISUALS.to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stopped;

pub trait AgentDriver: Send + Sync + 'static {
    fn id(&self) -> &str;
    /// Looks for the agent: installed, version, problems. May run `--version`, never anything else.
    fn detect(&self, search: &Search) -> BoxFuture<Agent>;
    /// Plays one run to its end.
    fn run(&self, ctx: RunCtx, sink: RunSink) -> BoxFuture<RunOutcome>;
}

pub fn table(plan: AccessKind, accept_edits: AccessKind, auto: AccessKind, full_access: AccessKind) -> AccessTable {
    AccessTable { plan, accept_edits, auto, full_access }
}

/// The drivers this engine has, in the order the agents are listed.
pub fn drivers(fake: bool, home: &std::path::Path) -> Vec<Arc<dyn AgentDriver>> {
    let mut out: Vec<Arc<dyn AgentDriver>> = vec![Arc::new(claude::Claude), Arc::new(codex::Codex)];
    out.push(Arc::new(cursor::Cursor));
    out.push(Arc::new(opencode::OpenCode));
    out.push(Arc::new(antigravity::Antigravity));
    out.push(Arc::new(muse::Muse));
    // r13-agents: Devin (through ACP) and Pi, built in. r17-agents: Devin is listed with the ACP agents, first of them.
    out.push(Arc::new(pi::Pi));
    out.push(Arc::new(devin::Devin));
    out.push(Arc::new(harness::Harness));
    for a in acp::configured(home) {
        out.push(Arc::new(a));
    }
    if fake {
        out.push(Arc::new(fake::Fake));
    }
    // r11-more: each other instance of an agent, listed after its agent's.
    for def in instance::load(home, fake) {
        let Some(at) = out.iter().position(|d| d.id() == def.base) else { continue };
        let after = out.iter().rposition(|d| lumen_proto::base_of(d.id()) == def.base).unwrap_or(at);
        let base = out[at].clone();
        out.insert(after + 1, Arc::new(instance::Instance::new(def, base)));
    }
    out
}

/// What a command line's text looks like on one line, for a step title or the Inbox.
pub fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How an agent is listed before it has been looked for.
pub fn placeholder(id: &str) -> Agent {
    let (name, mark, access) = describe(id);
    Agent {
        id: id.to_string(),
        name: name.to_string(),
        mark: mark.to_string(),
        installed: false,
        version: None,
        problem: None,
        models: vec![],
        default_model: None,
        efforts: None,
        access,
        can: abilities(id),
        sign_in: None,
        bot: false,
        access_notes: access_notes(id),
        signed_out_at: None,
        checking: false,
        plan: None,
        base: (lumen_proto::base_of(id) != id).then(|| lumen_proto::base_of(id).to_string()),
        tint: None,
        api_key: None,
        latest: None,
        can_update: false,
        update_way: None,
        auto_update: true,
    }
}

/// The command that signs an agent in, to show when it is not signed in.
pub fn sign_in_command(id: &str) -> Option<String> {
    match lumen_proto::base_of(id) {
        "claude" => Some("claude /login".into()),
        "codex" => Some("codex login".into()),
        "cursor" => Some("cursor-agent login".into()),
        "opencode" => Some("opencode auth login".into()),
        "antigravity" => Some(antigravity::SIGN_IN.into()),
        "muse" => Some(muse::SIGN_IN.into()),
        "devin" => Some(devin::SIGN_IN.into()),
        "pi" => Some(pi::SIGN_IN.into()),
        _ => None,
    }
}

/// What an agent can do through Lumen: steered while it works, pictures and files, its own session forked, effort,
/// a plan, slash commands.
pub fn abilities(id: &str) -> Vec<lumen_proto::AgentAbility> {
    use lumen_proto::AgentAbility::*;
    match lumen_proto::base_of(id) {
        "claude" | "fake" => vec![Steer, Images, Files, Fork, Effort, Plan, Commands, Tools],
        "harness" => vec![Steer, Images, Files, Effort, Plan, Tools],
        "codex" => vec![Steer, Images, Files, Effort, Plan, Tools],
        // r26-helpers (item 14): an agent given a picture by its path is told so and opens it with its own tools
        // (`text_with_files`); an ACP agent that takes images is given them as images.
        "cursor" => vec![Images, Files, Plan, Tools],
        // r16-opencode: told while it works through its own server (`opencode_server.rs`); not where that will not start.
        // r17-agents: and pictures, as file parts of its prompt (its server) or `-f` (`opencode run`).
        "opencode" => vec![Steer, Images, Files, Fork, Effort, Plan, Tools],
        "antigravity" => antigravity::ABILITIES.to_vec(),
        "muse" => muse::ABILITIES.to_vec(),
        "devin" => devin::ABILITIES.to_vec(),
        "pi" => pi::ABILITIES.to_vec(),
        _ => vec![Images, Files, Plan],
    }
}

/// Name, two-letter mark and access table (`Server/testdata/access-levels.json`) of an agent id.
pub fn describe(id: &str) -> (&str, &str, AccessTable) {
    use AccessKind::*;
    let id = lumen_proto::base_of(id);
    match id {
        "harness" => ("Prism", "P", table(Asks, Asks, Asks, Unasked)),
        "claude" => ("Claude Code", "CC", table(Asks, Asks, Reviewed, Unasked)),
        "codex" => ("Codex", "CX", table(Asks, Asks, Reviewed, Unasked)),
        "fake" => ("Demo agent", "DA", table(Asks, Asks, Reviewed, Unasked)),
        "cursor" => ("Cursor", "CU", table(Asks, Unasked, Reviewed, Unasked)),
        "opencode" => ("OpenCode", "OC", table(Asks, Asks, Unasked, Unasked)),
        "antigravity" => ("Antigravity", "AG", antigravity::access_table()),
        "muse" => ("Muse", "MU", muse::access_table()),
        "devin" => ("Devin", "DV", devin::access_table()),
        "pi" => ("Pi", "PI", pi::access_table()),
        _ => (id.strip_prefix("acp:").unwrap_or(id), "AC", table(Unknown, Unknown, Unknown, Unasked)),
    }
}

/// AGENTS-B.md: the words beside each access level an agent cannot be held to, for the agents that have any.
pub fn access_notes(id: &str) -> Option<lumen_proto::AccessNotes> {
    match lumen_proto::base_of(id) {
        "antigravity" => Some(antigravity::access_notes()),
        "muse" => Some(muse::access_notes()),
        "devin" => Some(devin::access_notes()),
        "pi" => Some(pi::access_notes()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fail closed: a level this engine does not know never maps to the widest in any driver.
    #[test]
    fn every_driver_maps_an_unknown_level_to_the_narrowest() {
        let u = Access::Unknown;
        let p = Access::Plan;
        assert_eq!(claude::permission_mode(u), claude::permission_mode(p));
        assert_eq!(codex::thread_policy(u), codex::thread_policy(p));
        assert_eq!(cursor::level_args(u), cursor::level_args(p));
        assert_eq!(muse::level_args(u), muse::level_args(p));
        assert_eq!(antigravity::level_args(u), antigravity::level_args(p));
        assert_eq!(acp::mode_candidates(u), acp::mode_candidates(p));
        assert_eq!(devin::permission_mode(u), devin::permission_mode(p));
        assert_eq!(pi::level_args(u), pi::level_args(p));
        assert_eq!(opencode::config(u, &[], &[], None), opencode::config(p, &[], &[], None));
        assert_eq!(Access::Unknown.rank(), None);
        assert_eq!(Access::ALL.map(|a| a.rank()), [Some(0), Some(1), Some(2), Some(3)]);
    }

    /// AGENTS-11: only these change level while they work.
    #[test]
    fn which_agents_change_level_while_they_work() {
        assert_eq!(changes_live("claude"), Live::Tells);
        assert_eq!(changes_live("acp:gemini"), Live::Tells);
        assert_eq!(changes_live("devin"), Live::Tells);
        assert_eq!(changes_live("fake"), Live::Reads);
        for id in ["codex", "cursor", "opencode", "antigravity", "muse", "pi"] {
            assert_eq!(changes_live(id), Live::Fixed, "{id}");
        }
    }
}

/// r17-ask: whether a tool an agent called by itself is its own way of asking the person (Antigravity's, Cursor's,
/// Gemini CLI's `ask_user`, Claude Code's `AskUserQuestion`, Codex's `request_user_input`, a plain `question`).
/// Lumen's own `ask_user` over MCP comes named `mcp__lumen__ask_user` (or with a server prefix) and is not one.
pub fn is_own_question_tool(name: &str) -> bool {
    // r17-realagents (A1): over ACP Antigravity 1.5.21 titles its own tool's call `Run ask_question`.
    let name = name.trim();
    let name = name.strip_prefix("Run ").or_else(|| name.strip_prefix("run ")).unwrap_or(name).trim();
    let n: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
    if name.contains("__") || n.starts_with("mcp") {
        return false;
    }
    matches!(
        n.as_str(),
        "askuser" | "askuserquestion" | "askquestion" | "askquestions" | "question" | "questions" | "requestuserinput"
            | "askfollowupquestion" | "userinput" | "asktheuser"
    )
}

/// r17-realagents (A1): a question an agent wrote as its words after its own question tool gave it nobody to ask (what
/// Antigravity 1.5.21 wrote over ACP: "Which kind of tea do you like best?\n- [1] (Recommended) Green tea\n- [2] Black
/// tea…"): the last line that ends in `?`, and the list right under it (`- [1] x`, `1. x`, `- x`), "(Recommended)" kept
/// out of a choice's title. `None` without such a question and at least two choices.
pub fn question_in_words(text: &str) -> Option<crate::run::QuestionAsk> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let at = lines.iter().rposition(|l| l.ends_with('?'))?;
    let choice = |l: &str| -> Option<String> {
        let bullet = l.strip_prefix("- ").or_else(|| l.strip_prefix("* "));
        let l = bullet.unwrap_or(l).trim();
        let l = if let Some(rest) = l.strip_prefix('[') {
            let (n, after) = rest.split_once(']')?;
            n.chars().all(|c| c.is_ascii_alphanumeric()).then_some(after)?
        } else if let Some((n, after)) = l.split_once(['.', ')'])
            && !n.is_empty()
            && n.chars().all(|c| c.is_ascii_digit())
        {
            after
        } else {
            // Only a list's line is a choice.
            bullet?;
            l
        };
        let l = l.trim();
        let l = l.strip_prefix("(Recommended)").unwrap_or(l).trim();
        (!l.is_empty()).then(|| l.to_string())
    };
    let mut titles = Vec::new();
    for l in &lines[at + 1..] {
        if l.is_empty() {
            if titles.is_empty() {
                continue;
            }
            break;
        }
        let Some(t) = choice(l) else { break };
        titles.push(t);
    }
    if titles.len() < 2 {
        return None;
    }
    let text = lines[at].trim_start_matches(['#', '*', ' ']).trim_end_matches('*').trim();
    Some(crate::run::QuestionAsk {
        text: crate::util::cap_chars(text, 1_000),
        choices: titles
            .into_iter()
            .take(12)
            .enumerate()
            .map(|(i, t)| lumen_proto::Choice { id: format!("c{}", i + 1), title: crate::util::cap_chars(&t, 200), detail: None })
            .collect(),
        allow_text: true,
        multi: false,
        header: None,
        more: vec![],
    })
}

/// r17-ask: an agent's own question, as a card: the shapes its tools write (a `questions` list whose items carry
/// `question` / `prompt` / `text`, with `options` or `choices` named by `label` / `title`, `multiSelect` / `multiple`
/// / `allowMultiple`, a `header`; or one question flat). `None` when there is no question in it.
pub fn own_question(input: &Value) -> Option<crate::run::QuestionAsk> {
    let one = |q: &Value| -> Option<(String, Vec<lumen_proto::Choice>, bool, Option<String>)> {
        let (text, choices) = crate::tools::read_ask(q)?;
        let multi = ["multi", "multiple", "multiSelect", "allowMultiple"]
            .iter()
            .any(|k| q.get(*k).and_then(Value::as_bool) == Some(true))
            && !choices.is_empty();
        let header = q.get("header").and_then(Value::as_str).map(|h| crate::util::cap_chars(h.trim(), 24));
        Some((crate::util::cap_chars(&text, 1_000), choices, multi, header))
    };
    let list: Vec<Value> = match input.get("questions") {
        Some(Value::Array(a)) => a.clone(),
        Some(Value::String(s)) => serde_json::from_str(s).unwrap_or_default(),
        _ => vec![input.clone()],
    };
    let mut parts = list.iter().filter_map(one);
    let (text, choices, multi, header) = parts.next()?;
    let more = parts
        .take(8)
        .map(|(text, choices, multi, header)| lumen_proto::QuestionPart {
            allow_text: true,
            text,
            choices,
            multi,
            header,
        })
        .collect();
    Some(crate::run::QuestionAsk { text, choices, allow_text: true, multi, header, more })
}

#[cfg(test)]
mod r17_realagents {
    #[test]
    fn its_own_question_tool_by_its_acp_title_and_its_question_in_words() {
        assert!(super::is_own_question_tool("Run ask_question"));
        assert!(!super::is_own_question_tool("Run mcp_lumen_ask_user"));
        let q = super::question_in_words("Sure.\n\nWhich one?\n1. Alpha\n2) Beta\n\nTell me.").unwrap();
        assert_eq!((q.text.as_str(), q.choices.len(), q.choices[1].title.as_str()), ("Which one?", 2, "Beta"));
        assert!(super::question_in_words("Is that all?").is_none());
        assert!(super::question_in_words("Which?\n- only one").is_none());
        assert!(super::question_in_words("Shall I go on?\nI can also stop.\nOr wait.").is_none(), "words, not a list");
    }
}
