//! Spend and budgets (PROTOCOL-2.md, round 9 lane spend) through the client: the ledger counts each reply once, by
//! thread, project, agent, model and day; a thread's own figures and the estimate; how full the context is; the
//! budgets' warnings, the refusal of new turns at a spent budget and a queued message held with a notice; all kept
//! across a restart. Claude Code's and Codex's figures are read from stand-ins of their output. Only the fake agent
//! and stand-ins are started.

mod common;

use common::*;
use lumen_client::Error;
use lumen_proto::*;
use serde_json::{Value, json};

async fn report(c: &lumen_client::Client) -> SpendReport {
    c.call::<SpendGet>(Empty {}).await.unwrap()
}

async fn thread(c: &lumen_client::Client, id: &str) -> ThreadSpend {
    c.call::<SpendThread>(ThreadIdParams { thread_id: id.into() }).await.unwrap()
}

async fn budget(c: &lumen_client::Client, project: Option<&str>, usd: f64) -> Result<SpendBudgetsReply, Error> {
    c.call::<SpendBudget>(SpendBudgetParams { project_id: project.map(Into::into), usd, unit: None, tokens: None }).await
}

/// r11-more: a budget in tokens.
async fn token_budget(c: &lumen_client::Client, project: Option<&str>, tokens: Option<u64>) -> Result<SpendBudgetsReply, Error> {
    c.call::<SpendBudget>(SpendBudgetParams {
        project_id: project.map(Into::into),
        usd: 0.0,
        unit: Some(BudgetUnit::Tokens),
        tokens,
    })
    .await
}

async fn project(h: &Harness, c: &lumen_client::Client, name: &str) -> Project {
    let repo = h.repo(name);
    c.call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None }).await.unwrap().project
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_ledger_counts_each_reply_once_and_keeps_it() {
    let mut h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_SPEND), "the engine names spend");
    let r0 = report(&c).await;
    assert_eq!(r0.month, SpendSum::default());
    assert!(r0.start <= r0.now && r0.now < r0.end && r0.end - r0.start >= 27 * 86_400_000);
    assert!(!r0.days.is_empty() && r0.days[0].day == r0.start, "the days start on the first");
    assert!(r0.forecast.is_none() && r0.budgets.is_empty());

    let p = project(&h, &c, "work").await;
    let a = c.create_thread(create(Some(&p.id), Access::FullAccess, "spend $0.40")).await.unwrap();
    c.open_thread(&a).await.unwrap();
    let evs = ev.until_idle(&a).await;
    assert!(
        evs.iter().any(|e| matches!(e, Event::Spend(s) if s.thread_id.as_deref() == Some(a.as_str()))),
        "devices are told"
    );
    let entry = last_agent_entry(&evs).unwrap();
    assert_eq!(entry.spent.as_ref().and_then(|s| s.cost_usd), Some(0.4));
    // The context, with the thread's shell.
    let shell = shells(&evs, &a).last().cloned().cloned().unwrap();
    assert_eq!(shell.context, Some(ContextFill { used: 82_000, size: 200_000 }));

    c.send(&a, "spend $0.60").await.unwrap();
    ev.until_run_ends(&a).await;
    // A thread with no project, and a reply that says nothing of what it spent (not counted).
    let b = c.create_thread(create(None, Access::FullAccess, "spend $1.00")).await.unwrap();
    c.open_thread(&b).await.unwrap();
    ev.until_idle(&b).await;
    let quiet = c.create_thread(create(None, Access::FullAccess, "hello")).await.unwrap();
    c.open_thread(&quiet).await.unwrap();
    ev.until_idle(&quiet).await;

    let r = report(&c).await;
    assert!(near(r.month.usd, 2.0), "{:?}", r.month);
    assert_eq!((r.month.replies, r.month.priced), (3, 3));
    assert_eq!(r.month.input, 3 * 1_200);
    assert_eq!((r.month.cache_read, r.month.cache_write), (3 * 48_000, 3 * 2_100));
    assert_eq!(r.today, r.month);
    assert!(near(r.days.last().unwrap().sum.usd, 2.0), "today is the last day");
    let keys = |rows: &[SpendRow]| {
        rows.iter().map(|x| (x.key.clone(), (x.sum.usd * 100.0).round() as i64)).collect::<Vec<_>>()
    };
    // Costliest first; a tie in dollars goes to the one with more tokens.
    assert_eq!(keys(&r.projects), vec![(p.id.clone(), 100), (String::new(), 100)]);
    assert_eq!(keys(&r.agents), vec![("fake".to_string(), 200)]);
    assert_eq!(keys(&r.threads), vec![(a.clone(), 100), (b.clone(), 100)]);

    // The thread's own: whole life, today, the month, and about what its next reply costs (two replies: the median).
    let t = thread(&c, &a).await;
    assert!(near(t.all.usd, 1.0) && near(t.month.usd, 1.0) && near(t.today.usd, 1.0));
    assert_eq!(t.all.replies, 2);
    let est = t.estimate.unwrap();
    assert_eq!((est.samples, est.from), (2, SpendFrom::Thread));
    assert!(near(est.usd, 0.5), "{est:?}");
    assert!(t.first.is_some());
    let none = thread(&c, &quiet).await;
    assert_eq!((none.all.replies, none.estimate.clone()), (0, None));
    assert!(matches!(
        c.call::<SpendThread>(ThreadIdParams { thread_id: "t-nope".into() }).await,
        Err(Error::Api { code: ErrorCode::NotFound, .. })
    ));

    // Kept across a restart: the same figures, each reply still counted once.
    drop(c);
    h.shutdown().await;
    h.running = Some(engine_at(&h.home()).await);
    let (c, _s, _ev) = h.client().await;
    let again = report(&c).await;
    assert_eq!((again.month.replies, again.projects.len()), (3, 2));
    assert!(near(again.month.usd, 2.0));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn budgets_warn_then_stop_new_turns_in_words() {
    let mut h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let p = project(&h, &c, "work").await;
    // Not a budget: negative, not a number's worth, a project not there.
    assert!(matches!(budget(&c, None, -1.0).await, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    assert!(matches!(budget(&c, None, 2e6).await, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    assert!(matches!(budget(&c, Some("p-nope"), 5.0).await, Err(Error::Api { code: ErrorCode::NotFound, .. })));
    let b = budget(&c, None, 1.0).await.unwrap().budgets;
    assert_eq!(b.len(), 1);
    assert_eq!((b[0].project_id.clone(), b[0].usd, b[0].level), (None, 1.0, BudgetLevel::Ok));
    budget(&c, Some(&p.id), 10.0).await.unwrap();

    // $0.85 of $1: past 80%, said once.
    let a = c.create_thread(create(Some(&p.id), Access::FullAccess, "spend $0.85")).await.unwrap();
    c.open_thread(&a).await.unwrap();
    let evs = ev.until_idle(&a).await;
    let crossed: Vec<SpendCrossed> =
        evs.iter().filter_map(|e| if let Event::Spend(s) = e { s.crossed.clone() } else { None }).collect();
    assert_eq!(crossed.len(), 1, "{crossed:?}");
    assert_eq!((crossed[0].project_id.clone(), crossed[0].level), (None, BudgetLevel::Warn));

    // A message sent while it works waits; the reply takes the budget past its limit; the message is then held at
    // the head of the queue with a notice in words, and nothing starts.
    c.send(&a, "spend $0.30 now").await.unwrap();
    let queued = c.send(&a, "the next one").await.unwrap();
    assert!(queued, "queued while it works");
    let evs = ev
        .until(|e| matches!(e, Event::Entry(x) if matches!(&x.entry, Entry::Notice(n) if n.notice == Notice::BudgetStopped)))
        .await;
    let Some(Event::Entry(EntryEvent { entry: Entry::Notice(n), .. })) = evs.last() else { unreachable!() };
    let words = n.detail.clone().unwrap();
    assert!(words.contains("monthly budget for all agents") && words.contains("Raise it"), "{words}");
    assert!(words.contains("$1.15") && words.contains("$1.00"), "{words}");
    let over: Vec<SpendCrossed> =
        evs.iter().filter_map(|e| if let Event::Spend(s) = e { s.crossed.clone() } else { None }).collect();
    assert_eq!(over.iter().map(|c| c.level).collect::<Vec<_>>(), vec![BudgetLevel::Over], "the limit, said once");
    let d = c.open_thread(&a).await.unwrap();
    assert_eq!(d.queue.len(), 1, "the message waits");
    assert_eq!(d.queue[0].text, "the next one");
    assert_eq!(d.shell.run, RunState::Idle);

    // A new message, a new thread and a retry are refused in the same words; the report says it is over.
    for e in [
        c.send(&a, "go on").await.map(|_| ()),
        c.create_thread(create(Some(&p.id), Access::FullAccess, "hello")).await.map(|_| ()),
        c.call::<ThreadRetry>(IdParams { id: a.clone() }).await.map(|_| ()),
    ] {
        match e {
            Err(Error::Api { code: ErrorCode::Conflict, message }) => {
                assert!(message.starts_with("Not started"), "{message}")
            }
            other => panic!("refused, not {other:?}"),
        }
    }
    let r = report(&c).await;
    assert_eq!(r.budgets.iter().map(|b| b.level).collect::<Vec<_>>(), vec![BudgetLevel::Over, BudgetLevel::Ok]);
    // The thread says why, before anything is sent (the line over its message box).
    assert!(thread(&c, &a).await.stop.is_some_and(|w| w.starts_with("Not started")));

    // Raised: turns go again, and the held message goes with Send now.
    budget(&c, None, 5.0).await.unwrap();
    assert_eq!(thread(&c, &a).await.stop, None);
    let qid = d.queue[0].id.clone();
    ev.drain();
    c.call::<ThreadSendNow>(ThreadSendNowParams { id: a.clone(), queued_id: qid, ..Default::default() }).await.unwrap();
    ev.until_run_ends(&a).await;
    // A project's budget names the project.
    budget(&c, Some(&p.id), 1.0).await.unwrap();
    match c.send(&a, "more").await {
        Err(Error::Api { code: ErrorCode::Conflict, message }) => {
            assert!(message.contains("work's monthly budget"), "{message}")
        }
        other => panic!("refused, not {other:?}"),
    }
    // Removed: gone from the report; a thread without the project is not held by it.
    budget(&c, Some(&p.id), 0.0).await.unwrap();
    budget(&c, None, 0.0).await.unwrap();
    assert!(report(&c).await.budgets.is_empty());
    budget(&c, None, 3.0).await.unwrap();

    // Kept across a restart, and warnings already given are not given again.
    drop(c);
    h.shutdown().await;
    h.running = Some(engine_at(&h.home()).await);
    let (c, _s, _ev) = h.client().await;
    let r = report(&c).await;
    assert_eq!(r.budgets.len(), 1);
    assert!(near(r.budgets[0].usd, 3.0));
}

/// r11-more: budgets in tokens, for a plan not paid by the dollar. One budget for what it covers (setting it in tokens
/// takes the dollars' away), counted from every token the replies said (the fake agent's "spend" reply says 51,640),
/// warning at 80% and stopping new turns at its limit in words that say tokens; a dollar budget is as it was, on the
/// wire too (no unit), and both are kept across a restart.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn budgets_in_tokens_warn_and_stop_as_dollars_do() {
    let mut h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let p = project(&h, &c, "work").await;
    let other = project(&h, &c, "side").await;
    // Not a budget in tokens: none given, more than the most.
    assert!(matches!(token_budget(&c, None, None).await, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    assert!(matches!(
        token_budget(&c, None, Some(SPEND_BUDGET_MOST_TOKENS + 1)).await,
        Err(Error::Api { code: ErrorCode::BadRequest, .. })
    ));
    // Dollars first, then tokens in their place.
    budget(&c, None, 5.0).await.unwrap();
    let b = token_budget(&c, None, Some(60_000)).await.unwrap().budgets;
    assert_eq!(b.len(), 1, "{b:?}");
    assert_eq!((b[0].unit, b[0].tokens, b[0].spent_tokens, b[0].usd), (Some(BudgetUnit::Tokens), Some(60_000), Some(0), 0.0));
    // A project's in dollars beside it, untouched; the wire of a budget in dollars carries no unit, as before.
    budget(&c, Some(&other.id), 2.0).await.unwrap();
    let wire = serde_json::to_value(&report(&c).await.budgets).unwrap();
    assert_eq!(wire[0]["unit"], "tokens");
    assert_eq!(wire[1].get("unit"), None, "{wire}");
    assert_eq!(wire[1]["usd"], 2.0);

    // 51,640 of 60,000: past 80%, said once, in tokens.
    let a = c.create_thread(create(Some(&p.id), Access::FullAccess, "spend $0.01")).await.unwrap();
    c.open_thread(&a).await.unwrap();
    let evs = ev.until_idle(&a).await;
    let crossed: Vec<SpendCrossed> =
        evs.iter().filter_map(|e| if let Event::Spend(s) = e { s.crossed.clone() } else { None }).collect();
    assert_eq!(crossed.len(), 1, "{crossed:?}");
    assert_eq!(
        (crossed[0].level, crossed[0].unit, crossed[0].tokens, crossed[0].spent_tokens),
        (BudgetLevel::Warn, Some(BudgetUnit::Tokens), Some(60_000), Some(51_640))
    );
    // A second reply takes it past: new turns stop, in words that say tokens.
    c.send(&a, "spend $0.01 again").await.unwrap();
    let evs = ev.until_run_ends(&a).await;
    let over: Vec<BudgetLevel> =
        evs.iter().filter_map(|e| if let Event::Spend(s) = e { s.crossed.as_ref().map(|x| x.level) } else { None }).collect();
    assert_eq!(over, vec![BudgetLevel::Over]);
    match c.send(&a, "go on").await {
        Err(Error::Api { code: ErrorCode::Conflict, message }) => {
            assert!(message.contains("103,280 tokens") && message.contains("(60,000 tokens)"), "{message}");
            assert!(message.contains("monthly budget for all agents"), "{message}");
        }
        other => panic!("refused, not {other:?}"),
    }
    assert!(thread(&c, &a).await.stop.is_some_and(|w| w.contains("tokens")));
    // Raised in tokens: turns go again. A project's in tokens names the project.
    token_budget(&c, None, Some(10_000_000)).await.unwrap();
    assert_eq!(thread(&c, &a).await.stop, None);
    token_budget(&c, Some(&p.id), Some(100_000)).await.unwrap();
    match c.send(&a, "more").await {
        Err(Error::Api { code: ErrorCode::Conflict, message }) => {
            assert!(message.contains("work's monthly budget") && message.contains("tokens"), "{message}")
        }
        other => panic!("refused, not {other:?}"),
    }
    // 0 takes it away; dollars put in its place take the tokens' away.
    token_budget(&c, Some(&p.id), Some(0)).await.unwrap();
    assert_eq!(thread(&c, &a).await.stop, None);
    token_budget(&c, Some(&other.id), Some(1_000)).await.unwrap();
    let r = report(&c).await;
    assert_eq!(r.budgets.len(), 2, "{:?}", r.budgets);
    assert_eq!(r.budgets[1].unit, Some(BudgetUnit::Tokens), "the side project's dollars gave way to tokens");

    // Kept across a restart.
    drop(c);
    h.shutdown().await;
    h.running = Some(engine_at(&h.home()).await);
    let (c, _s, _ev) = h.client().await;
    let r = report(&c).await;
    assert_eq!(r.budgets.iter().map(|b| (b.unit, b.tokens)).collect::<Vec<_>>(), vec![
        (Some(BudgetUnit::Tokens), Some(10_000_000)),
        (Some(BudgetUnit::Tokens), Some(1_000)),
    ]);
}

// ------------------------------------------------------------------------------------------------------------------
// Claude Code and Codex, from stand-ins of their output

const S: &str = "sess-spend";

fn claude_run(total: f64, input: u64) -> Value {
    json!([
        {"out": {"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5","tools":[]}},
        {"expect": "\"subtype\":\"initialize\""},
        {"expect": "\"type\":\"user\""},
        {"out": {"type":"assistant","session_id":S,"parent_tool_use_id":null,"message":{"role":"assistant","model":"claude-opus-5-5",
            "content":[{"type":"text","text":"Done."}],
            "usage":{"input_tokens":input,"cache_creation_input_tokens":2000,"cache_read_input_tokens":40000,"output_tokens":120}}}},
        {"out": {"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"Done.","total_cost_usd":total,
            "usage":{"input_tokens":input,"output_tokens":120,"cache_read_input_tokens":40000,"cache_creation_input_tokens":2000},
            "modelUsage":{"claude-opus-5-5":{"contextWindow":200000}}}},
        {"waitEof": true}
    ])
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_reports_the_active_sessions_compaction_threshold() {
    let tmp = TempDir::new("spend-claude-context");
    let s = StandIn::new(tmp.path(), &["claude"]);
    let mut run = claude_run(0.25, 10);
    run.as_array_mut().unwrap().splice(3..3, [
        json!({"out":{"type":"control_response","response":{"request_id":"lumen-1","subtype":"success","response":{}}}}),
        json!({"expect":"get_context_usage"}),
        json!({"out":{"type":"control_response","response":{"request_id":"lumen-context","subtype":"success",
            "response":{"rawMaxTokens":200000,"autoCompactThreshold":163257,"isAutoCompactEnabled":true}}}}),
    ]);
    s.script("claude", json!({"runs":[run, claude_run(0.6, 12)]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _, mut ev) = h.client_for("claude").await;
    let mut p = create(None, Access::FullAccess, "first");
    p.agent_id = "claude".into();
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let shell = shells(&evs, &tid).last().cloned().cloned().unwrap();
    assert_eq!(shell.compact_window, Some(163257));
    assert_eq!(shell.context, Some(ContextFill { used: 42_010, size: 200_000 }));
    c.send(&tid, "second").await.unwrap();
    let evs = ev.until_run_ends(&tid).await;
    assert_eq!(shells(&evs, &tid).last().unwrap().compact_window, None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_codes_replies_cost_what_they_added_to_the_session() {
    let tmp = TempDir::new("spend-claude");
    let s = StandIn::new(tmp.path(), &["claude"]);
    s.script("claude", json!({"version": "2.1.40", "runs": [claude_run(0.25, 10), claude_run(0.6, 12)]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut p = create(None, Access::FullAccess, "first");
    p.agent_id = "claude".into();
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(
        a.spent.as_deref(),
        Some(&Spent {
            input: Some(10),
            output: Some(120),
            cache_read: Some(40_000),
            cache_write: Some(2_000),
            cost_usd: Some(0.25)
        })
    );
    let shell = shells(&evs, &tid).last().cloned().cloned().unwrap();
    assert_eq!(shell.context, Some(ContextFill { used: 42_010, size: 200_000 }));

    // The same session, resumed: Claude Code's 0.60 is the session's so far, so this reply cost 0.35.
    c.send(&tid, "second").await.unwrap();
    let evs = ev.until_run_ends(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    let cost = a.spent.as_ref().and_then(|s| s.cost_usd).unwrap();
    assert!(near(cost, 0.35), "{cost}");
    let r = report(&c).await;
    assert!(near(r.month.usd, 0.6));
    assert_eq!(r.models.first().map(|m| m.key.as_str()), Some("claude-opus-5-5"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn codex_replies_count_tokens_and_never_a_price() {
    let tmp = TempDir::new("spend-codex");
    let s = StandIn::new(tmp.path(), &["codex"]);
    let note = |method: &str, mut p: Value| {
        p["threadId"] = json!("thr_1");
        p["turnId"] = json!("turn_1");
        json!({"out": {"method": method, "params": p}})
    };
    let usage = |i: u64, cached: u64, o: u64| {
        note(
            "thread/tokenUsage/updated",
            json!({"tokenUsage": {"last": {"inputTokens": i, "cachedInputTokens": cached, "outputTokens": o, "totalTokens": i + o},
                                  "total": {"inputTokens": i, "outputTokens": o}, "modelContextWindow": 258400}}),
        )
    };
    let run = json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}},
        {"expect": "\"method\":\"initialized\""},
        {"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}},
        {"expect": "\"method\":\"turn/start\"", "reply": {"turn": {"id": "turn_1"}}},
        usage(1000, 800, 50),
        usage(1500, 1200, 70),
        note("item/completed", json!({"item": {"id": "m1", "type": "agentMessage", "text": "Done."}})),
        note("turn/completed", json!({"turn": {"id": "turn_1", "status": "completed"}})),
        {"waitEof": true}
    ]);
    s.script("codex", json!({"version": "codex-cli 0.98.0", "runs": [run]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let mut p = create(None, Access::FullAccess, "go");
    p.agent_id = "codex".into();
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(
        a.spent.as_deref(),
        Some(&Spent {
            input: Some(500),
            output: Some(120),
            cache_read: Some(2_000),
            cache_write: None,
            cost_usd: None
        })
    );
    let shell = shells(&evs, &tid).last().cloned().cloned().unwrap();
    assert_eq!(shell.context, Some(ContextFill { used: 1_570, size: 258_400 }));
    let r = report(&c).await;
    assert_eq!((r.month.replies, r.month.priced), (1, 0), "tokens only");
    assert_eq!(r.month.usd, 0.0);
    assert!(r.forecast.is_none());
}

/// r12-settings: the last 24 hours, 30 days and 90 days, counted back from now, and the last 30 days by project and by
/// agent for their graphs. Replies counted long ago are in the ledger (it keeps every one), put there as the engine
/// writes them while it is stopped; one older than 90 days is in none of them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_last_24_hours_30_and_90_days_and_each_day_by_project_and_agent() {
    let mut h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let p = project(&h, &c, "work").await;
    let a = c.create_thread(create(Some(&p.id), Access::FullAccess, "spend $0.40")).await.unwrap();
    c.open_thread(&a).await.unwrap();
    ev.until_idle(&a).await;
    let now = report(&c).await.now;
    drop(c);
    h.shutdown().await;
    const DAY: i64 = 86_400_000;
    let db = rusqlite::Connection::open(h.home().join("lumen-next.db")).unwrap();
    for (id, ago, agent, usd, tokens) in [
        ("old-1", 2 * DAY, "codex", None, 5_000u64),
        ("old-2", 10 * DAY, "fake", Some(1.5), 100),
        ("old-3", 40 * DAY, "fake", Some(2.0), 100),
        ("old-4", 100 * DAY, "fake", Some(9.0), 100),
    ] {
        let mut rec = json!({"id": id, "thread": a, "project": p.id, "agent": agent, "at": now - ago, "i": tokens});
        if let Some(u) = usd {
            rec["usd"] = json!(u);
        }
        db.execute("INSERT INTO spend(id, at, json) VALUES(?1, ?2, ?3)", rusqlite::params![id, now - ago, rec.to_string()]).unwrap();
    }
    drop(db);
    h.running = Some(engine_at(&h.home()).await);
    let (c, _s, _ev) = h.client().await;
    let r = report(&c).await;
    let recent = r.recent.expect("the last days");
    assert!(near(recent.day.usd, 0.4) && recent.day.replies == 1, "{:?}", recent.day);
    assert!(near(recent.days30.usd, 1.9) && recent.days30.replies == 3, "{:?}", recent.days30);
    assert!(near(recent.days90.usd, 3.9) && recent.days90.replies == 4, "{:?}", recent.days90);
    let trend = r.trend.expect("the graphs' days");
    assert_eq!(trend.days as usize, SPEND_TREND_DAYS);
    assert!(trend.start <= now && now - trend.start < SPEND_TREND_DAYS as i64 * DAY + DAY);
    for s in trend.projects.iter().chain(&trend.agents) {
        assert_eq!((s.usd.len(), s.tokens.len()), (SPEND_TREND_DAYS, SPEND_TREND_DAYS), "{}", s.key);
    }
    let fake = trend.agents.iter().find(|s| s.key == "fake").unwrap();
    assert!(near(*fake.usd.last().unwrap(), 0.4), "today is the last day: {:?}", fake.usd);
    assert!(near(fake.usd.iter().sum::<f64>(), 1.9), "40 days ago is not in the graph: {:?}", fake.usd);
    let codex = trend.agents.iter().find(|s| s.key == "codex").unwrap();
    assert_eq!(codex.tokens.iter().sum::<u64>(), 5_000);
    assert_eq!(trend.projects.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), vec![p.id.as_str()]);
    // r13-bots: the last 90 calendar days by agent for This month's chart, today last, with each day's replies; 100
    // days ago is not in it.
    let daily = r.daily.expect("the 90 days");
    assert_eq!((daily.days as usize, daily.replies.len()), (SPEND_DAILY_DAYS, SPEND_DAILY_DAYS));
    assert!(daily.start <= now && now - daily.start < SPEND_DAILY_DAYS as i64 * DAY + DAY);
    let fake = daily.agents.iter().find(|s| s.key == "fake").unwrap();
    assert_eq!(fake.usd.len(), SPEND_DAILY_DAYS);
    assert!(near(*fake.usd.last().unwrap(), 0.4), "today is the last day: {:?}", fake.usd);
    assert!(near(fake.usd.iter().sum::<f64>(), 3.9), "40 days ago is in it, 100 days ago is not: {:?}", fake.usd);
    assert_eq!(daily.replies.iter().sum::<u32>(), 4);
    assert_eq!(*daily.replies.last().unwrap(), 1);
}
