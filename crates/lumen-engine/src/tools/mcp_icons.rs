//! Round 16, lane mcp (Sam: "use its icons for the mcps"): the pictures her MCP servers give of themselves and their
//! tools (MCP's `icons`: `serverInfo.icons` in the answer to `initialize`, and each tool's `icons` in `tools/list`), so
//! a thread's step shows the server's own mark (`docs/TOOLS.md`, "Which server a step used").
//!
//! The engine reads them over a connection of its own to each of her servers that is on: a stdio server is started
//! with her values for that alone and stopped once it has answered; an HTTP one is asked at its address with her
//! headers. It is asked `initialize` and `tools/list`, nothing else, and never a tool is called. A server is read
//! again only when it changes, and one that failed (or gave nothing Lumen takes) not before a day has passed.
//!
//! What it takes, and nothing more: a `data:` URI of a PNG, JPEG, WebP or SVG; or an `https:` address, fetched once
//! by the engine, at most 64 KB, its answer a 200 (no redirect is followed anywhere), its bytes a picture of the type
//! it says, within 5 seconds. Never `http:`, `file:` or a path. Every picture goes through the engine's icon rules
//! (`icons::normalise_bytes`: an SVG checked strictly, a raster made again as a PNG of at most 96 px) and reaches the
//! apps as a `data:` URI with `mcp.list` and the `mcp` event; the app shows it only as an image. A tool's own picture
//! stands for its server's; for each look (light and dark) the one given for it, or for any look, nearest 16 px.

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use lumen_proto::*;
use serde_json::{Value, json};

use super::servers::Given;
use crate::engine::{Engine, State};

/// How long a server's start and its two answers may take, and a fetched picture.
const PROBE_TIME: Duration = Duration::from_secs(20);
const FETCH_TIME: Duration = Duration::from_secs(5);
/// A fetched picture's most bytes.
pub const FETCH_MAX: usize = 64 * 1024;
/// How long a server that gave nothing waits before it is asked again.
const RETRY: Duration = Duration::from_secs(24 * 60 * 60);
/// At most this many tools' pictures a server.
const TOOLS_MAX: usize = 200;

/// What the engine knows of a server's pictures.
#[derive(Debug, Clone)]
pub(crate) struct Read {
    /// What it was read for: its name, way, command, arguments and address (never a secret).
    key: String,
    at: Instant,
    icons: Option<McpServerIcons>,
    /// Round 23 settings (polish 17): whether it started when it was asked, and how many tools it listed.
    state: Option<McpServerState>,
}

/// The engine's knowledge of her servers' pictures, by server id, and the ones being read now.
#[derive(Debug, Default)]
pub(crate) struct IconsSt {
    read: HashMap<Id, Read>,
    reading: HashMap<Id, Id>,
    /// Not read at all (`Config.mcp_icons` off: tests that don't ask).
    off: bool,
}

impl IconsSt {
    pub(super) fn invalidate(&mut self, id: &str) {
        self.read.remove(id);
        self.reading.remove(id);
    }

    pub(crate) fn new(on: bool) -> IconsSt {
        IconsSt { off: !on, ..IconsSt::default() }
    }
}

fn key_of(s: &McpServer) -> String {
    json!([s.name, s.transport.as_str(), s.command, s.args, s.url]).to_string()
}

/// The pictures of her servers that are on, as the apps get them.
pub(crate) fn listed(st: &State) -> Vec<McpServerIcons> {
    st.tools
        .servers
        .iter()
        .filter(|s| s.on)
        .filter_map(|s| st.tools.icons.read.get(&s.id).filter(|r| r.key == key_of(s)).and_then(|r| r.icons.clone()))
        .collect()
}

/// Round 23 settings (polish 17): whether each of her servers that is on started when it was last asked, as far as
/// the engine has asked it (and for what it is now: a server changed since is not said to have started).
pub(crate) fn states(st: &State) -> Vec<McpServerState> {
    st.tools
        .servers
        .iter()
        .filter(|s| s.on)
        .filter_map(|s| st.tools.icons.read.get(&s.id).filter(|r| r.key == key_of(s)).and_then(|r| r.state.clone()))
        .collect()
}

/// Why a server's probe failed, from the engine's own words for it (`ask`'s errors), and those words kept short.
pub(crate) fn failed(server: &str, why: &str, at: Time) -> McpServerState {
    let w = why.to_ascii_lowercase();
    let kind = if w.starts_with("sign in") || w.contains("keystore") || w.contains("answered 401") || w.contains("answered 403") {
        McpFail::SignIn
    } else if w.starts_with("it did not start") || w.starts_with("server did not start") || w == "no command" || w == "no address" {
        McpFail::NoStart
    } else if w.contains("in time") {
        McpFail::Timeout
    } else {
        McpFail::NoAnswer
    };
    let detail: String = why.chars().take(120).collect();
    McpServerState { server: server.to_string(), started: false, tools: None, why: Some(kind), detail: Some(detail), at }
}

/// One picture an MCP server offers (`Icon` in the MCP schema).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Offered {
    pub src: String,
    pub mime: Option<String>,
    pub sizes: Vec<String>,
    pub theme: Option<String>,
}

pub(crate) fn offered(v: &Value) -> Vec<Offered> {
    v.as_array()
        .into_iter()
        .flatten()
        .take(16)
        .filter_map(|i| {
            Some(Offered {
                src: i["src"].as_str()?.to_string(),
                mime: i["mimeType"].as_str().map(str::to_string),
                sizes: i["sizes"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect(),
                theme: i["theme"].as_str().map(str::to_string),
            })
        })
        .collect()
}

/// How far an icon's sizes are from a step's 16 px ("any", or none given, counts as fitting).
fn distance(o: &Offered) -> u32 {
    if o.sizes.is_empty() || o.sizes.iter().any(|s| s == "any") {
        return 0;
    }
    o.sizes
        .iter()
        .filter_map(|s| s.split(['x', 'X']).next()?.parse::<u32>().ok())
        .map(|w| w.abs_diff(16))
        .min()
        .unwrap_or(u32::MAX)
}

/// For a look (`light` or `dark`): the icons given for it, else those for any look, nearest 16 px first.
pub(crate) fn choices<'a>(list: &'a [Offered], look: &str) -> Vec<&'a Offered> {
    let mut mine: Vec<&Offered> = list.iter().filter(|o| o.theme.as_deref() == Some(look)).collect();
    if mine.is_empty() {
        mine = list.iter().filter(|o| o.theme.as_deref().is_none_or(|t| t != "light" && t != "dark")).collect();
    }
    mine.sort_by_key(|o| distance(o));
    mine
}

/// A `data:` URI's type and bytes.
pub(crate) fn data_uri(src: &str) -> Result<(String, Vec<u8>), String> {
    let rest = src.strip_prefix("data:").ok_or("not a data URI")?;
    let (meta, data) = rest.split_once(',').ok_or("a data URI with no data")?;
    let mut parts = meta.split(';');
    let mime = parts.next().unwrap_or("").trim().to_ascii_lowercase();
    let base64 = parts.any(|p| p.trim().eq_ignore_ascii_case("base64"));
    if data.len() > FETCH_MAX * 2 {
        return Err(format!("an icon is at most {} KB", FETCH_MAX / 1024));
    }
    let bytes = if base64 {
        crate::util::b64_decode(data.trim()).ok_or("its base64 can't be read")?
    } else {
        percent_decode(data).ok_or("its text can't be read")?
    };
    Ok((mime, bytes))
}

fn percent_decode(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    Some(out)
}

/// Where a test's stand-in answers `https:` icon addresses (`LUMEN_MCP_ICON_STANDIN`, a loopback `http://` base): an
/// address `https://<host><path>` is asked there as `<base>/<host><path>`. Never set in a real engine.
fn standin() -> Option<String> {
    std::env::var("LUMEN_MCP_ICON_STANDIN").ok().filter(|b| b.starts_with("http://127.0.0.1:"))
}

/// Whether this engine calls only addresses on this computer (`LUMEN_NEXT_STANDINS_ONLY`, as `Services` reads it: the
/// fake agent's tests and checkers), so a server's picture is never fetched from the network there.
fn standins_only() -> bool {
    std::env::var("LUMEN_NEXT_STANDINS_ONLY").is_ok()
}

/// A picture's bytes from an `https:` address: once, at most 64 KB, a 200, within 5 seconds.
pub(crate) async fn fetch(src: &str) -> Result<Vec<u8>, String> {
    let rest = src.strip_prefix("https://").ok_or("only an https address is fetched")?;
    let url = match standin() {
        Some(base) => format!("{base}/{rest}"),
        None => src.to_string(),
    };
    let a = crate::bots::channels::http::request_max(&url, standins_only(), "GET", &[("Accept", "image/*")], None, FETCH_TIME, FETCH_MAX)
        .await?;
    if a.status != 200 {
        return Err(format!("its address answered {} (no redirect is followed)", a.status));
    }
    if a.body.len() > FETCH_MAX {
        return Err(format!("an icon is at most {} KB", FETCH_MAX / 1024));
    }
    Ok(a.body)
}

/// One offered picture made an icon: its `data:` URI, or why not.
pub(crate) async fn take(o: &Offered) -> Result<String, String> {
    let (mime, bytes) = if o.src.starts_with("data:") {
        data_uri(&o.src)?
    } else if o.src.starts_with("https://") {
        (o.mime.clone().unwrap_or_default().to_ascii_lowercase(), fetch(&o.src).await?)
    } else {
        return Err("only a data URI or an https address is taken".into());
    };
    if bytes.len() > FETCH_MAX {
        return Err(format!("an icon is at most {} KB", FETCH_MAX / 1024));
    }
    // Its type: what it says it is, where it says; an SVG is told by its text where it says nothing.
    let mime = if mime.is_empty() && bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'<') {
        "image/svg+xml".to_string()
    } else {
        mime
    };
    let n = crate::icons::normalise_bytes(&bytes, &mime)?;
    Ok(format!("data:{};base64,{}", n.mime, crate::util::b64_encode(&n.bytes)))
}

/// The first of a look's choices Lumen takes.
async fn first(list: &[Offered], look: &str) -> Option<String> {
    for o in choices(list, look) {
        if let Ok(uri) = take(o).await {
            return Some(uri);
        }
    }
    None
}

/// A server's or tool's picture for both looks; `None` when it gave nothing Lumen takes.
pub(crate) async fn icon_of(list: &[Offered]) -> Option<McpIcon> {
    if list.is_empty() {
        return None;
    }
    let light = first(list, "light").await;
    let dark = first(list, "dark").await;
    match (light, dark) {
        (None, None) => None,
        (Some(l), Some(d)) if l == d => Some(McpIcon { light: Some(l), dark: None }),
        (Some(l), d) => Some(McpIcon { light: Some(l), dark: d }),
        // Only one given for a dark look: it serves both.
        (None, Some(d)) => Some(McpIcon { light: Some(d), dark: None }),
    }
}

/// What a server offers: its own pictures and its tools'.
#[derive(Debug, Default)]
pub(crate) struct Offers {
    pub server: Vec<Offered>,
    pub tools: Vec<(String, Vec<Offered>)>,
    /// Round 23 settings: how many tools it listed (all of them, with a picture or not); `None`: no answer to
    /// `tools/list`.
    pub count: Option<u32>,
}

fn offers_of(init: &Value, tools: Option<&Value>) -> Offers {
    Offers {
        count: tools.and_then(|t| t["tools"].as_array()).map(|a| a.len().min(u32::MAX as usize) as u32),
        server: offered(&init["serverInfo"]["icons"]),
        tools: tools
            .and_then(|t| t["tools"].as_array())
            .into_iter()
            .flatten()
            .take(TOOLS_MAX)
            .filter_map(|t| Some((t["name"].as_str()?.to_string(), offered(&t["icons"]))))
            .filter(|(_, o)| !o.is_empty())
            .collect(),
    }
}

fn initialize() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-11-25", "capabilities": {},
        "clientInfo": {"name": "lumen-next", "title": "Lumen Next", "version": env!("CARGO_PKG_VERSION")}}})
}

async fn gateway_probe(g: Given, cwd: &std::path::Path, local: bool) -> Result<Offers, String> {
    tokio::time::timeout(PROBE_TIME, async {
        let mut session = super::upstream::Session::connect(g, cwd, local).await?;
        let tools = session.tools().await?;
        Ok::<_, &'static str>(offers_of(&session.info, Some(&json!({"tools":tools}))))
    }).await.map_err(|_| "it did not answer in time".to_string())?.map_err(str::to_string)
}

/// Asks a server `initialize` and `tools/list` over its own way.
pub(crate) async fn ask(g: &Given, cwd: &std::path::Path) -> Result<Offers, String> {
    tokio::time::timeout(PROBE_TIME, async {
        match g.transport {
            McpTransport::Http => ask_http(g).await,
            _ => ask_stdio(g, cwd).await,
        }
    })
    .await
    .map_err(|_| "it did not answer in time".to_string())?
}

async fn ask_stdio(g: &Given, cwd: &std::path::Path) -> Result<Offers, String> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    let program = g.command.as_deref().ok_or("no command")?;
    let mut cmd = crate::proc::command(std::path::Path::new(program));
    cmd.args(&g.args)
        .current_dir(cwd)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    for (k, v, _) in &g.env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().map_err(|e| format!("it did not start: {e}"))?;
    let mut input = child.stdin.take().ok_or("no input")?;
    let mut lines = tokio::io::BufReader::new(child.stdout.take().ok_or("no output")?).lines();
    let send = |v: Value| format!("{v}\n");
    input.write_all(send(initialize()).as_bytes()).await.map_err(|e| e.to_string())?;
    let mut init = None;
    let mut tools = None;
    let mut seen = 0usize;
    while let Some(l) = lines.next_line().await.map_err(|e| e.to_string())? {
        seen += l.len();
        if seen > 4 << 20 {
            break;
        }
        let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
        if v["id"] == 1 && init.is_none() {
            init = Some(v["result"].clone());
            let _ = input.write_all(send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).as_bytes()).await;
            let _ = input
                .write_all(send(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}})).as_bytes())
                .await;
        } else if v["id"] == 2 {
            tools = Some(v["result"].clone());
            break;
        }
    }
    // Stopped once it has answered: killed before its input closes (so it is ended, not left to wind down on its
    // own), then reaped.
    let _ = child.start_kill();
    drop(input);
    let _ = tokio::time::timeout(Duration::from_secs(2), child.wait()).await;
    let init = init.ok_or("it gave no answer to initialize")?;
    Ok(offers_of(&init, tools.as_ref()))
}

/// The JSON-RPC answer with `id` in an HTTP answer's body: JSON, or an event stream's `data:` lines.
pub(super) fn rpc_answer(body: &[u8], id: u64) -> Option<Value> {
    let text = String::from_utf8_lossy(body);
    let t = text.trim_start();
    if t.starts_with('{') {
        return serde_json::from_str::<Value>(t).ok().filter(|v| v["id"] == id);
    }
    t.lines()
        .filter_map(|l| l.strip_prefix("data:"))
        .filter_map(|d| serde_json::from_str::<Value>(d.trim()).ok())
        .find(|v| v["id"] == id)
}

async fn ask_http(g: &Given) -> Result<Offers, String> {
    let url = g.url.as_deref().ok_or("no address")?;
    let mut headers: Vec<(String, String)> =
        g.headers.iter().map(|(k, v, _)| (k.clone(), v.clone())).collect();
    headers.push(("Accept".into(), "application/json, text/event-stream".into()));
    let call = |h: &Vec<(String, String)>, body: Value| {
        let h: Vec<(String, String)> = h.clone();
        let url = url.to_string();
        async move {
            let refs: Vec<(&str, &str)> = h.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            crate::bots::channels::http::json(&url, standins_only(), "POST", &refs, Some(&body), PROBE_TIME).await
        }
    };
    let a = call(&headers, initialize()).await?;
    if !a.ok() {
        return Err(format!("it answered {}", a.status));
    }
    let init = rpc_answer(&a.body, 1).ok_or("it gave no answer to initialize")?["result"].clone();
    if let Some((_, sid)) = a.headers.iter().find(|(k, _)| k == "mcp-session-id") {
        headers.push(("Mcp-Session-Id".into(), sid.clone()));
    }
    let _ = call(&headers, json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).await;
    let tools = match call(&headers, json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}})).await {
        Ok(a) if a.ok() => rpc_answer(&a.body, 2).map(|v| v["result"].clone()),
        _ => None,
    };
    Ok(offers_of(&init, tools.as_ref()))
}

/// A server's offers made icons.
pub(crate) async fn icons(name: &str, o: &Offers) -> Option<McpServerIcons> {
    let icon = icon_of(&o.server).await;
    let mut tools = vec![];
    for (tool, list) in &o.tools {
        if let Some(i) = icon_of(list).await {
            tools.push(McpToolIcon { tool: tool.clone(), icon: i });
        }
    }
    (icon.is_some() || !tools.is_empty()).then(|| McpServerIcons { server: name.to_string(), icon, tools })
}

impl Engine {
    /// Round 23 settings (`mcp.check`): forgets what the engine found for one server and asks it again now.
    pub(crate) fn mcp_check(self: &Arc<Self>, id: &str) -> crate::engine::ApiResult<()> {
        {
            let mut st = self.lock();
            if !st.tools.servers.iter().any(|s| s.id == id) {
                return Err(crate::engine::ApiError::not_found("no such server"));
            }
            st.tools.icons.invalidate(id);
        }
        self.mcp_icons_refresh();
        Ok(())
    }

    /// Reads, in the background, the pictures of her servers that are on and not read yet (or changed since, or that
    /// gave nothing a day ago); tells her devices when any arrive.
    pub(crate) fn mcp_icons_refresh(self: &Arc<Self>) {
        let todo: Vec<(McpServer, Id)> = {
            let mut st = self.lock();
            if st.tools.icons.off {
                return;
            }
            let now = Instant::now();
            let todo: Vec<McpServer> = st
                .tools
                .servers
                .iter()
                .filter(|s| s.on && !st.tools.icons.reading.contains_key(&s.id))
                .filter(|s| match st.tools.icons.read.get(&s.id) {
                    None => true,
                    Some(r) if r.key != key_of(s) => true,
                    Some(r) => r.icons.is_none() && now.duration_since(r.at) >= RETRY,
                })
                .cloned()
                .collect();
            todo.into_iter().map(|s| {
                let probe = crate::util::new_id("probe");
                st.tools.icons.reading.insert(s.id.clone(), probe.clone());
                (s, probe)
            }).collect()
        };
        for (s, probe) in todo {
            let engine = self.clone();
            tokio::spawn(async move {
                let key = key_of(&s);
                let (id, name) = (s.id.clone(), s.name.clone());
                let gateway = s.gateway;
                let given = tokio::task::spawn_blocking(move || super::servers::given(s)).await.ok().flatten();
                let cwd = engine.home.clone();
                let at = crate::util::now_ms();
                let (got, state) = match given {
                    Some(g) => match if gateway {
                        gateway_probe(g, &cwd, engine.agent_registry_standins_only).await
                    } else { ask(&g, &cwd).await } {
                        Ok(o) => (
                            icons(&name, &o).await,
                            McpServerState { server: id.clone(), started: true, tools: o.count, why: None, detail: None, at },
                        ),
                        Err(why) => (None, failed(&id, &why, at)),
                    },
                    // Its secret could not be read from the keystore: as good as a refused sign-in.
                    None => (None, failed(&id, "its secret could not be read from the keystore", at)),
                };
                let mut st = engine.lock();
                // A credential change or another check supersedes this probe.
                if st.tools.icons.reading.get(&id) != Some(&probe) { return; }
                st.tools.icons.reading.remove(&id);
                // Told when its pictures or whether it started changed (not merely when it was asked).
                let same_state = |a: &McpServerState, b: &McpServerState| a.started == b.started && a.tools == b.tools && a.why == b.why;
                let changed = match st.tools.icons.read.get(&id) {
                    Some(r) => r.icons != got || r.state.as_ref().is_none_or(|s| !same_state(s, &state)),
                    None => true,
                };
                st.tools.icons.read.insert(id, Read { key, at: Instant::now(), icons: got, state: Some(state) });
                if changed {
                    engine.mcp_told(&mut st);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn o(src: &str, sizes: &[&str], theme: Option<&str>) -> Offered {
        Offered { src: src.into(), mime: None, sizes: sizes.iter().map(|s| s.to_string()).collect(), theme: theme.map(str::to_string) }
    }

    #[test]
    fn a_look_takes_its_own_icon_else_any_nearest_16() {
        let list = vec![o("a", &["64x64"], None), o("b", &["16x16"], None), o("c", &["32x32"], Some("dark"))];
        assert_eq!(choices(&list, "light").iter().map(|x| x.src.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        assert_eq!(choices(&list, "dark").iter().map(|x| x.src.as_str()).collect::<Vec<_>>(), ["c"]);
        assert_eq!(distance(&o("x", &["any"], None)), 0);
    }

    #[test]
    fn data_uris_are_read_and_only_pictures_taken() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect width="16" height="16"/></svg>"#;
        let (m, b) = data_uri(&format!("data:image/svg+xml;base64,{}", crate::util::b64_encode(svg.as_bytes()))).unwrap();
        assert_eq!((m.as_str(), b.as_slice()), ("image/svg+xml", svg.as_bytes()));
        let (_, b) = data_uri("data:image/svg+xml,%3Csvg%3E").unwrap();
        assert_eq!(b, b"<svg>");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let ok = rt.block_on(take(&o(&format!("data:image/svg+xml;base64,{}", crate::util::b64_encode(svg.as_bytes())), &[], None)));
        assert!(ok.unwrap().starts_with("data:image/svg+xml;base64,"));
        let script = r#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;
        assert!(rt.block_on(take(&o(&format!("data:image/svg+xml;base64,{}", crate::util::b64_encode(script.as_bytes())), &[], None))).is_err());
        let outside = r#"<svg xmlns="http://www.w3.org/2000/svg"><image href="https://example.com/x.png"/></svg>"#;
        assert!(rt.block_on(take(&o(&format!("data:image/svg+xml;base64,{}", crate::util::b64_encode(outside.as_bytes())), &[], None))).is_err());
        assert!(rt.block_on(take(&o("http://example.com/a.png", &[], None))).is_err(), "never http");
        assert!(rt.block_on(take(&o("file:///etc/passwd", &[], None))).is_err(), "never a file");
        assert!(rt.block_on(take(&o("/tmp/a.png", &[], None))).is_err(), "never a path");
        // A PNG that says it is a JPEG is refused; a huge one too.
        let mut png = Vec::new();
        image::RgbaImage::new(4, 4).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let png_uri = |mime: &str| format!("data:{mime};base64,{}", crate::util::b64_encode(&png));
        assert!(rt.block_on(take(&o(&png_uri("image/png"), &[], None))).unwrap().starts_with("data:image/png;base64,"));
        assert!(rt.block_on(take(&o(&png_uri("image/jpeg"), &[], None))).is_err());
        let big = format!("data:image/png;base64,{}", crate::util::b64_encode(&vec![0u8; FETCH_MAX + 1]));
        assert!(rt.block_on(take(&o(&big, &[], None))).is_err());
    }

    #[test]
    fn a_failure_is_named_from_the_engines_words() {
        // Round 23 settings: the app words its line and its key from this (Sign in…, Edit…, Try again).
        let cases = [
            ("it answered 401", McpFail::SignIn),
            ("it answered 403", McpFail::SignIn),
            ("it did not start: No such file or directory (os error 2)", McpFail::NoStart),
            ("no command", McpFail::NoStart),
            ("it did not answer in time", McpFail::Timeout),
            ("it gave no answer to initialize", McpFail::NoAnswer),
            ("it answered 500", McpFail::NoAnswer),
        ];
        for (words, want) in cases {
            let s = failed("s", words, 7);
            assert_eq!((s.started, s.why, s.at), (false, Some(want), 7), "{words}");
            assert_eq!(s.detail.as_deref(), Some(words));
        }
        assert_eq!(failed("s", &"x".repeat(500), 1).detail.unwrap().chars().count(), 120, "kept short");
        // The tools counted are all it listed, with a picture or not.
        let o = offers_of(&json!({}), Some(&json!({"tools": [{"name": "a"}, {"name": "b"}]})));
        assert_eq!(o.count, Some(2));
        assert_eq!(offers_of(&json!({}), None).count, None);
    }

    #[test]
    fn an_event_stream_answer_is_read() {
        let body = b"event: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"serverInfo\":{\"name\":\"x\"}}}\n\n";
        assert_eq!(rpc_answer(body, 1).unwrap()["result"]["serverInfo"]["name"], "x");
        assert!(rpc_answer(br#"{"jsonrpc":"2.0","id":2,"result":{}}"#, 1).is_none());
    }
}
