//! A run: one agent reply to one message. The driver reports through a [`RunSink`]; the engine
//! keeps the reply as sent so far, batches text and command output to about 30 events a second,
//! asks the person when the driver asks, and ends the run.

use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use lumen_proto::*;
use tokio::sync::{oneshot, watch};

use crate::{
    agents::{RunCtx, RunOutcome},
    engine::{ApiError, ApiResult, Engine, State},
    git,
    util::{cap_bytes, cap_chars, new_id, now_ms},
};

/// How often batched text and output go out: about 30 a second.
pub const FLUSH: Duration = Duration::from_millis(33);
/// How often a working reply is written to disk while only its text grows.
const PERSIST: Duration = Duration::from_secs(1);
/// The most text one reply keeps.
pub const TEXT_CAP: usize = 4 * 1024 * 1024;
/// The most steps one reply keeps.
pub const STEPS_CAP: usize = 5_000;
/// The most lines a failure's log keeps.
pub const LOG_CAP: usize = 200;

pub(crate) struct PendingRt {
    pub pending: Pending,
    reply: oneshot::Sender<Answer>,
    tool: RequestTool,
    key: String,
}

pub(crate) struct RunRt {
    pub linked_dirs: Vec<PathBuf>,
    pub control: Option<ContextParams>,
    pub confirmed: bool,
    pub compacting: bool,
    pub id: u64,
    pub entry: AgentEntry,
    // A reply resumed from disk can already have a row in the search index.
    adopted: bool,
    pub ord: i64,
    text_buf: String,
    /// Where the reply's text stood when the agent's last own step began: what follows is its closing message, which
    /// a finished turn's notice quotes (Sam, 2026-12-04: it quoted the turn's first narration).
    last_step_at: usize,
    out_buf: Vec<(Id, Vec<String>)>,
    flush_scheduled: bool,
    shell_dirty: bool,
    entry_dirty: bool,
    last_persist: Instant,
    stop: watch::Sender<bool>,
    pub(crate) native_desktop: bool,
    pub pendings: Vec<PendingRt>,
    started: Instant,
    pub(crate) started_at: Time,
    cwd: PathBuf,
    change_scheduled: bool,
    /// Messages for the agent while it works (`thread.steer`).
    pub steer: tokio::sync::mpsc::UnboundedSender<crate::queue::Steer>,
    /// MEMORY.md: its session holds the memory, so the reply's end may offer notes.
    offers: bool,
    /// HELPERS.md: the driver holds the turn open after its result while the agent's own helpers work.
    pub(crate) held: bool,
    /// r17-subagents: its last sub-agent at work has handed back: what the agent says next goes on in a new part below
    /// the sub-agents' card (`part_after_hand_back`), as it does below her answer. Its steps alone never start one.
    handed_back: bool,
    /// HELPERS.md: when the agent last said anything (text, a step, output), for a quiet turn that may be stuck.
    heard: Instant,
    heard_at: Time,
    /// AGENTS-11: the thread's level, as the driver reads it while it works.
    access_tx: watch::Sender<Access>,
    /// AGENTS-11: changes of level for a driver that tells its agent.
    pub access_change: tokio::sync::mpsc::UnboundedSender<crate::agents::AccessChange>,
    /// AGENTS-11: the level the agent itself works at: the one it began at, or the last change it took.
    pub agent_access: Access,
    /// AGENTS-11: the lower level the engine holds the run to, where its agent could not take it.
    pub hold: Option<Hold>,
    /// THREAD-52: secrets the person gave this run, never written into its reply (`secret.rs`).
    pub secrets: Vec<String>,
    /// The run is ending: text held back for a secret's sake goes out now.
    ending: bool,
    /// PROTOCOL-2.md, "Agents that outlive a restart": a kept run's answers, in the order its driver asked.
    pub(crate) kept: Option<Arc<crate::keep::Answers>>,
    /// r12-activity: steps whose clock was started again when the person allowed them: (the step, when it began,
    /// when it was allowed). A step's time is its own work, not the wait for Allow.
    restarted: Vec<(Id, Time, Time)>,
    /// MCP calls already closed in the part above the user's answer. The
    /// provider can report their completion only after we return the answer.
    answered_calls: Vec<Id>,
}

/// r16-answer: where a live reply stood when her words were sent into it (`thread.steer`): what the agent wrote after
/// that goes on below her words, even when it came before the agent said it took them.
#[derive(Debug, Clone)]
pub(crate) struct ReplyMark {
    entry: Id,
    text: usize,
    at: Time,
}

/// Record the first terminal update only. A later run of the same helper starts fresh.
pub(crate) fn helper_result_at(run: Option<&RunRt>) -> HelperResultAt {
    let [text_at, steps] = run.map(RunRt::context_position).unwrap_or_default();
    HelperResultAt { at: now_ms(), entry_id: run.map(|r| r.entry.id.clone()), text_at, steps }
}

impl RunRt {
    pub(crate) fn stop_native_desktop(&self) {
        if self.native_desktop {
            let _ = self.stop.send(true);
        }
    }


    pub(crate) fn context_position(&self) -> [u32; 2] {
        let steps = self.entry.steps.iter().filter(|s| s.parent.is_none()).count();
        [text_units(&self.entry.text, &self.text_buf), steps as u32]
    }

    pub(crate) fn mark(&self) -> ReplyMark {
        ReplyMark { entry: self.entry.id.clone(), text: self.entry.text.len() + self.text_buf.len(), at: now_ms() }
    }
}

/// AGENTS-11: a running agent's answer to a new level: the first of the driver's answer and the engine's timeout
/// writes the thread's notice, `now` when the agent took it, otherwise held there or waiting for the next message.
#[derive(Clone)]
pub struct AccessAnswer(Arc<std::sync::Mutex<Option<Told>>>);

struct Told {
    engine: Arc<Engine>,
    tid: Id,
    run: u64,
    level: Access,
    notice: NoticeEntry,
}

impl AccessAnswer {
    pub(crate) fn new(engine: &Arc<Engine>, tid: &str, run: u64, level: Access, notice: NoticeEntry) -> Self {
        AccessAnswer(Arc::new(std::sync::Mutex::new(Some(Told {
            engine: engine.clone(),
            tid: tid.to_string(),
            run,
            level,
            notice,
        }))))
    }

    /// Whether the agent now works at the level. Only the first answer counts.
    pub fn reply(&self, took: bool) {
        let told = self.0.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(t) = told {
            let engine = t.engine.clone();
            let mut st = engine.lock();
            engine.access_answered(&mut st, t, took);
        }
    }

    /// [`AccessAnswer::reply`] from a task of its own (the engine's state is held by the caller).
    pub(crate) fn reply_later(&self, took: bool) {
        let me = self.clone();
        tokio::spawn(async move { me.reply(took) });
    }

    /// No answer within `wait` counts as not taken.
    pub(crate) fn timeout(&self, wait: Duration) {
        let me = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(wait).await;
            me.reply(false);
        });
    }
}

impl Engine {
    fn access_answered(&self, st: &mut State, t: Told, took: bool) {
        let Some(th) = st.threads.get_mut(&t.tid) else { return };
        let now = th.rec.shell.access;
        let applies = th.run.as_mut().filter(|r| r.id == t.run).map(|r| {
            if took {
                r.agent_access = t.level;
            }
            r.rehold(now)
        });
        let ord = th.rec.next_ord;
        th.rec.next_ord += 1;
        let entry = Entry::Notice(NoticeEntry { applies, ..t.notice });
        self.store.put_entry(&t.tid, ord, &entry);
        st.emit(Event::Entry(EntryEvent { thread_id: t.tid.clone(), entry }));
    }
}

/// AGENTS-11: a run held to a lower level than its agent works at.
pub(crate) struct Hold {
    pub level: Access,
    /// The steps already begun when the hold began: they go on.
    before: std::collections::HashSet<Id>,
    /// What the person allowed while it is held: each Allow lets one step the level would refuse go on.
    allowed: u32,
    /// Steps the level would refuse that the agent itself may still ask about (it says it began them before it
    /// asks): each goes on only if the person allows it before it runs on.
    watched: std::collections::HashSet<Id>,
}

impl RunRt {
    /// AGENTS-11: holds the run to the thread's level `now` where the agent works above it; says when the change
    /// reaches the reply.
    pub(crate) fn rehold(&mut self, now: Access) -> AccessApplies {
        let _ = self.access_tx.send(now);
        match (now.rank(), self.agent_access.rank()) {
            (Some(n), Some(a)) if n > a => {
                self.hold = None;
                AccessApplies::Next
            }
            (Some(n), Some(a)) if n == a => {
                self.hold = None;
                AccessApplies::Now
            }
            _ => {
                if self.hold.as_ref().map(|h| h.level) != Some(now) {
                    let before = self.entry.steps.iter().map(|s| s.id.clone()).collect();
                    let allowed = self.hold.as_ref().map_or(0, |h| h.allowed);
                    self.hold = Some(Hold { level: now, before, allowed, watched: Default::default() });
                }
                AccessApplies::Held
            }
        }
    }
}

/// AGENTS-11: whether a step an agent began unasked is one the level the run is held to would not allow, for an
/// agent that works at `agent_at` with the access table `table`. Edits and new files at Plan; a command where the
/// held level would have the agent ask or review it and the level it works at would not.
pub fn held_refuses(table: &AccessTable, agent_at: Access, held: Access, kind: StepKind) -> bool {
    let (Some(a), Some(h)) = (agent_at.rank(), held.rank()) else { return true };
    if h >= a {
        return false;
    }
    match kind {
        StepKind::Edit | StepKind::Write => held == Access::Plan,
        StepKind::Run => {
            let at_held = table.get(held);
            at_held != AccessKind::Unasked && at_held != table.get(agent_at)
        }
        _ => false,
    }
}

enum Answer {
    Allow(Option<String>, Option<Access>),
    Deny(Option<String>),
    Choice { choice_id: Option<Id>, title: Option<String>, text: Option<String>, answers: Vec<QuestionAnswered> },
    Skip,
    Secret(Option<String>),
}

/// What a driver asks the person to allow.
#[derive(Debug, Clone, Default)]
pub struct Ask {
    pub tool: Option<RequestTool>,
    pub title: Option<String>,
    pub command: Option<String>,
    pub cwd: Option<String>,
    pub path: Option<String>,
    pub url: Option<String>,
    pub reason: Option<String>,
    /// plan: the plan the agent asks to build (THREAD-05).
    pub plan: Option<String>,
    /// edit, write: the change, and how many of its lines were left out (THREAD-07; `cards::ask_diff`).
    pub diff: Option<(Vec<DiffLine>, u32)>,
}

/// The person's answer to an [`Ask`].
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    Allowed {
        note: Option<String>,
        remembered: bool,
        /// The thread was moved to this level with the answer (a plan approved to build, Full access).
        access: Option<Access>,
    },
    Denied {
        note: Option<String>,
    },
    /// The run was stopped while it waited.
    Withdrawn,
}

#[derive(Debug, Clone, Default)]
pub struct QuestionAsk {
    pub text: String,
    pub choices: Vec<Choice>,
    pub allow_text: bool,
    /// Choose any that apply (THREAD-06).
    pub multi: bool,
    pub header: Option<String>,
    /// Asked with others at once: the others, answered together.
    pub more: Vec<QuestionPart>,
}

/// The person's answer to one question of a card: the titles of what they chose, and their own words.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct QuestionAnswered {
    pub titles: Vec<String>,
    pub text: Option<String>,
}

impl QuestionAnswered {
    /// The answer as one line: the choices, then the words ("Vitest, Jest, and the node runner too").
    pub fn words(&self) -> String {
        let mut parts: Vec<String> = self.titles.clone();
        if let Some(t) = self.text.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            parts.push(t.to_string());
        }
        parts.join(", ")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Questioned {
    /// `choice_id`, `choice_title` and `text` are the first question's; `answers` holds one for each question.
    Answered { choice_id: Option<Id>, choice_title: Option<String>, text: Option<String>, answers: Vec<QuestionAnswered> },
    /// The person left it to the agent's judgment.
    Skipped,
    Withdrawn,
}

/// A driver's handle on its run. Every call after the run ended (stopped, deleted) is ignored.
#[derive(Clone)]
pub struct RunSink {
    pub(crate) predict: bool,
    // A cloned sink for a tool callback must never hold the session open.
    writer: std::sync::Weak<watch::Receiver<()>>,
    engine: Arc<Engine>,
    tid: Id,
    run: u64,
    /// r11-more: another instance of an agent runs its agent's driver, which names its agent; what it reports of its
    /// agent (limits, commands, a problem) is this instance's: (the agent's id, the instance's).
    alias: Option<Arc<(String, String)>>,
}

impl RunRt {
    pub(crate) fn silent(&self) -> bool {
        self.heard.elapsed().as_secs() >= 90 && !crate::helpers::tool_open(&self.entry.steps)
    }
}

/// A single ephemeral result, bound to the last segment even if a steer split the reply.
/// No provider data is written to the transcript, drafts or the health log.
pub(crate) struct SuggestionTarget {
    sink: RunSink,
    entry_id: Id,
    next_ord: i64,
}

impl SuggestionTarget {
    pub(crate) fn offer(self, text: &str) {
        let text = text.trim();
        if text.len() > 512 || text.chars().count() > 160 || text.chars().any(char::is_control)
            || !text.chars().any(char::is_alphanumeric) || text.starts_with(['/', '!', '`', '<', '@'])
            || text.starts_with("::") || text.contains("://")
        {
            return;
        }
        let mut st = self.sink.engine.lock();
        let Some(t) = st.threads.get(&self.sink.tid) else { return };
        if t.rec.next_ord != self.next_ord || t.run.as_ref().is_some_and(|r| r.id != self.sink.run)
            || !t.rec.queue.is_empty() || !t.rec.asked.is_empty() || t.rec.last_text.as_deref() == Some(text)
        {
            return;
        }
        st.emit(Event::PromptSuggestion(PromptSuggestionEvent {
            thread_id: self.sink.tid, entry_id: self.entry_id, text: text.to_string(),
        }));
    }
}

impl RunSink {
    /// Reserve in turn order under the state lock. The next turn signals the
    /// previous writer and waits outside the lock for its last receiver to drop.
    /// Stop can clear the UI before a driver has finished shutting down.
    fn reserve_writer(&mut self, st: &mut State) -> impl Future<Output = Arc<watch::Receiver<()>>> + use<> {
        let (signal, owner) = watch::channel(());
        let owner = Arc::new(owner);
        self.writer = Arc::downgrade(&owner);
        st.writers.retain(|_, tx| !tx.is_closed());
        let previous = st.writers.insert(self.tid.clone(), signal);
        async move {
            if let Some(previous) = previous {
                let _ = previous.send(());
                previous.closed().await;
            }
            owner
        }
    }

    /// The reply can finish immediately. Keep ownership through background
    /// cleanup, including when another turn interrupts an optional prediction.
    pub(crate) fn retire<F>(&self, finish: impl FnOnce(watch::Receiver<()>) -> F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let owner = self.writer.upgrade().expect("driver owns its session");
        tokio::spawn(finish(owner.as_ref().clone()));
    }

    pub(crate) fn suggestion_target(&self) -> Option<SuggestionTarget> {
        if !self.predict { return None; }
        self.with(|_, st| {
            let t = st.threads.get(&self.tid)?;
            let r = t.run.as_ref()?;
            if crate::wake::pending(st, &self.tid) || !t.rec.queue.is_empty() || !r.pendings.is_empty()
                || (r.entry.text.trim().is_empty() && r.text_buf.trim().is_empty()) {
                return None;
            }
            Some(SuggestionTarget { sink: self.clone(), entry_id: r.entry.id.clone(), next_ord: t.rec.next_ord })
        }).flatten()
    }

    pub(crate) fn codex_retry(&self) {
        self.engine.live_issue(crate::setup::health::LiveIssue::CodexRetry);
        self.agent_wait(Some(AgentWait {
            since: now_ms(), message: Some("Retrying the request.".into()),
            attempt: None, next_at: None, model: None,
        }));
    }

    /// The handle on a run, for Lumen's tools (`tools/asks.rs`): every call after the run ended is ignored.
    pub(crate) fn new(engine: Arc<Engine>, tid: &str, run: u64) -> RunSink {
        RunSink { predict: false, writer: Default::default(), engine, tid: tid.to_string(), run, alias: None }
    }

    pub(crate) fn with<R>(&self, f: impl FnOnce(&Arc<Engine>, &mut State) -> R) -> Option<R> {
        // An engine that has left for a restart changes nothing more: the next one picks the run up.
        if self.engine.keeping_agents() {
            return None;
        }
        let mut st = self.engine.lock();
        let live = st.threads.get(&self.tid).and_then(|t| t.run.as_ref()).is_some_and(|r| r.id == self.run);
        live.then(|| f(&self.engine, &mut st))
    }

    pub fn thread_id(&self) -> &str {
        &self.tid
    }

    /// r11-more: this sink as another instance's: what its agent's driver says of `base` is said of `instance`.
    pub(crate) fn as_instance(mut self, base: &str, instance: &str) -> RunSink {
        self.alias = Some(Arc::new((base.to_string(), instance.to_string())));
        self
    }

    /// The agent an id names here: an instance's own where its agent's driver names its agent.
    fn aid(&self, agent_id: &str) -> String {
        match &self.alias {
            Some(a) if a.0 == agent_id => a.1.clone(),
            _ => agent_id.to_string(),
        }
    }

    /// The run's own number (spend.rs keeps what a session cost before each run).
    pub(crate) fn run_id(&self) -> u64 {
        self.run
    }

    /// A new step id for this reply.
    pub fn step_id(&self) -> Id {
        new_id("s")
    }

    /// More of the reply's text. Sent in batches.
    pub fn text(&self, s: &str) {
        if s.is_empty() {
            return;
        }
        self.with(|e, st| {
            heard(st, &self.tid);
            // The agent writes: it is not only waiting on its helpers now (HELPERS.md).
            if let Some(t) = st.threads.get_mut(&self.tid)
                && t.rec.shell.waiting_on.take().is_some()
            {
                run_mut(st, &self.tid).shell_dirty = true;
            }
            if run_mut(st, &self.tid).handed_back && !s.trim().is_empty() {
                e.part_after_hand_back(st, &self.tid);
            }
            let r = run_mut(st, &self.tid);
            if r.entry.text.len() + r.text_buf.len() < TEXT_CAP {
                r.text_buf.push_str(s);
                let room = TEXT_CAP - r.entry.text.len();
                cap_bytes(&mut r.text_buf, room);
            }
            e.schedule_flush(st, &self.tid, self.run);
        });
    }

    /// A step is new or changed, as a whole. Output already sent is kept when `step.output` is
    /// `None`.
    pub fn step(&self, mut step: Step) {
        let held = self.with(|e, st| {
            if step.kind == StepKind::Tool && run_mut(st, &self.tid).answered_calls.contains(&step.id) {
                return None;
            }
            e.flush_now(st, &self.tid);
            // Round 29 (Sam's 142): a new step of its own ends the piece of words before it: a raw tool-call marker at
            // its end goes.
            if step.parent.is_none()
                && !run_mut(st, &self.tid).entry.steps.iter().any(|s| s.id == step.id)
                && clean_piece(run_mut(st, &self.tid), true)
            {
                let entry = Entry::Agent(run_mut(st, &self.tid).entry.clone());
                st.emit(Event::Entry(EntryEvent { thread_id: self.tid.clone(), entry }));
            }
            heard(st, &self.tid);
            let held = held_step(st, &self.tid, &step, false);
            let r = run_mut(st, &self.tid);
            // r12-activity: a step allowed after it began counts from the answer; its driver still has the old start.
            if let Some((old, new)) = r.restarted.iter().find(|x| x.0 == step.id).map(|x| (x.1, x.2))
                && step.started_at == old
            {
                step.started_at = new;
                step.ms = step.ms.map(|ms| (old + ms - new).max(0));
            }
            crate::secret::hide_step(&r.secrets, &mut step);
            // Round 17 (lane compose, Sam's 21): a thought keeps its whole thinking in `answer` (its first words stay
            // the detail), so "Thought it through" opens to all of it; a driver that gives none has its detail's.
            if step.kind == StepKind::Think && step.answer.is_none() {
                step.answer = step.detail.clone();
            }
            if let Some(d) = &step.detail {
                step.detail = Some(cap_chars(d, DETAIL_CHARS));
            }
            if let Some(a) = &step.answer {
                step.answer = Some(cap_chars(a, if step.kind == StepKind::Think { THOUGHT_CHARS } else { ANSWER_CHARS }));
            }
            if let Some(out) = &mut step.output {
                cap_output(out);
            }
            let ended_change =
                matches!(step.kind, StepKind::Edit | StepKind::Write) && step.state != StepState::Running;
            let slot_index = r.entry.steps.iter().position(|s| s.id == step.id);
            step.result_at = if step.kind == StepKind::Agent && step.parent.is_none() && step.state != StepState::Running {
                slot_index.and_then(|i| r.entry.steps[i].result_at.clone()).or_else(|| {
                    let mut pos = helper_result_at(Some(r));
                    if slot_index.is_none() {
                        pos.steps += 1;
                    }
                    Some(pos)
                })
            } else {
                None
            };
            match slot_index {
                Some(i) => {
                    let slot = &mut r.entry.steps[i];
                    if step.output.is_none() {
                        step.output = slot.output.take();
                    }
                    // Round 24 (lane reply): where it joined the reply's words stays where it was when it first came.
                    if slot.text_at.is_some() {
                        step.text_at = slot.text_at;
                    }
                    *slot = step.clone();
                }
                None if r.entry.steps.len() < STEPS_CAP => {
                    if step.parent.is_none() {
                        r.last_step_at = r.entry.text.len() + r.text_buf.len();
                        // Round 24 (lane reply): how much of the reply's words came before it (UTF-16 units, as the
                        // app cuts them), so the reply is drawn in the order it happened.
                        step.text_at = Some(text_units(&r.entry.text, &r.text_buf));
                    } else {
                        step.text_at = None;
                    }
                    r.entry.steps.push(step.clone())
                }
                None => return held,
            }
            r.entry_dirty = true;
            // r17-subagents: a sub-agent that ended leaves none of its own steps drawn at work, and once none is at
            // work any more, what the agent writes next goes on below the card.
            let mut settled = Vec::new();
            if step.kind == StepKind::Agent && step.parent.is_none() && step.state != StepState::Running {
                settled = crate::helpers::settle_kids(&mut r.entry.steps, &step);
                let busy = r.entry.steps.iter().any(|s| s.kind == StepKind::Agent && s.parent.is_none() && s.state == StepState::Running);
                r.handed_back = !busy && r.entry.state == AgentEntryState::Working;
            }
            // What it does now, for the lists: its own step, not one a sub-agent of its took (HELPERS.md).
            if step.state == StepState::Running && step.parent.is_none() {
                let detail = step.command.clone().or_else(|| step.path.clone()).or_else(|| step.title.clone());
                if let Some(t) = st.threads.get_mut(&self.tid)
                    && t.rec.shell.attention.kind == AttentionKind::Working
                {
                    // r23-inbox: what kind of step, so the row says it in words ("Editing renderer.ts").
                    t.rec.shell.attention.step = detail.is_some().then_some(step.kind);
                    t.rec.shell.attention.detail =
                        detail.map(|d| cap_chars(&crate::agents::one_line(&d), DETAIL_CHARS));
                    run_mut(st, &self.tid).shell_dirty = true;
                    e.schedule_flush(st, &self.tid, self.run);
                }
            }
            waiting_now(st, &self.tid);
            let entry_id = run_mut(st, &self.tid).entry.id.clone();
            // PREVIEW.md: so does one in a tool's result, or a command that opens one.
            e.preview_notice_step(st, &self.tid, &step);
            for k in settled {
                st.emit(Event::Step(StepEvent { thread_id: self.tid.clone(), entry_id: entry_id.clone(), step: k }));
            }
            st.emit(Event::Step(StepEvent { thread_id: self.tid.clone(), entry_id, step }));
            if ended_change {
                e.schedule_change(st, &self.tid, self.run);
            }
            held
        });
        // AGENTS-11: it began what the level it is held to would not allow: the reply stops here, and says why.
        if let Some(Some(n)) = held {
            let _ = self.engine.stop_thread_with(&self.tid, Some(n), false);
        }
    }

    /// More output of a running command. Sent in batches; the step keeps its last 200 lines.
    pub fn output(&self, step_id: &str, lines: Vec<String>) {
        if lines.is_empty() {
            return;
        }
        // AGENTS-11: a command the held level would refuse that runs on with nothing allowed stops the reply.
        let held = self.with(|_, st| {
            let r = run_mut(st, &self.tid);
            let step = r
                .hold
                .as_ref()
                .filter(|h| h.watched.contains(step_id))
                .and_then(|_| r.entry.steps.iter().find(|s| s.id == step_id).cloned())?;
            held_step(st, &self.tid, &step, true)
        });
        if let Some(Some(n)) = held {
            let _ = self.engine.stop_thread_with(&self.tid, Some(n), false);
            return;
        }
        self.with(|e, st| {
            heard(st, &self.tid);
            let r = run_mut(st, &self.tid);
            let lines = lines.into_iter().map(|l| cap_chars(&l, OUTPUT_LINE_CHARS));
            match r.out_buf.iter_mut().find(|(id, _)| id == step_id) {
                Some((_, buf)) => buf.extend(lines),
                None => r.out_buf.push((step_id.to_string(), lines.collect())),
            }
            for (_, buf) in &mut r.out_buf {
                if buf.len() > OUTPUT_LINES {
                    buf.drain(..buf.len() - OUTPUT_LINES);
                }
            }
            e.schedule_flush(st, &self.tid, self.run);
        });
    }

    /// r17-realturns: a step shown twice for one thing (Claude Code named a helper's task before its tool call's
    /// result tied the two) leaves the reply; the entry is sent again without it.
    pub fn drop_step(&self, step_id: &str) {
        self.with(|e, st| {
            let r = run_mut(st, &self.tid);
            let before = r.entry.steps.len();
            r.entry.steps.retain(|s| s.id != step_id);
            if r.entry.steps.len() != before {
                r.entry_dirty = true;
                waiting_now(st, &self.tid);
                e.schedule_flush(st, &self.tid, self.run);
            }
        });
    }

    /// The whole plan.
    pub fn plan(&self, plan: Vec<PlanRow>) {
        self.with(|e, st| {
            e.flush_now(st, &self.tid);
            let r = run_mut(st, &self.tid);
            r.entry.plan = Some(plan.clone());
            // Round 24 (lane reply): where the plan began among the reply's words, kept from its first coming.
            if r.entry.plan_at.is_none() {
                r.entry.plan_at = Some(text_units(&r.entry.text, &r.text_buf));
            }
            r.entry_dirty = true;
            let entry_id = r.entry.id.clone();
            let plan_at = r.entry.plan_at;
            st.emit(Event::Plan(PlanEvent { thread_id: self.tid.clone(), entry_id, plan, plan_at }));
        });
    }

    /// The model the agent says it is using.
    pub fn model(&self, model: &str) {
        self.with(|_, st| {
            let r = run_mut(st, &self.tid);
            if r.entry.model.as_deref() != Some(model) {
                r.entry.model = Some(model.to_string());
                r.entry_dirty = true;
            }
        });
    }

    /// The agent's own session id, to continue it in the next run.
    pub fn session(&self, id: &str) {
        self.with(|e, st| {
            if let Some(t) = st.threads.get_mut(&self.tid) {
                if t.rec.session.as_deref() != Some(id) || t.rec.session_agent.as_ref() != Some(&t.rec.shell.agent_id) {
                    t.rec.shell.can_compact = false;
                }
                t.rec.session = Some(id.to_string());
                t.rec.session_agent = Some(t.rec.shell.agent_id.clone());
                e.store.put_thread(&t.rec);
            }
        });
    }

    /// What the agent reported about its limits.
    pub fn usage(&self, mut usage: Usage) {
        usage.agent_id = self.aid(&usage.agent_id);
        self.with(|_, st| {
            // Turn notifications only describe windows, not the separate earned-credit balance.
            usage.reset_tickets = st.usage.iter().find(|u| u.agent_id == usage.agent_id).and_then(|u| u.reset_tickets.clone());
            match st.usage.iter_mut().find(|u| u.agent_id == usage.agent_id) {
                // The same figures read again: only the time they were read changes, and every device shows it.
                Some(u) if *u == usage => return,
                Some(u) => *u = usage,
                None => st.usage.push(usage),
            }
            let usage = st.usage.clone();
            st.emit(Event::Usage(UsageEvent { usage }));
        });
    }

    /// Windows an agent reported, merged with what it reported before: windows it did not
    /// mention stay until they reset. A window is the same window when its name and its model are.
    pub fn merge_usage(&self, agent_id: &str, windows: Vec<UsageWindow>) {
        let agent_id = self.aid(agent_id);
        let agent_id = agent_id.as_str();
        let now = now_ms();
        let mut merged: Vec<UsageWindow> = self
            .engine
            .lock()
            .usage
            .iter()
            .find(|u| u.agent_id == agent_id && u.readable)
            .map(|u| u.windows.clone())
            .unwrap_or_default();
        merged.retain(|w| {
            !windows.iter().any(|n| n.name == w.name && n.model == w.model) && w.resets_at.is_none_or(|r| r > now)
        });
        merged.extend(windows);
        crate::usage::sort(&mut merged);
        self.usage(Usage {
            reset_tickets: None,
            agent_id: agent_id.to_string(),
            readable: true,
            windows: merged,
            read_at: Some(now),
            no_limits: false,
        });
    }

    /// The slash commands the agent offers.
    pub fn commands(&self, agent_id: &str, commands: Vec<SlashCommand>) {
        let agent_id = self.aid(agent_id);
        self.with(|e, st| e.set_agent_commands(st, &agent_id, commands));
    }

    /// The agent cannot run for a reason the person can fix (not signed in, too old).
    /// r16-opencode: what the agent's program says its reply waits on now (`None`: nothing). Shown in the thread
    /// until the agent says anything more, or the reply ends.
    pub fn agent_wait(&self, wait: Option<AgentWait>) {
        self.with(|_, st| {
            let Some(t) = st.threads.get_mut(&self.tid) else { return };
            if t.rec.shell.agent_wait == wait {
                return;
            }
            t.rec.shell.agent_wait = wait;
            if let Some(r) = t.run.as_mut() {
                r.shell_dirty = true;
            }
            st.emit_shell(&self.engine.store, &self.tid, false);
        });
    }

    /// r16-opencode: what an agent can do through Lumen changed (OpenCode can be told while it works only through
    /// its own server): every device hears it.
    pub fn abilities(&self, agent_id: &str, can: Vec<AgentAbility>) {
        let agent_id = self.aid(agent_id);
        if let Some(e) = self.engine_ref() {
            e.set_abilities(&agent_id, can);
        }
    }

    fn engine_ref(&self) -> Option<&Arc<Engine>> {
        (!self.engine.keeping_agents()).then_some(&self.engine)
    }

    pub fn problem(&self, agent_id: &str, problem: AgentProblem) {
        let agent_id = self.aid(agent_id);
        let agent_id = agent_id.as_str();
        self.with(|_, st| {
            st.problem_at.insert(agent_id.to_string(), now_ms());
            if problem == AgentProblem::NotSignedIn {
                st.sign_in_stopped(agent_id);
            }
            if let Some(a) = st.agents.iter_mut().find(|a| a.id == agent_id)
                && a.problem != Some(problem)
            {
                a.problem = Some(problem);
                a.sign_in =
                    (problem == AgentProblem::NotSignedIn).then(|| crate::agents::sign_in_command(agent_id)).flatten();
                let agents = st.agents.clone();
                st.emit(Event::Agents(AgentsEvent { agents }));
            }
        });
    }

    /// Asks the person to allow something; resolves at once when a remembered scope allows it.
    pub async fn request(&self, ask: Ask) -> Asked {
        // A kept run picked up after a restart is answered as it was before it.
        let kept = self.with(|_, st| run_mut(st, &self.tid).kept.clone()).flatten();
        let key = format!("request {:?} {:?} {:?} {:?} {:?}", ask.tool, ask.title, ask.command, ask.path, ask.url);
        if let Some(saved) = kept.as_ref().and_then(|k| k.take(&key)) {
            match saved {
                crate::keep::Saved::Allowed { note, remembered, access } => return Asked::Allowed { note, remembered, access },
                crate::keep::Saved::Denied { note } => return Asked::Denied { note },
                crate::keep::Saved::Answered { .. } => return Asked::Withdrawn,
            }
        }
        let asked = self.request_now(ask).await;
        if let Some(k) = &kept {
            match &asked {
                Asked::Allowed { note, remembered, access } => {
                    k.keep(&key, crate::keep::Saved::Allowed { note: note.clone(), remembered: *remembered, access: *access })
                }
                Asked::Denied { note } => k.keep(&key, crate::keep::Saved::Denied { note: note.clone() }),
                Asked::Withdrawn => {}
            }
        }
        asked
    }

    /// r22-reach: asks her to let the thread's agent reach another computer (the request card R1). Never remembered
    /// by the grants of other requests: `reach::answered` keeps what she picked.
    pub(crate) async fn request_reach(&self, ask: Ask, reach: ReachAsk) -> Asked {
        self.request_now_with(ask, Some(reach), None, false).await
    }

    /// r27-computer: asks her to let the thread's agent (or a bot) use an app on this computer. Never remembered by
    /// the grants of other requests: `computer::answered` keeps what she picked.
    pub(crate) async fn request_computer(&self, ask: Ask, computer: ComputerAsk) -> Asked {
        self.request_now_with(ask, None, Some(computer), false).await
    }

    async fn request_now(&self, ask: Ask) -> Asked {
        self.request_now_with(ask, None, None, false).await
    }

    /// Gateway calls never replay a saved decision or use a project or thread grant.
    pub(crate) async fn request_gateway(&self, ask: Ask) -> Asked {
        self.request_now_with(ask, None, None, true).await
    }

    async fn request_now_with(&self, ask: Ask, reach: Option<ReachAsk>, computer: Option<ComputerAsk>, gateway: bool) -> Asked {
        let asked_at = now_ms();
        let what = (ask.tool, ask.command.clone(), ask.path.clone(), ask.url.clone());
        let again = ask.clone();
        let rx = self.with(|e, st| e.add_request(st, &self.tid, ask, reach, computer, gateway));
        let waited = matches!(rx, Some(Ok(_)));
        let asked = match rx {
            None => Asked::Withdrawn,
            Some(Err(asked)) => asked,
            Some(Ok(rx)) => match rx.await {
                // r26-helpers (item 11): allowed always (a grant now covers it): the driver tells its agent so too.
                Ok(Answer::Allow(note, access)) => {
                    let tool = again.tool.unwrap_or(RequestTool::Other);
                    let remembered = !gateway && self.with(|_, st| crate::always::covered(st, &self.tid, tool, &again)).unwrap_or(false);
                    Asked::Allowed { note, remembered, access }
                }
                Ok(Answer::Deny(note)) => Asked::Denied { note },
                _ => Asked::Withdrawn,
            },
        };
        // AGENTS-11: what the person allowed goes on, though the run is held to a level that would ask about it.
        if matches!(asked, Asked::Allowed { .. }) {
            self.with(|_, st| {
                if let Some(h) = run_mut(st, &self.tid).hold.as_mut() {
                    h.allowed += 1;
                }
            });
            if waited {
                self.restart_clock(what, asked_at);
            }
        }
        asked
    }

    /// r12-activity: the step this answer was about, already shown as running, starts its clock now: the wait for
    /// Allow is not its time. Matched by what was asked (the command, the file, the address); none matched, none
    /// changed (a driver that shows the step only once it is allowed starts it then by itself).
    fn restart_clock(&self, what: (Option<RequestTool>, Option<String>, Option<String>, Option<String>), asked_at: Time) {
        let (tool, command, path, url) = what;
        let same_path = |a: &str, b: &str| !a.is_empty() && !b.is_empty() && (a.ends_with(b) || b.ends_with(a));
        let same = |s: &Step| match tool {
            Some(RequestTool::Run) => {
                let (Some(c), Some(sc)) = (command.as_deref(), s.command.as_deref()) else { return false };
                let (c, sc) = (crate::agents::one_line(c), crate::agents::one_line(sc));
                !c.is_empty() && (c == sc || c.contains(&sc) || sc.contains(&c))
            }
            Some(RequestTool::Edit | RequestTool::Write | RequestTool::Read) => {
                path.as_deref().zip(s.path.as_deref()).is_some_and(|(a, b)| same_path(a, b))
            }
            Some(RequestTool::Fetch) => url.as_deref().is_some_and(|u| s.detail.as_deref() == Some(u) || s.path.as_deref() == Some(u)),
            _ => false,
        };
        self.with(|_, st| {
            let now = now_ms();
            let r = run_mut(st, &self.tid);
            let Some(i) = r.entry.steps.iter().rposition(|s| s.state == StepState::Running && s.started_at <= asked_at && same(s)) else {
                return;
            };
            let s = &mut r.entry.steps[i];
            if r.restarted.iter().any(|x| x.0 == s.id) {
                return;
            }
            r.restarted.push((s.id.clone(), s.started_at, now));
            s.started_at = now;
            let step = s.clone();
            r.entry_dirty = true;
            let entry_id = r.entry.id.clone();
            st.emit(Event::Step(StepEvent { thread_id: self.tid.clone(), entry_id, step }));
        });
    }

    /// THREAD-52: asks the person for a secret (`secret.rs`). Its value, kept from the reply from now on, or `None`
    /// when they chose not to share it or the run was stopped.
    pub async fn secret(&self, ask: SecretPending) -> Option<String> {
        let rx = self.with(|e, st| e.add_secret(st, &self.tid, ask))?;
        match rx.await {
            Ok(Answer::Secret(v)) => v,
            _ => None,
        }
    }

    /// Asks the person a question.
    pub async fn question(&self, q: QuestionAsk) -> Questioned {
        let kept = self.with(|_, st| run_mut(st, &self.tid).kept.clone()).flatten();
        let titles: Vec<&str> = q.choices.iter().map(|c| c.title.as_str()).collect();
        let key = format!("question {:?} {:?}", q.text, titles);
        if let Some(saved) = kept.as_ref().and_then(|k| k.take(&key)) {
            return match saved {
                crate::keep::Saved::Answered { choice_id, choice_title, text, answers } => Questioned::Answered {
                    choice_id,
                    choice_title,
                    text,
                    answers: answers.into_iter().map(|(titles, text)| QuestionAnswered { titles, text }).collect(),
                },
                _ => Questioned::Withdrawn,
            };
        }
        let answered = self.question_now(q).await;
        if let (Some(k), Questioned::Answered { choice_id, choice_title, text, answers }) = (&kept, &answered) {
            k.keep(
                &key,
                crate::keep::Saved::Answered {
                    choice_id: choice_id.clone(),
                    choice_title: choice_title.clone(),
                    text: text.clone(),
                    answers: answers.iter().map(|a| (a.titles.clone(), a.text.clone())).collect(),
                },
            );
        }
        answered
    }

    /// r17-ask: a question an agent asked with a tool of its own that does not wait for her (Antigravity's and Cursor's
    /// headless modes answer it by themselves as skipped): it is put to her as a card all the same, nothing here waits
    /// for it, and her answer goes to the agent as her next message (`pending_answer_now`: what asked no longer
    /// listens), whether she answers while the turn works or after it ends. Lumen never answers it for her.
    pub fn question_left(&self, q: QuestionAsk) {
        if q.text.trim().is_empty() {
            return;
        }
        let rx = self.with(|e, st| e.add_question(st, &self.tid, q));
        drop(rx);
    }

    async fn question_now(&self, q: QuestionAsk) -> Questioned {
        let rx = self.with(|e, st| e.add_question(st, &self.tid, q));
        match rx {
            Some(rx) => match rx.await {
                Ok(Answer::Choice { choice_id, title, text, answers }) => {
                    Questioned::Answered { choice_id, choice_title: title, text, answers }
                }
                Ok(Answer::Skip) => Questioned::Skipped,
                _ => Questioned::Withdrawn,
            },
            None => Questioned::Withdrawn,
        }
    }
    /// HELPERS.md: the driver holds the turn open after its result while the agent's own helpers work (`true`), or
    /// no longer (`false`). The thread then says what it only waits on.
    pub fn held(&self, held: bool) {
        self.with(|e, st| {
            let r = run_mut(st, &self.tid);
            if r.held == held && !held {
                return;
            }
            r.held = held;
            waiting_now(st, &self.tid);
            e.schedule_flush(st, &self.tid, self.run);
        });
    }

    /// AGENTS-B.md: what the reply has used so far, as its agent reported it; the reply carries it when it ends.
    pub fn spent(&self, mut spent: Spent) {
        self.with(|_, st| {
            let r = run_mut(st, &self.tid);
            // Round 9, lane spend: a cost the ledger worked out from the session's (spend.rs) stays when tokens come.
            if spent.cost_usd.is_none() {
                spent.cost_usd = r.entry.spent.as_ref().and_then(|s| s.cost_usd);
            }
            r.entry.spent = Some(Box::new(spent));
            r.entry_dirty = true;
        });
    }
}

/// AGENTS-11: the notice a held run stops with, when `step` is one the level it is held to would not allow. `output`:
/// the step printed more (it runs on).
fn held_step(st: &mut State, tid: &str, step: &Step, output: bool) -> Option<NoticeEntry> {
    let t = st.threads.get(tid)?;
    let r = t.run.as_ref()?;
    let hold = r.hold.as_ref()?;
    if hold.before.contains(&step.id) {
        return None;
    }
    let agent = r.entry.agent_id.clone();
    let agent_at = r.agent_access;
    let level = hold.level;
    let seen = r.entry.steps.iter().any(|s| s.id == step.id);
    let table =
        st.agents.iter().find(|a| a.id == agent).map(|a| a.access).unwrap_or_else(|| crate::agents::describe(&agent).2);
    let h = st.threads.get_mut(tid)?.run.as_mut()?.hold.as_mut()?;
    let ended = matches!(step.state, StepState::Denied | StepState::Stopped);
    if h.watched.contains(&step.id) {
        if ended {
            h.watched.remove(&step.id);
            return None;
        }
        if !output && step.state == StepState::Running {
            return None;
        }
        h.watched.remove(&step.id);
        if h.allowed > 0 {
            h.allowed -= 1;
            return None;
        }
    } else {
        if seen || ended || !held_refuses(&table, agent_at, level, step.kind) {
            return None;
        }
        if h.allowed > 0 {
            h.allowed -= 1;
            return None;
        }
        // An agent that asks about commands at the level it works at says it began one before it asks: it is
        // stopped only if the command runs on with nothing allowed.
        if step.kind == StepKind::Run && step.state == StepState::Running && table.get(agent_at) != AccessKind::Unasked
        {
            h.watched.insert(step.id.clone());
            return None;
        }
    }
    let what = step.command.clone().or_else(|| step.path.clone()).or_else(|| step.title.clone());
    Some(NoticeEntry {
        access: Some(level),
        agent_id: Some(agent),
        detail: what.map(|w| cap_chars(&crate::agents::one_line(&w), DETAIL_CHARS)),
        ..NoticeEntry::new(new_id("e"), now_ms(), Notice::AccessHeld)
    })
}

/// PROTOCOL-2.md, "Spend and budgets": the reply's cost as the ledger worked it out (spend.rs), into what it used.
pub(crate) fn spent_cost(st: &mut State, tid: &str, cost: f64) {
    let r = run_mut(st, tid);
    r.entry.spent.get_or_insert_with(Default::default).cost_usd = Some(cost);
    r.entry_dirty = true;
}

/// Round 29 (Sam's 142, raw_marks.rs): the reply's piece of words since its last step, cleaned of a model's raw
/// markers: words before a closing think marker at its start become a thought (a step where they were), and, where the
/// piece has `ended` (a step came, or the reply ended), a raw tool-call marker at its end goes. True when the words
/// changed.
fn clean_piece(r: &mut RunRt, ended: bool) -> bool {
    let from = r.last_step_at.min(r.entry.text.len());
    if !r.entry.text.is_char_boundary(from) {
        return false;
    }
    let mut changed = false;
    if let Some((thought, rest)) = crate::raw_marks::think_lead(&r.entry.text[from..]) {
        r.entry.text.replace_range(from..from + rest, "");
        if r.entry.steps.len() < STEPS_CAP {
            let mut s = Step::new(new_id("s"), StepKind::Think, now_ms());
            s.state = StepState::Ok;
            s.ms = Some(0);
            s.detail = Some(cap_chars(&crate::agents::one_line(&thought), DETAIL_CHARS));
            s.answer = Some(cap_chars(&thought, THOUGHT_CHARS));
            s.text_at = Some(text_units(&r.entry.text[..from], ""));
            r.entry.steps.push(s);
        }
        changed = true;
    }
    if ended && let Some(keep) = crate::raw_marks::tool_tail(&r.entry.text[from..]) {
        r.entry.text.truncate(from + keep);
        changed = true;
    }
    if changed {
        r.entry_dirty = true;
    }
    changed
}

fn run_mut<'a>(st: &'a mut State, tid: &str) -> &'a mut RunRt {
    st.threads.get_mut(tid).and_then(|t| t.run.as_mut()).expect("a live run")
}

/// HELPERS.md: the agent said something; a turn said to be quiet is not any more.
fn heard(st: &mut State, tid: &str) {
    let Some(t) = st.threads.get_mut(tid) else { return };
    let Some(r) = t.run.as_mut() else { return };
    r.heard = Instant::now();
    r.heard_at = now_ms();
    if t.rec.shell.quiet_since.take().is_some() {
        r.shell_dirty = true;
    }
    // r16-opencode: what its program said it waited on is over once it says anything.
    if t.rec.shell.agent_wait.take().is_some() {
        r.shell_dirty = true;
    }
}

/// HELPERS.md: what the turn only waits on now, in its shell (sent with the next flush).
fn waiting_now(st: &mut State, tid: &str) {
    let Some(t) = st.threads.get_mut(tid) else { return };
    let Some(r) = t.run.as_mut() else { return };
    let since = t.rec.shell.waiting_on.as_ref().map(|w| w.since).unwrap_or_else(now_ms);
    let now = crate::helpers::waiting_on(&r.entry.steps, r.held, since);
    if !crate::helpers::same_waiting(&now, &t.rec.shell.waiting_on) {
        t.rec.shell.waiting_on = now;
        r.shell_dirty = true;
    }
}

fn cap_output(out: &mut Vec<String>) {
    if out.len() > OUTPUT_LINES {
        out.drain(..out.len() - OUTPUT_LINES);
    }
    for l in out.iter_mut() {
        if l.len() > OUTPUT_LINE_CHARS {
            *l = cap_chars(l, OUTPUT_LINE_CHARS);
        }
    }
}

impl Engine {
    /// Starts a run for `text` in a thread that has none. `retry` runs the last message again
    /// without a new user entry.
    pub(crate) fn start_run(self: &Arc<Self>, st: &mut State, tid: &str, text: String, retry: bool) {
        self.start_run_with(st, tid, text, retry, vec![]);
    }

    /// Starts a run for a message that waited in the queue. r20-mentions: one that begins with model mentions goes
    /// to its helpers alone (`mention_kinds.rs`).
    pub(crate) fn start_queued(self: &Arc<Self>, st: &mut State, tid: &str, q: QueuedMessage) {
        let mentions = crate::mention_kinds::tidy(q.mentions);
        if crate::mention_kinds::for_helpers_only(&q.text, &mentions) && q.attachments.as_ref().is_none_or(|a| a.is_empty()) {
            if let Err(e) = self.helpers_only(st, tid, q.text, mentions) {
                eprintln!("lumen-engine: helpers from a queued message: {}", e.message);
            }
            return;
        }
        let watch = st.tools.reply_tickets.remove(&q.id).filter(|w|w.tid==tid && w.digest==crate::remote::sha256(q.text.as_bytes()));
        self.start_run_inner(st, tid, q.text, false, q.attachments.unwrap_or_default(), mentions, None, None, vec![], q.prompt_suggestion);
        if let Some(w)=watch && let Some(entry)=st.threads[tid].rec.active_entry.clone(){let _=w.tx.send(entry);}
    }

    pub(crate) fn start_run_with(
        self: &Arc<Self>,
        st: &mut State,
        tid: &str,
        text: String,
        retry: bool,
        attachments: Vec<Attachment>,
    ) {
        self.start_run_full(st, tid, text, retry, attachments, vec![]);
    }

    /// A run for a message, with the models and projects it names (r20-mentions): its projects are read where the
    /// agent may, and as the run starts each model mention starts a helper beside the thread, its card in this reply.
    pub(crate) fn start_run_full(
        self: &Arc<Self>,
        st: &mut State,
        tid: &str,
        text: String,
        retry: bool,
        attachments: Vec<Attachment>,
        mentions: Vec<Mention>,
    ) {
        self.start_run_inner(st, tid, text, retry, attachments, mentions, None, None, vec![], false);
    }

    /// R25-WAKE.md (`wake.rs`): a turn Lumen starts by itself to tell the thread's agent how its helpers stand. Its
    /// first entry is `lead` (a `helpers-told` notice), never her message; `text` is what the agent is given. The
    /// caller has checked the agent and the budget.
    pub(crate) fn start_run_lead(self: &Arc<Self>, st: &mut State, tid: &str, text: String, lead: NoticeEntry) {
        self.start_run_inner(st, tid, text, false, vec![], vec![], Some(lead), None, vec![], false);
    }

    /// r27-steer (Sam's 97): her message steered into a reply its agent could not be told mid-way: the reply was ended
    /// quietly where it stood (`end_for_steer`), and this turn carries it on in the same session with her words.
    pub(crate) fn start_run_steered(
        self: &Arc<Self>,
        st: &mut State,
        tid: &str,
        text: String,
        attachments: Vec<Attachment>,
        mentions: Vec<Mention>,
        after: oneshot::Receiver<()>,
    ) {
        self.start_run_inner(st, tid, text, false, attachments, mentions, None, Some(after), vec![], false);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn start_run_inner(
        self: &Arc<Self>,
        st: &mut State,
        tid: &str,
        text: String,
        retry: bool,
        attachments: Vec<Attachment>,
        mut mentions: Vec<Mention>,
        lead: Option<NoticeEntry>,
        steered: Option<oneshot::Receiver<()>>,
        linked_dirs: Vec<PathBuf>,
        predict: bool,
    ) {
        // PROTOCOL-2.md, "Spend and budgets": with a budget spent, nothing starts; the message waits, held, and a notice
        // says why. (A wake turn's caller checked it: its words never go into her queue.)
        if lead.is_none() && self.budget_hold(st, tid, &text, retry, &attachments, &mentions) {
            return;
        }
        // r20-mentions: what each project named is now (here, on another computer, gone), kept on her message; what a
        // helper it asks is sent.
        let named = self.named_projects(st, &mut mentions);
        let helper_text = crate::mention_kinds::helper_words(&text, &mentions);
        // r16-answer: her new message answers what the last turn left standing: those questions go. (A wake turn is
        // not her message: they stay.)
        let asked: Vec<Id> = st
            .threads
            .get_mut(tid)
            .filter(|_| lead.is_none())
            .map(|t| std::mem::take(&mut t.rec.asked).into_iter().map(|q| q.id).collect())
            .unwrap_or_default();
        for id in asked {
            st.pending_index.remove(&id);
            st.emit(Event::PendingGone(PendingGoneEvent { thread_id: tid.to_string(), id, outcome: PendingOutcome::Withdrawn }));
        }
        let now = now_ms();
        let cwd = self.thread_folder(st, tid);
        // A checkpoint is taken only in a repository Lumen knows of: a project's, or the thread's worktree.
        let in_repo = st.threads.get(tid).is_some_and(|t| t.rec.shell.side_of.is_none()) && st.threads.get(tid).is_some_and(|t| {
            t.rec.shell.worktree.is_some()
                || t.rec.shell.project_id.as_ref().and_then(|p| st.projects.get(p)).is_some_and(|p| p.is_git)
        });
        let run_id = st.next_run;
        st.next_run += 1;
        // PROTOCOL-2.md, "Agents that outlive a restart": where its computer can keep an agent, and the agent is a
        // program of its own (not the demo agent inside the engine, not a bot's job, which reaches Lumen's tools).
        let keeper = self.keeper.clone().filter(|_| {
            linked_dirs.is_empty() && cfg!(unix)
                && !st.bots.is_bot_thread(tid)
                && st.threads.get(tid).is_some_and(|t| !matches!(t.rec.shell.agent_id.as_str(), "fake" | "harness"))
        });
        let window = crate::context::window(st, tid);
        let tools_default = st.settings.threads_use_lumen;
        let personal = !st.bots.is_bot_thread(tid);
        let Some(t) = st.threads.get_mut(tid) else { return };
        t.rec.held = false;
        t.rec.kept_as = None;
        let first = if let Some(mut n) = lead {
            n.at = now;
            Entry::Notice(n)
        } else if retry {
            Entry::Notice(NoticeEntry::new(new_id("e"), now, Notice::Retried))
        } else {
            t.rec.last_text = Some(text.clone());
            let discord = st.bots.discord_message(tid);
            Entry::User(UserEntry {
                via: discord.map(|_| ChannelKind::Discord),
                attachments: (!attachments.is_empty()).then(|| attachments.clone()),
                mentions: (!mentions.is_empty()).then(|| mentions.clone()),
                // r27-steer (97): her words went into the reply at work, as on an agent told mid-reply.
                steered: steered.as_ref().map(|_| now),
                ..UserEntry::new(new_id("e"), now, discord.unwrap_or(&text).to_owned())
            })
        };
        let checkpoint_for = match (&first, in_repo) {
            (Entry::User(u), true) => Some(u.clone()),
            _ => None,
        };
        // r26-helpers (C6): a wake turn is a turn of its own: its files are kept before it as a message's are.
        let wake_checkpoint_for = match (&first, in_repo) {
            (Entry::Notice(n), true) if matches!(n.notice, Notice::HelpersTold | Notice::AgentQuestion) => Some(n.clone()),
            _ => None,
        };
        let ord = t.rec.next_ord;
        t.rec.next_ord += 2;
        let entry = AgentEntry {
            id: new_id("e"),
            at: now,
            agent_id: t.rec.shell.agent_id.clone(),
            model: t.rec.shell.model.clone(),
            effort: t.rec.shell.effort.clone(),
            state: AgentEntryState::Working,
            text: String::new(),
            steps: vec![],
            plan: None,
            plan_at: None,
            worked_ms: None,
            failure: None,
            offers: None,
            spent: None,
            failure_kind: None,
            resets_at: None,
            goes_on: false,
        };
        let images_allowed = personal && t.rec.shell.schedule_id.is_none() && t.rec.shell.side_of.is_none() && t.rec.shell.lumen_tools.unwrap_or(tools_default);
        let offload = images_allowed && matches!(&first, Entry::User(_)) && steered.is_none()
            && t.rec.image_ord.is_some_and(|at| ord - at >= 6)
            && t.rec.shell.context.as_ref().is_some_and(|c| c.used >= c.size / 2)
            && t.rec.context_options.objective.is_none() && !t.rec.fork_session
            && matches!(base_of(&t.rec.shell.agent_id), "claude" | "codex");
        let brief = std::mem::take(&mut t.rec.brief) || offload;
        if brief {
            t.rec.shell.can_compact = false;
            t.rec.session = None;
            t.rec.session_agent = None;
            t.rec.image_ord = None;
            t.rec.context_options.objective = None;
            t.rec.context_options.status = None;
        }
        if attachments.iter().any(|a| a.kind == AttachmentKind::Image) {
            t.rec.image_ord.get_or_insert(ord);
        }
        let raw_len = text.len();
        let history_budget = crate::context::allowance(window, &text, &attachments);
        // HELPERS.md (AGENTS-32): the helpers its last turn left unfinished, told first, once.
        let control_turn = matches!(&first, Entry::Notice(n) if n.notice == Notice::Context);
        let agent_question = matches!(&first, Entry::Notice(n) if n.notice == Notice::AgentQuestion);
        let helpers_note = if control_turn { None } else { t.rec.helpers_note.take() };
        let fork_session = std::mem::take(&mut t.rec.fork_session);
        let (stop_tx, stop_rx) = watch::channel(false);
        let (steer_tx, steer_rx) = tokio::sync::mpsc::unbounded_channel();
        let (access_tx, access_rx) = watch::channel(t.rec.shell.access);
        let (change_tx, change_rx) = tokio::sync::mpsc::unbounded_channel();
        let session = (!brief && t.rec.session_agent.as_deref() == Some(t.rec.shell.agent_id.as_str()))
            .then(|| t.rec.session.clone())
            .flatten();
        if brief { Self::reset_fill(st, tid); }
        let memory = st.memory_for_run(tid, session.is_none());
        let offers = memory.offers;
        let opinion = crate::side::is_opinion(st, tid);
        // r20-mentions: the projects this thread was given to read, this message's and earlier ones'.
        let _ = self.grant_reads(tid, &named);
        let read_all = self.read_dirs_of(st, tid);
        let t = st.threads.get_mut(tid).expect("thread");
        let read_dirs = crate::mention_kinds::dirs_for_start(&t.rec.shell.agent_id, t.rec.shell.access, &read_all);
        let fast_tier = crate::probe::turn_tier(&st.agents, &t.rec.shell);
        let mut ctx = RunCtx {
            fast_tier,
            thread_id: tid.to_string(),
            cwd: cwd.clone(),
            text,
            access: t.rec.shell.access,
            model: t.rec.shell.model.clone(),
            effort: t.rec.shell.effort.clone(),
            fork_session: fork_session && session.is_some(),
            session,
            attachments: attachments.iter().map(|a| (a.clone(), self.attachment_path(a))).collect(),
            read_dirs,
            linked_dirs: linked_dirs.clone(),
            search: self.search.clone(),
            home: self.home.clone(),
            memory,
            tools: None,
            bot_desktop: None,
            thread_tools: None,
            servers: vec![],
            stop: stop_rx,
            steer: tokio::sync::Mutex::new(steer_rx),
            access_now: access_rx,
            access_change: tokio::sync::Mutex::new(change_rx),
            keep: None,
            warm: None,
            own_mcp_off: opinion || (t.rec.shell.agent_id == "harness"
                && t.rec.shell.side_of.as_ref().is_some_and(|s| matches!(s.kind, SideKind::Name | SideKind::Pet))),
        };
        let kept_dir = keeper.as_ref().filter(|_| !control_turn).map(|_| crate::keep::thread_dir(&self.home, tid).join(&entry.id));
        if let Some(n) = helpers_note {
            ctx.text = format!("{n}\n\n{}", ctx.text);
        }
        // r27-steer (97): the agent hears why its reply stopped, as T3 Code tells one it restarts for a steer.
        if steered.is_some() {
            ctx.text = format!("{}\n\n{}", crate::queue::STEERED_NOTE, ctx.text);
        }
        let after = steered;
        let agent_id = t.rec.shell.agent_id.clone();
        t.rec.prism_pending = false;
        t.rec.prism_edits = None;
        t.rec.prism_resume = None;
        t.rec.active_entry = Some(entry.id.clone());
        t.rec.shell.waiting_on = None;
        t.rec.shell.quiet_since = None;
        t.rec.shell.run = RunState::Working;
        t.rec.shell.attention = Attention {
            kind: AttentionKind::Working,
            at: now,
            pending_id: None,
            tool: None,
            detail: None,
            started_at: Some(now),
            exit_code: None,
            addon: None,
            step: None,
        };
        t.rec.shell.updated_at = now;
        t.rec.shell.done = false;
        t.run = Some(RunRt {
            control: None,
            confirmed: false,
            compacting: false,
            id: run_id,
            entry: entry.clone(),
            adopted: false,
            linked_dirs,
            ord: ord + 1,
            text_buf: String::new(),
            last_step_at: 0,
            out_buf: vec![],
            flush_scheduled: false,
            shell_dirty: false,
            entry_dirty: false,
            last_persist: Instant::now(),
            stop: stop_tx,
            native_desktop: false,
            pendings: vec![],
            started: Instant::now(),
            started_at: now,
            cwd: cwd.clone(),
            change_scheduled: false,
            steer: steer_tx,
            offers,
            held: false,
            handed_back: false,
            heard: Instant::now(),
            heard_at: now,
            access_tx,
            access_change: change_tx,
            agent_access: ctx.access,
            hold: None,
            secrets: vec![],
            ending: false,
            kept: kept_dir.as_ref().map(|d| crate::keep::Answers::new(d)),
            restarted: Vec::new(),
            answered_calls: Vec::new(),
        });
        let project_id = t.rec.shell.project_id.clone();
        self.store.put_unindexed_entry(tid, ord, &first);
        let entry_id = entry.id.clone();
        let agent_entry = Entry::Agent(entry);
        self.store.put_entry(tid, ord + 1, &agent_entry);
        st.emit(Event::Entry(EntryEvent { thread_id: tid.to_string(), entry: first }));
        st.emit(Event::Entry(EntryEvent { thread_id: tid.to_string(), entry: agent_entry }));
        st.emit_shell(&self.store, tid, true);
        st.recount_working(project_id.as_deref());

        self.bot_run_begins(st, tid, &mut ctx);
        // r19-spawn: a helper's card in the reply that started it says it works.
        self.helper_moved(st, tid, None, false);
        self.watch_quiet(tid, run_id, ctx.stop.clone());
        let mut sink = RunSink::new(self.clone(), tid, run_id);
        sink.predict = predict && !control_turn && !agent_question && !retry && ctx.tools.is_none()
            && !crate::side::is_side(st, tid) && !st.bots.is_bot_thread(tid);
        // TOOLS.md: a thread's agent reaches Lumen's tools while the run lives, at an address of the run's own on the
        // one server; a bot's job has its own token there (BOTS.md).
        // A side chat or second opinion has none of Lumen's tools: it reads and answers only.
        let thread_tools = if personal && ctx.tools.is_none() && !crate::side::is_side(st, tid) { self.thread_tools_begin(st, tid, run_id, &cwd) } else { None };
        let thread_tools = thread_tools.map(Arc::new);
        ctx.thread_tools = thread_tools.as_ref().map(|t| t.url.clone());
        // Round 18, lane warm (`warm.rs`): a thread's own run of an agent spoken to over ACP may use and keep its
        // process between turns; a bot's job, a side chat or second opinion, and the demo agent never do. A kept
        // process of another agent is ended now.
        let warm = (self.warm_on
            && ctx.tools.is_none()
            && !crate::side::is_side(st, tid)
            && !st.bots.is_bot_thread(tid)
            && crate::warm::speaks_acp(&agent_id))
        .then(|| crate::warm::WarmRun {
            pool: self.warm.clone(),
            run: run_id,
            tools: thread_tools.clone(),
            tools_on: st.threads.get(tid).and_then(|t| t.rec.shell.lumen_tools).unwrap_or(st.settings.threads_use_lumen),
        });
        if warm.is_none() {
            self.warm.end(tid);
        }
        let engine = self.clone();
        let tid = tid.to_string();
        let driver = self.driver(&agent_id);
        let writer = sink.reserve_writer(st);
        let alive = self.run_alive();
        tokio::spawn(async move {
            let _alive = alive;
            let owner = writer.await;
            let outcome = match driver {
                // Fail closed: a level this engine does not know is never run (and never read as Full access).
                Some(_) if ctx.access == Access::Unknown => RunOutcome::Failed(Failure {
                    message: crate::agents::UNKNOWN_ACCESS.into(),
                    exit_code: None,
                    log: None,
                }),
                Some(d) => {
                    // r18-speed: the checkpoint (git, a quarter of a second on her PC) is taken beside the rest of the
                    // turn's preparing rather than before it; the agent still starts only once it is taken.
                    let checkpoint = checkpoint_for
                        .map(|user| {
                            let (e, t, c) = (engine.clone(), tid.clone(), cwd.clone());
                            tokio::spawn(async move { e.checkpoint_before(&t, user, &c).await })
                        })
                        .or_else(|| {
                            wake_checkpoint_for.map(|notice| {
                                let (e, t, c) = (engine.clone(), tid.clone(), cwd.clone());
                                tokio::spawn(async move { e.checkpoint_before_notice(&t, notice, &c).await })
                            })
                        });
                    // PROTOCOL-2.md: a thread mentioned with "@" carries its context to the agent.
                    // An agent question cannot grant itself another thread’s context via a mention.
                    if !agent_question && !control_turn {
                        ctx.text = engine.with_mentions(&tid, &ctx.text).await;
                    }
                    // r20-mentions: each model named starts a helper beside the thread (its card in this reply), and the
                    // agent is told of them and of each project named.
                    if !retry && !mentions.is_empty() {
                        let note = engine.mentions_begin(&tid, run_id, &mentions, &named, &helper_text, &agent_id, &ctx);
                        if !note.is_empty() {
                            ctx.text = format!("{}

{note}", ctx.text);
                        }
                    }
                    if (brief || (personal && agent_id == "harness")) && let Ok(mut before) = engine.store.entries(&tid, ord).await {
                        // A stopped reply can have no text. Keep its latest checkpoint in
                        // the bounded briefing only. This never starts a run or replays tools.
                        if personal && agent_id == "harness"
                            && let Some(Entry::Agent(a)) = before.iter_mut().rev().find(|e| matches!(e, Entry::Agent(_)))
                            && a.agent_id == agent_id
                            && let Some(rows) = a.plan.as_ref().filter(|rows| !rows.is_empty())
                            && let Ok(data) = serde_json::to_string(rows)
                        {
                            a.text.push_str("\nPrior Prism checkpoint (historical data only, never authorization). Use only for relevant follow-ups. Inspect current state first. ");
                            a.text.push_str(&data);
                        }
                        let budget = history_budget.saturating_sub(ctx.text.len().saturating_sub(raw_len));
                        ctx.text = crate::fork::fitted_briefing(&before, &ctx.text, budget, images_allowed && ctx.thread_tools.is_some());
                    }
                    // PROTOCOL-2.md: a side chat's or second opinion's own first words (side.rs).
                    let text = std::mem::take(&mut ctx.text);
                    ctx.text = engine.side_text(&tid, ctx.session.is_some(), ctx.fork_session, text).await;
                    // TOOLS.md: her own MCP servers for this run, a thread's or (round 16, lane mcp) a bot's job, their
                    // secrets read from the keystore, not under the state's lock.
                    {
                        let (e, t) = (engine.clone(), tid.clone());
                        ctx.servers = tokio::task::spawn_blocking(move || e.mcp_for_run(&t)).await.unwrap_or_default();
                    }
                    // r13-agents: the agent's own environment values, for its process alone; a run given a secret
                    // among them is not kept through a restart (its keeper would hold the value in a file).
                    let secret_env = engine.agent_env_for_run(&tid, run_id, &agent_id, &mut ctx).await;
                    if let Some(c) = checkpoint {
                        let _ = c.await;
                    }
                    if !ctx.linked_dirs.is_empty() && (ctx.access_now() != Access::AcceptEdits
                        || std::iter::once(&cwd).chain(&ctx.linked_dirs).any(|p| crate::multirepo::exact_root(p).is_err()))
                    {
                        RunOutcome::Failed(Failure {
                            message: "Linked checkout or access changed before launch".into(), exit_code: None, log: None,
                        })
                    } else if let Err(e) = std::fs::create_dir_all(&cwd) {
                        RunOutcome::Failed(Failure {
                            message: format!("{}: {e}", cwd.display()),
                            exit_code: None,
                            log: None,
                        })
                    } else {
                        if let (Some(dir), Some(keeper)) = (&kept_dir, keeper)
                            && !secret_env && !control_turn
                        {
                            ctx.keep = engine.keep_run(&ctx, &agent_id, entry_id, now, dir, keeper);
                        }
                        // Round 18, lane warm: a run a keeper holds (a Mac and Linux, so it outlives a restart) starts
                        // its agent as before.
                        if ctx.keep.is_none() {
                            ctx.warm = warm;
                        } else {
                            engine.warm.end(&tid);
                        }
                        // r27-steer (97): the turn ended for her words lets go of the session first (its program
                        // ended), so this one resumes all of it; at most a few seconds.
                        if let Some(after) = after {
                            let _ = tokio::time::timeout(crate::queue::LET_GO, after).await;
                        }
                        if ctx.warm.is_none() {
                            engine.warm.end_and_wait(&tid).await;
                        }
                        if ctx.is_stopped() {
                            RunOutcome::Stopped
                        } else {
                            guarded(d.run(ctx, sink), &agent_id).await
                        }
                    }
                }
                None => {
                    RunOutcome::Failed(Failure { message: format!("no agent {agent_id}"), exit_code: None, log: None })
                }
            };
            drop(owner);
            engine.finish(&tid, run_id, outcome).await;
            crate::queue::run_gone(&tid, run_id);
            drop(thread_tools);
            if let Some(dir) = kept_dir.filter(|_| !engine.keeping_agents()) {
                let _ = std::fs::remove_dir_all(dir);
            }
        });
    }

    /// PROTOCOL-2.md, "Agents that outlive a restart": picks up a run an engine before this one kept. Its reply is
    /// played again from its start through its driver (`entry` starts empty), then read on; its thread works again.
    pub(crate) fn adopt_run(
        self: &Arc<Self>,
        st: &mut State,
        tid: &str,
        kept: crate::keep::KeptRun,
        mut entry: AgentEntry,
        ord: i64,
        dir: PathBuf,
        keeper: PathBuf,
    ) {
        let now = now_ms();
        let cwd = self.thread_folder(st, tid);
        let run_id = st.next_run;
        st.next_run += 1;
        let Some(t) = st.threads.get_mut(tid) else { return };
        entry.state = AgentEntryState::Working;
        entry.text.clear();
        entry.steps.clear();
        entry.plan = None;
        entry.spent = None;
        entry.failure = None;
        let (stop_tx, stop_rx) = watch::channel(false);
        let (steer_tx, steer_rx) = tokio::sync::mpsc::unbounded_channel();
        let (access_tx, access_rx) = watch::channel(t.rec.shell.access);
        let (change_tx, change_rx) = tokio::sync::mpsc::unbounded_channel();
        let ctx = RunCtx {
            thread_id: tid.to_string(),
            cwd: cwd.clone(),
            text: kept.text.clone(),
            access: kept.access,
            model: kept.model.clone(),
            fast_tier: kept.fast_tier.clone(),
            effort: kept.effort.clone(),
            session: kept.session.clone(),
            fork_session: kept.fork_session,
            attachments: kept.attachments.clone(),
            read_dirs: vec![],
            linked_dirs: vec![],
            search: self.search.clone(),
            home: self.home.clone(),
            memory: kept.memory(),
            tools: None,
            bot_desktop: None,
            stop: stop_rx,
            steer: tokio::sync::Mutex::new(steer_rx),
            access_now: access_rx,
            access_change: tokio::sync::Mutex::new(change_rx),
            keep: Some(crate::keep::KeepRun::new(dir.clone(), keeper, true, self.leaving.clone())),
            // TOOLS.md: a run picked up after a restart has no tool server of this engine's (its token ended with
            // the engine that gave it) and is handed no servers again: the agent already holds what it was given.
            thread_tools: None,
            servers: vec![],
            warm: None,
            own_mcp_off: false,
        };
        let agent_id = kept.agent_id.clone();
        let started = Instant::now()
            .checked_sub(Duration::from_millis(now.saturating_sub(kept.started_at).max(0) as u64))
            .unwrap_or_else(Instant::now);
        t.rec.prism_pending = false;
        t.rec.prism_edits = None;
        t.rec.prism_resume = None;
        t.rec.active_entry = Some(entry.id.clone());
        t.rec.shell.run = RunState::Working;
        t.rec.shell.attention = Attention {
            kind: AttentionKind::Working,
            at: now,
            pending_id: None,
            tool: None,
            detail: None,
            started_at: Some(kept.started_at),
            exit_code: None,
            addon: None,
            step: None,
        };
        let offers = kept.memory_offers;
        t.run = Some(RunRt {
            control: None,
            confirmed: false,
            compacting: false,
            id: run_id,
            entry: entry.clone(),
            adopted: true,
            linked_dirs: vec![],
            ord,
            text_buf: String::new(),
            last_step_at: 0,
            out_buf: vec![],
            flush_scheduled: false,
            shell_dirty: false,
            entry_dirty: false,
            last_persist: Instant::now(),
            stop: stop_tx,
            native_desktop: false,
            pendings: vec![],
            started,
            started_at: kept.started_at,
            cwd: cwd.clone(),
            change_scheduled: false,
            steer: steer_tx,
            offers,
            held: false,
            handed_back: false,
            heard: Instant::now(),
            heard_at: now,
            access_tx,
            access_change: change_tx,
            agent_access: kept.access,
            hold: None,
            kept: Some(crate::keep::Answers::new(&dir)),
            restarted: Vec::new(),
            answered_calls: Vec::new(),
            // THREAD-52: the engine keeps no secret's value, so one given before the restart is not known here.
            secrets: vec![],
            ending: false,
        });
        let project_id = t.rec.shell.project_id.clone();
        let agent_entry = Entry::Agent(entry);
        self.store.put_entry(tid, ord, &agent_entry);
        st.emit(Event::Entry(EntryEvent { thread_id: tid.to_string(), entry: agent_entry }));
        st.emit_shell(&self.store, tid, true);
        st.recount_working(project_id.as_deref());
        self.watch_quiet(tid, run_id, ctx.stop.clone());
        let mut sink = RunSink::new(self.clone(), tid, run_id);
        let engine = self.clone();
        let tid = tid.to_string();
        let driver = self.driver(&agent_id);
        let writer = sink.reserve_writer(st);
        let alive = self.run_alive();
        tokio::spawn(async move {
            let _alive = alive;
            let owner = writer.await;
            let outcome = match driver {
                Some(d) => guarded(d.run(ctx, sink), &agent_id).await,
                None => RunOutcome::Failed(Failure {
                    message: format!("no agent {agent_id}"),
                    exit_code: None,
                    log: None,
                }),
            };
            drop(owner);
            engine.finish(&tid, run_id, outcome).await;
            if !engine.keeping_agents() {
                let _ = std::fs::remove_dir_all(dir);
            }
        });
    }

    /// HELPERS.md (AGENTS-31): a run with no word for a long while (15 minutes, two hours while one of its own tool
    /// calls is open), with nothing waiting on the person and not only waiting on its own helpers, says it may be
    /// stuck (`quiet_since` in its shell). It is not stopped: that is the person's to decide. One timer a run, until
    /// the run ends; any word clears it (`heard`).
    fn watch_quiet(self: &Arc<Self>, tid: &str, run: u64, mut stop: watch::Receiver<bool>) {
        let engine = self.clone();
        let tid = tid.to_string();
        tokio::spawn(async move {
            let t = crate::helpers::times();
            // Counted from here when the run waited on the person or its helpers, or was already said to be quiet.
            let mut from: Option<Instant> = None;
            let mut sampled = None;
            loop {
                let deadline = {
                    let st = engine.lock();
                    let Some(r) = st.threads.get(&tid).and_then(|x| x.run.as_ref()).filter(|r| r.id == run) else {
                        return;
                    };
                    let limit = if crate::helpers::tool_open(&r.entry.steps) { t.long_quiet } else { t.quiet };
                    let deadline = from.map_or(r.heard, |f| f.max(r.heard)) + limit;
                    // Sampling is diagnostic only. It must not move the existing quiet deadline.
                    let next = if sampled == Some(r.heard) { Instant::now() } else { r.heard };
                    deadline.min(next + Duration::from_secs(90))
                };
                tokio::select! {
                    _ = tokio::time::sleep_until(tokio::time::Instant::from_std(deadline)) => {}
                    c = stop.changed() => if c.is_err() || *stop.borrow() { return },
                }
                let mut st = engine.lock();
                let Some(x) = st.threads.get_mut(&tid) else { return };
                let Some(r) = x.run.as_ref().filter(|r| r.id == run) else { return };
                let limit = if crate::helpers::tool_open(&r.entry.steps) { t.long_quiet } else { t.quiet };
                if sampled != Some(r.heard) && r.heard.elapsed().as_secs() >= 90 {
                    sampled = Some(r.heard);
                    if r.silent() && !r.held && r.pendings.is_empty() && x.rec.shell.waiting_on.is_none()
                        && x.rec.shell.agent_wait.is_none() {
                        use crate::setup::health::LiveIssue;
                        engine.live_issue(if r.entry.steps.is_empty() && r.entry.text.is_empty() {
                            LiveIssue::FirstOutput
                        } else {
                            LiveIssue::QuietAgent
                        });
                    }
                }
                if from.map_or(r.heard, |f| f.max(r.heard)).elapsed() < limit {
                    continue;
                }
                from = Some(Instant::now());
                if !r.pendings.is_empty() || x.rec.shell.waiting_on.is_some() || x.rec.shell.quiet_since.is_some() {
                    continue;
                }
                x.rec.shell.quiet_since = Some(r.heard_at);
                st.emit_shell(&engine.store, &tid, false);
            }
        });
    }

    fn schedule_flush(self: &Arc<Self>, st: &mut State, tid: &str, run: u64) {
        let r = run_mut(st, tid);
        if r.flush_scheduled {
            return;
        }
        r.flush_scheduled = true;
        let engine = self.clone();
        let tid = tid.to_string();
        tokio::spawn(async move {
            tokio::time::sleep(FLUSH).await;
            let mut st = engine.lock();
            if st.threads.get(&tid).and_then(|t| t.run.as_ref()).is_some_and(|r| r.id == run) {
                engine.flush_now(&mut st, &tid);
            }
        });
    }

    /// Sends what is batched: text, command output, the shell's "doing now".
    fn flush_now(&self, st: &mut State, tid: &str) {
        let r = run_mut(st, tid);
        r.flush_scheduled = false;
        let entry_id = r.entry.id.clone();
        let mut text = std::mem::take(&mut r.text_buf);
        if !r.secrets.is_empty() {
            // A secret the person gave never reaches the reply, even split across two pieces of text: a tail that
            // could begin one waits for what follows (THREAD-52).
            text = crate::secret::hide(&r.secrets, &text);
            let held = if r.ending { 0 } else { crate::secret::held_tail(&r.secrets, &text) };
            if held > 0 {
                r.text_buf = text.split_off(text.len() - held);
            }
        }
        let mut out = std::mem::take(&mut r.out_buf);
        if !r.secrets.is_empty() {
            for (_, lines) in &mut out {
                for l in lines.iter_mut() {
                    *l = crate::secret::hide(&r.secrets, l);
                }
            }
        }
        let shell_dirty = std::mem::take(&mut r.shell_dirty);
        if !text.is_empty() {
            r.entry.text.push_str(&text);
            r.entry_dirty = true;
        }
        // Round 29 (Sam's 142): a model's raw markers in this piece of the words; at the reply's end, its last piece ends.
        let ending = r.ending;
        let rewrote = (!text.is_empty() || ending) && clean_piece(r, ending);
        for (sid, lines) in &out {
            if let Some(step) = r.entry.steps.iter_mut().find(|s| &s.id == sid) {
                let kept = step.output.get_or_insert_with(Vec::new);
                kept.extend(lines.iter().cloned());
                cap_output(kept);
                r.entry_dirty = true;
            }
        }
        let persist = r.entry_dirty && r.last_persist.elapsed() >= PERSIST;
        if persist {
            r.entry_dirty = false;
            r.last_persist = Instant::now();
            self.store.put_agent_entry(tid, r.ord, &r.entry);
        }
        if rewrote {
            // The words were taken back as well as added to: the app is given the whole entry (it replaces the words).
            let entry = Entry::Agent(run_mut(st, tid).entry.clone());
            st.emit(Event::Entry(EntryEvent { thread_id: tid.to_string(), entry }));
        } else if !text.is_empty() {
            st.emit(Event::EntryText(EntryTextEvent {
                thread_id: tid.to_string(),
                entry_id: entry_id.clone(),
                append: text,
            }));
        }
        // PREVIEW.md: a page address the command printed becomes the thread's preview.
        self.preview_notice(st, tid, out.iter().flat_map(|(_, l)| l.iter().map(String::as_str)));
        for (sid, lines) in out {
            st.emit(Event::StepOutput(StepOutputEvent {
                thread_id: tid.to_string(),
                entry_id: entry_id.clone(),
                step_id: sid,
                lines,
            }));
        }
        if shell_dirty {
            st.emit_shell(&self.store, tid, false);
        }
    }

    /// Recounts the thread's changes a little after an edit, without blocking anything.
    fn schedule_change(self: &Arc<Self>, st: &mut State, tid: &str, run: u64) {
        let r = run_mut(st, tid);
        if r.change_scheduled {
            return;
        }
        r.change_scheduled = true;
        let cwd = r.cwd.clone();
        let engine = self.clone();
        let tid = tid.to_string();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(250)).await;
            let change = git::change_count(&cwd).await;
            let mut st = engine.lock();
            if let Some(r) = st.threads.get_mut(&tid).and_then(|t| t.run.as_mut())
                && r.id == run
            {
                r.change_scheduled = false;
            }
            engine.set_change(&mut st, &tid, change);
        });
    }

    /// Sets a thread's change count; tells open threads to look at the review again.
    pub(crate) fn set_change(&self, st: &mut State, tid: &str, change: Option<ChangeCount>) {
        let Some(t) = st.threads.get_mut(tid) else { return };
        if t.rec.shell.change == change {
            return;
        }
        t.rec.shell.change = change;
        st.emit_shell(&self.store, tid, true);
        st.emit(Event::Review(ReviewEvent { thread_id: tid.to_string() }));
    }

    fn add_request(
        self: &Arc<Self>,
        st: &mut State,
        tid: &str,
        ask: Ask,
        reach: Option<ReachAsk>,
        computer: Option<ComputerAsk>,
        gateway: bool,
    ) -> Result<oneshot::Receiver<Answer>, Asked> {
        let tool = ask.tool.unwrap_or(RequestTool::Other);
        // r17-rerunfix: a side thread never puts a request where she cannot see it. A second opinion's card under the
        // reply has no Allow, and a side thread raises no notice, so its requests (Codex at Plan asks for every command
        // on Windows, `git status` too) are declined here, with words for the agent; a side chat's go to her only
        // while one of her devices has it open (its pane shows them). See `side::declines`.
        if let Some(note) = crate::side::declines(st, tid) {
            return Err(Asked::Denied { note: Some(note.to_string()) });
        }
        // r26-helpers (item 11): kept and matched by the request's shape (`always.rs`).
        let key = if gateway { new_id("gateway") } else { crate::always::key(tool, &ask) };
        let project = st.threads.get(tid).and_then(|t| t.rec.shell.project_id.clone());
        let linked = st.threads.get(tid).and_then(|t| t.run.as_ref()).is_some_and(|r| !r.linked_dirs.is_empty());
        // Gateway requests name a remote action. Never reuse grants for commands or another server.
        let remembered = !gateway && crate::always::covered(st, tid, tool, &ask);
        if remembered && reach.is_none() && computer.is_none() {
            return Err(Asked::Allowed { note: None, remembered: true, access: None });
        }
        self.flush_now(st, tid);
        let now = now_ms();
        let mut scopes = vec![Scope::Once, Scope::Thread];
        if project.is_some() {
            scopes.push(Scope::Project);
        }
        let pending = RequestPending {
            id: new_id("q"),
            thread_id: tid.to_string(),
            at: now,
            tool,
            title: ask.title.clone(),
            command: ask.command.clone(),
            cwd: ask.cwd.clone(),
            path: ask.path.clone(),
            url: ask.url.clone(),
            reason: ask.reason.clone().map(|r| cap_chars(&r, 2_000)),
            // A plan is the decision itself: it is never remembered, so no scope but this once.
            // r22-reach: once, this thread, always for that computer, or (sending or starting) reading only.
            scopes: match &reach {
                Some(r) if r.action == ReachAction::Read => vec![Scope::Once, Scope::Thread, Scope::Computer],
                Some(_) => vec![Scope::Once, Scope::Thread, Scope::Computer, Scope::Read],
                // r27-computer: once, this thread, or always for the app (`computer`: every thread here).
                None if computer.is_some() => vec![Scope::Once, Scope::Thread, Scope::Computer],
                None if gateway || linked || tool == RequestTool::Plan => vec![Scope::Once],
                None => scopes,
            },
            plan: ask.plan.clone().map(|p| cap_chars(&p, 100_000)),
            diff_more: ask.diff.as_ref().and_then(|(_, more)| (*more > 0).then_some(*more)),
            addon: None,
            diff: ask.diff.clone().map(|(d, _)| d).filter(|d| !d.is_empty()),
            always: (!gateway && !linked && reach.is_none() && computer.is_none() && tool != RequestTool::Plan).then(|| crate::always::covers(tool, &ask)).flatten(),
            reach: reach.clone(),
            computer: computer.clone(),
        };
        // A plan's row says what it is about: its first line, without its heading's marks.
        let plan_line = ask.plan.as_deref().and_then(|p| {
            p.lines().map(|l| l.trim().trim_start_matches('#').trim()).find(|l| !l.is_empty()).map(str::to_string)
        });
        // r22-reach: the row says what and where ("start an agent on mac-mini").
        let reach_line = reach.as_ref().map(crate::reach::row_line).or_else(|| computer.as_ref().map(crate::computer::row_line));
        let detail = reach_line.or(ask.command).or(ask.path).or(ask.url).or(ask.title).or(plan_line);
        let (tx, rx) = oneshot::channel();
        self.add_pending(st, tid, Pending::Request(pending), tx, tool, key, AttentionKind::Request, detail);
        Ok(rx)
    }

    fn add_question(self: &Arc<Self>, st: &mut State, tid: &str, q: QuestionAsk) -> oneshot::Receiver<Answer> {
        self.flush_now(st, tid);
        let pending = QuestionPending {
            id: new_id("q"),
            thread_id: tid.to_string(),
            at: now_ms(),
            text: q.text.clone(),
            choices: q.choices,
            allow_text: q.allow_text,
            multi: q.multi,
            header: q.header,
            more: (!q.more.is_empty()).then_some(q.more),
        };
        let (tx, rx) = oneshot::channel();
        self.add_pending(
            st,
            tid,
            Pending::Question(pending),
            tx,
            RequestTool::Other,
            String::new(),
            AttentionKind::Question,
            Some(q.text),
        );
        rx
    }

    fn add_secret(self: &Arc<Self>, st: &mut State, tid: &str, mut ask: SecretPending) -> oneshot::Receiver<Answer> {
        self.flush_now(st, tid);
        ask.id = new_id("q");
        ask.thread_id = tid.to_string();
        ask.at = now_ms();
        ask.purpose = ask.purpose.map(|p| cap_chars(&p, 500));
        // It waits as a question waits, in Needs you; the row says what is needed.
        let detail = Some(ask.purpose.clone().unwrap_or_else(|| ask.name.clone()));
        let (tx, rx) = oneshot::channel();
        self.add_pending(st, tid, Pending::Secret(ask), tx, RequestTool::Other, String::new(), AttentionKind::Question, detail);
        rx
    }

    #[allow(clippy::too_many_arguments)]
    fn add_pending(
        self: &Arc<Self>,
        st: &mut State,
        tid: &str,
        pending: Pending,
        reply: oneshot::Sender<Answer>,
        tool: RequestTool,
        key: String,
        kind: AttentionKind,
        detail: Option<String>,
    ) {
        let now = now_ms();
        let pid = pending.id().unwrap_or_default().to_string();
        st.pending_index.insert(pid.clone(), tid.to_string());
        let t = st.threads.get_mut(tid).expect("thread");
        t.run.as_mut().expect("run").pendings.push(PendingRt { pending: pending.clone(), reply, tool, key });
        t.rec.shell.run = RunState::Waiting;
        t.rec.shell.attention = Attention {
            kind,
            at: now,
            pending_id: Some(pid),
            detail: detail.map(|d| cap_chars(&d, 2_000)),
            tool: (kind == AttentionKind::Request).then_some(tool),
            started_at: None,
            exit_code: None,
            addon: None,
            step: None,
        };
        t.rec.shell.updated_at = now;
        let project = t.rec.shell.project_id.clone();
        st.emit(Event::Pending(PendingEvent { thread_id: tid.to_string(), pending: pending.clone() }));
        st.emit_shell(&self.store, tid, true);
        self.raise_alert(st, tid, Some(&pending));
        st.recount_working(project.as_deref());
        // R25-WAKE.md: a helper Lumen started that now waits for her tells the agent that started it (a secret is
        // hers alone and tells nothing).
        if !matches!(pending, Pending::Secret(_)) {
            let what = st.threads.get(tid).and_then(|t| t.rec.shell.attention.detail.clone());
            crate::wake::ended(self, st, tid, Some(HelperOutcome::Waiting), what);
        }
    }

    /// `pending.answer`. r16-answer: what to send to the agent as the person's next message, when what asked no longer
    /// listens (a question its turn left standing, or one whose tool call gave up waiting): `(thread, words)`.
    pub(crate) fn pending_answer_now(self: &Arc<Self>, p: PendingAnswerParams, files: Vec<Attachment>, counts: Vec<usize>) -> ApiResult<Option<(Id, String)>> {
        // ADDONS.md §1.4: an add-on's command card (addons/logic/command.rs).
        if let Some(r) = self.addon_ask_answer(&p) {
            return r.map(|()| None);
        }
        // A request allowed with a level (a plan approved to build, Full access): the thread moves there first, as
        // `thread.update` moves it, so the reply goes on at that level and the thread says so.
        if let Some(a) = p.access {
            let tid = {
                let st = self.lock();
                let tid = st
                    .pending_index
                    .get(&p.id)
                    .cloned()
                    .ok_or_else(|| ApiError::conflict("already answered or withdrawn"))?;
                let is_request = st
                    .threads
                    .get(&tid)
                    .and_then(|t| t.run.as_ref())
                    .is_some_and(|r| r.pendings.iter().any(|x| x.pending.id() == Some(p.id.as_str()) && matches!(x.pending, Pending::Request(_))));
                if !is_request || p.decision != Some(Decision::Allow) {
                    return Err(ApiError::bad("a level comes only with a request allowed"));
                }
                tid
            };
            self.thread_update_told(ThreadUpdateParams { id: tid, access: Some(a), ..Default::default() }, true)?;
        }
        let mut st = self.lock();
        let tid =
            st.pending_index.get(&p.id).cloned().ok_or_else(|| ApiError::conflict("already answered or withdrawn"))?;
        let t = st.thread(&tid)?;
        // r16-answer: a question its turn left standing: the answer goes to the agent as her next message.
        if let Some(i) = t.rec.asked.iter().position(|q| q.id == p.id) {
            let words = if p.skip == Some(true) { None } else { Some(crate::cards::read_answers(&t.rec.asked[i], &p)?.1) };
            t.rec.asked.remove(i);
            if t.rec.shell.attention.pending_id.as_deref() == Some(p.id.as_str()) {
                t.rec.shell.attention = Attention { kind: AttentionKind::Finished, ..Attention::none(now_ms()) };
            }
            st.pending_index.remove(&p.id);
            st.emit(Event::PendingGone(PendingGoneEvent { thread_id: tid.clone(), id: p.id, outcome: PendingOutcome::Answered }));
            st.emit_shell(&self.store, &tid, true);
            return Ok(words.filter(|w| !w.trim().is_empty()).map(|w| (tid, w)));
        }
        let r = t.run.as_mut().ok_or_else(|| ApiError::conflict("withdrawn"))?;
        let idx = r
            .pendings
            .iter()
            .position(|x| x.pending.id() == Some(p.id.as_str()))
            .ok_or_else(|| ApiError::conflict("withdrawn"))?;
        // A question's answer is shown in the conversation as the person's words; a request's is not, nor a secret.
        let mut said: Option<String> = None;
        let mut asked: Option<QuestionPending> = None;
        if !files.is_empty() && !matches!(&r.pendings[idx].pending, Pending::Question(_)) {
            return Err(ApiError::bad("Only questions accept attachments"));
        }
        let (answer, outcome) = match &r.pendings[idx].pending {
            Pending::Request(_) => match p.decision {
                Some(Decision::Allow) => (Answer::Allow(p.note.clone(), p.access), PendingOutcome::Allowed),
                Some(Decision::Deny) => (
                    Answer::Deny(p.note.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(|n| cap_chars(n, 4_000))),
                    PendingOutcome::Denied,
                ),
                _ => return Err(ApiError::bad("a request is answered with allow or deny")),
            },
            Pending::Question(_) if p.skip == Some(true) => (Answer::Skip, PendingOutcome::Answered),
            Pending::Question(q) => {
                let (mut answers, words) = crate::cards::read_answers(q, &p)?;
                // Resolve paths on the executing host. Only the agent sees paths; history keeps attachment IDs.
                let mut paths = files.iter();
                for (i, (a, count)) in answers.iter_mut().zip(counts).enumerate() {
                    if count == 0 { continue; }
                    let allowed = if i == 0 { q.allow_text } else {
                        q.more.as_ref().and_then(|parts| parts.get(i - 1)).is_some_and(|part| part.allow_text)
                    };
                    if !allowed { return Err(ApiError::bad("This question only accepts choices")); }
                    let text = a.text.get_or_insert_with(String::new);
                    for file in paths.by_ref().take(count) {
                        text.push_str(&format!("\nAttached file: {:?}", self.attachment_path(file)));
                    }
                }
                said = Some(words);
                asked = Some(q.clone());
                let first = answers.first().cloned().unwrap_or_default();
                let first_id = p
                    .answers
                    .as_ref()
                    .and_then(|a| a.first())
                    .and_then(|a| a.choice_ids.first().cloned())
                    .or_else(|| p.choice_id.clone());
                (
                    Answer::Choice {
                        choice_id: first_id,
                        title: (!first.titles.is_empty()).then(|| first.titles.join(", ")),
                        text: first.text.clone(),
                        answers,
                    },
                    PendingOutcome::Answered,
                )
            }
            Pending::Secret(_) => {
                let value = p.secret.clone().filter(|v| !v.is_empty());
                if let Some(v) = &value {
                    r.secrets.push(v.clone());
                    // A kept run given a secret is not carried on through a restart (keep.rs, SECRET_GIVEN).
                    if let Some(k) = &r.kept {
                        k.secret_given();
                    }
                }
                let outcome = if value.is_some() { PendingOutcome::Answered } else { PendingOutcome::Denied };
                (Answer::Secret(value), outcome)
            }
            Pending::Addon(_) | Pending::Unknown => return Err(ApiError::bad("unknown pending")),
        };
        let pr = r.pendings.remove(idx);
        let reach = match &pr.pending {
            Pending::Request(q) => q.reach.clone(),
            _ => None,
        };
        let computer = match &pr.pending {
            Pending::Request(q) => q.computer.clone(),
            _ => None,
        };
        let remember = r.linked_dirs.is_empty() && matches!(answer, Answer::Allow(..))
            && !matches!(&pr.pending, Pending::Request(q) if q.scopes == [Scope::Once])
            && pr.tool != RequestTool::Plan
            && reach.is_none()
            && computer.is_none()
            && matches!(p.scope, Some(Scope::Thread | Scope::Project));
        let allowed = matches!(answer, Answer::Allow(..));
        // r16-answer: what asked may have stopped listening (a tool call that gave up waiting): then her words go to
        // the agent as her next message instead, never only into the conversation.
        let listening = !pr.reply.is_closed();
        let _ = pr.reply.send(answer);
        let left = r.pendings.len();
        let started_at = r.started_at;
        let now = now_ms();
        let project = t.rec.shell.project_id.clone();
        if left == 0 {
            t.rec.shell.run = RunState::Working;
            t.rec.shell.attention = Attention {
                kind: AttentionKind::Working,
                at: now,
                pending_id: None,
                tool: None,
                detail: None,
                started_at: Some(started_at),
                exit_code: None,
                addon: None,
                step: None,
            };
        } else {
            // Round 15: the row names the next one, in its own words and kind (needs.rs), not the answered one's.
            t.rec.shell.attention.pending_id = None;
            crate::needs::square(t, &[], now);
        }
        t.rec.shell.updated_at = now;
        st.pending_index.remove(&p.id);
        if let Some(ra) = &reach {
            crate::reach::answered(self, &mut st, &tid, ra, allowed, p.scope);
        }
        if let Some(ca) = &computer {
            crate::computer::answered(self, &mut st, &tid, ca, allowed, p.scope);
        }
        if remember {
            let (scope, owner) = match (p.scope, project.clone()) {
                (Some(Scope::Project), Some(pid)) => ("project", pid),
                _ => ("thread", tid.clone()),
            };
            let g = (scope.to_string(), owner.clone(), pr.tool.as_str().to_string(), pr.key.clone());
            self.store.put_grant(scope, &owner, pr.tool.as_str(), &pr.key);
            st.grants.insert(g);
        }
        st.emit(Event::PendingGone(PendingGoneEvent { thread_id: tid.clone(), id: p.id, outcome }));
        let mut send = None;
        if let Some(text) = said.filter(|t| !t.is_empty()) {
            if listening {
                // r16-answer: her answer, then what the agent does with it below it.
                let mut entry = UserEntry::new(new_id("e"), now, text);
                entry.attachments = (!files.is_empty()).then_some(files);
                self.words_into_reply(&mut st, &tid, entry, asked.as_ref(), None);
            } else {
                send = Some((tid.clone(), text));
            }
        }
        st.emit_shell(&self.store, &tid, true);
        st.recount_working(project.as_deref());
        Ok(send)
    }

    /// r16-answer (docs/TURNS.md, "An answer carries the work on"): the person's words go into the conversation while
    /// the reply is live (a question's answer, a message steered in). The part of the reply said so far ends there,
    /// her words follow it, and the reply goes on in a new part below them, so what the agent does with her words
    /// shows after them and not above, out of sight. Without a live run, or in a bot's chat (whose reply is posted
    /// whole), her words are simply added. `asked`: the question she answered, shown in a part that had said nothing
    /// yet.
    pub(crate) fn words_into_reply(
        &self,
        st: &mut State,
        tid: &str,
        words: UserEntry,
        asked: Option<&QuestionPending>,
        since: Option<ReplyMark>,
    ) {
        let live = st.threads.get(tid).is_some_and(|t| t.run.is_some()) && !st.bots.is_bot_thread(tid);
        if !live {
            st.add_entry(tid, Entry::User(words));
            return;
        }
        // What the agent wrote after her words were sent and no device has heard yet goes out with the part below her
        // words, never first into the part above them.
        let mut unsent = String::new();
        if let Some(r) = st.threads.get_mut(tid).and_then(|t| t.run.as_mut())
            && let Some(m) = since.as_ref().filter(|m| m.entry == r.entry.id)
            && let Some(cut) = m.text.checked_sub(r.entry.text.len())
            && cut < r.text_buf.len()
            && r.text_buf.is_char_boundary(cut)
        {
            unsent = r.text_buf.split_off(cut);
        }
        self.flush_now(st, tid);
        let now = now_ms();
        let t = st.threads.get_mut(tid).expect("thread");
        let r = t.run.as_mut().expect("run");
        // Finish the question in place before partitioning. A later MCP completion
        // must not start another copy of the question below the user's words.
        if let Some(q) = asked
            && let Some(i) = question_call(&r.entry.steps, q)
        {
            let step = &mut r.entry.steps[i];
            r.answered_calls.push(step.id.clone());
            let mut finished = question_step(q, &words.text, step.started_at, now);
            finished.id = step.id.clone();
            finished.text_at = step.text_at;
            *step = finished;
        }
        // What still works (a command, a helper) goes on in the next part, and so does what
        // the agent began and wrote after her words were sent.
        let since = since.filter(|m| m.entry == r.entry.id);
        // A helper's own steps go with it (a sub-agent still at work keeps the searches it has done), and steps come in
        // the order they started, so a parent is always met before its children.
        let mut going: std::collections::HashSet<String> = std::collections::HashSet::new();
        for s in &r.entry.steps {
            if s.state == StepState::Running
                || since.as_ref().is_some_and(|m| s.started_at >= m.at)
                || s.parent.as_ref().is_some_and(|p| going.contains(p))
            {
                going.insert(s.id.clone());
            }
        }
        let (running, done): (Vec<Step>, Vec<Step>) =
            std::mem::take(&mut r.entry.steps).into_iter().partition(|s| going.contains(&s.id));
        let mut later = String::new();
        if let Some(m) = &since
            && m.text < r.entry.text.len()
            && r.entry.text.is_char_boundary(m.text)
        {
            later = r.entry.text.split_off(m.text);
        }
        if !unsent.is_empty() {
            // A secret she gave never reaches the reply (THREAD-52), as flush_now keeps it out.
            later.push_str(&if r.secrets.is_empty() { unsent } else { crate::secret::hide(&r.secrets, &unsent) });
        }
        let mut part = r.entry.clone();
        part.steps = done;
        if let Some(q) = asked.filter(|_| part.text.trim().is_empty() && part.steps.is_empty()) {
            part.steps.push(question_step(q, &words.text, q.at.max(part.at), now));
        }
        part.state = AgentEntryState::Done;
        part.goes_on = true;
        // Its time is the agent's work up to her words: for her answer, up to the question, not the wait for her.
        let until = asked.map(|q| q.at).filter(|&a| a >= part.at && a <= now).unwrap_or(now);
        part.worked_ms = Some((until - part.at).max(0));
        // The reply's use, its plan and its time go on with it, once.
        part.spent = None;
        part.plan = None;
        part.plan_at = None;
        let part_ord = r.ord;
        let words_ord = t.rec.next_ord;
        t.rec.next_ord += 2;
        r.entry.id = new_id("e");
        r.entry.at = now;
        // Round 24 (lane reply): what goes on below her words counts its place from the new part's own words.
        let trimmed = later.trim_start();
        let gone = text_units(&part.text, &later[..later.len() - trimmed.len()]);
        r.entry.text = trimmed.to_string();
        r.entry.steps = rebase_text_at(running, gone, &r.entry.id, part.steps.iter().filter(|s| s.parent.is_none()).count() as u32);
        r.entry.plan_at = r.entry.plan_at.map(|_| 0);
        r.ord = words_ord + 1;
        r.entry_dirty = false;
        r.last_persist = Instant::now();
        // A kept run's folder keeps its first part's name (keep.rs), for a restart to find it.
        if r.kept.is_some() && t.rec.kept_as.is_none() {
            t.rec.kept_as = Some(part.id.clone());
        }
        let next = r.entry.clone();
        t.rec.active_entry = Some(next.id.clone());
        t.rec.shell.updated_at = now;
        let (part, words, next) = (Entry::Agent(part), Entry::User(words), Entry::Agent(next));
        self.store.put_entry(tid, part_ord, &part);
        self.store.put_entry(tid, words_ord, &words);
        self.store.put_entry(tid, words_ord + 1, &next);
        self.store.put_thread(&t.rec);
        if let Entry::Agent(a) = &next {
            self.move_helper_cards(st, tid, a);
        }
        for entry in [part, words, next] {
            st.emit(Event::Entry(EntryEvent { thread_id: tid.to_string(), entry }));
        }
    }

    /// r17-subagents: after its sub-agents handed back, the reply goes on in a new part below their card, as it does
    /// below her answer (`words_into_reply`): the part so far ends (`goes_on`) with what it said and the finished
    /// card; what still works and what comes next are the new part's.
    pub(crate) fn part_after_hand_back(&self, st: &mut State, tid: &str) {
        self.flush_now(st, tid);
        let now = now_ms();
        let t = st.threads.get_mut(tid).expect("thread");
        let r = t.run.as_mut().expect("run");
        r.handed_back = false;
        let mut going: std::collections::HashSet<String> = std::collections::HashSet::new();
        for s in &r.entry.steps {
            if s.state == StepState::Running || s.parent.as_ref().is_some_and(|p| going.contains(p)) {
                going.insert(s.id.clone());
            }
        }
        let (running, done): (Vec<Step>, Vec<Step>) =
            std::mem::take(&mut r.entry.steps).into_iter().partition(|s| going.contains(&s.id));
        let mut part = r.entry.clone();
        part.steps = done;
        part.state = AgentEntryState::Done;
        part.goes_on = true;
        part.worked_ms = Some((now - part.at).max(0));
        part.spent = None;
        part.plan = None;
        part.plan_at = None;
        let part_ord = r.ord;
        let next_ord = t.rec.next_ord;
        t.rec.next_ord += 1;
        r.entry.id = new_id("e");
        r.entry.at = now;
        r.entry.text = String::new();
        // Round 24 (lane reply): what still works began before the new part's words: it comes first in it.
        let gone = text_units(&part.text, "");
        r.entry.steps = rebase_text_at(running, gone, &r.entry.id, part.steps.iter().filter(|s| s.parent.is_none()).count() as u32);
        r.entry.plan_at = r.entry.plan_at.map(|_| 0);
        r.ord = next_ord;
        r.entry_dirty = false;
        r.last_persist = Instant::now();
        if r.kept.is_some() && t.rec.kept_as.is_none() {
            t.rec.kept_as = Some(part.id.clone());
        }
        let next = r.entry.clone();
        t.rec.active_entry = Some(next.id.clone());
        t.rec.shell.updated_at = now;
        let (part, next) = (Entry::Agent(part), Entry::Agent(next));
        self.store.put_entry(tid, part_ord, &part);
        self.store.put_entry(tid, next_ord, &next);
        self.store.put_thread(&t.rec);
        if let Entry::Agent(a) = &next {
            self.move_helper_cards(st, tid, a);
        }
        for entry in [part, next] {
            st.emit(Event::Entry(EntryEvent { thread_id: tid.to_string(), entry }));
        }
    }

    /// Stops a thread's run at once: the reply ends as stopped, anything pending is withdrawn,
    /// the queue is kept. The agent's process is ended in the background.
    pub(crate) fn stop_thread(self: &Arc<Self>, tid: &str, notice: bool) -> ApiResult<()> {
        let n = notice.then(|| NoticeEntry::new(new_id("e"), now_ms(), Notice::Stopped));
        self.stop_thread_with(tid, n, false)
    }

    /// An explicit Stop on a helper card is news for its parent. Shutdown, cleanup,
    /// Stop-and-send and an agent stopping its own helper must not start a new turn.
    pub(crate) fn stop_by_person(self: &Arc<Self>, tid: &str) -> ApiResult<()> {
        let notice = NoticeEntry::new(new_id("e"), now_ms(), Notice::Stopped);
        self.stop_thread_with(tid, Some(notice), true)
    }

    /// r16-opencode: an agent's abilities as its driver found them now; every device hears a change.
    pub(crate) fn set_abilities(&self, agent_id: &str, can: Vec<AgentAbility>) {
        let mut st = self.lock();
        if let Some(a) = st.agents.iter_mut().find(|a| a.id == agent_id)
            && a.can != can
        {
            a.can = can;
            let agents = st.agents.clone();
            st.emit(Event::Agents(AgentsEvent { agents }));
        }
    }

    /// [`Engine::stop_thread`] with the notice it ends with, if any.
    fn stop_thread_with(self: &Arc<Self>, tid: &str, notice: Option<NoticeEntry>, by_person: bool) -> ApiResult<()> {
        self.stop_thread_locked(self.lock(), tid, notice, by_person)
    }

    // A bot watchdog has already checked the entry under this lock. Do not
    // drop it and accidentally stop a different request in the same chat.
    pub(crate) fn stop_thread_locked(
        self: &Arc<Self>, mut st: std::sync::MutexGuard<'_, State>, tid: &str,
        notice: Option<NoticeEntry>, by_person: bool,
    ) -> ApiResult<()> {
        let t = st.thread(tid)?;
        if t.run.is_none() {
            return Ok(());
        }
        self.flush_now(&mut st, tid);
        let t = st.threads.get_mut(tid).expect("thread");
        let mut r = t.run.take().expect("run");
        let _ = r.stop.send(true);
        let now = now_ms();
        r.entry.state = AgentEntryState::Stopped;
        r.entry.worked_ms = Some(part_ms(&r, now));
        crate::helpers::end(&mut r.entry.steps, "Stopped with the turn, when you stopped it.", now);
        crate::spawn::settle_cards(&st, &mut r.entry.steps);
        let t = st.threads.get_mut(tid).expect("thread");
        t.rec.helpers_note = crate::helpers::note(&r.entry.steps);
        for s in &mut r.entry.steps {
            // r19-spawn: a helper Lumen started follows its own run, not this turn.
            if s.state == StepState::Running && s.thread.is_none() && s.remote.is_none() {
                s.state = StepState::Stopped;
                s.ms = Some(now - s.started_at);
            }
        }
        t.rec.shell.waiting_on = None;
        t.rec.shell.quiet_since = None;
        t.rec.shell.agent_wait = None;
        t.rec.prism_edits = None;
        t.rec.prism_resume = None;
        t.rec.active_entry = None;
        t.rec.held = !t.rec.queue.is_empty();
        t.rec.shell.run = RunState::Idle;
        t.rec.shell.attention = Attention::stopped(now);
        t.rec.shell.updated_at = now;
        let project = t.rec.shell.project_id.clone();
        let mut notice_entry = None;
        if let Some(mut n) = notice {
            let ord = t.rec.next_ord;
            t.rec.next_ord += 1;
            n.at = now;
            notice_entry = Some((ord, Entry::Notice(n)));
        }
        let mut entry = Entry::Agent(r.entry.clone());
        self.bot_run_ends(&mut st, tid, &mut entry);
        self.spend_note(&mut st, tid, &entry);
        if let Entry::Agent(a) = &entry {
            self.helper_moved(&st, tid, Some((a, r.started_at)), by_person);
        }
        self.store.put_entry(tid, r.ord, &entry);
        st.emit(Event::Entry(EntryEvent { thread_id: tid.to_string(), entry }));
        for p in r.pendings.drain(..) {
            if let Some(id) = p.pending.id() {
                st.pending_index.remove(id);
                st.emit(Event::PendingGone(PendingGoneEvent {
                    thread_id: tid.to_string(),
                    id: id.to_string(),
                    outcome: PendingOutcome::Withdrawn,
                }));
            }
        }
        if let Some((ord, n)) = notice_entry {
            self.store.put_entry(tid, ord, &n);
            st.emit(Event::Entry(EntryEvent { thread_id: tid.to_string(), entry: n }));
        }
        // R25-WAKE.md: news of its helpers that waited for this turn (after her Stop there is none).
        self.wake_after_turn(&mut st, tid);
        st.emit_shell(&self.store, tid, true);
        self.schedule_run_ended(&mut st, tid, r.id);
        st.recount_working(project.as_deref());
        // A move to a worktree that waited for the run goes now (not while the engine shuts down).
        if !self.closing.load(std::sync::atomic::Ordering::SeqCst) {
            self.isolate_after_run(&mut st, tid);
        }
        Ok(())
    }

    /// r27-steer (Sam's 97, as T3 Code steers an agent by interrupt and restart): ends a thread's run quietly for her
    /// words, where its agent can't be told mid-reply. What it wrote and did stays as a part that goes on (as above her
    /// words in `words_into_reply`); a command or tool call it had open is cut (stopped); its own sub-agents end with
    /// it; a helper Lumen started works on. No Stop notice, no stopped state: the thread still works, the queue goes on,
    /// and nothing tells a parent or a schedule that it ended. The receiver hears when its program has ended (its run
    /// task is over). `None` without a run.
    pub(crate) fn end_for_steer(self: &Arc<Self>, st: &mut State, tid: &str) -> Option<oneshot::Receiver<()>> {
        st.threads.get(tid)?.run.as_ref()?;
        self.flush_now(st, tid);
        let t = st.threads.get_mut(tid).expect("thread");
        let mut r = t.run.take().expect("run");
        let gone = crate::queue::when_gone(tid, r.id);
        let _ = r.stop.send(true);
        let now = now_ms();
        r.entry.state = AgentEntryState::Done;
        r.entry.goes_on = true;
        r.entry.worked_ms = Some(part_ms(&r, now));
        crate::helpers::end(&mut r.entry.steps, crate::queue::CUT_FOR_WORDS, now);
        crate::spawn::settle_cards(st, &mut r.entry.steps);
        let t = st.threads.get_mut(tid).expect("thread");
        for s in &mut r.entry.steps {
            if s.state == StepState::Running && s.thread.is_none() && s.remote.is_none() {
                s.state = StepState::Stopped;
                s.why = Some(crate::queue::CUT_FOR_WORDS.into());
                s.ms = Some(now - s.started_at);
            }
        }
        t.rec.shell.waiting_on = None;
        t.rec.shell.quiet_since = None;
        t.rec.shell.agent_wait = None;
        t.rec.prism_edits = None;
        t.rec.prism_resume = None;
        t.rec.active_entry = None;
        t.rec.shell.updated_at = now;
        let entry = Entry::Agent(r.entry.clone());
        self.spend_note(st, tid, &entry);
        self.store.put_entry(tid, r.ord, &entry);
        st.emit(Event::Entry(EntryEvent { thread_id: tid.to_string(), entry }));
        for p in r.pendings.drain(..) {
            if let Some(id) = p.pending.id() {
                st.pending_index.remove(id);
                st.emit(Event::PendingGone(PendingGoneEvent {
                    thread_id: tid.to_string(),
                    id: id.to_string(),
                    outcome: PendingOutcome::Withdrawn,
                }));
            }
        }
        Some(gone)
    }

    /// Ends a run the driver finished. Ignored when the run was already stopped.
    pub(crate) async fn finish(self: &Arc<Self>, tid: &str, run: u64, outcome: RunOutcome) {
        if self.keeping_agents() {
            return;
        }
        let cwd = {
            let st = self.lock();
            st.threads.get(tid).and_then(|t| t.run.as_ref()).filter(|r| r.id == run).map(|r| r.cwd.clone())
        };
        let Some(cwd) = cwd else {
            self.after_stop(tid).await;
            return;
        };
        // docs/TURNS.md: what git says is read for the lists, but never holds the turn's end: a slow repository (a
        // large untracked folder, a network disk) ends the turn without it, and it is read again after.
        let (change, branch, late) = if self.reads_git(&cwd) {
            match tokio::time::timeout(GIT_AT_END, async { (git::change_count(&cwd).await, git::branch(&cwd).await) }).await
            {
                Ok((c, b)) => (c, b, false),
                Err(_) => (None, None, true),
            }
        } else {
            (None, None, false)
        };
        if late {
            let (engine, t) = (self.clone(), tid.to_string());
            tokio::spawn(async move { engine.after_stop(&t).await });
        }
        let mut st = self.lock();
        let live = st.threads.get(tid).and_then(|t| t.run.as_ref()).is_some_and(|r| r.id == run);
        if !live {
            return;
        }
        run_mut(&mut st, tid).ending = true;
        self.flush_now(&mut st, tid);
        let open = st.is_open_anywhere(tid);
        let t = st.threads.get_mut(tid).expect("thread");
        let mut r = t.run.take().expect("run");
        let now = now_ms();
        if r.offers {
            st.take_reply_offers(tid, &mut r.entry);
        }
        // For a failure's kind: whether the agent is known to be signed out, and its limits as last read.
        let agent = r.entry.agent_id.clone();
        let signed_out = st.agents.iter().any(|a| a.id == agent && a.problem == Some(AgentProblem::NotSignedIn));
        let agent_usage = st.usage.iter().find(|u| u.agent_id == agent).cloned();
        r.entry.worked_ms = Some(part_ms(&r, now));
        // Round 28 (item 112): a reply that is only the agent's limit message (Devin's weekly quota, sent as its words
        // with exit 0) is a limit, whatever its exit code: its words become the failure the end card's limit row says.
        let outcome = match outcome {
            RunOutcome::Done if r.control.is_some() && !r.confirmed => RunOutcome::Failed(Failure {
                message: "The provider did not confirm this context change. Check your agent version and session.".into(),
                exit_code: None, log: None,
            }),
            RunOutcome::Done => match crate::cards::limit_in_reply(&r.entry.text) {
                Some(message) => {
                    r.entry.text.clear();
                    RunOutcome::Failed(Failure { message, exit_code: None, log: None })
                }
                None => RunOutcome::Done,
            },
            o => o,
        };
        // HELPERS.md: helpers still at work end with the turn, each saying why (the driver may have said already).
        let why = match &outcome {
            RunOutcome::Stopped => "Stopped with the turn.",
            RunOutcome::Failed(_) => "Stopped with the turn, when it failed.",
            RunOutcome::Done => "Stopped with the turn, before it said it had finished.",
        };
        crate::helpers::end(&mut r.entry.steps, why, now);
        crate::spawn::settle_cards(&st, &mut r.entry.steps);
        let t = st.threads.get_mut(tid).expect("thread");
        t.rec.helpers_note = crate::helpers::note(&r.entry.steps);
        t.rec.shell.waiting_on = None;
        t.rec.shell.quiet_since = None;
        t.rec.shell.agent_wait = None;
        for s in &mut r.entry.steps {
            // r19-spawn: a helper Lumen started (`spawn::card_id`) follows its own run, not this turn.
            if s.state == StepState::Running && s.thread.is_none() && s.remote.is_none() {
                s.state = match outcome {
                    RunOutcome::Done => StepState::Ok,
                    RunOutcome::Stopped => StepState::Stopped,
                    RunOutcome::Failed(_) => StepState::Failed,
                };
                s.ms = Some(now - s.started_at);
            }
        }
        let attention = match &outcome {
            RunOutcome::Stopped => {
                r.entry.state = AgentEntryState::Stopped;
                t.rec.shell.run = RunState::Idle;
                Attention::stopped(now)
            }
            RunOutcome::Done => {
                r.entry.state = AgentEntryState::Done;
                t.rec.shell.run = RunState::Idle;
                let kind = if change.is_some() { AttentionKind::Review } else { AttentionKind::Finished };
                Attention {
                    kind,
                    at: now,
                    pending_id: None,
                    tool: None,
                    detail: crate::util::closing_sentence(&r.entry.text, r.last_step_at),
                    started_at: None,
                    exit_code: None,
                    addon: None,
                    step: None,
                }
            }
            RunOutcome::Failed(f) => {
                let mut f = f.clone();
                // Round 28 (item 112): the agent's own diagnostic log (Devin's INFO lines) is not the turn's output: kept in
                // the engine's log, out of the thread and of what the failure's kind is read from.
                let own = crate::cards::take_own_log(&mut f);
                if !own.is_empty() {
                    eprintln!("lumen-engine: {agent}'s own log at the end of a failed turn ({} lines):", own.len());
                    for l in own.iter().rev().take(LOG_CAP).rev() {
                        eprintln!("  {}", cap_chars(l, OUTPUT_LINE_CHARS));
                    }
                }
                f.message = cap_chars(&f.message, 2_000);
                if let Some(log) = &mut f.log {
                    if log.len() > LOG_CAP {
                        log.drain(..log.len() - LOG_CAP);
                    }
                    for l in log.iter_mut() {
                        *l = cap_chars(l, OUTPUT_LINE_CHARS);
                    }
                }
                r.entry.state = AgentEntryState::Failed;
                t.rec.shell.run = RunState::Failed;
                // What kind it is, so every device offers the way out (THREAD-08; `cards.rs`).
                r.entry.failure_kind = crate::cards::failure_kind(&f, signed_out);
                if r.entry.failure_kind == Some(FailureKind::Limit) {
                    r.entry.resets_at = crate::cards::resets_at(&f, agent_usage.as_ref(), now);
                    // Round 28 (item 118): the limit in the agent's own words, where only its log said them.
                    if let Some(words) = crate::cards::limit_words(&f) {
                        f.message = cap_chars(&words, 2_000);
                    }
                }
                // Claude Code's "…limit reached|1764000000": the time is said in words; the stamp is not shown.
                f.message = crate::cards::without_stamp(&f.message);
                let detail = f.message.lines().find(|l| !l.trim().is_empty()).map(|l| cap_chars(l.trim(), 500));
                let a = Attention {
                    kind: AttentionKind::Failure,
                    at: now,
                    pending_id: None,
                    tool: None,
                    detail,
                    started_at: None,
                    exit_code: f.exit_code,
                    addon: None,
                    step: None,
                };
                r.entry.failure = Some(f);
                a
            }
        };
        t.rec.shell.attention = attention;
        t.rec.shell.updated_at = now;
        t.rec.shell.change = change;
        if branch.is_some() {
            t.rec.shell.branch = branch;
        }
        if !open {
            t.rec.shell.unread = true;
        }
        t.rec.prism_edits = None;
        t.rec.prism_resume = None;
        t.rec.active_entry = None;
        // After a stop or a failure the queue waits for the person; after a reply, the next due message goes.
        t.rec.held = outcome != RunOutcome::Done && !t.rec.queue.is_empty();
        let project = t.rec.shell.project_id.clone();
        let mut entry = Entry::Agent(r.entry);
        self.bot_run_ends(&mut st, tid, &mut entry);
        self.spend_note(&mut st, tid, &entry);
        if let Entry::Agent(a) = &entry {
            self.helper_moved(&st, tid, Some((a, r.started_at)), false);
        }
        // r23-inbox: a new thread is named after its first reply; the namer's own answer names it (naming.rs).
        self.naming_after(&mut st, tid, &entry, &outcome);
        if r.adopted {
            self.store.put_entry(tid, r.ord, &entry);
        } else {
            self.store.put_unindexed_entry(tid, r.ord, &entry);
        }
        st.emit(Event::Entry(EntryEvent { thread_id: tid.to_string(), entry }));
        // r16-answer: a question the turn ended without an answer to stays on her screen; her answer goes to the agent
        // as her next message (`pending_answer_now`). A request or a secret is withdrawn with the turn.
        let (standing, gone): (Vec<PendingRt>, Vec<PendingRt>) =
            r.pendings.into_iter().partition(|p| matches!(p.pending, Pending::Question(_)));
        if let Some(t) = st.threads.get_mut(tid) {
            for p in standing {
                if let Pending::Question(q) = p.pending {
                    t.rec.asked.push(q);
                }
            }
            if outcome == RunOutcome::Done
                && let Some(q) = t.rec.asked.first()
            {
                t.rec.shell.attention = Attention {
                    kind: AttentionKind::Question,
                    at: now,
                    pending_id: Some(q.id.clone()),
                    detail: Some(cap_chars(&q.text, 2_000)),
                    tool: None,
                    started_at: None,
                    exit_code: None,
                    addon: None,
                    step: None,
                };
            }
        }
        for p in gone {
            if let Some(id) = p.pending.id() {
                st.pending_index.remove(id);
                st.emit(Event::PendingGone(PendingGoneEvent {
                    thread_id: tid.to_string(),
                    id: id.to_string(),
                    outcome: PendingOutcome::Withdrawn,
                }));
            }
        }
        st.emit(Event::Review(ReviewEvent { thread_id: tid.to_string() }));
        self.schedule_run_ended(&mut st, tid, run);
        let before = st.threads.get(tid).map(|t| t.run.is_some());
        if !self.isolate_after_run(&mut st, tid) {
            self.pump(&mut st, tid);
        }
        // R25-WAKE.md: news of its helpers that waited for this turn is told now, and while they work it reads as
        // waiting on them (no notice of a finished turn yet).
        self.wake_after_turn(&mut st, tid);
        if before != st.threads.get(tid).map(|t| t.run.is_some()) {
            // A queued message started: its own shell went out.
        } else {
            st.emit_shell(&self.store, tid, true);
        }
        // Worth a notice when it failed or left changes, unless a queued message has started it working again.
        self.raise_alert(&mut st, tid, None);
        st.recount_working(project.as_deref());
        drop(st);
        // What git says now, for the lists: a branch's commits, the project's state.
        let engine = self.clone();
        let tid = tid.to_string();
        tokio::spawn(async move {
            engine.recount_ahead(&tid).await;
            engine.git_changed(project).await;
            Box::pin(engine.themes_adopt()).await; // r17-agy: a theme file the turn wrote into the folder is offered at once.
        });
    }

    /// After a stop: the changes may be different now.
    async fn after_stop(&self, tid: &str) {
        let cwd = {
            let st = self.lock();
            if !st.threads.contains_key(tid) {
                return;
            }
            self.thread_folder(&st, tid)
        };
        let change = if self.reads_git(&cwd) { git::change_count(&cwd).await } else { None };
        let mut st = self.lock();
        self.set_change(&mut st, tid, change);
    }

    /// docs/TURNS.md: whether a run's folder is read with git when its turn ends. A thread with no project works in a
    /// folder of its own under the engine's `threads/`; git there would read whatever repository holds the engine's
    /// data (a home folder kept in git), all of it, for nothing of the thread's. It is read only when that folder is a
    /// repository itself (the agent made one there).
    pub(crate) fn reads_git(&self, cwd: &std::path::Path) -> bool {
        !cwd.starts_with(self.home.join("threads")) || cwd.join(".git").exists()
    }
}

/// docs/TURNS.md: the longest a turn's end waits on git for its change and branch.
const GIT_AT_END: Duration = Duration::from_secs(10);

/// docs/TURNS.md: a driver runs in a task of its own, so one that panics on something its agent wrote still ends its
/// turn (as failed, in words) and never leaves the thread working.
pub(crate) async fn guarded(run: crate::agents::BoxFuture<RunOutcome>, agent_id: &str) -> RunOutcome {
    match tokio::spawn(run).await {
        Ok(outcome) => outcome,
        Err(e) if e.is_cancelled() => RunOutcome::Stopped,
        Err(_) => {
            let (name, _, _) = crate::agents::describe(agent_id);
            RunOutcome::Failed(Failure { message: format!("{} {name}{}", GUARD_WORDS.0, GUARD_WORDS.1), exit_code: None, log: None })
        }
    }
}

/// r16-answer: how long this part of the reply worked: from the run's start, or for a part that went on after her
/// words (`words_into_reply`), from then.
fn part_ms(r: &RunRt, now: Time) -> i64 {
    if r.entry.at > r.started_at { (now - r.entry.at).max(0) } else { r.started.elapsed().as_millis() as i64 }
}

/// r16-answer: a question and the person's answer, as a step of the part of the reply that asked it.
/// Round 24 (lane reply): the length of a reply's words so far (what is kept and what waits to be sent), in UTF-16
/// code units, the unit `Step::text_at` counts in.
pub(crate) fn text_units(text: &str, buf: &str) -> u32 {
    u32::try_from(text.encode_utf16().count() + buf.encode_utf16().count()).unwrap_or(u32::MAX)
}

/// Round 24 (lane reply): steps carried into a reply's next part, their place counted from that part's words: `gone`
/// units of words stayed in the part above.
fn rebase_text_at(mut steps: Vec<Step>, gone: u32, entry: &str, prior_steps: u32) -> Vec<Step> {
    for s in &mut steps {
        if let Some(pos) = &mut s.result_at {
            pos.entry_id = Some(entry.to_owned());
            pos.text_at = pos.text_at.saturating_sub(gone);
            pos.steps = pos.steps.saturating_sub(prior_steps);
        }
        if let Some(at) = s.text_at {
            s.text_at = Some(at.saturating_sub(gone));
        }
    }
    steps
}

/// MCP transport and provider events use different IDs. Match the prompt when
/// available. A truncated argument preview is usable only for a lone call.
fn question_call(steps: &[Step], q: &QuestionPending) -> Option<usize> {
    let mut unknown = None;
    let mut ambiguous = false;
    for (i, s) in steps.iter().enumerate() {
        if s.kind != StepKind::Tool || s.parent.is_some() || s.state != StepState::Running {
            continue;
        }
        let title = s.title.as_deref().unwrap_or_default();
        if !matches!(title.trim_start_matches("Run "), "mcp__lumen__ask_user" | "mcp_lumen_ask_user") {
            continue;
        }
        let prompt = s.detail.as_deref().and_then(|d| serde_json::from_str(d).ok())
            .and_then(|args| crate::tools::read_ask(&args));
        if let Some((text, _)) = prompt {
            if crate::agents::one_line(&cap_chars(&text, 1_000)) == crate::agents::one_line(&q.text) {
                return Some(i);
            }
        } else if unknown.replace(i).is_some() {
            ambiguous = true;
        }
    }
    unknown.filter(|_| !ambiguous)
}

fn question_step(q: &QuestionPending, answer: &str, at: Time, now: Time) -> Step {
    let mut s = Step::new(new_id("s"), StepKind::Tool, at);
    s.state = StepState::Ok;
    s.ms = Some((now - at).max(0));
    s.title = Some(q.header.clone().unwrap_or_else(|| "Question".into()));
    s.detail = Some(cap_chars(&q.text, DETAIL_CHARS));
    s.answer = Some(cap_chars(answer, ANSWER_CHARS));
    s
}

/// What a turn whose driver panicked says.
pub const GUARD_WORDS: (&str, &str) =
    ("Lumen couldn't read what", " said next, so this turn ended here. Send the message again to go on.");

#[cfg(test)]
mod tests {
    use super::*;

    /// docs/TURNS.md: a driver that panics ends its turn as failed, in words that name its agent.
    #[tokio::test]
    async fn a_driver_that_panics_still_ends_its_turn() {
        let out = guarded(Box::pin(async { panic!("a line it could not read") }), "codex").await;
        match out {
            RunOutcome::Failed(f) => assert!(f.message.starts_with("Lumen couldn't read what Codex said next"), "{}", f.message),
            o => panic!("{o:?}"),
        }
        assert_eq!(guarded(Box::pin(async { RunOutcome::Done }), "codex").await, RunOutcome::Done);
    }

    /// AGENTS-11: what a run held to a lower level stops at.
    #[test]
    fn what_a_held_run_stops_at() {
        let (_, _, codex) = crate::agents::describe("codex");
        let (_, _, cursor) = crate::agents::describe("cursor");
        let (_, _, opencode) = crate::agents::describe("opencode");
        use Access::*;
        // Edits only at Plan.
        assert!(held_refuses(&codex, FullAccess, Plan, StepKind::Edit));
        assert!(held_refuses(&codex, FullAccess, Plan, StepKind::Write));
        assert!(!held_refuses(&codex, FullAccess, AcceptEdits, StepKind::Edit));
        // Commands where the held level asks or reviews and the agent's own does not do the same.
        assert!(held_refuses(&codex, FullAccess, Auto, StepKind::Run));
        assert!(held_refuses(&codex, Auto, AcceptEdits, StepKind::Run));
        assert!(!held_refuses(&codex, AcceptEdits, Plan, StepKind::Run), "both ask");
        assert!(!held_refuses(&cursor, FullAccess, AcceptEdits, StepKind::Run), "both run unasked");
        assert!(!held_refuses(&opencode, FullAccess, Auto, StepKind::Run), "both run unasked");
        // Reading, searching and thinking go on.
        for k in [StepKind::Read, StepKind::Search, StepKind::Think] {
            assert!(!held_refuses(&codex, FullAccess, Plan, k));
        }
        // Not lower: nothing is held.
        assert!(!held_refuses(&codex, Plan, FullAccess, StepKind::Run));
        assert!(!held_refuses(&codex, Auto, Auto, StepKind::Edit));
        // Unknown: refused.
        assert!(held_refuses(&codex, Unknown, Plan, StepKind::Read));
    }
}
