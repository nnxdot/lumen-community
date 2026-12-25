//! What a person sends while an agent works, and Send Later (PROTOCOL-2.md; the existing Lumen's "Send Later" and
//! `steer`): a message sent with attachments or a time, the agent told now where it can be, a queued message edited
//! or sent now, and one timer for the earliest scheduled message.

use std::{sync::Arc, time::Duration};

use lumen_proto::*;
use tokio::sync::oneshot;

use crate::{
    engine::{ApiError, ApiResult, Engine, Late, QUEUE_CAP},
    util::{new_id, now_ms},
};

pub(crate) struct PendingReply {
    pub tid: Id,
    pub digest: [u8;32],
    pub tx: oneshot::Sender<Id>,
}

/// r27-steer (Sam's 90): the feature that says a queued message with pictures or files is steered in by Send now.
pub const STEER_FILES: &str = "steer-files";

/// r27-steer (Sam's 97): every agent is steered while it works: told mid-reply where it takes words, otherwise its
/// reply ends quietly and its session goes on with her words. Send now never stops a reply ("Stop and send" is gone).
pub const STEER_ALL: &str = "steer-all";

/// r27-steer (97): what the agent is told first in a turn that carries on a reply ended for her words.
pub const STEERED_NOTE: &str = "(Lumen: the person sent the message below while you were working, so your reply stopped where it stood. What you did and said is all still in this conversation, and anything you had running was stopped. Read their message, then carry on with it in mind.)";

/// r27-steer (97): why a command or tool call open in a reply ended for her words stopped.
pub const CUT_FOR_WORDS: &str = "Stopped when your message went in; the agent carried on from there.";

/// r27-steer (97): how long a turn that carries on a reply waits for the ended turn's program to let go of the session.
pub const LET_GO: Duration = Duration::from_secs(8);

/// r27-steer (97): who waits for a run's task to be over, by (thread, run).
fn gone_waiters() -> std::sync::MutexGuard<'static, std::collections::HashMap<(String, u64), Vec<oneshot::Sender<()>>>>
{
    static W: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<(String, u64), Vec<oneshot::Sender<()>>>>,
    > = std::sync::OnceLock::new();
    W.get_or_init(Default::default).lock().unwrap_or_else(|p| p.into_inner())
}

/// r27-steer (97): hears when a run's task is over (its program ended). Asked while the run is still the thread's.
pub(crate) fn when_gone(tid: &str, run: u64) -> oneshot::Receiver<()> {
    let (tx, rx) = oneshot::channel();
    gone_waiters().entry((tid.to_string(), run)).or_default().push(tx);
    rx
}

/// r27-steer (97): a run's task is over.
pub(crate) fn run_gone(tid: &str, run: u64) {
    for tx in gone_waiters().remove(&(tid.to_string(), run)).unwrap_or_default() {
        let _ = tx.send(());
    }
}

/// r27-steer (97): how her words went into a thread's reply at work.
pub(crate) enum Went {
    /// Told mid-reply (its driver took them): read now, or later (the receiver); where the reply stood.
    Told(Option<oneshot::Receiver<()>>, Option<crate::run::ReplyMark>),
    /// The reply ended quietly where it stood and its session goes on with her words, in a turn of their own.
    Resumed,
    /// Its agent can't be told and has no session to go on in yet (or the thread is a bot's chat): for the reply's end.
    Waits,
    /// Nothing works there now: a plain send.
    Idle,
}

/// r27-steer (97, 98): what became of words steered into a thread (`steer_into`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Steered {
    /// Its agent has them now.
    Now,
    /// In its input: it reads them at its next step.
    Later,
    /// Its reply ended where it stood and goes on with them now.
    Resumed,
    /// For its reply's end.
    Queued,
    /// Nothing works there: nothing was sent.
    Idle,
}

/// A Send Later time is at most this far ahead.
pub const LATER_MOST: i64 = 366 * 24 * 3600 * 1000;
/// How long the engine waits for an agent to say whether it took a message steered in.
const STEER_WAIT: Duration = Duration::from_secs(10);

/// A message for a running agent, and its answer: whether it took it.
pub struct Steer {
    /// Her words, with the files she attached named by their paths (pictures too, with a note to open them): what
    /// an agent that reads only words is given.
    pub text: String,
    /// r27-steer (Sam's 90): the files she attached, for an agent that takes pictures as images (Claude Code).
    pub files: Vec<(Attachment, std::path::PathBuf)>,
    /// Her words alone.
    pub words: String,
    pub reply: SteerReply,
}

impl Steer {
    /// r27-steer: her words with the files named, pictures left out where they go as images (`pictures_apart`).
    pub fn text_with_files(&self, pictures_apart: bool) -> String {
        named(&self.words, &self.files, pictures_apart)
    }
}

/// r27-steer: words with attached files named by their paths, as a message that starts a run names them
/// (`RunCtx::text_with_files`).
fn named(words: &str, files: &[(Attachment, std::path::PathBuf)], pictures_apart: bool) -> String {
    let list: Vec<String> = files
        .iter()
        .filter(|(a, _)| !(pictures_apart && a.kind == AttachmentKind::Image))
        .map(|(a, p)| match a.kind {
            AttachmentKind::Image => format!("- {} {}", crate::proc::display_path(p), crate::agents::PICTURE_NOTE),
            _ => format!("- {}", crate::proc::display_path(p)),
        })
        .collect();
    if list.is_empty() { words.to_string() } else { format!("{words}\n\nAttached files:\n{}", list.join("\n")) }
}

/// r17-steer: what an agent did with a message steered in: refused it, read it now, or has it in its input and reads
/// it later (Claude Code in a tool call of its own reads it at the call's end); the receiver hears when it is read.
pub enum Took {
    No,
    Now,
    Later(oneshot::Receiver<()>),
}

/// The driver's answer to a steer.
pub struct SteerReply(oneshot::Sender<Took>);

impl SteerReply {
    /// Taken now (`true`) or refused.
    pub fn send(self, took: bool) -> Result<(), ()> {
        self.0.send(if took { Took::Now } else { Took::No }).map_err(|_| ())
    }
    /// In its input, read later: the sender says when it is read.
    pub fn later(self) -> oneshot::Sender<()> {
        let (tx, rx) = oneshot::channel();
        let _ = self.0.send(Took::Later(rx));
        tx
    }
}

/// A steer for a driver, and where its answer comes.
fn steer_for(words: String, files: Vec<(Attachment, std::path::PathBuf)>) -> (Steer, oneshot::Receiver<Took>) {
    let (tx, rx) = oneshot::channel();
    (Steer { text: named(&words, &files, false), files, words, reply: SteerReply(tx) }, rx)
}

/// r17-steer: her words as the working agent took them, marked so every device shows they went into its reply; `unread`
/// while it has them in its input and has not read them yet.
fn steered(text: String, unread: bool, attachments: Vec<Attachment>) -> UserEntry {
    let now = now_ms();
    UserEntry {
        steered: Some(now),
        unread: unread.then_some(true),
        attachments: (!attachments.is_empty()).then_some(attachments),
        ..UserEntry::new(new_id("e"), now, text)
    }
}

/// What the engine does with a driver's answer: whether her words went in, and when they will be read.
async fn took(rx: oneshot::Receiver<Took>) -> (bool, Option<oneshot::Receiver<()>>) {
    match tokio::time::timeout(STEER_WAIT, rx).await {
        Ok(Ok(Took::Now)) => (true, None),
        Ok(Ok(Took::Later(read))) => (true, Some(read)),
        _ => (false, None),
    }
}

/// r24-steer: whether a plain send goes to the working agent at once (as a steer where it can take one, else queued
/// for its reply's end with words that say so) rather than waiting in the queue: its turn is held open for its own
/// helpers, it only waits on its sub-agents, or any helper of its works: a sub-agent of its own (in the foreground or
/// the background), a command it left running, a watch, a helper Lumen started beside the thread for it
/// (`spawn_agent`), an agent it started on another computer.
pub(crate) fn takes_now(held: bool, steps: &[Step], waiting: Option<&WaitingOn>) -> bool {
    held || waiting.is_some_and(|w| w.agents > 0) || crate::helpers::live(steps).next().is_some()
}

fn check_at(at: Option<Time>, now: Time) -> ApiResult<Option<Time>> {
    match at {
        None | Some(0) => Ok(None),
        Some(t) if t < 0 => Err(ApiError::bad("at is a time")),
        Some(t) if t > now + LATER_MOST => Err(ApiError::bad("at is at most a year ahead")),
        Some(t) => Ok(Some(t)),
    }
}

impl Engine {
    /// `thread.send`: queued while the agent works or waits, or with a time; otherwise a new run.
    pub(crate) async fn thread_send_full(self: &Arc<Self>, p: ThreadSendParams) -> ApiResult<ThreadSendReply> {
        self.send_with_prediction(false, p, None).await
    }

    pub(crate) async fn send_report(
        self: &Arc<Self>,
        bot: Option<&str>,
        automatic: Option<&str>,
        tid: &str,
        access: Access,
        text: String,
        ticket: Option<oneshot::Sender<Id>>,
    ) -> ApiResult<ThreadSendReply> {
        self.send_checked(false, ThreadSendParams::new(tid.to_owned(), text), None, Some((bot, access, automatic)),ticket,None).await
    }

    pub(crate) async fn send_with_prediction(
        self: &Arc<Self>,
        predict: bool,
        p: ThreadSendParams,
        caller: Option<(&str, u64)>,
    ) -> ApiResult<ThreadSendReply> {
        self.send_checked(predict, p, caller, None,None,None).await
    }

    pub(crate) async fn send_checked(
        self: &Arc<Self>,
        predict: bool,
        p: ThreadSendParams,
        caller: Option<(&str, u64)>,
        report_bot: Option<(Option<&str>, Access, Option<&str>)>,
        ticket: Option<oneshot::Sender<Id>>,
        team_agent: Option<&str>,
    ) -> ApiResult<ThreadSendReply> {
        let attachments = self.resolve_attachments(p.attachments.as_ref()).await?;
        if p.text.trim().is_empty() {
            return Err(ApiError::bad("the message is empty"));
        }
        let at = check_at(p.at, self.clock.now())?;
        // r20-mentions: the models and projects it names; a model this computer can't run is refused before anything goes.
        let mentions = crate::mention_kinds::tidy(p.mentions.clone());
        self.check_mentions(&self.lock(), &mentions)?;
        crate::context::preflight(&self.lock(), &p.id, &p.text, &attachments)?;
        // HELPERS.md (AGENTS-10): a turn held open while the agent's own helpers work takes a message at once.
        // r17-steer: so does a turn that only waits on its own sub-agents (its agent still in it, waiting on their
        // tool call): her message goes to the agent now, as a steer, and the sub-agents keep working.
        // r24-steer (Sam: "i should be able to speak to the main agent while subagents of all kinds work"): and so does
        // a turn any of whose helpers work (`takes_now`), the agent writing beside them or not.
        let held = report_bot.is_none() && at.is_none() && attachments.is_empty() && mentions.is_empty() && {
            let mut st = self.lock();
            let t = st.thread(&p.id)?;
            t.run.as_ref().is_some_and(|r| takes_now(r.held, &r.entry.steps, t.rec.shell.waiting_on.as_ref()))
        };
        let watch_helper = |st: &crate::engine::State| {
            if let Some((owner, run)) = caller {
                crate::wake::watch_again(st, owner, run, &p.id);
            }
        };
        if held {
            watch_helper(&self.lock());
            // r27-steer (97): never ended for it: a plain send doesn't cut a reply (or its helpers) short.
            return Box::pin(self.steer_text(None, ThreadSteerParams { id: p.id, text: p.text }, false)).await;
        }
        let mut st = self.lock();
        if let Some((bot, access, automatic)) = report_bot {
            let t = st.thread(&p.id)?;
            // Under the same lock as insertion. Never steer a running agent,
            // reopen archived work, or deliver to a side chat or bot.
            if team_agent.is_some_and(|expected| t.rec.shell.agent_id != expected || t.run.is_some() || t.busy || !t.rec.queue.is_empty())
                || t.rec.shell.access != access
                || t.rec.shell.archived
                || t.rec.shell.side_of.is_some()
                || st.bots.is_bot_thread(&p.id)
                || automatic.is_some_and(|name| crate::account::named_destination(&st,name)!=Some((p.id.clone(),access)))
                || bot.is_some_and(|id|st.bots.paused || !st.bots.rec(id).is_some_and(|r| r.bot.on))
            {
                return Err(ApiError::bad("The bot or destination thread is unavailable."));
            }
        }
        let t = st.thread(&p.id)?;
        // Round 9: a message to an archived thread brings it back (filing.rs); the shell goes with the run or the queue.
        if t.rec.shell.archived {
            t.rec.shell.archived = false;
            t.rec.unarchived_at = Some(now_ms());
        }
        if at.is_none() && t.run.is_none() && !t.busy {
            let agent = t.rec.shell.agent_id.clone();
            let project = t.rec.shell.project_id.clone();
            // r20-mentions, the rule: a message that begins with model mentions is for those helpers alone.
            if attachments.is_empty() && crate::mention_kinds::for_helpers_only(&p.text, &mentions) {
                self.budget_refusal(&st, project.as_deref())?;
                self.helpers_only(&mut st, &p.id, p.text, mentions)?;
                return Ok(ThreadSendReply { queued: false });
            }
            self.check_agent(&st, &agent)?;
            self.budget_refusal(&st, project.as_deref())?;
            watch_helper(&st);
            self.start_run_inner(&mut st, &p.id, p.text, false, attachments, mentions, None, None, vec![], predict);
            if let Some(tx)=ticket && let Some(id)=st.threads[&p.id].rec.active_entry.clone(){let _=tx.send(id);}
            return Ok(ThreadSendReply { queued: false });
        }
        if t.rec.queue.len() >= QUEUE_CAP {
            return Err(ApiError::conflict("the queue is full"));
        }
        let qid=new_id("u");
        let pending=ticket.map(|tx|PendingReply{tid:p.id.clone(),digest:crate::remote::sha256(p.text.as_bytes()),tx});
        t.rec.queue.push(QueuedMessage {
            prompt_suggestion: predict && at.is_none(),
            id: qid.clone(),
            at: now_ms(),
            text: p.text,
            send_at: at,
            attachments: (!attachments.is_empty()).then_some(attachments),
            mentions: (!mentions.is_empty()).then_some(mentions),
        });
        if at.is_some() {
            // A send ends a hold after Stop (as Lumen).
            t.rec.held = false;
        }
        if let Some(watch)=pending {
            st.tools.reply_tickets.retain(|_,v|!v.tx.is_closed());
            st.tools.reply_tickets.insert(qid,watch);
        }
        watch_helper(&st);
        self.queue_changed(&mut st, &p.id);
        if at.is_some() {
            self.snooze.notify_one();
        }
        Ok(ThreadSendReply { queued: true })
    }

    /// Sends the queue and the shell, keeps them, and starts a message that may go now.
    pub(crate) fn queue_changed(self: &Arc<Self>, st: &mut crate::engine::State, tid: &str) {
        let Some(t) = st.threads.get_mut(tid) else { return };
        t.rec.shell.queued = t.rec.queue.len() as u32;
        let queue = t.rec.queue.clone();
        st.tools.reply_tickets.retain(|id,watch|!watch.tx.is_closed() && (watch.tid!=tid || queue.iter().any(|q|&q.id==id && crate::remote::sha256(q.text.as_bytes())==watch.digest)));
        st.emit(Event::Queue(QueueEvent { thread_id: tid.to_string(), queue }));
        st.emit_shell(&self.store, tid, true);
        self.pump(st, tid);
    }

    /// `thread.steer`: her words into the working reply now (r27-steer, 97: every agent, `steer_words`); queued only
    /// where that can't be. Idle: a send.
    pub(crate) async fn thread_steer(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: ThreadSteerParams,
    ) -> ApiResult<ThreadSendReply> {
        self.steer_text(late, p, true).await
    }

    /// [`Engine::thread_steer`]; `may_end`: the reply may be ended for her words where its agent can't be told.
    pub(crate) async fn steer_text(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: ThreadSteerParams,
        may_end: bool,
    ) -> ApiResult<ThreadSendReply> {
        match self.steer_into(late, &p.id, p.text.clone(), may_end).await? {
            Steered::Idle => self.thread_send_full(ThreadSendParams::new(p.id, p.text)).await,
            Steered::Queued => Ok(ThreadSendReply { queued: true }),
            _ => Ok(ThreadSendReply { queued: false }),
        }
    }

    /// r27-steer (97, 98): words into a thread's reply at work (`steer_words`), shown there as steered in; queued for
    /// the reply's end where that can't be. `Idle`: nothing works there, and nothing was sent.
    pub(crate) async fn steer_into(
        self: &Arc<Self>,
        late: Option<&Late>,
        tid: &str,
        text: String,
        may_end: bool,
    ) -> ApiResult<Steered> {
        if text.trim().is_empty() {
            return Err(ApiError::bad("the message is empty"));
        }
        let went = self.steer_words(late, tid, &text, vec![], vec![], may_end).await?;
        self.hold_late(late);
        match went {
            Went::Idle => Ok(Steered::Idle),
            Went::Resumed => Ok(Steered::Resumed),
            Went::Told(read, mark) => {
                let mut st = self.lock();
                st.thread(tid)?;
                // r16-answer: her words, then what the agent does with them below them.
                let later = read.is_some();
                let words = steered(text, later, vec![]);
                let kept = words.clone();
                self.words_into_reply(&mut st, tid, words, None, mark);
                st.emit_shell(&self.store, tid, true);
                drop(st);
                self.read_later(tid, kept, read);
                Ok(if later { Steered::Later } else { Steered::Now })
            }
            Went::Waits => {
                let mut st = self.lock();
                let t = st.thread(tid)?;
                if t.rec.queue.len() >= QUEUE_CAP {
                    return Err(ApiError::conflict("the queue is full"));
                }
                t.rec.queue.push(QueuedMessage {
                    prompt_suggestion: false,
                    id: new_id("u"),
                    at: now_ms(),
                    text,
                    send_at: None,
                    attachments: None,
                    mentions: None,
                });
                self.queue_changed(&mut st, tid);
                Ok(Steered::Queued)
            }
        }
    }

    /// r27-steer (Sam's 97: "make sure you can steer agents, do it like how t3c adds steering for all agents"): her
    /// words (with their files and mentions) into a thread's reply at work, by whatever its agent allows:
    /// - told mid-reply where its driver takes words (Claude Code's input, Codex's turn steer, OpenCode, Pi, the demo
    ///   agent), when they name no models or projects (those start helpers, which a turn of their own begins);
    /// - otherwise, or where the driver refused them (Claude Code's input already closed after its result, Codex before
    ///   its turn has an id), as T3 Code steers by interrupt and restart: the reply ends quietly where it stands
    ///   (`end_for_steer`) and a turn of their own carries it on in the same session, its words marked steered in;
    /// - `Waits` where its agent has no session to go on in yet, in a bot's chat, or where `may_end` is false.
    pub(crate) async fn steer_words(
        self: &Arc<Self>,
        late: Option<&Late>,
        tid: &str,
        text: &str,
        files: Vec<Attachment>,
        mentions: Vec<Mention>,
        may_end: bool,
    ) -> ApiResult<Went> {
        let native = {
            let st = self.lock();
            let t = st.threads.get(tid).ok_or_else(|| ApiError::not_found("no such thread"))?;
            let Some(r) = t.run.as_ref() else {
                return Ok(if t.busy { Went::Waits } else { Went::Idle });
            };
            let agent = &t.rec.shell.agent_id;
            // A second message must not inherit this invocation's extra writable folders.
            if !r.linked_dirs.is_empty() {
                return Ok(Went::Waits);
            }
            let steerable = st.agents.iter().any(|a| a.id == *agent && a.can.contains(&AgentAbility::Steer));
            if steerable && mentions.is_empty() {
                let paths = files.iter().map(|a| (a.clone(), self.attachment_path(a))).collect();
                let (s, rx) = steer_for(text.to_string(), paths);
                let _ = r.steer.send(s);
                Some((rx, r.mark()))
            } else {
                None
            }
        };
        if let Some((rx, mark)) = native {
            let (taken, read) = took(rx).await;
            if taken {
                return Ok(Went::Told(read, Some(mark)));
            }
        }
        if !may_end {
            return Ok(Went::Waits);
        }
        // Her request's answer comes before what the reply's end and the new turn send.
        self.hold_late(late);
        let mut st = self.lock();
        let t = st.thread(tid)?;
        if t.run.is_none() {
            return Ok(if t.busy { Went::Waits } else { Went::Idle });
        }
        let resumable =
            t.rec.session.is_some() && t.rec.session_agent.as_deref() == Some(t.rec.shell.agent_id.as_str());
        if !resumable || st.bots.is_bot_thread(tid) {
            return Ok(Went::Waits);
        }
        let Some(after) = self.end_for_steer(&mut st, tid) else { return Ok(Went::Idle) };
        self.start_run_steered(&mut st, tid, text.to_string(), files, mentions, after);
        Ok(Went::Resumed)
    }

    /// `thread.requeue`: a queued message's words, time or place changed. A queue edit ends a hold after Stop.
    pub(crate) fn thread_requeue(self: &Arc<Self>, p: ThreadRequeueParams) -> ApiResult<()> {
        let at = match p.at {
            None => None,
            Some(a) => Some(check_at(Some(a), self.clock.now())?),
        };
        if p.text.as_deref().is_some_and(|t| t.trim().is_empty()) {
            return Err(ApiError::bad("the message is empty"));
        }
        let mut st = self.lock();
        let t = st.thread(&p.id)?;
        let q = t
            .rec
            .queue
            .iter_mut()
            .find(|q| q.id == p.queued_id)
            .ok_or_else(|| ApiError::not_found("no such queued message"))?;
        if let Some(text) = p.text {
            q.text = text;
        }
        if let Some(a) = at {
            q.send_at = a;
        }
        if let Some(to) = p.to {
            let i = t.rec.queue.iter().position(|q| q.id == p.queued_id).expect("found above");
            let q = t.rec.queue.remove(i);
            let to = (to as usize).min(t.rec.queue.len());
            t.rec.queue.insert(to, q);
        }
        t.rec.held = false;
        self.queue_changed(&mut st, &p.id);
        drop(st);
        self.snooze.notify_one();
        Ok(())
    }

    /// `thread.sendNow`: a queued message goes now, steered into the reply at work (r27-steer, 97: every agent,
    /// `steer_words`), or first where that can't be. It loses its time either way.
    pub(crate) async fn thread_send_now(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: ThreadSendNowParams,
    ) -> ApiResult<ThreadSendReply> {
        let (text, files, mentions) = {
            let mut st = self.lock();
            let t = st.thread(&p.id)?;
            let i = t
                .rec
                .queue
                .iter()
                .position(|q| q.id == p.queued_id)
                .ok_or_else(|| ApiError::not_found("no such queued message"))?;
            t.rec.queue[i].send_at = None;
            if t.run.is_none() && !t.busy {
                let q = t.rec.queue.remove(i);
                t.rec.held = false;
                let agent = t.rec.shell.agent_id.clone();
                let project = t.rec.shell.project_id.clone();
                if let Err(e) = self.check_agent(&st, &agent).and_then(|_| self.budget_refusal(&st, project.as_deref()))
                {
                    let t = st.threads.get_mut(&p.id).expect("thread");
                    t.rec.queue.insert(i, q);
                    return Err(e);
                }
                Engine::hold_late_locked(&mut st, late);
                self.queue_changed(&mut st, &p.id);
                self.start_queued(&mut st, &p.id, q);
                return Ok(ThreadSendReply { queued: false });
            }
            // r27-steer (Sam's 90 and 97): pictures, files, models and projects named: it goes now all the same (files
            // by their paths, pictures as images where the agent takes them; one naming models or projects carries the
            // reply on in a turn of its own, which starts its helpers).
            let q = &t.rec.queue[i];
            (q.text.clone(), q.attachments.clone().unwrap_or_default(), crate::mention_kinds::tidy(q.mentions.clone()))
        };
        // The message leaves the queue as it goes, so nothing else starts it meanwhile; it comes back where it can't go.
        let went = self.steer_words(late, &p.id, &text, files.clone(), mentions.clone(), true).await?;
        self.hold_late(late);
        let mut st = self.lock();
        let t = st.thread(&p.id)?;
        match went {
            Went::Told(read, mark) => {
                t.rec.queue.retain(|q| q.id != p.queued_id);
                let words = steered(text, read.is_some(), files);
                let kept = words.clone();
                self.words_into_reply(&mut st, &p.id, words, None, mark);
                self.queue_changed(&mut st, &p.id);
                drop(st);
                self.read_later(&p.id, kept, read);
                Ok(ThreadSendReply { queued: false })
            }
            Went::Resumed => {
                t.rec.queue.retain(|q| q.id != p.queued_id);
                self.queue_changed(&mut st, &p.id);
                Ok(ThreadSendReply { queued: false })
            }
            Went::Idle => {
                // The reply ended meanwhile: it starts now, as from an idle thread.
                let Some(i) = t.rec.queue.iter().position(|q| q.id == p.queued_id) else {
                    return Err(ApiError::not_found("no such queued message"));
                };
                let q = t.rec.queue.remove(i);
                t.rec.held = false;
                self.queue_changed(&mut st, &p.id);
                self.start_queued(&mut st, &p.id, q);
                Ok(ThreadSendReply { queued: false })
            }
            Went::Waits => {
                // r16-opencode: an app before r27 asked to stop the reply for it (Stop and send): as it asked.
                if p.stop {
                    drop(st);
                    crate::wake::stopped(self, &p.id);
                    self.stop_thread(&p.id, true)?;
                    let mut st = self.lock();
                    let t = st.thread(&p.id)?;
                    let Some(i) = t.rec.queue.iter().position(|q| q.id == p.queued_id) else {
                        return Err(ApiError::not_found("no such queued message"));
                    };
                    if t.run.is_some() || t.busy {
                        self.queue_changed(&mut st, &p.id);
                        return Ok(ThreadSendReply { queued: true });
                    }
                    let q = t.rec.queue.remove(i);
                    t.rec.held = false;
                    self.queue_changed(&mut st, &p.id);
                    self.start_queued(&mut st, &p.id, q);
                    return Ok(ThreadSendReply { queued: false });
                }
                // It goes first, at the reply's end.
                if let Some(i) = t.rec.queue.iter().position(|q| q.id == p.queued_id)
                    && i > 0
                {
                    let q = t.rec.queue.remove(i);
                    t.rec.queue.insert(0, q);
                }
                self.queue_changed(&mut st, &p.id);
                Ok(ThreadSendReply { queued: true })
            }
        }
    }

    /// r17-steer: once the agent reads words it had in its input (or its run ends first), her message says it was
    /// taken then, on every device.
    fn read_later(self: &Arc<Self>, tid: &str, mut u: UserEntry, read: Option<oneshot::Receiver<()>>) {
        let Some(read) = read else { return };
        let (me, tid) = (self.clone(), tid.to_string());
        tokio::spawn(async move {
            let _ = read.await;
            u.unread = None;
            u.steered = Some(now_ms());
            let entry = Entry::User(u);
            let mut st = me.lock();
            if !st.threads.contains_key(&tid) {
                return;
            }
            me.store.put_entry(&tid, 0, &entry);
            st.emit(Event::Entry(EntryEvent { thread_id: tid, entry }));
        });
    }

    /// Starts every scheduled message that is due in an idle thread. Returns when the next one is due.
    pub(crate) fn send_due(self: &Arc<Self>) -> Option<Time> {
        let now = self.clock.now();
        let mut st = self.lock();
        let due: Vec<Id> = st
            .threads
            .values()
            .filter(|t| t.run.is_none() && t.rec.queue.iter().any(|q| q.send_at.is_some_and(|a| a <= now)))
            .map(|t| t.rec.shell.id.clone())
            .collect();
        for tid in due {
            self.pump(&mut st, &tid);
        }
        st.threads.values().flat_map(|t| t.rec.queue.iter().filter_map(|q| q.send_at)).filter(|a| *a > now).min()
    }
}

#[cfg(test)]
mod r24_steer {
    use super::*;

    fn step(id: &str, kind: StepKind, state: StepState) -> Step {
        Step { state, ..Step::new(id.into(), kind, 1) }
    }

    /// A message goes to the main agent at once while any helper of its works, and waits for the reply's end only
    /// while the agent alone works.
    #[test]
    fn a_message_goes_in_now_while_any_helper_works() {
        let own = step("s1", StepKind::Run, StepState::Running);
        assert!(!takes_now(false, &[], None), "nothing at work");
        assert!(
            !takes_now(false, std::slice::from_ref(&own), None),
            "its own command alone: queued for the reply's end"
        );
        assert!(takes_now(true, &[], None), "held open for its helpers");
        // A sub-agent in the foreground (its Task call open), beside its own command.
        let task = step("a1", StepKind::Agent, StepState::Running);
        assert!(takes_now(false, &[own.clone(), task.clone()], None));
        // A sub-agent in the background while it writes.
        let bg_agent = Step { background: true, ..task.clone() };
        assert!(takes_now(false, &[bg_agent], None));
        // A command it left running in the background, and a watch.
        let bg_cmd = Step {
            background: true,
            command: Some("npm run dev".into()),
            ..step("b1", StepKind::Run, StepState::Running)
        };
        assert!(takes_now(false, &[bg_cmd.clone()], None));
        let watch = Step { watch: true, ..bg_cmd.clone() };
        assert!(takes_now(false, &[watch], None));
        // A helper Lumen started beside the thread for it (`spawn_agent`).
        let spawned = Step { thread: Some("t-helper".into()), ..task.clone() };
        assert!(takes_now(false, &[spawned], None));
        // Helpers that ended, or a sub-agent's own step, do not count.
        let ended = Step { state: StepState::Ok, ..task.clone() };
        let kid = Step { parent: Some("a0".into()), ..own.clone() };
        assert!(!takes_now(false, &[ended, kid], None));
        // What the shell says it only waits on still counts.
        let w = WaitingOn { agents: 1, commands: 0, watches: 0, what: None, since: 1 };
        assert!(takes_now(false, &[], Some(&w)));
    }
}
