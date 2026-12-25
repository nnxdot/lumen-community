//! Round 9 (`docs/BOTS.md`, "How a bot answers"): quick answers that hand over to a job, the model picked for each
//! job, "Working on it" and "stuck" from one watch per running job, what an answer ends with (the threads it spoke of,
//! its sources, the pictures it sent back), what a bot has been doing told to its next job, search in a bot's
//! conversations and memory, and a job asking the person for a secret. Nothing here runs while no job runs.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::oneshot;

use super::{Job, view};
use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    util::{cap_chars, new_id, now_ms},
};

/// A quick answer's whole run, at most.
const QUICK_SECS: u64 = 90;
/// A job that has said nothing for this long says "Working on it".
const WORKING_SECS: u64 = 10;
/// A minute, for when a job is stuck: `LUMEN_NEXT_BOT_MINUTE_MS` shortens it for the engine's own tests only.
fn minute() -> Duration {
    let ms = std::env::var("LUMEN_NEXT_BOT_MINUTE_MS").ok().and_then(|v| v.parse::<u64>().ok()).filter(|v| (100..=60_000).contains(v));
    Duration::from_millis(ms.unwrap_or(60_000))
}
/// A job waits this long for the person to give a secret.
const SECRET_SECS: u64 = 600;
/// What a quick run replies with, alone, to hand over to a full job.
const HANDOVER: &str = "LUMEN-JOB";
/// Lines an answer may end with.
const SOURCE: &str = "LUMEN-SOURCE:";
const IMAGE: &str = "LUMEN-IMAGE:";
const THREAD: &str = "LUMEN-THREAD:";
/// The most of each an answer keeps.
const SOURCES_MOST: usize = 5;
const IMAGES_MOST: usize = 4;
const THREADS_MOST: usize = 5;
/// A picture sent back is at most this many bytes.
const IMAGE_BYTES: u64 = 8 * 1024 * 1024;
/// What a bot is told it did, at most this many rows, from the last week.
pub(super) const JOURNAL_MOST: usize = 40;
const WEEK: Time = 7 * 24 * 3_600_000;

/// One thing a bot did, kept for what its next job is told (`BotRec.journal`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JournalRow {
    pub at: Time,
    pub text: String,
}

/// What kind of job a message looks like, guessed before anything runs (as today's Lumen's `lumi_weight`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Weight {
    Light,
    Work,
    Deep,
    Standard,
}

const HEAVY: &[&str] = &[
    "implement", "refactor", "rewrite", "migrat", "build", "fix", "debug", "investigat", "review", "deploy",
    "architect", "design", "test", "benchmark", "profil", "optimi", "port", "upgrade", "release", "bisect", "audit",
];
const RESEARCH: &[&str] = &[
    "research", "explain", "compar", "analys", "analyz", "summar", "brainstorm", "plan", "essay", "pros", "tradeoff",
    "trade-off", "why", "history", "sources",
];
const CHATTER: &[&str] =
    &["hi", "hey", "hello", "yo", "thanks", "thank", "ty", "ok", "okay", "cool", "nice", "great", "lol", "bye", "morning"];

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '-')).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

fn starts_any(w: &str, list: &[&str]) -> bool {
    list.iter().any(|p| w.starts_with(p))
}

pub(super) fn weight(text: &str) -> Weight {
    let ws = words(text);
    let n = ws.len();
    let heavy = ws.iter().any(|w| starts_any(w, HEAVY));
    if heavy && n > 12 {
        return Weight::Work;
    }
    if (ws.iter().any(|w| starts_any(w, RESEARCH)) && n > 12) || n > 250 {
        return Weight::Deep;
    }
    let chatter = ws.first().is_some_and(|w| CHATTER.contains(&w.as_str()));
    if !text.contains("```") && ((n <= 12 && !heavy) || (chatter && n <= 40)) {
        return Weight::Light;
    }
    Weight::Standard
}

/// Whether a chat message may be answered at once (today's Lumen's `way`): no files, nothing about the person's
/// repository, threads or agents, nothing to remember, no code, not long.
pub(super) fn quick_way(text: &str) -> bool {
    let t = text.trim();
    let ws = words(t);
    if t.is_empty() || t.contains("```") || ws.len() > 80 {
        return false;
    }
    if matches!(ws.first().map(String::as_str), Some("remember" | "forget" | "note")) {
        return false;
    }
    // Even short requests like "click Save" need the full job's MCP tools.
    if ws.iter().any(|w| matches!(w.as_str(), "screen" | "desktop" | "window" | "windows" | "click"
        | "double-click" | "right-click" | "scroll" | "screenshot" | "cursor" | "cua" | "browser" | "computer"))
        || ws.iter().take(5).any(|w| matches!(w.as_str(), "open" | "launch" | "press" | "type" | "drag" | "paste" | "switch"))
    {
        return false;
    }
    // A named project check and a cross-thread review require live evidence,
    // even when the request is short enough to look like ordinary chat.
    if ws.iter().any(|word| matches!(word.as_str(), "coordinate" | "handoff" | "thread" | "briefing"))
        || (ws.iter().any(|word| word == "doing") && t.to_lowercase().starts_with("how"))
    {
        return false;
    }
    const MINE: &[&str] = &["my", "the", "our", "this", "that"];
    const THINGS: &[&str] = &[
        "repo", "repository", "codebase", "branch", "pull", "pr", "issue", "thread", "threads", "agent", "agents",
        "project", "projects", "file", "files", "inbox", "computer", "machine",
    ];
    if ws.windows(2).any(|p| MINE.contains(&p[0].as_str()) && THINGS.contains(&p[1].as_str())) {
        return false;
    }
    if ws.iter().any(|w| matches!(w.as_str(), "threads" | "inbox" | "needs" | "failed" | "working" | "waiting")) {
        return false;
    }
    !ws.first().is_some_and(|w| starts_any(w, HEAVY) || matches!(w.as_str(), "run" | "open" | "make" | "write" | "start"))
}

/// How capable a model looks from its id and name: 1 the lightest, 4 the most capable, 2 when nothing says.
fn model_rank(m: &Model) -> u8 {
    let t = format!("{} {}", m.id, m.name).to_lowercase();
    let has = |ps: &[&str]| ps.iter().any(|p| t.contains(p));
    if has(&["fable"]) {
        4
    } else if has(&["opus", "astra", "pro", "large", "ultra", "max"]) {
        3
    } else if has(&["haiku", "luna", "nano", "mini", "flash", "lite", "small", "instant"]) {
        1
    } else {
        2
    }
}

/// The model a job runs on when the bot picks one per job: the lightest for chatter and quick answers, the most
/// capable for research and long talks, the bot's own otherwise. `None`: the bot's own (or its agent's).
pub(super) fn pick_model(models: &[Model], w: Weight) -> Option<String> {
    if models.is_empty() {
        return None;
    }
    let pick = |want_low: bool| {
        let mut ms: Vec<&Model> = models.iter().collect();
        ms.sort_by_key(|m| model_rank(m));
        let edge = if want_low { model_rank(ms[0]) } else { model_rank(ms[ms.len() - 1]) };
        // Of that kind, the first the agent lists (its newest, as agents list them).
        models.iter().find(|m| model_rank(m) == edge).map(|m| m.id.clone())
    };
    match w {
        Weight::Light => pick(true),
        Weight::Deep => pick(false),
        _ => None,
    }
}

/// The lines every full job is told about what its answer may end with, and its secrets.
pub(super) fn parts_block() -> String {
    format!(
        "\nWhen you speak of one of the person's threads, end your reply with one line `{THREAD} ` and its thread_id \
for each (at most five): they are shown as cards under your answer. When you used the web, end it with one line \
`{SOURCE} ` then the URL, a space and its title for each source you relied on (at most five). To send back a picture \
you made in your folder (a chart, a screenshot), save it as PNG, JPEG, GIF or WebP of at most 8 MB and end your reply \
with one line `{IMAGE} ` and its path (at most four). When you need an API key, token or password, call \
request_secret: the person enters it privately and it is saved in a file only you read; never ask for one in the chat.\n"
    )
}

/// The tool a job asks the person for a secret with.
pub(crate) fn secret_tool() -> Value {
    serde_json::json!({"name": "request_secret", "description": "Asks the person for a secret (an API key, a token, a password) instead of having them paste it in the chat. They enter it privately; it is saved in a file in your folder that only you read, and you are told where. Never print, log, echo or commit it.",
        "inputSchema": {"type": "object", "properties": {"name": {"type": "string", "description": "What it is, as an environment variable's name, like STRIPE_SECRET_KEY."}, "purpose": {"type": "string", "description": "One sentence on what it is for, shown to the person."}}, "required": ["name", "purpose"]},
        "annotations": {"readOnlyHint": true}})
}

/// What a quick run is given instead of the full block: who it is, its brief, and when to hand over.
pub(super) fn quick_block(b: &Bot) -> String {
    format!(
        "<lumen-bot>\nYou are {name}, a bot the person made in Lumen. This is a quick answer: say it from what you know \
and what is written here, briefly, in under 1,500 characters of plain Markdown.\n\n\
The person's own words about who you are and how you talk:\n{brief}\n\n\
Hand over instead when the request needs any of: reading or changing a repository or any file, running a command, \
the person's threads, agents, projects or computers, remembering something, a picture or file to look at, what you \
yourself have been doing, more than a minute of work, or when you are not sure. To hand over, reply with exactly \
{HANDOVER} on its own and nothing else: a full job then starts that can do it. Never pretend to have done work.\n\
</lumen-bot>",
        name = b.name,
        brief = super::effective_brief(b),
    )
}

/// What an answer ends with, taken out of its text.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Marked {
    pub text: String,
    pub threads: Vec<Id>,
    pub sources: Vec<BotSource>,
    pub images: Vec<String>,
    pub handover: bool,
}

/// Takes the marker lines out of an answer. `known`: a thread id that is one of the person's threads (a mention by
/// its id in the words counts too).
pub(super) fn take_markers(text: &str, known: impl Fn(&str) -> bool) -> Marked {
    let mut m = Marked::default();
    let mut kept: Vec<&str> = vec![];
    for line in text.lines() {
        let l = line.trim();
        if l == HANDOVER {
            m.handover = true;
        } else if let Some(rest) = l.strip_prefix(SOURCE) {
            let rest = rest.trim();
            let (url, title) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            let url = url.trim_end_matches([')', '.', ',', ';']);
            if (url.starts_with("https://") || url.starts_with("http://"))
                && m.sources.len() < SOURCES_MOST
                && !m.sources.iter().any(|s| s.url == url)
            {
                let title = cap_chars(title.trim(), 120);
                let title = if title.is_empty() { host_of(url) } else { title };
                m.sources.push(BotSource { url: cap_chars(url, 500), title });
            }
        } else if let Some(rest) = l.strip_prefix(IMAGE) {
            let p = rest.trim().trim_matches(['`', '"', '\'']);
            if !p.is_empty() && m.images.len() < IMAGES_MOST {
                m.images.push(p.to_string());
            }
        } else if let Some(rest) = l.strip_prefix(THREAD) {
            let id = rest.trim().trim_matches(['`', '"', '\'']);
            if known(id) && !m.threads.iter().any(|t| t == id) && m.threads.len() < THREADS_MOST {
                m.threads.push(id.to_string());
            }
        } else {
            kept.push(line);
        }
    }
    // A thread named by its id in the words is spoken of too.
    for w in text.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_')) {
        if w.len() > 2 && known(w) && !m.threads.iter().any(|t| t == w) && m.threads.len() < THREADS_MOST {
            m.threads.push(w.to_string());
        }
    }
    m.text = kept.join("\n").trim_end().to_string();
    m
}

fn host_of(url: &str) -> String {
    url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or(url).to_string()
}

/// One line of words, at most `n` characters: what the chat list shows as a bot's last thing.
pub(super) fn one_line(text: &str, n: usize) -> String {
    let t: String = text
        .lines()
        .map(|l| l.trim().trim_start_matches(['#', '-', '*', '>']).trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .replace("**", "")
        .replace('`', "");
    cap_chars(&t, n)
}

/// A watched line in words, for the chat list and what the bot is told it did.
pub(super) fn line_words(st: &State, n: &BotNote) -> String {
    let title = n.title.as_deref().map(str::trim).filter(|t| !t.is_empty()).unwrap_or("Untitled thread");
    let agent = n.agent_id.as_deref().map(|a| st.agents.iter().find(|x| x.id == a).map_or(a.to_string(), |x| x.name.clone()));
    match n.kind {
        BotNoteKind::Needs => format!("{title} needs you."),
        BotNoteKind::Failed => format!("{title} failed."),
        BotNoteKind::Finished => format!("{title} finished."),
        BotNoteKind::Limit => {
            let w = match n.window {
                Some(UsageWindowName::Week) => "week's ",
                Some(UsageWindowName::Month) => "month's ",
                _ => "5-hour ",
            };
            format!("{} has used {}% of its {w}limit.", agent.unwrap_or_else(|| "An agent".into()), n.pct.unwrap_or(0))
        }
        BotNoteKind::Working => "Working on it. I'll tell you when it's done.".into(),
        BotNoteKind::Stuck => format!("No progress for {} min.", n.minutes.unwrap_or(0)),
        BotNoteKind::Stopped => format!("Stopped after {} min with no progress.", n.minutes.unwrap_or(0)),
        BotNoteKind::Secret => format!("{} was {}.", n.title.as_deref().unwrap_or("A secret"), if n.text.is_some() { "saved" } else { "not given" }),
        BotNoteKind::Asked => "Another bot asked it something.".into(),
        _ => String::new(),
    }
}

/// A file name as the memory folder's own: no folders above it, no hidden ones.
fn plain_rel(p: &Path, root: &Path) -> Option<String> {
    let r = p.strip_prefix(root).ok()?;
    let s = r.to_string_lossy().replace('\\', "/");
    (!s.split('/').any(|c| c.starts_with('.'))).then_some(s)
}

/// Text files in a bot's memory folder, at most 200, each at most 256 KB.
fn memory_files(root: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut dirs = vec![root.to_path_buf()];
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                if dirs.len() < 50 {
                    dirs.push(p);
                }
            } else if meta.is_file() && meta.len() <= 256 * 1024 && out.len() < 200 {
                out.push(p);
            }
        }
    }
    out
}

fn snippet_around(text: &str, at: usize, len: usize) -> String {
    let start = text[..at].char_indices().rev().nth(60).map_or(0, |(i, _)| i);
    let end = text[at + len..].char_indices().nth(100).map_or(text.len(), |(i, _)| at + len + i);
    let mut s = one_line(&text[start..end], 200);
    if start > 0 {
        s.insert(0, '…');
    }
    if end < text.len() {
        s.push('…');
    }
    s
}

impl Engine {
    /// The block a full job's agent is told of what the bot has been doing this week: its last lines and jobs, what
    /// it watches, what waits on the person now. Also written to `activity.md` in its folder, whole.
    pub(super) fn bot_digest(&self, st: &State, bot_id: &str) -> String {
        let Some(rec) = st.bots.rec(bot_id) else { return String::new() };
        let now = now_ms();
        let rows: Vec<&JournalRow> = rec.journal.iter().filter(|r| now - r.at < WEEK).collect();
        let watch = &rec.bot.watch;
        let scope = match watch.scope {
            WatchScope::All => "every thread".to_string(),
            WatchScope::Projects => format!("the threads of {} projects", watch.project_ids.len()),
            WatchScope::Threads => format!("{} threads", watch.thread_ids.len()),
            _ => "nothing".to_string(),
        };
        let mut kinds = vec![];
        if watch.scope != WatchScope::None {
            if watch.needs {
                kinds.push("what needs the person");
            }
            if watch.fails {
                kinds.push("what fails");
            }
            if watch.finishes {
                kinds.push("what finishes");
            }
        }
        let waiting = st.pending_index.len();
        let mut s = String::from("\nWhat you have been doing in the last week, oldest first (the whole account is in activity.md in your folder):\n");
        if rows.is_empty() {
            s.push_str("- Nothing yet.\n");
        }
        let when = |at: Time| {
            let ago = (now - at).max(0) / 60_000;
            if ago < 60 { format!("{ago} min ago") } else if ago < 1_440 { format!("{} h ago", ago / 60) } else { format!("{} days ago", ago / 1_440) }
        };
        for r in rows.iter().rev().take(15).rev() {
            s.push_str(&format!("- {}: {}\n", when(r.at), r.text));
        }
        s.push_str(&format!(
            "You watch {scope}{}. {} wait on the person now (requests and questions).\n",
            if kinds.is_empty() { String::new() } else { format!(" for {}", kinds.join(", ")) },
            waiting
        ));
        let mut md = format!("# What {} has been doing\n\n", rec.bot.name);
        for r in &rows {
            md.push_str(&format!("- {}: {}\n", when(r.at), r.text));
        }
        let path = self.home.join("bots").join(bot_id).join("activity.md");
        let _ = std::fs::write(path, md);
        s
    }

    /// Notes one thing a bot did, for what its next jobs are told.
    pub(super) fn bot_journal(&self, st: &mut State, bot_id: &str, text: String) {
        let now = now_ms();
        let Some(rec) = st.bots.list.iter_mut().find(|r| r.bot.id == bot_id) else { return };
        rec.journal.retain(|r| now - r.at < WEEK);
        rec.journal.push(JournalRow { at: now, text: cap_chars(&text, 200) });
        if rec.journal.len() > JOURNAL_MOST {
            let n = rec.journal.len() - JOURNAL_MOST;
            rec.journal.drain(..n);
        }
    }

    /// The last thing said in a bot's conversation now.
    pub(super) fn bot_last(&self, st: &mut State, bot_id: &str, text: &str, by: BotLastBy) {
        let t = one_line(text, 200);
        if t.is_empty() {
            return;
        }
        let Some(rec) = st.bots.list.iter_mut().find(|r| r.bot.id == bot_id) else { return };
        rec.bot.last = Some(BotLast { text: t, at: now_ms(), by });
        let rec = rec.clone();
        self.put_bot(&rec);
        let bot = view(st, &rec);
        st.emit(Event::Bot(BotEvent { bot }));
    }

    /// One watch for a running job: "Working on it" once after 10 quiet seconds, "stuck" past its `stuckAfter`, a
    /// stop at three times that; a quick run is stopped at 90 seconds and handed over. Ends with the job.
    pub(super) fn bot_watch_job(self: &Arc<Self>, tid: String, entry_id: Id, bot_id: Id, quick: bool, discord_image: bool) {
        let weak = Arc::downgrade(self);
        tokio::spawn(async move {
            let started = tokio::time::Instant::now();
            let look = minute() / 2;
            let mut last_sig: Option<(usize, usize, usize, usize)> = None;
            let mut quiet_since = tokio::time::Instant::now();
            let mut told_working = false;
            let mut told_stuck = false;
            loop {
                let elapsed = started.elapsed();
                let wait = if !told_working && elapsed < Duration::from_secs(WORKING_SECS) {
                    Duration::from_secs(WORKING_SECS) - elapsed
                } else if quick && elapsed < Duration::from_secs(QUICK_SECS) {
                    (Duration::from_secs(QUICK_SECS) - elapsed).min(look)
                } else {
                    look
                };
                tokio::time::sleep(wait).await;
                let Some(e) = weak.upgrade() else { return };
                let mut st = e.lock();
                let Some(r) = st.threads.get(&tid).and_then(|t| t.run.as_ref()).filter(|r| r.entry.id == entry_id) else {
                    return;
                };
                // Waiting on the person (a request, a question, a secret) is not being stuck.
                let waiting = !r.pendings.is_empty() || st.bots.rec(&bot_id).is_some_and(|x| x.bot.secret.is_some());
                let sig = (
                    r.entry.text.len(),
                    r.entry.steps.len(),
                    r.entry.steps.iter().map(|s| s.output.as_ref().map_or(0, |o| o.len())).sum::<usize>(),
                    r.entry.steps.iter().filter(|s| s.state == StepState::Running).count(),
                );
                let said_nothing = r.entry.text.trim().is_empty();
                let running = r.entry.steps.iter().rev().find(|s| s.state == StepState::Running).map(|s| {
                    s.command.clone().or(s.path.clone()).or(s.title.clone()).unwrap_or_default()
                });
                let Some(talk) = st.bots.rec(&bot_id).map(|x| x.bot.talk) else { return };
                if quick && started.elapsed() >= Duration::from_secs(QUICK_SECS) {
                    if let Some(tok) = st.bots.job_of_thread(&tid).cloned()
                        && let Some(j) = st.bots.jobs.get_mut(&tok)
                    {
                        j.hand_over = true;
                    }
                    let _ = e.stop_thread_locked(st, &tid, None, false);
                    return;
                }
                if !told_working && !quick && talk.say_working && said_nothing && !waiting {
                    let note = BotNote { kind: BotNoteKind::Working, entry_id: Some(entry_id.clone()), ..super::note(&bot_id) };
                    e.bot_line(&mut st, &bot_id, note);
                }
                told_working = true;
                if waiting || last_sig != Some(sig) {
                    last_sig = Some(sig);
                    quiet_since = tokio::time::Instant::now();
                    if told_stuck {
                        told_stuck = false;
                        e.bot_stuck(&mut st, &bot_id, None);
                    }
                    continue;
                }
                let quiet = quiet_since.elapsed();
                let after = minute() * talk.stuck_after.clamp(BOT_STUCK_MIN, BOT_STUCK_MAX);
                if quiet >= after * 3 || (discord_image && quiet >= minute() * 2) {
                    if discord_image
                        && let Some(token) = st.bots.job_of_thread(&tid).cloned()
                        && let Some(waiter) = st.bots.jobs.get_mut(&token).and_then(|j| j.waiter.take())
                    {
                        let _ = waiter.send("The agent stopped responding while reading the attachment. Try a smaller image or another vision model.".into());
                    }
                    let minutes = (quiet.as_millis() / minute().as_millis()) as u32;
                    let note = BotNote { kind: BotNoteKind::Stopped, minutes: Some(minutes), ..super::note(&bot_id) };
                    e.bot_line(&mut st, &bot_id, note);
                    e.bot_stuck(&mut st, &bot_id, None);
                    let _ = e.stop_thread_locked(st, &tid, None, false);
                    return;
                }
                if quiet >= after && !told_stuck {
                    told_stuck = true;
                    let minutes = (quiet.as_millis() / minute().as_millis()) as u32;
                    let note = BotNote { kind: BotNoteKind::Stuck, minutes: Some(minutes), text: running, ..super::note(&bot_id) };
                    e.bot_line(&mut st, &bot_id, note);
                    e.bot_stuck(&mut st, &bot_id, Some(now_ms() - quiet.as_millis() as Time));
                }
            }
        });
    }

    /// Sets or clears when a bot's job stopped making progress, and sends the bot.
    pub(super) fn bot_stuck(&self, st: &mut State, bot_id: &str, since: Option<Time>) {
        let Some(rec) = st.bots.list.iter_mut().find(|r| r.bot.id == bot_id) else { return };
        if rec.bot.stuck_since == since {
            return;
        }
        rec.bot.stuck_since = since;
        let rec = rec.clone();
        let bot = view(st, &rec);
        st.emit(Event::Bot(BotEvent { bot }));
    }

    /// The pictures an answer named, copied in as attachments: each inside the bot's folder, made during the job, a
    /// picture of at most 8 MB. Then the answer's parts go under it.
    pub(super) async fn bot_pictures(self: &Arc<Self>, bot_id: Id, tid: Id, mut note: BotNote, paths: Vec<String>, since: Time) {
        let folder = self.home.join("bots").join(&bot_id);
        let mut missed = 0;
        for p in paths {
            let path = if Path::new(&p).is_absolute() { PathBuf::from(&p) } else { folder.join(&p) };
            let ok = (|| {
                let real = crate::proc::real_path(&path).ok()?;
                let root = crate::proc::real_path(&folder).ok()?;
                if !real.starts_with(&root) {
                    return None;
                }
                let ext = real.extension()?.to_string_lossy().to_lowercase();
                if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp") {
                    return None;
                }
                let meta = std::fs::metadata(&real).ok()?;
                let made = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as Time;
                (meta.is_file() && meta.len() <= IMAGE_BYTES && made + 2_000 >= since).then_some(real)
            })();
            let Some(real) = ok else {
                missed += 1;
                continue;
            };
            match self.attachment_from_path(AttachmentFromPathParams { path: real.to_string_lossy().into_owned() }).await {
                Ok(r) => note.pictures.push(r.attachment),
                Err(_) => missed += 1,
            }
        }
        let mut st = self.lock();
        if !st.threads.contains_key(&tid) {
            return;
        }
        if !note.threads.is_empty() || !note.sources.is_empty() || !note.pictures.is_empty() {
            let mut n = NoticeEntry::new(new_id("e"), now_ms(), Notice::BotWatch);
            n.bot = Some(note);
            st.add_entry(&tid, Entry::Notice(n));
        }
        if missed > 0 {
            let mut n = NoticeEntry::new(new_id("e"), now_ms(), Notice::BotWatch);
            n.bot = Some(BotNote {
                kind: BotNoteKind::Parts,
                text: Some(format!("{missed} picture{} named in the answer could not be sent: each must be a picture made in the job, in the bot's folder, of at most 8 MB.", if missed == 1 { "" } else { "s" })),
                ..super::note(&bot_id)
            });
            st.add_entry(&tid, Entry::Notice(n));
        }
    }

    /// A quick run handed over: the same message starts a full job, not counted again against the guard.
    pub(super) fn bot_hand_over(self: &Arc<Self>, bot_id: Id, text: String, said: String, voice: bool) {
        let weak = Arc::downgrade(self);
        tokio::spawn(async move {
            let Some(e) = weak.upgrade() else { return };
            let mut st = e.lock();
            let _ = e.start_job_with(&mut st, &bot_id, text, vec![], BotJobKind::Chat, said, None, None, super::Start { via: None, aside: None, count: false, retry: true, quick_ok: false, voice });
        });
    }

    /// `bot.search`: words in a bot's conversations (now and earlier) and its memory files; every bot's without `id`.
    /// Messages by rank, then memory, at most `limit` (30 at first, 100 at most).
    pub(crate) async fn bot_search(&self, p: BotSearchParams) -> ApiResult<BotSearchReply> {
        let ws: Vec<String> = p.query.split_whitespace().map(str::to_lowercase).collect();
        if ws.is_empty() {
            return Ok(BotSearchReply { hits: vec![] });
        }
        let limit = p.limit.unwrap_or(30).clamp(1, 100) as usize;
        let (threads, bots): (Vec<(Id, Id)>, Vec<Id>) = {
            let st = self.lock();
            if let Some(id) = &p.id
                && st.bots.rec(id).is_none()
            {
                return Err(ApiError::not_found("no such bot"));
            }
            let bots: Vec<Id> = st.bots.list.iter().map(|r| r.bot.id.clone()).filter(|b| p.id.as_ref().is_none_or(|x| x == b)).collect();
            let threads = st
                .bots
                .list
                .iter()
                .filter(|r| bots.contains(&r.bot.id))
                .flat_map(|r| std::iter::once(r.bot.thread_id.clone()).chain(r.bot.earlier.iter().cloned()).map(|t| (t, r.bot.id.clone())))
                .collect();
            (threads, bots)
        };
        let query = ws.iter().map(|w| format!("\"{}\"*", w.replace('"', "\"\""))).collect::<Vec<_>>().join(" ");
        let ids: Vec<Id> = threads.iter().map(|(t, _)| t.clone()).collect();
        let want = limit as i64;
        let found: Vec<(String, String, String, i64)> = if ids.is_empty() {
            vec![]
        } else {
            self.store
                .read(move |db| {
                    let marks = ids.iter().enumerate().map(|(i, _)| format!("?{}", i + 3)).collect::<Vec<_>>().join(",");
                    let sql = format!(
                        "SELECT thread_id, entry_id, snippet(said, 0, '', '', '…', 16), at FROM said WHERE said MATCH ?1 AND thread_id IN ({marks}) ORDER BY bm25(said) LIMIT ?2"
                    );
                    let mut q = db.prepare(&sql)?;
                    let mut args: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(query), Box::new(want)];
                    for i in ids {
                        args.push(Box::new(i));
                    }
                    let rows = q.query_map(rusqlite::params_from_iter(args.iter().map(|b| b.as_ref())), |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
                    rows.collect()
                })
                .await
                .unwrap_or_default()
        };
        let mut hits: Vec<BotSearchHit> = found
            .into_iter()
            .filter_map(|(tid, eid, snip, at)| {
                let bot = threads.iter().find(|(t, _)| *t == tid)?.1.clone();
                Some(BotSearchHit { bot_id: bot, thread_id: Some(tid), entry_id: Some(eid), file: None, at, snippet: one_line(&snip, 200) })
            })
            .collect();
        // Memory: each file whose text holds every word, at its first one.
        for b in bots {
            if hits.len() >= limit {
                break;
            }
            let root = self.home.join("bots").join(&b).join("memory");
            let ws = ws.clone();
            let root2 = root.clone();
            let found = tokio::task::spawn_blocking(move || {
                let mut out = vec![];
                for f in memory_files(&root2) {
                    let Ok(text) = std::fs::read_to_string(&f) else { continue };
                    let low = text.to_lowercase();
                    if low.len() != text.len() || !ws.iter().all(|w| low.contains(w.as_str())) {
                        continue;
                    }
                    let at_byte = low.find(ws[0].as_str()).unwrap_or(0);
                    let at = std::fs::metadata(&f).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as Time);
                    if let Some(rel) = plain_rel(&f, &root2) {
                        out.push((rel, at, snippet_around(&text, at_byte, ws[0].len())));
                    }
                }
                out
            })
            .await
            .unwrap_or_default();
            for (rel, at, snippet) in found {
                if hits.len() >= limit {
                    break;
                }
                hits.push(BotSearchHit { bot_id: b.clone(), thread_id: None, entry_id: None, file: Some(rel), at, snippet });
            }
        }
        hits.truncate(limit);
        Ok(BotSearchReply { hits })
    }

    /// `request_secret` from a job: the bot shows a private field to the person and the job waits (10 minutes at
    /// most). The value is written to `secrets/<NAME>` in the bot's folder, owner-only, and the job is told where:
    /// it never passes through the conversation.
    pub(crate) async fn tool_request_secret(self: &Arc<Self>, token: &str, args: &Value) -> Result<String, String> {
        let name = args.get("name").and_then(Value::as_str).map(str::trim).unwrap_or("").to_string();
        let ok_name = !name.is_empty()
            && name.len() <= 64
            && name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !ok_name {
            return Err("`name` must be an environment variable's name, like STRIPE_SECRET_KEY. Nothing was asked.".into());
        }
        let purpose = cap_chars(args.get("purpose").and_then(Value::as_str).map(str::trim).unwrap_or(""), 200);
        let (rx, bot_id, ask_id) = {
            let mut st = self.lock();
            let job: &Job = st.bots.jobs.get(token).ok_or("This job has ended.")?;
            let bot_id = job.bot_id.clone();
            let tid = job.thread_id.clone();
            let live = st.threads.get(&tid).and_then(|t| t.run.as_ref()).is_some_and(|r| Some(&r.entry.id) == job.entry_id.as_ref());
            if !live {
                return Err("This job has ended.".into());
            }
            let rec = st.bots.list.iter_mut().find(|r| r.bot.id == bot_id).ok_or("This bot is gone.")?;
            if rec.bot.secret.is_some() {
                return Err("This bot is asking for a secret already. Wait for that answer first.".into());
            }
            let ask_id = new_id("sk");
            rec.bot.secret = Some(BotSecretAsk { id: ask_id.clone(), name: name.clone(), purpose });
            let rec = rec.clone();
            let (tx, rx) = oneshot::channel();
            st.bots.secret_waiters.insert(ask_id.clone(), (bot_id.clone(), tx));
            let bot = view(&st, &rec);
            st.emit(Event::Bot(BotEvent { bot }));
            (rx, bot_id, ask_id)
        };
        let answer = tokio::time::timeout(Duration::from_secs(SECRET_SECS), rx).await.ok().and_then(Result::ok).flatten();
        {
            let mut st = self.lock();
            st.bots.secret_waiters.remove(&ask_id);
            // Keep echoes from a bot's connected tools out of Prism's model transcript.
            if let Some(value) = &answer
                && let Some(tid) = st.bots.jobs.get(token).map(|j| j.thread_id.clone())
                && let Some(run) = st.threads.get_mut(&tid).and_then(|t| t.run.as_mut())
                && run.entry.agent_id == "harness"
            {
                run.secrets.push(value.clone());
            }
            if let Some(rec) = st.bots.list.iter_mut().find(|r| r.bot.id == bot_id)
                && rec.bot.secret.as_ref().is_some_and(|s| s.id == ask_id)
            {
                rec.bot.secret = None;
                let rec = rec.clone();
                let bot = view(&st, &rec);
                st.emit(Event::Bot(BotEvent { bot }));
            }
            let note = BotNote {
                kind: BotNoteKind::Secret,
                title: Some(name.clone()),
                text: answer.as_ref().map(|_| "saved".to_string()),
                ..super::note(&bot_id)
            };
            self.bot_line(&mut st, &bot_id, note);
        }
        let Some(value) = answer else {
            return Ok(format!("The person did not give {name}. Go on without it, or say what it is needed for."));
        };
        let dir = self.home.join("bots").join(&bot_id).join("secrets");
        let file = dir.join(&name);
        let written = (|| -> std::io::Result<()> {
            std::fs::create_dir_all(&dir)?;
            write_private(&file, value.as_bytes())
        })();
        match written {
            Ok(()) => Ok(format!(
                "{name} was entered privately by the person and saved in the file {}. Read it from there where it is needed. Never print, log, echo or commit it, and never repeat it in your replies.",
                crate::proc::display_path(&file)
            )),
            Err(e) => Err(format!("{name} could not be saved: {e}")),
        }
    }

    /// `bot.secret`: the person's answer to a job's `request_secret`.
    pub(crate) fn bot_secret(&self, p: BotSecretParams) -> ApiResult<()> {
        let mut st = self.lock();
        let rec = st.bots.rec(&p.id).ok_or_else(|| ApiError::not_found("no such bot"))?;
        if rec.bot.secret.as_ref().is_none_or(|s| s.id != p.ask_id) {
            return Err(ApiError::not_found("the bot is not asking for that"));
        }
        let Some((bot, tx)) = st.bots.secret_waiters.remove(&p.ask_id) else {
            return Err(ApiError::not_found("the bot is not asking for that"));
        };
        if bot != p.id {
            return Err(ApiError::not_found("the bot is not asking for that"));
        }
        let value = p.value.filter(|v| !v.is_empty());
        if value.as_ref().is_some_and(|v| v.len() > 16 * 1024) {
            return Err(ApiError::bad("a secret is at most 16 KB"));
        }
        let _ = tx.send(value);
        Ok(())
    }
}

#[cfg(unix)]
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
    f.write_all(bytes)
}

#[cfg(not(unix))]
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_come_out_of_the_answer() {
        let m = take_markers(
            "Two need you.\nLUMEN-THREAD: t-1\nLUMEN-THREAD: t-9\nLUMEN-SOURCE: https://example.com/a). Notes\nLUMEN-IMAGE: `chart.png`\n",
            |id| id == "t-1" || id == "t-2",
        );
        assert_eq!(m.text, "Two need you.");
        assert_eq!(m.threads, vec!["t-1"]);
        assert_eq!(m.sources, vec![BotSource { url: "https://example.com/a".into(), title: "Notes".into() }]);
        assert_eq!(m.images, vec!["chart.png"]);
        assert!(!m.handover);
        let ids = take_markers("Look at t-2 first.", |id| id == "t-2");
        assert_eq!(ids.threads, vec!["t-2"]);
        assert!(take_markers("LUMEN-JOB", |_| false).handover);
    }

    #[test]
    fn weights_and_models() {
        assert_eq!(weight("hi, thanks"), Weight::Light);
        assert_eq!(weight("Explain why the relay drops connections when the phone sleeps and what we could change"), Weight::Deep);
        assert_eq!(weight("Fix the failing upload test in the relay and make sure every other test still passes please"), Weight::Work);
        let ms = |ids: &[&str]| ids.iter().map(|i| Model { fast_tier: None, id: i.to_string(), name: i.to_string(), provider: None, efforts: None, paid: None }).collect::<Vec<_>>();
        let list = ms(&["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"]);
        assert_eq!(pick_model(&list, Weight::Light).as_deref(), Some("claude-haiku-5-5"));
        assert_eq!(pick_model(&list, Weight::Deep).as_deref(), Some("claude-opus-5-5"));
        assert_eq!(pick_model(&list, Weight::Work), None);
        assert!(quick_way("What is a monad?"));
        assert!(!quick_way("How is Needle doing?"));
        assert!(!quick_way("Coordinate a review"));
        assert!(!quick_way("Check Needle thread"));
        for msg in ["Click Save", "Can you open Safari?", "What's on my screen?", "Please press return"] {
            assert!(!quick_way(msg), "{msg}");
        }
        assert!(!quick_way("What needs me in my threads?"));
        assert!(!quick_way("remember that the relay is on build-box"));
    }
}
