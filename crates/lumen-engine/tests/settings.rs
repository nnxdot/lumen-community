//! Settings (docs/SETTINGS.md), through `lumen-client`: the defaults, setting and keeping them across a restart,
//! the computer's name, refusals that change nothing, ACP agents added and removed while the engine runs, and what
//! a paired device may see and change.

mod common;

use std::collections::BTreeMap;

use common::*;
use lumen_client::{Client, Error, Options, PairLink};
use lumen_proto::*;

fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn code(r: &Result<impl std::fmt::Debug, Error>) -> Option<ErrorCode> {
    match r {
        Err(Error::Api { code, .. }) => Some(*code),
        _ => None,
    }
}

async fn set(c: &Client, p: SettingsSetParams) -> Result<SettingsReply, Error> {
    c.call::<SettingsSet>(p).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_defaults_and_what_the_engine_is() {
    let h = Harness::new().await;
    let (c, snap, _ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == "settings"));
    let s = snap.settings.expect("the snapshot carries the settings");
    assert_eq!(s, Settings::default());
    assert_eq!(s.default_access, Access::AcceptEdits);
    let g = c.call::<SettingsGet>(Empty {}).await.unwrap();
    assert_eq!(g.settings, s);
    assert_eq!(g.about.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(g.about.protocol, PROTOCOL);
    assert_eq!(g.about.pid, std::process::id());
    assert_eq!(g.about.arch, std::env::consts::ARCH);
    assert!(!g.about.host_name.is_empty());
    assert_eq!(g.about.data_dir.as_deref(), Some(h.home().to_string_lossy().as_ref()));
    assert_eq!(g.acp, Some(vec![]));
    // The computer is listed by its host name while Settings gives it none.
    assert_eq!(snap.machines[0].name, g.about.host_name);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn settings_change_are_sent_and_kept_across_a_restart() {
    let mut h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let host = c.call::<SettingsGet>(Empty {}).await.unwrap().about.host_name;
    let r = set(
        &c,
        SettingsSetParams {
            default_agent: Some("fake".into()),
            default_models: Some(map(&[("fake", "thorough")])),
            default_efforts: Some(map(&[("fake", "high")])),
            default_access: Some(Access::FullAccess),
            default_worktree: Some(true),
            auto_archive: None,
            auto_done: None,
            machine_name: Some("  Sam's PC  ".into()),
            // TOOLS.md: "Let threads use Lumen" off, kept across the restart too.
            threads_use_lumen: Some(false),
            keep_awake: Some(false),
            // THEMES.md: Next, the default (tests/themes.rs keeps another).
            default_theme: Some(String::new()),
            threads_reach: None,
            reach_computers: None,
            reach_always: None,
            // r23-inbox: "Name new threads" off, kept across the restart too.
            name_threads: Some(false),
            utility_models: None,
            dictionary: None,
            // r26-helpers: "Helpers start at" Accept edits, kept across the restart too.
            helper_access: Some("acceptEdits".into()),
            favourites: None,
            list_orders: None,
            thread_folders: None,
        },
    )
    .await
    .unwrap();
    let want = Settings {
        default_agent: Some("fake".into()),
        default_models: map(&[("fake", "thorough")]),
        default_efforts: map(&[("fake", "high")]),
        default_access: Access::FullAccess,
        default_worktree: true,
        auto_archive: AutoArchive::Off,
        auto_done: None,
        machine_name: Some("Sam's PC".into()),
        threads_use_lumen: false,
        keep_awake: Some(false),
        default_theme: None,
        threads_reach: None,
        reach_computers: None,
        reach_always: vec![],
        name_threads: Some(false),
        utility_models: BTreeMap::new(),
        dictionary: vec![],
        helper_access: Some(Access::AcceptEdits),
        favourites: Favourites::default(),
        list_orders: ListOrders::default(),
        thread_folders: vec![],
    };
    assert_eq!(r.settings, want);
    let evs = ev.until(|e| matches!(e, Event::Settings(_))).await;
    assert!(
        evs.iter().any(|e| matches!(e, Event::Machines(m) if m.machines[0].name == "Sam's PC")),
        "the computer's new name is sent"
    );
    assert!(matches!(evs.last(), Some(Event::Settings(s)) if s.settings == want));
    // The same again changes nothing and sends nothing.
    set(&c, SettingsSetParams { default_worktree: Some(true), ..Default::default() }).await.unwrap();
    c.call::<Sync>(Empty {}).await.unwrap();
    assert!(!ev.drain().iter().any(|e| matches!(e, Event::Settings(_))));

    // After a restart: as they were, and the computer keeps its name.
    drop(c);
    h.shutdown().await;
    h.running = Some(engine_at(&h.home()).await);
    let (c, snap, mut ev) = h.client().await;
    assert_eq!(snap.settings.as_ref(), Some(&want));
    assert_eq!(snap.machines[0].name, "Sam's PC");
    // The host name is still the host's.
    assert_eq!(c.call::<SettingsGet>(Empty {}).await.unwrap().about.host_name, host);

    // Taking them back: "" for text, "" for a map's entry; the maps are merged.
    let r = set(
        &c,
        SettingsSetParams {
            default_agent: Some(String::new()),
            default_models: Some(map(&[("fake", ""), ("claude", "opus")])),
            machine_name: Some(String::new()),
            helper_access: Some(String::new()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(r.settings.default_agent, None);
    assert_eq!(r.settings.helper_access, None);
    assert_eq!(r.settings.default_models, map(&[("claude", "opus")]));
    assert_eq!(r.settings.default_efforts, map(&[("fake", "high")]));
    assert_eq!(r.settings.machine_name, None);
    let evs = ev.until(|e| matches!(e, Event::Settings(_))).await;
    assert!(evs.iter().any(|e| matches!(e, Event::Machines(m) if m.machines[0].name == host)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_wrong_field_changes_nothing() {
    let h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    let before = c.call::<SettingsGet>(Empty {}).await.unwrap().settings;
    let bad = [
        SettingsSetParams { default_agent: Some("nobody".into()), ..Default::default() },
        SettingsSetParams {
            default_worktree: Some(true),
            default_models: Some(map(&[("nobody", "x")])),
            ..Default::default()
        },
        SettingsSetParams {
            default_worktree: Some(true),
            default_efforts: Some(map(&[("fake", &"x".repeat(201))])),
            ..Default::default()
        },
        SettingsSetParams { default_worktree: Some(true), machine_name: Some("a\nb".into()), ..Default::default() },
        SettingsSetParams { default_worktree: Some(true), machine_name: Some("x".repeat(65)), ..Default::default() },
    ];
    for p in bad {
        let r = set(&c, p.clone()).await;
        assert_eq!(code(&r), Some(ErrorCode::BadRequest), "{p:?}");
    }
    // An unknown access level is refused by the engine too.
    let r = c.call_value("settings.set", serde_json::json!({"defaultAccess": "superuser"})).await;
    assert_eq!(code(&r), Some(ErrorCode::BadRequest));
    assert_eq!(c.call::<SettingsGet>(Empty {}).await.unwrap().settings, before);
    // 64 characters is the most.
    let r = set(&c, SettingsSetParams { machine_name: Some("é".repeat(64)), ..Default::default() }).await.unwrap();
    assert_eq!(r.settings.machine_name.as_deref().map(|n| n.chars().count()), Some(64));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acp_agents_come_and_go_while_the_engine_runs() {
    let tmp = TempDir::new("settings-acp");
    let standin = StandIn::new(tmp.path(), &["myagent"]);
    standin.script("myagent", serde_json::json!({"runs": []}));
    let mut h = Harness::with_agents(&standin, tmp).await;
    let (c, snap, mut ev) = h.client().await;
    assert!(!snap.agents.iter().any(|a| a.id.starts_with("acp:")));

    // One that is not there: listed, not installed.
    let r = c
        .call::<AcpPut>(AcpPutParams {
            id: "ghost".into(),
            command: "no-such-agent-anywhere".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(r.agent.id, "acp:ghost");
    assert!(!r.agent.installed);
    // One on the agents' path, with a key in its environment.
    let r = c
        .call::<AcpPut>(AcpPutParams {
            id: "mine".into(),
            name: Some("My Agent".into()),
            command: "myagent".into(),
            arguments: Some(vec!["--acp".into()]),
            env: Some(map(&[("MY_KEY", "s3cret-value")])),
            bot: None,
        })
        .await
        .unwrap();
    assert!(r.agent.installed);
    assert_eq!(r.agent.name, "My Agent");
    let evs =
        ev.until(|e| matches!(e, Event::Agents(a) if a.agents.iter().any(|x| x.id == "acp:mine" && x.installed))).await;
    let Some(Event::Agents(a)) = evs.last() else { unreachable!() };
    let ids: Vec<&str> = a.agents.iter().map(|x| x.id.as_str()).collect();
    assert_eq!(
        ids,
        ["claude", "codex", "cursor", "opencode", "antigravity", "muse", "pi", "devin", "harness", "acp:ghost", "acp:mine", "fake"],
        "ACP agents come before the demo agent"
    );

    // The file has the key; Settings shows only its name.
    let file = std::fs::read_to_string(h.home().join("acp-agents.json")).unwrap();
    assert!(file.contains("s3cret-value"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(h.home().join("acp-agents.json")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "readable by this user only");
    }
    let g = c.call::<SettingsGet>(Empty {}).await.unwrap();
    let text = serde_json::to_string(&g).unwrap();
    assert!(!text.contains("s3cret-value"), "{text}");
    let mine = g.acp.unwrap().into_iter().find(|x| x.id == "mine").unwrap();
    assert_eq!(mine.env, ["MY_KEY"]);
    assert_eq!(mine.arguments, ["--acp"]);

    // A replace without env keeps the environment; one with it replaces it.
    c.call::<AcpPut>(AcpPutParams { id: "mine".into(), command: "myagent".into(), ..Default::default() })
        .await
        .unwrap();
    assert!(std::fs::read_to_string(h.home().join("acp-agents.json")).unwrap().contains("s3cret-value"));
    // A thread can use it at once.
    let mut p = create(None, Access::Plan, "hello");
    p.agent_id = "acp:mine".into();
    assert!(c.create_thread(p).await.is_ok());

    // A default that names it is cleared when it goes.
    set(
        &c,
        SettingsSetParams {
            default_agent: Some("acp:ghost".into()),
            default_models: Some(map(&[("acp:ghost", "m")])),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    c.call::<AcpRemove>(IdParams { id: "ghost".into() }).await.unwrap();
    let evs = ev.until(|e| matches!(e, Event::Settings(s) if s.settings.default_agent.is_none())).await;
    assert!(evs.iter().any(|e| matches!(e, Event::Agents(a) if !a.agents.iter().any(|x| x.id == "acp:ghost"))));
    let g = c.call::<SettingsGet>(Empty {}).await.unwrap();
    assert!(g.settings.default_models.is_empty());
    assert_eq!(g.acp.unwrap().iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["mine"]);
    // Twice is not found; a bad id or command is refused.
    let r = c.call::<AcpRemove>(IdParams { id: "ghost".into() }).await;
    assert_eq!(code(&r), Some(ErrorCode::NotFound));
    for (id, cmd) in [("bad id!", "x"), ("", "x"), ("ok", ""), ("ok", "a\nb")] {
        let r = c.call::<AcpPut>(AcpPutParams { id: id.into(), command: cmd.into(), ..Default::default() }).await;
        assert_eq!(code(&r), Some(ErrorCode::BadRequest), "{id:?} {cmd:?}");
    }
    let r = c
        .call::<AcpPut>(AcpPutParams {
            id: "ok".into(),
            command: "x".into(),
            env: Some(map(&[("1BAD", "v")])),
            ..Default::default()
        })
        .await;
    assert_eq!(code(&r), Some(ErrorCode::BadRequest));

    // Entries the engine cannot read are kept as they are.
    let mut list: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(h.home().join("acp-agents.json")).unwrap()).unwrap();
    list.push(serde_json::json!({"id": "bad id!", "command": "x", "kept": true}));
    std::fs::write(h.home().join("acp-agents.json"), serde_json::to_string(&list).unwrap()).unwrap();
    c.call::<AcpPut>(AcpPutParams { id: "third".into(), command: "nothing-here".into(), ..Default::default() })
        .await
        .unwrap();
    assert!(std::fs::read_to_string(h.home().join("acp-agents.json")).unwrap().contains("\"kept\""));

    // After a restart the list is the file's.
    drop(c);
    h.shutdown().await;
    h.running = Some(
        lumen_engine::start(config(&h.home(), Some(standin.dir.clone().into_os_string())), Some(0)).await.unwrap(),
    );
    let (_c, snap, _ev) = h.client_for("acp:mine").await;
    let ids: Vec<&str> = snap.agents.iter().filter(|a| a.id.starts_with("acp:")).map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["acp:mine", "acp:third"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_at_work_cannot_be_replaced_or_removed() {
    let tmp = TempDir::new("settings-busy");
    let standin = StandIn::new(tmp.path(), &["slowagent"]);
    // initialize, session/new, then a prompt it answers only after a long while.
    standin.script(
        "slowagent",
        serde_json::json!({"runs": [[
            {"expect": "\"method\":\"initialize\"", "reply": {"agentCapabilities": {"loadSession": true}, "authMethods": []}},
            {"expect": "\"method\":\"session/", "reply": {"sessionId": "acp_1", "modes": {"currentModeId": "default", "availableModes": []}}},
            {"expect": "\"method\":\"session/prompt\""},
            {"sleep": 30000}
        ]]}),
    );
    let h = Harness::with_agents(&standin, tmp).await;
    let (c, _snap, mut ev) = h.client().await;
    c.call::<AcpPut>(AcpPutParams { id: "x".into(), command: "slowagent".into(), ..Default::default() }).await.unwrap();
    let mut p = create(None, Access::FullAccess, "work slowly");
    p.agent_id = "acp:x".into();
    let tid = c.create_thread(p).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Working)).await;
    let r = c.call::<AcpPut>(AcpPutParams { id: "x".into(), command: "other".into(), ..Default::default() }).await;
    assert_eq!(code(&r), Some(ErrorCode::Conflict));
    let r = c.call::<AcpRemove>(IdParams { id: "x".into() }).await;
    assert_eq!(code(&r), Some(ErrorCode::Conflict));
    assert!(std::fs::read_to_string(h.home().join("acp-agents.json")).unwrap().contains("slowagent"));
    // Once it is stopped it can go; its thread stays, and a message to it is refused.
    c.call::<ThreadStop>(IdParams { id: tid.clone() }).await.unwrap();
    ev.until_idle(&tid).await;
    c.call::<AcpRemove>(IdParams { id: "x".into() }).await.unwrap();
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    assert!(snap.threads.iter().any(|t| t.id == tid));
    let r = c.send(&tid, "again").await;
    assert!(r.is_err(), "{r:?}");
}

/// A device paired on loopback: what it gets and what it may change.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guest_sees_less_and_changes_nothing_and_a_member_device_may_do_all() {
    let tmp = TempDir::new("settings-remote");
    let mut cfg = config(&tmp.path().join("home"), None);
    cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
    cfg.remote_port = Some(0);
    let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
    let h = Harness { tmp, running: Some(running) };
    let (local, _snap, _ev) = h.client().await;
    local.call::<RemoteSet>(RemoteSetParams { enabled: Some(true), relay: None }).await.unwrap();
    let pair = |guest: bool| {
        let local = local.clone();
        async move {
            let st = if guest {
                local.call::<RemotePairGuest>(Default::default()).await.unwrap()
            } else {
                local.call::<RemotePairStart>(Empty {}).await.unwrap()
            };
            let mut link = PairLink::parse(&st.pairing.as_ref().unwrap().link).unwrap();
            link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
            let dev = DeviceHello { name: "Fold".into(), os: DeviceOs::Android };
            Client::pair_with(link, dev, Options { client_name: "phone".into(), ..Options::default() }).await.unwrap()
        }
    };
    // The guest's conversation view does not include the owner's settings.
    let (d, _p, snap, _rx) = pair(true).await;
    assert!(snap.settings.is_none());
    assert_eq!(code(&d.call::<SettingsGet>(Empty {}).await), Some(ErrorCode::Unauthorized));
    let r = set(&d, SettingsSetParams { default_worktree: Some(true), ..Default::default() }).await;
    assert_eq!(code(&r), Some(ErrorCode::Unauthorized));
    let r = d.call::<AcpPut>(AcpPutParams { id: "x".into(), command: "x".into(), ..Default::default() }).await;
    assert_eq!(code(&r), Some(ErrorCode::Unauthorized));
    // A device of the set (SET.md, "linked is linked"): the whole computer, Full access as the default included.
    let (m, _p, _snap, _rx) = pair(false).await;
    let g = m.call::<SettingsGet>(Empty {}).await.unwrap();
    assert!(g.about.data_dir.is_some() && g.acp.is_some());
    let r =
        set(&m, SettingsSetParams { default_access: Some(Access::FullAccess), ..Default::default() }).await.unwrap();
    assert_eq!(r.settings.default_access, Access::FullAccess);
    assert_eq!(local.call::<SettingsGet>(Empty {}).await.unwrap().settings.default_access, Access::FullAccess);
    // r23-dictionary: her phone adds to the computer's dictionary, and the computer has it.
    let words = vec![DictWord { word: "Codex".into(), sounds: vec!["co-decks".into()] }];
    let r = set(&m, SettingsSetParams { dictionary: Some(words.clone()), ..Default::default() }).await.unwrap();
    assert_eq!(r.settings.dictionary, words);
    assert_eq!(local.call::<SettingsGet>(Empty {}).await.unwrap().settings.dictionary, words);
    let r = set(&d, SettingsSetParams { dictionary: Some(vec![]), ..Default::default() }).await;
    assert_eq!(code(&r), Some(ErrorCode::Unauthorized), "a guest's phone changes nothing");
}

fn dw(word: &str, sounds: &[&str]) -> DictWord {
    DictWord { word: word.into(), sounds: sounds.iter().map(|s| s.to_string()).collect() }
}

/// r23-dictionary: her own words are kept as given (trimmed, a word given twice once), sent to every connection,
/// kept across a restart, set from a paired device too, and a wrong entry changes nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn her_dictionary_is_kept_sent_and_checked() {
    let mut h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == "dictionary"));
    assert!(snap.settings.as_ref().unwrap().dictionary.is_empty());
    let r = set(
        &c,
        SettingsSetParams {
            dictionary: Some(vec![
                dw("  Codex ", &["co-decks", " code   x "]),
                dw("Certael", &[]),
                dw("codex", &["kodex", "Co-Decks"]),
            ]),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let want = vec![dw("Codex", &["co-decks", "code x", "kodex"]), dw("Certael", &[])];
    assert_eq!(r.settings.dictionary, want);
    let evs = ev.until(|e| matches!(e, Event::Settings(_))).await;
    assert!(matches!(evs.last(), Some(Event::Settings(s)) if s.settings.dictionary == want));

    // Wrong entries: nothing changes.
    for bad in [
        vec![dw("", &[])],
        vec![dw("two\nlines", &[])],
        vec![dw(&"x".repeat(61), &[])],
        vec![dw("Codex", &["a", "b", "c", "d", "e", "f"])],
        (0..301).map(|i| dw(&format!("w{i}"), &[])).collect(),
    ] {
        let r = set(&c, SettingsSetParams { dictionary: Some(bad), ..Default::default() }).await;
        assert_eq!(code(&r), Some(ErrorCode::BadRequest), "{r:?}");
    }
    assert_eq!(c.call::<SettingsGet>(Empty {}).await.unwrap().settings.dictionary, want);

    // Across a restart.
    drop(c);
    h.shutdown().await;
    h.running = Some(engine_at(&h.home()).await);
    let (c, snap, _ev) = h.client().await;
    assert_eq!(snap.settings.as_ref().unwrap().dictionary, want);
    // Emptied.
    let r = set(&c, SettingsSetParams { dictionary: Some(vec![]), ..Default::default() }).await.unwrap();
    assert!(r.settings.dictionary.is_empty());
}
