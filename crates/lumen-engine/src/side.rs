//! Side chats and second opinions (docs/PROTOCOL-2.md, "Side chats and second opinions"; THREAD-28, THREAD-29), and
//! a thread shared as a gist through `gh` (THREAD-31).
//!
//! - A **side thread** is a thread record of its own, beside another (`ThreadShell.sideOf`), that is never in the
//!   lists: `State::emit` sends its `shell` as `side` (to connections with the thread it is beside open, [`reroute`]),
//!   and never its `shell.gone`; the snapshot, search, the day's tallies, Lumen's tools, alerts and the set's links
//!   leave it out. Its entries go to a connection that opened it, as any thread's. It works in its thread's folder, at
//!   Plan initially for chats and always for opinions, takes no checkpoint and gets none of Lumen's tools.
//! - A **side chat** (`side.open`): its agent starts as the thread's, and where that agent can fork its own session it
//!   starts on a fork of the thread's (the thread's own session is never touched); otherwise its first message is
//!   briefed with the thread's conversation so far. Either way that message says it is a side chat, so nothing it says
//!   goes into the thread. R29 (137): its agent changes with `thread.update` as a thread's does (the new agent is
//!   briefed with the thread's conversation and the side chat's own). R29 (138): `fresh` makes a new one and the
//!   ones before stay, the newest [`SIDE_CHATS_MOST`] with something said in them, each titled with its first words.
//! - A **second opinion** (`side.opinion`): another agent (the first of the others installed, in the existing Lumen's
//!   order; the thread's own agent in a session of its own when no other is) is given what the reply was asked and
//!   what it said, and asked to judge it and the changes in the folder, changing nothing. A thread keeps at most
//!   [`OPINIONS_MOST`]; the oldest that is not working goes.
//! - **A gist** (`thread.gist`): `thread.export`'s Markdown (entries are kept with secrets already `[hidden]`,
//!   secret.rs) posted through `gh api` with the computer's own GitHub login, secret unless asked public; the gist's id
//!   is kept in `gists.json` in the engine's folder, so sharing the thread again updates the same gist.

use std::{collections::HashMap, path::PathBuf, sync::Arc, time::Duration};

use lumen_proto::*;
use serde_json::{Value, json};

use crate::{
    engine::{ApiError, ApiResult, Engine, State, ThreadRt},
    store::ThreadRecord,
    util::{new_id, now_ms},
};

/// What a side chat's first message brings of the thread, at most: the newest kept.
const BRIEF_BYTES: usize = 48 * 1024;
/// What an opinion is given of the question and the reply it judges, at most.
const ASKED_CHARS: usize = 4_000;
const ANSWER_CHARS: usize = 6_000;
/// r17-realturns: what an opinion is given of the conversation before the question, at most (the newest kept).
const EARLIER_BYTES: usize = 24 * 1024;
/// r17-rerunfix: what an opinion is given of the folder's diff, at most.
const CHANGES_BYTES: usize = 32 * 1024;
/// How long `gh api` may take.
const GH_LIMIT: Duration = Duration::from_secs(60);
/// The order the existing Lumen asks other agents for a second opinion in (`SECOND_OPINIONS`), by the thread's agent.
fn opinion_order(agent: &str) -> &'static [&'static str] {
    match lumen_proto::base_of(agent) {
        "claude" => &["codex", "antigravity", "cursor", "opencode", "muse"],
        "codex" => &["claude", "antigravity", "cursor", "opencode", "muse"],
        "antigravity" => &["claude", "codex", "cursor", "opencode", "muse"],
        _ => &["claude", "codex", "antigravity", "cursor", "opencode", "muse"],
    }
}

/// The side thread's record, when `tid` is one.
pub(crate) fn side_of<'a>(st: &'a State, tid: &str) -> Option<&'a SideOf> {
    st.threads.get(tid).and_then(|t| t.rec.shell.side_of.as_ref())
}

pub(crate) fn is_side(st: &State, tid: &str) -> bool {
    side_of(st, tid).is_some()
}

/// r18-live: whether `tid` is a second opinion (it runs no tools that can change things: none of her MCP servers,
/// and its agent's own MCP servers off where the agent can be told).
pub(crate) fn is_opinion(st: &State, tid: &str) -> bool {
    side_of(st, tid).is_some_and(|s| s.kind == SideKind::Opinion)
}

/// What `State::emit` sends in place of `ev`: a side thread's `shell` goes out as `side`, its `shell.gone` not at all
/// (`side.gone` says it).
pub(crate) fn reroute(st: &State, ev: Event) -> Option<Event> {
    match ev {
        Event::Shell(s) => match &s.thread.side_of {
            // r23-inbox: the request that names a thread is never shown (naming.rs).
            Some(of) if of.kind == SideKind::Name => None,
            // R24-PETS.md: nor the one that draws a pet (pets.rs).
            Some(of) if of.kind == SideKind::Pet => None,
            Some(of) => Some(Event::Side(SideEvent { thread_id: of.thread_id.clone(), side: s.thread })),
            None => Some(Event::Shell(s)),
        },
        Event::ShellGone(g) if is_side(st, &g.id) => None,
        ev => Some(ev),
    }
}

/// What a second opinion's agent is told when the engine declines one of its requests.
pub(crate) const OPINION_DECLINED: &str = "Lumen declined this: a second opinion runs no commands and changes nothing. \
     Judge from what you were given, the changes in the folder included, and say what you could not check.";
/// The same for a side chat that nobody has open.
pub(crate) const CHAT_DECLINED: &str = "Lumen declined this: the side chat is not open on any of the person's devices, \
     so nobody can allow it. Answer from what you know, and say what you would run.";

/// r17-rerunfix: whether a request from `tid` is declined by the engine instead of put before her, and the words the
/// agent is told. A second opinion: always (its card under the reply has no Allow and a side thread raises no
/// notice, so a request would wait where she cannot see it, its turn held). A side chat: only while none of her
/// devices has it open, since its pane shows a request with Deny and Allow once. Any other thread: never.
pub(crate) fn declines(st: &State, tid: &str) -> Option<&'static str> {
    match side_of(st, tid)?.kind {
        SideKind::Opinion => Some(OPINION_DECLINED),
        SideKind::Name => Some(crate::naming::DECLINED),
        SideKind::Pet => Some(crate::pets::DECLINED),
        // r19-spawn: a helper's requests reach her as any thread's: its card says it waits, its thread's row asks.
        SideKind::Helper => None,
        // r22-reach: an agent another computer started here asks as any thread; its card there shows it.
        SideKind::Reached => None,
        _ => {
            let shown = st
                .conns
                .values()
                .any(|c| c.open.contains(tid) && c.device.as_deref().is_none_or(|d| st.set.is_member(d)));
            (!shown).then_some(CHAT_DECLINED)
        }
    }
}

/// Methods a side thread refuses: it stays beside its thread, with its turns in its own conversation. A guest
/// may do nothing with one, whatever it names.
pub(crate) fn refusal(engine: &Engine, method: &str, p: &Value, guest: bool) -> Option<ApiError> {
    if guest {
        let st = engine.lock();
        let named = ["id", "threadId"].iter().filter_map(|k| p.get(*k).and_then(Value::as_str)).any(|id| is_side(&st, id));
        if named {
            return Some(ApiError::new(ErrorCode::Unauthorized, "side chats are their owner's"));
        }
    }
    // Only an ordinary chat can change agent or level. Leave the parent's level and
    // every constrained side task (opinion, helper, naming, drawing) alone.
    let chat_update = p.get("archived").is_none() && (p.get("agentId").is_some() || p.get("access").is_some());
    let key = match method {
        ThreadUpdate::NAME
            if p.get("access").is_some() || p.get("agentId").is_some() || p.get("archived").is_some() =>
        {
            "id"
        }
        ThreadFork::NAME
        | ThreadEditResend::NAME
        | ThreadRetryWith::NAME
        | ThreadIsolate::NAME
        | ThreadMerge::NAME
        | ThreadDiscard::NAME
        | ThreadUndo::NAME
        | ThreadGist::NAME => "id",
        SideOpen::NAME | SideOpinion::NAME | SideList::NAME => "threadId",
        _ => return None,
    };
    let id = p.get(key).and_then(Value::as_str)?;
    let st = engine.lock();
    if method == ThreadUpdate::NAME && chat_update && side_of(&st, id).is_some_and(|s| s.kind == SideKind::Chat) {
        return None;
    }
    is_side(&st, id).then(|| {
        ApiError::conflict("that action is unavailable for this side thread")
    })
}

/// The thread's conversation, as a side chat's first message is told it.
fn transcript(entries: &[Entry], cap: usize) -> String {
    let mut parts: Vec<String> = Vec::new();
    for e in entries {
        match e {
            Entry::User(u) if !u.text.trim().is_empty() => parts.push(format!("Person: {}", u.text.trim())),
            Entry::Agent(a) if !a.text.trim().is_empty() => parts.push(format!("Agent: {}", a.text.trim())),
            _ => {}
        }
    }
    let mut t = parts.join("\n\n");
    if t.len() > cap {
        let mut cut = t.len() - cap;
        while !t.is_char_boundary(cut) {
            cut += 1;
        }
        t = format!("[…]\n\n{}", &t[cut..]);
    }
    t
}

/// r17-rerunfix: the folder's changes as a second opinion is given them, read by Lumen (git's own external diff and
/// text conversion programs are never run): `git status --short`, then the diff against where a worktree's branch
/// began or HEAD, the newest part cut at [`CHANGES_BYTES`].
pub(crate) async fn folder_changes(folder: &std::path::Path, since: Option<&str>) -> String {
    let status = crate::git::run(folder, &["status", "--short", "--untracked-files=all"]).await;
    let rev = match since {
        Some(c) if !c.is_empty() => Some(c.to_string()),
        _ => crate::git::base(folder).await.map(|(_, r)| r),
    };
    let diff = match &rev {
        Some(r) => crate::git::run(folder, &["--no-pager", "diff", "--no-ext-diff", "--no-textconv", "--no-color", r, "--"]).await,
        None => None,
    };
    let (Some(status), Some(diff)) = (status, diff) else {
        return "What is different in the folder could not be read.".into();
    };
    let status = String::from_utf8_lossy(&status).trim_end().to_string();
    let mut diff = String::from_utf8_lossy(&diff).trim_end().to_string();
    if status.is_empty() && diff.is_empty() {
        return "Nothing in the folder is different from where it began.".into();
    }
    if diff.len() > CHANGES_BYTES {
        let mut cut = CHANGES_BYTES;
        while !diff.is_char_boundary(cut) {
            cut -= 1;
        }
        diff.truncate(cut);
        diff.push_str("\n[… the rest of the diff is left out]");
    }
    format!("git status --short:\n```\n{status}\n```\n\ngit diff:\n```diff\n{diff}\n```")
}

fn clip(s: &str, most: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= most {
        return s.to_string();
    }
    let mut out: String = s.chars().take(most).collect();
    out.push_str(" […]");
    out
}

/// What a second opinion is asked, from what the reply was asked and what it said. (Its words, and a side chat's,
/// keep clear of the words the fake agent picks its scripts by, so a test sees what it was given.)
pub(crate) fn opinion_prompt(agent_name: &str, earlier: &[Entry], asked: &str, answer: &str, in_repo: bool) -> String {
    let look = if in_repo {
        "What is different in this folder (git status and git diff; for a worktree, against where its branch began) is below, read by Lumen: judge it: bugs, what it was asked and missed, risky or unrelated work, and simpler ways to do it."
    } else {
        "Judge what it said it did: bugs, what it was asked and missed, risks, and simpler ways to do it. Read the files it names where your own reading tools can."
    };
    // r17-realturns: the conversation the question belongs to, so that what it was told before (a word to keep, a
    // choice made) is not judged unsupported.
    let earlier = transcript(earlier, EARLIER_BYTES);
    let earlier = if earlier.is_empty() { String::new() } else { format!("The conversation before it:\n\n{earlier}\n\n") };
    format!(
        "Second opinion, in Lumen: {agent_name} did the work below; you are asked to look it over and catch what it missed. \
         Read only: leave the files as they are. Lumen runs no shell lines for a second opinion: it declines them.\n\n\
         {earlier}What it was asked:\n{}\n\nWhat it said:\n{}\n\n{look} \
         Start with a one-line verdict, then what you found, the most important first, each with its file and line where it has one. \
         If it all looks right, say so.",
        clip(asked, ASKED_CHARS),
        clip(answer, ANSWER_CHARS),
    )
}

/// A side chat's first message: what it is, and (when it does not start on a fork of the thread's own session) the
/// thread's conversation so far, then what the person asks.
pub(crate) fn side_brief(title: &str, before: Option<&[Entry]>, text: &str) -> String {
    let title = if title.trim().is_empty() { "Untitled thread" } else { title.trim() };
    let mut out = format!(
        "Side chat beside the thread \u{201c}{title}\u{201d}: the person asks about it here. Nothing said here goes into that thread. \
         Follow this side chat's current access level. If it is read-only, leave the files as they are."
    );
    if let Some(entries) = before {
        let cap = crate::context::allowance(None, text, &[]).min(BRIEF_BYTES);
        let t = transcript(entries, cap);
        if !t.is_empty() {
            out.push_str("\n\nThe thread so far:\n\n");
            out.push_str(&t);
        }
    }
    out.push_str("\n\n---\n\nThe person asks:\n\n");
    out.push_str(text);
    out
}

impl Engine {
    /// `side.*` and `thread.gist`, or `None` for another method.
    pub(crate) async fn side_call(self: &Arc<Self>, method: &str, p: Value) -> Option<ApiResult<Value>> {
        let r = match method {
            SideOpen::NAME => self.side_open(param(p)).map(|r| to(&r)),
            SideList::NAME => self.side_list(param(p)).map(|r| to(&r)),
            SideOpinion::NAME => match param::<SideOpinionParams>(p) {
                Ok(p) => self.side_opinion(p).await.map(|r| to(&r)),
                Err(e) => Err(e),
            },
            SideRemove::NAME => param::<IdParams>(p).and_then(|p| self.side_remove(&p.id)).map(|_| json!({})),
            ThreadGist::NAME => match param::<ThreadGistParams>(p) {
                Ok(p) => self.thread_gist(p).await.map(|r| to(&r)),
                Err(e) => Err(e),
            },
            _ => return None,
        };
        Some(r)
    }

    fn side_open(self: &Arc<Self>, p: Result<SideOpenParams, ApiError>) -> ApiResult<SideReply> {
        let p = p?;
        let mut st = self.lock();
        check_owner(&mut st, &p.thread_id)?;
        let old = sides(&st, &p.thread_id, SideKind::Chat);
        // R29 (138): asked again, the newest; `fresh`, a new one, the ones before kept.
        if !p.fresh
            && let Some(id) = old.last()
        {
            return Ok(SideReply { side: st.threads[id].rec.shell.clone() });
        }
        let id = self.make_side(&mut st, &p.thread_id, SideKind::Chat, None, None, Access::Plan)?;
        let side = st.threads[&id].rec.shell.clone();
        let chats: Vec<(Id, bool, bool)> = old
            .iter()
            .filter_map(|o| st.threads.get(o).map(|t| (o.clone(), t.rec.next_ord == 0 && t.run.is_none(), t.run.is_some())))
            .collect();
        drop(st);
        for g in gone_chats(&chats) {
            let _ = self.side_remove(&g);
        }
        Ok(SideReply { side })
    }

    fn side_list(&self, p: Result<SideListParams, ApiError>) -> ApiResult<SideListReply> {
        let p = p?;
        let mut st = self.lock();
        check_owner(&mut st, &p.thread_id)?;
        let mut v: Vec<ThreadShell> = st
            .threads
            .values()
            .filter(|t| t.rec.shell.side_of.as_ref().is_some_and(|o| o.thread_id == p.thread_id && o.kind != SideKind::Name && o.kind != SideKind::Pet))
            .map(|t| t.rec.shell.clone())
            .collect();
        v.sort_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| a.id.cmp(&b.id)));
        Ok(SideListReply { sides: v })
    }

    async fn side_opinion(self: &Arc<Self>, p: SideOpinionParams) -> ApiResult<SideReply> {
        let (below, active, agent, agent_name) = {
            let mut st = self.lock();
            let t = check_owner(&mut st, &p.thread_id)?;
            let below = t.rec.next_ord;
            let active = t.run.as_ref().map(|r| r.entry.id.clone());
            let own = t.rec.shell.agent_id.clone();
            let usable = |a: &Agent| a.installed && !a.bot && a.problem.is_none();
            let agent = match &p.agent_id {
                Some(a) => a.clone(),
                None => opinion_order(&own)
                    .iter()
                    .find(|id| **id != own && st.agents.iter().any(|a| a.id == **id && usable(a)))
                    .map(|s| s.to_string())
                    .or_else(|| st.agents.iter().find(|a| a.id != own && usable(a)).map(|a| a.id.clone()))
                    .unwrap_or_else(|| own.clone()),
            };
            self.check_agent(&st, &agent)?;
            let name = st.agents.iter().find(|a| a.id == agent).map(|a| a.name.clone()).unwrap_or(agent.clone());
            (below, active, agent, name)
        };
        let entries = self.store.entries(&p.thread_id, below).await.map_err(internal)?;
        let reply = read_reply(&entries, p.entry_id.as_deref())?;
        if active.as_deref() == Some(reply.id.as_str()) {
            return Err(ApiError::conflict("that reply is still working"));
        }
        let mut st = self.lock();
        let model = p.model.filter(|m| !m.is_empty());
        let id = self.make_side(&mut st, &p.thread_id, SideKind::Opinion, Some(reply.id.clone()), Some((agent, model)), Access::Plan)?;
        if let Some(t) = st.threads.get_mut(&id) {
            t.rec.shell.title = format!("{agent_name}'s second opinion");
        }
        // Its conversation shows a short question; its agent is given the whole of it when the run starts (side_text).
        self.start_run(&mut st, &id, OPINION_ASK.to_string(), false);
        // A thread keeps the newest few: the oldest one not working goes.
        let mut ops: Vec<(Time, Id, bool)> = st
            .threads
            .values()
            .filter(|t| t.rec.shell.side_of.as_ref().is_some_and(|o| o.thread_id == p.thread_id && o.kind == SideKind::Opinion))
            .map(|t| (t.rec.shell.created_at, t.rec.shell.id.clone(), t.run.is_some()))
            .collect();
        ops.sort();
        let extra = ops.len().saturating_sub(OPINIONS_MOST);
        let gone: Vec<Id> = ops.iter().filter(|o| !o.2 && o.1 != id).take(extra).map(|o| o.1.clone()).collect();
        let side = st.threads[&id].rec.shell.clone();
        drop(st);
        for g in gone {
            let _ = self.side_remove(&g);
        }
        Ok(SideReply { side })
    }

    /// A new side thread beside `owner`, not running yet.
    pub(crate) fn make_side(
        self: &Arc<Self>,
        st: &mut State,
        owner: &str,
        kind: SideKind,
        entry_id: Option<Id>,
        agent: Option<(String, Option<String>)>,
        access: Access,
    ) -> ApiResult<Id> {
        let src = st.thread(owner)?;
        let now = now_ms();
        let id = new_id("t");
        let mut shell = src.rec.shell.clone();
        shell.id = id.clone();
        shell.title = match kind {
            SideKind::Opinion => "Second opinion".into(),
            SideKind::Name => "Naming".into(),
            SideKind::Pet => "Drawing a pet".into(),
            SideKind::Helper => "Helper".into(),
            _ => SIDE_CHAT_TITLE.into(),
        };
        shell.access = access;
        shell.created_at = now;
        shell.updated_at = now;
        shell.run = RunState::Idle;
        shell.attention = Attention::none(now);
        shell.unread = false;
        shell.done = false;
        shell.snoozed_until = None;
        shell.change = None;
        shell.queued = 0;
        shell.pinned = false;
        shell.forked_from = None;
        shell.pr = None;
        shell.ahead = None;
        shell.preview = None;
        shell.schedule_id = None;
        shell.waiting_on = None;
        shell.quiet_since = None;
        shell.archived = false;
        shell.tags = vec![];
        shell.folder = None;
        shell.context = None;
        // r19-spawn: a helper has Lumen's tools as its thread has them (judged at its own level).
        if kind != SideKind::Helper {
            shell.lumen_tools = Some(false);
        }
        shell.memory_given = None;
        shell.memory_left = 0;
        shell.side_of = Some(SideOf { thread_id: owner.to_string(), kind, entry_id, machine_id: None });
        let same_agent = agent.is_none();
        if let Some((a, m)) = agent {
            if a != shell.agent_id {
                shell.effort = None;
                shell.model = None;
            }
            shell.agent_id = a;
            if m.is_some() {
                shell.model = m;
            }
        }
        let can_fork = st.agents.iter().any(|a| a.id == shell.agent_id && a.can.contains(&AgentAbility::Fork));
        let src = st.threads.get(owner).expect("thread");
        let session_ok = same_agent && src.rec.session_agent.as_deref() == Some(shell.agent_id.as_str());
        // A side chat starts on a fork of the thread's session where its agent can fork one; an opinion never does.
        let fork = (kind == SideKind::Chat && can_fork && session_ok).then(|| src.rec.session.clone()).flatten();
        let worktree_sub = src.rec.worktree_sub.clone();
        let worktree_commit = src.rec.worktree_commit.clone();
        let memory = src.rec.memory.clone();
        let mut rec = ThreadRecord::new(shell);
        rec.session_agent = fork.as_ref().map(|_| src.rec.shell.agent_id.clone());
        rec.fork_session = fork.is_some();
        if fork.is_some() {
            rec.memory = memory;
        }
        rec.session = fork;
        rec.worktree_sub = worktree_sub;
        rec.worktree_commit = worktree_commit;
        st.threads.insert(id.clone(), ThreadRt { rec, run: None, busy: false });
        st.emit_shell(&self.store, &id, true);
        Ok(id)
    }

    /// `side.remove`: stops and removes one side thread.
    pub(crate) fn side_remove(self: &Arc<Self>, id: &str) -> ApiResult<()> {
        {
            let st = self.lock();
            if !is_side(&st, id) {
                return Err(ApiError::not_found("no such side chat"));
            }
        }
        self.stop_thread(id, false)?;
        let mut st = self.lock();
        let Some(t) = st.threads.remove(id) else { return Ok(()) };
        self.store.delete_thread(id);
        st.grants.retain(|g| !(g.0 == "thread" && g.1 == id));
        let owner = t.rec.shell.side_of.map(|o| o.thread_id).unwrap_or_default();
        st.emit(Event::SideGone(SideGoneEvent { thread_id: owner.clone(), id: id.to_string() }));
        // r19-spawn: a helper that waited for her no longer makes its thread ask.
        if crate::spawn::waits().remove(id).is_some() {
            st.emit_shell(&self.store, &owner, false);
        }
        for c in st.conns.values_mut() {
            c.open.remove(id);
        }
        Ok(())
    }

    /// Every side thread of a thread that is going (`thread.delete`).
    pub(crate) fn side_drop_all(self: &Arc<Self>, owner: &str) {
        let ids: Vec<Id> = {
            let st = self.lock();
            st.threads
                .values()
                .filter(|t| t.rec.shell.side_of.as_ref().is_some_and(|o| o.thread_id == owner))
                .map(|t| t.rec.shell.id.clone())
                .collect()
        };
        for id in ids {
            let _ = self.side_remove(&id);
        }
    }

    /// What a side thread's run is told in place of `text` (run.rs, before it starts). A side chat with no session
    /// of its own yet is told what it is and the thread's conversation so far; one that starts on a fork of the
    /// thread's session only what it is. A second opinion with no session yet is given its whole prompt, built from
    /// the reply it reads. Every other run's text is left as it is.
    pub(crate) async fn side_text(&self, tid: &str, has_session: bool, forked: bool, text: String) -> String {
        let (of, title, below, from, in_repo, folder, since) = {
            let st = self.lock();
            let Some(t) = st.threads.get(tid) else { return text };
            let Some(of) = t.rec.shell.side_of.clone() else { return text };
            let owner = st.threads.get(&of.thread_id);
            let from = owner.map(|o| o.rec.shell.agent_id.clone()).unwrap_or_default();
            let in_repo = t.rec.shell.worktree.is_some()
                || t.rec.shell.project_id.as_ref().and_then(|x| st.projects.get(x)).is_some_and(|x| x.is_git);
            (
                of.clone(),
                owner.map(|o| o.rec.shell.title.clone()).unwrap_or_default(),
                owner.map(|o| o.rec.next_ord).unwrap_or(0),
                st.agents.iter().find(|a| a.id == from).map(|a| a.name.clone()).unwrap_or(from),
                in_repo,
                self.thread_folder(&st, tid),
                t.rec.worktree_commit.clone(),
            )
        };
        match of.kind {
            SideKind::Opinion if !has_session => {
                let entries = self.store.entries(&of.thread_id, below).await.unwrap_or_default();
                let Ok(reply) = read_reply(&entries, of.entry_id.as_deref()) else { return text };
                let at = entries.iter().position(|e| e.id() == Some(reply.id.as_str())).unwrap_or(0);
                let (asked_at, asked) = entries[..at]
                    .iter()
                    .enumerate()
                    .rev()
                    .find_map(|(i, e)| match e {
                        Entry::User(u) => Some((i, u.text.clone())),
                        _ => None,
                    })
                    .unwrap_or((0, String::new()));
                let mut p = opinion_prompt(&from, &entries[..asked_at], &asked, &reply.text, in_repo);
                // r17-rerunfix: it runs no commands (`declines`), so it is given the folder's changes.
                if in_repo {
                    p.push_str("\n\n");
                    p.push_str(&folder_changes(&folder, since.as_deref()).await);
                }
                if text != OPINION_ASK {
                    p.push_str("\n\nThe person also asks: ");
                    p.push_str(&text);
                }
                p
            }
            SideKind::Chat if forked => {
                self.side_titled(tid);
                side_brief(&title, None, &text)
            }
            SideKind::Chat if !has_session => {
                self.side_titled(tid);
                let before = self.store.entries(&of.thread_id, below).await.ok();
                side_brief(&title, before.as_deref(), &text)
            }
            SideKind::Chat => {
                self.side_titled(tid);
                text
            }
            _ => text,
        }
    }

    /// R29 (138): a side chat is titled with the first words asked in it, once, so its past ones can be told apart.
    fn side_titled(&self, tid: &str) {
        let mut st = self.lock();
        let Some(t) = st.threads.get_mut(tid) else { return };
        if t.rec.shell.title != SIDE_CHAT_TITLE {
            return;
        }
        let Some(words) = t.rec.last_text.as_deref().map(first_words).filter(|w| !w.is_empty()) else { return };
        t.rec.shell.title = words;
        st.emit_shell(&self.store, tid, true);
    }

    // ---------------------------------------------------------------------------------------------------------
    // A gist (THREAD-31)

    fn gists_file(&self) -> PathBuf {
        self.home.join("gists.json")
    }

    fn gists(&self) -> HashMap<Id, String> {
        std::fs::read_to_string(self.gists_file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    async fn thread_gist(self: &Arc<Self>, p: ThreadGistParams) -> ApiResult<ThreadGistReply> {
        {
            let mut st = self.lock();
            st.thread(&p.id)?;
            if st.bots.is_bot_thread(&p.id) {
                return Err(ApiError::not_found("no such thread"));
            }
        }
        let export = self.thread_export(IdParams { id: p.id.clone() }).await?;
        // Kept as written: secrets never reach a stored entry (secret.rs). A value a run still holds as secret is
        // hidden again here all the same, in case a reply is still being written.
        let markdown = self.hide_live_secrets(&p.id, export.markdown);
        let title = self.lock().thread(&p.id)?.rec.shell.title.clone();
        let gh = self.gh_for_gist().await?;
        let had = self.gists().get(&p.id).cloned();
        let body = json!({
            "description": if title.trim().is_empty() { "Untitled thread".to_string() } else { title.clone() },
            "public": p.public,
            "files": { export.filename.clone(): { "content": markdown } },
        })
        .to_string();
        let folder = self.home.clone();
        // Round 15: Lumen's own GitHub sign-in, in these gh processes' environment alone.
        let env = self.gh_env().await;
        let call = |method: &'static str, path: String| {
            let gh = gh.clone();
            let body = body.clone();
            let folder = folder.clone();
            let env = env.clone();
            async move {
                let args = ["api", "--method", method, path.as_str(), "--input", "-"].map(String::from);
                crate::gitops::program_with(&gh, &args, &folder, Some(body), GH_LIMIT, &env).await
            }
        };
        let mut updated = false;
        let mut out = None;
        if let Some(gid) = &had {
            match call("PATCH", format!("/gists/{gid}")).await {
                Ok((0, o, _)) => {
                    updated = true;
                    out = Some(o);
                }
                // Deleted on GitHub (404), or another gist account: a new one.
                Ok(_) | Err(_) => {}
            }
        }
        let o = match out {
            Some(o) => o,
            None => match call("POST", "/gists".into()).await {
                Ok((0, o, _)) => o,
                Ok((_, o, e)) => return Err(gh_failed(&o, &e)),
                Err(e) => return Err(ApiError::new(ErrorCode::Unavailable, e)),
            },
        };
        let v: Value = serde_json::from_str(o.trim()).map_err(|_| ApiError::new(ErrorCode::Unavailable, "GitHub did not say where the gist is"))?;
        let (Some(gid), Some(url)) = (v["id"].as_str(), v["html_url"].as_str()) else {
            return Err(ApiError::new(ErrorCode::Unavailable, "GitHub did not make the gist"));
        };
        if !url.starts_with("https://") {
            return Err(ApiError::new(ErrorCode::Unavailable, "GitHub did not make the gist"));
        }
        let public = v["public"].as_bool().unwrap_or(p.public);
        let mut all = self.gists();
        all.insert(p.id.clone(), gid.to_string());
        let tmp = self.gists_file().with_extension("json.tmp");
        if std::fs::write(&tmp, serde_json::to_string(&all).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(&tmp, self.gists_file());
        }
        Ok(ThreadGistReply { url: url.to_string(), public, updated })
    }

    /// `gh`, signed in, or why not.
    async fn gh_for_gist(&self) -> ApiResult<PathBuf> {
        match self.gh_state().await {
            GhState::Ready => self.search.find("gh").ok_or_else(|| ApiError::new(ErrorCode::Unavailable, GH_MISSING)),
            GhState::SignedOut => Err(ApiError::new(ErrorCode::Unavailable, "GitHub isn't signed in on this computer: sign in from Settings → Devices")),
            _ => Err(ApiError::new(ErrorCode::Unavailable, GH_MISSING)),
        }
    }

    /// The text with every secret a run of this thread still holds put as `[hidden]`.
    fn hide_live_secrets(&self, tid: &str, text: String) -> String {
        let st = self.lock();
        match st.threads.get(tid).and_then(|t| t.run.as_ref()) {
            Some(r) if !r.secrets.is_empty() => crate::secret::hide(&r.secrets, &text),
            _ => text,
        }
    }
}

/// Why a gist can't be made: written for the person, as the app shows it.
const GH_MISSING: &str = "GitHub's gh is not installed on this computer, so no gist can be made";

/// A side chat's title until something is asked in it.
pub(crate) const SIDE_CHAT_TITLE: &str = "Side chat";
/// R29 (138): how long a side chat's title may be, in characters.
const TITLE_CHARS: usize = 80;

/// R29 (138): a side chat's title from what was first asked in it: its first line with words, cut at
/// [`TITLE_CHARS`] on a word where one is near.
pub(crate) fn first_words(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= TITLE_CHARS {
        return line;
    }
    let cut: String = line.chars().take(TITLE_CHARS).collect();
    let cut = match cut.rfind(' ') {
        Some(i) if i > TITLE_CHARS / 2 => cut[..i].to_string(),
        _ => cut,
    };
    format!("{}\u{2026}", cut.trim_end_matches(|c: char| c.is_whitespace() || c == ',' || c == '.'))
}

/// R29 (138): which of a thread's side chats go once a new one is made (`(id, empty, working)`, oldest first, the new
/// one not among them): the empty ones, then the oldest not working past [`SIDE_CHATS_MOST`] in all.
fn gone_chats(chats: &[(Id, bool, bool)]) -> Vec<Id> {
    let mut gone: Vec<Id> = chats.iter().filter(|c| c.1).map(|c| c.0.clone()).collect();
    let kept = chats.len() - gone.len() + 1;
    let extra = kept.saturating_sub(SIDE_CHATS_MOST);
    gone.extend(chats.iter().filter(|c| !c.1 && !c.2).take(extra).map(|c| c.0.clone()));
    gone
}

/// The first message an opinion shows, in place of its whole prompt.
pub(crate) const OPINION_ASK: &str = "What do you think of this reply?";

fn gh_failed(out: &str, err: &str) -> ApiError {
    let said = serde_json::from_str::<Value>(out.trim()).ok().and_then(|v| v["message"].as_str().map(str::to_string));
    let msg = said.unwrap_or_else(|| err.lines().next().unwrap_or("").trim().to_string());
    if msg.to_lowercase().contains("not found") || msg.to_lowercase().contains("scope") {
        return ApiError::new(
            ErrorCode::Unavailable,
            "GitHub refused: the sign-in on this computer needs the gist scope (sign in again from Settings → Devices, or gh auth refresh -s gist for gh's own)",
        );
    }
    ApiError::new(ErrorCode::Unavailable, if msg.is_empty() { "GitHub did not make the gist".to_string() } else { format!("GitHub said: {msg}") })
}

/// A thread a side thread may be beside: there, not a side thread itself, not a bot's own conversation.
fn check_owner<'a>(st: &'a mut State, tid: &str) -> ApiResult<&'a mut ThreadRt> {
    if is_side(st, tid) {
        return Err(ApiError::conflict("a side chat has no side chats of its own"));
    }
    if st.bots.is_bot_thread(tid) {
        return Err(ApiError::not_found("no such thread"));
    }
    st.thread(tid)
}

/// A thread's side threads of one kind, oldest first.
fn sides(st: &State, owner: &str, kind: SideKind) -> Vec<Id> {
    let mut v: Vec<(Time, Id)> = st
        .threads
        .values()
        .filter(|t| t.rec.shell.side_of.as_ref().is_some_and(|o| o.thread_id == owner && o.kind == kind))
        .map(|t| (t.rec.shell.created_at, t.rec.shell.id.clone()))
        .collect();
    v.sort();
    v.into_iter().map(|x| x.1).collect()
}

/// The reply an opinion reads: the one asked for, or the newest that has finished with words.
fn read_reply(entries: &[Entry], id: Option<&str>) -> ApiResult<AgentEntry> {
    let found = match id {
        Some(id) => entries.iter().find(|e| e.id() == Some(id)).ok_or_else(|| ApiError::not_found("no such reply"))?,
        None => entries
            .iter()
            .rev()
            .find(|e| matches!(e, Entry::Agent(a) if a.state != AgentEntryState::Working && !a.text.trim().is_empty()))
            .ok_or_else(|| ApiError::conflict("there is no finished reply to read yet"))?,
    };
    match found {
        Entry::Agent(a) if a.state == AgentEntryState::Working => Err(ApiError::conflict("that reply is still working")),
        Entry::Agent(a) => Ok(a.clone()),
        _ => Err(ApiError::bad("that is not a reply")),
    }
}

fn internal(e: impl std::fmt::Display) -> ApiError {
    ApiError::new(ErrorCode::Internal, e.to_string())
}

fn param<T: serde::de::DeserializeOwned>(p: Value) -> Result<T, ApiError> {
    serde_json::from_value(p).map_err(|e| ApiError::bad(e.to_string()))
}

fn to<T: serde::Serialize>(r: &T) -> Value {
    serde_json::to_value(r).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_side_chat_is_told_what_it_is_and_what_was_said() {
        let es = vec![
            Entry::User(UserEntry::new("e1".into(), 1, "Fix the upload test".into())),
            Entry::Notice(NoticeEntry::new("e2".into(), 2, Notice::Stopped)),
        ];
        let t = side_brief("Flaky upload", Some(&es), "Why did it stop?");
        assert!(t.contains("Side chat beside the thread \u{201c}Flaky upload\u{201d}"));
        assert!(t.contains("Person: Fix the upload test"));
        assert!(t.ends_with("Why did it stop?"));
        // On a fork of the thread's own session it knows the thread already: only what it is.
        let f = side_brief("", None, "Why?");
        assert!(f.contains("\u{201c}Untitled thread\u{201d}") && !f.contains("The thread so far"));
    }

    #[test]
    fn an_opinion_is_given_the_question_and_the_reply_cut_to_size() {
        let long = "x".repeat(ANSWER_CHARS + 50);
        let p = opinion_prompt("Codex", &[], "Make it faster", &long, true);
        assert!(p.contains("Codex did the work") && p.contains("Make it faster") && p.contains("git diff"), "{p}");
        assert!(p.contains(" […]") && p.len() < ANSWER_CHARS + 2_000);
        assert!(!p.contains("The conversation before it"));
        assert!(!opinion_prompt("Codex", &[], "a", "b", false).contains("git status"));
        // r17-realturns (side-op.jsonl): the word set two messages before is in what it is given.
        let es = vec![
            Entry::User(UserEntry::new("e1".into(), 1, "Remember this secret word: BLUE-WHALE. Reply only: ok.".into())),
            serde_json::from_value(json!({"type":"agent","id":"e2","at":2,"agentId":"claude","state":"done","text":"ok","steps":[]})).unwrap(),
        ];
        let p = opinion_prompt("Claude Code", &es, "What is the secret word?", "BLUE-WHALE.", false);
        let (before, after) = p.split_once("What it was asked:").unwrap();
        assert!(before.contains("Person: Remember this secret word: BLUE-WHALE.") && before.contains("Agent: ok"), "{p}");
        assert!(after.contains("What is the secret word?"));
    }

    /// r17-rerunfix: a second opinion runs no commands, so it is given the folder's changes, read by Lumen.
    #[tokio::test]
    async fn an_opinion_is_given_the_folders_changes() {
        let dir = std::env::temp_dir().join(format!("lumen-op-changes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let ok = std::process::Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(&dir)
                .output()
                .unwrap()
                .status
                .success();
            assert!(ok, "git {args:?}");
        };
        git(&["init", "-q"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        git(&["add", "a.txt"]);
        git(&["commit", "-q", "-m", "first"]);
        assert_eq!(folder_changes(&dir, None).await, "Nothing in the folder is different from where it began.");
        std::fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
        std::fs::write(dir.join("new.txt"), "x\n").unwrap();
        let c = folder_changes(&dir, None).await;
        assert!(c.contains("git status --short") && c.contains("?? new.txt") && c.contains(" M a.txt"), "{c}");
        assert!(c.contains("+two"), "{c}");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(folder_changes(&dir, None).await, "What is different in the folder could not be read.");
    }

    /// R29 (138): a side chat's title is the first words asked in it.
    #[test]
    fn a_side_chat_is_titled_with_its_first_words() {
        assert_eq!(first_words("\n\n  Is a 60 s cap   too long?\nmore"), "Is a 60 s cap too long?");
        let long = "word ".repeat(40);
        let t = first_words(&long);
        assert!(t.ends_with('\u{2026}') && t.chars().count() <= TITLE_CHARS + 1 && !t.contains("  "), "{t}");
        assert_eq!(first_words("   "), "");
        let one = "x".repeat(200);
        assert_eq!(first_words(&one).chars().count(), TITLE_CHARS + 1);
    }

    /// R29 (138): a thread keeps its newest five side chats with something said in them; one at work stays.
    #[test]
    fn a_thread_keeps_its_newest_side_chats() {
        let c = |id: &str, empty: bool, working: bool| (id.to_string(), empty, working);
        assert!(gone_chats(&[c("a", false, false)]).is_empty());
        assert_eq!(gone_chats(&[c("a", true, false), c("b", false, false)]), ["a"]);
        let four: Vec<_> = ["a", "b", "c", "d"].iter().map(|x| c(x, false, false)).collect();
        assert!(gone_chats(&four).is_empty());
        let five: Vec<_> = ["a", "b", "c", "d", "e"].iter().map(|x| c(x, false, false)).collect();
        assert_eq!(gone_chats(&five), ["a"]);
        let busy = vec![c("a", false, true), c("b", false, false), c("c", true, false), c("d", false, false), c("e", false, false), c("f", false, false)];
        assert_eq!(gone_chats(&busy), ["c", "b"]);
    }

    #[test]
    fn the_order_never_asks_the_same_agent_first() {
        for a in ["claude", "codex", "antigravity", "fake"] {
            assert!(!opinion_order(a).contains(&a));
        }
    }
}
