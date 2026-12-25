//! HELPERS.md: an agent's own helpers (the sub-agents it starts, the commands it leaves running in the background,
//! what it watches), kept with the turn as steps; what a turn only waits on; when a quiet turn may be stuck; the note
//! that tells the next turn which helpers were stopped; and an edit's own change as diff lines.

use std::{sync::OnceLock, time::Duration};

use lumen_proto::*;

use crate::util::cap_chars;

/// How long things take. Read once; `LUMEN_NEXT_HELPER_MS="<quiet>,<long quiet>,<answer wait>,<held quiet>"` makes
/// them shorter for the engine's own tests (never set in an app).
#[derive(Debug, Clone, Copy)]
pub struct Times {
    /// No word for this long, with nothing waiting on the person, and a turn may be stuck (Lumen's `SILENCE`).
    pub quiet: Duration,
    /// The same while one of its own tool calls is open: a build or a test run can print nothing for twenty minutes.
    pub long_quiet: Duration,
    /// After its last helper ended, how long a held turn waits for the agent's answer about it before its input
    /// closes (Lumen's `ANSWER_WAIT`).
    pub answer_wait: Duration,
    /// A held turn with no word at all for this long is stopped, its helpers with it (Lumen's `LONG_SILENCE`).
    pub held_quiet: Duration,
}

pub fn times() -> Times {
    static T: OnceLock<Times> = OnceLock::new();
    *T.get_or_init(|| {
        let mut t = Times {
            quiet: Duration::from_secs(15 * 60),
            long_quiet: Duration::from_secs(2 * 60 * 60),
            answer_wait: Duration::from_secs(60),
            held_quiet: Duration::from_secs(2 * 60 * 60),
        };
        if let Ok(v) = std::env::var("LUMEN_NEXT_HELPER_MS") {
            let n: Vec<u64> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if let [a, b, c, d] = n[..] {
                t = Times {
                    quiet: Duration::from_millis(a),
                    long_quiet: Duration::from_millis(b),
                    answer_wait: Duration::from_millis(c),
                    held_quiet: Duration::from_millis(d),
                };
            }
        }
        t
    })
}

/// A length of time as words: "2 hours", "15 minutes", "40 seconds".
pub fn span(d: Duration) -> String {
    let s = d.as_secs();
    let (n, unit) = if s >= 3600 && s.is_multiple_of(3600) {
        (s / 3600, "hour")
    } else if s >= 60 {
        (s / 60, "minute")
    } else {
        (s.max(1), "second")
    };
    format!("{n} {unit}{}", if n == 1 { "" } else { "s" })
}

/// A step that is one of the agent's own helpers: a sub-agent, or something it left working in the background.
pub fn is_helper(s: &Step) -> bool {
    s.kind == StepKind::Agent || s.background
}

/// The helpers still at work.
pub fn live(steps: &[Step]) -> impl Iterator<Item = &Step> {
    steps.iter().filter(|s| s.parent.is_none() && s.state == StepState::Running && is_helper(s))
}

/// What a turn only waits on: some of its helpers work, nothing of the agent's own runs, and either its turn is held
/// open after its result (`held`) or it is blocked on a sub-agent it started in the foreground. `None` while the
/// agent itself works.
pub fn waiting_on(steps: &[Step], held: bool, since: Time) -> Option<WaitingOn> {
    let mut own = false;
    let mut foreground_agent = false;
    let (mut agents, mut commands, mut watches) = (0u32, 0u32, 0u32);
    let (mut command, mut watched): (Option<String>, Option<String>) = (None, None);
    for s in steps.iter().filter(|s| s.parent.is_none() && s.state == StepState::Running) {
        if !is_helper(s) {
            own = true;
            continue;
        }
        if s.kind == StepKind::Agent {
            agents += 1;
            foreground_agent |= !s.background;
        } else if s.watch {
            watches += 1;
            watched = watched.or_else(|| s.detail.clone().or_else(|| s.command.clone()));
        } else {
            commands += 1;
            command = command.or_else(|| s.command.clone().or_else(|| s.detail.clone()));
        }
    }
    if own || agents + commands + watches == 0 || !(held || foreground_agent) {
        return None;
    }
    let what = command.or(watched);
    Some(WaitingOn { agents, commands, watches, what: what.map(|w| cap_chars(&crate::agents::one_line(&w), 200)), since })
}

/// Whether two waiting states say the same (their start aside).
pub fn same_waiting(a: &Option<WaitingOn>, b: &Option<WaitingOn>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (a.agents, a.commands, a.watches, &a.what) == (b.agents, b.commands, b.watches, &b.what),
        (None, None) => true,
        _ => false,
    }
}

/// Whether one of the agent's own tool calls is open (not a helper): the quiet that may mean stuck is longer then.
pub fn tool_open(steps: &[Step]) -> bool {
    steps.iter().any(|s| s.parent.is_none() && s.state == StepState::Running && !is_helper(s) && s.kind != StepKind::Think)
}

/// The turn ended: its helpers still at work are stopped with it and say `why`. A sub-agent's own steps still running
/// stop too. Returns whether any helper was stopped.
pub fn end(steps: &mut [Step], why: &str, now: Time) -> bool {
    // r19-spawn: a helper Lumen started beside the thread (`thread` set) is not the agent's own: it works on.
    let ids: Vec<Id> =
        steps.iter().filter(|s| s.state == StepState::Running && is_helper(s) && s.thread.is_none() && s.remote.is_none()).map(|s| s.id.clone()).collect();
    for s in steps.iter_mut() {
        if s.state != StepState::Running {
            continue;
        }
        let mine = ids.contains(&s.id);
        if mine || s.parent.as_ref().is_some_and(|p| ids.contains(p)) {
            s.state = StepState::Stopped;
            s.ms = Some(now - s.started_at);
            if mine && s.why.is_none() {
                s.why = Some(why.to_string());
            }
        }
    }
    !ids.is_empty()
}

/// AGENTS-32: what the agent's next turn is told first, from Lumen and not the person: the helpers of its last turn
/// that were stopped before they finished, by name, and why. `None` when there is nothing to tell.
pub fn note(steps: &[Step]) -> Option<String> {
    let gone: Vec<&Step> =
        steps.iter().filter(|s| s.parent.is_none() && is_helper(s) && s.state == StepState::Stopped && s.why.is_some()).collect();
    if gone.is_empty() {
        return None;
    }
    let mut lines = Vec::new();
    for s in gone.iter().take(8) {
        let name = s.detail.clone().or_else(|| s.command.clone()).or_else(|| s.title.clone()).unwrap_or_else(|| "a helper".into());
        let name = cap_chars(&crate::agents::one_line(&name), 120);
        lines.push(format!("- \u{201c}{name}\u{201d}: stopped. {}", s.why.as_deref().unwrap_or_default()));
    }
    if gone.len() > 8 {
        lines.push(format!("- and {} more", gone.len() - 8));
    }
    Some(format!(
        "(From Lumen, not the user: when your last turn ended, these helpers of yours hadn't finished:\n{}\nTheir work may be incomplete. Check before you rely on it.)",
        lines.join("\n")
    ))
}

// ------------------------------------------------------------------ an edit's own change

/// The change from `old` to `new`, line by line, without line numbers (an edit of a part of a file). Large texts that
/// would take long to compare are shown as removed then added.
pub fn line_diff(old: &str, new: &str) -> Vec<DiffLine> {
    let a: Vec<&str> = if old.is_empty() { vec![] } else { old.lines().collect() };
    let b: Vec<&str> = if new.is_empty() { vec![] } else { new.lines().collect() };
    let line = |kind, text: &str| DiffLine { kind, old: None, new: None, text: text.to_string() };
    // The same lines at either end are kept as they are.
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (am, bm) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let mut out: Vec<DiffLine> = a[..head].iter().map(|t| line(DiffKind::Context, t)).collect();
    if am.len() * bm.len() <= 1_000_000 {
        // The longest common run of lines, then the walk through it.
        let (n, m) = (am.len(), bm.len());
        let mut lcs = vec![0u32; (n + 1) * (m + 1)];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                lcs[i * (m + 1) + j] = if am[i] == bm[j] {
                    lcs[(i + 1) * (m + 1) + j + 1] + 1
                } else {
                    lcs[(i + 1) * (m + 1) + j].max(lcs[i * (m + 1) + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n || j < m {
            if i < n && j < m && am[i] == bm[j] {
                out.push(line(DiffKind::Context, am[i]));
                i += 1;
                j += 1;
            } else if j == m || (i < n && lcs[(i + 1) * (m + 1) + j] >= lcs[i * (m + 1) + j + 1]) {
                // On a tie the removed line goes first, so removed lines come before the added ones that replace them.
                out.push(line(DiffKind::Del, am[i]));
                i += 1;
            } else {
                out.push(line(DiffKind::Add, bm[j]));
                j += 1;
            }
        }
    } else {
        out.extend(am.iter().map(|t| line(DiffKind::Del, t)));
        out.extend(bm.iter().map(|t| line(DiffKind::Add, t)));
    }
    out.extend(a[a.len() - tail..].iter().map(|t| line(DiffKind::Context, t)));
    out
}

/// Claude Code's `structuredPatch` (the hunks of an Edit's or a Write's result): `[{oldStart, newStart, lines}]`.
pub fn from_hunks(hunks: &[serde_json::Value]) -> Option<Vec<DiffLine>> {
    let mut out = Vec::new();
    for h in hunks {
        let lines = h["lines"].as_array()?;
        let (mut o, mut n) = (h["oldStart"].as_u64()? as u32, h["newStart"].as_u64()? as u32);
        let (ol, nl) = (h["oldLines"].as_u64().unwrap_or(0), h["newLines"].as_u64().unwrap_or(0));
        out.push(DiffLine { kind: DiffKind::Hunk, old: None, new: None, text: format!("@@ -{o},{ol} +{n},{nl} @@") });
        for l in lines.iter().filter_map(|l| l.as_str()) {
            push_patch_line(&mut out, l, &mut o, &mut n);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// A unified diff's text (Codex's `fileChange`): its hunks with their line numbers. Text without a hunk is read as
/// the whole of a file that was added (`added`) or deleted.
pub fn from_unified(text: &str, added: Option<bool>) -> Vec<DiffLine> {
    if !text.lines().any(|l| l.starts_with("@@")) {
        let kind = if added == Some(false) { DiffKind::Del } else { DiffKind::Add };
        return text
            .lines()
            .enumerate()
            .map(|(i, l)| {
                let at = Some(i as u32 + 1);
                let (old, new) = if kind == DiffKind::Del { (at, None) } else { (None, at) };
                DiffLine { kind, old, new, text: l.to_string() }
            })
            .collect();
    }
    let mut out = Vec::new();
    let (mut o, mut n) = (0u32, 0u32);
    let mut inside = false;
    for l in text.lines() {
        if let Some(rest) = l.strip_prefix("@@") {
            let nums: Vec<u32> = rest
                .split(|c: char| !c.is_ascii_digit())
                .filter(|x| !x.is_empty())
                .filter_map(|x| x.parse().ok())
                .collect();
            let plus = rest.find('+').unwrap_or(0);
            let minus_n = rest[..plus].split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).count();
            o = nums.first().copied().unwrap_or(1);
            n = nums.get(minus_n).copied().unwrap_or(o);
            inside = true;
            out.push(DiffLine { kind: DiffKind::Hunk, old: None, new: None, text: l.trim_end().to_string() });
        } else if inside && !l.starts_with("+++") && !l.starts_with("---") {
            push_patch_line(&mut out, l, &mut o, &mut n);
        }
    }
    out
}

fn push_patch_line(out: &mut Vec<DiffLine>, l: &str, o: &mut u32, n: &mut u32) {
    let (kind, text) = match l.chars().next() {
        Some('+') => (DiffKind::Add, &l[1..]),
        Some('-') => (DiffKind::Del, &l[1..]),
        Some(' ') => (DiffKind::Context, &l[1..]),
        Some('\\') => return,
        None => (DiffKind::Context, ""),
        _ => (DiffKind::Context, l),
    };
    let (old, new) = match kind {
        DiffKind::Add => (None, Some(*n)),
        DiffKind::Del => (Some(*o), None),
        _ => (Some(*o), Some(*n)),
    };
    if kind != DiffKind::Add {
        *o += 1;
    }
    if kind != DiffKind::Del {
        *n += 1;
    }
    out.push(DiffLine { kind, old, new, text: text.to_string() });
}

/// Puts a change on its step, kept to [`STEP_DIFF_LINES`] lines of [`STEP_DIFF_CHARS`] characters; its counts come
/// from the whole change.
pub fn set_diff(step: &mut Step, mut lines: Vec<DiffLine>) {
    if lines.is_empty() {
        return;
    }
    step.add = Some(lines.iter().filter(|l| l.kind == DiffKind::Add).count() as u32);
    step.del = Some(lines.iter().filter(|l| l.kind == DiffKind::Del).count() as u32);
    let more = lines.len().saturating_sub(STEP_DIFF_LINES);
    lines.truncate(STEP_DIFF_LINES);
    for l in &mut lines {
        if l.text.len() > STEP_DIFF_CHARS {
            l.text = cap_chars(&l.text, STEP_DIFF_CHARS);
        }
    }
    step.diff = Some(lines);
    step.diff_more = (more > 0).then_some(more as u32);
}

/// r17-subagents: a sub-agent's hand-back as its agent wrapped it, read apart: the report alone, and what it used.
/// Claude Code wraps its Agent tool's result in `<tools-used-before-summary>…</tools-used-before-summary>`, a line
/// "[Subagent hand-back] The text below is the final report of a subagent …", an `agentId: … (for resuming …)` line and
/// `<usage>subagent_tokens: N tool_uses: N duration_ms: N</usage>` (or `total_tokens`, one a line). None of that is the
/// report: it is taken out, and the numbers and the tools kept as fields. A text without them comes back as it was.
pub fn hand_back(text: &str) -> (String, Option<HelperUsed>) {
    let mut used = HelperUsed::default();
    let mut rest = text.to_string();
    // A tag's contents, the tag taken out of the text wherever it is.
    let take = |rest: &mut String, tag: &str| -> Option<String> {
        let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
        let a = rest.find(&open)?;
        let b = rest[a..].find(&close).map(|b| a + b)?;
        let inner = rest[a + open.len()..b].to_string();
        rest.replace_range(a..b + close.len(), "");
        Some(inner)
    };
    if let Some(t) = take(&mut rest, "tools-used-before-summary") {
        for name in t.split([',', '\n', ' ']).map(str::trim).filter(|n| !n.is_empty()) {
            if used.tools.len() < 20 && !used.tools.iter().any(|x| x == name) {
                used.tools.push(cap_chars(name, 120));
            }
        }
    }
    while let Some(u) = take(&mut rest, "usage") {
        let words: Vec<&str> = u.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()).collect();
        for (i, w) in words.iter().enumerate() {
            let Some(key) = w.strip_suffix(':') else { continue };
            let Some(n) = words.get(i + 1).and_then(|v| v.replace('_', "").parse::<i64>().ok()) else { continue };
            match key {
                "subagent_tokens" | "total_tokens" | "tokens" => used.tokens = Some(n.max(0) as u64),
                "tool_uses" => used.tool_uses = Some(n.clamp(0, u32::MAX as i64) as u32),
                "duration_ms" => used.ms = Some(n.max(0)),
                _ => {}
            }
        }
    }
    let lines: Vec<&str> = rest
        .lines()
        .filter(|l| {
            let t = l.trim();
            !(t.starts_with("[Subagent hand-back]")
                || (t.starts_with("agentId: ")
                    && (t.contains("(for resuming") || t.contains("(use SendMessage") || t.split_whitespace().count() == 2)))
        })
        .collect();
    let report = lines.join("\n").trim().to_string();
    let some = used != HelperUsed::default();
    (report, some.then_some(used))
}

/// r17-subagents: a sub-agent has ended: its own steps that never heard their end are settled with it, never left
/// drawn as at work. One that finished went on past them (`Ok`, no time); one stopped or failed stopped them. The steps
/// changed are given back, for every device to hear.
pub fn settle_kids(steps: &mut [Step], agent: &Step) -> Vec<Step> {
    if agent.kind != StepKind::Agent || agent.state == StepState::Running {
        return Vec::new();
    }
    let to = if agent.state == StepState::Ok { StepState::Ok } else { StepState::Stopped };
    let mut out = Vec::new();
    for s in steps.iter_mut() {
        if s.state == StepState::Running && s.parent.as_deref() == Some(agent.id.as_str()) && s.id != agent.id {
            s.state = to;
            out.push(s.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(d: &[DiffLine]) -> String {
        d.iter()
            .map(|l| match l.kind {
                DiffKind::Add => '+',
                DiffKind::Del => '-',
                DiffKind::Hunk => '@',
                _ => ' ',
            })
            .collect()
    }

    #[test]
    fn a_line_diff_keeps_what_is_the_same() {
        let d = line_diff("a\nb\nc\nd", "a\nB\nc\nd\ne");
        assert_eq!(kinds(&d), " -+  +");
        assert_eq!(d[1].text, "b");
        assert_eq!(d[2].text, "B");
        assert_eq!(kinds(&line_diff("", "x\ny")), "++");
        assert_eq!(kinds(&line_diff("x", "")), "-");
    }

    #[test]
    fn hunks_and_unified_diffs_carry_their_numbers() {
        let h = serde_json::json!([{"oldStart": 10, "oldLines": 2, "newStart": 10, "newLines": 3, "lines": [" keep", "-old", "+new", "+more"]}]);
        let d = from_hunks(h.as_array().unwrap()).unwrap();
        assert_eq!(kinds(&d), "@ -++");
        assert_eq!((d[1].old, d[1].new), (Some(10), Some(10)));
        assert_eq!((d[2].old, d[3].new, d[4].new), (Some(11), Some(11), Some(12)));
        let u = from_unified("--- a/x\n+++ b/x\n@@ -3,2 +3,2 @@ fn x\n ctx\n-a\n+b\n", None);
        assert_eq!(kinds(&u), "@ -+");
        assert_eq!((u[2].old, u[3].new), (Some(4), Some(4)));
        let added = from_unified("one\ntwo", Some(true));
        assert_eq!((kinds(&added).as_str(), added[1].new), ("++", Some(2)));
    }

    #[test]
    fn waiting_is_only_on_helpers() {
        let mut agent = Step::new("a".into(), StepKind::Agent, 0);
        let mut bg = Step::new("b".into(), StepKind::Run, 0);
        bg.background = true;
        bg.command = Some("npm run dev".into());
        // A sub-agent in the foreground: the agent waits on it.
        assert_eq!(waiting_on(std::slice::from_ref(&agent), false, 5).map(|w| w.agents), Some(1));
        // A background command alone before its result: the agent works on.
        assert_eq!(waiting_on(std::slice::from_ref(&bg), false, 5), None);
        let w = waiting_on(&[bg.clone()], true, 5).unwrap();
        assert_eq!((w.commands, w.what.as_deref()), (1, Some("npm run dev")));
        // A tool call of its own running: working.
        let own = Step::new("c".into(), StepKind::Read, 0);
        assert_eq!(waiting_on(&[agent.clone(), own], true, 5), None);
        agent.state = StepState::Ok;
        assert_eq!(waiting_on(&[agent], true, 5), None);
    }

    #[test]
    fn ending_stops_helpers_and_the_next_turn_hears_of_them() {
        let mut agent = Step::new("a".into(), StepKind::Agent, 0);
        agent.detail = Some("Find the callers".into());
        let mut kid = Step::new("k".into(), StepKind::Read, 0);
        kid.parent = Some("a".into());
        let mut bg = Step::new("b".into(), StepKind::Run, 0);
        bg.background = true;
        bg.command = Some("npm run dev".into());
        let mut done = Step::new("d".into(), StepKind::Agent, 0);
        done.state = StepState::Ok;
        let mut steps = vec![agent, kid, bg, done];
        assert!(end(&mut steps, "You stopped the turn.", 10));
        assert_eq!(steps[1].state, StepState::Stopped);
        assert!(steps[1].why.is_none());
        let n = note(&steps).unwrap();
        assert!(n.contains("\u{201c}Find the callers\u{201d}: stopped. You stopped the turn."), "{n}");
        assert!(n.contains("npm run dev"), "{n}");
        assert!(!n.contains("\u{201c}d"), "{n}");
        assert_eq!(note(&steps[3..]), None);
    }
    #[test]
    fn a_claude_hand_back_is_its_report_and_its_numbers() {
        let raw = "<tools-used-before-summary>mcp__lumen__theme</tools-used-before-summary>\n\n[Subagent hand-back] The text below is the final report of a subagent this session delegated to.\n\nMade **Cosmic Candy**.\n\n- saved\n\nagentId: a1b2c3d4 (for resuming to continue this agent's work if needed)\n<usage>subagent_tokens: 48538 tool_uses: 4 duration_ms: 39814</usage>";
        let (report, used) = hand_back(raw);
        assert_eq!(report, "Made **Cosmic Candy**.\n\n- saved");
        let used = used.expect("used");
        assert_eq!((used.tokens, used.tool_uses, used.ms), (Some(48538), Some(4), Some(39814)));
        assert_eq!(used.tools, vec!["mcp__lumen__theme".to_string()]);
        // One a line, as older ones wrote it.
        let (r, u) = hand_back("Found it.\n<usage>total_tokens: 1200\ntool_uses: 2\nduration_ms: 900</usage>");
        assert_eq!(r, "Found it.");
        assert_eq!(u.unwrap().tokens, Some(1200));
        // Plain words stay as they were.
        assert_eq!(hand_back("Plain <b>words</b>."), ("Plain <b>words</b>.".to_string(), None));
        // r17-realturns (S1): Claude Code 2.1.332's own line after the report goes too.
        let real = "The list returned 6 themes.\nagentId: ae570c994faac1103 (use SendMessage with to: 'ae570c994faac1103', summary: '<5-10 word recap>' to continue this agent)";
        assert_eq!(hand_back(real).0, "The list returned 6 themes.");
    }

    #[test]
    fn a_finished_sub_agent_leaves_none_of_its_steps_at_work() {
        let mut a = Step::new("a".into(), StepKind::Agent, 1);
        let mut k = Step::new("k".into(), StepKind::Tool, 2);
        k.parent = Some("a".into());
        let mut other = Step::new("o".into(), StepKind::Run, 2);
        other.parent = None;
        let mut steps = vec![a.clone(), k, other];
        a.state = StepState::Ok;
        let changed = settle_kids(&mut steps, &a);
        assert_eq!(changed.len(), 1);
        assert_eq!(steps[1].state, StepState::Ok);
        assert_eq!(steps[2].state, StepState::Running);
    }

}
