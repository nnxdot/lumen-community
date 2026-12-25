//! The fake agent: scripted, built in, on only with `LUMEN_NEXT_FAKE=1` or `--fake-agent`. It
//! plays every case the UI shows. The script is picked by the first of these words found in the
//! message (any case):
//!
//! | Word | Script |
//! | --- | --- |
//! | `flood` | 2,000 text pieces and a command with 20,000 output lines, as fast as it can |
//! | `torrent` | text and command output as fast as it can for five seconds (for measuring) |
//! | `long` | a 2,500-line Markdown reply |
//! | `fail` | a command that fails; the run fails with a log |
//! | `question` | asks which test runner to use (three choices, or words), then goes on |
//! | `request` or `permission` | wants to run `rm -rf build && npm run build`; runs it if allowed |
//! | `change` or `edit` | writes `lumen-fake.md` in the folder (a real file change for review) |
//! | `plan` | a four-row plan worked through |
//! | `command` | runs a command (`npm test`) with output over about a second |
//! | `steps` | one step of every kind |
//! | `slow` | text for 30 seconds, for stopping |
//! | `usage` | reports made-up usage numbers for the fake agent, then echoes |
//! | `serve` | runs `npm run dev`, whose output prints `http://localhost:<port>/` as Vite does (the port in bold), the port being the first number of 2 to 5 digits in the message, else 5173 (PREVIEW.md). Nothing is served |
//! | `given` or `memory` | shows, in a code block, exactly what it received: the project's memory block or change ahead of the message (MEMORY.md) |
//! | `offers` | ends with five `Remember:` lines: long, Arabic, Japanese, empty and repeated (the worst case) |
//! | `remember` | ends with two `Remember:` lines, offers of notes |
//! | anything else | a short streamed reply that echoes the message |
//!
//! In a bot's job (BOTS.md, where the run has Lumen's tools) it calls them: each line of the message that reads
//! `tool: <name> <json arguments>` is one call, in order (`tool: ask_thread {"threadId":"t-1","text":"go on"}`); a
//! message with no such line calls `read_thread` for the thread a mention names, or else `list_threads`, once. Each
//! call is a tool step, and the reply gives each answer. `slow` still plays its script after the calls, for stopping
//! a job. r20-lumiask: `ask-questions` (two questions on one card) and `ask-one-question` then ask the person in the
//! bot's chat with the agent's own question tool, as Claude Code's `AskUserQuestion` does there.
//!
//! It asks before what the thread's access level makes it ask for, as Lumen's agents do: at Plan
//! every edit, write and command; at Auto-edit every command; at Auto only risky commands (those
//! with `rm `); at Full access nothing. It never runs a real command: command output is made up.

use std::time::Duration;

use lumen_proto::*;

use super::{
    AgentDriver, Ask, Asked, BoxFuture, QuestionAsk, Questioned, RunCtx, RunOutcome, RunSink, Stopped, describe,
};
use crate::{proc::Search, util::now_ms};

pub struct Fake;

impl AgentDriver for Fake {
    fn id(&self) -> &str {
        "fake"
    }

    fn detect(&self, _search: &Search) -> BoxFuture<Agent> {
        Box::pin(async {
            let (name, mark, access) = describe("fake");
            Agent {
                id: "fake".into(),
                name: name.into(),
                mark: mark.into(),
                installed: true,
                version: Some(env!("CARGO_PKG_VERSION").into()),
                problem: None,
                models: vec![
                    Model { id: "fast".into(), name: "Fast".into(), ..Default::default() },
                    Model { id: "thorough".into(), name: "Thorough".into(), ..Default::default() },
                ],
                default_model: Some("fast".into()),
                efforts: Some(vec!["low".into(), "medium".into(), "high".into()]),
                access,
                can: super::abilities("fake"),
                sign_in: None,
                bot: false,
                access_notes: None,
                signed_out_at: None,
                checking: false,
                plan: None,
                base: None,
                tint: None,
                api_key: None,
                latest: None,
                can_update: false,
                update_way: None,
                auto_update: true,
            }
        })
    }

    fn run(&self, ctx: RunCtx, sink: RunSink) -> BoxFuture<RunOutcome> {
        if let Some(refused) = super::refuse_unknown(&ctx) {
            return Box::pin(async move { refused });
        }
        Box::pin(async move {
            match play(&ctx, &sink).await {
                Ok(outcome) => outcome,
                Err(Stopped) => RunOutcome::Stopped,
            }
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Script {
    Given,
    Offer,
    Offers,
    Flood,
    Torrent,
    Long,
    Fail,
    Question,
    Request,
    Change,
    Plan,
    Command,
    Steps,
    Slow,
    Usage,
    /// Round 9, lane spend: a reply that says what it spent ("spend $0.40" costs $0.40) and how full the context is.
    Spend,
    SubAgent,
    Serve,
    Echo,
}

fn pick(text: &str) -> Script {
    let t = text.to_lowercase();
    let table: &[(&[&str], Script)] = &[
        (&["given", "memory"], Script::Given),
        (&["offers"], Script::Offers),
        (&["remember"], Script::Offer),
        (&["sub-agent", "subagent"], Script::SubAgent),
        (&["flood"], Script::Flood),
        (&["torrent"], Script::Torrent),
        (&["long"], Script::Long),
        (&["fail"], Script::Fail),
        (&["question"], Script::Question),
        (&["request", "permission"], Script::Request),
        (&["change", "edit"], Script::Change),
        (&["plan"], Script::Plan),
        (&["command"], Script::Command),
        (&["steps"], Script::Steps),
        (&["slow"], Script::Slow),
        (&["spend"], Script::Spend),
        (&["usage"], Script::Usage),
        (&["serve"], Script::Serve),
    ];
    table.iter().find(|(words, _)| words.iter().any(|w| t.contains(w))).map(|(_, s)| *s).unwrap_or(Script::Echo)
}

/// Whether the access level makes the agent ask before this.
fn asks(access: Access, kind: StepKind, risky: bool) -> bool {
    match access {
        Access::Plan => matches!(kind, StepKind::Edit | StepKind::Write | StepKind::Run),
        Access::AcceptEdits => kind == StepKind::Run,
        Access::Auto => kind == StepKind::Run && risky,
        Access::FullAccess => false,
        Access::Unknown => kind != StepKind::Read,
    }
}

/// Sleeps for `ms`, taking any message steered in meanwhile (it says it heard it), or `Err` when stopped.
pub(super) async fn nap(ctx: &RunCtx, sink: &RunSink, ms: u64) -> Result<(), Stopped> {
    if ctx.is_stopped() {
        return Err(Stopped);
    }
    let until = tokio::time::Instant::now() + Duration::from_millis(ms);
    loop {
        tokio::select! {
            _ = tokio::time::sleep_until(until) => return Ok(()),
            _ = ctx.stopped() => return Err(Stopped),
            steer = ctx.next_steer() => {
                let said: String = steer.text.chars().take(300).collect();
                sink.text(&format!("\n\nNoted while working: {said}\n\n"));
                let _ = steer.reply.send(true);
            }
        }
    }
}

pub(super) async fn stream(ctx: &RunCtx, sink: &RunSink, text: &str, pace_ms: u64) -> Result<(), Stopped> {
    let words: Vec<&str> = text.split_inclusive(' ').collect();
    for chunk in words.chunks(3) {
        sink.text(&chunk.concat());
        nap(ctx, sink, pace_ms).await?;
    }
    Ok(())
}

/// Asks when the level says so. `Ok(true)`: go on; `Ok(false)`: denied.
pub(super) async fn gate(ctx: &RunCtx, sink: &RunSink, kind: StepKind, ask: Ask, risky: bool) -> Result<bool, Stopped> {
    // AGENTS-11: the level now, which may have changed since the reply began.
    if !asks(ctx.access_now(), kind, risky) {
        return Ok(true);
    }
    match sink.request(ask).await {
        Asked::Allowed { .. } => Ok(true),
        Asked::Denied { note } => {
            super::fake_cards::denied_with(&ctx.thread_id, note);
            Ok(false)
        }
        Asked::Withdrawn => Err(Stopped),
    }
}

/// A command step with made-up output. Returns its exit code, or `None` when denied.
async fn command(
    ctx: &RunCtx,
    sink: &RunSink,
    cmd: &str,
    lines: &[String],
    pace_ms: u64,
    exit: i32,
) -> Result<Option<i32>, Stopped> {
    let risky = cmd.contains("rm ");
    let cwd = crate::proc::display_path(&ctx.cwd);
    let mut step = Step::new(sink.step_id(), StepKind::Run, now_ms());
    step.command = Some(cmd.to_string());
    step.cwd = Some(cwd.clone());
    let ask = Ask {
        tool: Some(RequestTool::Run),
        command: Some(cmd.to_string()),
        cwd: Some(cwd),
        reason: risky.then(|| "Rebuild from clean to check the fix".into()),
        ..Ask::default()
    };
    if !gate(ctx, sink, StepKind::Run, ask, risky).await? {
        step.state = StepState::Denied;
        step.ms = Some(0);
        sink.step(step);
        return Ok(None);
    }
    // r12-activity: its clock starts once it is allowed: the wait for Allow is not the command's time.
    step.started_at = now_ms();
    sink.step(step.clone());
    for chunk in lines.chunks(if pace_ms == 0 { 500 } else { 1 }) {
        sink.output(&step.id, chunk.to_vec());
        if pace_ms > 0 {
            nap(ctx, sink, pace_ms).await?;
        } else {
            tokio::task::yield_now().await;
            if ctx.is_stopped() {
                return Err(Stopped);
            }
        }
    }
    step.state = if exit == 0 { StepState::Ok } else { StepState::Failed };
    step.exit_code = Some(exit);
    step.ms = Some(now_ms() - step.started_at);
    sink.step(step);
    Ok(Some(exit))
}

async fn simple_step(ctx: &RunCtx, sink: &RunSink, kind: StepKind, f: impl FnOnce(&mut Step)) -> Result<Step, Stopped> {
    let mut s = Step::new(sink.step_id(), kind, now_ms());
    f(&mut s);
    sink.step(s.clone());
    nap(ctx, sink, 40).await?;
    s.state = StepState::Ok;
    s.ms = Some(now_ms() - s.started_at);
    sink.step(s.clone());
    Ok(s)
}

async fn play(ctx: &RunCtx, sink: &RunSink) -> Result<RunOutcome, Stopped> {
    sink.session(&format!("fake-{}", ctx.thread_id));
    if let Some(m) = &ctx.model {
        sink.model(m);
    }
    if let Some(tools) = &ctx.tools {
        // Simulate a vision provider that accepted the image but never replied.
        if ctx.text.starts_with("fixture-silent-image\n") && !ctx.pictures().is_empty() {
            ctx.stopped().await;
            return Err(Stopped);
        }
        // A completed bot turn with no final text (Discord receipt regression).
        if ctx.text.trim() == "fixture-empty-bot-answer" {
            return Ok(RunOutcome::Done);
        }
        bot_calls(ctx, sink, &tools.url, true).await?;
        // r20-lumiask: a bot's agent asks the person with its own question tool, as Claude Code's AskUserQuestion
        // does in a bot's job: `ask-questions` (two on one card) or `ask-one-question`.
        if let Some(r) = super::fake_cards::bot_asks(ctx, sink).await {
            return r;
        }
        if pick(&ctx.text) != Script::Slow {
            return Ok(RunOutcome::Done);
        }
    }
    // R25-WAKE.md: a turn Lumen started to tell it how its helpers stand is answered plainly: the helpers' words in it
    // never pick a script ("failed", "permission") or make calls ("tool:" lines in an answer).
    if ctx.text.contains(crate::wake::MARK) {
        stream(ctx, sink, "I have my helpers' news. This is the **demo agent**. Nothing was run.", 3).await?;
        return Ok(RunOutcome::Done);
    }
    // TOOLS.md, for the tests: `tools-address` says the run's address and waits (a minute at most) to be stopped.
    if ctx.tools.is_none()
        && let Some(url) = &ctx.thread_tools
        && ctx.text.contains("tools-address")
    {
        stream(ctx, sink, &format!("Lumen's tools for this run: <{url}>"), 1).await?;
        for _ in 0..600 {
            nap(ctx, sink, 100).await?;
        }
        return Ok(RunOutcome::Done);
    }
    // TOOLS.md: in a thread, each `tool: <name> <json>` line is one call of Lumen's tools through the run's address.
    if ctx.tools.is_none()
        && let Some(url) = &ctx.thread_tools
        && ctx.text.lines().any(|l| l.trim().starts_with("tool:"))
    {
        bot_calls(ctx, sink, url, false).await?;
        if pick(&ctx.text) != Script::Slow {
            return Ok(RunOutcome::Done);
        }
    }
    // r23-inbox (naming.rs): the request that names a thread is answered with a title made from what she wrote, so
    // tests see a thread named without any real agent: "can u make opus 5.5 say hi" -> "Make opus 5.5 say hi".
    if ctx.text.starts_with(crate::naming::NAME_ASK) {
        let asked = ctx.text.split("The person wrote:\n").nth(1).and_then(|r| r.split("\n\nThe reply began:").next()).unwrap_or("");
        let mut words: Vec<&str> = asked.split_whitespace().collect();
        while matches!(words.first().map(|w| w.to_lowercase()).as_deref(), Some("can" | "u" | "you" | "please" | "hi")) {
            words.remove(0);
        }
        let title = words.into_iter().take(6).collect::<Vec<_>>().join(" ");
        // "namer breaks" in her message: the namer fails, so the title stays.
        if asked.contains("namer breaks") {
            return Ok(RunOutcome::Failed(Failure { message: "the namer broke".into(), exit_code: Some(1), log: None }));
        }
        stream(ctx, sink, &format!("\"{title}.\""), 1).await?;
        return Ok(RunOutcome::Done);
    }
    // Round 9's cards (`fake_cards.rs`): several questions, a plan to approve, failures of each kind.
    if let Some(r) = super::fake_cards::play(ctx, sink).await {
        return r;
    }
    match pick(&ctx.text) {
        Script::Given => {
            // What a Demo agent receives: the memory ahead of the message, as an ACP agent does (MEMORY.md).
            let received = ctx.prompt_text_plain(false, ctx.session.is_none(), false);
            stream(
                ctx,
                sink,
                &format!("This is exactly what I received:\n\n````text\n{received}\n````\n\nThis is the **demo agent**. Nothing was run."),
                2,
            )
            .await?;
        }
        Script::Offer => {
            stream(
                ctx,
                sink,
                "I will keep to that. Nothing was run.\n\nRemember: Run the tests with `npm test -- --run` before you push.\nRemember: The API lives in `src/api`.",
                10,
            )
            .await?;
        }
        Script::Offers => {
            let long =
                format!("Read this before you change the upload code. {}", "The timer must be awaited. ".repeat(90));
            stream(
                ctx,
                sink,
                &format!(
                    "Here are more notes than I may offer.\n\nRemember: {long}\nRemember: استخدم pnpm دائمًا وليس npm في هذا المشروع.\n- **Remember:** リリースブランチは `stable` です。\nRemember:   \nRemember: Use pnpm, never npm.\nRemember: A sixth note that is never kept."
                ),
                2,
            )
            .await?;
        }
        Script::Echo => {
            let said: String = ctx.text.chars().take(300).collect();
            let attached = if ctx.attachments.is_empty() {
                String::new()
            } else {
                let names: Vec<&str> = ctx.attachments.iter().map(|(a, _)| a.name.as_str()).collect();
                format!("\n\nAttached: {}.", names.join(", "))
            };
            stream(
                ctx,
                sink,
                &format!("You said: {said}{attached}\n\nThis is the **demo agent**. Nothing was run."),
                15,
            )
            .await?;
        }
        Script::SubAgent => {
            // A sub-agent, as Claude Code's Task: its own step, and the steps it took under it.
            let mut task = Step::new(sink.step_id(), StepKind::Agent, now_ms());
            task.title = Some("Explore".into());
            task.detail = Some("Find every caller of upload()".into());
            sink.step(task.clone());
            let mut first = true;
            for (kind, path) in [(StepKind::Read, "src/upload.ts"), (StepKind::Search, "")] {
                if !first {
                    nap(ctx, sink, 20).await?;
                }
                first = false;
                let mut s = Step::new(sink.step_id(), kind, now_ms());
                s.parent = Some(task.id.clone());
                if path.is_empty() {
                    s.title = Some("upload(".into());
                    s.detail = Some("2 callers".into());
                } else {
                    s.path = Some(path.into());
                }
                sink.step(s.clone());
                nap(ctx, sink, 20).await?;
                s.state = StepState::Ok;
                s.ms = Some(now_ms() - s.started_at);
                sink.step(s);
            }
            task.state = StepState::Ok;
            task.ms = Some(now_ms() - task.started_at);
            sink.step(task);
            stream(ctx, sink, "A sub-agent found two callers. Nothing was changed.", 10).await?;
        }
        Script::Spend => {
            // "$0.40" in the message is what the reply costs; without one, $0.25. Tokens and the context are made up.
            let usd = ctx
                .text
                .split('$')
                .nth(1)
                .and_then(|r| r.split(|c: char| !(c.is_ascii_digit() || c == '.')).next())
                .and_then(|n| n.parse::<f64>().ok())
                .unwrap_or(0.25);
            sink.context(Some(82_000), Some(200_000));
            sink.spent(Spent {
                input: Some(1_200),
                output: Some(340),
                cache_read: Some(48_000),
                cache_write: Some(2_100),
                cost_usd: Some(usd),
            });
            stream(ctx, sink, &format!("This reply says it cost ${usd:.2}. The demo agent made the number up."), 10).await?;
        }
        Script::Usage => {
            sink.usage(Usage {
                reset_tickets: None,
                agent_id: "fake".into(),
                readable: true,
                windows: vec![
                    UsageWindow {
                        name: UsageWindowName::FiveHours,
                        used_pct: 25.0,
                        resets_at: Some(now_ms() + 3 * 3_600_000),
                        model: None,
                        group: None,
                        group_models: vec![],
                    },
                    UsageWindow { name: UsageWindowName::Week, used_pct: 10.0, resets_at: None, model: None, group: None, group_models: vec![] },
                    UsageWindow {
                        name: UsageWindowName::Week,
                        used_pct: 70.0,
                        resets_at: Some(now_ms() + 50 * 3_600_000),
                        model: Some("opus".into()),
                        group: None,
                        group_models: vec![],
                    },
                ],
                read_at: Some(now_ms()),
                no_limits: false,
            });
            stream(ctx, sink, "Usage reported: 25% of five hours, 10% of the week, 70% of the week for Opus. These numbers are made up.", 10)
                .await?;
        }
        Script::Slow => {
            for i in 0..300 {
                sink.text(&format!("Line {i} of a slow reply.\n"));
                nap(ctx, sink, 100).await?;
            }
        }
        Script::Flood => {
            for i in 0..2_000 {
                sink.text(&format!("Flood piece {i}: the quick brown fox jumps over the lazy dog. "));
                if i % 50 == 0 {
                    tokio::task::yield_now().await;
                    if ctx.is_stopped() {
                        return Err(Stopped);
                    }
                }
            }
            let lines: Vec<String> = (0..20_000).map(|i| format!("output line {i}: ok")).collect();
            command(ctx, sink, "yes ok | head -n 20000", &lines, 0, 0).await?;
            sink.text("\n\nThe flood is over.");
        }
        Script::Torrent => {
            let mut step = Step::new(sink.step_id(), StepKind::Run, now_ms());
            step.command = Some("yes".into());
            sink.step(step.clone());
            let t0 = std::time::Instant::now();
            let mut i = 0u64;
            while t0.elapsed() < std::time::Duration::from_secs(5) {
                for _ in 0..20 {
                    sink.text(&format!("piece {i} "));
                    i += 1;
                }
                sink.output(&step.id, (0..20).map(|k| format!("line {i}.{k}")).collect());
                nap(ctx, sink, 1).await?;
            }
            step.state = StepState::Ok;
            step.exit_code = Some(0);
            step.ms = Some(now_ms() - step.started_at);
            sink.step(step);
            sink.text(&format!("\n\n{i} pieces."));
        }
        Script::Long => {
            let mut chunk = String::new();
            for i in 1..=2_500 {
                match i % 50 {
                    1 => chunk.push_str(&format!("\n## Part {}\n\n", i / 50 + 1)),
                    10 => chunk.push_str("```rust\nfn main() {\n    println!(\"hello\");\n}\n```\n"),
                    _ => chunk.push_str(&format!(
                        "Line {i} of a long reply, with `code`, **bold** words and a [link](https://example.com).\n"
                    )),
                }
                if i % 100 == 0 {
                    sink.text(&std::mem::take(&mut chunk));
                    nap(ctx, sink, 5).await?;
                }
            }
            sink.text(&chunk);
        }
        Script::Plan => {
            let mut plan: Vec<PlanRow> = ["Read the failing test", "Find the race", "Fix it", "Run the tests again"]
                .iter()
                .map(|t| PlanRow { text: t.to_string(), state: PlanState::Todo })
                .collect();
            sink.plan(plan.clone());
            for i in 0..plan.len() {
                plan[i].state = PlanState::Doing;
                sink.plan(plan.clone());
                stream(ctx, sink, &format!("Working on: {}. ", plan[i].text), 10).await?;
                nap(ctx, sink, 150).await?;
                plan[i].state = PlanState::Done;
                sink.plan(plan.clone());
            }
            sink.text("\n\nThe plan is done.");
        }
        Script::Serve => {
            let port = ctx
                .text
                .split(|c: char| !c.is_ascii_digit())
                .find(|w| (2..=5).contains(&w.len()))
                .and_then(|w| w.parse::<u16>().ok())
                .unwrap_or(5173);
            stream(ctx, sink, "Starting the dev server. ", 10).await?;
            let lines: Vec<String> = vec![
                "> app@0.0.0 dev".into(),
                "> vite".into(),
                String::new(),
                "  VITE v6.0.0  ready in 312 ms".into(),
                String::new(),
                format!(
                    "  \u{1b}[32m➜\u{1b}[39m  \u{1b}[1mLocal\u{1b}[22m:   \u{1b}[36mhttp://localhost:\u{1b}[1m{port}\u{1b}[22m/\u{1b}[39m"
                ),
                "  ➜  Network: use --host to expose".into(),
            ];
            command(ctx, sink, "npm run dev", &lines, 20, 0).await?;
            sink.text(&format!("The dev server is running at http://localhost:{port}/."));
        }
        Script::Command => {
            stream(ctx, sink, "Running the tests. ", 10).await?;
            let lines: Vec<String> = (1..=30).map(|i| format!("PASS src/test-{i}.test.ts ({}ms)", 10 + i)).collect();
            command(ctx, sink, "npm test", &lines, 30, 0).await?;
            sink.text("All 30 test files pass.");
        }
        Script::Request => {
            stream(ctx, sink, "I want to rebuild from clean. ", 10).await?;
            let lines: Vec<String> = vec!["> lumen@1.0.0 build".into(), "> vite build".into(), "built in 2.31s".into()];
            match command(ctx, sink, "rm -rf build && npm run build", &lines, 50, 0).await? {
                Some(_) => sink.text("The clean build works."),
                None => match super::fake_cards::take_note(&ctx.thread_id) {
                    Some(n) => sink.text(&format!("I did not run it. You said: {n}")),
                    None => sink.text("I did not run it, as you asked."),
                },
            }
        }
        Script::Question => {
            stream(ctx, sink, "Before I start, one question. ", 10).await?;
            let q = QuestionAsk {
                text: "Which test runner should I use?".into(),
                choices: vec![
                    Choice { id: "vitest".into(), title: "Vitest".into(), detail: Some("Already in the repo".into()) },
                    Choice { id: "jest".into(), title: "Jest".into(), detail: None },
                    Choice { id: "node".into(), title: "Node's own".into(), detail: Some("node --test".into()) },
                ],
                allow_text: true,
                ..QuestionAsk::default()
            };
            match sink.question(q).await {
                Questioned::Answered { choice_title, text, .. } => {
                    let what = [choice_title, text].into_iter().flatten().collect::<Vec<_>>().join(": ");
                    stream(ctx, sink, &format!("Using {what}. Done."), 10).await?;
                }
                Questioned::Skipped => stream(ctx, sink, "You left it to me: Vitest, as the repo has it. Done.", 10).await?,
                Questioned::Withdrawn => return Err(Stopped),
            }
        }
        Script::Change => {
            stream(ctx, sink, "Writing lumen-fake.md. ", 10).await?;
            let path = ctx.cwd.join("lumen-fake.md");
            let existed = path.exists();
            let kind = if existed { StepKind::Edit } else { StepKind::Write };
            let mut step = Step::new(sink.step_id(), kind, now_ms());
            step.path = Some("lumen-fake.md".into());
            let old = std::fs::read_to_string(&path).unwrap_or_default();
            let new = if existed {
                let mut lines: Vec<&str> = old.lines().collect();
                if !lines.is_empty() {
                    lines[0] = "# Lumen fake (changed)";
                }
                format!("{}\nAnother line from the fake agent.\n", lines.join("\n"))
            } else {
                "# Lumen fake\n\nA file the fake agent wrote.\nIt has four lines.\n".to_string()
            };
            let ask = Ask {
                tool: Some(if existed { RequestTool::Edit } else { RequestTool::Write }),
                path: Some("lumen-fake.md".into()),
                // The change itself, as the request shows it (THREAD-07).
                diff: Some(crate::cards::capped(crate::cards::diff_lines(&old, &new, 1, 1))),
                ..Ask::default()
            };
            if !gate(ctx, sink, kind, ask, false).await? {
                step.state = StepState::Denied;
                sink.step(step);
                sink.text("I left the folder as it was.");
                return Ok(RunOutcome::Done);
            }
            sink.step(step.clone());
            let result = std::fs::write(&path, &new);
            step.state = if result.is_ok() { StepState::Ok } else { StepState::Failed };
            step.add = Some(if existed { 2 } else { 4 });
            step.del = Some(if existed { 1 } else { 0 });
            step.ms = Some(now_ms() - step.started_at);
            sink.step(step);
            if let Err(e) = result {
                return Ok(RunOutcome::Failed(Failure {
                    message: format!("{}: {e}", path.display()),
                    exit_code: None,
                    log: None,
                }));
            }
            nap(ctx, sink, 20).await?;
            sink.text("The file is written; see the review.");
        }
        Script::Steps => {
            simple_step(ctx, sink, StepKind::Read, |s| s.path = Some("src/upload.ts".into())).await?;
            simple_step(ctx, sink, StepKind::Search, |s| {
                s.title = Some("upload".into());
                s.detail = Some("3 matches in 2 files".into());
            })
            .await?;
            simple_step(ctx, sink, StepKind::Think, |_| {}).await?;
            simple_step(ctx, sink, StepKind::Fetch, |s| s.detail = Some("https://example.com/docs".into())).await?;
            simple_step(ctx, sink, StepKind::Tool, |s| {
                s.title = Some("mcp__github__get_issue".into());
                s.detail = Some("issue 412".into());
            })
            .await?;
            for (kind, path) in [(StepKind::Write, "notes.md"), (StepKind::Edit, "src/upload.ts")] {
                let tool = if kind == StepKind::Write { RequestTool::Write } else { RequestTool::Edit };
                let ask = Ask { tool: Some(tool), path: Some(path.into()), ..Ask::default() };
                let mut s = Step::new(sink.step_id(), kind, now_ms());
                s.path = Some(path.into());
                if gate(ctx, sink, kind, ask, false).await? {
                    s.state = StepState::Ok;
                    s.add = Some(4);
                    s.del = Some(if kind == StepKind::Edit { 1 } else { 0 });
                    s.ms = Some(12);
                } else {
                    s.state = StepState::Denied;
                }
                sink.step(s);
            }
            command(ctx, sink, "echo ok", &["ok".to_string()], 10, 0).await?;
            stream(ctx, sink, "One step of every kind. Nothing was really changed.", 10).await?;
        }
        Script::Fail => {
            stream(ctx, sink, "Building. ", 10).await?;
            let log: Vec<String> = vec![
                "> lumen@1.0.0 build".into(),
                "> vite build".into(),
                "node:internal/modules/cjs/loader:1228".into(),
                "Error: Cannot find module 'vite'".into(),
            ];
            command(ctx, sink, "npm run build", &log, 20, 1).await?;
            tokio::time::sleep(Duration::from_millis(5)).await;
            return Ok(RunOutcome::Failed(Failure {
                message: "Error: Cannot find module 'vite'".into(),
                exit_code: Some(1),
                log: Some(log),
            }));
        }
    }
    Ok(RunOutcome::Done)
}

/// The tool calls a bot's message asks for: `tool: <name> <json>` lines, or `list_threads` alone.
fn tool_lines(text: &str) -> Vec<(String, serde_json::Value)> {
    let calls: Vec<(String, serde_json::Value)> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("tool:"))
        .map(|rest| {
            let rest = rest.trim();
            let (name, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, "{}"));
            (name.to_string(), serde_json::from_str(args.trim()).unwrap_or(serde_json::json!({})))
        })
        .collect();
    if !calls.is_empty() {
        return calls;
    }
    // A mention names its thread ("(thread_id t-…)"): the bot reads it; otherwise it lists the person's threads.
    let named = text
        .split("thread_id ")
        .nth(1)
        .map(|r| r.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect::<String>());
    match named.filter(|id| !id.is_empty()) {
        Some(id) => vec![("read_thread".into(), serde_json::json!({ "threadId": id }))],
        None => vec![("list_threads".into(), serde_json::json!({}))],
    }
}

/// A bot's job: Lumen's tools called over MCP, as a real agent would, each a tool step; the answers in the reply.
async fn bot_calls(ctx: &RunCtx, sink: &RunSink, url: &str, bot: bool) -> Result<(), Stopped> {
    use serde_json::json;
    let init = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "lumen-demo", "version": "1"}}});
    let _ = crate::bots::mcp_post(url, &init).await;
    let mut said = String::new();
    // A thread's reply ends with what each call came to, for the tests (`tests/tools_table.rs`).
    let mut came = Vec::new();
    // r19-spawn, for the tests: "$helper" in a call's arguments is the helper the last spawn_agent started.
    let mut helper = String::new();
    for (i, (name, args)) in tool_lines(&ctx.text).into_iter().enumerate() {
        if ctx.is_stopped() {
            return Err(Stopped);
        }
        let args: serde_json::Value = serde_json::from_str(&args.to_string().replace("$helper", &helper)).unwrap_or(args);
        let mut step = Step::new(sink.step_id(), StepKind::Tool, now_ms());
        step.title = Some(format!("mcp__lumen__{name}"));
        sink.step(step.clone());
        let call =
            json!({"jsonrpc": "2.0", "id": i + 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
        let (text, failed, refused) = match crate::bots::mcp_post(url, &call).await {
            Ok(r) => (
                r["result"]["content"]
                    .as_array()
                    .and_then(|c| c.iter().find_map(|x| x["text"].as_str()))
                    .unwrap_or("")
                    .to_string(),
                r["result"]["isError"] == true || r.get("error").is_some(),
                r["result"]["_meta"]["lumen"]["refused"].as_str().map(str::to_string),
            ),
            Err(e) => (format!("Lumen's tools did not answer: {e}"), true, None),
        };
        if let Some(id) = text.strip_prefix("Started helper ").and_then(|r| r.split_whitespace().next()) {
            helper = id.trim_end_matches(';').to_string();
        }
        // r22-reach, for the tests: an agent started on another computer is "$helper" too.
        if let Some(id) = text.split(", as thread ").nth(1).and_then(|r| r.split(';').next()) {
            helper = id.trim().to_string();
        }
        came.push(serde_json::json!({"name": name, "ok": !failed, "refused": refused}));
        step.state = if failed { StepState::Failed } else { StepState::Ok };
        step.detail = text.lines().next().map(|l| l.chars().take(200).collect());
        step.ms = Some(now_ms() - step.started_at);
        sink.step(step);
        let shown: String = text.chars().take(2_000).collect(); // r24: list_computers now carries each agent's models and levels
        said.push_str(&format!("**{name}**{}: {shown}\n\n", if failed { " (refused)" } else { "" }));
    }
    if bot {
        return stream(ctx, sink, &format!("{said}This is the **demo agent** as a bot."), 2).await;
    }
    let came = serde_json::Value::Array(came);
    stream(ctx, sink, &format!("{said}This is the **demo agent** with Lumen's tools.\n\n```lumen-tools\n{came}\n```"), 2).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_are_picked_by_word() {
        assert_eq!(pick("please FLOOD me"), Script::Flood);
        assert_eq!(pick("ask a question"), Script::Question);
        assert_eq!(pick("needs permission"), Script::Request);
        assert_eq!(pick("run a sub-agent"), Script::SubAgent);
        assert_eq!(pick("hello"), Script::Echo);
    }

    #[test]
    fn levels_ask_as_lumen_does() {
        assert!(asks(Access::Plan, StepKind::Edit, false));
        assert!(!asks(Access::AcceptEdits, StepKind::Edit, false));
        assert!(asks(Access::AcceptEdits, StepKind::Run, false));
        assert!(!asks(Access::Auto, StepKind::Run, false));
        assert!(asks(Access::Auto, StepKind::Run, true));
        assert!(!asks(Access::FullAccess, StepKind::Run, true));
    }
}
