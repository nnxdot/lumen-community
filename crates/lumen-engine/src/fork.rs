//! Forks, Edit and Resend, Retry With (PROTOCOL-2.md; the existing Lumen's `fork`, `editResend`, `retryWith`).
//!
//! A fork is a new thread with a copy of the history, `forkedFrom` set, in the same folder. Its agent starts a
//! session of its own: where the agent can fork its own session and the whole history was copied, it does
//! (Claude Code's `--fork-session`); otherwise its first run is briefed with the conversation so far.

use std::sync::Arc;

use lumen_proto::*;

use crate::{
    engine::{ApiError, ApiResult, Engine, Late, ThreadRt},
    store::ThreadRecord,
    util::{cap_bytes, now_ms},
};

/// The most of a conversation a briefing carries, the newest kept.
pub const BRIEF_BYTES: usize = 64 * 1024;

/// What a new session is told before the person's message, when it continues a conversation it did not see.
pub fn briefing(entries: &[Entry], text: &str) -> String {
    fitted_briefing(entries, text, BRIEF_BYTES, false)
}

pub(crate) fn fitted_briefing(entries: &[Entry], text: &str, budget: usize, images: bool) -> String {
    if budget < 128 { return text.to_owned(); }
    let mut refs = Vec::new();
    let mut parts: Vec<String> = Vec::new();
    for e in entries {
        if images && let Entry::User(u) = e {
            for a in u.attachments.iter().flatten().filter(|a| a.kind == AttachmentKind::Image) {
                refs.push(format!("read_thread(threadId=self, entryId={}, imageId={})", u.id, a.id));
            }
        }
        match e {
            Entry::User(u) if !u.text.trim().is_empty() => parts.push(format!("Person: {}", u.text.trim())),
            Entry::Agent(a) if !a.text.trim().is_empty() => parts.push(format!("You: {}", a.text.trim())),
            // r26-helpers (C6): a wake turn began with Lumen's word on helpers, not the person's: said as Lumen's.
            Entry::Notice(n) if n.notice == Notice::HelpersTold => {
                if let Some(d) = n.detail.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
                    parts.push(format!("Lumen: {d}"));
                }
            }
            _ => {}
        }
    }
    if !refs.is_empty() {
        let mut room = budget / 4;
        let mut list = Vec::new();
        for line in refs.into_iter().rev() {
            if line.len()+1 > room { break; }
            room -= line.len()+1;
            list.push(line);
        }
        if !list.is_empty() { parts.push(format!("Earlier images, available on demand through Lumen:\n{}", list.join("\n"))); }
    }
    if parts.is_empty() {
        return text.to_string();
    }
    let mut transcript = parts.join("\n\n");
    if transcript.len() > budget {
        let mut cut = transcript.len() - budget;
        while !transcript.is_char_boundary(cut) {
            cut += 1;
        }
        transcript = format!("[…]\n\n{}", &transcript[cut..]);
    }
    cap_bytes(&mut transcript, BRIEF_BYTES + 16);
    format!(
        "This conversation began before this session. What was said so far:\n\n{transcript}\n\n---\n\nThe person's new message:\n\n{text}"
    )
}

/// A copy of a history up to a point, for a new thread.
struct Copy {
    entries: Vec<Entry>,
    /// The whole history was copied.
    whole: bool,
}

impl Engine {
    /// The source's entries: up to and including `upto`, or (`before`) up to just before it; all of them by default,
    /// or while it works everything before its turn.
    async fn copy_history(&self, tid: &str, upto: Option<&str>, before: bool) -> ApiResult<Copy> {
        let (below, active) = {
            let mut st = self.lock();
            let t = st.thread(tid)?;
            (t.rec.next_ord, t.run.as_ref().map(|r| r.entry.id.clone()))
        };
        let mut entries =
            self.store.entries(tid, below).await.map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
        let total = entries.len();
        if let Some(a) = &active
            && let Some(i) = entries.iter().position(|e| e.id() == Some(a.as_str()))
        {
            // The turn at work, and the message (or retry) that started it, are not copied. r26-helpers (C6): nor the
            // notice that started a wake turn, a turn of its own.
            let mut cut = i;
            if cut > 0
                && matches!(
                    &entries[cut - 1],
                    Entry::User(_) | Entry::Notice(NoticeEntry { notice: Notice::Retried | Notice::HelpersTold, .. })
                )
            {
                cut -= 1;
            }
            if let Some(u) = upto
                && entries[cut..].iter().any(|e| e.id() == Some(u))
            {
                return Err(ApiError::conflict("that turn is still working"));
            }
            entries.truncate(cut);
        }
        if let Some(u) = upto {
            let i =
                entries.iter().position(|e| e.id() == Some(u)).ok_or_else(|| ApiError::not_found("no such entry"))?;
            entries.truncate(if before { i } else { i + 1 });
        }
        let whole = entries.len() == total;
        Ok(Copy { entries, whole })
    }

    /// Makes the new thread from `source` with the copied history. It does not run yet.
    fn make_fork(
        self: &Arc<Self>,
        source: &str,
        copy: Copy,
        title: String,
        at_entry: Option<Id>,
        agent: Option<(String, Option<String>, Option<String>)>,
    ) -> ApiResult<Id> {
        let mut st = self.lock();
        let src = st.thread(source)?;
        let now = now_ms();
        let id = crate::util::new_id("t");
        let mut shell = src.rec.shell.clone();
        shell.id = id.clone();
        shell.title = title;
        shell.created_at = now;
        shell.updated_at = now;
        shell.run = RunState::Idle;
        shell.attention = Attention::none(now);
        shell.unread = false;
        shell.done = false;
        shell.snoozed_until = None;
        shell.schedule_id = None;
        shell.queued = 0;
        shell.pinned = false;
        shell.pr = None;
        shell.forked_from = Some(ForkedFrom { thread_id: source.to_string(), entry_id: at_entry });
        let same_agent = agent.is_none();
        if let Some((a, m, e)) = agent {
            if shell.agent_id != a { shell.fast_models.clear(); }
            shell.agent_id = a;
            shell.model = m;
            shell.effort = e;
        }
        let can_fork = st.agents.iter().any(|a| a.id == shell.agent_id && a.can.contains(&AgentAbility::Fork));
        let src = st.threads.get(source).expect("thread");
        let session_ok = same_agent && src.rec.session_agent.as_deref() == Some(shell.agent_id.as_str());
        let fork_session = (can_fork && copy.whole && session_ok).then(|| src.rec.session.clone()).flatten();
        let worktree_sub = src.rec.worktree_sub.clone();
        let last_text = copy.entries.iter().rev().find_map(|e| match e {
            Entry::User(u) => Some(u.text.clone()),
            _ => None,
        });
        let has_history = copy.entries.iter().any(|e| matches!(e, Entry::User(_) | Entry::Agent(_)));
        if fork_session.is_none() { shell.context = None; }
        let mut rec = ThreadRecord::new(shell);
        rec.session_agent = fork_session.as_ref().map(|_| src.rec.shell.agent_id.clone());
        rec.fork_session = fork_session.is_some();
        // The agent's own fork keeps what its session held of the memory; a new session is given it afresh.
        if fork_session.is_some() {
            rec.memory = src.rec.memory.clone();
        }
        rec.brief = fork_session.is_none() && has_history;
        rec.session = fork_session;
        rec.next_ord = copy.entries.len() as i64;
        rec.last_text = last_text;
        rec.worktree_sub = worktree_sub;
        rec.worktree_commit = src.rec.worktree_commit.clone();
        let checkpoints: Vec<String> = copy
            .entries
            .iter()
            .filter_map(|e| match e {
                Entry::User(u) => u.checkpoint.clone(),
                // r26-helpers (C6): a wake turn's own checkpoint.
                Entry::Notice(n) => n.checkpoint.clone(),
                _ => None,
            })
            .collect();
        self.store.put_entries(&id, 0, copy.entries);
        self.store.share_checkpoints(checkpoints, &id);
        st.threads.insert(id.clone(), ThreadRt { rec, run: None, busy: false });
        st.emit_shell(&self.store, &id, true);
        Ok(id)
    }

    pub(crate) async fn thread_fork(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: ThreadForkParams,
    ) -> ApiResult<ThreadIdReply> {
        let copy = self.copy_history(&p.id, p.entry_id.as_deref(), false).await?;
        let title = self.lock().thread(&p.id)?.rec.shell.title.clone();
        self.hold_late(late);
        let id = self.make_fork(&p.id, copy, title, p.entry_id, None)?;
        Ok(ThreadIdReply { thread_id: id })
    }

    pub(crate) async fn thread_edit_resend(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: ThreadEditResendParams,
    ) -> ApiResult<ThreadIdReply> {
        if p.text.trim().is_empty() {
            return Err(ApiError::bad("the message is empty"));
        }
        match self
            .store
            .entry(&p.id, &p.entry_id)
            .await
            .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?
        {
            Some(Entry::User(_)) => {}
            Some(_) => return Err(ApiError::bad("that is not one of the person's messages")),
            None => {
                self.lock().thread(&p.id)?;
                return Err(ApiError::not_found("no such entry"));
            }
        }
        let attachments = self.resolve_attachments(p.attachments.as_ref()).await?;
        let copy = self.copy_history(&p.id, Some(&p.entry_id), true).await?;
        let title = {
            let mut st = self.lock();
            let t = st.thread(&p.id)?;
            let agent = t.rec.shell.agent_id.clone();
            let title = t.rec.shell.title.clone();
            self.check_agent(&st, &agent)?;
            title
        };
        self.hold_late(late);
        let at = copy.entries.last().and_then(|e| e.id().map(str::to_string));
        let id = self.make_fork(&p.id, copy, format!("{title} (edited)"), at, None)?;
        let mut st = self.lock();
        self.start_run_with(&mut st, &id, p.text, false, attachments);
        Ok(ThreadIdReply { thread_id: id })
    }

    pub(crate) async fn thread_retry_with(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: ThreadRetryWithParams,
    ) -> ApiResult<ThreadIdReply> {
        let (title, agent_name) = {
            let mut st = self.lock();
            self.check_agent(&st, &p.agent_id)?;
            let name = st.agents.iter().find(|a| a.id == p.agent_id).map(|a| a.name.clone()).unwrap_or_default();
            (st.thread(&p.id)?.rec.shell.title.clone(), name)
        };
        let all = self.copy_history(&p.id, None, false).await?;
        let last = all
            .entries
            .iter()
            .rev()
            .find_map(|e| match e {
                Entry::User(u) => Some(u.clone()),
                _ => None,
            })
            .ok_or_else(|| ApiError::conflict("nothing to retry"))?;
        let window = crate::context::model_window(&self.lock(), &p.agent_id, p.model.as_deref());
        crate::context::check_request(window, &last.text, last.attachments.as_deref().unwrap_or_default())?;
        let copy = self.copy_history(&p.id, Some(&last.id), true).await?;
        self.hold_late(late);
        let label = p.model.clone().unwrap_or(agent_name);
        let at = copy.entries.last().and_then(|e| e.id().map(str::to_string));
        let id = self.make_fork(
            &p.id,
            copy,
            format!("{title} · {label}"),
            at,
            Some((p.agent_id.clone(), p.model.filter(|m| !m.is_empty()), p.effort.filter(|e| !e.is_empty()))),
        )?;
        let mut st = self.lock();
        self.start_run_with(&mut st, &id, last.text, false, last.attachments.unwrap_or_default());
        Ok(ThreadIdReply { thread_id: id })
    }
}
