//! Themes (docs/THEMES.md): the format's checks and their words, versions kept and restored, the computer's default,
//! the files on disk across a restart, Lumen's `theme` tool for an agent (the Demo agent, at Plan and Auto-edit, with
//! a device's live check played by the test), and two linked computers sharing their themes. Stand-ins only.

mod common;

use std::{path::PathBuf, time::Duration};

use common::*;
use lumen_client::{Client, Options, PairLink};
use lumen_engine::{Running, set::LinkState};
use lumen_proto::*;
use serde_json::{Value, json};

/// Next's file, as a new theme with an id and a name of its own and the changes given.
fn theme(id: &str, name: &str, light: &[(&str, &str)]) -> Theme {
    let mut t = base_theme().clone();
    t.id = id.into();
    t.name = name.into();
    t.by = ThemeBy::Person;
    t.modes.light.clear();
    t.modes.dark.clear();
    for (k, v) in light {
        t.modes.light.insert((*k).into(), (*v).into());
    }
    t
}

async fn save(c: &Client, t: Theme) -> Result<ThemeKept, String> {
    c.call::<ThemeSave>(ThemeSaveParams { theme: t, note: None }).await.map(|r| r.theme).map_err(|e| e.to_string())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn themes_are_checked_kept_with_versions_restored_and_kept_across_a_restart() {
    let mut h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_THEMES));
    // Built in: Next first, and the default.
    let l = c.call::<ThemeList>(Empty {}).await.unwrap();
    assert_eq!(l.themes[0].theme.id, "lumen");
    assert_eq!(l.themes[0].theme.name, "Next");
    assert!(l.themes[0].builtin);
    assert_eq!(l.default_theme, "lumen");

    // Saved, then a version more, then the first put back as a third.
    let v1 = save(&c, theme("paper", "Paper", &[("acc", "#2459b8")])).await.unwrap();
    assert_eq!((v1.version, v1.saved_by), (1, ThemeBy::Person));
    assert!(ev.until(|e| matches!(e, Event::Theme(t) if t.theme.version == 1)).await.len() >= 1);
    let v2 = save(&c, theme("paper", "Paper", &[("acc", "#7a3e8e")])).await.unwrap();
    assert_eq!(v2.version, 2);
    let same = save(&c, theme("paper", "Paper", &[("acc", "#7a3e8e")])).await.unwrap();
    assert_eq!(same.version, 2, "the same again is no new version");
    let g = c.call::<ThemeGet>(ThemeGetParams { id: "paper".into(), version: None }).await.unwrap();
    assert_eq!(g.history.iter().map(|v| v.version).collect::<Vec<_>>(), vec![2, 1]);
    let old = c.call::<ThemeGet>(ThemeGetParams { id: "paper".into(), version: Some(1) }).await.unwrap();
    assert_eq!(old.theme.theme.modes.light["acc"], "#2459b8");
    let v3 = c.call::<ThemeRestore>(ThemeRestoreParams { id: "paper".into(), version: 1 }).await.unwrap().theme;
    assert_eq!((v3.version, v3.note.as_deref()), (3, Some("Restored version 1")));
    assert_eq!(v3.theme.modes.light["acc"], "#2459b8");

    // Refused, with every reason, in words an agent can act on.
    let mut bad = theme("bad", "Bad", &[("tx", "#f7f5f1"), ("nosuch", "#000"), ("m1", "teal")]);
    // Round 17: a Google Fonts family by its name is taken (the engine fetches it); this name can be no family.
    bad.fonts.body = "Comic_Sans".into();
    bad.shape.radius = 3.0;
    bad.css = Some(".k { position: absolute } .k { background: url(x.png) }".into());
    let e = save(&c, bad).await.unwrap_err();
    for want in ["not saved", "nosuch is not a token", "\"teal\" is not a colour", "Comic_Sans", "shape.radius", "url("]
    {
        assert!(e.contains(want), "{want} in {e}");
    }
    let mut low = theme("low", "Low", &[("tx", "#d8d4cc")]);
    let e = save(&c, low.clone()).await.unwrap_err();
    assert!(e.contains("In light, tx on g is") && e.contains("4.5:1"), "{e}");
    // Round 17: all of it in one answer: numbered, Lumen's rule in words, and a colour that would read.
    assert!(e.contains("to fix, all of them listed here") && e.contains("1. In light") && e.contains("Lumen keeps text readable"), "{e}");
    assert!(e.contains("For example modes.light.tx \"#") && e.contains("theme check takes the same fields"), "{e}");
    low.modes.light.clear();
    low.css = Some(".k { position: absolute }".into());
    let e = save(&c, low).await.unwrap_err();
    assert!(e.contains("never where they are"), "{e}");
    // Built-in themes are never written or deleted.
    assert!(save(&c, theme("lumen", "Mine", &[])).await.unwrap_err().contains("built-in"));
    assert!(c.call::<ThemeDelete>(IdParams { id: "lumen".into() }).await.is_err());

    // The computer's default: every device hears it on the settings event.
    let u = c.call::<ThemeUse>(ThemeUseParams { id: "paper".into() }).await.unwrap();
    assert_eq!(u.default_theme, "paper");
    ev.until(|e| matches!(e, Event::Settings(s) if s.settings.default_theme.as_deref() == Some("paper"))).await;
    assert!(c.call::<ThemeUse>(ThemeUseParams { id: "nosuch".into() }).await.is_err());
    // A live check's report is taken (nothing waits on it here).
    c.call::<ThemeReport>(ThemeReportParams { id: "paper".into(), version: 3, problems: vec![] }).await.unwrap();

    // At most 50 versions are kept.
    for i in 0..55 {
        save(&c, theme("many", "Many", &[("acc", &format!("#0f6b{:02x}", i))])).await.unwrap();
    }
    let g = c.call::<ThemeGet>(ThemeGetParams { id: "many".into(), version: None }).await.unwrap();
    assert_eq!(g.history.len(), THEME_VERSIONS_KEPT);
    assert_eq!((g.history[0].version, g.history.last().unwrap().version), (55, 6));

    // Kept on disk, a plain theme file, and read again after a restart.
    let file = h.home().join("themes").join("paper.json");
    let on_disk: Theme = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(on_disk, v3.theme);
    drop(c);
    h.shutdown().await;
    let again = engine_at(&h.home()).await;
    let opts = Options { home: Some(h.home()), client_name: "test".into(), ..Options::default() };
    let (c, _, rx) = Client::connect(opts).await.expect("client connects");
    let mut ev = Events(rx);
    let l = c.call::<ThemeList>(Empty {}).await.unwrap();
    assert_eq!(l.default_theme, "paper");
    assert!(l.themes.iter().any(|k| k.theme.id == "paper" && k.version == 3));
    // Deleting the default theme takes the computer back to Next.
    c.call::<ThemeDelete>(IdParams { id: "paper".into() }).await.unwrap();
    ev.until(|e| matches!(e, Event::ThemeGone(g) if g.id == "paper")).await;
    assert_eq!(c.call::<ThemeList>(Empty {}).await.unwrap().default_theme, "lumen");
    assert!(!file.exists());
    again.shutdown().await;
}

/// The text of a thread's last reply.
async fn reply(c: &Client, tid: &str) -> String {
    let d = c.open_thread(tid).await.unwrap();
    d.entries
        .iter()
        .rev()
        .find_map(|e| if let Entry::Agent(a) = e { Some(a.text.clone()) } else { None })
        .expect("a reply")
}

/// Plays a device while a thread's run uses the theme tool: each new version and each new default is put on "its
/// page" and checked, and the check says `problems` for a version whose light `acc` is `fail_acc`.
async fn device_checks(c: &Client, ev: &mut Events, tid: &str, fail_acc: &str) {
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Working)).await;
    loop {
        let evs = ev
            .until(|e| match e {
                Event::Theme(_) | Event::Settings(_) => true,
                Event::Shell(s) => s.thread.id == tid && matches!(s.thread.run, RunState::Idle | RunState::Failed),
                _ => false,
            })
            .await;
        let shown = match evs.last() {
            Some(Event::Theme(t)) => Some(t.theme.clone()),
            Some(Event::Settings(s)) => {
                let id = s.settings.default_theme.clone().unwrap_or_else(|| "lumen".into());
                c.call::<ThemeGet>(ThemeGetParams { id, version: None }).await.ok().map(|g| g.theme)
            }
            _ => return,
        };
        if let Some(k) = shown {
            let problems = if k.theme.modes.light.get("acc").map(String::as_str) == Some(fail_acc) {
                vec!["The key “Send” is hidden: it was 40 by 28 px and is 0 by 0 now.".to_string()]
            } else {
                vec![]
            };
            c.call::<ThemeReport>(ThemeReportParams { id: k.theme.id.clone(), version: k.version, problems })
                .await
                .unwrap();
        }
    }
}

fn calls(lines: &[Value]) -> String {
    lines.iter().map(|v| format!("tool: theme {v}")).collect::<Vec<_>>().join("\n")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_theme_tool_lists_and_gets_at_plan_and_changes_the_look_from_auto_edit() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    // At Plan: list and get, and nothing else.
    let plan = calls(&[
        json!({"action": "list"}),
        json!({"action": "get", "id": "lumen"}),
        json!({"action": "create", "name": "Sea", "theme": {"modes": {"light": {"acc": "#2459b8"}}}}),
    ]);
    let tid = c.create_thread(create(None, Access::Plan, &plan)).await.unwrap();
    ev.until_idle(&tid).await;
    let text = reply(&c, &tid).await;
    assert!(text.contains("Next (id lumen), in use"), "{text}");
    assert!(text.contains("Theme lumen version 1"), "{text}");
    assert!(text.contains("**theme** (refused): Your level (plan) does not allow changing how Lumen looks"), "{text}");
    assert_eq!(c.call::<ThemeList>(Empty {}).await.unwrap().themes.len(), builtin_themes().len(), "Plan made nothing");

    // At Auto-edit: made and put on (the device's check passes); a change that fails the format's checks says why; a
    // change a device refuses is put back; one version back; the look before.
    let edit = calls(&[
        json!({"action": "create", "name": "Sea", "use": true, "theme": {"modes": {"light": {"acc": "#2459b8"}}, "shape": {"radius": 0}}}),
        json!({"action": "update", "id": "sea", "theme": {"modes": {"light": {"tx": "#eeeeee"}}}}),
        json!({"action": "update", "id": "sea", "theme": {"modes": {"light": {"acc": "#7a3e8e"}}}}),
        json!({"action": "update", "id": "sea", "theme": {"rules": "hairline"}}),
        json!({"action": "undo", "id": "sea"}),
        json!({"action": "update", "id": "lumen", "theme": {"rules": "hairline"}}),
        json!({"action": "undo"}),
    ]);
    let tid = c.create_thread(create(None, Access::AcceptEdits, &edit)).await.unwrap();
    device_checks(&c, &mut ev, &tid, "#7a3e8e").await;
    let text = reply(&c, &tid).await;
    let parts: Vec<&str> = text.split("**theme**").skip(1).collect();
    assert_eq!(parts.len(), 7, "{text}");
    assert!(
        parts[0].contains("Made theme Sea (id sea), version 1") && parts[0].contains("passed the live check"),
        "{}",
        parts[0]
    );
    assert!(parts[1].contains("(refused)") && parts[1].contains("In light, tx on g is"), "{}", parts[1]);
    assert!(
        parts[2].contains("A device refused it")
            && parts[2].contains("“Send” is hidden")
            && parts[2].contains("Version 1 is back"),
        "{}",
        parts[2]
    );
    assert!(parts[3].contains("Saved theme Sea as version 4"), "{}", parts[3]);
    assert!(parts[4].contains("back to version 3"), "{}", parts[4]);
    assert!(parts[5].contains("(refused)") && parts[5].contains("built in"), "{}", parts[5]);
    assert!(parts[6].contains("back to the look before: lumen"), "{}", parts[6]);
    let g = c.call::<ThemeGet>(ThemeGetParams { id: "sea".into(), version: None }).await.unwrap();
    assert_eq!(g.theme.theme.by, ThemeBy::Agent);
    assert_eq!(g.theme.theme.shape.radius, 0.0);
    assert_eq!(g.theme.theme.rules, ThemeRules::None, "undone");
    assert_eq!(g.theme.theme.modes.light["acc"], "#2459b8", "the refused version was put back");
    assert!(g.history.iter().any(|v| v.note.as_deref().is_some_and(|n| n.starts_with("Made by"))), "{:?}", g.history);
    assert_eq!(c.call::<ThemeList>(Empty {}).await.unwrap().default_theme, "lumen");
}

/// Round 28 (item 119; Sam: "agents should be able to edit themes as long as its not a built-in one"): an agent
/// changes, renames and deletes any theme that is not built in, whoever made it (hers, saved in the app; one an agent
/// made; one adopted from a file in the themes folder), sets the new effort colours and fill motion, and deleting the
/// theme in use puts Next back first and says so. Built-in themes are refused with words that say to make one from
/// them; Plan may not delete.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_edits_renames_and_deletes_any_theme_that_is_not_built_in() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    save(&c, theme("hers", "Hers", &[("acc", "#2459b8")])).await.unwrap();
    let dir = h.home().join("themes");
    std::fs::create_dir_all(&dir).unwrap();
    let mut file = theme("from-file", "From a file", &[("acc", "#7a3e8e")]);
    file.by = ThemeBy::Agent;
    std::fs::write(dir.join("from-file.json"), serde_json::to_string_pretty(&file).unwrap()).unwrap();

    let edit = calls(&[
        json!({"action": "list"}),
        json!({"action": "update", "id": "hers", "name": "Hers, renamed", "theme": {"fillMotion": "grain", "modes": {"light": {"effort-1": "#0b3d91", "effort-2": "#0b3d91", "effort-3": "#0b3d91", "effort-word": "#ffffff"}}}}),
        json!({"action": "update", "id": "from-file", "theme": {"rules": "hairline"}}),
        json!({"action": "create", "name": "Made", "theme": {"fillMotion": "sparkle"}}),
        json!({"action": "update", "id": "made", "name": "Made again"}),
        json!({"action": "use", "id": "hers"}),
        json!({"action": "delete", "id": "hers"}),
        json!({"action": "delete", "id": "made"}),
        json!({"action": "delete", "id": "lumen"}),
        json!({"action": "update", "id": "phosphor", "theme": {"rules": "hairline"}}),
        json!({"action": "delete", "id": "from-file"}),
        json!({"action": "delete", "id": "nothing-here"}),
    ]);
    let tid = c.create_thread(create(None, Access::AcceptEdits, &edit)).await.unwrap();
    device_checks(&c, &mut ev, &tid, "#000001").await;
    let text = reply(&c, &tid).await;
    let parts: Vec<&str> = text.split("**theme**").skip(1).collect();
    assert_eq!(parts.len(), 12, "{text}");
    assert!(parts[0].contains("(id from-file)"), "adopted from its file: {}", parts[0]);
    assert!(parts[1].contains("Saved theme Hers, renamed as version 2"), "{}", parts[1]);
    assert!(parts[2].contains("Saved theme From a file as version 2"), "{}", parts[2]);
    assert!(parts[3].contains("Made theme Made (id made)"), "{}", parts[3]);
    assert!(parts[4].contains("Saved theme Made again as version 2"), "{}", parts[4]);
    assert!(parts[5].contains("Hers, renamed is now this computer's theme"), "{}", parts[5]);
    assert!(parts[6].contains("was this computer's theme, so Next is on again first") && parts[6].contains("(id hers) was deleted"), "{}", parts[6]);
    assert!(parts[7].contains("Deleted theme Made again (id made)"), "{}", parts[7]);
    assert!(parts[8].contains("(refused)") && parts[8].contains("built in and can't be deleted") && parts[8].contains("from lumen"), "{}", parts[8]);
    assert!(parts[9].contains("(refused)") && parts[9].contains("built in and can't be changed") && parts[9].contains("from phosphor"), "{}", parts[9]);
    assert!(parts[10].contains("Deleted theme From a file (id from-file)"), "{}", parts[10]);
    assert!(parts[11].contains("(refused)") && parts[11].contains("no theme nothing-here"), "{}", parts[11]);

    let l = c.call::<ThemeList>(Empty {}).await.unwrap();
    assert_eq!(l.default_theme, "lumen", "Next is back on");
    let ids: Vec<&str> = l.themes.iter().map(|k| k.theme.id.as_str()).collect();
    assert_eq!(ids, builtin_themes().iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), "only the built-in ones are left");
    // The adopted theme's file went with it, so it is not adopted again.
    assert!(!dir.join("from-file.json").exists());

    // At Plan: delete is refused for the level, and nothing is deleted.
    save(&c, theme("kept", "Kept", &[])).await.unwrap();
    let plan = calls(&[json!({"action": "delete", "id": "kept"})]);
    let tid = c.create_thread(create(None, Access::Plan, &plan)).await.unwrap();
    ev.until_idle(&tid).await;
    let text = reply(&c, &tid).await;
    assert!(text.contains("(refused): Your level (plan) does not allow changing how Lumen looks"), "{text}");
    assert!(c.call::<ThemeList>(Empty {}).await.unwrap().themes.iter().any(|k| k.theme.id == "kept"));
}

// ---------------------------------------------------------------------------------------------------------------
// Two linked computers

struct Computer {
    name: String,
    running: Running,
    local: Client,
}

impl Computer {
    async fn new(tmp: &TempDir, name: &str) -> Computer {
        let home: PathBuf = tmp.path().join(name);
        let mut cfg = config(&home, None);
        cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
        cfg.remote_port = Some(0);
        let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
        let opts = Options { home: Some(home.clone()), client_name: "test".into(), ..Options::default() };
        let (local, _snap, _rx) = Client::connect(opts).await.expect("client connects");
        Computer { name: name.into(), running, local }
    }
    fn me(&self) -> String {
        self.running.engine.set_me().unwrap().member_id
    }
    async fn join(&self, other: &Computer) {
        let st: RemoteState = other.local.call::<RemotePairStart>(Empty {}).await.unwrap();
        let mut link = PairLink::parse(&st.pairing.as_ref().expect("a code waits").link).unwrap();
        link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
        let r = self.local.call::<SetJoin>(SetJoinParams { link: link.to_link() }).await;
        assert!(r.is_ok(), "{} joins {}: {r:?}", self.name, other.name);
    }
    async fn list(&self) -> ThemeListReply {
        self.local.call::<ThemeList>(Empty {}).await.unwrap()
    }
}

async fn until_async<F: std::future::Future<Output = bool>>(what: &str, mut f: impl FnMut() -> F) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    while !f().await {
        assert!(tokio::time::Instant::now() < deadline, "timed out waiting for: {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn linked_computers_share_their_themes_and_keep_their_own_default() {
    lumen_engine::set::link::set_test_timing(2_000, 100, 1_000);
    let tmp = TempDir::new("themes-set");
    let a = Computer::new(&tmp, "Alpha").await;
    let b = Computer::new(&tmp, "Bravo").await;
    // A theme made before the link reaches the other computer when they link.
    save(&a.local, theme("paper", "Paper", &[("acc", "#2459b8")])).await.unwrap();
    b.join(&a).await;
    until_async("linked", || async {
        matches!(a.running.engine.set_linked(&b.me()), Some(LinkState::Direct | LinkState::Relay))
            && matches!(b.running.engine.set_linked(&a.me()), Some(LinkState::Direct | LinkState::Relay))
    })
    .await;
    until_async("Bravo has Paper", || async { b.list().await.themes.iter().any(|k| k.theme.id == "paper") }).await;
    // A change on Bravo reaches Alpha as a new version there.
    save(&b.local, theme("paper", "Paper", &[("acc", "#7a3e8e")])).await.unwrap();
    until_async("Alpha has Bravo's change", || async {
        a.list().await.themes.iter().any(|k| k.theme.id == "paper" && k.theme.modes.light["acc"] == "#7a3e8e")
    })
    .await;
    let g = a.local.call::<ThemeGet>(ThemeGetParams { id: "paper".into(), version: None }).await.unwrap();
    assert_eq!(g.history.len(), 2, "kept as a version on Alpha: {:?}", g.history);
    // Each computer keeps its own default.
    a.local.call::<ThemeUse>(ThemeUseParams { id: "paper".into() }).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!((a.list().await.default_theme, b.list().await.default_theme), ("paper".into(), "lumen".into()));
    // A deletion goes everywhere, and an old copy can't bring it back.
    b.local.call::<ThemeDelete>(IdParams { id: "paper".into() }).await.unwrap();
    until_async("gone on Alpha", || async { !a.list().await.themes.iter().any(|k| k.theme.id == "paper") }).await;
    assert_eq!(a.list().await.default_theme, "lumen", "Alpha's default went back to Next with it");
    a.running.engine.set_test_drop_links();
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert!(!b.list().await.themes.iter().any(|k| k.theme.id == "paper"));
}
