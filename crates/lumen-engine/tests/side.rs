//! Side chats, second opinions and gists (PROTOCOL-2.md, "Side chats and second opinions" and "Sharing a thread";
//! THREAD-28, THREAD-29, THREAD-31). Through `lumen-client`, against an engine with the fake agent (which answers with
//! what it was given) and the stand-in installed as `gh`. GitHub is never called.

mod common;

use common::*;
use lumen_client::{Error, PairLink};
use lumen_proto::*;
use serde_json::json;

async fn detail(c: &lumen_client::Client, tid: &str) -> ThreadDetail {
    c.call::<ThreadOpen>(ThreadOpenParams { id: tid.into(), limit: None }).await.unwrap()
}

/// Until the side thread's run has gone from working to idle, by its `side` events.
async fn until_side_ends(ev: &mut Events, sid: &str) -> Vec<Event> {
    let mut seen = ev.until(|e| matches!(e, Event::Side(s) if s.side.id == sid && s.side.run == RunState::Working)).await;
    seen.extend(ev.until(|e| matches!(e, Event::Side(s) if s.side.id == sid && s.side.run == RunState::Idle)).await);
    seen
}

fn agent_texts(d: &ThreadDetail) -> Vec<String> {
    d.entries
        .iter()
        .filter_map(|e| match e {
            Entry::Agent(a) => Some(a.text.clone()),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_side_chat_asks_about_the_thread_without_entering_it() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_SIDE_CHATS));
    let tid = c.create_thread(create(None, Access::FullAccess, "first words about uploads")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    let before = detail(&c, &tid).await;

    let side = c.call::<SideOpen>(SideOpenParams { thread_id: tid.clone(), fresh: false }).await.unwrap().side;
    assert_eq!(side.side_of, Some(SideOf { thread_id: tid.clone(), kind: SideKind::Chat, entry_id: None, machine_id: None }));
    assert_eq!((side.access, side.agent_id.as_str(), side.title.as_str()), (Access::Plan, "fake", "Side chat"));
    // Asked again, the same one.
    let again = c.call::<SideOpen>(SideOpenParams { thread_id: tid.clone(), fresh: false }).await.unwrap().side;
    assert_eq!(again.id, side.id);
    // Never in the lists.
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    assert!(snap.threads.iter().all(|t| t.id != side.id));

    c.open_thread(&side.id).await.unwrap();
    c.send(&side.id, "why uploads?").await.unwrap();
    let evs = until_side_ends(&mut ev, &side.id).await;
    // Its shell went out as `side`, never as `shell`.
    assert!(!evs.iter().any(|e| matches!(e, Event::Shell(s) if s.thread.id == side.id)));
    let d = detail(&c, &side.id).await;
    let said = agent_texts(&d).join("\n");
    // The fake agent answers with the first 300 characters it was given. It forks its own sessions, so the side chat
    // started on a fork of the thread's session (it knows the thread) and was told only what it is; the briefing
    // with the conversation, for an agent that cannot fork, is side.rs's unit test.
    let fake = snap.agents.iter().find(|a| a.id == "fake").unwrap();
    assert!(fake.can.contains(&AgentAbility::Fork));
    // r23-inbox: the thread may have been named meanwhile ("First words about uploads", naming.rs).
    assert!(said.to_lowercase().contains("side chat beside the thread \u{201c}first words about uploads\u{201d}"), "{said}");
    assert!(!said.contains("The thread so far"), "{said}");
    // The thread is as it was.
    assert_eq!(detail(&c, &tid).await.entries.len(), before.entries.len());
    // A second question is not briefed again where it has its own session (the fake names none, so it is).
    let listed = c.call::<SideList>(SideListParams { thread_id: tid.clone() }).await.unwrap().sides;
    assert_eq!(listed.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), [side.id.as_str()]);
    // R29 (138): titled with the first words asked in it.
    assert_eq!(listed[0].title, "why uploads?");

    // Only this chat changes level. The parent remains at its own level.
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_SIDE_ACCESS));
    for access in [Access::AcceptEdits, Access::Plan] {
        c.call::<ThreadUpdate>(ThreadUpdateParams { id: side.id.clone(), access: Some(access), ..Default::default() }).await.unwrap();
        assert_eq!(c.open_thread(&side.id).await.unwrap().shell.access, access);
        assert_eq!(c.open_thread(&tid).await.unwrap().shell.access, Access::FullAccess);
    }
    // R29 (137): its agent may change as a thread's does (only the fake agent is here: the same one, and one that is
    // not installed, which is refused as for a thread, not as a side chat).
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_SIDE_CHATS_KEPT));
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: side.id.clone(), agent_id: Some("fake".into()), ..Default::default() }).await.unwrap();
    let who = c.call::<ThreadUpdate>(ThreadUpdateParams { id: side.id.clone(), agent_id: Some("nobody".into()), ..Default::default() }).await;
    assert!(matches!(&who, Err(Error::Api { code, .. }) if *code != ErrorCode::Conflict), "{who:?}");
    let nested = c.call::<SideOpen>(SideOpenParams { thread_id: side.id.clone(), fresh: false }).await;
    assert!(matches!(nested, Err(Error::Api { code: ErrorCode::Conflict, .. })));
    let fork = c.call::<ThreadFork>(ThreadForkParams { id: side.id.clone(), entry_id: None }).await;
    assert!(matches!(fork, Err(Error::Api { code: ErrorCode::Conflict, .. })));

    // R29 (138): fresh, a new one, and the one before kept (something was said in it); asked again, the newest.
    let fresh = c.call::<SideOpen>(SideOpenParams { thread_id: tid.clone(), fresh: true }).await.unwrap().side;
    assert_ne!(fresh.id, side.id);
    let again = c.call::<SideOpen>(SideOpenParams { thread_id: tid.clone(), fresh: false }).await.unwrap().side;
    assert_eq!(again.id, fresh.id);
    let listed = c.call::<SideList>(SideListParams { thread_id: tid.clone() }).await.unwrap().sides;
    assert_eq!(listed.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), [side.id.as_str(), fresh.id.as_str()]);
    assert!(detail(&c, &side.id).await.entries.len() >= 2);
    // A new one in place of one where nothing was said: that one goes.
    let third = c.call::<SideOpen>(SideOpenParams { thread_id: tid.clone(), fresh: true }).await.unwrap().side;
    ev.until(|e| matches!(e, Event::SideGone(g) if g.id == fresh.id && g.thread_id == tid)).await;
    let r = c.call::<ThreadOpen>(ThreadOpenParams { id: fresh.id.clone(), limit: None }).await;
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::NotFound, .. })));
    let fresh = third;

    // Deleting the thread takes its side chat with it.
    c.call::<ThreadDelete>(IdParams { id: tid.clone() }).await.unwrap();
    ev.until(|e| matches!(e, Event::SideGone(g) if g.id == fresh.id)).await;
    let gone = c.call::<SideList>(SideListParams { thread_id: tid.clone() }).await;
    assert!(matches!(gone, Err(Error::Api { code: ErrorCode::NotFound, .. })));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_opinion_reads_the_reply_and_shows_under_it() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_OPINIONS));
    let tid = c.create_thread(create(None, Access::FullAccess, "make the cache faster")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    let d = detail(&c, &tid).await;
    let reply = d.entries.iter().rev().find_map(|e| match e {
        Entry::Agent(a) => Some(a.clone()),
        _ => None,
    });
    let reply = reply.unwrap();

    // Only the fake agent is installed: the same agent, in a session of its own.
    let op = c.call::<SideOpinion>(SideOpinionParams { thread_id: tid.clone(), ..Default::default() }).await.unwrap().side;
    assert_eq!(op.side_of, Some(SideOf { thread_id: tid.clone(), kind: SideKind::Opinion, entry_id: Some(reply.id.clone()), machine_id: None }));
    assert_eq!(op.access, Access::Plan);
    assert!(op.title.ends_with("second opinion"), "{}", op.title);
    c.open_thread(&op.id).await.unwrap();
    let evs = until_side_ends(&mut ev, &op.id).await;
    assert!(evs.iter().all(|e| !matches!(e, Event::Alert(_))), "an opinion raises no notice");
    let od = detail(&c, &op.id).await;
    // It shows a short question; its agent was given the whole prompt with the question and the reply.
    let Entry::User(u) = &od.entries[0] else { panic!("a question first") };
    assert_eq!(u.text, "What do you think of this reply?");
    let said = agent_texts(&od).join("\n");
    assert!(said.contains("Second opinion, in Lumen") && said.contains("make the cache faster"), "{said}");
    // Listed beside the thread with the reply it read.
    let sides = c.call::<SideList>(SideListParams { thread_id: tid.clone() }).await.unwrap().sides;
    assert_eq!(sides.len(), 1);
    // The thread itself has no new entry.
    assert_eq!(detail(&c, &tid).await.entries.len(), d.entries.len());

    // A reply that is not there, and an agent that is not.
    let none = c
        .call::<SideOpinion>(SideOpinionParams { thread_id: tid.clone(), entry_id: Some("e-nope".into()), ..Default::default() })
        .await;
    assert!(matches!(none, Err(Error::Api { code: ErrorCode::NotFound, .. })));
    let who = c
        .call::<SideOpinion>(SideOpinionParams { thread_id: tid.clone(), agent_id: Some("nobody".into()), ..Default::default() })
        .await;
    assert!(matches!(who, Err(Error::Api { .. })));
    let level = c.call::<ThreadUpdate>(ThreadUpdateParams { id: op.id.clone(), access: Some(Access::AcceptEdits), ..Default::default() }).await;
    assert!(matches!(level, Err(Error::Api { code: ErrorCode::Conflict, .. })));
    // R29 (137): a second opinion keeps its agent.
    let up = c.call::<ThreadUpdate>(ThreadUpdateParams { id: op.id.clone(), agent_id: Some("fake".into()), ..Default::default() }).await;
    assert!(matches!(up, Err(Error::Api { code: ErrorCode::Conflict, .. })), "{up:?}");

    // side.remove takes it away.
    c.call::<SideRemove>(IdParams { id: op.id.clone() }).await.unwrap();
    ev.until(|e| matches!(e, Event::SideGone(g) if g.id == op.id)).await;
    assert!(c.call::<SideList>(SideListParams { thread_id: tid.clone() }).await.unwrap().sides.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_thread_shared_as_a_secret_gist_then_updated() {
    let tmp = TempDir::new("gist");
    let standin = StandIn::new(tmp.path(), &["gh"]);
    standin.script(
        "gh",
        json!({"runs": [
            [{"out": "github.com\n  ✓ Logged in to github.com account test"}, {"exit": 0}],
            [{"waitEof": true}, {"out": {"id": "g1abc", "html_url": "https://gist.github.com/test/g1abc", "public": false}}, {"exit": 0}],
            [{"waitEof": true}, {"out": {"id": "g1abc", "html_url": "https://gist.github.com/test/g1abc", "public": false}}, {"exit": 0}],
        ]}),
    );
    let h = Harness::with_agents(&standin, tmp).await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_GIST));
    let tid = c.create_thread(create(None, Access::Plan, "ask-secret for the gist")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Secret(p) = ev.until_pending(&tid).await else { panic!("a secret") };
    let value = "sk_test_51HqGistNeverShows";
    c.answer(PendingAnswerParams { id: p.id, secret: Some(value.into()), ..Default::default() }).await.unwrap();
    ev.until_idle(&tid).await;

    let g = c.call::<ThreadGist>(ThreadGistParams { id: tid.clone(), public: false }).await.unwrap();
    assert_eq!((g.url.as_str(), g.public, g.updated), ("https://gist.github.com/test/g1abc", false, false));
    assert_eq!(standin.argv("gh", 1), ["api", "--method", "POST", "/gists", "--input", "-"]);
    let sent: Vec<String> = standin.log("gh").iter().filter_map(|e| e["stdin"].as_str().map(str::to_string)).collect();
    let body: serde_json::Value = serde_json::from_str(&sent.join("\n")).unwrap();
    assert_eq!(body["public"], false);
    let md = body["files"].as_object().unwrap().values().next().unwrap()["content"].as_str().unwrap().to_string();
    assert!(md.contains("ask-secret for the gist") && md.contains("[hidden]"), "{md}");
    assert!(!sent.join("\n").contains(value), "the secret went to GitHub");

    // Again: the same gist, updated.
    let g2 = c.call::<ThreadGist>(ThreadGistParams { id: tid.clone(), public: false }).await.unwrap();
    assert!(g2.updated);
    assert_eq!(standin.argv("gh", 2), ["api", "--method", "PATCH", "/gists/g1abc", "--input", "-"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_gh_a_gist_says_why() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    let r = c.call::<ThreadGist>(ThreadGistParams { id: tid, public: false }).await;
    assert!(matches!(&r, Err(Error::Api { code: ErrorCode::Unavailable, message }) if message.contains("gh")), "{r:?}");
}

/// SET.md: a guest's rights stay as they were. It may use the thread, never its side chat: no `side.*`, no `side`
/// events, and no thread method on a side thread's id.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guest_never_sees_or_uses_a_side_chat() {
    use lumen_client::{Client, Options};
    let tmp = TempDir::new("side-guest");
    let mut cfg = config(&tmp.path().join("home"), None);
    cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
    cfg.remote_port = Some(0);
    let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
    let h = Harness { tmp, running: Some(running) };
    let (local, _snap, mut ev) = h.client().await;
    local.call::<RemoteSet>(RemoteSetParams { enabled: Some(true), relay: None }).await.unwrap();
    let tid = local.create_thread(create(None, Access::Auto, "first words")).await.unwrap();
    local.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    let side = local.call::<SideOpen>(SideOpenParams { thread_id: tid.clone(), fresh: false }).await.unwrap().side;

    let hidden = RemotePairGuestParams { thread_id: Some(side.id.clone()) };
    assert!(local.call::<RemotePairGuest>(hidden).await.is_err());
    let st = local.call::<RemotePairGuest>(Default::default()).await.unwrap();
    let mut link = PairLink::parse(&st.pairing.as_ref().unwrap().link).unwrap();
    link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
    let dev = DeviceHello { name: "Someone's phone".into(), os: DeviceOs::Android };
    let (g, _p, snap, mut grx) = Client::pair_with(link, dev, Options { client_name: "phone".into(), ..Options::default() }).await.unwrap();
    assert!(snap.threads.iter().any(|t| t.id == tid) && snap.threads.iter().all(|t| t.side_of.is_none()));
    g.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap();
    let r = g.call::<SideOpen>(SideOpenParams { thread_id: tid.clone(), fresh: false }).await;
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::Unauthorized, .. })), "{r:?}");
    let r = g.call::<ThreadOpen>(ThreadOpenParams { id: side.id.clone(), limit: None }).await;
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::Unauthorized, .. })), "{r:?}");
    let r = g.call::<ThreadSend>(ThreadSendParams::new(&side.id, "hello")).await;
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::Unauthorized, .. })), "{r:?}");
    // The owner asks in it: the guest, with the thread open, hears nothing of it.
    local.open_thread(&side.id).await.unwrap();
    local.send(&side.id, "why?").await.unwrap();
    until_side_ends(&mut ev, &side.id).await;
    local.send(&tid, "more words").await.unwrap();
    let mut heard = vec![];
    let t0 = std::time::Instant::now();
    while t0.elapsed() < std::time::Duration::from_secs(5) {
        match tokio::time::timeout(std::time::Duration::from_millis(200), grx.recv()).await {
            Ok(Some(lumen_client::ClientEvent::Event { event, .. })) => {
                let idle = matches!(&event, Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Idle);
                heard.push(event);
                if idle {
                    break;
                }
            }
            Ok(None) => break,
            _ => {}
        }
    }
    assert!(heard.iter().any(|e| e.thread_id() == Some(tid.as_str())), "the guest hears its thread");
    assert!(!heard.iter().any(|e| matches!(e, Event::Side(_) | Event::SideGone(_))), "a side event reached a guest");
    assert!(!heard.iter().any(|e| e.thread_id() == Some(side.id.as_str())), "the side chat's entries reached a guest");
}
