//! R25-WAKE.md: no Lumen call is cut by the agent's own limit and her message never waits on one; helpers report
//! back by themselves (a `helpers-told` notice and a turn of its own). The demo agent is both the thread's agent and
//! its helpers, and calls Lumen's tools through the run's own address, as a real agent would. No real agent runs.

mod common;

use std::time::{Duration, Instant};

use common::*;
use lumen_proto::*;

async fn open(c: &lumen_client::Client, tid: &str) -> ThreadDetail {
    c.call::<ThreadOpen>(ThreadOpenParams { id: tid.into(), limit: None }).await.unwrap()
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

/// Until `f` holds of the thread's entries, read from the engine (ten seconds at most).
async fn entries_until(c: &lumen_client::Client, tid: &str, f: impl Fn(&[Entry]) -> bool) -> Vec<Entry> {
    for _ in 0..200 {
        let d = open(c, tid).await;
        if f(&d.entries) {
            return d.entries;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the thread never came to that: {:?}", open(c, tid).await.entries);
}

fn told(entries: &[Entry]) -> Vec<&NoticeEntry> {
    entries
        .iter()
        .filter_map(|e| match e {
            Entry::Notice(n) if n.notice == Notice::HelpersTold => Some(n),
            _ => None,
        })
        .collect()
}

/// The reply right after the first `helpers-told` notice, once it is done.
fn wake_reply(entries: &[Entry]) -> Option<&AgentEntry> {
    let at = entries.iter().position(|e| matches!(e, Entry::Notice(n) if n.notice == Notice::HelpersTold))?;
    entries[at..].iter().find_map(|e| match e {
        Entry::Agent(a) if a.state != AgentEntryState::Working => Some(a),
        _ => None,
    })
}

fn users(entries: &[Entry]) -> Vec<&UserEntry> {
    entries.iter().filter_map(|e| if let Entry::User(u) = e { Some(u) } else { None }).collect()
}

/// Item 1: her message ends a `wait_for_thread` that waits, at once, saying so; it is not held until the call ends.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_waiting_wait_for_thread_returns_when_she_writes() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    // A helper that works for 30 seconds (its job written escaped, so the caller's own words don't pick that script),
    // and a wait on it of 40.
    let text = "tool: spawn_agent {\"text\": \"a \\u0073low job\"}\ntool: wait_for_thread {\"threadId\": \"$helper\", \"seconds\": 40}";
    let tid = c.create_thread(create(None, Access::FullAccess, text)).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    // The caller is in its wait.
    ev.until(|e| {
        matches!(e, Event::Step(s) if s.thread_id == tid && s.step.title.as_deref() == Some("mcp__lumen__wait_for_thread") && s.step.state == StepState::Running)
    })
    .await;
    let sent = Instant::now();
    c.send(&tid, "meow").await.unwrap();
    // The wait ends now, not at 40 seconds, and says why.
    let entries = entries_until(&c, &tid, |es| {
        es.iter().any(|e| matches!(e, Entry::Agent(a) if a.text.contains("**wait_for_thread**:") && a.state != AgentEntryState::Working))
    })
    .await;
    assert!(sent.elapsed() < Duration::from_secs(15), "the wait ended when she wrote: {:?}", sent.elapsed());
    let said: String = entries.iter().filter_map(|e| if let Entry::Agent(a) = e { Some(a.text.clone()) } else { None }).collect();
    assert!(said.contains("**wait_for_thread**: The person wrote to you; read their message."), "{said}");
    // Her message is hers, a normal message, and goes to the agent next.
    let entries = entries_until(&c, &tid, |es| users(es).iter().any(|u| u.text == "meow")).await;
    assert!(users(&entries).iter().any(|u| u.text == "meow"));
    for hlp in helpers_of(&c, &tid).await {
        c.stop(&hlp.id).await.unwrap();
    }
}

/// Item 1: the description agents read says it is a short look, and the helper's end comes by itself.
#[test]
fn the_tools_say_to_end_the_reply_rather_than_wait() {
    let about = |n: &str| lumen_engine::tools::TOOLS.iter().find(|t| t.name == n).unwrap().about;
    assert!(about("wait_for_thread").contains("A short look") && about("wait_for_thread").contains("end your reply"));
    assert!(about("spawn_agent").contains("Lumen tells you in a turn of its own") && about("spawn_agent").contains("end your reply"));
}

/// Item 2: a helper that ends while its thread is idle starts one turn, led by a `helpers-told` notice (not her
/// message), and only one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_helper_ending_while_the_thread_is_idle_wakes_it_once() {
    let h = Harness::new().await;
    let (c, snap, _ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_HELPERS_WAKE));
    let tid = c.create_thread(create(None, Access::FullAccess, "tool: spawn_agent {\"text\": \"say hi\"}")).await.unwrap();
    let entries = entries_until(&c, &tid, |es| wake_reply(es).is_some()).await;
    let helper = helpers_of(&c, &tid).await.remove(0);
    let notices = told(&entries);
    assert_eq!(notices.len(), 1, "{entries:?}");
    let n = notices[0];
    let hs = n.helpers.clone().unwrap_or_default();
    assert_eq!(hs.len(), 1);
    assert_eq!((hs[0].outcome, hs[0].thread_id.as_deref()), (HelperOutcome::Finished, Some(helper.id.as_str())));
    assert_eq!(n.agent_id.as_deref(), Some("fake"));
    assert!(n.detail.as_deref().is_some_and(|d| d.contains("finished") && d.contains("Lumen told")), "{:?}", n.detail);
    // The agent was told in Lumen's words and answered; her only message is her first.
    assert!(wake_reply(&entries).unwrap().text.contains("I have my helpers' news"));
    assert_eq!(users(&entries).len(), 1, "a wake is never her message");
    assert!(users(&entries).iter().all(|u| u.steered.is_none()));
    // One notice per end: nothing more comes.
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert_eq!(told(&open(&c, &tid).await.entries).len(), 1);
    let s = c.call::<Sync>(Empty {}).await.unwrap().threads.into_iter().find(|t| t.id == tid).unwrap();
    assert_eq!(s.run, RunState::Idle);
    assert_ne!(s.attention.kind, AttentionKind::Working, "no helper works now: {:?}", s.attention);
}

/// Item 2: a helper that ends while its thread works waits for that turn's end (never a steer, never an interrupt);
/// while another helper still works after the turn, the thread reads as waiting on it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn while_the_thread_works_the_news_waits_for_its_turn() {
    let h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    // A quick helper, a slow one, and a three-second look at the slow one: the quick one ends while the turn works.
    let text = "tool: spawn_agent {\"text\": \"say hi\"}\ntool: spawn_agent {\"text\": \"a \\u0073low job\"}\ntool: wait_for_thread {\"threadId\": \"$helper\", \"seconds\": 3}";
    let tid = c.create_thread(create(None, Access::FullAccess, text)).await.unwrap();
    let entries = entries_until(&c, &tid, |es| wake_reply(es).is_some()).await;
    // In order: her message, the turn (whole), then the notice and the turn it started.
    let kinds: Vec<&str> = entries
        .iter()
        .map(|e| match e {
            Entry::User(_) => "user",
            Entry::Agent(_) => "agent",
            Entry::Notice(n) if n.notice == Notice::HelpersTold => "told",
            _ => "other",
        })
        .collect();
    let at = kinds.iter().position(|k| *k == "told").unwrap();
    assert_eq!(&kinds[..1], ["user"]);
    assert!(kinds[1..at].iter().all(|k| *k == "agent"), "{kinds:?}");
    let first_reply_ended = entries[1..at].iter().all(|e| matches!(e, Entry::Agent(a) if a.state == AgentEntryState::Done));
    assert!(first_reply_ended, "the news went in only after the turn ended: {entries:?}");
    assert!(users(&entries).iter().all(|u| u.steered.is_none()), "never as a steer");
    let hs = told(&entries)[0].helpers.clone().unwrap();
    assert_eq!(hs.len(), 1, "only the quick one ended: {hs:?}");
    assert_eq!(hs[0].outcome, HelperOutcome::Finished);
    // The slow one still works: the thread says it waits on it, idle (her message would start a turn).
    let mut waits = None;
    for _ in 0..100 {
        let s = c.call::<Sync>(Empty {}).await.unwrap().threads.into_iter().find(|t| t.id == tid).unwrap();
        if s.attention.kind == AttentionKind::Working && s.run == RunState::Idle {
            waits = Some(s);
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let s = waits.expect("the thread reads as waiting on its helper");
    assert_eq!(s.waiting_on.as_ref().map(|w| w.agents), Some(1));
    // Stopping the slow helper twice produces just one more notice and clears the wait.
    let slow = helpers_of(&c, &tid).await.into_iter().find(|x| x.title.contains("low job")).unwrap();
    c.stop(&slow.id).await.unwrap();
    c.stop(&slow.id).await.unwrap();
    let entries = entries_until(&c, &tid, |es| {
        told(es).len() >= 2 && matches!(es.last(), Some(Entry::Agent(a)) if a.state == AgentEntryState::Done)
    }).await;
    let notices = told(&entries);
    assert_eq!(notices.len(), 2);
    let news = notices[1].helpers.as_ref().unwrap();
    assert_eq!(news.len(), 1);
    assert_eq!((news[0].outcome, news[0].thread_id.as_deref()), (HelperOutcome::Stopped, Some(slow.id.as_str())));
    assert!(notices[1].detail.as_deref().unwrap().contains("stopped"));
    assert_eq!(users(&entries).len(), 1);
    let s = c.call::<Sync>(Empty {}).await.unwrap().threads.into_iter().find(|t| t.id == tid).unwrap();
    assert_ne!(s.attention.kind, AttentionKind::Working);
    assert!(s.waiting_on.is_none());
}

/// Item 2: after her Stop on the thread, a helper started before it ends with no wake; its result stays on its card.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_means_no_wake() {
    let h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    // A helper that runs a command for about a second.
    let tid = c.create_thread(create(None, Access::FullAccess, "tool: spawn_agent {\"text\": \"run the command\"}")).await.unwrap();
    let mut hs = vec![];
    for _ in 0..100 {
        hs = helpers_of(&c, &tid).await;
        if !hs.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(hs.len(), 1);
    c.stop(&tid).await.unwrap();
    // The helper finishes; its card has its answer; no turn starts.
    let entries = entries_until(&c, &tid, |es| {
        es.iter().any(|e| matches!(e, Entry::Agent(a) if a.steps.iter().any(|s| s.thread.is_some() && s.state == StepState::Ok)))
    })
    .await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let entries2 = open(&c, &tid).await.entries;
    assert!(told(&entries2).is_empty(), "no wake after her Stop: {entries2:?}");
    assert_eq!(entries.iter().filter(|e| matches!(e, Entry::Agent(_))).count(), entries2.iter().filter(|e| matches!(e, Entry::Agent(_))).count());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_on_parent_during_gather_cancels_the_helper_stop_notice() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let text = r#"tool: spawn_agent {"text":"a \u0073low job"}"#;
    let tid = c.create_thread(create(None, Access::FullAccess, text)).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    let helper = helpers_of(&c, &tid).await.remove(0);
    c.stop(&helper.id).await.unwrap();
    c.stop(&tid).await.unwrap();
    tokio::time::sleep(Duration::from_secs(3)).await;
    let d = open(&c, &tid).await;
    assert!(told(&d.entries).is_empty());
    assert!(d.shell.waiting_on.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_stopping_its_own_helper_does_not_wake_it_again() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let text = r#"tool: spawn_agent {"text":"a \u0073low job"}
tool: stop_thread {"threadId":"$helper"}"#;
    let tid = c.create_thread(create(None, Access::FullAccess, text)).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let d = open(&c, &tid).await;
    assert!(d.entries.iter().any(|e| matches!(e, Entry::Agent(a) if a.text.contains("**stop_thread**: Stopped."))));
    assert!(told(&d.entries).is_empty());
    assert!(d.shell.waiting_on.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stopping_a_helper_with_a_pending_request_replaces_the_question() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let text = r#"tool: spawn_agent {"text":"rebuild it, with permission","access":"auto"}"#;
    let tid = c.create_thread(create(None, Access::Auto, text)).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.attention.kind == AttentionKind::Request)).await;
    let helper = helpers_of(&c, &tid).await.remove(0);
    c.stop(&helper.id).await.unwrap();
    let entries = entries_until(&c, &tid, |es| wake_reply(es).is_some()).await;
    let notices = told(&entries);
    assert_eq!(notices.len(), 1);
    let helpers = notices[0].helpers.as_ref().unwrap();
    assert_eq!(helpers.len(), 1);
    assert_eq!(helpers[0].outcome, HelperOutcome::Stopped);
    assert!(open(&c, &helper.id).await.pending.is_empty());
    let shell = open(&c, &tid).await.shell;
    assert_ne!(shell.attention.kind, AttentionKind::Request);
    assert!(shell.waiting_on.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_burst_of_42_helpers_delivers_each_result_once() {
    let h = Harness::new().await;
    let (c, _, _) = h.client().await;
    let text = (0..42).map(|i| format!(r#"tool: spawn_agent {{"text":"say hi {i}"}}"#)).collect::<Vec<_>>().join("\n");
    let tid = c.create_thread(create(None, Access::FullAccess, &text)).await.unwrap();
    let entries = entries_until(&c, &tid, |es| {
        told(es).iter().map(|n| n.helpers.as_ref().map_or(0, Vec::len)).sum::<usize>() >= 42
            && matches!(es.last(), Some(Entry::Agent(a)) if a.state == AgentEntryState::Done)
    }).await;
    let batches = told(&entries);
    let helpers: Vec<_> = batches.iter().flat_map(|n| n.helpers.iter().flatten()).collect();
    assert_eq!(helpers.len(), 42);
    assert_eq!(helpers.iter().filter_map(|h| h.thread_id.as_ref()).collect::<std::collections::HashSet<_>>().len(), 42);
    assert!(helpers.iter().all(|h| h.outcome == HelperOutcome::Finished));
    assert!(batches.len() < 42);
    assert!(!entries.iter().any(|e| matches!(e, Entry::Agent(a) if a.state == AgentEntryState::Failed)));
}

/// Reopen the same database in another process. Starting twice in one test
/// process would keep the global watch table alive and hide the regression.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reused_helpers_after_restart_report_before_the_final_reply() {
    const FIXTURE: &str = "LUMEN_TEST_REUSE_FIXTURE";
    if let Some(home) = std::env::var_os(FIXTURE) {
        let home = std::path::PathBuf::from(home);
        let tid = std::env::var("LUMEN_TEST_REUSE_PARENT").unwrap();
        let engine = engine_at(&home).await;
        let opts = lumen_client::Options { home: Some(home), client_name: "reuse".into(), ..Default::default() };
        let (c, snap, rx) = lumen_client::Client::connect(opts).await.unwrap();
        if !snap.agents.iter().any(|a| a.id == "fake" && a.installed) {
            Events(rx).until(|e| matches!(e, Event::Agents(a) if a.agents.iter().any(|a| a.id == "fake" && a.installed))).await;
        }
        let helpers = helpers_of(&c, &tid).await;
        assert_eq!(helpers.len(), 42);
        let text = helpers.iter().map(|h| format!(
            r#"tool: ask_thread {{"threadId":"{}","text":"say hi again","wait":false}}"#, h.id
        )).collect::<Vec<_>>().join("\n");
        c.send(&tid, &text).await.unwrap();
        let entries = entries_until(&c, &tid, |es| {
            let Some(i) = es.iter().rposition(|e| matches!(e, Entry::User(u) if u.text == text)) else { return false };
            told(&es[i..]).iter().flat_map(|n| n.helpers.iter().flatten()).count() >= 42
                && matches!(es.last(), Some(Entry::Agent(a)) if a.state == AgentEntryState::Done && !a.text.is_empty())
        }).await;
        let start = users(&entries).last().unwrap().at;
        let batch = &entries[entries.iter().rposition(|e| matches!(e, Entry::User(_))).unwrap()..];
        let ids: Vec<_> = told(batch).into_iter().flat_map(|n| n.helpers.iter().flatten()).map(|h| {
            assert_eq!(h.outcome, HelperOutcome::Finished);
            h.thread_id.clone().unwrap()
        }).collect();
        assert_eq!(ids.len(), 42);
        assert!(helpers.iter().all(|h| ids.contains(&h.id)));
        let Some(Entry::Agent(last)) = entries.last() else { unreachable!() };
        let mut cards = 0;
        for entry in &entries {
            let Entry::Agent(a) = entry else { continue };
            for s in a.steps.iter().filter(|s| s.thread.is_some()) {
                cards += 1;
                let at = s.result_at.as_ref().unwrap();
                assert!(s.started_at >= start && at.at <= last.at);
                assert_ne!(at.entry_id.as_deref(), Some(last.id.as_str()));
                assert_eq!(s.ms, Some(at.at - s.started_at));
            }
        }
        assert_eq!(cards, 42);
        engine.shutdown().await;
        return;
    }

    let mut h = Harness::new().await;
    let (c, _, _) = h.client().await;
    let text = (0..42).map(|i| format!(r#"tool: spawn_agent {{"text":"say hi {i}"}}"#)).collect::<Vec<_>>().join("\n");
    let tid = c.create_thread(create(None, Access::FullAccess, &text)).await.unwrap();
    entries_until(&c, &tid, |es| {
        told(es).iter().flat_map(|n| n.helpers.iter().flatten()).count() == 42
            && matches!(es.last(), Some(Entry::Agent(a)) if a.state == AgentEntryState::Done)
    }).await;
    h.shutdown().await;
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "reused_helpers_after_restart_report_before_the_final_reply"])
        .env(FIXTURE, h.home())
        .env("LUMEN_TEST_REUSE_PARENT", tid)
        .status().unwrap();
    assert!(status.success());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reused_helpers_synchronous_answer_needs_no_extra_wake() {
    let h = Harness::new().await;
    let (c, _, _) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, r#"tool: spawn_agent {"text":"say hi"}"#)).await.unwrap();
    entries_until(&c, &tid, |es| wake_reply(es).is_some()).await;
    let id = helpers_of(&c, &tid).await.remove(0).id;
    let ask = format!(r#"tool: ask_thread {{"threadId":"{id}","text":"say hi again","wait":true}}"#);
    c.send(&tid, &ask).await.unwrap();
    entries_until(&c, &tid, |es| {
        es.iter().any(|e| matches!(e, Entry::Agent(a) if a.state == AgentEntryState::Done && a.text.contains("thread-answer")))
    }).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let d = open(&c, &tid).await;
    assert_eq!(told(&d.entries).len(), 1);
    assert!(d.shell.waiting_on.is_none());
}
