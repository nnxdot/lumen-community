//! Round 26 (lane newthread, Sam's 6): her starred models and agents are kept with the settings (`favourites`), said
//! by the engine's features, sent to every connection, kept across a restart, and a wrong list changes nothing.

mod common;

use common::*;
use lumen_client::{Client, Error};
use lumen_proto::*;

async fn set(c: &Client, p: SettingsSetParams) -> Result<SettingsReply, Error> {
    c.call::<SettingsSet>(p).await
}

fn fm(agent: &str, model: &str) -> FavouriteModel {
    FavouriteModel { agent: agent.into(), model: model.into() }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn her_stars_are_kept_sent_and_checked() {
    let mut h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_FAVOURITES));
    assert!(snap.settings.as_ref().unwrap().favourites.is_empty());

    // A model of an agent another computer has may be starred too; given twice, it is kept once.
    let given = Favourites {
        models: vec![fm("fake", "thorough"), fm(" acp:far ", "m1"), fm("fake", "thorough")],
        agents: vec!["fake".into()],
    };
    let want = Favourites { models: vec![fm("fake", "thorough"), fm("acp:far", "m1")], agents: vec!["fake".into()] };
    let r = set(&c, SettingsSetParams { favourites: Some(given), ..Default::default() }).await.unwrap();
    assert_eq!(r.settings.favourites, want);
    let evs = ev.until(|e| matches!(e, Event::Settings(_))).await;
    assert!(matches!(evs.last(), Some(Event::Settings(s)) if s.settings.favourites == want));

    // One wrong id changes nothing.
    let bad = Favourites { models: vec![fm("fake", "")], agents: vec![] };
    let r = set(&c, SettingsSetParams { favourites: Some(bad), ..Default::default() }).await;
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::BadRequest, .. })), "{r:?}");
    assert_eq!(c.call::<SettingsGet>(Empty {}).await.unwrap().settings.favourites, want);

    // Another setting leaves them as they are.
    let r = set(&c, SettingsSetParams { default_worktree: Some(true), ..Default::default() }).await.unwrap();
    assert_eq!(r.settings.favourites, want);

    // After a restart: as they were.
    drop(c);
    h.shutdown().await;
    h.running = Some(engine_at(&h.home()).await);
    let (c, snap, _ev) = h.client().await;
    assert_eq!(snap.settings.as_ref().map(|s| &s.favourites), Some(&want));

    // `{}` empties them.
    let r = set(&c, SettingsSetParams { favourites: Some(Favourites::default()), ..Default::default() }).await.unwrap();
    assert!(r.settings.favourites.is_empty());
}
