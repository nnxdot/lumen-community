//! r27-computer: Cua Driver (github.com/trycua/cua, `libs/cua-driver`, MIT), started on demand as `cua-driver mcp`
//! and spoken to over stdio, one JSON-RPC message a line (MCP `2025-06-18`, its legacy `initialize` flow). Lumen
//! carries it beside lumen-engine (`app/tools/fetch-cua-driver.mjs`); `LUMEN_CUA_DRIVER` names another (the tests'
//! stand-in, `src/bin/lumen-cua-standin.rs`). Never looked for on PATH, and never its perception extension.
//!
//! r28-computer (item 117): how it is started, from the real driver (0.73.4, its `mcp --help`, its tool list and its
//! EMBEDDING.md): see [`launch`].

use std::{
    collections::HashMap,
    path::PathBuf,
    process::Stdio,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, Command},
    sync::oneshot,
};

/// The longest one call to the driver may take.
pub const CALL_SECS: u64 = 30;

/// Where Cua Driver is: `LUMEN_CUA_DRIVER`, else beside this engine's own program. `None` when it is not there.
pub fn path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LUMEN_CUA_DRIVER").filter(|p| !p.is_empty()) {
        let p = PathBuf::from(p);
        return p.is_file().then_some(p);
    }
    let exe = std::env::current_exe().ok()?;
    let name = if cfg!(windows) { "cua-driver.exe" } else { "cua-driver" };
    let p = exe.parent()?.join(name);
    p.is_file().then_some(p)
}

/// r28-computer: the driver's arguments and environment.
///
/// - **macOS: `mcp --direct --embedded`, with `CUA_DRIVER_EMBEDDED=1`.** A bare `cua-driver mcp` on a Mac proxies to an
///   installed CuaDriver.app, and the standalone driver disclaims its parent so its grants belong to
///   `com.trycua.driver`: she would have to allow a second program ("CuaDriver") in Privacy & Security. Direct and
///   embedded, it runs in this MCP process, never prompts, never relaunches anything, and stays in Lumen's
///   responsibility chain (Lumen.app starts the engine, the engine starts the driver), so macOS answers its
///   Accessibility and Screen Recording checks with Lumen's own grants: the one switch she turns on, for Lumen.
/// - **Windows and Linux: `mcp`**, which there owns its runtime and ends when its input closes; neither asks for a
///   permission. A Wayland session gets the driver's native Wayland support (`CUA_DRIVER_RS_ENABLE_WAYLAND=1`), else it
///   would only see XWayland's windows.
/// - **Everywhere:** Cua's `standard` permission mode (no prompts of its own; Lumen's guard is the one that asks), no
///   update check and no telemetry (nothing leaves the computer because Lumen started it; Lumen's own updates bring a
///   new driver), its state in the engine's own folder (`cua-driver/`), and no `run_script` (Lumen never calls it).
pub fn launch(home: &std::path::Path, mac: bool, session: Option<&str>) -> (Vec<String>, Vec<(String, String)>) {
    let mut args = vec!["mcp".to_string()];
    let own = home.join("cua-driver");
    let mut envs: Vec<(String, String)> = [
        ("CUA_DRIVER_PERMISSION_MODE", "standard"),
        ("CUA_DRIVER_RS_UPDATE_CHECK", "false"),
        ("CUA_DRIVER_RS_TELEMETRY_ENABLED", "0"),
        ("CUA_TELEMETRY_ENABLED", "false"),
        ("CUA_DRIVER_DISABLE_RUN_SCRIPT", "1"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    envs.push(("CUA_DRIVER_RS_HOME".into(), own.to_string_lossy().into_owned()));
    envs.push(("CUA_DRIVER_TELEMETRY_HOME".into(), own.join("telemetry").to_string_lossy().into_owned()));
    if mac {
        args.extend(["--direct".to_string(), "--embedded".to_string()]);
        envs.push(("CUA_DRIVER_EMBEDDED".into(), "1".into()));
    } else if session.is_some_and(|s| s.eq_ignore_ascii_case("wayland")) {
        envs.push(("CUA_DRIVER_RS_ENABLE_WAYLAND".into(), "1".into()));
    }
    (args, envs)
}

type Waiters = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>>;

/// One running driver.
pub struct Driver {
    child: Mutex<Option<Child>>,
    stdin: tokio::sync::Mutex<ChildStdin>,
    waiters: Waiters,
    next: AtomicU64,
    /// Its version, as its `initialize` said.
    pub version: Option<String>,
    /// r29-computer (item 127): each tool's input schema, as this very driver lists them (`tools/list`), so a call
    /// carries only what it takes. Empty when it listed none: then the pinned list ([`PINNED`]) is used.
    pub schemas: HashMap<String, Value>,
}

/// r29-computer: the real driver's tools as read once from 0.73.4 on a Mac (`cua-driver-tools.json`), for a driver
/// that doesn't list its own.
pub const PINNED: &str = include_str!("cua-driver-tools.json");

fn pinned() -> &'static HashMap<String, Value> {
    static P: std::sync::OnceLock<HashMap<String, Value>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        serde_json::from_str::<Value>(PINNED)
            .ok()
            .and_then(|v| v.get("tools").and_then(Value::as_object).cloned())
            .map(|m| m.into_iter().collect())
            .unwrap_or_default()
    })
}

/// r29-computer: the input schemas in a `tools/list` answer, by tool.
pub fn schemas_of(list: &Value) -> HashMap<String, Value> {
    list.get("tools")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|t| Some((t.get("name")?.as_str()?.to_string(), t.get("inputSchema").cloned().unwrap_or(Value::Null))))
        .collect()
}

/// r29-computer (item 127): one call's arguments, shaped to what this driver's tool takes (its input schema).
///
/// Her Windows PC refused `screenshot_format` on `get_window_state` and a `scroll` there named no window: the drivers
/// for each system list different arguments (0.73.4's Windows tools take no `screenshot_format`, and no `target`: a
/// window is named flat, `pid` and `window_id`). So:
/// - a `target` window the tool doesn't list goes in flat, as `pid` and `window_id`;
/// - an argument the tool doesn't list is never sent (where the schema says no others are taken);
/// - a tool the driver doesn't list, or a schema with no properties, is sent as it is.
pub fn shape(schema: Option<&Value>, mut args: Value) -> Value {
    let Some(props) = schema.and_then(|s| s.get("properties")).and_then(Value::as_object) else { return args };
    let closed = schema.and_then(|s| s.get("additionalProperties")) != Some(&Value::Bool(true));
    let Some(o) = args.as_object_mut() else { return args };
    if !props.contains_key("target")
        && let Some(t) = o.remove("target")
        && t.get("kind").and_then(Value::as_str) == Some("window")
    {
        for k in ["pid", "window_id"] {
            if let Some(v) = t.get(k).filter(|_| props.contains_key(k) && !o.contains_key(k)) {
                o.insert(k.into(), v.clone());
            }
        }
    }
    if closed {
        o.retain(|k, _| props.contains_key(k));
    }
    args
}

impl Driver {
    /// Starts the driver and says hello. Its permission mode is Cua's own `standard` (no prompts of its own): Lumen's
    /// guard is the one that asks.
    /// It runs in the engine's own data folder (`home`), so nothing it writes lands anywhere else.
    pub async fn start(program: &std::path::Path, home: &std::path::Path) -> Result<Arc<Driver>, String> {
        let mut cmd = Command::new(program);
        let (args, envs) = launch(home, cfg!(target_os = "macos"), std::env::var("XDG_SESSION_TYPE").ok().as_deref());
        cmd.args(args)
            .envs(envs)
            .current_dir(home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let mut child = cmd.spawn().map_err(|e| format!("Cua Driver did not start: {e}"))?;
        let stdin = child.stdin.take().ok_or("Cua Driver gave no input")?;
        let stdout = child.stdout.take().ok_or("Cua Driver gave no output")?;
        let waiters: Waiters = Arc::default();
        let w = waiters.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
                let Some(id) = v.get("id").and_then(Value::as_u64) else { continue };
                let r = match v.get("error") {
                    Some(e) => Err(e.get("message").and_then(Value::as_str).unwrap_or("Cua Driver failed.").to_string()),
                    None => Ok(v.get("result").cloned().unwrap_or(Value::Null)),
                };
                if let Some(tx) = w.lock().unwrap_or_else(|p| p.into_inner()).remove(&id) {
                    let _ = tx.send(r);
                }
            }
            // It ended: every call still waiting fails.
            for (_, tx) in w.lock().unwrap_or_else(|p| p.into_inner()).drain() {
                let _ = tx.send(Err("Cua Driver stopped.".into()));
            }
        });
        let mut d = Driver {
            child: Mutex::new(Some(child)),
            stdin: tokio::sync::Mutex::new(stdin),
            waiters,
            next: AtomicU64::new(1),
            version: None,
            schemas: HashMap::new(),
        };
        let hello = d
            .request(
                "initialize",
                json!({"protocolVersion": "2025-06-18", "capabilities": {},
                    "clientInfo": {"name": "lumen", "version": env!("CARGO_PKG_VERSION")}}),
            )
            .await?;
        d.version = hello.pointer("/serverInfo/version").and_then(Value::as_str).map(str::to_string);
        d.notify("notifications/initialized").await;
        // r29-computer: what this driver's tools take, read from it, not assumed (a driver that can't list them: the
        // pinned list).
        if let Ok(list) = d.request("tools/list", json!({})).await {
            d.schemas = schemas_of(&list);
        }
        Ok(Arc::new(d))
    }

    async fn send(&self, msg: &Value) -> Result<(), String> {
        let mut line = msg.to_string();
        line.push('\n');
        let mut w = self.stdin.lock().await;
        w.write_all(line.as_bytes()).await.map_err(|_| "Cua Driver stopped.".to_string())?;
        w.flush().await.map_err(|_| "Cua Driver stopped.".to_string())
    }

    async fn notify(&self, method: &str) {
        let _ = self.send(&json!({"jsonrpc": "2.0", "method": method})).await;
    }

    async fn request(&self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        self.waiters.lock().unwrap_or_else(|p| p.into_inner()).insert(id, tx);
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})).await?;
        match tokio::time::timeout(Duration::from_secs(CALL_SECS), rx).await {
            Ok(Ok(r)) => r,
            Ok(Err(_)) => Err("Cua Driver stopped.".into()),
            Err(_) => {
                self.waiters.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
                Err("Cua Driver did not answer in time.".into())
            }
        }
    }

    /// One of the driver's tools: its result (`content`, `structuredContent`, `isError`).
    /// r29-computer: shaped to what the tool takes ([`shape`]).
    pub async fn call(&self, tool: &str, args: Value) -> Result<Value, String> {
        let args = self.shaped(tool, args);
        let r = self.request("tools/call", json!({"name": tool, "arguments": args})).await?;
        if r.get("isError") == Some(&Value::Bool(true)) {
            return Err(text_of(&r).unwrap_or_else(|| "Cua Driver could not do it.".into()));
        }
        Ok(r)
    }

    /// A call's arguments as this driver's tool takes them: its own list, else the pinned one.
    pub fn shaped(&self, tool: &str, args: Value) -> Value {
        let schema = if self.schemas.is_empty() { pinned().get(tool) } else { self.schemas.get(tool) };
        shape(schema, args)
    }

    /// Stops it at once, with every call it was making.
    pub fn stop(&self) {
        if let Some(mut c) = self.child.lock().unwrap_or_else(|p| p.into_inner()).take() {
            let _ = c.start_kill();
        }
        for (_, tx) in self.waiters.lock().unwrap_or_else(|p| p.into_inner()).drain() {
            let _ = tx.send(Err("Stopped.".into()));
        }
    }

    pub fn running(&self) -> bool {
        self.child.lock().unwrap_or_else(|p| p.into_inner()).as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None)))
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A tool result's structured part: `structuredContent`, else its first text read as JSON.
pub fn structured(r: &Value) -> Value {
    if let Some(s) = r.get("structuredContent").filter(|v| v.is_object()) {
        return s.clone();
    }
    text_of(r).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

/// r28-computer: what an action did, as the real driver says it (its `ActionResult`: `effect` is `confirmed`, `partial`,
/// `unverifiable`, `suspected_noop` or `refused`; an MCP error is a failure of its own). Refused is a failure with the
/// driver's words; anything short of confirmed goes on, with its words for the agent (look again to be sure); confirmed,
/// or an answer with no effect at all, says nothing more.
pub fn acted(r: &Value) -> Result<Option<String>, String> {
    let s = structured(r);
    let words = || {
        s.pointer("/error/hint")
            .or_else(|| s.get("hint"))
            .or_else(|| s.get("summary"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| text_of(r))
            .map(|w| crate::util::cap_chars(&crate::agents::one_line(&w), 400))
    };
    match s.get("effect").and_then(Value::as_str) {
        Some("refused") => Err(match words() {
            Some(w) => format!("Cua Driver could not do it: {w}"),
            None => "Cua Driver could not do it.".into(),
        }),
        None | Some("confirmed") => Ok(None),
        Some(_) => Ok(Some(match words() {
            Some(w) => format!("The app gave no sign it took effect ({w}). Look again to be sure."),
            None => "The app gave no sign it took effect. Look again to be sure.".into(),
        })),
    }
}

/// A tool result's first text.
pub fn text_of(r: &Value) -> Option<String> {
    r.get("content")?
        .as_array()?
        .iter()
        .find(|c| c.get("type").and_then(Value::as_str) == Some("text"))
        .and_then(|c| c.get("text").and_then(Value::as_str))
        .map(str::to_string)
}

/// A tool result's first picture, as base64 PNG (or another type, with it).
pub fn image_of(r: &Value) -> Option<(String, String)> {
    let c = r.get("content")?.as_array()?.iter().find(|c| c.get("type").and_then(Value::as_str) == Some("image"))?;
    Some((
        c.get("data")?.as_str()?.to_string(),
        c.get("mimeType").and_then(Value::as_str).unwrap_or("image/png").to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(envs: &'a [(String, String)], k: &str) -> Option<&'a str> {
        envs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }

    #[test]
    fn an_action_refused_is_a_failure_and_an_unsure_one_says_so() {
        let r = |s: Value| json!({"content": [{"type": "text", "text": "x"}], "structuredContent": s});
        assert_eq!(acted(&r(json!({"effect": "confirmed", "route": "accessibility"}))), Ok(None));
        assert_eq!(acted(&json!({"content": [{"type": "text", "text": "ok"}]})), Ok(None));
        let e = acted(&r(json!({"effect": "refused", "route": "accessibility", "error": {"code": "target_focus_unconfirmed", "hint": "Click the field first."}})));
        assert_eq!(e, Err("Cua Driver could not do it: Click the field first.".into()));
        let u = acted(&r(json!({"effect": "unverifiable", "route": "synthetic_events", "summary": "Sent, effect not verified: pressed cmd+r"}))).unwrap();
        assert!(u.is_some_and(|w| w.contains("pressed cmd+r") && w.contains("Look again")));
    }

    /// r29-computer (item 127): 0.73.4's Windows `get_window_state` and `scroll`, as its source lists them.
    fn windows_schema(tool: &str) -> Value {
        match tool {
            "get_window_state" => json!({"type": "object", "required": ["pid", "window_id"], "additionalProperties": false, "properties": {
                "session": {}, "pid": {}, "window_id": {}, "capture_mode": {}, "include_accessibility_tree": {}, "include_screenshot": {},
                "screenshot_out_file": {}, "query": {}, "max_elements": {}, "max_depth": {}, "timeout_ms": {}, "max_image_dimension": {},
                "max_dimension": {}, "tree_format": {}, "display_only": {}, "full_output": {}, "since": {}, "verbose": {}}}),
            _ => json!({"type": "object", "required": ["direction"], "additionalProperties": false, "properties": {
                "session": {}, "pid": {}, "direction": {}, "by": {}, "amount": {}, "x": {}, "y": {}, "window_id": {}, "element_token": {},
                "scope": {}, "delivery_mode": {}}}),
        }
    }

    #[test]
    fn r29_an_argument_the_driver_doesnt_list_is_never_sent() {
        let look = json!({"pid": 7, "window_id": 9, "include_screenshot": true, "tree_format": "elements", "screenshot_format": "png"});
        let sent = shape(Some(&windows_schema("get_window_state")), look.clone());
        assert_eq!(sent.get("screenshot_format"), None);
        assert_eq!(sent["window_id"], json!(9));
        assert_eq!(sent["tree_format"], json!("elements"));
        // The Mac's lists it: kept.
        let mac = pinned().get("get_window_state").cloned();
        assert_eq!(shape(mac.as_ref(), look.clone())["screenshot_format"], json!("png"));
        // A tool it doesn't list, or no schema at all: sent as it is.
        assert_eq!(shape(None, look.clone()), look);
        assert_eq!(shape(Some(&json!({"type": "object", "properties": {"pid": {}}, "additionalProperties": true})), look.clone()), look);
    }

    #[test]
    fn r29_a_window_target_goes_flat_where_the_tool_takes_no_target() {
        let a = json!({"target": {"kind": "window", "pid": 15232, "window_id": 2764374}, "direction": "down", "x": 3.0, "y": 4.0});
        let sent = shape(Some(&windows_schema("scroll")), a.clone());
        assert_eq!(sent, json!({"pid": 15232, "window_id": 2764374, "direction": "down", "x": 3.0, "y": 4.0}));
        // The Mac's scroll takes a target: left as it is.
        let mac = pinned().get("scroll").cloned();
        assert_eq!(shape(mac.as_ref(), a.clone()), a);
        // A tools/list answer, read into schemas by name.
        let list = json!({"tools": [{"name": "scroll", "inputSchema": windows_schema("scroll")}, {"name": "list_apps"}]});
        let s = schemas_of(&list);
        assert!(s.get("scroll").is_some_and(|x| x.get("properties").is_some()));
        assert_eq!(s.get("list_apps"), Some(&Value::Null));
    }

    #[test]
    fn a_mac_runs_it_embedded_in_lumens_name() {
        let (args, envs) = launch(std::path::Path::new("/h"), true, None);
        assert_eq!(args, ["mcp", "--direct", "--embedded"]);
        assert_eq!(env(&envs, "CUA_DRIVER_EMBEDDED"), Some("1"));
        assert_eq!(env(&envs, "CUA_DRIVER_PERMISSION_MODE"), Some("standard"));
        assert_eq!(env(&envs, "CUA_DRIVER_RS_UPDATE_CHECK"), Some("false"));
        assert_eq!(env(&envs, "CUA_DRIVER_RS_TELEMETRY_ENABLED"), Some("0"));
        assert_eq!(env(&envs, "CUA_TELEMETRY_ENABLED"), Some("false"));
        assert_eq!(env(&envs, "CUA_DRIVER_RS_HOME"), Some(std::path::Path::new("/h/cua-driver").to_str().unwrap()));
        assert_eq!(env(&envs, "CUA_DRIVER_RS_ENABLE_WAYLAND"), None);
    }

    #[test]
    fn windows_and_linux_run_plain_mcp_and_wayland_natively() {
        let (args, envs) = launch(std::path::Path::new("/h"), false, Some("x11"));
        assert_eq!(args, ["mcp"]);
        assert_eq!(env(&envs, "CUA_DRIVER_EMBEDDED"), None);
        assert_eq!(env(&envs, "CUA_DRIVER_RS_ENABLE_WAYLAND"), None);
        let (_, envs) = launch(std::path::Path::new("/h"), false, Some("wayland"));
        assert_eq!(env(&envs, "CUA_DRIVER_RS_ENABLE_WAYLAND"), Some("1"));
        assert_eq!(env(&envs, "CUA_DRIVER_RS_UPDATE_CHECK"), Some("false"));
    }
}
