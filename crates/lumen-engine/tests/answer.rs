//! Round 16, lane answer (docs/TURNS.md, "An answer carries the work on"): every way a question reaches the person,
//! answered, carries the work on, and what the agent does with her answer shows after it. Against the Demo agent, a
//! Claude Code and a Codex stand-in, and Lumen's own `ask_user` over its MCP address. No real agent and no outside
//! service is ever reached.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;

const S: &str = "sess-answer";

fn c_init() -> Value {
    json!({"out": {"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5","tools":["Bash"]}})
}
fn c_waits() -> [Value; 2] {
    [json!({"expect": "\"subtype\":\"initialize\""}), json!({"expect": "\"type\":\"user\""})]
}
fn c_text(t: &str) -> [Value; 2] {
    [
        json!({"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}}),
        json!({"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":t}}}}),
    ]
}
fn c_result() -> Value {
    json!({"out": {"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done"}})
}
fn c_ask(id: &str) -> Value {
    json!({"out": {"type":"control_request","request_id":id,"request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion",
        "input":{"questions":[{"question":"Which parts?","header":"Parts","multiSelect":true,
        "options":[{"label":"Timing & engine designs"},{"label":"Config design"},{"label":"DSP + test thresholds"}]}]}}}})
}

/// The thread's entries as the engine keeps them, in order.
async fn entries(c: &lumen_client::Client, tid: &str) -> Vec<Entry> {
    c.open_thread(tid).await.unwrap().entries
}

/// Each entry as one short line: `you: …`, `agent(done, goes on): …`.
fn lines(es: &[Entry]) -> Vec<String> {
    es.iter()
        .filter_map(|e| match e {
            Entry::User(u) => Some(format!("you: {}", u.text)),
            Entry::Agent(a) => Some(format!(
                "agent({}{}): {}",
                a.state.as_str(),
                if a.goes_on { ", goes on" } else { "" },
                a.text.trim()
            )),
            Entry::Notice(_) => None,
            _ => None,
        })
        .collect()
}

/// The agent's words `w` reached every device: as more text of its reply, or in a part of it whole (a part that goes
/// on below her words comes whole, with what the agent wrote after them).
fn noted(e: &Event, tid: &str, w: &str) -> bool {
    match e {
        Event::EntryText(t) => t.thread_id == tid && t.append.contains(w),
        Event::Entry(EntryEvent { thread_id, entry: Entry::Agent(a) }) => thread_id == tid && a.text.contains(w),
        _ => false,
    }
}

fn agents(es: &[Entry]) -> Vec<&AgentEntry> {
    es.iter().filter_map(|e| if let Entry::Agent(a) = e { Some(a) } else { None }).collect()
}

/// Path 1, the Demo agent's own question (the way every agent's question card is answered): her answer, then the
/// reply that goes on with it, below it, never above it out of sight.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_reply_goes_on_below_her_answer() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::AcceptEdits, "ask a question")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Question(q) = ev.until_pending(&tid).await else { panic!("a question") };
    c.answer(PendingAnswerParams { id: q.id, choice_id: Some("vitest".into()), ..Default::default() }).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    // Every device heard the part end, her words, and the part that goes on, in that order.
    let order: Vec<String> = evs
        .iter()
        .filter_map(|e| match e {
            Event::Entry(EntryEvent { entry: Entry::User(u), .. }) => Some(format!("you: {}", u.text)),
            Event::Entry(EntryEvent { entry: Entry::Agent(a), .. }) if a.goes_on => Some("part ends".into()),
            _ => None,
        })
        .collect();
    assert_eq!(order, vec!["part ends", "you: Vitest"]);
    let es = entries(&c, &tid).await;
    assert_eq!(
        lines(&es),
        vec![
            "you: ask a question",
            "agent(done, goes on): Before I start, one question.",
            "you: Vitest",
            "agent(done): Using Vitest. Done.",
        ]
    );
    let a = agents(&es);
    // The reply's use and its time are the last part's; the first part's time is its own.
    assert!(a[0].spent.is_none() && a[0].worked_ms.is_some() && a[1].worked_ms.is_some());
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    let shell = snap.threads.iter().find(|t| t.id == tid).unwrap();
    assert_eq!((shell.run, shell.attention.kind), (RunState::Idle, AttentionKind::Finished));
}

/// Path 2, Claude Code's AskUserQuestion (a `can_use_tool` request answered on its input): asked before it said a
/// word, her choices go back as the tool's answer, the part that asked shows the question, and its next words come
/// after her answer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_codes_question_goes_back_into_its_turn() {
    let tmp = TempDir::new("answer-claude");
    let s = StandIn::new(tmp.path(), &["claude"]);
    let [a, b] = c_waits();
    let [t0, t1] = c_text("Writing the three designs now.");
    let run = json!([c_init(), a, b, c_ask("ask-1"), {"expect": "ask-1"}, t0, t1, c_result(), {"waitEof": true}]);
    s.script("claude", json!({"version": "2.1.40 (Claude Code)", "runs": [run]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut p = create(None, Access::AcceptEdits, "which parts?");
    p.agent_id = "claude".into();
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Question(q) = ev.until_pending(&tid).await else { panic!("a question") };
    let all = QuestionAnswer { choice_ids: vec!["c0".into(), "c1".into(), "c2".into()], text: None };
    c.answer(PendingAnswerParams { id: q.id, answers: Some(vec![all]), ..Default::default() }).await.unwrap();
    ev.until_idle(&tid).await;
    let sent = s.stdin("claude").into_iter().find(|m| m["type"] == "control_response").expect("answered");
    assert_eq!(sent["response"]["response"]["behavior"], "allow");
    assert_eq!(
        sent["response"]["response"]["updatedInput"]["answers"]["Which parts?"],
        "Timing & engine designs, Config design, DSP + test thresholds"
    );
    let es = entries(&c, &tid).await;
    assert_eq!(
        lines(&es),
        vec![
            "you: which parts?",
            "agent(done, goes on): ",
            "you: Timing & engine designs, Config design, DSP + test thresholds",
            "agent(done): Writing the three designs now.",
        ]
    );
    let first = agents(&es)[0];
    assert_eq!(first.steps.len(), 1, "the part that only asked shows what it asked");
    assert_eq!(first.steps[0].detail.as_deref(), Some("Which parts?"));
    assert_eq!(first.steps[0].answer.as_deref(), Some("Timing & engine designs, Config design, DSP + test thresholds"));
}

/// Path 3, Codex's `item/tool/requestUserInput`: the answer goes back on its own request, and what Codex says next
/// comes after her answer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn codexs_question_goes_back_into_its_turn() {
    let tmp = TempDir::new("answer-codex");
    let s = StandIn::new(tmp.path(), &["codex"]);
    let note = |method: &str, mut p: Value| {
        p["threadId"] = json!("thr_1");
        p["turnId"] = json!("turn_1");
        json!({"out": {"method": method, "params": p}})
    };
    let run = json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}},
        {"expect": "\"method\":\"initialized\""},
        {"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}},
        {"expect": "\"method\":\"turn/start\"", "reply": {"turn": {"id": "turn_1"}}},
        note("item/agentMessage/delta", json!({"itemId": "m1", "delta": "One thing first."})),
        {"out": {"id": 42, "method": "item/tool/requestUserInput", "params": {"itemId": "q1", "questions": [{"id": "db", "question": "Which database?", "header": "Database", "options": [{"label": "Postgres"}, {"label": "SQLite"}]}]}}},
        {"expect": "\"id\":42"},
        note("item/agentMessage/delta", json!({"itemId": "m2", "delta": "Postgres it is."})),
        note("turn/completed", json!({"turn": {"id": "turn_1", "status": "completed"}})),
        {"waitEof": true}
    ]);
    s.script("codex", json!({"version": "codex-cli 0.98.0", "runs": [run]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let mut p = create(None, Access::AcceptEdits, "set it up");
    p.agent_id = "codex".into();
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Question(q) = ev.until_pending(&tid).await else { panic!("a question") };
    c.answer(PendingAnswerParams { id: q.id, choice_id: Some(q.choices[0].id.clone()), ..Default::default() })
        .await
        .unwrap();
    ev.until_idle(&tid).await;
    let reply = s.stdin("codex").into_iter().find(|m| m["id"] == 42).unwrap();
    assert_eq!(reply["result"], json!({"answers": {"db": {"answers": ["Postgres"]}}}));
    assert_eq!(
        lines(&entries(&c, &tid).await),
        vec!["you: set it up", "agent(done, goes on): One thing first.", "you: Postgres", "agent(done): Postgres it is."]
    );
}

// Reproduce the provider event order around a Lumen card. The stand-in uses a
// blocking input request to deliver the card between MCP start and completion.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn answered_lumen_call_stays_above_the_answer() {
    let tmp = TempDir::new("answer-call");
    let s = StandIn::new(tmp.path(), &["codex"]);
    let tool = |method: &str, id: &str, name: &str| json!({"out": {"method": method, "params": {
        "threadId": "thr_1", "turnId": "turn_1",
        "item": {"id": id, "type": "mcpToolCall", "server": "lumen", "tool": name,
                 "arguments": {"question": "Which database?"}}
    }}});
    let run = json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}},
        {"expect": "\"method\":\"initialized\""},
        {"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}},
        {"expect": "\"method\":\"turn/start\"", "reply": {"turn": {"id": "turn_1"}}},
        tool("item/started", "read", "read_project"),
        tool("item/started", "ask", "ask_user"),
        {"out": {"id": 42, "method": "item/tool/requestUserInput", "params": {"itemId": "q1", "questions": [
            {"id": "db", "question": "Which database?", "options": [{"label": "Postgres"}, {"label": "SQLite"}]}
        ]}}},
        {"expect": "\"id\":42"},
        tool("item/completed", "ask", "ask_user"),
        tool("item/completed", "read", "read_project"),
        {"out": {"method": "turn/completed", "params": {"threadId": "thr_1", "turn": {"id": "turn_1", "status": "completed"}}}},
        {"waitEof": true}
    ]);
    s.script("codex", json!({"version": "codex-cli 0.98.0", "runs": [run]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _, mut ev) = h.client_for("codex").await;
    let mut p = create(None, Access::AcceptEdits, "set it up");
    p.agent_id = "codex".into();
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Question(q) = ev.until_pending(&tid).await else { panic!("a question") };
    c.answer(PendingAnswerParams { id: q.id, choice_id: Some(q.choices[1].id.clone()), ..Default::default() })
        .await.unwrap();
    ev.until_idle(&tid).await;
    let es = entries(&c, &tid).await;
    let parts = agents(&es);
    assert_eq!(parts.len(), 2);
    assert!(matches!(&es[2], Entry::User(u) if u.text == "SQLite"));
    assert_eq!(parts[0].steps.len(), 1);
    let question = &parts[0].steps[0];
    assert_eq!(question.state, StepState::Ok);
    assert_eq!(question.detail.as_deref(), Some("Which database?"));
    assert_eq!(question.answer.as_deref(), Some("SQLite"));
    assert_eq!(parts[1].steps.len(), 1, "a late completion must not repeat the question");
    assert_eq!(parts[1].steps[0].title.as_deref(), Some("mcp__lumen__read_project"));
    assert_eq!(parts[1].steps[0].state, StepState::Ok);
}

/// Path 4, a question its turn ended without an answer to (the agent's program gone while it asked): it stays on her
/// screen, the thread is idle and its row asks her, and her answer starts a new turn at once with her words as the
/// message, which reaches the agent.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_question_its_turn_left_starts_a_new_turn() {
    let tmp = TempDir::new("answer-left");
    let s = StandIn::new(tmp.path(), &["claude"]);
    let [a, b] = c_waits();
    // It asks, then its program ends without a word more (a moment after, so the question was put up first: a
    // program that ends the instant it asks may end before its question is read, and then nothing was asked).
    let gone = json!([c_init(), a, b, c_ask("ask-1"), {"sleep": 600}, {"exit": 0}]);
    let [a, b] = c_waits();
    let [t0, t1] = c_text("Doing the config design.");
    let next = json!([c_init(), a, b, t0, t1, c_result(), {"waitEof": true}]);
    s.script("claude", json!({"version": "2.1.40 (Claude Code)", "runs": [gone, next]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut p = create(None, Access::AcceptEdits, "which parts?");
    p.agent_id = "claude".into();
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Question(q) = ev.until_pending(&tid).await else { panic!("a question") };
    ev.until_idle(&tid).await;
    // Still on her screen, from a thread that does not work.
    let d = c.open_thread(&tid).await.unwrap();
    assert!(d.pending.iter().any(|p| p.id() == Some(q.id.as_str())), "{:?}", d.pending);
    assert_ne!(d.shell.run, RunState::Working);
    let got = c.call::<PendingGet>(IdParams { id: q.id.clone() }).await.unwrap();
    assert!(matches!(got.pending, Pending::Question(_)));
    let one = QuestionAnswer { choice_ids: vec!["c1".into()], text: None };
    c.answer(PendingAnswerParams { id: q.id.clone(), answers: Some(vec![one]), ..Default::default() }).await.unwrap();
    let evs = ev.until_run_ends(&tid).await;
    assert!(evs.iter().any(|e| matches!(e, Event::PendingGone(g) if g.id == q.id && g.outcome == PendingOutcome::Answered)));
    let es = entries(&c, &tid).await;
    let l = lines(&es);
    assert_eq!(&l[l.len() - 2..], ["you: Config design", "agent(done): Doing the config design."], "{l:?}");
    // Her words reached the agent as its next message.
    let users: Vec<Value> = s.stdin("claude").into_iter().filter(|m| m["type"] == "user").collect();
    assert!(users.last().unwrap().to_string().contains("Config design"), "{users:?}");
    // Answered, it is gone everywhere.
    assert!(c.answer(PendingAnswerParams { id: q.id.clone(), choice_id: Some("c0".into()), ..Default::default() }).await.is_err());
    assert!(c.open_thread(&tid).await.unwrap().pending.is_empty());
}

/// A question left by its turn goes when she sends a message of her own instead: her message is her answer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn her_own_message_takes_a_left_question_down() {
    let tmp = TempDir::new("answer-typed");
    let s = StandIn::new(tmp.path(), &["claude"]);
    let [a, b] = c_waits();
    let gone = json!([c_init(), a, b, c_ask("ask-1"), {"sleep": 600}, {"exit": 0}]);
    let [a, b] = c_waits();
    let [t0, t1] = c_text("All three, then.");
    let next = json!([c_init(), a, b, t0, t1, c_result(), {"waitEof": true}]);
    s.script("claude", json!({"version": "2.1.40 (Claude Code)", "runs": [gone, next]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut p = create(None, Access::AcceptEdits, "which parts?");
    p.agent_id = "claude".into();
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Question(q) = ev.until_pending(&tid).await else { panic!("a question") };
    ev.until_idle(&tid).await;
    c.send(&tid, "all three").await.unwrap();
    let evs = ev.until_run_ends(&tid).await;
    assert!(evs.iter().any(|e| matches!(e, Event::PendingGone(g) if g.id == q.id && g.outcome == PendingOutcome::Withdrawn)));
    assert!(c.open_thread(&tid).await.unwrap().pending.is_empty());
    let l = lines(&entries(&c, &tid).await);
    assert_eq!(&l[l.len() - 2..], ["you: all three", "agent(done): All three, then."]);
}

/// The URL of a Demo agent run's own Lumen tools (`tools-address`), once it says it.
async fn tools_url(ev: &mut Events, tid: &str) -> String {
    let evs = ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid && t.append.contains("/mcp/"))).await;
    let Some(Event::EntryText(t)) = evs.last() else { unreachable!() };
    t.append.split('<').nth(1).and_then(|r| r.split('>').next()).unwrap().to_string()
}

fn ask_call(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": "ask_user",
        "arguments": {"question": "Which parts should I do?", "choices": [{"title": "Timing"}, {"title": "Config"}], "multi": true}}})
}

/// Path 5, Lumen's own `ask_user` (the way OpenCode, ACP agents and Muse ask): an agent's MCP client that gives up
/// on the call (`notifications/cancelled`, as one does at its own time limit) leaves the card up; her answer then
/// goes to the agent as her next message, told into its reply, and shows with what it does next after it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_ask_the_agent_gave_up_on_goes_to_it_as_her_message() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::AcceptEdits, "tools-address")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let url = tools_url(&mut ev, &tid).await;
    let u = url.clone();
    let call = tokio::spawn(async move { lumen_engine::tools::mcp_post(&u, &ask_call(9)).await });
    let Pending::Question(q) = ev.until_pending(&tid).await else { panic!("a question") };
    assert!(q.multi);
    let cancel = json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 9, "reason": "timed out"}});
    let _ = lumen_engine::tools::mcp_post(&url, &cancel).await;
    let r = call.await.unwrap().unwrap();
    assert_eq!(r["result"]["isError"], true, "{r}");
    // The card is still there for her.
    assert!(c.open_thread(&tid).await.unwrap().pending.iter().any(|p| p.id() == Some(q.id.as_str())));
    let both = QuestionAnswer { choice_ids: vec!["c1".into(), "c2".into()], text: None };
    c.answer(PendingAnswerParams { id: q.id, answers: Some(vec![both]), ..Default::default() }).await.unwrap();
    // The Demo agent takes it into its reply ("Noted while working"), after her words.
    ev.until(|e| noted(e, &tid, "Noted while working: Timing, Config")).await;
    let l = lines(&entries(&c, &tid).await);
    let you = l.iter().position(|x| x == "you: Timing, Config").unwrap_or_else(|| panic!("{l:?}"));
    assert!(l[you - 1].starts_with("agent(done, goes on): Lumen's tools for this run"), "{l:?}");
    assert!(l[you + 1].contains("Noted while working: Timing, Config"), "{l:?}");
    c.call::<ThreadStop>(IdParams { id: tid.clone() }).await.unwrap();
    ev.until_idle(&tid).await;
}

/// Path 5 again, an agent whose MCP client closes its connection when it gives up: the same.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_ask_whose_caller_hung_up_goes_to_it_as_her_message() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::AcceptEdits, "tools-address")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let url = tools_url(&mut ev, &tid).await;
    let rest = url.strip_prefix("http://").unwrap();
    let (host, path) = rest.split_once('/').unwrap();
    let mut sock = tokio::net::TcpStream::connect(host).await.unwrap();
    let body = ask_call(3).to_string();
    let req = format!(
        "POST /{path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    sock.write_all(req.as_bytes()).await.unwrap();
    let Pending::Question(q) = ev.until_pending(&tid).await else { panic!("a question") };
    drop(sock);
    // Once the engine has seen the caller go (nothing shows it from outside: a moment), the answer is her message.
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    c.answer(PendingAnswerParams { id: q.id, choice_id: Some("c1".into()), ..Default::default() }).await.unwrap();
    ev.until(|e| noted(e, &tid, "Noted while working: Timing")).await;
    c.call::<ThreadStop>(IdParams { id: tid.clone() }).await.unwrap();
    ev.until_idle(&tid).await;
}

/// Path 6, a message sent into a working reply (Send now, or a typed answer while it works): her words, then the
/// reply that goes on with them.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_message_told_into_a_reply_shows_before_what_follows() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::AcceptEdits, "tools-address")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    tools_url(&mut ev, &tid).await;
    let r = c.call::<ThreadSteer>(ThreadSteerParams { id: tid.clone(), text: "Config design only".into() }).await.unwrap();
    assert!(!r.queued);
    ev.until(|e| noted(e, &tid, "Noted while working: Config")).await;
    let l = lines(&entries(&c, &tid).await);
    let you = l.iter().position(|x| x == "you: Config design only").unwrap_or_else(|| panic!("{l:?}"));
    assert!(l[you - 1].contains("goes on"), "{l:?}");
    assert!(l[you + 1].contains("Noted while working: Config design only"), "{l:?}");
    c.call::<ThreadStop>(IdParams { id: tid.clone() }).await.unwrap();
    ev.until_idle(&tid).await;
    // Stopped: the part that went on says so, the one before is done.
    let es = entries(&c, &tid).await;
    let a = agents(&es);
    assert_eq!((a[0].state, a[1].state), (AgentEntryState::Done, AgentEntryState::Stopped));
}
