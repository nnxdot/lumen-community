//! ADDONS.md, lane gallery: the examples Lumen ships and the `look` part. Every example's manifest is held to the
//! contract's rules by the app's checker (`app/checks/r19gallery.mjs`, which also runs each logic against stand-in
//! hosts); here the engine's side: the examples carried whole, a look put into the theme store and kept to its own
//! ids, updated, and kept or removed with the add-on. Stand-ins only: no network.

mod common;

use common::*;
use lumen_engine::addons::{gallery, look};
use lumen_proto::*;

/// A look part's theme file, for the look machinery: the theme the example Paper carried until round 23, when its fixes
/// became Lumen's own look and the example went (docs/reports/R23-SMALL.md). An add-on may still carry a look.
const LOOK: &str = include_str!("fixtures/look-paper.json");

async fn themes(c: &lumen_client::Client) -> Vec<ThemeKept> {
    c.call::<ThemeList>(Empty {}).await.unwrap().themes
}

#[test]
fn every_examples_look_passes_the_theme_check() {
    let mut n = 0;
    for e in gallery::EXAMPLES {
        for (part, text) in e.looks() {
            let t = look::look_problems(e.id, &part, text).unwrap_or_else(|ps| panic!("{}'s look {part}: {ps:?}", e.id));
            assert!(look::id_is_the_addons(e.id, &t.id));
            n += 1;
        }
    }
    // Round 23: Paper, the one example with a look, is gone (its fixes are Lumen's own look); none carries one now.
    assert_eq!(n, 0, "no example carries a look since round 23");
    assert!(gallery::example("paper").is_none(), "Paper is no longer an example");
    look::look_problems("paper", "paper", LOOK).expect("the look machinery still takes a look");
}

#[test]
fn safety_7_origin_is_never_in_an_examples_file() {
    // ADDONS.md §1.7: origin is set by the engine; a file that says its own origin is not one Lumen ships.
    for e in gallery::EXAMPLES {
        let m = e.manifest();
        assert!(m.get("origin").is_none(), "{} names its own origin", e.id);
        let f = e.as_file();
        assert_eq!(f["format"], "lumen-addon-file/1");
        assert!(f["manifest"].get("origin").is_none());
        assert!(!f["files"].as_object().unwrap().contains_key("addon.json"), "the manifest is the file's manifest, not one of its files");
    }
}

#[test]
fn a_look_id_belongs_to_its_addon_only() {
    assert!(look::id_is_the_addons("paper", "paper"));
    assert!(look::id_is_the_addons("paper", "paper-night"));
    assert!(!look::id_is_the_addons("paper", "paperback"));
    assert!(!look::id_is_the_addons("paper", "paper-"));
    assert!(!look::id_is_the_addons("paper", "lumen"));
    let text = LOOK;
    let ps = look::look_problems("standup", "paper", text).unwrap_err();
    assert!(ps.iter().any(|(f, p)| f == "parts[paper].theme" && p.contains("must be the add-on's id")), "{ps:?}");
    // A theme that fails the theme check says the theme check's words, under the part's field.
    let bad = text.replace("\"tx\": \"#221d16\"", "\"tx\": \"#f0ebe0\"");
    let ps = look::look_problems("paper", "paper", &bad).unwrap_err();
    assert!(ps.iter().any(|(_, p)| p.contains(":1")), "{ps:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_look_goes_into_the_theme_store_updates_and_is_kept_or_removed_with_the_addon() {
    let h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    let e = h.engine().engine.clone();
    let text = LOOK;

    // Put on: the theme store has it, by the person, with the add-on named in its note.
    let k = e.addon_look_put("paper", "Paper", "1.0.0", "paper", ThemeBy::Person, text).unwrap();
    assert_eq!((k.theme.id.as_str(), k.version, k.saved_by), ("paper", 1, ThemeBy::Person));
    let t = themes(&c).await.into_iter().find(|t| t.theme.id == "paper").expect("kept");
    assert_eq!(t.note.as_deref(), Some("From the add-on Paper 1.0.0"));
    assert_eq!(e.addon_looks("paper"), ["paper"]);

    // The same file again is no new version; a changed one is version 2.
    assert_eq!(e.addon_look_put("paper", "Paper", "1.0.0", "paper", ThemeBy::Person, text).unwrap().version, 1);
    let v2 = text.replace("\"radius\": 0.4", "\"radius\": 0.2");
    assert_eq!(e.addon_look_put("paper", "Paper", "1.1.0", "paper", ThemeBy::Person, &v2).unwrap().version, 2);

    // Removed, keeping the theme: it stays, and no add-on owns it any more.
    assert_eq!(e.addon_look_remove("paper", true).unwrap(), ["paper"]);
    assert!(themes(&c).await.iter().any(|t| t.theme.id == "paper"));
    assert!(e.addon_looks("paper").is_empty());

    // Installed again, it may not replace "paper": that theme is hers now.
    let err = e.addon_look_put("paper", "Paper", "1.1.0", "paper", ThemeBy::Person, &v2).unwrap_err();
    assert!(format!("{err:?}").contains("didn't put it there"), "{err:?}");
    assert_eq!(themes(&c).await.iter().find(|t| t.theme.id == "paper").unwrap().version, 2);

    // A look under another id of its own, then removed without keeping: the theme goes from the store.
    let night = text.replace("\"id\": \"paper\"", "\"id\": \"paper-night\"").replace("\"name\": \"Paper\"", "\"name\": \"Paper night\"");
    e.addon_look_put("paper", "Paper", "1.2.0", "paper", ThemeBy::Agent, &night).unwrap();
    assert_eq!(e.addon_looks("paper"), ["paper-night"]);
    assert_eq!(e.addon_look_remove("paper", false).unwrap(), ["paper-night"]);
    let ids: Vec<String> = themes(&c).await.into_iter().map(|t| t.theme.id).collect();
    assert!(!ids.contains(&"paper-night".to_string()), "{ids:?}");
    assert!(ids.contains(&"paper".to_string()), "her own copy stays");

    // A look never takes a theme she made herself under the add-on's id.
    let mine = text.replace("\"id\": \"paper\"", "\"id\": \"paper-mine\"");
    let mut t: Theme = serde_json::from_str(&mine).unwrap();
    t.by = ThemeBy::Person;
    c.call::<ThemeSave>(ThemeSaveParams { theme: t, note: None }).await.unwrap();
    assert!(e.addon_look_put("paper", "Paper", "1.3.0", "paper", ThemeBy::Person, &mine).is_err());
}

/// Round 23 (docs/reports/R23-SMALL.md): Sam, "paper has fixes that you misunderstood for an addon". An engine that
/// had the example Paper added, its look chosen as the computer's default, takes the example away at its next start
/// with the look it put in: the default falls back to Lumen's own, which carries Paper's grounds, hairlines and
/// corners, with no error. A Paper of someone else's (not by Lumen) is left as it is.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_example_paper_added_before_round_23_goes_at_start_and_lumen_s_own_look_is_back() {
    use serde_json::json;
    let mut h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    let b64 = |t: &str| lumen_engine::util::b64_encode(t.as_bytes());
    let manifest = |author: &str, id: &str| {
        json!({"format": "lumen-addon/1", "id": id, "name": "Paper", "version": "1.0.0",
            "description": "A look for Lumen.", "author": author, "licence": "CC0-1.0", "credits": [],
            "parts": [{"kind": "look", "id": id, "on": ["all"], "theme": "theme.json"}], "permissions": {}})
    };
    let file = |author: &str, id: &str, theme: &str| {
        json!({"format": "lumen-addon-file/1", "manifest": manifest(author, id), "files": {"theme.json": b64(theme)}})
    };
    c.call::<AddonInstall>(AddonInstallParams { file: file("Lumen", "paper", LOOK) }).await.unwrap();
    let hers = LOOK.replace("\"id\": \"paper\"", "\"id\": \"sam-paper\"");
    c.call::<AddonInstall>(AddonInstallParams { file: file("Sam", "sam-paper", &hers) }).await.unwrap();
    let ids = |t: Vec<ThemeKept>| t.into_iter().map(|k| k.theme.id).collect::<Vec<_>>();
    let have = ids(themes(&c).await);
    assert!(have.contains(&"paper".into()) && have.contains(&"sam-paper".into()), "{have:?}");
    c.call::<ThemeUse>(ThemeUseParams { id: "paper".into() }).await.unwrap();

    drop(c);
    h.shutdown().await;
    h.running = Some(lumen_engine::start(config(&h.home(), None), Some(0)).await.unwrap());
    let (c, _snap, _ev) = h.client().await;
    let list = c.call::<AddonsList>(Empty {}).await.unwrap().addons;
    let names: Vec<String> = list.iter().map(|a| a.id.clone()).collect();
    assert!(!names.contains(&"paper".into()), "the example went: {names:?}");
    assert!(names.contains(&"sam-paper".into()), "hers stays: {names:?}");
    let l = c.call::<ThemeList>(Empty {}).await.unwrap();
    let have = ids(l.themes);
    assert!(!have.contains(&"paper".into()) && have.contains(&"sam-paper".into()), "{have:?}");
    assert_eq!(l.default_theme, "lumen", "the computer's default is Lumen's own look again");
    assert!(gallery::summaries().iter().all(|e| e["id"] != "paper"), "and Add-ons → Examples no longer offers it");
}
