//! Round 9, lane cards: the cards that wait on the person, against the fake agent and a Claude Code stand-in. No
//! real agent and no outside service is ever reached.

mod common;

use common::*;
use lumen_client::Error;
use lumen_proto::*;
use serde_json::{Value, json};

const S: &str = "sess-cards";

fn init() -> Value {
    json!({"out": {"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5","tools":["Bash"]}})
}
fn result_ok() -> Value {
    json!({"out": {"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done"}})
}
fn waits() -> [Value; 2] {
    [json!({"expect": "\"subtype\":\"initialize\""}), json!({"expect": "\"type\":\"user\""})]
}
fn ask(id: &str, tool: &str, input: Value) -> Value {
    json!({"out": {"type":"control_request","request_id":id,"request":{"subtype":"can_use_tool","tool_name":tool,"input":input}}})
}

async fn claude_harness() -> (StandIn, Harness) {
    let tmp = TempDir::new("cards");
    let standin = StandIn::new(tmp.path(), &["claude"]);
    standin.script("claude", json!({"version": "2.1.40 (Claude Code)", "runs": []}));
    let h = Harness::with_agents(&standin, tmp).await;
    (standin, h)
}

fn claude(access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(None, access, text);
    p.agent_id = "claude".into();
    p
}

fn response(s: &StandIn, id: &str) -> Value {
    s.stdin("claude")
        .into_iter()
        .find(|m| m["type"] == "control_response" && m["response"]["request_id"] == id)
        .unwrap_or_else(|| panic!("no answer to {id}"))["response"]["response"]
        .clone()
}

/// What waits in a thread just opened: in its detail when it was asked before the thread opened, else the next one.
async fn first_pending(c: &lumen_client::Client, ev: &mut Events, tid: &str) -> Pending {
    let d = c.open_thread(tid).await.unwrap();
    match d.pending.into_iter().next() {
        Some(p) => p,
        None => ev.until_pending(tid).await,
    }
}

fn user_words(evs: &[Event]) -> Vec<String> {
    evs.iter()
        .filter_map(|e| match e {
            Event::Entry(EntryEvent { entry: Entry::User(u), .. }) => Some(u.text.clone()),
            _ => None,
        })
        .collect()
}

/// THREAD-06: Claude Code's questions of one call come as one card, any that apply keeps every choice, and Skip
/// tells it to use its judgment.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn several_questions_any_that_apply_and_skip() {
    let (s, h) = claude_harness().await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let [a, b] = waits();
    let questions = json!({"questions": [
        {"question": "Which checks?", "header": "Checks", "multiSelect": true,
         "options": [{"label": "Unit tests"}, {"label": "Lint"}, {"label": "Types"}]},
        {"question": "Where does it build?", "header": "Build", "multiSelect": false,
         "options": [{"label": "dist"}, {"label": "build"}]}
    ]});
    let run1 = json!([init(), a, b, ask("ask-1", "AskUserQuestion", questions.clone()), {"expect": "ask-1"}, result_ok(), {"waitEof": true}]);
    let [a, b] = waits();
    let run2 = json!([init(), a, b, ask("ask-2", "AskUserQuestion", questions), {"expect": "ask-2"}, result_ok(), {"waitEof": true}]);
    s.script("claude", json!({"version": "2.1.40", "runs": [run1, run2]}));
    let tid = c.create_thread(claude(Access::Plan, "ask me")).await.unwrap();
    let Pending::Question(q) = first_pending(&c, &mut ev, &tid).await else { panic!("a question") };
    assert!(q.multi);
    assert_eq!(q.header.as_deref(), Some("Checks"));
    let more = q.more.clone().unwrap();
    assert_eq!((more.len(), more[0].text.as_str(), more[0].multi), (1, "Where does it build?", false));
    // The old form cannot answer a card of two; two choices of a single-choice question are refused.
    let old = c.answer(PendingAnswerParams { id: q.id.clone(), choice_id: Some("c0".into()), ..Default::default() }).await;
    assert!(matches!(old, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    let two = |ids: &[&str]| QuestionAnswer { choice_ids: ids.iter().map(|x| x.to_string()).collect(), text: None };
    let bad = c
        .answer(PendingAnswerParams { id: q.id.clone(), answers: Some(vec![two(&["c0"]), two(&["c0", "c1"])]), ..Default::default() })
        .await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    let mut first = two(&["c0", "c2"]);
    first.text = Some("and the e2e smoke test".into());
    c.answer(PendingAnswerParams { id: q.id.clone(), answers: Some(vec![first, two(&["c1"])]), ..Default::default() })
        .await
        .unwrap();
    let evs = ev.until_idle(&tid).await;
    let r = response(&s, "ask-1");
    assert_eq!(r["behavior"], "allow");
    assert_eq!(r["updatedInput"]["answers"]["Which checks?"], "Unit tests, Types, and the e2e smoke test");
    assert_eq!(r["updatedInput"]["answers"]["Where does it build?"], "build");
    assert_eq!(user_words(&evs), vec!["Checks: Unit tests, Types, and the e2e smoke test\nBuild: build"]);

    c.send(&tid, "again").await.unwrap();
    let Pending::Question(q) = ev.until_pending(&tid).await else { panic!("a question") };
    c.answer(PendingAnswerParams { id: q.id, skip: Some(true), ..Default::default() }).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let r = response(&s, "ask-2");
    assert_eq!(r["behavior"], "deny");
    assert_eq!(r["message"], "The user chose not to answer. Continue with your best judgment.");
    // Skip adds no words of the person's.
    assert!(user_words(&evs).is_empty());
    assert!(evs.iter().any(|e| matches!(e, Event::PendingGone(g) if g.outcome == PendingOutcome::Answered)));
}

/// THREAD-05 and 07: a plan is its own request with the plan in it; approved at a level, the thread and Claude Code's
/// session move there; sent back with words, Claude Code hears them. An edit request carries its change.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plan_approved_at_a_level_and_an_edit_with_its_change() {
    let (s, h) = claude_harness().await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let dir = h.tmp.path().join("work");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.ts"), "one\ntwo\nthree\n").unwrap();
    let file = dir.join("a.ts").to_string_lossy().into_owned();
    let [a, b] = waits();
    let run1 = json!([init(), a, b,
        ask("plan-1", "ExitPlanMode", json!({"plan": "## The plan\n\n1. Fix it."})), {"expect": "plan-1"},
        ask("edit-1", "Edit", json!({"file_path": file, "old_string": "two", "new_string": "2"})), {"expect": "edit-1"},
        result_ok(), {"waitEof": true}]);
    let [a, b] = waits();
    let run2 = json!([init(), a, b, ask("plan-2", "ExitPlanMode", json!({"plan": "Another"})), {"expect": "plan-2"}, result_ok(), {"waitEof": true}]);
    s.script("claude", json!({"version": "2.1.40", "runs": [run1, run2]}));
    let tid = c.create_thread(claude(Access::Plan, "plan it")).await.unwrap();
    let Pending::Request(r) = first_pending(&c, &mut ev, &tid).await else { panic!("a plan") };
    assert_eq!(r.tool, RequestTool::Plan);
    assert_eq!(r.plan.as_deref(), Some("## The plan\n\n1. Fix it."));
    assert_eq!(r.scopes, vec![Scope::Once]);
    c.answer(PendingAnswerParams {
        id: r.id,
        decision: Some(Decision::Allow),
        scope: Some(Scope::Once),
        access: Some(Access::AcceptEdits),
        ..Default::default()
    })
    .await
    .unwrap();
    // The edit asks with its change, at the file's own line.
    let Pending::Request(e) = ev.until_pending(&tid).await else { panic!("an edit") };
    let r = response(&s, "plan-1");
    assert_eq!(r["behavior"], "allow");
    assert_eq!(r["updatedPermissions"][0]["mode"], "acceptEdits");
    let d = c.open_thread(&tid).await.unwrap();
    assert_eq!(d.shell.access, Access::AcceptEdits);
    assert!(d.entries.iter().any(|e| matches!(e, Entry::Notice(n) if n.notice == Notice::AccessChanged)));
    // Round 9, lane fix: the level reaches Claude Code once, with the allow; AGENTS-11 does not tell it again.
    assert!(!s.stdin("claude").iter().any(|m| m["type"] == "control_request" && m["request"]["subtype"] == "set_permission_mode"));
    assert!(d.entries.iter().any(|e| matches!(e, Entry::Notice(n) if n.notice == Notice::AccessChanged && n.applies == Some(AccessApplies::Now))));
    let diff = e.diff.unwrap();
    assert_eq!(diff[0].text, "@@ -2,1 +2,1 @@");
    assert_eq!((diff[1].kind, diff[1].old, diff[1].text.as_str()), (DiffKind::Del, Some(2), "two"));
    assert_eq!((diff[2].kind, diff[2].new, diff[2].text.as_str()), (DiffKind::Add, Some(2), "2"));
    // A level comes only with an allow.
    let bad = c
        .answer(PendingAnswerParams { id: e.id.clone(), decision: Some(Decision::Deny), access: Some(Access::Auto), ..Default::default() })
        .await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    c.answer(PendingAnswerParams { id: e.id, decision: Some(Decision::Allow), ..Default::default() }).await.unwrap();
    ev.until_idle(&tid).await;

    c.send(&tid, "again").await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a plan") };
    c.answer(PendingAnswerParams {
        id: r.id,
        decision: Some(Decision::Deny),
        note: Some("  Do the tests first.  ".into()),
        ..Default::default()
    })
    .await
    .unwrap();
    ev.until_idle(&tid).await;
    let r = response(&s, "plan-2");
    assert_eq!(r["behavior"], "deny");
    assert_eq!(r["message"], "The user wants changes to the plan before you build. They said: Do the tests first.");
}

/// THREAD-07: a Deny's words reach the agent (the Demo agent says them back).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn deny_with_words() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "a request")).await.unwrap();
    let Pending::Request(r) = first_pending(&c, &mut ev, &tid).await else { panic!() };
    c.answer(PendingAnswerParams {
        id: r.id,
        decision: Some(Decision::Deny),
        note: Some("Run only the upload tests.".into()),
        ..Default::default()
    })
    .await
    .unwrap();
    let evs = ev.until_idle(&tid).await;
    assert!(last_agent_entry(&evs).unwrap().text.contains("You said: Run only the upload tests."));
}

/// THREAD-52: a secret given to the agent comes back to it through Lumen's tools for a thread and is never in the
/// reply, even where the agent repeats it; Don't share tells it so; env-file writes the file and .gitignore.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_secret_never_in_the_conversation() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "ask-secret please")).await.unwrap();
    let Pending::Secret(p) = first_pending(&c, &mut ev, &tid).await else { panic!("a secret") };
    assert_eq!((p.name.as_str(), p.delivery), ("STRIPE_SECRET_KEY", SecretDelivery::Agent));
    let d = c.open_thread(&tid).await.unwrap();
    assert_eq!(d.shell.attention.kind, AttentionKind::Question);
    let value = "sk_test_51HqLumenNeverShows";
    c.answer(PendingAnswerParams { id: p.id, secret: Some(value.into()), ..Default::default() }).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert!(a.text.contains("I have it: [hidden]."), "{}", a.text);
    let all = format!("{evs:?}");
    assert!(!all.contains(value), "the value went out in an event");
    let d = c.open_thread(&tid).await.unwrap();
    assert!(!format!("{d:?}").contains(value), "the value is kept in the thread");

    // Don't share.
    c.send(&tid, "ask-secret again").await.unwrap();
    let Pending::Secret(p) = ev.until_pending(&tid).await else { panic!("a secret") };
    c.answer(PendingAnswerParams { id: p.id, ..Default::default() }).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert!(last_agent_entry(&evs).unwrap().text.contains("You chose not to share it"));
    assert!(evs.iter().any(|e| matches!(e, Event::PendingGone(g) if g.outcome == PendingOutcome::Denied)));

    // Into the folder's .env, which goes into .gitignore.
    let repo = h.repo("shop");
    let proj = c.call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None }).await.unwrap().project;
    let tid = c.create_thread(create(Some(&proj.id), Access::Plan, "ask-secret-env")).await.unwrap();
    let Pending::Secret(p) = first_pending(&c, &mut ev, &tid).await else { panic!("a secret") };
    assert_eq!((p.delivery, p.file.as_deref(), p.ignored), (SecretDelivery::EnvFile, Some(".env"), false));
    c.answer(PendingAnswerParams { id: p.id, secret: Some("two words".into()), ..Default::default() }).await.unwrap();
    ev.until_idle(&tid).await;
    assert_eq!(std::fs::read_to_string(repo.join(".env")).unwrap(), "STRIPE_SECRET_KEY=\"two words\"\n");
    assert!(std::fs::read_to_string(repo.join(".gitignore")).unwrap().lines().any(|l| l == ".env"));
}

/// THREAD-08: each failure says what kind it is; a limit says when it resets.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn failures_name_their_kind() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    for (word, kind) in [
        ("fail-signin", FailureKind::SignedOut),
        ("fail-limit", FailureKind::Limit),
        ("fail-offline", FailureKind::Offline),
        ("fail-missing", FailureKind::NotInstalled),
    ] {
        let tid = c.create_thread(create(None, Access::FullAccess, word)).await.unwrap();
        c.open_thread(&tid).await.unwrap();
        let evs = ev.until_idle(&tid).await;
        let a = last_agent_entry(&evs).unwrap();
        assert_eq!((a.state, a.failure_kind), (AgentEntryState::Failed, Some(kind)), "{word}");
        assert_eq!(a.resets_at.is_some(), kind == FailureKind::Limit, "{word}");
    }
    // A plain failure has no kind.
    let tid = c.create_thread(create(None, Access::FullAccess, "this will fail")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert_eq!(a.failure_kind, None);
}

/// THREAD-07: where the agent's own answer cannot carry a Deny's words (an ACP agent's reject, Codex's decline), the
/// engine sends them as the person's next message, so what she wrote reaches it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn deny_words_reach_an_agent_that_cannot_take_them() {
    let tmp = TempDir::new("cards-acp");
    let standin = StandIn::new(tmp.path(), &["myagent"]);
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let cmd = standin.dir.join("myagent");
    std::fs::write(home.join("acp-agents.json"), json!([{"id": "test", "name": "Test Agent", "command": cmd.to_string_lossy()}]).to_string())
        .unwrap();
    let handshake = || {
        vec![
            json!({"expect": "\"method\":\"initialize\"", "reply": {"agentCapabilities": {"loadSession": true}, "authMethods": []}}),
            json!({"expect": "\"method\":\"session/", "reply": {"sessionId": "acp_1"}}),
        ]
    };
    let mut first = handshake();
    first.extend([
        json!({"out": {"jsonrpc": "2.0", "id": 7, "method": "session/request_permission", "params": {"sessionId": "acp_1", "toolCall": {"toolCallId": "t1", "title": "rm", "kind": "execute", "rawInput": {"command": "rm -rf build"}}, "options": [{"optionId": "yes", "kind": "allow_once"}, {"optionId": "no", "kind": "reject_once"}]}}}),
        json!({"expect": "\"id\":7"}),
        json!({"expect": "\"method\":\"session/prompt\"", "reply": {"stopReason": "end_turn"}}),
        json!({"waitEof": true}),
    ]);
    let mut second = handshake();
    second.extend([json!({"expect": "\"method\":\"session/prompt\"", "reply": {"stopReason": "end_turn"}}), json!({"waitEof": true})]);
    standin.script("myagent", json!({"runs": [first, second]}));
    let h = Harness::with_agents(&standin, tmp).await;
    let (c, _snap, mut ev) = h.client_for("acp:test").await;
    let mut p = create(None, Access::Plan, "clean it");
    p.agent_id = "acp:test".into();
    let tid = c.create_thread(p).await.unwrap();
    let Pending::Request(r) = first_pending(&c, &mut ev, &tid).await else { panic!("a request") };
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Deny), note: Some("Delete only build/cache.".into()), ..Default::default() })
        .await
        .unwrap();
    let evs = ev
        .until(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::User(u), .. }) if u.text == "Delete only build/cache."))
        .await;
    assert!(!evs.is_empty());
    ev.until_run_ends(&tid).await;
    let prompts: Vec<String> = standin
        .stdin("myagent")
        .into_iter()
        .filter(|m| m["method"] == "session/prompt")
        .map(|m| m["params"]["prompt"].to_string())
        .collect();
    assert!(prompts.iter().any(|p| p.contains("Delete only build/cache.")), "{prompts:?}");
}

#[tokio::test]
async fn answer_files_resolve_only_for_the_selected_question() {
    let (s,h) = claude_harness().await;
    let (c, _snap, mut ev)=h.client_for("claude").await;
    let [a,b]=waits();
    let questions=json!({"questions":[
        {"question":"Which checks?", "header":"Checks", "options":[{"label":"Unit"},{"label":"Integration"}]},
        {"question":"Which screenshot?", "header":"Preview", "options":[{"label":"Desktop"},{"label":"Phone"}]}
    ]});
    let script=json!([init(),a,b,ask("ask-files","AskUserQuestion",questions),{"expect":"ask-files"},result_ok(),{"waitEof":true}]);
    s.script("claude",json!({"version":"2.1.40","runs":[script]}));
    let tid=c.create_thread(claude(Access::Plan,"ask me")).await.unwrap();
    let Pending::Question(q)=first_pending(&c,&mut ev,&tid).await else {panic!("missing question")};
    let id=c.call::<AttachmentBegin>(AttachmentBeginParams{name:"preview.png".into(),mime:"image/png".into(),size:3}).await.unwrap().id;
    c.call::<AttachmentChunk>(AttachmentChunkParams{id:id.clone(),seq:0,data:"AAAA".into()}).await.unwrap();
    c.call::<AttachmentEnd>(AttachmentEndParams{id:id.clone()}).await.unwrap();
    let mut answer=json!({"id":q.id,"fileAnswers":[{"choiceIds":["c0"]},{"text":"See the image"}],"fileCounts":[0,2],"attachments":[id]});
    assert!(c.call_value("pending.answer",answer.clone()).await.is_err());
    answer["fileCounts"]=json!([0,1]);
    c.call_value("pending.answer",answer).await.unwrap();
    let evs=ev.until_idle(&tid).await;
    let r=response(&s,"ask-files");
    assert_eq!(r["updatedInput"]["answers"]["Which checks?"],"Unit");
    assert!(r["updatedInput"]["answers"]["Which screenshot?"].as_str().unwrap().contains("preview.png"));
    assert!(!user_words(&evs).join("").contains("Attached file:"));
}
