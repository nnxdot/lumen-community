//! Round 23 settings, lane themecheck (docs/reports/R23S-THEMECHECK.md): every theme a person could have kept
//! (fixtures/themes/kept-corpus.json, made by app/checks/r23s-themes-corpus.mjs: the built-in files, the stress themes,
//! the cases the checks take, Paper, the demo's agent looks, a theme for each icon set and font themeshare knows,
//! "My Next" saved from builds 12 and 13, and each of them with only build 12's tokens) through the engine's check.
//! The engine must answer as the app does (`okNow`, the app's `checkTheme`; app/tests/r23s-themes-corpus.test.ts), and
//! no theme build 13 took (`okBuild13`) may be refused, or a person on it is put back on Next's look.

use lumen_proto::*;
use serde_json::Value;

fn corpus() -> Vec<Value> {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/themes/kept-corpus.json"),
    )
    .unwrap();
    let all: Value = serde_json::from_str(&text).unwrap();
    all["themes"].as_array().unwrap().clone()
}

#[test]
fn every_kept_theme_reads_as_a_theme() {
    let c = corpus();
    assert!(c.len() >= 35, "{} themes", c.len());
    for e in &c {
        let key = e["key"].as_str().unwrap();
        let t: Result<Theme, _> = serde_json::from_value(e["theme"].clone());
        assert!(t.is_ok(), "{key}: {:?}", t.err());
    }
}

#[test]
fn the_engine_answers_as_the_app_does() {
    for e in corpus() {
        let key = e["key"].as_str().unwrap();
        let t: Theme = serde_json::from_value(e["theme"].clone()).unwrap();
        let problems = check(&t);
        assert_eq!(problems.is_empty(), e["okNow"].as_bool().unwrap(), "{key}: {problems:?}");
    }
}

#[test]
fn no_theme_build_13_took_is_refused() {
    for e in corpus() {
        let key = e["key"].as_str().unwrap();
        if e["okBuild13"].as_bool() == Some(false) {
            continue;
        }
        let t: Theme = serde_json::from_value(e["theme"].clone()).unwrap();
        let problems = check(&t);
        assert!(problems.is_empty(), "{key} was taken by build 13 and is refused now: {problems:?}");
    }
}
