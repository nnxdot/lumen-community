//! The fake agent's scripts for the cards that wait on the person (round 9, lane cards). Picked by the first of these
//! words in the message, before the fake agent's own table:
//!
//! | Word | Script |
//! | --- | --- |
//! | `ask-questions` | asks two questions on one card: which checks to run (any that apply) and where the build goes; Skip leaves both to it (in a bot's job too, r20-lumiask) |
//! | `ask-one-question` | in a bot's job only (r20-lumiask): one question, two choices and words of her own |
//! | `ask-to-build` | finishes planning and asks to build: the plan as a card; approved, it builds at the level chosen; sent back with words, it says it will change the plan |
//! | `fail-signin`, `fail-limit`, `fail-offline`, `fail-missing` | fails the way an agent does when it is signed out, has reached its limit, cannot reach the network, or is not installed |
//! | `ask-secret` | asks for `STRIPE_SECRET_KEY` through Lumen's tools for a thread (`secret.rs`) and says only whether it was given |
//! | `ask-secret-env` | the same, saved to the folder's `.env` |

use std::{collections::HashMap, sync::Mutex};

use lumen_proto::*;

use super::{
    Ask, Asked, QuestionAsk, Questioned, RunCtx, RunOutcome, RunSink, Stopped,
    fake::{nap, stream},
};
use crate::util::now_ms;

/// What the person said with a Deny, by thread, for the script to answer it.
static NOTES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

pub(super) fn denied_with(tid: &str, note: Option<String>) {
    if let Some(n) = note.filter(|n| !n.trim().is_empty())
        && let Ok(mut m) = NOTES.lock()
    {
        m.get_or_insert_with(HashMap::new).insert(tid.to_string(), n);
    }
}

pub(super) fn take_note(tid: &str) -> Option<String> {
    NOTES.lock().ok()?.as_mut()?.remove(tid)
}

/// The plan the `approve` script asks to build.
pub const PLAN: &str = "## Fix the flaky upload test\n\n1. Read `src/upload.ts` and its test.\n2. Make the test wait for the upload's promise instead of a timer.\n3. Run the upload tests ten times in a row.\n\nNothing else changes.";

fn choice(id: &str, title: &str, detail: Option<&str>) -> Choice {
    Choice { id: id.into(), title: title.into(), detail: detail.map(str::to_string) }
}

/// The failure each `fail-*` word plays, in the words the real agents use.
fn failure(word: &str) -> Failure {
    let (message, log): (&str, &[&str]) = match word {
        "fail-signin" => ("Invalid API key · Please run /login", &["API Error: 401 {\"type\":\"authentication_error\"}"]),
        "fail-limit" => ("You've hit your usage limit. It resets at 4pm.", &[]),
        "fail-offline" => ("API Error: Connection error.", &["getaddrinfo ENOTFOUND api.example.com"]),
        _ => ("The Demo agent is not installed", &[]),
    };
    Failure {
        message: message.into(),
        exit_code: (word != "fail-missing").then_some(1),
        log: (!log.is_empty()).then(|| log.iter().map(|l| l.to_string()).collect()),
    }
}

/// Plays a card script when the message asks for one; `None` otherwise.
pub(super) async fn play(ctx: &RunCtx, sink: &RunSink) -> Option<Result<RunOutcome, Stopped>> {
    let t = ctx.text.to_lowercase();
    for w in ["fail-signin", "fail-limit", "fail-offline", "fail-missing"] {
        if t.contains(w) {
            return Some(fail(ctx, sink, w).await);
        }
    }
    if t.contains("ask-secret") {
        return Some(crate::secret::fake_asks(ctx, sink, t.contains("ask-secret-env")).await);
    }
    if t.contains("ask-questions") {
        return Some(questions(ctx, sink).await);
    }
    if t.contains("ask-to-build") {
        return Some(approve(ctx, sink).await);
    }
    None
}

/// r20-lumiask: in a bot's job, its agent's own questions (`ask-questions`, `ask-one-question`); `None` otherwise.
pub(super) async fn bot_asks(ctx: &RunCtx, sink: &RunSink) -> Option<Result<RunOutcome, Stopped>> {
    let t = ctx.text.to_lowercase();
    if t.contains("ask-questions") {
        return Some(questions(ctx, sink).await);
    }
    if t.contains("ask-one-question") {
        return Some(one_question(ctx, sink).await);
    }
    None
}

/// One question with two choices and words of her own, as Lumi asked Redfox (R20-LUMIASK).
async fn one_question(ctx: &RunCtx, sink: &RunSink) -> Result<RunOutcome, Stopped> {
    stream(ctx, sink, "One thing first. ", 10).await?;
    let q = QuestionAsk {
        text: "What should I merge into main?".into(),
        choices: vec![choice("c0", "Commit all and merge", None), choice("c1", "Merge committed only", None)],
        allow_text: true,
        ..QuestionAsk::default()
    };
    match sink.question(q).await {
        Questioned::Answered { answers, .. } => {
            let said = answers.first().map(|a| a.words()).unwrap_or_default();
            stream(ctx, sink, &format!("Merging: {said}. Done."), 10).await?;
        }
        Questioned::Skipped => stream(ctx, sink, "You left it to me: committed only. Done.", 10).await?,
        Questioned::Withdrawn => return Err(Stopped),
    }
    Ok(RunOutcome::Done)
}

async fn fail(ctx: &RunCtx, sink: &RunSink, word: &str) -> Result<RunOutcome, Stopped> {
    if word == "fail-limit" {
        // The agent's own figures, as a real one reports them once it is held: used up, resetting in two hours.
        let windows =
            vec![UsageWindow { name: UsageWindowName::FiveHours, used_pct: 100.0, resets_at: Some(now_ms() + 2 * 3_600_000), model: None, group: None, group_models: vec![] }];
        sink.merge_usage("fake", windows);
    }
    stream(ctx, sink, "Starting. ", 10).await?;
    Ok(RunOutcome::Failed(failure(word)))
}

async fn questions(ctx: &RunCtx, sink: &RunSink) -> Result<RunOutcome, Stopped> {
    stream(ctx, sink, "Two things before I start. ", 10).await?;
    let q = QuestionAsk {
        text: "Which checks should I run before I hand it back?".into(),
        header: Some("Checks".into()),
        multi: true,
        allow_text: true,
        choices: vec![
            choice("unit", "Unit tests", Some("About two minutes")),
            choice("lint", "Lint", None),
            choice("types", "Type check", Some("svelte-check and cargo check")),
        ],
        more: vec![QuestionPart {
            text: "Where should the build go?".into(),
            header: Some("Build".into()),
            choices: vec![choice("dist", "dist", Some("What the site serves")), choice("build", "build", None)],
            allow_text: true,
            multi: false,
        }],
    };
    match sink.question(q).await {
        Questioned::Answered { answers, .. } => {
            let checks = answers.first().map(|a| a.words()).unwrap_or_default();
            let place = answers.get(1).map(|a| a.words()).unwrap_or_default();
            stream(ctx, sink, &format!("Running {checks}, and building into {place}. Done."), 10).await?;
        }
        Questioned::Skipped => stream(ctx, sink, "You left both to me: the unit tests, and dist. Done.", 10).await?,
        Questioned::Withdrawn => return Err(Stopped),
    }
    Ok(RunOutcome::Done)
}

async fn approve(ctx: &RunCtx, sink: &RunSink) -> Result<RunOutcome, Stopped> {
    stream(ctx, sink, "I have read the code and have a plan. ", 10).await?;
    let ask = Ask { tool: Some(RequestTool::Plan), plan: Some(PLAN.into()), ..Ask::default() };
    match sink.request(ask).await {
        Asked::Allowed { access, .. } => {
            let level = match access {
                Some(Access::FullAccess) => "at Full access",
                Some(Access::Auto) => "at Auto",
                Some(Access::AcceptEdits) => "at Auto-edit",
                _ => "as the thread is set",
            };
            stream(ctx, sink, &format!("Building it {level}. "), 10).await?;
            nap(ctx, sink, 60).await?;
            stream(ctx, sink, "The test now waits for the upload, and passed ten times in a row.", 10).await?;
        }
        Asked::Denied { note: Some(n) } if !n.trim().is_empty() => {
            stream(ctx, sink, &format!("I will change the plan. You said: {}", n.trim()), 10).await?;
        }
        Asked::Denied { .. } => stream(ctx, sink, "I will keep planning and change nothing yet.", 10).await?,
        Asked::Withdrawn => return Err(Stopped),
    }
    Ok(RunOutcome::Done)
}
