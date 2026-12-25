//! Round 15, lane visuals: what every agent is told about drawing in a reply (old Lumen's `VISUAL_INSTRUCTIONS`,
//! made to match what the app's `markdown/visual.ts` reads), and `show_html`, which makes an HTML card's block.
//!
//! The text goes to every run: Claude Code and Codex in their system prompt or developer instructions on every run,
//! every other agent ahead of the first message of a new session (`agents/mod.rs`), whether the project's memory is
//! on or not, and a bot's job as well. Lumen's tools say it in one line in their MCP `initialize` instructions.

use std::path::Path;

use serde_json::{Map, Value, json};

// The run prompt and the MCP tool description are static strings. Keep the same
// distinction in both, including for agents that receive only one of them.
macro_rules! theme_scope {
    () => {
        "Use Lumen's theme tool for personal styling, never source. Never patch the installed app. Only edit built-in screens on explicit development requests after verifying a Lumen source checkout and permission to edit it. Full access alone is insufficient. Preserve themes and personal settings. Ask if unclear."
    };
}
pub(crate) use theme_scope;

/// What an agent is told. Kept short: it rides on every run. Round 17 (Sam's picture 29): it shows a block as it is
/// written, its fences on lines of their own; told only of the block, an agent asked to show every visual wrote each
/// one as inline code.
pub const VISUALS: &str = concat!(
    r#"<lumen-visuals>
When clearer than prose, label above and fence JSON on separate lines with blank lines around it, never as inline code or in lists or tables. One visual per block.

```lumen-visual
{"type":"line","data":[{"label":"Mon","value":2,"series":"A"},{"label":"Mon","value":3,"series":"B"}]}
```

type, title, caption, unit. Per item:
"bar","line","area","pie": label,value,series? Link via project-relative file or same-project threadId.
"metrics": label,value,delta,better? lower/higher,previous? numeric. "checklist": label,done. "timeline": label,detail. "progress": value 0–1.
"map": lat,lon,label. "scatter3d": x,y,z,series.
"build-lanes": label,start,duration,dependsOn? earlier labels array. "cost-flow": from,to,value. "file-map": relative file,added,removed or value.
Top-level fields instead:
"controls": controls [{id,label,type:"range",min,max,step,value}], template with {id}, images? Local paths. Also select (options),toggle,color,text. Style ids radius,fontSize,padding,opacity.
"calculator": same range controls, formula string using ids, +-*/() and numbers, optional budget,precision.
"before-after": before,after local image paths.
"table": columns,rows. "graph": nodes [{id,label}], edges [{from,to,label}], direction TD/LR.
"image","model": local path (png/jpg/gif/webp/svg or .glb/.gltf/.obj/.stl/.ply).
"html": offline. Call show_html and print its block.
Separate ```mermaid block for flowchart, sequenceDiagram, classDiagram, stateDiagram, erDiagram, gantt, pie, mindmap or timeline. LaTeX in $$…$$ or ```math. Be brief.
For pet requests draw six moods with the pet tool. The person chooses the pet.
"#,
    theme_scope!(),
    r#"
For decisions use Lumen's ask_user when available with options in choices. Wait for the card's answer. Avoid request_user_input_async and plain lists.
For helpers use Lumen's spawn_agent where available rather than a sub-agent tool of your own. Lumen reports completion.
Use Lumen's tools. Never tell the person to run a `lumen` command or restart Lumen.
</lumen-visuals>"#
);

/// The line Lumen's tools add to their MCP `initialize` instructions.
pub const TOOLS_LINE: &str = "Lumen draws `lumen-visual` blocks in your reply (charts, tables, diagrams, pictures, 3D models); show_html makes an HTML card's block. The pet tool makes composer pets on request. The theme tool is for personal appearance changes only. Use these tools rather than telling the person to run `lumen` commands or restart Lumen: none is ever needed.";

/// The most an inline page may be, in bytes.
pub const HTML_BYTES: usize = 200_000;
/// A card's height is held to this, in pixels.
pub const HEIGHT_MIN: i64 = 120;
pub const HEIGHT_MAX: i64 = 900;

/// `show_html`: the block an agent prints for an HTML card, or why not. `cwd` is the folder a relative `path` is
/// read from (the run's own folder).
pub fn show_html(args: &Value, cwd: &Path) -> Result<String, String> {
    let html = args.get("html").and_then(Value::as_str).filter(|s| !s.trim().is_empty());
    let path = args.get("path").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let mut spec = Map::new();
    spec.insert("type".into(), json!("html"));
    match (html, path) {
        (Some(_), Some(_)) | (None, None) => return Err("Give either `html` or `path`. Nothing was made.".into()),
        (Some(h), None) => {
            if h.len() > HTML_BYTES {
                return Err(format!(
                    "That page is over {} KB. Write it to an .html file in the project and pass `path`.",
                    HTML_BYTES / 1000
                ));
            }
            spec.insert("html".into(), json!(h));
        }
        (None, Some(p)) => {
            let ext = Path::new(p).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
            if !matches!(ext.as_deref(), Some("html" | "htm")) {
                return Err("`path` must be an .html file. Nothing was made.".into());
            }
            let full = if Path::new(p).is_absolute() { Path::new(p).to_path_buf() } else { cwd.join(p) };
            if !full.is_file() {
                return Err(format!("There is no file at {}.", crate::proc::display_path(&full)));
            }
            spec.insert("path".into(), json!(p));
        }
    }
    if let Some(t) = args.get("title").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
        spec.insert("title".into(), json!(t.chars().take(200).collect::<String>()));
    }
    if let Some(h) = args.get("height").and_then(Value::as_f64).filter(|h| h.is_finite()) {
        spec.insert("height".into(), json!((h.round() as i64).clamp(HEIGHT_MIN, HEIGHT_MAX)));
    }
    // A backtick inside the JSON would close the fence: written as its escape, which JSON reads back the same.
    let body = Value::Object(spec).to_string().replace('`', "\\u0060");
    Ok(format!(
        "Print this block in your reply exactly as it is, on lines of its own. Lumen draws it there as a card (the person doesn't see this tool's result):\n\n```lumen-visual\n{body}\n```"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(out: &str) -> Value {
        let s = out.split("```lumen-visual\n").nth(1).unwrap().split("\n```").next().unwrap();
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn theme_guidance_distinguishes_personal_styling_from_product_development() {
        let listed = crate::tools::tool("theme").unwrap().listed();
        let description = listed["description"].as_str().unwrap();
        let with_notes = crate::agents::with_visuals(Some("Project notes"));
        let without_notes = crate::agents::with_visuals(None);
        for text in [with_notes.as_str(), without_notes.as_str(), description] {
            assert_eq!(text.matches(theme_scope!()).count(), 1);
            assert!(text.contains("theme tool for personal styling, never source"));
            assert!(text.contains("Never patch the installed app"));
            assert!(text.contains("Only edit built-in screens on explicit development requests"));
            assert!(text.contains("verifying a Lumen source checkout and permission to edit it"));
            assert!(text.contains("Full access alone is insufficient"));
            assert!(text.contains("Preserve themes and personal settings"));
            assert!(text.contains("Ask if unclear"));
            assert!(!text.contains("never Lumen's own source"));
            assert!(!text.contains("Never edit Lumen's own files to change its look"));
        }
        assert!(TOOLS_LINE.contains("theme tool is for personal appearance changes only"));
    }

    #[test]
    fn the_text_names_every_kind_the_app_reads() {
        for k in [
            "bar", "line", "area", "pie", "metrics", "table", "checklist", "timeline", "progress", "map", "scatter3d",
            "graph", "image", "model", "html", "controls", "before-after", "calculator", "build-lanes", "cost-flow", "file-map",
        ] {
            assert!(VISUALS.contains(&format!("\"{k}\"")), "{k}");
        }
        for m in ["sequenceDiagram", "classDiagram", "stateDiagram", "erDiagram", "gantt", "mindmap", "show_html", ".glb"] {
            assert!(VISUALS.contains(m), "{m}");
        }
        // r26-helpers: with the one line on helpers.
        assert!(VISUALS.len() < 2_400, "short: {}", VISUALS.len());
        assert!(VISUALS.contains("spawn_agent") && VISUALS.contains("rather than a sub-agent tool of your own"));
        // r17-agy (picture 40): an agent never sends the person to a `lumen` command or a restart.
        assert!(VISUALS.contains("Never tell the person to run a `lumen` command") && VISUALS.contains("restart Lumen"));
        assert!(TOOLS_LINE.contains("restart Lumen"));
    }

    /// Round 17: the words show a whole block, its fences on lines of their own and its JSON a whole visual, so an
    /// agent copies the shape rather than writing it inline.
    #[test]
    fn the_text_shows_a_block_on_lines_of_its_own() {
        let lines: Vec<&str> = VISUALS.lines().collect();
        let open = lines.iter().position(|l| *l == "```lumen-visual").expect("an opening fence alone on its line");
        assert_eq!(lines[open - 1], "", "a blank line before it");
        assert_eq!(lines[open + 2], "```", "the closing fence alone on its line");
        assert_eq!(lines[open + 3], "", "a blank line after it");
        let v: Value = serde_json::from_str(lines[open + 1]).unwrap();
        assert_eq!(v["type"], "line");
        assert!(v["data"].as_array().unwrap().iter().filter_map(|d| d["series"].as_str()).collect::<std::collections::HashSet<_>>().len() > 1);
        for w in ["never as inline code", "One visual per block", "```mermaid block"] {
            assert!(VISUALS.contains(w), "{w}");
        }
    }

    #[test]
    fn show_html_makes_the_block() {
        let tmp = std::env::temp_dir().join(format!("lumen-show-html-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let out = show_html(&json!({"html": "<p>`hi`</p>", "title": " Load test ", "height": 5000}), &tmp).unwrap();
        assert!(!out.split("```lumen-visual\n").nth(1).unwrap().split("\n```").next().unwrap().contains('`'));
        assert_eq!(block(&out), json!({"type": "html", "html": "<p>`hi`</p>", "title": "Load test", "height": 900}));
        let out = show_html(&json!({"html": "<p>x</p>", "height": 3}), &tmp).unwrap();
        assert_eq!(block(&out)["height"], 120);
        std::fs::write(tmp.join("page.html"), "<p>x</p>").unwrap();
        assert_eq!(block(&show_html(&json!({"path": "page.html"}), &tmp).unwrap())["path"], "page.html");
        assert!(show_html(&json!({"path": "gone.html"}), &tmp).unwrap_err().contains("no file"));
        assert!(show_html(&json!({"path": "page.txt"}), &tmp).unwrap_err().contains(".html"));
        assert!(show_html(&json!({}), &tmp).unwrap_err().contains("either"));
        assert!(show_html(&json!({"html": "x", "path": "page.html"}), &tmp).unwrap_err().contains("either"));
        assert!(show_html(&json!({"html": "a".repeat(HTML_BYTES + 1)}), &tmp).unwrap_err().contains("200 KB"));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
