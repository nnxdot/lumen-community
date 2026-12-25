//! The cards that wait on the person (round 9, lane cards): a question's answers read whole (several questions, any
//! that apply, Skip), an edit request's change as a diff, and what kind a failure is, so the app can offer the way out.
//! A secret an agent asks for is `secret.rs`.

use std::path::Path;

use lumen_proto::*;

use std::sync::Arc;

use crate::{
    engine::{ApiError, ApiResult, Engine},
    run::QuestionAnswered,
    util::cap_chars,
};

// ---------------------------------------------------------------------------------------------------------------
// A Deny's words

/// The agents whose answer to a request carries the person's words (Claude Code's deny message, the Demo agent).
const TAKES_DENY_WORDS: &[&str] = &["claude", "fake"];

// Keep the file form separate so an older peer rejects it rather than silently dropping files.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct FileAnswers {
    id: Id,
    file_answers: Vec<QuestionAnswer>,
    attachments: Vec<Id>,
    file_counts: Vec<usize>,
}

impl Engine {
    pub(crate) async fn answer_files(self: &Arc<Self>, f: FileAnswers) -> ApiResult<serde_json::Value> {
        if f.attachments.is_empty() || f.file_counts.len() != f.file_answers.len()
            || f.file_counts.iter().try_fold(0usize, |n, count| n.checked_add(*count)) != Some(f.attachments.len()) {
            return Err(ApiError::bad("Invalid question attachments"));
        }
        let files = self.resolve_attachments(Some(&f.attachments)).await?;
        if files.len() != f.attachments.len() {
            return Err(ApiError::bad("Repeated question attachment"));
        }
        let p = PendingAnswerParams {id: f.id, answers: Some(f.file_answers), ..Default::default()};
        if let Some((id, text)) = self.pending_answer_now(p, files, f.file_counts)? {
            let mut message = ThreadSendParams::new(id, text);
            message.attachments = Some(f.attachments);
            self.thread_send_full(message).await?;
        }
        Ok(serde_json::json!({}))
    }

    /// `pending.answer`, and a Deny's words where the agent's own answer cannot carry them (Codex's decline, an ACP
    /// agent's reject…): they go to it as the person's next message, queued behind the turn, so what she wrote is
    /// never dropped.
    pub(crate) async fn pending_answer_carried(self: &Arc<Self>, p: PendingAnswerParams) -> ApiResult<serde_json::Value> {
        let send = match (p.decision, p.note.as_deref().map(str::trim).filter(|n| !n.is_empty())) {
            (Some(Decision::Deny), Some(note)) => {
                let st = self.lock();
                st.pending_index.get(&p.id).cloned().and_then(|tid| {
                    let t = st.threads.get(&tid)?;
                    let request = t.run.as_ref()?.pendings.iter().any(|x| {
                        x.pending.id() == Some(p.id.as_str()) && matches!(x.pending, Pending::Request(_))
                    });
                    (request && !TAKES_DENY_WORDS.contains(&t.rec.shell.agent_id.as_str()))
                        .then(|| (tid, cap_chars(note, 4_000)))
                })
            }
            _ => None,
        };
        let carry = self.pending_answer_now(p, vec![], vec![])?;
        if let Some((tid, note)) = send {
            self.thread_send_full(ThreadSendParams::new(tid, note)).await?;
        }
        // r16-answer: an answer nothing waits on any more (its turn ended, or its tool call gave up) goes to the agent
        // as her next message: told into the reply where the agent takes it, otherwise a new turn at once, or after
        // the one working now.
        if let Some((tid, words)) = carry {
            self.thread_steer(None, ThreadSteerParams { id: tid, text: words }).await?;
        }
        Ok(serde_json::json!({}))
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Questions

/// One question of a card, the first or one of `more`.
struct Part<'a> {
    text: &'a str,
    header: Option<&'a str>,
    choices: &'a [Choice],
    allow_text: bool,
    multi: bool,
}

fn parts(q: &QuestionPending) -> Vec<Part<'_>> {
    let mut out = vec![Part {
        text: &q.text,
        header: q.header.as_deref(),
        choices: &q.choices,
        allow_text: q.allow_text,
        multi: q.multi,
    }];
    for m in q.more.iter().flatten() {
        out.push(Part {
            text: &m.text,
            header: m.header.as_deref(),
            choices: &m.choices,
            allow_text: m.allow_text,
            multi: m.multi,
        });
    }
    out
}

/// The person's answers to a question card, checked against what it asked: one for each question, each with a
/// choice or words; several choices only where the question takes any that apply; words only where it takes them.
/// Also the answer as the person's words in the conversation. The old form (`choiceId`, `text`) answers a card of
/// one question.
pub fn read_answers(q: &QuestionPending, p: &PendingAnswerParams) -> ApiResult<(Vec<QuestionAnswered>, String)> {
    let parts = parts(q);
    let given: Vec<QuestionAnswer> = match &p.answers {
        Some(a) => a.clone(),
        None => {
            if parts.len() > 1 {
                return Err(ApiError::bad("this card asks several questions: answer each in answers"));
            }
            vec![QuestionAnswer { choice_ids: p.choice_id.clone().into_iter().collect(), text: p.text.clone() }]
        }
    };
    if given.len() != parts.len() {
        return Err(ApiError::bad("one answer for each question"));
    }
    let mut out = Vec::with_capacity(parts.len());
    for (part, a) in parts.iter().zip(&given) {
        let text = a.text.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(|t| cap_chars(t, 4_000));
        if a.choice_ids.is_empty() && text.is_none() {
            return Err(ApiError::bad("a question is answered with a choice or words"));
        }
        if a.choice_ids.len() > 1 && !part.multi {
            return Err(ApiError::bad("this question takes one choice"));
        }
        if text.is_some() && !part.allow_text && a.choice_ids.is_empty() {
            return Err(ApiError::bad("this question takes a choice"));
        }
        let mut titles = Vec::new();
        for id in &a.choice_ids {
            let c = part.choices.iter().find(|c| &c.id == id).ok_or_else(|| ApiError::bad("no such choice"))?;
            if !titles.contains(&c.title) {
                titles.push(c.title.clone());
            }
        }
        // Words beside a single choice replace it only where the question takes words; beside it they go with it.
        out.push(QuestionAnswered { titles, text: text.filter(|_| part.allow_text || part.multi) });
    }
    let words = if out.len() == 1 {
        out[0].words()
    } else {
        parts
            .iter()
            .zip(&out)
            .map(|(part, a)| format!("{}: {}", part.header.unwrap_or(part.text), a.words()))
            .collect::<Vec<_>>()
            .join("\n")
    };
    Ok((out, words))
}

/// What a skipped question tells the agent (the current Lumen's words).
pub const SKIPPED: &str = "The user chose not to answer. Continue with your best judgment.";

// ---------------------------------------------------------------------------------------------------------------
// An edit request's change (THREAD-07)

/// The lines of context kept round a change.
const CONTEXT: usize = 3;
/// Past this many lines on either side the middle of a change is not compared line by line: it is shown removed,
/// then added.
const COMPARE_LINES: usize = 2_000;
/// The most a file is read for its line numbers.
const READ_CAP: u64 = 4 * 1024 * 1024;

fn lines(s: &str) -> Vec<&str> {
    if s.is_empty() { vec![] } else { s.strip_suffix('\n').unwrap_or(s).split('\n').collect() }
}

/// What changed between two lists of lines, as (kind, index in old, index in new) with the common start and end
/// trimmed first. The middle is a longest common subsequence while it is small, otherwise removed then added.
fn script(old: &[&str], new: &[&str]) -> Vec<(DiffKind, usize, usize)> {
    let mut pre = 0;
    while pre < old.len() && pre < new.len() && old[pre] == new[pre] {
        pre += 1;
    }
    let mut suf = 0;
    while suf < old.len() - pre && suf < new.len() - pre && old[old.len() - 1 - suf] == new[new.len() - 1 - suf] {
        suf += 1;
    }
    let (a, b) = (&old[pre..old.len() - suf], &new[pre..new.len() - suf]);
    let mut out: Vec<(DiffKind, usize, usize)> = (0..pre).map(|i| (DiffKind::Context, i, i)).collect();
    if a.len() <= COMPARE_LINES && b.len() <= COMPARE_LINES && a.len() * b.len() <= 1_000_000 {
        // lcs[i][j]: the longest common subsequence of a[i..] and b[j..].
        let (n, m) = (a.len(), b.len());
        let mut lcs = vec![0u32; (n + 1) * (m + 1)];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                lcs[i * (m + 1) + j] = if a[i] == b[j] {
                    lcs[(i + 1) * (m + 1) + j + 1] + 1
                } else {
                    lcs[(i + 1) * (m + 1) + j].max(lcs[i * (m + 1) + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n || j < m {
            if i < n && j < m && a[i] == b[j] {
                out.push((DiffKind::Context, pre + i, pre + j));
                i += 1;
                j += 1;
            } else if i < n && (j == m || lcs[(i + 1) * (m + 1) + j] >= lcs[i * (m + 1) + j + 1]) {
                out.push((DiffKind::Del, pre + i, pre + j));
                i += 1;
            } else {
                out.push((DiffKind::Add, pre + i, pre + j));
                j += 1;
            }
        }
    } else {
        out.extend((0..a.len()).map(|i| (DiffKind::Del, pre + i, pre)));
        out.extend((0..b.len()).map(|j| (DiffKind::Add, pre + a.len(), pre + j)));
    }
    let (ob, nb) = (old.len() - suf, new.len() - suf);
    out.extend((0..suf).map(|k| (DiffKind::Context, ob + k, nb + k)));
    out
}

/// A change as diff lines with hunk heads, `CONTEXT` lines round each change. `first_old` and `first_new` are the
/// line numbers (from 1) the two texts start at in their files.
pub fn diff_lines(old: &str, new: &str, first_old: u32, first_new: u32) -> Vec<DiffLine> {
    let (o, n) = (lines(old), lines(new));
    let sc = script(&o, &n);
    let changed: Vec<usize> = sc.iter().enumerate().filter(|(_, x)| x.0 != DiffKind::Context).map(|(i, _)| i).collect();
    if changed.is_empty() {
        return vec![];
    }
    // Which lines of the script are shown: every change and its context.
    let mut keep = vec![false; sc.len()];
    for &i in &changed {
        let end = (i + CONTEXT + 1).min(sc.len());
        keep[i.saturating_sub(CONTEXT)..end].fill(true);
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < sc.len() {
        if !keep[i] {
            i += 1;
            continue;
        }
        let start = i;
        while i < sc.len() && keep[i] {
            i += 1;
        }
        let run = &sc[start..i];
        let (os, ns) = (run[0].1 as u32 + first_old, run[0].2 as u32 + first_new);
        let oc = run.iter().filter(|x| x.0 != DiffKind::Add).count();
        let nc = run.iter().filter(|x| x.0 != DiffKind::Del).count();
        out.push(DiffLine { kind: DiffKind::Hunk, old: None, new: None, text: format!("@@ -{os},{oc} +{ns},{nc} @@") });
        for &(k, oi, ni) in run {
            let (old_no, new_no, text) = match k {
                DiffKind::Del => (Some(oi as u32 + first_old), None, o[oi]),
                DiffKind::Add => (None, Some(ni as u32 + first_new), n[ni]),
                _ => (Some(oi as u32 + first_old), Some(ni as u32 + first_new), o[oi]),
            };
            out.push(DiffLine { kind: k, old: old_no, new: new_no, text: cap_chars(text, 1_000) });
        }
    }
    out
}

/// Caps a change at `ASK_DIFF_LINES`: the lines kept and how many were left out.
pub fn capped(mut d: Vec<DiffLine>) -> (Vec<DiffLine>, u32) {
    let more = d.len().saturating_sub(ASK_DIFF_LINES) as u32;
    d.truncate(ASK_DIFF_LINES);
    (d, more)
}

/// The file an agent names, inside its folder or as it gave it; its text when it is small enough to read.
fn read_text(path: &str, cwd: &str) -> Option<String> {
    let p = Path::new(path);
    let full = if p.is_absolute() { p.to_path_buf() } else { Path::new(cwd).join(p) };
    let meta = std::fs::metadata(&full).ok()?;
    if !meta.is_file() || meta.len() > READ_CAP {
        return None;
    }
    String::from_utf8(std::fs::read(&full).ok()?).ok()
}

/// The line (from 1) a text starts at in a file's text, where it is found.
fn line_of(file: &str, text: &str) -> u32 {
    match (text.is_empty(), file.find(text)) {
        (false, Some(at)) => file[..at].matches('\n').count() as u32 + 1,
        _ => 1,
    }
}

/// The change a Claude Code edit asks to make (`Edit`, `MultiEdit`, `Write`), with the file's line numbers where the
/// file can be read. `None` for anything else, or when the input says nothing of the change.
pub fn claude_edit_diff(name: &str, input: &serde_json::Value, cwd: &str) -> Option<(Vec<DiffLine>, u32)> {
    let s = |v: &serde_json::Value, k: &str| v.get(k).and_then(serde_json::Value::as_str).map(str::to_string);
    let path = s(input, "file_path").or_else(|| s(input, "path"))?;
    let file = read_text(&path, cwd);
    let d = match name {
        "Edit" => {
            let (old, new) = (s(input, "old_string")?, s(input, "new_string")?);
            let at = file.as_deref().map(|f| line_of(f, &old)).unwrap_or(1);
            diff_lines(&old, &new, at, at)
        }
        "MultiEdit" => {
            let mut out = Vec::new();
            let mut shift: i64 = 0;
            for e in input.get("edits")?.as_array()? {
                let (old, new) = (s(e, "old_string")?, s(e, "new_string")?);
                let at = file.as_deref().map(|f| line_of(f, &old)).unwrap_or(1);
                let new_at = (at as i64 + shift).max(1) as u32;
                out.extend(diff_lines(&old, &new, at, new_at));
                shift += lines(&new).len() as i64 - lines(&old).len() as i64;
            }
            out
        }
        "Write" => diff_lines(file.as_deref().unwrap_or(""), &s(input, "content")?, 1, 1),
        _ => return None,
    };
    (!d.is_empty()).then(|| capped(d))
}

/// A change given as a unified diff (Codex's `fileChange`), read into diff lines.
pub fn unified_diff(text: &str) -> Option<(Vec<DiffLine>, u32)> {
    let mut out = Vec::new();
    let (mut o, mut n) = (0u32, 0u32);
    for l in text.lines() {
        if l.starts_with("---") || l.starts_with("+++") || l.starts_with("diff ") || l.starts_with("index ") {
            continue;
        }
        if let Some(rest) = l.strip_prefix("@@") {
            // "@@ -12,3 +12,4 @@"
            let mut it = rest.split_whitespace();
            let num = |x: Option<&str>| {
                x.and_then(|x| x.get(1..)).and_then(|x| x.split(',').next()).and_then(|x| x.parse().ok()).unwrap_or(1)
            };
            o = num(it.next());
            n = num(it.next());
            out.push(DiffLine { kind: DiffKind::Hunk, old: None, new: None, text: cap_chars(l, 1_000) });
        } else if let Some(t) = l.strip_prefix('+') {
            out.push(DiffLine { kind: DiffKind::Add, old: None, new: Some(n), text: cap_chars(t, 1_000) });
            n += 1;
        } else if let Some(t) = l.strip_prefix('-') {
            out.push(DiffLine { kind: DiffKind::Del, old: Some(o), new: None, text: cap_chars(t, 1_000) });
            o += 1;
        } else if !out.is_empty() && !l.starts_with('\\') {
            let t = l.strip_prefix(' ').unwrap_or(l);
            out.push(DiffLine { kind: DiffKind::Context, old: Some(o), new: Some(n), text: cap_chars(t, 1_000) });
            o += 1;
            n += 1;
        }
    }
    (out.iter().any(|d| d.kind == DiffKind::Add || d.kind == DiffKind::Del)).then(|| capped(out))
}

// ---------------------------------------------------------------------------------------------------------------
// Failures that name the fix (THREAD-08)

/// Words that mean the agent must be signed in again (the current Lumen's list, `Messages.kt` `classify`).
const SIGNED_OUT: &[&str] = &[
    "please run /login",
    "login expired",
    "not logged in",
    "invalid api key",
    "oauth token has expired",
    "token expired",
    "authentication_error",
    "authentication failed",
    "401 unauthorized",
    "please log in",
    "codex login",
    "sign in again",
    "not signed in",
    "check it's signed in",
    "agent login",
    "muse login",
    "needs you to sign in",
    "couldn't sign you in",
];
const LIMITED: &[&str] = &[
    "rate limit",
    "rate_limit",
    "usage limit",
    "429",
    "overloaded",
    "529",
    "too many requests",
    "limit reached",
    "hit your limit",
    "quota",
    // r17-realagents (P1): OpenRouter through Pi, "402: {\"message\":\"This request requires more credits…".
    "402:",
    "\"code\":402",
    "payment required",
    "more credits",
    "insufficient credits",
    "credit balance",
];
const OFFLINE: &[&str] = &[
    "could not resolve host",
    "enotfound",
    "econnrefused",
    "econnreset",
    "etimedout",
    "network is unreachable",
    "internet connection appears to be offline",
    "fetch failed",
    "connection error",
    "unable to connect",
    "getaddrinfo",
];

/// What kind of failure a reply's failure is, from its words and log, and whether the agent's own state says it is
/// signed out. An agent that is not installed is said by the engine's own words ("… is not installed").
pub fn failure_kind(f: &Failure, signed_out: bool) -> Option<FailureKind> {
    let mut text = f.message.to_lowercase();
    for l in f.log.iter().flatten().rev().take(40) {
        text.push('\n');
        text.push_str(&l.to_lowercase());
    }
    if f.message.ends_with(" is not installed") {
        return Some(FailureKind::NotInstalled);
    }
    if SIGNED_OUT.iter().any(|w| text.contains(w)) {
        return Some(FailureKind::SignedOut);
    }
    // r17-realagents (P1): the failure's own words before what the agent was last known to be: Pi was marked signed
    // out by an earlier sign-in that ended, and its 402 for credits then read as signed out.
    if LIMITED.iter().any(|w| text.contains(w)) {
        return Some(FailureKind::Limit);
    }
    if OFFLINE.iter().any(|w| text.contains(w)) {
        return Some(FailureKind::Offline);
    }
    signed_out.then_some(FailureKind::SignedOut)
}

/// When a limit resets: a time the failure itself gives (Claude Code's "…limit reached|1764000000"), otherwise the
/// soonest reset of the agent's windows that are used up, where its usage was read.
pub fn resets_at(f: &Failure, usage: Option<&Usage>, now: Time) -> Option<Time> {
    let from_text = f.message.rsplit_once('|').and_then(|(_, t)| t.trim().parse::<i64>().ok()).map(|s| {
        if s < 100_000_000_000 { s * 1000 } else { s }
    });
    if let Some(t) = from_text.filter(|t| *t > now) {
        return Some(t);
    }
    usage?
        .windows
        .iter()
        .filter(|w| w.used_pct >= 99.5)
        .filter_map(|w| w.resets_at)
        .filter(|t| *t > now)
        .min()
}

// ---------------------------------------------------------------------------------------------------------------
// Round 28 (items 112, 118): an agent's limit in its own words, and its own log kept out of the thread

/// Words that, said as a whole reply, are the agent's limit and not an answer (Devin sends "Your weekly usage quota
/// has been exhausted. Visit https://app.devin.ai/settings/usage …" as its turn's words, with exit 0). Narrower than
/// `LIMITED`: a short reply that only mentions a rate limit or a 429 is still an answer.
const LIMIT_REPLY: &[&str] = &[
    "usage quota has been exhausted",
    "quota has been exhausted",
    "hit your usage limit",
    "hit your limit",
    "usage limit reached",
    "reached your usage limit",
    "exceeded your current quota",
    "out of usage",
];

/// The longest reply that is taken as a limit message rather than an answer about one.
const LIMIT_REPLY_CHARS: usize = 600;

/// Text without terminal colour codes (`ESC [ … m` and the like).
fn without_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            if it.peek() == Some(&'[') {
                it.next();
                for d in it.by_ref() {
                    if ('@'..='~').contains(&d) {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Item 112: a reply that is nothing but the agent's limit message, as it sent it (whatever its exit code): the
/// words, trimmed, to become the turn's failure. `None` for an answer.
pub fn limit_in_reply(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() || t.chars().count() > LIMIT_REPLY_CHARS {
        return None;
    }
    let low = t.to_lowercase().replace('\u{2019}', "'");
    LIMIT_REPLY.iter().any(|w| low.contains(w)).then(|| t.to_string())
}

/// Item 112: a line of an agent's own diagnostic log, in the `tracing` shape Devin (and other Rust CLIs) write to
/// standard error: a time stamp, then TRACE, DEBUG or INFO ("2026-12-08T01:05:07.581211Z  INFO session_db_call: …").
/// Warnings and errors are not its log: they may say why a turn failed.
pub fn own_log_line(line: &str) -> bool {
    let l = without_ansi(line);
    let l = l.trim_start();
    let Some((stamp, rest)) = l.split_once(char::is_whitespace) else { return false };
    let b = stamp.as_bytes();
    let dated = b.len() >= 19 && b[..4].iter().all(u8::is_ascii_digit) && b[4] == b'-' && b[7] == b'-' && (b[10] == b'T' || b[10] == b' ') && b[13] == b':';
    let timed = b.len() >= 8 && b[2] == b':' && b[5] == b':' && b[..2].iter().all(u8::is_ascii_digit);
    if !dated && !timed {
        return false;
    }
    let level = rest.trim_start().split(|c: char| c.is_whitespace() || c == ':').next().unwrap_or("");
    matches!(level, "TRACE" | "DEBUG" | "INFO")
}

/// Item 112: the lines of a failure's log that are the agent's own diagnostic log (`own_log_line`, with the lines
/// indented under one) taken out; returned so they can be kept in the engine's log instead of the thread.
pub fn take_own_log(f: &mut Failure) -> Vec<String> {
    let Some(log) = f.log.take() else { return vec![] };
    let (mut kept, mut own) = (Vec::new(), Vec::new());
    let mut in_own = false;
    for l in log {
        let cont = in_own && l.starts_with(char::is_whitespace) && !l.trim().is_empty();
        in_own = own_log_line(&l) || cont;
        if in_own { own.push(l) } else { kept.push(l) }
    }
    f.log = (!kept.is_empty()).then_some(kept);
    own
}

/// Item 118: where a limit's own words are in its log and not in its message ("exited with code 1" over a log that
/// says "You've hit your usage limit…"), that line of the log, without colour codes, to be the failure's message, so
/// the end card's limit row says what the agent said. `None` where the message already says it.
pub fn limit_words(f: &Failure) -> Option<String> {
    let has = |s: &str| {
        let s = s.to_lowercase();
        LIMITED.iter().any(|w| s.contains(w))
    };
    if has(&f.message) {
        return None;
    }
    f.log.iter().flatten().rev().map(|l| without_ansi(l).trim().to_string()).find(|l| !l.is_empty() && has(l) && !own_log_line(l))
}

/// A failure's words without a reset time stamped on their end ("…limit reached|1764000000").
pub fn without_stamp(message: &str) -> String {
    match message.rsplit_once('|') {
        Some((head, t)) if !head.trim().is_empty() && t.trim().len() >= 9 && t.trim().chars().all(|c| c.is_ascii_digit()) => {
            head.trim_end().to_string()
        }
        _ => message.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(multi: bool, more: bool) -> QuestionPending {
        let c = |id: &str, t: &str| Choice { id: id.into(), title: t.into(), detail: None };
        QuestionPending {
            id: "q1".into(),
            thread_id: "t1".into(),
            at: 0,
            text: "Which runners?".into(),
            choices: vec![c("a", "Vitest"), c("b", "Jest")],
            allow_text: true,
            multi,
            header: Some("Runner".into()),
            more: more.then(|| {
                vec![QuestionPart {
                    text: "Where?".into(),
                    choices: vec![c("x", "CI"), c("y", "Locally")],
                    allow_text: false,
                    multi: false,
                    header: Some("Place".into()),
                }]
            }),
        }
    }
    fn ans(ids: &[&str], text: Option<&str>) -> QuestionAnswer {
        QuestionAnswer { choice_ids: ids.iter().map(|s| s.to_string()).collect(), text: text.map(str::to_string) }
    }

    #[test]
    fn any_that_apply_gives_every_choice() {
        let p = PendingAnswerParams { id: "q1".into(), answers: Some(vec![ans(&["a", "b"], None)]), ..Default::default() };
        let (a, words) = read_answers(&q(true, false), &p).unwrap();
        assert_eq!(a[0].titles, vec!["Vitest", "Jest"]);
        assert_eq!(words, "Vitest, Jest");
        // One choice only, where the question takes one.
        assert!(read_answers(&q(false, false), &p).is_err());
    }

    #[test]
    fn several_questions_are_answered_together() {
        let p = PendingAnswerParams {
            id: "q1".into(),
            answers: Some(vec![ans(&["a"], Some("and node's own")), ans(&["y"], None)]),
            ..Default::default()
        };
        let (a, words) = read_answers(&q(true, true), &p).unwrap();
        assert_eq!(a.len(), 2);
        assert_eq!(words, "Runner: Vitest, and node's own\nPlace: Locally");
        // One answer short, or the old form, is refused.
        let short = PendingAnswerParams { id: "q1".into(), answers: Some(vec![ans(&["a"], None)]), ..Default::default() };
        assert!(read_answers(&q(true, true), &short).is_err());
        let old = PendingAnswerParams { id: "q1".into(), choice_id: Some("a".into()), ..Default::default() };
        assert!(read_answers(&q(true, true), &old).is_err());
        // Words where the question takes none, and an empty answer, are refused.
        let words_only =
            PendingAnswerParams { id: "q1".into(), answers: Some(vec![ans(&["a"], None), ans(&[], Some("there"))]), ..Default::default() };
        assert!(read_answers(&q(true, true), &words_only).is_err());
    }

    #[test]
    fn the_old_form_answers_one_question() {
        let p = PendingAnswerParams { id: "q1".into(), choice_id: Some("b".into()), ..Default::default() };
        assert_eq!(read_answers(&q(false, false), &p).unwrap().1, "Jest");
        let p = PendingAnswerParams { id: "q1".into(), text: Some("  Mocha  ".into()), ..Default::default() };
        assert_eq!(read_answers(&q(false, false), &p).unwrap().1, "Mocha");
    }

    #[test]
    fn an_edit_is_a_diff_with_the_files_line_numbers() {
        let dir = std::env::temp_dir().join(format!("lumen-cards-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.py"), "one\ntwo\nthree\nfour\nfive\n").unwrap();
        let input = serde_json::json!({"file_path": "a.py", "old_string": "three\nfour", "new_string": "three\n4\nfour and a half"});
        let (d, more) = claude_edit_diff("Edit", &input, &dir.to_string_lossy()).unwrap();
        assert_eq!(more, 0);
        assert_eq!(d[0].text, "@@ -3,2 +3,3 @@");
        let kinds: Vec<_> = d.iter().skip(1).map(|l| (l.kind, l.old, l.new, l.text.as_str())).collect();
        assert_eq!(
            kinds,
            vec![
                (DiffKind::Context, Some(3), Some(3), "three"),
                (DiffKind::Del, Some(4), None, "four"),
                (DiffKind::Add, None, Some(4), "4"),
                (DiffKind::Add, None, Some(5), "four and a half"),
            ]
        );
        // A new file is all added.
        let w = serde_json::json!({"file_path": "b.py", "content": "x = 1\ny = 2\n"});
        let (d, _) = claude_edit_diff("Write", &w, &dir.to_string_lossy()).unwrap();
        assert_eq!(d.iter().filter(|l| l.kind == DiffKind::Add).count(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_long_change_is_capped() {
        let new: String = (0..1_000).map(|i| format!("line {i}\n")).collect();
        let (d, more) = capped(diff_lines("", &new, 1, 1));
        assert_eq!(d.len(), ASK_DIFF_LINES);
        assert_eq!(more as usize, 1_001 - ASK_DIFF_LINES);
    }

    #[test]
    fn a_unified_diff_is_read() {
        let (d, _) = unified_diff("--- a/x\n+++ b/x\n@@ -10,2 +10,2 @@\n keep\n-old\n+new\n").unwrap();
        assert_eq!(d.len(), 4);
        assert_eq!((d[2].kind, d[2].old), (DiffKind::Del, Some(11)));
        assert_eq!((d[3].kind, d[3].new), (DiffKind::Add, Some(11)));
    }

    #[test]
    fn failures_say_what_they_are() {
        let f = |m: &str| Failure { message: m.into(), exit_code: Some(1), log: None };
        assert_eq!(failure_kind(&f("Claude Code is not installed"), false), Some(FailureKind::NotInstalled));
        assert_eq!(failure_kind(&f("Invalid API key · Please run /login"), false), Some(FailureKind::SignedOut));
        assert_eq!(failure_kind(&f("Claude AI usage limit reached|1764000000"), false), Some(FailureKind::Limit));
        assert_eq!(failure_kind(&f("API Error: Connection error."), false), Some(FailureKind::Offline));
        assert_eq!(failure_kind(&f("exit 1"), true), Some(FailureKind::SignedOut));
        // r17-realagents (P1): Pi's real 402 from OpenRouter while Pi was marked signed out.
        let pi = f(r#"402: {"message":"This request requires more credits, or fewer max_tokens. You requested up to 933586 tokens, but can only afford 30139. To increase, visit https://openrouter.ai/settings/credits and upgrade to a paid account","code":402}"#);
        assert_eq!(failure_kind(&pi, true), Some(FailureKind::Limit));
        let ended = f("OAuth refresh failed for openai-codex: OpenAI Codex token refresh failed (401): Your session has ended. Please log in again.");
        assert_eq!(failure_kind(&ended, false), Some(FailureKind::SignedOut));
        // Devin's and Cursor's real words.
        assert_eq!(failure_kind(&f("Authentication required. Please run 'agent login' first"), false), Some(FailureKind::SignedOut));
        assert_eq!(failure_kind(&f("Your weekly usage quota has been exhausted."), true), Some(FailureKind::Limit));
        assert_eq!(failure_kind(&f("Error: Cannot find module 'vite'"), false), None);
        assert_eq!(resets_at(&f("Claude AI usage limit reached|1764000000"), None, 0), Some(1_764_000_000_000));
        assert_eq!(without_stamp("Claude AI usage limit reached|1764000000"), "Claude AI usage limit reached");
        assert_eq!(without_stamp("a | b"), "a | b");
        let u = Usage {
            reset_tickets: None,
            agent_id: "codex".into(),
            readable: true,
            windows: vec![UsageWindow { name: UsageWindowName::FiveHours, used_pct: 100.0, resets_at: Some(5_000), model: None, group: None, group_models: vec![] }],
            read_at: None,
            no_limits: false,
        };
        assert_eq!(resets_at(&f("You've hit your usage limit"), Some(&u), 1_000), Some(5_000));
    }

    const DEVIN_QUOTA: &str = "Your weekly usage quota has been exhausted. Visit https://app.devin.ai/settings/usage to purchase on-demand usage or turn on auto-reload.";

    #[test]
    fn a_reply_that_is_only_the_agents_limit_is_a_limit() {
        assert_eq!(limit_in_reply(&format!("\n{DEVIN_QUOTA}\n")).as_deref(), Some(DEVIN_QUOTA));
        assert!(limit_in_reply("You’ve hit your usage limit. Try again at 4:31 PM.").is_some());
        // An answer that mentions a limit, a long one, and nothing at all are answers.
        assert_eq!(limit_in_reply("The API returns 429 when the rate limit is hit; I added a retry."), None);
        assert_eq!(limit_in_reply(&format!("{} {DEVIN_QUOTA}", "word ".repeat(200))), None);
        assert_eq!(limit_in_reply("  "), None);
    }

    #[test]
    fn the_agents_own_log_stays_out_of_the_failure() {
        let mut f = Failure {
            message: DEVIN_QUOTA.into(),
            exit_code: Some(0),
            log: Some(vec![
                "2026-12-08T01:05:07.581211Z  INFO session_db_call:session_db_job: chisel_agent::session_db: close time.busy=26.3ms time.idle=30.3µs".into(),
                "\u{1b}[2m2026-12-08T01:05:07.608737Z\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m chisel_agent::session_db: Saved 127 message nodes for session shared-ghost".into(),
                "2026-12-08T01:05:08.200660Z  INFO".into(),
                "    request{id=4}: done".into(),
                "2026-12-08T01:05:08.300000Z  WARN chisel_agent: the model answered 503, trying again".into(),
                "Error: quota".into(),
            ]),
        };
        let own = take_own_log(&mut f);
        assert_eq!(own.len(), 4);
        assert_eq!(f.log.as_deref().unwrap(), ["2026-12-08T01:05:08.300000Z  WARN chisel_agent: the model answered 503, trying again", "Error: quota"]);
        assert_eq!(failure_kind(&f, false), Some(FailureKind::Limit));
        // Only its log: nothing is left.
        let mut g = Failure { message: "x".into(), exit_code: Some(0), log: Some(vec!["12:01:02.5 DEBUG a: b".into()]) };
        assert_eq!(take_own_log(&mut g).len(), 1);
        assert_eq!(g.log, None);
        // A microsecond stamp with 429 in it no longer reads as a rate limit once the log is out.
        let mut h = Failure { message: "Devin ended without an answer".into(), exit_code: Some(1), log: Some(vec!["2026-12-08T01:05:07.581429Z  INFO a: b".into()]) };
        take_own_log(&mut h);
        assert_eq!(failure_kind(&h, false), None);
        assert!(!own_log_line("Error: Cannot find module 'vite'"));
        assert!(!own_log_line("2026-12-08 is the day"));
    }

    #[test]
    fn a_limits_own_words_come_from_its_log_when_its_message_has_none() {
        let f = Failure {
            message: "Codex exited with code 1".into(),
            exit_code: Some(1),
            log: Some(vec!["\u{1b}[31mERROR\u{1b}[0m You've hit your usage limit. Visit https://chatgpt.com/codex/settings/usage to purchase more credits.".into(), "bye".into()]),
        };
        assert_eq!(failure_kind(&f, false), Some(FailureKind::Limit));
        assert_eq!(limit_words(&f).as_deref(), Some("ERROR You've hit your usage limit. Visit https://chatgpt.com/codex/settings/usage to purchase more credits."));
        assert_eq!(limit_words(&Failure { message: DEVIN_QUOTA.into(), exit_code: Some(0), log: None }), None);
    }
}
