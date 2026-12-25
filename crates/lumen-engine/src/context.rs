//! Owner controls use the normal run lifecycle (budget, permissions, stop, usage).
//! A request is never a receipt. Only provider confirmations change goal/compaction state.
use crate::{
    engine::{ApiError, ApiResult, Engine},
    run::RunSink,
    util::{new_id, now_ms},
};
use lumen_proto::*;
use serde_json::{Value, json};
use std::sync::Arc;

fn notice(message: &str) -> NoticeEntry {
    NoticeEntry { detail: Some(message.into()), ..NoticeEntry::new(new_id("e"), now_ms(), Notice::Context) }
}

impl Engine {
    pub(crate) fn thread_context(self: &Arc<Self>, mut p: ContextParams) -> ApiResult<ContextReply> {
        let mut st = self.lock();
        let tid = p.id.clone();
        if st.bots.is_bot_thread(&tid) {
            return Err(ApiError::bad("Unavailable in bot conversations"));
        }
        let t = st.thread(&tid)?;
        let s = &t.rec.shell;
        let agent = s.agent_id.clone();
        let project = s.project_id.clone();
        let base = base_of(&agent);
        let native = s.can_compact && (matches!(base, "pi" | "opencode") || crate::warm::speaks_acp(base));
        if s.side_of.is_some() || s.schedule_id.is_some() || !(native || matches!(base, "claude" | "codex")) {
            return Err(ApiError::bad("This agent has no context controls"));
        }
        let mut reply = t.rec.context_options.clone();
        reply.resumable = !t.rec.brief
            && !t.rec.fork_session
            && t.rec.session.is_some()
            && t.rec.session_agent.as_ref() == Some(&agent);
        if !reply.resumable {
            reply.objective = None;
            reply.status = None;
        }
        if p.action == "get" {
            return Ok(reply);
        }
        if t.run.is_some()
            || t.busy
            || !t.rec.asked.is_empty()
            || !t.rec.queue.is_empty()
            || s.waiting_on.is_some()
            || matches!(s.attention.kind, AttentionKind::Request | AttentionKind::Question)
        {
            return Err(ApiError::conflict("Finish this turn and resolve pending requests first"));
        }
        if p.action == "window" && base == "claude" {
            // Claude's minimum for manual overrides is independent of the model size.
            if p.window.is_some_and(|w| w < 100_000 || s.context.as_ref().is_some_and(|c| w > c.size)) {
                return Err(ApiError::bad("Choose at least 100,000 tokens within the model’s context window"));
            }
            t.rec.shell.compact_window = None;
            t.rec.context_options.window = p.window;
            reply.window = p.window;
            st.emit_shell(&self.store, &tid, true);
            return Ok(reply);
        }
        let label = match p.action.as_str() {
            "compact" if reply.resumable => "Compaction requested",
            "set" if base == "codex" && !t.rec.brief && !t.rec.fork_session => {
                let goal = p.objective.as_deref().unwrap_or_default().trim();
                if goal.is_empty() || goal.chars().count() > 4000 {
                    return Err(ApiError::bad("A goal needs 1–4,000 characters"));
                }
                p.objective = Some(goal.to_owned());
                "Goal requested"
            }
            "pause" | "resume" | "clear" if base == "codex" && reply.resumable => "Goal change requested",
            _ => return Err(ApiError::bad("This action needs a supported session")),
        };
        self.check_agent(&st, &agent)?;
        self.budget_refusal(&st, project.as_deref())?;
        let text = if base == "claude" { "/compact" } else { "" };
        self.start_run_lead(&mut st, &tid, text.into(), notice(label));
        // The driver cannot inspect the run until we release this lock.
        st.thread(&tid)?.run.as_mut().ok_or_else(|| ApiError::conflict("Could not start"))?.control = Some(p);
        Ok(reply)
    }
}

pub(crate) fn codex_control(p: &ContextParams, id: &str) -> (&'static str, Value) {
    let mut args = json!({"threadId":id});
    let method = match p.action.as_str() {
        "compact" => "thread/compact/start",
        "clear" => "thread/goal/clear",
        _ => {
            args["status"] = json!(if p.action == "pause" { "paused" } else { "active" });
            if p.action == "set" {
                args["objective"] = json!(p.objective);
            }
            "thread/goal/set"
        }
    };
    (method, args)
}

impl RunSink {
    pub(crate) fn control(&self) -> Option<ContextParams> {
        self.with(|_, st| st.threads[self.thread_id()].run.as_ref()?.control.clone()).flatten()
    }
    pub(crate) fn offer_compact(&self, available: bool) {
        let tid = self.thread_id();
        self.with(|e, st| {
            let Some(t) = st.threads.get_mut(tid) else { return };
            let available = available && !t.rec.brief && t.rec.session.is_some()
                && t.rec.session_agent.as_ref() == Some(&t.rec.shell.agent_id);
            if t.rec.shell.can_compact != available {
                t.rec.shell.can_compact = available;
                st.emit_shell(&e.store, tid, true);
            }
        });
    }
    pub(crate) fn auto_window(&self) -> Option<u64> {
        self.with(|_, st| st.threads[self.thread_id()].rec.context_options.window).flatten()
    }
    pub(crate) fn compact_window(&self, limit: Option<u64>) {
        let tid = self.thread_id();
        self.with(|e, st| {
            let Some(t) = st.threads.get_mut(tid) else { return };
            if !t.rec.brief && t.rec.shell.compact_window != limit {
                t.rec.shell.compact_window = limit;
                st.emit_shell(&e.store, tid, true);
            }
        });
    }
    pub(crate) fn compacting(&self, active: bool) {
        let tid = self.thread_id();
        self.with(|e, st| {
            let Some(run) = st.threads.get_mut(tid).and_then(|t| t.run.as_mut()) else { return };
            if run.compacting != active {
                run.compacting = active;
                st.emit_shell(&e.store, tid, false);
            }
        });
    }
    pub(crate) fn compacted(&self, before: Option<u64>) {
        let tid = self.thread_id();
        self.with(|e, st| {
            let Some(t) = st.threads.get_mut(tid) else { return };
            let Some(r) = t.run.as_mut() else { return };
            let related_entry = Some(r.entry.id.clone());
            let context_at = Some(r.context_position());
            r.compacting = false;
            if r.control.as_ref().is_some_and(|p| p.action == "compact") {
                r.confirmed = true;
            }
            Engine::reset_fill(st, tid);
            let label = match before {
                Some(n) => format!("Context compacted · {n} tokens before"),
                None => "Context compacted".to_owned(),
            };
            st.add_entry(tid, Entry::Notice(NoticeEntry { related_entry, context_at, ..notice(&label) }));
            st.emit_shell(&e.store, tid, true);
        });
    }
    pub(crate) fn reported_goal(&self, goal: Option<&Value>) {
        let tid = self.thread_id();
        self.with(|e, st| {
            let Some(t) = st.threads.get_mut(tid) else { return };
            let (objective, status) = match goal {
                Some(g) => {
                    let (Some(o), Some(s)) = (g["objective"].as_str(), g["status"].as_str()) else { return };
                    (Some(o.to_owned()), Some(s.to_owned()))
                }
                None => (None, None),
            };
            if let Some(r) = t.run.as_mut()
                && let Some(p) = &r.control
            {
                r.confirmed |= match p.action.as_str() {
                    "clear" => goal.is_none(),
                    "set" => objective == p.objective,
                    "pause" => status.as_deref() == Some("paused"),
                    "resume" => status.as_deref() == Some("active"),
                    _ => false,
                };
            }
            let c = &mut t.rec.context_options;
            if c.objective == objective && c.status == status {
                return;
            }
            c.objective = objective;
            c.status = status;
            let label = format!("Goal {}", c.status.as_deref().unwrap_or("cleared"));
            st.add_entry(tid, Entry::Notice(notice(&label)));
            st.emit_shell(&e.store, tid, true);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn handoff_preserves_prompt_and_scopes_image_references() {
        let file = Attachment {
            id: "photo".into(),
            kind: AttachmentKind::Image,
            name: "private.png".into(),
            mime: "image/png".into(),
            size: 2048,
        };
        let mut u = UserEntry::new("entry".into(), 1, "猫".repeat(2000));
        u.attachments = Some(vec![file.clone()]);
        let history = [Entry::User(u)];
        let prompt = "Keep this prompt 📝";
        assert!(check_request(Some(2048), prompt, std::slice::from_ref(&file)).is_err());
        assert!(check_request(None, prompt, std::slice::from_ref(&file)).is_ok());
        let budget = allowance(Some(8192), prompt, &[file]);
        let handoff = crate::fork::fitted_briefing(&history, prompt, budget, true);
        assert!(handoff.ends_with(prompt));
        assert!(handoff.contains("entryId=entry, imageId=photo"));
        assert!(!handoff.contains("private.png"));
        assert!(!crate::fork::fitted_briefing(&history, prompt, budget, false).contains("imageId"));
        assert_eq!(crate::fork::fitted_briefing(&history, prompt, 0, true), prompt);
        assert_eq!(allowance(Some(2048), prompt, &[]), 0);
    }

    #[test]
    fn pause_does_not_replace_the_objective_or_reset_usage() {
        let mut p = ContextParams {
            id: "local".into(),
            action: "pause".into(),
            objective: Some("ignored".into()),
            window: None,
        };
        assert_eq!(codex_control(&p, "session"), ("thread/goal/set", json!({"threadId":"session","status":"paused"})));
        p.action = "compact".into();
        assert_eq!(codex_control(&p, "session"), ("thread/compact/start", json!({"threadId":"session"})));
    }
}

// Use a measured window for the selected instance/model, never the last model's meter.
pub(crate) fn window(st: &crate::engine::State, tid: &str) -> Option<u64> {
    let t = st.threads.get(tid)?;
    let s = &t.rec.shell;
    s.context.as_ref().map(|c| c.size).filter(|n| *n > 0).or_else(|| model_window(st, &s.agent_id, s.model.as_deref()))
}

pub(crate) fn model_window(st: &crate::engine::State, agent: &str, model: Option<&str>) -> Option<u64> {
    let model = model.or_else(|| st.agents.iter().find(|a| a.id == agent)?.default_model.as_deref())?;
    st.threads
        .values()
        .map(|r| &r.rec.shell)
        .filter(|r| r.agent_id == agent && r.model.as_deref() == Some(model))
        .filter_map(|r| r.context.as_ref().map(|c| c.size))
        .filter(|size| *size > 0)
        .min()
}

// Conservative history allowance in UTF-8 bytes. The new prompt and attachments never get cut.
pub(crate) fn allowance(window: Option<u64>, text: &str, files: &[Attachment]) -> usize {
    let size = window.unwrap_or(32_768);
    let reserve = (size / 4).max(2048);
    size.saturating_sub(reserve)
        .saturating_sub(text.len() as u64)
        .saturating_sub(file_cost(files))
        .saturating_sub(512)
        .min(crate::fork::BRIEF_BYTES as u64) as usize
}

fn file_cost(files: &[Attachment]) -> u64 {
    files.iter().map(|f| if f.kind == AttachmentKind::Image { 2048 } else { 128 }).sum()
}

pub(crate) fn preflight(st: &crate::engine::State, tid: &str, text: &str, files: &[Attachment]) -> ApiResult<()> {
    check_request(window(st, tid), text, files)
}

pub(crate) fn check_request(window: Option<u64>, text: &str, files: &[Attachment]) -> ApiResult<()> {
    if let Some(size) = window {
        let estimate = (text.chars().count() as u64).div_ceil(4) + file_cost(files);
        if estimate >= size {
            return Err(ApiError::bad(
                "This message and its attachments alone may exceed the model window. Choose a larger model or shorten the request.",
            ));
        }
    }
    Ok(())
}
