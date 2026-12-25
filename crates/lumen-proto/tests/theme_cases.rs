//! THEMES.md: the theme checks against the cases the app's checks are held to as well (fixtures/themes/cases.json,
//! also read by app/tests/themes.test.ts), so the engine and the app refuse the same themes.

use lumen_proto::*;
use serde_json::{Value, json};

fn case_theme(patch: &Value) -> Theme {
    let mut v = serde_json::to_value(base_theme()).unwrap();
    v["id"] = json!("case");
    v["name"] = json!("Case");
    v["by"] = json!("person");
    v["modes"] = json!({"light": {}, "dark": {}});
    for (k, x) in patch.as_object().unwrap() {
        match k.as_str() {
            "modes" => {
                for m in ["light", "dark"] {
                    for (t, c) in x.get(m).and_then(Value::as_object).into_iter().flatten() {
                        v["modes"][m][t] = c.clone();
                    }
                }
            }
            "fonts" | "shape" => {
                for (f, y) in x.as_object().unwrap() {
                    v[k][f] = y.clone();
                }
            }
            _ => v[k] = x.clone(),
        }
    }
    serde_json::from_value(v).unwrap()
}

#[test]
fn the_shared_cases() {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/themes/cases.json"),
    )
    .unwrap();
    let all: Value = serde_json::from_str(&text).unwrap();
    let cases = all["cases"].as_array().unwrap();
    assert!(cases.len() > 30);
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let problems = check(&case_theme(&c["patch"]));
        assert_eq!(problems.is_empty(), c["ok"].as_bool().unwrap(), "{name}: {problems:?}");
        if let Some(h) = c["has"].as_str() {
            assert!(problems.iter().any(|p| p.contains(h)), "{name}: {h:?} in {problems:?}");
        }
    }
}
