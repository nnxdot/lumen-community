//! Round 28 (lane folders, Sam's 105): her thread folders are kept with the settings (`threadFolders`), said by the
//! engine's features, sent to every connection and kept across a restart; a folder's place is her order's
//! `folder_<id>` entry, which goes when the folder goes; deleting a folder never deletes a thread; and the `folders`
//! tool lists at Plan and organises from Auto-edit (the Demo agent, nothing leaves this computer).

mod common;

use common::*;
use lumen_client::{Client, Error};
use lumen_proto::*;
use serde_json::{Value, json};

async fn set(c: &Client, p: SettingsSetParams) -> Result<SettingsReply, Error> {
    c.call::<SettingsSet>(p).await
}

fn ids(v: &[&str]) -> Vec<Id> {
    v.iter().map(|s| s.to_string()).collect()
}

fn folder(id: &str, name: &str, threads: &[&str]) -> ThreadFolder {
    ThreadFolder { id: id.into(), name: name.into(), icon: None, picture: None, threads: ids(threads) }
}

async fn reply(c: &Client, tid: &str) -> String {
    let d = c.open_thread(tid).await.unwrap();
    d.entries
        .iter()
        .rev()
        .find_map(|e| if let Entry::Agent(a) = e { Some(a.text.clone()) } else { None })
        .expect("a reply")
}

fn calls(lines: &[Value]) -> String {
    lines.iter().map(|v| format!("tool: folders {v}")).collect::<Vec<_>>().join("\n")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn folders_are_kept_sent_checked_and_never_take_a_thread_with_them() {
    let mut h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_THREAD_FOLDERS));
    assert!(snap.settings.as_ref().unwrap().thread_folders.is_empty());
    let t1 = c.create_thread(create(None, Access::Plan, "one")).await.unwrap();
    let t2 = c.create_thread(create(None, Access::Plan, "two")).await.unwrap();
    ev.until_idle(&t2).await;

    // Two folders; a thread given in both stays in the first; each sits in her order by its entry.
    let given = vec![folder("launch", " Launch ", &[&t1, &t2]), folder("nightly", "Nightly", &[&t2, "far-1"])];
    let order = ListOrders { inbox: ids(&["folder_nightly", &t1]), threads: ids(&["folder_launch"]) };
    let r = set(&c, SettingsSetParams { thread_folders: Some(given), list_orders: Some(order.clone()), ..Default::default() })
        .await
        .unwrap();
    let want = vec![folder("launch", "Launch", &[&t1, &t2]), folder("nightly", "Nightly", &["far-1"])];
    assert_eq!(r.settings.thread_folders, want);
    assert_eq!(r.settings.list_orders, order);
    let evs = ev.until(|e| matches!(e, Event::Settings(_))).await;
    assert!(matches!(evs.last(), Some(Event::Settings(s)) if s.settings.thread_folders == want));

    // A wrong folder changes nothing.
    let mut bad = folder("x", "Ok", &[]);
    bad.icon = Some("not-an-icon".into());
    let r = set(&c, SettingsSetParams { thread_folders: Some(vec![bad]), ..Default::default() }).await;
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::BadRequest, .. })), "{r:?}");
    assert_eq!(c.call::<SettingsGet>(Empty {}).await.unwrap().settings.thread_folders, want);

    // After a restart: as they were.
    drop(c);
    h.shutdown().await;
    h.running = Some(engine_at(&h.home()).await);
    let (c, snap, _ev) = h.client().await;
    assert_eq!(snap.settings.as_ref().map(|s| &s.thread_folders), Some(&want));

    // Deleting Launch: its entry leaves her order, and both its threads are still hers.
    let r = set(&c, SettingsSetParams { thread_folders: Some(vec![want[1].clone()]), ..Default::default() }).await.unwrap();
    assert_eq!(r.settings.thread_folders, vec![want[1].clone()]);
    assert_eq!(r.settings.list_orders.threads, Vec::<Id>::new(), "the gone folder's entry went");
    assert_eq!(r.settings.list_orders.inbox, ids(&["folder_nightly", &t1]));
    for t in [&t1, &t2] {
        assert!(c.open_thread(t).await.is_ok(), "{t} is kept");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_folders_tool_lists_at_plan_and_organises_from_auto_edit() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let t1 = c.create_thread(create(None, Access::Plan, "one")).await.unwrap();
    let t2 = c.create_thread(create(None, Access::Plan, "two")).await.unwrap();
    ev.until_idle(&t2).await;

    // At Plan: list, and nothing else.
    let plan = calls(&[json!({"action": "list"}), json!({"action": "create", "name": "Launch"})]);
    let tid = c.create_thread(create(None, Access::Plan, &plan)).await.unwrap();
    ev.until_idle(&tid).await;
    let text = reply(&c, &tid).await;
    assert!(text.contains("no folders yet"), "{text}");
    assert!(text.contains("**folders** (refused): Your level (plan) does not allow changing the person's folders"), "{text}");
    assert!(c.call::<SettingsGet>(Empty {}).await.unwrap().settings.thread_folders.is_empty(), "Plan made nothing");

    // At Auto-edit: made with two threads, renamed, given an icon, moved before a thread, a thread taken out and put
    // back, an unknown icon refused, then deleted: its threads stay.
    let edit = calls(&[
        json!({"action": "create", "name": "Launch", "threads": [t1, t2]}),
        json!({"action": "rename", "folder": "launch", "name": "Certael launch"}),
        json!({"action": "icon", "folder": "Certael launch", "icon": "star"}),
        json!({"action": "icon", "folder": "Certael launch", "icon": "no-such-icon"}),
        json!({"action": "move", "folder": "Certael launch", "before": t2, "place": "threads"}),
        json!({"action": "take", "threads": [t2]}),
        json!({"action": "list"}),
    ]);
    let tid = c.create_thread(create(None, Access::AcceptEdits, &edit)).await.unwrap();
    ev.until_idle(&tid).await;
    let text = reply(&c, &tid).await;
    let parts: Vec<&str> = text.split("**folders**").skip(1).collect();
    assert_eq!(parts.len(), 7, "{text}");
    assert!(parts[0].contains("Made the folder Launch") && parts[0].contains("with 2 threads"), "{}", parts[0]);
    assert!(parts[1].contains("Renamed the folder Launch to Certael launch"), "{}", parts[1]);
    assert!(parts[2].contains("now wears the icon star"), "{}", parts[2]);
    assert!(parts[3].contains("(refused)") && parts[3].contains("not an icon"), "{}", parts[3]);
    assert!(parts[4].contains("Moved the folder Certael launch"), "{}", parts[4]);
    assert!(parts[5].contains("back in the list"), "{}", parts[5]);
    assert!(parts[6].contains("Certael launch") && parts[6].contains(&t1) && !parts[6].contains(&format!("(id {t2})")), "{}", parts[6]);
    let s = c.call::<SettingsGet>(Empty {}).await.unwrap().settings;
    assert_eq!(s.thread_folders.len(), 1);
    let f = &s.thread_folders[0];
    assert_eq!((f.name.as_str(), f.icon.as_deref(), f.threads.clone()), ("Certael launch", Some("star"), vec![t1.clone()]));
    assert_eq!(s.list_orders.threads, vec![folder_order_id(&f.id), t2.clone()]);
    assert!(s.list_orders.inbox.is_empty(), "place threads only");

    let del = calls(&[json!({"action": "delete", "folder": f.id})]);
    let tid = c.create_thread(create(None, Access::AcceptEdits, &del)).await.unwrap();
    ev.until_idle(&tid).await;
    let text = reply(&c, &tid).await;
    assert!(text.contains("Deleted the folder Certael launch") && text.contains("no thread was deleted"), "{text}");
    let s = c.call::<SettingsGet>(Empty {}).await.unwrap().settings;
    assert!(s.thread_folders.is_empty());
    assert!(s.list_orders.threads.iter().all(|x| !x.starts_with(FOLDER_ORDER_PREFIX)), "its entry went");
    for t in [&t1, &t2] {
        assert!(c.open_thread(t).await.is_ok(), "{t} is kept");
    }
}
