//! Undo This Turn (PROTOCOL-2.md, "Undo This Turn"; the current Lumen's `undo_and_rewind`, `rewind_to` and
//! `archive_undone`). The turn a message of the person's started, and every turn after it, leave the thread and what
//! its agent remembers; every message is kept on a branch beside it; the files go back from that message's own
//! checkpoint, only into the checkout it was taken in; the message's words go back into the message box.
//!
//! No agent can take turns out of a session it resumes, so the thread's agent gets a new session, briefed with what is
//! left (`brief`), and the branch carries the old session on.

use std::sync::Arc;

use lumen_proto::*;
use rusqlite::params;

use crate::{
    checkpoint::{place_of, toplevel},
    engine::{ApiError, ApiResult, Engine, Late, State, ThreadRt},
    store::{Store, ThreadRecord},
    util::{new_id, now_ms},
};

const DAY: i64 = 86_400_000;
/// A branch Undo This Turn left archives itself this long after the undo (the current Lumen's `UNDONE_DAYS`).
pub const UNDONE_ARCHIVE: i64 = 7 * DAY;
/// What a branch's title ends with.
pub const UNDONE: &str = " (undone)";

/// The branch's title: the thread's, ending with " (undone)" once.
pub fn branch_title(title: &str) -> String {
    if title.ends_with(UNDONE) { title.to_string() } else { format!("{title}{UNDONE}") }
}

impl Store {
    /// A thread's entries with a position below `below`, oldest first, with their positions.
    pub async fn entries_at(&self, thread_id: &str, below: i64) -> rusqlite::Result<Vec<(i64, Entry)>> {
        let tid = thread_id.to_string();
        self.read(move |db| {
            let mut st = db.prepare_cached("SELECT ord, json FROM entries WHERE thread_id=?1 AND ord<?2 ORDER BY ord")?;
            let rows = st.query_map(params![tid, below], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
            let mut out = Vec::new();
            for row in rows {
                let (ord, json) = row?;
                if let Ok(e) = serde_json::from_str::<Entry>(&json) {
                    out.push((ord, e));
                }
            }
            Ok(out)
        })
        .await
    }

    /// The undo on disk, in one transaction: the branch and a copy of every entry of `source` below `end` (what was
    /// said of them, for search, and their checkpoints too), then `source` without its entries from `from` to `end`,
    /// and its record. A crash leaves the undo whole or not done.
    pub fn rewind(&self, source: &ThreadRecord, branch: &ThreadRecord, from: i64, end: i64) {
        let (src, br) = (source.shell.id.clone(), branch.shell.id.clone());
        let src_json = serde_json::to_string(source).expect("thread serializes");
        let br_json = serde_json::to_string(branch).expect("thread serializes");
        self.write(move |db| {
            let put = "INSERT INTO threads(id, json) VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET json=excluded.json";
            db.prepare_cached(put)?.execute(params![br, br_json])?;
            db.prepare_cached(
                "INSERT OR REPLACE INTO entries(thread_id, id, ord, json)
                 SELECT ?1, id, ord, json FROM entries WHERE thread_id=?2 AND ord<?3",
            )?
            .execute(params![br, src, end])?;
            db.prepare_cached(
                "INSERT INTO said(text, thread_id, entry_id, at)
                 SELECT text, ?1, entry_id, at FROM said WHERE thread_id=?2
                   AND entry_id IN (SELECT id FROM entries WHERE thread_id=?2 AND ord<?3)",
            )?
            .execute(params![br, src, end])?;
            db.prepare_cached(
                "INSERT OR IGNORE INTO checkpoint_users(id, thread_id) SELECT id, ?1 FROM checkpoint_users WHERE thread_id=?2",
            )?
            .execute(params![br, src])?;
            db.prepare_cached(
                "DELETE FROM said WHERE thread_id=?1
                   AND entry_id IN (SELECT id FROM entries WHERE thread_id=?1 AND ord>=?2 AND ord<?3)",
            )?
            .execute(params![src, from, end])?;
            db.prepare_cached("DELETE FROM entries WHERE thread_id=?1 AND ord>=?2 AND ord<?3")?
                .execute(params![src, from, end])?;
            db.prepare_cached(put)?.execute(params![src, src_json])?;
            Ok(())
        });
    }
}

/// What a turn's undo starts at, where it is, and the words it said: the person's message, or (r26-helpers, C6) the
/// `helpers-told` notice that started a wake turn, a turn of its own with no words of hers.
struct Prompt {
    ord: i64,
    id: Id,
    text: String,
    checkpoint: Option<String>,
}

/// r26-helpers (C6): the entry that starts a turn: her message, or a wake turn's notice.
fn turn_start(ord: i64, e: &Entry) -> Option<Prompt> {
    match e {
        Entry::User(u) => Some(Prompt { ord, id: u.id.clone(), text: u.text.clone(), checkpoint: u.checkpoint.clone() }),
        Entry::Notice(n) if n.notice == Notice::HelpersTold => {
            Some(Prompt { ord, id: n.id.clone(), text: String::new(), checkpoint: n.checkpoint.clone() })
        }
        _ => None,
    }
}

/// r26-helpers (C6): whether an entry starts a turn of its own (her message, or a wake turn's notice).
pub fn starts_turn(e: &Entry) -> bool {
    turn_start(0, e).is_some()
}

impl Engine {
    /// `thread.undoTurn`.
    pub(crate) async fn thread_undo_turn(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: ThreadUndoTurnParams,
    ) -> ApiResult<ThreadUndoTurnReply> {
        let below = {
            let mut st = self.lock();
            let bot = st.bots.is_bot_thread(&p.id);
            let t = st.thread(&p.id)?;
            if bot {
                return Err(ApiError::conflict("a bot's chat keeps its turns"));
            }
            if t.run.is_some() || matches!(t.rec.shell.run, RunState::Working | RunState::Waiting) {
                return Err(ApiError::conflict("the thread is working: stop it or wait for it first"));
            }
            if t.busy {
                return Err(ApiError::conflict("the thread is busy with another change"));
            }
            // Taken for the whole undo: nothing starts in it meanwhile (a message sent is queued), and a second undo,
            // a git operation or a delete is refused.
            t.busy = true;
            t.rec.next_ord
        };
        let r = self.undo_turn_inner(late, &p, below).await;
        if let Some(t) = self.lock().threads.get_mut(&p.id) {
            t.busy = false;
        }
        // The thread is free: a message sent meanwhile goes now (as after any git operation).
        self.end_git_op(&p.id).await;
        r
    }

    async fn undo_turn_inner(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: &ThreadUndoTurnParams,
        below: i64,
    ) -> ApiResult<ThreadUndoTurnReply> {
        let all = self.store.entries_at(&p.id, below).await.map_err(internal)?;
        // r26-helpers (C6): a wake turn is a turn of its own: it is undone alone from its notice, and it is the last turn
        // when it came last (before, a wake turn was folded into her turn before it).
        let prompt = match &p.entry_id {
            Some(id) => match all.iter().find(|(_, e)| e.id() == Some(id.as_str())) {
                Some((ord, e)) => {
                    turn_start(*ord, e).ok_or_else(|| ApiError::bad("that is not one of the person's messages"))?
                }
                None => return Err(ApiError::not_found("that message is not in this thread")),
            },
            None => all
                .iter()
                .rev()
                .find_map(|(ord, e)| turn_start(*ord, e))
                .ok_or_else(|| ApiError::not_found("nothing to undo: no message of yours in this thread"))?,
        };
        let turns = all.iter().filter(|(ord, e)| *ord >= prompt.ord && starts_turn(e)).count() as u32;

        // The files first: when they would go back and cannot, nothing changes, the conversation neither.
        let folder = self.thread_folder(&self.lock(), &p.id);
        let mut files = UndoFiles::NoCheckpoint;
        let mut restore = None;
        if let Some(commit) = prompt.checkpoint.clone() {
            let place = self.store.checkpoint_place(&commit).await.map_err(internal)?;
            let here = place_of(&folder);
            let same = place.as_deref().is_some_and(|p| crate::engine::same_path(p, &here));
            if !same {
                files = UndoFiles::Elsewhere;
            } else {
                if toplevel(&folder).await.is_none() {
                    return Err(ApiError::conflict("the folder is not a git repository any more"));
                }
                {
                    let st = self.lock();
                    let other = st.threads.iter().any(|(id, o)| {
                        id != &p.id
                            && o.run.is_some()
                            && crate::engine::same_path(&place_of(&self.thread_folder(&st, id)), &here)
                    });
                    if other {
                        return Err(ApiError::conflict("another thread is working in this folder"));
                    }
                }
                restore = Some(self.restore_to_saying(late, &p.id, &folder, &commit, &prompt.id, false).await?);
                files = UndoFiles::Restored;
            }
        }

        self.hold_late(late);
        let mut st = self.lock();
        let (branch_id, draft) = self.rewind_to(&mut st, &p.id, &prompt, below)?;
        // What it did, in the thread: where the turns are kept, and the files' restore to undo.
        let notice = NoticeEntry {
            detail: Some(branch_id.clone()),
            restore_id: restore.as_ref().map(|r| r.id.clone()),
            ..NoticeEntry::new(new_id("e"), now_ms(), Notice::TurnUndone)
        };
        st.add_entry(&p.id, Entry::Notice(notice));
        st.emit(Event::EntriesReset(EntriesResetEvent { thread_id: p.id.clone() }));
        st.emit_shell(&self.store, &branch_id, false);
        st.emit_shell(&self.store, &p.id, false);
        drop(st);
        // The branch archives itself a week on: the one timer looks.
        self.snooze.notify_one();
        Ok(ThreadUndoTurnReply { branch_id, turns, files, restore, draft })
    }

    /// The conversation goes back: the branch is made with every entry below `end`, and the thread keeps those
    /// before the prompt (and anything after `end`: the restore's notice). Its agent's session goes to the branch.
    fn rewind_to(&self, st: &mut State, tid: &str, prompt: &Prompt, end: i64) -> ApiResult<(Id, Option<String>)> {
        let now = now_ms();
        let t = st.thread(tid)?;
        let id = new_id("t");
        let mut shell = t.rec.shell.clone();
        shell.id = id.clone();
        shell.title = branch_title(&t.rec.shell.title);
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
        shell.archived = false;
        shell.pr = None;
        shell.waiting_on = None;
        shell.quiet_since = None;
        shell.forked_from = Some(ForkedFrom { thread_id: tid.to_string(), entry_id: Some(prompt.id.clone()) });
        shell.undone_at = Some(now);
        let mut branch = ThreadRecord::new(shell);
        // The branch carries the agent's session on: what was said there is what that session holds.
        branch.session = t.rec.session.clone();
        branch.context_options = t.rec.context_options.clone();
        branch.image_ord = t.rec.image_ord.take();
        t.rec.context_options.status = None;
        t.rec.context_options.objective = None;
        branch.session_agent = t.rec.session_agent.clone();
        branch.fork_session = t.rec.fork_session;
        branch.brief = t.rec.brief;
        branch.memory = t.rec.memory.clone();
        branch.next_ord = end;
        branch.last_text = t.rec.last_text.clone();
        branch.worktree_sub = t.rec.worktree_sub.clone();
        branch.worktree_commit = t.rec.worktree_commit.clone();

        // This thread: what came before the prompt, and a new session briefed with that.
        let has_before = t.rec.next_ord > 0 && prompt.ord > 0;
        t.rec.session = None;
        t.rec.session_agent = None;
        t.rec.fork_session = false;
        t.rec.brief = has_before;
        t.rec.memory = Default::default();
        t.rec.helpers_note = None;
        t.rec.shell.memory_given = None;
        t.rec.shell.memory_left = 0;
        t.rec.shell.context = None;
        t.rec.shell.attention = Attention::none(now);
        t.rec.shell.done = false;
        t.rec.shell.updated_at = now;
        let words = prompt.text.clone();
        let draft = (!words.trim().is_empty() && t.rec.draft.as_deref().is_none_or(|d| d.trim().is_empty())).then(|| {
            t.rec.draft = Some(words.clone());
            words
        });
        self.store.rewind(&t.rec, &branch, prompt.ord, end);
        st.threads.insert(id.clone(), ThreadRt { rec: branch, run: None, busy: false });
        Ok((id, draft))
    }

    /// The archive's clock for the branches Undo This Turn left: each one due archives now; says when the next is
    /// due. The one snooze timer calls it.
    pub(crate) fn undone_due(&self) -> Option<Time> {
        let now = self.clock.now();
        let mut st = self.lock();
        let mut next: Option<Time> = None;
        let mut hit = Vec::new();
        for t in st.threads.values() {
            match undone_due(t, now) {
                Ok(true) => hit.push(t.rec.shell.id.clone()),
                Ok(false) => {}
                Err(at) => next = Some(next.map_or(at, |n: Time| n.min(at))),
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
}

/// Whether a branch Undo This Turn left is due to archive at `now` (`Err(at)`: not yet, but at `at` if nothing
/// changes). Never a pinned one, one archived already or brought back since, one where something was said since the
/// undo, or one at work, waiting or with messages queued.
fn undone_due(t: &ThreadRt, now: Time) -> Result<bool, Time> {
    let s = &t.rec.shell;
    let Some(at) = s.undone_at else { return Ok(false) };
    if s.archived || s.pinned || t.run.is_some() || t.busy || !t.rec.queue.is_empty() {
        return Ok(false);
    }
    if matches!(s.run, RunState::Working | RunState::Waiting) {
        return Ok(false);
    }
    if t.rec.unarchived_at.is_some_and(|u| u >= at) {
        return Ok(false);
    }
    // Something new in it since: a message of the person's started a turn there (the branch's `last_text` changed
    // with it, and its entries grew past what the undo copied).
    if s.updated_at > at {
        return Ok(false);
    }
    let due = at + UNDONE_ARCHIVE;
    if now >= due { Ok(true) } else { Err(due) }
}

fn internal(e: impl std::fmt::Display) -> ApiError {
    ApiError::new(ErrorCode::Internal, e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_branch_title_ends_undone_once() {
        assert_eq!(branch_title("Fix the build"), "Fix the build (undone)");
        assert_eq!(branch_title("Fix the build (undone)"), "Fix the build (undone)");
    }
}
