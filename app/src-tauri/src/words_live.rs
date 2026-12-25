//! The words of round 23's live cards (`docs/LIVE.md`): the step an agent is on, a thread's line, the grouped card's
//! title, the status chip, and the setting. Plain words, whole sentences where they are sentences (UI-RULES.md
//! section 12), as `words.rs`.

#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use lumen_proto::{LiveState, LiveStep, LiveThread, RequestTool, StepKind};

/// The step an agent is on, in words: "Editing ThreadStore.kt", "Running npm test", "Thinking".
pub fn step(s: Option<&LiveStep>) -> String {
    let Some(s) = s else { return WORKING.into() };
    let w = s.what.as_deref().map(str::trim).filter(|w| !w.is_empty());
    match (s.kind, w) {
        (StepKind::Read, Some(w)) => format!("Reading {w}"),
        (StepKind::Read, None) => "Reading".into(),
        (StepKind::Edit, Some(w)) => format!("Editing {w}"),
        (StepKind::Edit, None) => "Editing".into(),
        (StepKind::Write, Some(w)) => format!("Writing {w}"),
        (StepKind::Write, None) => "Writing".into(),
        (StepKind::Run, Some(w)) => format!("Running {w}"),
        (StepKind::Run, None) => "Running a command".into(),
        (StepKind::Search, Some(w)) => format!("Searching {w}"),
        (StepKind::Search, None) => "Searching".into(),
        (StepKind::Fetch, _) => "Reading a web page".into(),
        (StepKind::Think, _) => "Thinking".into(),
        (StepKind::Agent, Some(w)) => format!("A helper: {w}"),
        (StepKind::Agent, None) => "A helper is working".into(),
        (_, Some(w)) => format!("Using {w}"),
        (_, None) => WORKING.into(),
    }
}

pub const WORKING: &str = "Working";
pub const NEEDS_YOU: &str = "Needs you";

/// What a thread that asks waits on.
pub fn asks(tool: Option<RequestTool>) -> &'static str {
    match tool {
        Some(RequestTool::Run) => "Asks to run a command",
        Some(RequestTool::Edit) | Some(RequestTool::Write) => "Asks to change a file",
        Some(_) => "Asks to go on",
        None => "Asks you a question",
    }
}

/// A finished turn: "Done · 6 files changed".
pub fn done(files: Option<u32>) -> String {
    match files {
        Some(0) | None => "Done".into(),
        Some(1) => "Done · 1 file changed".into(),
        Some(n) => format!("Done · {n} files changed"),
    }
}

/// The plan's progress, after the step: "2 of 4 done".
pub fn plan(done: u32, of: u32) -> Option<String> {
    (of > 0).then(|| format!("{done} of {of} done"))
}

/// A thread's own line: its step (with its plan), what it asks, or that it is done.
pub fn line(t: &LiveThread) -> String {
    match t.state {
        LiveState::Asks => asks(t.tool).into(),
        LiveState::Done => done(t.files),
        _ => match plan(t.plan_done, t.plan_of) {
            Some(p) => format!("{} · {p}", step(t.step.as_ref())),
            None => step(t.step.as_ref()),
        },
    }
}

/// The grouped card's title: "3 working · 1 needs you".
pub fn group_title(working: usize, asking: usize, done: usize) -> String {
    let mut parts = vec![];
    let busy = working + asking;
    if busy > 0 {
        parts.push(format!("{busy} working"));
    }
    if asking > 0 {
        parts.push(format!("{asking} needs you"));
    }
    if done > 0 {
        parts.push(format!("{done} done"));
    }
    parts.join(" · ")
}

/// Where the card's threads are: one project and computer, or how many projects.
pub fn group_where(projects: usize) -> String {
    if projects == 1 { "1 project".into() } else { format!("{projects} projects") }
}

/// The status chip's words (at most about seven characters show): a count, or that one asks.
pub const CHIP_ASKS: &str = "Asks";
pub const CHIP_DONE: &str = "Done";

/// What a locked screen shows where her setting hides the threads' words.
pub fn locked_one(state: LiveState) -> &'static str {
    match state {
        LiveState::Asks => NEEDS_YOU,
        LiveState::Done => "Done",
        _ => WORKING,
    }
}

/// The keys on a live card.
pub const OPEN: &str = "Open";
pub const STOP: &str = "Stop";

/// Android's channel for live cards, in the system's settings.
pub const CHANNEL: &str = "Live cards";
pub const CHANNEL_TEXT: &str = "What your agents are doing now, in the status bar and on the lock screen.";
