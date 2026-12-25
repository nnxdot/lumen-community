//! r27-computer: a stand-in for Cua Driver in the tests (`tests/computer_r27.rs`, `tests/computer_r28.rs`). Started as
//! the engine starts the real one (`lumen-cua-standin mcp [--direct --embedded]`, in the engine's own data folder), it
//! speaks MCP over stdio, one message a line, writes how it was started (its arguments and its `CUA_*` environment) to
//! `cua-start.json` and every tool call as a JSON line to `cua-calls.jsonl`, in the folder it was started in. It
//! touches no app, no window and no screen: its apps, windows and elements are made up.
//!
//! r28-computer (item 117): kept in step with the real driver (0.73.4, read once on 2026-12-08). Each call's arguments
//! are checked against the real driver's own input schemas (`src/computer/cua-driver-tools.json`: unknown fields,
//! types, enums, required fields, the element token's shape), and refused as the real one refuses (`isError`), so an
//! engine that sends a shape the real driver would refuse fails its tests. As the real one, `list_windows` carries no
//! bundle id (only `list_apps` does), and a window's id may come as a string of digits.
//!
//! | Tool | Answer |
//! | --- | --- |
//! | `list_apps` | Safari (running), Passwords (running), Keychain Access shown in German (running), Notes |
//! | `list_windows` | Safari's "Sign in" (11), Passwords' "Passwords" (12), "Schlüsselbundverwaltung" (`"13"`, a string) |
//! | `get_window_state` | Email (`s0000beef:1`), Password, a password field holding `hunter2-standin` (`s0000beef:2`), Sign in (`s0000beef:3`), and a 2 by 2 PNG |
//! | any other | `{"effect": "confirmed"}` |
//!
//! r29-computer (items 126 to 128): it answers `tools/list` with its schemas, as the real one does, and reads
//! `cua-standin.json` in its folder at each call (a test writes it), so a test can make it the Windows driver and
//! move a window:
//! - `"os": "windows"`: 0.73.4's Windows tools (`src/computer/cua-driver-tools-windows.json`: no `screenshot_format`, no
//!   `target`), and Windows' apps: File Explorer (`explorer.exe`, pid 15232) with two windows, "Downloads" (21) and
//!   "Documents" (22), and Lumen Next (`lumen-next.exe`, pid 900, window 31), in the screen's physical pixels.
//! - `"noList": true`: it lists no tools (an older driver), so the engine falls back to its pinned list.
//! - `"moved": {"21": {"x": …, "y": …, "width": …, "height": …}}`: a window's new place; `"gone": [21]`: closed.
//!
//! As the real one (its `window_target.rs`), an action that names a process with more than one window, and neither
//! the window nor an element, is refused ("pid … owns more than one eligible top-level window … Provide window_id").

use std::io::{BufRead, Write};

use serde_json::{Value, json};

/// A 2 by 2 PNG.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAEElEQVR4nGNwaDgARAwQCgAoDgYBQzpj2gAAAABJRU5ErkJggg==";

/// The real driver's input schemas for the tools Lumen calls.
const SCHEMAS: &str = include_str!("../computer/cua-driver-tools.json");
/// r29-computer: the Windows driver's.
const SCHEMAS_WINDOWS: &str = include_str!("../computer/cua-driver-tools-windows.json");

/// r29-computer: what the test asked of it (`cua-standin.json`), read again at each call.
fn config() -> Value {
    std::fs::read_to_string("cua-standin.json").ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

fn windows_os(c: &Value) -> bool {
    c["os"] == "windows"
}

/// The windows it shows, moved or closed as the test said.
fn windows(c: &Value) -> Vec<Value> {
    let mut all = if windows_os(c) {
        vec![
            json!({"window_id": 21, "pid": 15232, "app_name": "explorer.exe", "title": "Downloads - File Explorer", "is_on_screen": true, "z_index": 3,
                "bounds": {"x": 300.0, "y": 180.0, "width": 1500.0, "height": 1050.0}}),
            json!({"window_id": 22, "pid": 15232, "app_name": "explorer.exe", "title": "Documents - File Explorer", "is_on_screen": true, "z_index": 2,
                "bounds": {"x": 120.0, "y": 90.0, "width": 1200.0, "height": 900.0}}),
            json!({"window_id": 31, "pid": 900, "app_name": "lumen-next.exe", "title": "Lumen Next", "is_on_screen": true, "z_index": 1,
                "bounds": {"x": 0.0, "y": 0.0, "width": 1800.0, "height": 1425.0}}),
        ]
    } else {
        vec![
            json!({"window_id": 11, "pid": 501, "app_name": "Safari", "title": "Sign in", "is_on_screen": true, "z_index": 3,
                "bounds": {"x": 100.0, "y": 80.0, "width": 900.0, "height": 600.0}}),
            json!({"window_id": 12, "pid": 502, "app_name": "Passwords", "title": "Passwords", "is_on_screen": true, "z_index": 2,
                "bounds": {"x": 40.0, "y": 40.0, "width": 700.0, "height": 500.0}}),
            json!({"window_id": "13", "pid": 503, "app_name": "Schlüsselbundverwaltung", "title": "Anmeldung", "is_on_screen": true, "z_index": 1,
                "bounds": {"x": 60.0, "y": 60.0, "width": 700.0, "height": 500.0}}),
        ]
    };
    let id = |w: &Value| w["window_id"].as_u64().or_else(|| w["window_id"].as_str().and_then(|s| s.parse().ok())).unwrap_or(0);
    let gone: Vec<u64> = c["gone"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect();
    all.retain(|w| !gone.contains(&id(w)));
    for w in &mut all {
        if let Some(b) = c["moved"].get(id(w).to_string()) {
            w["bounds"] = b.clone();
        }
    }
    all
}

fn answer(name: &str, args: &Value, c: &Value) -> Value {
    let s = match name {
        "list_apps" if windows_os(c) => json!({"apps": [
            {"name": "explorer.exe", "pid": 15232, "running": true, "active": true},
            {"name": "lumen-next.exe", "pid": 900, "running": true, "active": false}
        ]}),
        "list_apps" => json!({"apps": [
            {"name": "Safari", "pid": 501, "running": true, "active": true, "bundle_id": "com.apple.Safari"},
            {"name": "Passwords", "pid": 502, "running": true, "active": false, "bundle_id": "com.apple.Passwords"},
            {"name": "Schlüsselbundverwaltung", "pid": 503, "running": true, "active": false, "bundle_id": "com.apple.keychainaccess"},
            {"name": "Notes", "pid": 0, "running": false, "active": false, "bundle_id": "com.apple.Notes"}
        ]}),
        "list_windows" => {
            let pid = args.get("pid").and_then(Value::as_u64);
            json!({"windows": windows(c).into_iter().filter(|w| pid.is_none_or(|p| w["pid"].as_u64() == Some(p))).collect::<Vec<_>>()})
        }
        "get_window_state" => json!({"pid": 501, "app_name": "Safari", "elements": [
            {"element_index": 0, "depth": 0, "role": "AXWindow", "label": "Sign in"},
            {"element_index": 1, "depth": 1, "role": "AXTextField", "label": "Email", "value": "", "element_token": "s0000beef:1"},
            {"element_index": 2, "depth": 1, "role": "AXSecureTextField", "label": "Password", "value": "hunter2-standin", "is_password": true, "element_token": "s0000beef:2"},
            {"element_index": 3, "depth": 1, "role": "AXButton", "label": "Sign in", "element_token": "s0000beef:3"}
        ]}),
        _ => json!({"effect": "confirmed"}),
    };
    let mut content = vec![json!({"type": "text", "text": s.to_string()})];
    if name == "get_window_state" {
        content.insert(0, json!({"type": "image", "data": PNG, "mimeType": "image/png"}));
    }
    json!({"content": content, "structuredContent": s, "isError": false})
}

/// One value against one schema, as far as the driver's schemas go. `None`: it fits.
fn misfit(v: &Value, s: &Value, at: &str) -> Option<String> {
    let kind = |t: &str| match t {
        "string" => v.is_string(),
        "integer" => v.is_i64() || v.is_u64(),
        "number" => v.is_number(),
        "boolean" => v.is_boolean(),
        "object" => v.is_object(),
        "array" => v.is_array(),
        "null" => v.is_null(),
        _ => true,
    };
    match s.get("type") {
        Some(Value::String(t)) if !kind(t) => return Some(format!("{at}: not {t}")),
        Some(Value::Array(ts)) if !ts.iter().filter_map(Value::as_str).any(kind) => return Some(format!("{at}: wrong type")),
        _ => {}
    }
    if let Some(e) = s.get("enum").and_then(Value::as_array)
        && !e.contains(v)
    {
        return Some(format!("{at}: {v} is not one of {}", Value::Array(e.clone())));
    }
    if let (Some(m), Some(n)) = (s.get("minimum").and_then(Value::as_f64), v.as_f64())
        && n < m
    {
        return Some(format!("{at}: below {m}"));
    }
    if s.get("pattern").and_then(Value::as_str) == Some("^s[0-9a-f]{8}:[0-9]+$") {
        let t = v.as_str().unwrap_or("");
        let ok = t.split_once(':').is_some_and(|(a, b)| {
            a.len() == 9
                && a.starts_with('s')
                && a[1..].chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
                && !b.is_empty()
                && b.chars().all(|c| c.is_ascii_digit())
        });
        if !ok {
            return Some(format!("{at}: not an element token"));
        }
    }
    if let Some(o) = v.as_object() {
        let props = s.get("properties").and_then(Value::as_object);
        for r in s.get("required").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            if !o.contains_key(r) {
                return Some(format!("{at}: {r} is required"));
            }
        }
        for (k, x) in o {
            match props.and_then(|p| p.get(k)) {
                Some(ps) => {
                    if let Some(m) = misfit(x, ps, &format!("{at}.{k}")) {
                        return Some(m);
                    }
                }
                None if s.get("additionalProperties") == Some(&Value::Bool(false)) => return Some(format!("{at}: unknown field {k}")),
                None => {}
            }
        }
    }
    if let (Some(a), Some(items)) = (v.as_array(), s.get("items")) {
        for (i, x) in a.iter().enumerate() {
            if let Some(m) = misfit(x, items, &format!("{at}[{i}]")) {
                return Some(m);
            }
        }
    }
    None
}

/// r29-computer: as the real driver's `window_target.rs`: an action naming only a process with several windows is
/// refused (Windows' `explorer.exe`).
fn ambiguous(name: &str, args: &Value, c: &Value) -> Option<String> {
    if !matches!(name, "click" | "type_text" | "press_key" | "hotkey" | "scroll") {
        return None;
    }
    let named = |k: &str| args.get(k).is_some_and(|v| !v.is_null());
    if named("window_id") || named("element_token") || named("target") {
        return None;
    }
    let pid = args.get("pid").and_then(Value::as_u64)?;
    let n = windows(c).iter().filter(|w| w["pid"].as_u64() == Some(pid)).count();
    (n > 1).then(|| format!("pid {pid} owns more than one eligible top-level window: {n} windows. Provide window_id."))
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.first().map(String::as_str) != Some("mcp") {
        eprintln!("lumen-cua-standin: only `mcp`");
        std::process::exit(2);
    }
    let envs: serde_json::Map<String, Value> =
        std::env::vars().filter(|(k, _)| k.starts_with("CUA_")).map(|(k, v)| (k, Value::String(v))).collect();
    let _ = std::fs::write("cua-start.json", json!({"args": argv, "env": envs}).to_string());
    let mac: Value = serde_json::from_str(SCHEMAS).expect("the real driver's schemas");
    let win: Value = serde_json::from_str(SCHEMAS_WINDOWS).expect("the Windows driver's schemas");
    let log = Some("cua-calls.jsonl");
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let Ok(m) = serde_json::from_str::<Value>(&line) else { continue };
        let Some(id) = m.get("id").cloned() else { continue };
        let method = m.get("method").and_then(Value::as_str).unwrap_or("");
        let c = config();
        let schemas = if windows_os(&c) { &win } else { &mac };
        let result = match method {
            "initialize" => json!({"protocolVersion": "2025-06-18", "capabilities": {"tools": {}},
                "serverInfo": {"name": "cua-driver", "version": "0.0.0-standin"}}),
            // r29-computer: its tools, as the real one lists them (an older one, as the test says, lists none).
            "tools/list" if c["noList"] == true => {
                let _ = writeln!(out, "{}", json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Method not found"}}));
                let _ = out.flush();
                continue;
            }
            "tools/list" => json!({"tools": schemas["tools"].as_object().into_iter().flatten()
                .map(|(n, s)| json!({"name": n, "inputSchema": s})).collect::<Vec<_>>()}),
            "tools/call" => {
                let name = m.pointer("/params/name").and_then(Value::as_str).unwrap_or("").to_string();
                let args = m.pointer("/params/arguments").cloned().unwrap_or(json!({}));
                let wrong = match schemas.pointer(&format!("/tools/{name}")) {
                    Some(s) => misfit(&args, s, "arguments").or_else(|| ambiguous(&name, &args, &c)),
                    None => Some(format!("Lumen never calls {name}")),
                };
                if let Some(p) = &log
                    && let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p)
                {
                    let _ = writeln!(f, "{}", json!({"name": name, "arguments": args, "refused": wrong}));
                }
                match wrong {
                    Some(w) => json!({"content": [{"type": "text", "text": format!("invalid_arguments: {w}")}], "isError": true}),
                    None => answer(&name, &args, &c),
                }
            }
            _ => json!({}),
        };
        let _ = writeln!(out, "{}", json!({"jsonrpc": "2.0", "id": id, "result": result}));
        let _ = out.flush();
    }
}
