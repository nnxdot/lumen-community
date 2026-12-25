//! Archive, tags and folders (PROTOCOL-2.md, "Archive, tags and folders"; round 9). A thread is archived by hand or
//! by the clock (Settings' `autoArchive`), carries tags, and sits in a named folder of its project's list. The rule of
//! what archives itself is the current Lumen's (`Host.due_for_archiving` in its engine): only a finished thread with
//! nothing waiting, never a pinned one, and one brought back stays until something new happens in it.

use lumen_proto::*;

use crate::{
    engine::{ApiError, ApiResult, Engine, State, ThreadRt},
    util::now_ms,
};

const DAY: i64 = 86_400_000;
/// A tag or a folder's name, at most this many characters.
pub(crate) const NAME_MAX: usize = 40;
/// A thread carries at most this many tags.
pub(crate) const TAGS_MAX: usize = 12;

/// A tag as kept: lower case, no `#`, spaces as dashes (as the current Lumen's `normalizedTag`).
pub(crate) fn tag_of(t: &str) -> String {
    let t = t.trim().trim_matches('#').trim().to_lowercase();
    t.split_whitespace().collect::<Vec<_>>().join("-")
}

/// The tags a `thread.update` gives, as kept: each one made a tag, empty ones and repeats dropped.
pub(crate) fn tags_of(given: &[String]) -> ApiResult<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for t in given {
        let t = tag_of(t);
        if t.is_empty() || out.contains(&t) {
            continue;
        }
        if t.chars().count() > NAME_MAX || t.chars().any(char::is_control) {
            return Err(ApiError::bad(format!("tags: each at most {NAME_MAX} characters on one line")));
        }
        out.push(t);
    }
    if out.len() > TAGS_MAX {
        return Err(ApiError::bad(format!("tags: at most {TAGS_MAX}")));
    }
    Ok(out)
}

/// A folder's name as kept, or `None` for "no folder".
pub(crate) fn folder_of(f: &str) -> ApiResult<Option<String>> {
    let f = f.trim();
    if f.is_empty() {
        return Ok(None);
    }
    if f.chars().count() > NAME_MAX || f.chars().any(char::is_control) {
        return Err(ApiError::bad(format!("folder: at most {NAME_MAX} characters on one line")));
    }
    Ok(Some(f.to_string()))
}

/// Its agent works or waits on the person, or messages wait for it: it is not done with.
fn busy(t: &ThreadRt) -> bool {
    let s = &t.rec.shell;
    t.run.is_some() || t.busy || !t.rec.queue.is_empty() || matches!(s.run, RunState::Working | RunState::Waiting)
}

/// May it be archived by hand now? Not while its agent works or waits on the person.
pub(crate) fn may_archive(t: &ThreadRt) -> ApiResult<()> {
    if t.run.is_some() || matches!(t.rec.shell.run, RunState::Working | RunState::Waiting) {
        return Err(ApiError::conflict("it can be archived once its agent has finished"));
    }
    Ok(())
}

/// Whether the rule archives it at `now`; `Some(at)`: not yet, but at `at` if nothing changes.
fn due(rule: AutoArchive, t: &ThreadRt, now: i64) -> Result<bool, i64> {
    let s = &t.rec.shell;
    let finished = matches!(s.attention.kind, AttentionKind::Finished | AttentionKind::Review | AttentionKind::Failure | AttentionKind::Stopped);
    if s.archived || s.pinned || !finished || t.rec.next_ord == 0 || busy(t) || s.snoozed_until.is_some() {
        return Ok(false);
    }
    // Brought back by hand: not again until something new happens in it.
    if t.rec.unarchived_at.is_some_and(|at| at >= s.updated_at) {
        return Ok(false);
    }
    match rule {
        AutoArchive::Off => Ok(false),
        // Its reply seen: a device left it after it finished, or it was marked done.
        AutoArchive::WhenDone => Ok(t.rec.seen_at.max(t.rec.done_at).is_some_and(|at| at >= s.attention.at)),
        AutoArchive::AfterDays { days } => {
            let at = s.updated_at + i64::from(days) * DAY;
            if now >= at { Ok(true) } else { Err(at) }
        }
    }
}

fn can_complete(t: &ThreadRt, merged: bool) -> bool {
    let s = &t.rec.shell;
    !busy(t) && !t.rec.draft.as_deref().is_some_and(|d| !d.trim().is_empty())
        && !s.done && !s.archived && !s.pinned && s.side_of.is_none()
        && s.run == RunState::Idle && s.snoozed_until.is_none() && s.waiting_on.is_none()
        && s.agent_wait.is_none() && s.queued == 0 && s.schedule_id.is_none()
        && t.rec.asked.is_empty() && s.attention.pending_id.is_none() && t.rec.context_options.status.as_deref() != Some("active")
        && (s.attention.kind == AttentionKind::Finished || (merged && s.attention.kind == AttentionKind::Review))
        && !t.rec.unarchived_at.is_some_and(|at| at >= s.updated_at)
}

impl Engine {
    // Only react to a confirmed transition. Leaving a merged PR on a shell must never
    // complete later work on that thread. The caller holds the lock and publishes the shell.
    pub(crate) fn complete_merged(&self, st: &mut State, tid: &str) {
        if !st.settings.auto_done.is_some_and(|a| a.merged) || st.bots.is_bot_thread(tid) {
            return;
        }
        if let Some(t) = st.threads.get_mut(tid) && can_complete(t, true) {
            t.rec.shell.done = true;
            t.rec.done_at = Some(self.clock.now());
            self.snooze.notify_one();
        }
    }

    /// Archives what the setting says is done with, and says when it next must look (the snooze timer's next wake).
    pub(crate) fn archive_due(&self) -> Option<Time> {
        let now = self.clock.now();
        let mut st = self.lock();
        let rule = st.settings.auto_archive;
        let days = st.settings.auto_done.map_or(0, |a| a.days);
        if rule.is_off() && days == 0 {
            return None;
        }
        let mut next: Option<Time> = None;
        if days > 0 {
            // A new run can finish without waking the timer. Bound the recheck in that case.
            let mut wake = now + 3_600_000;
            let mut complete = Vec::new();
            for (tid, t) in &st.threads {
                if !can_complete(t, false) || st.bots.is_bot_thread(tid) {
                    continue;
                }
                let at = t.rec.shell.updated_at.saturating_add(i64::from(days) * DAY);
                if at <= now {
                    complete.push(tid.clone());
                } else {
                    wake = wake.min(at);
                }
            }
            for tid in complete {
                if let Some(t) = st.threads.get_mut(&tid) {
                    t.rec.shell.done = true;
                    t.rec.done_at = Some(now);
                }
                st.emit_shell(&self.store, &tid, true);
            }
            next = Some(wake);
        }
        let mut hit = Vec::new();
        for t in st.threads.values() {
            if st.bots.is_bot_thread(&t.rec.shell.id) || t.rec.shell.side_of.is_some() {
                continue;
            }
            match due(rule, t, now) {
                Ok(true) => hit.push(t.rec.shell.id.clone()),
                Ok(false) => {}
                Err(at) => next = Some(next.map_or(at, |n| n.min(at))),
            }
        }
        for tid in hit {
            if let Some(t) = st.threads.get_mut(&tid) {
                t.rec.shell.archived = true;
            }
            st.emit_shell(&self.store, &tid, true);
        }
        next
    }

    /// `folder.rename`: every thread of the project in folder `name` goes to folder `to` (`""`: out of it).
    pub(crate) fn folder_rename(&self, p: FolderRenameParams) -> ApiResult<CountReply> {
        let to = folder_of(&p.to)?;
        let name = p.name.trim().to_string();
        let mut st = self.lock();
        if !st.projects.contains_key(&p.project_id) {
            return Err(ApiError::not_found("no such project"));
        }
        let hit: Vec<Id> = st
            .threads
            .values()
            .filter(|t| t.rec.shell.project_id.as_deref() == Some(p.project_id.as_str()) && t.rec.shell.folder.as_deref() == Some(name.as_str()))
            .map(|t| t.rec.shell.id.clone())
            .collect();
        if hit.is_empty() {
            return Err(ApiError::not_found("no such folder"));
        }
        for tid in &hit {
            if let Some(t) = st.threads.get_mut(tid) {
                t.rec.shell.folder = to.clone();
            }
            st.emit_shell(&self.store, tid, true);
        }
        Ok(CountReply { count: hit.len() as u32 })
    }

    /// A device left the thread: what it showed was seen (for `whenDone`), and the clock looks again.
    pub(crate) fn thread_seen(&self, tid: &str) {
        let mut st = self.lock();
        if let Some(t) = st.threads.get_mut(tid) {
            t.rec.seen_at = Some(now_ms());
            if !st.settings.auto_archive.is_off() {
                self.store.put_thread(&st.threads[tid].rec);
                drop(st);
                self.snooze.notify_one();
            }
        }
    }
}

/// `thread.update`'s filing fields on one thread, under the engine's lock. True when the shell changed.
pub(crate) fn update(st: &mut State, p: &ThreadUpdateParams, tags: Option<Vec<String>>, folder: Option<Option<String>>) -> ApiResult<bool> {
    let t = st.thread(&p.id)?;
    if p.archived == Some(true) && !t.rec.shell.archived {
        may_archive(t)?;
    }
    if folder.as_ref().is_some_and(Option::is_some) && t.rec.shell.project_id.is_none() {
        return Err(ApiError::bad("folder: only a project's threads go in folders"));
    }
    let mut changed = false;
    let s = &mut t.rec.shell;
    if let Some(a) = p.archived
        && a != s.archived
    {
        s.archived = a;
        if !a {
            t.rec.unarchived_at = Some(now_ms());
        }
        changed = true;
    }
    if let Some(tags) = tags {
        changed |= t.rec.shell.tags != tags;
        t.rec.shell.tags = tags;
    }
    if let Some(f) = folder {
        changed |= t.rec.shell.folder != f;
        t.rec.shell.folder = f;
    }
    Ok(changed)
}
