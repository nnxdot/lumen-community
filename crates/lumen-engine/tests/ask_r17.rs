//! r17-ask: every agent's way of asking the person reaches her as a card with its options, her answer gets back to
//! the agent, and the turn carries on; no path answers for her. Against stand-ins in each agent's own shape (Lumen's
//! `ask_user` over MCP as OpenCode's GLM wrote it, Antigravity's own question tool in `agy -p`'s stream, Cursor's
//! AskQuestion, an ACP request whose options are a choice, OpenCode's own question form through its server). Claude
//! Code's and Codex's own questions are `answer.rs`'s. No real agent and no outside service is ever reached.

mod common;

use std::path::{Path, PathBuf};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

fn thread(agent: &str, access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(None, access, text);
    p.agent_id = agent.into();
    p
}

/// The thread's first question: already there when it is opened (a stand-in asks at once), or the next to come.
async fn question(c: &lumen_client::Client, ev: &mut Events, tid: &str) -> QuestionPending {
    let open = c.open_thread(tid).await.unwrap();
    if let Some(Pending::Question(q)) = open.pending.into_iter().find(|p| matches!(p, Pending::Question(_))) {
        return q;
    }
    let Pending::Question(q) = ev.until_pending(tid).await else { panic!("a question") };
    q
}

fn titles(q: &QuestionPending) -> Vec<&str> {
    q.choices.iter().map(|c| c.title.as_str()).collect()
}

/// The URL of a Demo agent run's own Lumen tools (`tools-address`), once it says it.
async fn tools_url(ev: &mut Events, tid: &str) -> String {
    let evs = ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid && t.append.contains("/mcp/"))).await;
    let Some(Event::EntryText(t)) = evs.last() else { unreachable!() };
    t.append.split('<').nth(1).and_then(|r| r.split('>').next()).unwrap().to_string()
}

/// Picture 28: OpenCode's GLM called `ask_user` with its options under `options`, each a `label`, and the card came
/// with none. Every shape a model writes gives the card its choices, and her pick comes back to the call.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ask_user_reads_the_options_as_models_write_them() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::AcceptEdits, "tools-address")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let url = tools_url(&mut ev, &tid).await;
    let shapes = [
        json!({"question": "Pick one: what's the best way to spend a free evening?",
               "options": [{"label": "Read", "description": "a book"}, {"label": "Walk"}, {"label": "Cook"}]}),
        json!({"question": "Which?", "choices": ["Read", "Walk", "Cook"]}),
        json!({"question": "Which?", "choices": "[{\"title\": \"Read\"}, {\"title\": \"Walk\"}, {\"title\": \"Cook\"}]"}),
        json!({"questions": [{"question": "Which?", "header": "Evening", "multiSelect": true,
               "options": [{"label": "Read"}, {"label": "Walk"}, {"label": "Cook"}]}]}),
    ];
    for (i, args) in shapes.iter().enumerate() {
        let call = json!({"jsonrpc": "2.0", "id": 20 + i, "method": "tools/call", "params": {"name": "ask_user", "arguments": args}});
        let u = url.clone();
        let t = tokio::spawn(async move { lumen_engine::tools::mcp_post(&u, &call).await });
        let Pending::Question(q) = ev.until_pending(&tid).await else { panic!("a question") };
        assert_eq!(titles(&q), ["Read", "Walk", "Cook"], "shape {i}: {args}");
        if i == 0 {
            assert_eq!(q.choices[0].detail.as_deref(), Some("a book"));
        }
        if i == 3 {
            assert!(q.multi && q.header.as_deref() == Some("Evening"));
        }
        let pick = QuestionAnswer { choice_ids: vec!["c2".into()], text: None };
        c.answer(PendingAnswerParams { id: q.id, answers: Some(vec![pick]), ..Default::default() }).await.unwrap();
        let r = t.await.unwrap().unwrap();
        let said = r["result"]["content"][0]["text"].as_str().unwrap_or("").to_string();
        assert!(said.contains("The person answered: Walk"), "shape {i}: {r}");
    }
    // Its description asks for the choices, never written only into the question.
    let list = json!({"jsonrpc": "2.0", "id": 90, "method": "tools/list", "params": {}});
    let r = lumen_engine::tools::mcp_post(&url, &list).await.unwrap();
    let t = r["result"]["tools"].as_array().unwrap().iter().find(|t| t["name"] == "ask_user").unwrap().clone();
    assert!(t["description"].as_str().unwrap().contains("give each one in choices"), "{t}");
    c.call::<ThreadStop>(IdParams { id: tid.clone() }).await.unwrap();
    ev.until_idle(&tid).await;
}

/// The thread's last reply once its run has ended (it may have ended before this looks).
async fn done_reply(c: &lumen_client::Client, ev: &mut Events, tid: &str) -> AgentEntry {
    loop {
        let open = c.open_thread(tid).await.unwrap();
        if open.shell.run != RunState::Working {
            if let Some(a) = open.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.clone()) } else { None }) {
                if a.state != AgentEntryState::Working {
                    return a;
                }
            }
        }
        let _ = tokio::time::timeout(std::time::Duration::from_millis(200), ev.until(|_| true)).await;
    }
}

fn lines_standin(parent: &Path, names: &[&str]) -> StandIn {
    let dir = parent.join("agents bin");
    std::fs::create_dir_all(&dir).unwrap();
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_lumen-standin-lines"));
    for n in names {
        #[cfg(unix)]
        std::os::unix::fs::symlink(&exe, dir.join(n)).unwrap();
        #[cfg(windows)]
        std::fs::copy(&exe, dir.join(format!("{n}.exe"))).unwrap();
    }
    StandIn { dir }
}

fn agy(index: i64, step: Value) -> Value {
    let mut s = step;
    s["conversation_id"] = json!("conv-ask");
    s["step_index"] = json!(index);
    json!({"out": {"event": "step_update", "step_update": s}})
}

/// Picture 25: Antigravity's model asked with its own question tool, `agy -p` answered it by itself ("User Skipped")
/// and she never saw a question. Now the question is a card with its options; the turn ends as `agy` ends it, the card
/// stays, and her answer starts Antigravity's next turn with her words.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn antigravitys_own_question_reaches_her_and_her_answer_goes_on() {
    let tmp = TempDir::new("ask-agy");
    let home = tmp.path().join("user-home");
    std::fs::create_dir_all(home.join(".gemini").join("antigravity-cli")).unwrap();
    lumen_engine::agents::line_turn::set_user_home_for_tests(home);
    let s = lines_standin(tmp.path(), &["agy"]);
    let args = json!({"questions": [{"question": "Which colour?", "options": [{"label": "Red"}, {"label": "Blue"}]}]});
    let asks = json!([
        agy(0, json!({"step_type": "tool", "tool_name": "ask_user", "state": "RUNNING", "tool_info": {"name": "ask_user", "parameters": args}})),
        agy(0, json!({"step_type": "tool", "tool_name": "ask_user", "state": "DONE", "tool_info": {"name": "ask_user", "parameters": args, "status": "skipped", "output": "User Skipped"}})),
        agy(1, json!({"step_type": "agent_response", "state": "DONE", "text_delta": "Test sent! The question prompt came back as User Skipped."})),
        {"out": {"event": "result", "result": {"conversation_id": "conv-ask", "status": "SUCCESS"}}}
    ]);
    let next = json!([
        agy(0, json!({"step_type": "agent_response", "state": "DONE", "text_delta": "Blue it is."})),
        {"out": {"event": "result", "result": {"conversation_id": "conv-ask", "status": "SUCCESS"}}}
    ]);
    s.script("agy", json!({"version": "1.4.2", "runs": [asks, next]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("antigravity").await;
    let tid = c.create_thread(thread("antigravity", Access::AcceptEdits, "ask me a question")).await.unwrap();
    let q = question(&c, &mut ev, &tid).await;
    assert_eq!((q.text.as_str(), titles(&q)), ("Which colour?", vec!["Red", "Blue"]));
    let a = done_reply(&c, &mut ev, &tid).await;
    assert_eq!(a.state, AgentEntryState::Done);
    let step = a.steps.iter().find(|s| s.detail.as_deref().is_some_and(|d| d.contains("question tool"))).cloned();
    assert!(step.is_some_and(|s| s.detail.unwrap().contains("your answer goes to Antigravity as your next message")), "{:?}", a.steps);
    // The card stays after the turn; nothing answered it for her.
    let open = c.open_thread(&tid).await.unwrap();
    assert!(open.pending.iter().any(|p| p.id() == Some(q.id.as_str())), "the card stays");
    c.answer(PendingAnswerParams { id: q.id, choice_id: Some("c2".into()), ..Default::default() }).await.unwrap();
    let evs = ev.until_run_ends(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().text, "Blue it is.");
    let argv = s.argv("agy", 1);
    assert!(argv[1].ends_with("Blue"), "her answer is Antigravity's next message: {argv:?}");
    assert!(argv.iter().any(|a| a == "--conversation"), "in the same conversation: {argv:?}");
}

/// Cursor's own AskQuestion (print mode answers it as skipped): the card with its options, her answer as Cursor's
/// next message.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cursors_own_question_reaches_her() {
    unsafe { std::env::set_var("LUMEN_NEXT_OPENCODE_SERVE", "0") };
    let tmp = TempDir::new("ask-cursor");
    let home = tmp.path().join("user-home");
    std::fs::create_dir_all(&home).unwrap();
    lumen_engine::agents::line_turn::set_user_home_for_tests(home);
    let s = StandIn::new(tmp.path(), &[]);
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_lumen-standin-cli"));
    #[cfg(unix)]
    std::os::unix::fs::symlink(&exe, s.dir.join("cursor-agent")).unwrap();
    #[cfg(windows)]
    std::fs::copy(&exe, s.dir.join("cursor-agent.exe")).unwrap();
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("cursor").await;
    let tid = c.create_thread(thread("cursor", Access::AcceptEdits, "question")).await.unwrap();
    let q = question(&c, &mut ev, &tid).await;
    assert_eq!((q.text.as_str(), titles(&q)), ("Which colour?", vec!["Red", "Blue"]));
    done_reply(&c, &mut ev, &tid).await;
    assert!(c.open_thread(&tid).await.unwrap().pending.iter().any(|p| p.id() == Some(q.id.as_str())), "the card stays");
    c.answer(PendingAnswerParams { id: q.id, choice_id: Some("c1".into()), ..Default::default() }).await.unwrap();
    ev.until_run_ends(&tid).await;
    let last = s.log("cursor-agent").into_iter().filter(|e| e.get("start").is_some()).last().unwrap();
    assert_eq!(last["inputHead"].as_str().unwrap().trim(), "Red", "her answer is Cursor's next message");
}

/// An ACP agent asking her to pick through `session/request_permission` with options that are no allow or reject:
/// a question with each option, her pick back by its id. Before, Lumen asked Allow or Deny and answered `cancelled`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_acp_choice_is_asked_as_a_question() {
    let tmp = TempDir::new("ask-acp");
    let standin = StandIn::new(tmp.path(), &["myagent"]);
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let cmd = standin.dir.join("myagent");
    std::fs::write(home.join("acp-agents.json"), json!([{"id": "test", "name": "Test Agent", "command": cmd.to_string_lossy()}]).to_string()).unwrap();
    let run = json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"agentCapabilities": {}, "authMethods": []}},
        {"expect": "\"method\":\"session/", "reply": {"sessionId": "acp_1"}},
        {"expect": "\"method\":\"session/prompt\""},
        {"out": {"jsonrpc": "2.0", "id": 41, "method": "session/request_permission", "params": {"sessionId": "acp_1",
            "toolCall": {"toolCallId": "q1", "title": "Which colour?", "kind": "other"},
            "options": [{"optionId": "red", "name": "Red", "kind": "other"}, {"optionId": "blue", "name": "Blue", "kind": "other"}]}}},
        {"expect": "\"id\":41"},
        {"out": {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "acp_1", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Picked."}}}}},
        {"out": {"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}},
        {"waitEof": true}
    ]);
    standin.script("myagent", json!({"runs": [run]}));
    let h = Harness::with_agents(&standin, tmp).await;
    let (c, _snap, mut ev) = h.client_for("acp:test").await;
    let tid = c.create_thread(thread("acp:test", Access::AcceptEdits, "ask me")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Question(q) = ev.until_pending(&tid).await else { panic!("a question, not Allow or Deny") };
    assert_eq!((q.text.as_str(), titles(&q)), ("Which colour?", vec!["Red", "Blue"]));
    c.answer(PendingAnswerParams { id: q.id, choice_id: Some("c2".into()), ..Default::default() }).await.unwrap();
    let evs = ev.until_run_ends(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    let sent = standin.stdin("myagent");
    let reply = sent.iter().find(|m| m["id"] == 41).unwrap();
    assert_eq!(reply["result"]["outcome"], json!({"outcome": "selected", "optionId": "blue"}));
}
