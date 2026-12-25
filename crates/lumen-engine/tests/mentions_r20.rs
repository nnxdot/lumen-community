//! r20-mentions: a model named with "@" answers as a helper (a side thread beside the thread, as `spawn_agent` makes
//! one); a project named with "@" is read, never written. The fake agent is the thread's agent and every helper; its
//! two models ("fast", "thorough") stand in for any agent's models.

mod common;

use common::*;
use lumen_proto::*;

fn card_steps(d: &ThreadDetail) -> Vec<Step> {
    d.entries
        .iter()
        .rev()
        .find_map(|e| match e {
            Entry::Agent(a) if a.steps.iter().any(|s| s.thread.is_some()) => {
                Some(a.steps.iter().filter(|s| s.thread.is_some()).cloned().collect())
            }
            _ => None,
        })
        .unwrap_or_default()
}

async fn helpers_of(c: &lumen_client::Client, tid: &str) -> Vec<ThreadShell> {
    c.call::<SideList>(SideListParams { thread_id: tid.into() })
        .await
        .unwrap()
        .sides
        .into_iter()
        .filter(|s| s.side_of.as_ref().is_some_and(|o| o.kind == SideKind::Helper))
        .collect()
}

async fn open(c: &lumen_client::Client, tid: &str) -> ThreadDetail {
    c.call::<ThreadOpen>(ThreadOpenParams { id: tid.into(), limit: None }).await.unwrap()
}

/// Until `n` cards in the thread's last reply that holds any all hold `f`.
async fn cards_until(c: &lumen_client::Client, tid: &str, n: usize, f: impl Fn(&Step) -> bool) -> Vec<Step> {
    let mut last = vec![];
    for _ in 0..300 {
        last = card_steps(&open(c, tid).await);
        if last.len() == n && last.iter().all(&f) {
            return last;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("the cards never came to that: {last:?}");
}

fn send(tid: &str, text: &str, mentions: Vec<Mention>) -> ThreadSendParams {
    ThreadSendParams { mentions: Some(mentions), ..ThreadSendParams::new(tid, text) }
}

fn agent_replies(d: &ThreadDetail) -> Vec<&AgentEntry> {
    d.entries.iter().filter_map(|e| if let Entry::Agent(a) = e { Some(a) } else { None }).collect()
}

/// A thread that has had one ordinary turn.
async fn a_thread(c: &lumen_client::Client, ev: &mut Events, access: Access) -> String {
    let tid = c.create_thread(create(None, access, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    tid
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_model_mention_starts_one_helper_with_that_model_and_no_row() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_MENTIONS));
    let tid = a_thread(&c, &mut ev, Access::Auto).await;

    let r = c
        .call::<ThreadSend>(send(&tid, "@Thorough say hi from the helper", vec![Mention::model("fake", "thorough", "Thorough")]))
        .await
        .unwrap();
    assert!(!r.queued);
    let cards = cards_until(&c, &tid, 1, |s| s.state == StepState::Ok).await;

    // No new row: the lists hold the thread alone, the helper is a side thread beside it.
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    assert_eq!(snap.threads.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), [tid.as_str()]);
    let hs = helpers_of(&c, &tid).await;
    assert_eq!(hs.len(), 1);
    let helper = &hs[0];
    assert_eq!((helper.agent_id.as_str(), helper.model.as_deref()), ("fake", Some("thorough")), "that agent and model");
    assert_eq!(helper.access, Access::Auto, "at the thread's level");
    // The thread keeps its own agent and model.
    let shell = snap.threads.iter().find(|t| t.id == tid).unwrap();
    assert_eq!((shell.agent_id.as_str(), shell.model.as_deref()), ("fake", None));

    // Its card: the mention's name, the words without the mention, its answer.
    let s = &cards[0];
    assert_eq!((s.kind, s.thread.as_deref(), s.title.as_deref()), (StepKind::Agent, Some(helper.id.as_str()), Some("Thorough")));
    assert_eq!(s.detail.as_deref(), Some("say hi from the helper"));
    let answer = s.answer.clone().unwrap_or_default();
    assert!(answer.contains("say hi from the helper") && !answer.contains("@Thorough"), "the helper got the words alone: {answer}");

    // The rule: a message that begins with the mention is the helper's alone. Her message keeps its mentions; the reply
    // under it holds the card and no words of the thread's agent.
    let d = open(&c, &tid).await;
    let user = d.entries.iter().rev().find_map(|e| if let Entry::User(u) = e { Some(u) } else { None }).unwrap();
    assert_eq!(user.text, "@Thorough say hi from the helper");
    assert_eq!(user.mentions.as_ref().map(|m| m.len()), Some(1));
    let replies = agent_replies(&d);
    assert_eq!(replies.len(), 2, "the first turn, and the reply holding the card");
    assert!(replies[1].text.is_empty(), "the thread's agent did not run: {:?}", replies[1].text);
    assert_eq!(replies[1].state, AgentEntryState::Done);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_model_mentions_start_two_helpers() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = a_thread(&c, &mut ev, Access::FullAccess).await;
    c.call::<ThreadSend>(send(
        &tid,
        "@Fast @Thorough name a colour",
        vec![Mention::model("fake", "fast", "Fast"), Mention::model("fake", "thorough", "Thorough")],
    ))
    .await
    .unwrap();
    let cards = cards_until(&c, &tid, 2, |s| s.state == StepState::Ok).await;
    let mut hs = helpers_of(&c, &tid).await;
    hs.sort_by_key(|h| h.model.clone());
    assert_eq!(hs.iter().map(|h| h.model.as_deref()).collect::<Vec<_>>(), [Some("fast"), Some("thorough")]);
    assert_eq!(cards.iter().map(|s| s.title.as_deref()).collect::<Vec<_>>(), [Some("Fast"), Some("Thorough")]);
    for s in &cards {
        assert!(s.answer.as_deref().is_some_and(|a| a.contains("name a colour") && !a.contains('@')), "{s:?}");
    }
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    assert_eq!(snap.threads.len(), 1, "no row for either");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_before_the_mention_go_to_the_threads_agent_too_told_of_the_helper() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = a_thread(&c, &mut ev, Access::FullAccess).await;
    // "given": the fake agent shows exactly what it received.
    c.call::<ThreadSend>(send(&tid, "Show what you were given. @Fast say hi", vec![Mention::model("fake", "fast", "Fast")]))
        .await
        .unwrap();
    ev.until_idle(&tid).await;
    let cards = cards_until(&c, &tid, 1, |s| s.state == StepState::Ok).await;
    let helper = helpers_of(&c, &tid).await.remove(0);
    let d = open(&c, &tid).await;
    // The reply to her message, in its parts (what the agent writes after a helper's card settles goes on below it).
    let after = d.entries.iter().rposition(|e| matches!(e, Entry::User(_))).unwrap();
    let parts: Vec<&AgentEntry> =
        d.entries[after..].iter().filter_map(|e| if let Entry::Agent(a) = e { Some(a) } else { None }).collect();
    assert!(parts.iter().any(|a| a.steps.iter().any(|s| s.thread.as_deref() == Some(helper.id.as_str()))), "the card is in the agent's own reply");
    let text: String = parts.iter().map(|a| a.text.as_str()).collect();
    assert!(text.contains("Show what you were given. @Fast say hi"), "the thread's agent got the message: {text}");
    assert!(
        text.contains(&format!("side thread id {}", helper.id)) && text.contains("wait_for_thread"),
        "and was told of the helper and its id: {text}"
    );
    // The helper got the words without the mention.
    assert!(cards[0].answer.as_deref().is_some_and(|a| a.contains("Show what you were given. say hi")), "{:?}", cards[0].answer);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_on_a_mentioned_helper_stops_it_and_not_the_thread() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = a_thread(&c, &mut ev, Access::FullAccess).await;
    c.call::<ThreadSend>(send(&tid, "@Fast a slow job", vec![Mention::model("fake", "fast", "Fast")])).await.unwrap();
    let running = cards_until(&c, &tid, 1, |s| s.state == StepState::Running).await;
    let hid = running[0].thread.clone().unwrap();
    c.call::<ThreadStop>(IdParams { id: hid.clone() }).await.unwrap();
    let s = cards_until(&c, &tid, 1, |s| s.state != StepState::Running).await;
    assert_eq!(s[0].state, StepState::Stopped);
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    assert_eq!(snap.threads.iter().find(|t| t.id == tid).unwrap().run, RunState::Idle, "the thread itself was not running");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_agent_in_a_mention_is_refused_before_anything_goes() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = a_thread(&c, &mut ev, Access::Auto).await;
    let r = c.call::<ThreadSend>(send(&tid, "@Nobody hi", vec![Mention::model("nobody", "x", "Nobody")])).await;
    assert!(r.is_err(), "{r:?}");
    assert_eq!(agent_replies(&open(&c, &tid).await).len(), 1, "nothing went");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_old_device_without_typed_mentions_sends_plain_words() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = a_thread(&c, &mut ev, Access::Auto).await;
    c.call::<ThreadSend>(ThreadSendParams::new(&tid, "@Thorough say hi")).await.unwrap();
    ev.until_idle(&tid).await;
    assert!(helpers_of(&c, &tid).await.is_empty(), "no helper");
    let d = open(&c, &tid).await;
    assert!(agent_replies(&d).last().unwrap().text.contains("@Thorough say hi"), "the thread's agent got the words");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_project_mention_lets_the_agent_read_it_through_lumen_and_never_another() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let refdir = h.tmp.path().join("refproj");
    std::fs::create_dir_all(refdir.join("src")).unwrap();
    std::fs::write(refdir.join("src").join("hi.txt"), "the reference words").unwrap();
    let other = h.tmp.path().join("otherproj");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("secret.txt"), "not for this thread").unwrap();
    let p = c.call::<ProjectAdd>(ProjectAddParams { path: refdir.to_string_lossy().into(), name: Some("RefProj".into()) }).await.unwrap().project;
    let q = c.call::<ProjectAdd>(ProjectAddParams { path: other.to_string_lossy().into(), name: None }).await.unwrap().project;
    let tid = a_thread(&c, &mut ev, Access::Plan).await;

    // Before any mention: refused.
    let before = format!("tool: read_project {{\"projectId\": \"{}\", \"path\": \"src/hi.txt\"}}", p.id);
    c.call::<ThreadSend>(ThreadSendParams::new(&tid, &before)).await.unwrap();
    ev.until_idle(&tid).await;
    let d = open(&c, &tid).await;
    let t = &agent_replies(&d).last().unwrap().text;
    assert!(!t.contains("the reference words"), "{t}");

    let calls = format!(
        "Do it like @RefProj\ntool: read_project {{\"projectId\": \"{}\", \"path\": \"src/hi.txt\"}}\ntool: read_project {{\"projectId\": \"{}\", \"path\": \"../otherproj/secret.txt\"}}\ntool: read_project {{\"projectId\": \"{}\"}}",
        p.id, p.id, q.id
    );
    c.call::<ThreadSend>(send(&tid, &calls, vec![Mention::project(&p.id, "RefProj")])).await.unwrap();
    ev.until_idle(&tid).await;
    let d = open(&c, &tid).await;
    let reply = (*agent_replies(&d).last().unwrap()).clone();
    let all: String = reply.steps.iter().filter_map(|s| s.answer.clone().or(s.detail.clone())).collect::<Vec<_>>().join("\n") + &reply.text;
    assert!(all.contains("the reference words"), "read through Lumen: {all}");
    assert!(!all.contains("not for this thread"), "never outside it, nor a project not named: {all}");
    // Her message keeps the mention, marked as read here.
    let user = d.entries.iter().rev().find_map(|e| if let Entry::User(u) = e { Some(u) } else { None }).unwrap();
    assert_eq!(user.mentions.as_ref().unwrap()[0].reach, Some(MentionReach::Read));
    assert!(helpers_of(&c, &tid).await.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_agent_is_told_the_projects_name_and_folder_and_a_gone_one_honestly() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let refdir = h.tmp.path().join("refproj");
    std::fs::create_dir_all(&refdir).unwrap();
    let p = c.call::<ProjectAdd>(ProjectAddParams { path: refdir.to_string_lossy().into(), name: Some("RefProj".into()) }).await.unwrap().project;
    let tid = a_thread(&c, &mut ev, Access::Auto).await;
    c.call::<ThreadSend>(send(
        &tid,
        "Show what you were given, like @RefProj and @Lost",
        vec![Mention::project(&p.id, "RefProj"), Mention::project("p-nowhere", "Lost")],
    ))
    .await
    .unwrap();
    ev.until_idle(&tid).await;
    let d = open(&c, &tid).await;
    let t = &agent_replies(&d).last().unwrap().text;
    assert!(t.contains("\u{201c}RefProj\u{201d}") && t.contains(&p.path) && t.contains("never write to them"), "{t}");
    assert!(t.contains("(\u{201c}Lost\u{201d}) that Lumen no longer has"), "{t}");
    let user = d.entries.iter().rev().find_map(|e| if let Entry::User(u) = e { Some(u) } else { None }).unwrap();
    let reach: Vec<_> = user.mentions.as_ref().unwrap().iter().map(|m| m.reach).collect();
    assert_eq!(reach, [Some(MentionReach::Read), Some(MentionReach::Gone)]);
}
