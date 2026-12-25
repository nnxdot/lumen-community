//! `fixtures/memory/cases.json`: notes and replies with the exact block, change and offers MEMORY.md makes of them.
//! The app's `tests/memory.test.ts` reads the same file, so the Rust and TypeScript rules give the same bytes.
//! `LUMEN_WRITE_MEMORY_CASES=1` writes the file again from the Rust rules.

use std::path::PathBuf;

use lumen_proto::*;
use serde_json::{Value, json};

fn path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/memory/cases.json")
}

fn note(id: &str, text: &str, at: i64, on: bool) -> MemoryNote {
    MemoryNote {
        id: id.into(),
        text: text.into(),
        on,
        by: MemoryBy::Person,
        agent_id: None,
        thread_id: None,
        at,
        changed_at: None,
    }
}

fn inputs() -> Value {
    let mut cut = vec![];
    for i in 0..6 {
        cut.push(note(&format!("c{i}"), &format!("{i} {}", "x".repeat(1_990)), i, true));
    }
    let jp = vec![
        note("s", "小さい", 1, true),
        note("b", &"日".repeat(2_000), 3, true),
        note("b2", &"本".repeat(2_000), 2, true),
    ];
    json!({
        "blocks": [
            [note("a", "Use pnpm, never npm.", 1, true), note("b", "The release branch is `stable`.", 2, true)],
            [],
            [note("a", "Line one\nline two", 1, true), note("off", "Not given.", 2, false)],
            [note("ar", "استخدم pnpm دائمًا.", 1, true)],
            cut,
            jp,
        ],
        "changes": [
            [[["a", "one"], ["b", "two"]], [["b", "two!"], ["c", "three"]]],
            [[["a", "one"], ["b", "two"]], [["b", "two"], ["a", "one"]]],
            [[], [["a", "first\nsecond"]]],
        ],
        "replies": [
            "Done.\n\nRemember: Use pnpm.\n- **Remember:** The API is in `src/api`.\n\n",
            "Remember: this is not at the end.\nDone.",
            "```\nRemember: code\n",
            "```\ncode\n```\nRemember: real",
            "No offers here.",
            "x\nRemember: one\nRemember: two\nRemember: three\nRemember: four\nRemember:   ",
        ],
    })
}

fn outputs(inp: &Value) -> Value {
    let blocks: Vec<Value> = inp["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| {
            let notes: Vec<MemoryNote> = serde_json::from_value(b.clone()).unwrap();
            let (block, ids, left) = memory_block(&notes);
            json!({"block": block, "ids": ids, "left": left, "bytes": block.len()})
        })
        .collect();
    let changes: Vec<Value> = inp["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let before: Vec<(Id, String)> = serde_json::from_value(c[0].clone()).unwrap();
            let after: Vec<(Id, String)> = serde_json::from_value(c[1].clone()).unwrap();
            json!(memory_change(&before, &after))
        })
        .collect();
    let replies: Vec<Value> = inp["replies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| match take_offers(r.as_str().unwrap()) {
            Some((rest, offers)) => json!({"rest": rest, "offers": offers}),
            None => Value::Null,
        })
        .collect();
    json!({"heading": MEMORY_HEADING, "off": MEMORY_OFF_CHANGE, "blocks": blocks, "changes": changes, "replies": replies})
}

#[test]
fn the_cases_file_is_what_the_rules_make() {
    let inp = inputs();
    let want = json!({"inputs": inp, "outputs": outputs(&inp)});
    if std::env::var_os("LUMEN_WRITE_MEMORY_CASES").is_some() {
        std::fs::write(path(), serde_json::to_string_pretty(&want).unwrap() + "\n").unwrap();
    }
    let have: Value =
        serde_json::from_str(&std::fs::read_to_string(path()).expect("fixtures/memory/cases.json")).unwrap();
    assert_eq!(have, want, "run with LUMEN_WRITE_MEMORY_CASES=1 after changing the rules, and check the diff");
}
