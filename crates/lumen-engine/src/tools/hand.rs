//! How a thread's run hands its agent Lumen's tools and her own MCP servers, each agent in its own way, for this run
//! alone (`docs/TOOLS.md`). Lumen never writes an agent's own settings, and never into her project. A secret value is
//! never put on a command line (the computer's other users can read those) or in a file: it goes in the agent's
//! environment, named there by a variable of Lumen's (`LUMEN_MCP_<n>_<KEY>`), or as its own name where the agent
//! takes only that (Codex's `env_vars`).

use std::path::PathBuf;

use serde_json::{Map, Value, json};

use super::servers::Given;
use crate::agents::RunCtx;

/// What a run adds to its agent's command line and environment, and a file of Lumen's own it removes at the end.
#[derive(Debug, Default)]
pub struct Handed {
    pub args: Vec<String>,
    pub env: Vec<(String, Option<String>)>,
    file: Option<PathBuf>,
}

impl Drop for Handed {
    fn drop(&mut self) {
        if let Some(f) = self.file.take() {
            let _ = std::fs::remove_file(f);
        }
    }
}

/// The environment variable a secret is given in.
fn var(n: usize, key: &str) -> String {
    let k: String = key.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { '_' }).collect();
    format!("LUMEN_MCP_{n}_{k}")
}

/// Lumen's address for a run without its token, and the token: `http://127.0.0.1:<port>/mcp`, `<token>`.
fn split(url: &str) -> Option<(String, String)> {
    let (base, token) = url.rsplit_once("/mcp/")?;
    Some((format!("{base}/mcp"), token.to_string()))
}

/// R25-WAKE.md: how long Claude Code and Codex are told to wait for one of Lumen's calls (Claude Code's per-server
/// `timeout`, Codex's `tool_timeout_sec`). R25-LIMITS.md: measured on the real agents, each cuts a call at exactly this
/// (Claude Code 2.1.337 "timed out after 900s", Codex 0.172 "timed out awaiting tools/call after 900s"), so Lumen's own
/// waits end `tools::LIMIT_MARGIN` inside it (`tools::call_wait`).
pub const CALL_SECS: u64 = 900;

/// R25-LIMITS.md: the `timeout` Lumen gives OpenCode's `lumen` server, in seconds (`opencode.rs`, in milliseconds there).
/// OpenCode 2.4 makes a server's `timeout` its start-up, tool-list and call limit alike (12 hours for a call without
/// one); measured, a 900-second call under it was waited for and its answer taken.
pub const OPENCODE_CALL_SECS: u64 = 1800;

/// The file Claude Code's MCP servers for a thread's run are given in, beside its settings.
pub fn claude_path(ctx: &RunCtx) -> PathBuf {
    ctx.home.join("runs").join(format!("{}-claude-mcp.json", ctx.thread_id))
}

/// How an agent's `mcpServers` JSON names a value given in its environment, and how it reads a plain one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Style {
    /// Claude Code: `${NAME}`; a `type` on each server.
    Claude,
    /// Cursor's `mcp.json`: `${env:NAME}` (read in `@cursor/sdk` 1.5.3's loader, which the CLI shares).
    Cursor,
    /// Pi's `registerMcpServer`: `${NAME}`; a plain value with `$` and `!` escaped (`$$`, `$!`), as a value that
    /// begins with `!` is a command Pi would run (`resolve-config-value.js` in `@earendil-works/pi-coding-agent` 1.7.0).
    Pi,
}

/// A plain value for Pi, read back as itself.
fn pi_plain(v: &str) -> String {
    let mut o = String::with_capacity(v.len());
    for c in v.chars() {
        match c {
            '$' => o.push_str("$$"),
            '!' => o.push_str("$!"),
            c => o.push(c),
        }
    }
    o
}

/// Her servers as `mcpServers` entries in an agent's own JSON shape: a secret's value is named by a variable of
/// Lumen's (`LUMEN_MCP_<n>_<KEY>`) and put in the agent's environment (`h.env`), never in the JSON.
pub(crate) fn entries(servers: &[Given], style: Style, h: &mut Handed) -> Map<String, Value> {
    let mut out = Map::new();
    for (n, g) in servers.iter().enumerate() {
        let mut vals = |vs: &[(String, String, bool)]| -> Map<String, Value> {
            vs.iter()
                .map(|(k, v, secret)| {
                    if *secret {
                        let name = var(n + 1, k);
                        h.env.push((name.clone(), Some(v.clone())));
                        let r = if style == Style::Cursor { format!("${{env:{name}}}") } else { format!("${{{name}}}") };
                        (k.clone(), json!(r))
                    } else if style == Style::Pi {
                        (k.clone(), json!(pi_plain(v)))
                    } else {
                        (k.clone(), json!(v))
                    }
                })
                .collect()
        };
        let mut e = match g.transport {
            lumen_proto::McpTransport::Http => json!({"url": g.url, "headers": Value::Object(vals(&g.headers))}),
            _ => json!({"command": g.command, "args": g.args, "env": Value::Object(vals(&g.env))}),
        };
        if style == Style::Claude {
            e["type"] = json!(if g.transport == lumen_proto::McpTransport::Http { "http" } else { "stdio" });
        }
        out.insert(g.name.clone(), e);
    }
    out
}

/// Lumen's address for a run: a bot's job's own, or the thread's.
fn lumen_url(ctx: &RunCtx) -> Option<&str> {
    ctx.tools.as_ref().map(|t| t.url.as_str()).or(ctx.thread_tools.as_deref())
}

/// Claude Code in a thread or a bot's job: `--mcp-config <file>` (Lumen's tools and her servers, the file owner-only in
/// Lumen's own folder), `--allowedTools mcp__lumen` (the engine judges each call), never `--strict-mcp-config`, so the
/// servers she set up in Claude Code itself still load (round 16, lane mcp: a bot's job too). Her servers' tools are
/// not allowed here: Claude Code's own permission mode holds them to the level, asking through Lumen where it asks.
pub fn claude(ctx: &RunCtx) -> Handed {
    let mut h = Handed::default();
    let mut servers = Map::new();
    if let Some(url) = lumen_url(ctx) {
        // R25-WAKE.md: Claude Code gives an HTTP server's call 60 seconds to its first byte unless the server has a
        // tool time limit of its own (its MCP docs), and Lumen's answer is one piece, sent when the call ends: a
        // `wait_for_thread` or an `ask_user` was cut at a minute. Lumen's calls end inside this (`tools::call_wait`).
        servers.insert("lumen".into(), json!({"type": "http", "url": url, "timeout": CALL_SECS * 1000}));
    }
    servers.extend(entries(&ctx.servers, Style::Claude, &mut h));
    if servers.is_empty() {
        return h;
    }
    let file = claude_path(ctx);
    let body = json!({"mcpServers": Value::Object(servers)}).to_string();
    if crate::agents::claude::write_private(&file, &body).is_err() {
        return Handed::default();
    }
    h.args = vec!["--mcp-config".into(), file.to_string_lossy().into_owned()];
    if lumen_url(ctx).is_some() {
        h.args.extend(["--allowedTools".into(), "mcp__lumen".into()]);
    }
    h.file = Some(file);
    h
}

/// A TOML string.
fn toml(s: &str) -> String {
    // A JSON string is a TOML basic string: the same escapes.
    json!(s).to_string()
}

/// A TOML inline table of strings.
fn toml_table(kv: &[(String, String)]) -> String {
    let inner: Vec<String> = kv.iter().map(|(k, v)| format!("{} = {}", toml(k), toml(v))).collect();
    format!("{{{}}}", inner.join(", "))
}

/// Codex in a thread: `-c mcp_servers.<name>.…` for Lumen's tools (the token in Codex's environment, by
/// `bearer_token_env_var`) and each of her servers (a secret by `env_vars`, `bearer_token_env_var` or
/// `env_http_headers`, its value in Codex's environment). A bot's job the same (round 16, lane mcp), its own address
/// for Lumen's tools; her servers' tools follow Codex's own approvals at the job's level, as in a thread.
pub fn codex(ctx: &RunCtx) -> Handed {
    let mut h = Handed::default();
    let mut c = |k: String| {
        h.args.push("-c".into());
        h.args.push(k);
    };
    let mut env = vec![];
    if let Some((base, token)) = lumen_url(ctx).and_then(split) {
        c(format!("mcp_servers.lumen.url={}", toml(&base)));
        c("mcp_servers.lumen.bearer_token_env_var=\"LUMEN_TOOLS_TOKEN\"".into());
        c(format!("mcp_servers.lumen.tool_timeout_sec={CALL_SECS}"));
        env.push(("LUMEN_TOOLS_TOKEN".to_string(), Some(token)));
    }
    for (n, g) in ctx.servers.iter().enumerate() {
        let at = format!("mcp_servers.{}", g.name);
        match g.transport {
            lumen_proto::McpTransport::Http => {
                c(format!("{at}.url={}", toml(g.url.as_deref().unwrap_or(""))));
                let plain: Vec<(String, String)> =
                    g.headers.iter().filter(|v| !v.2).map(|v| (v.0.clone(), v.1.clone())).collect();
                if !plain.is_empty() {
                    c(format!("{at}.http_headers={}", toml_table(&plain)));
                }
                let mut by_env = vec![];
                for (k, v, _) in g.headers.iter().filter(|v| v.2) {
                    let name = var(n + 1, k);
                    match (k.eq_ignore_ascii_case("authorization"), v.strip_prefix("Bearer ")) {
                        (true, Some(token)) => {
                            c(format!("{at}.bearer_token_env_var={}", toml(&name)));
                            env.push((name, Some(token.to_string())));
                        }
                        _ => {
                            by_env.push((k.clone(), name.clone()));
                            env.push((name, Some(v.clone())));
                        }
                    }
                }
                if !by_env.is_empty() {
                    c(format!("{at}.env_http_headers={}", toml_table(&by_env)));
                }
            }
            _ => {
                c(format!("{at}.command={}", toml(g.command.as_deref().unwrap_or(""))));
                if !g.args.is_empty() {
                    let a: Vec<String> = g.args.iter().map(|x| toml(x)).collect();
                    c(format!("{at}.args=[{}]", a.join(", ")));
                }
                let plain: Vec<(String, String)> =
                    g.env.iter().filter(|v| !v.2).map(|v| (v.0.clone(), v.1.clone())).collect();
                if !plain.is_empty() {
                    c(format!("{at}.env={}", toml_table(&plain)));
                }
                let secret: Vec<String> = g.env.iter().filter(|v| v.2).map(|v| toml(&v.0)).collect();
                if !secret.is_empty() {
                    c(format!("{at}.env_vars=[{}]", secret.join(", ")));
                    for (k, v, _) in g.env.iter().filter(|v| v.2) {
                        env.push((k.clone(), Some(v.clone())));
                    }
                }
            }
        }
    }
    h.env = env;
    h
}

/// OpenCode's `mcp` entries for a thread's run, in its `OPENCODE_CONFIG_CONTENT` (an environment variable, never a
/// file): Lumen's tools and her servers, values inline.
pub fn opencode(ctx: &RunCtx) -> Vec<(String, Value)> {
    if ctx.tools.is_some() {
        return vec![];
    }
    let mut out = vec![];
    for g in &ctx.servers {
        let kv = |vs: &[(String, String, bool)]| -> Map<String, Value> {
            vs.iter().map(|(k, v, _)| (k.clone(), json!(v))).collect()
        };
        let s = match g.transport {
            lumen_proto::McpTransport::Http => {
                json!({"type": "remote", "url": g.url, "headers": Value::Object(kv(&g.headers)), "enabled": true})
            }
            _ => {
                let mut cmd = vec![json!(g.command)];
                cmd.extend(g.args.iter().map(|a| json!(a)));
                json!({"type": "local", "command": cmd, "environment": Value::Object(kv(&g.env)), "enabled": true})
            }
        };
        out.push((g.name.clone(), s));
    }
    out
}

/// r17-terms: the program that speaks MCP over stdio for Lumen's tools (`<program> mcp-stdio`, the engine's own: see
/// `bridge_main`), set once by the engine's `main`. `None` (tests, unless they set it): no bridge.
static BRIDGE: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
/// The variable the bridge reads its address from (its token is in it: never on a command line).
pub const BRIDGE_URL_VAR: &str = "LUMEN_NEXT_MCP_URL";

/// Sets the bridge's program (the engine's `main`, and tests that build the engine's binary).
pub fn set_bridge(program: std::path::PathBuf) {
    let _ = BRIDGE.set(program);
}

/// The bridge's program, where there is one.
pub fn bridge() -> Option<&'static std::path::Path> {
    BRIDGE.get().map(|p| p.as_path())
}

/// An ACP agent's `mcpServers`: Lumen's tools (a bot's job or a thread's run) over HTTP where it says it takes MCP
/// over HTTP, otherwise through the stdio bridge where there is one (r17-terms: Lumen never sends a server by address
/// to an agent that hasn't said it takes one); and her servers (a thread's run): stdio ones always, HTTP ones where it
/// takes them. Sent over its input, never its command line.
pub fn acp(lumen: Option<&str>, servers: &[Given], http: bool, bridge: Option<&std::path::Path>) -> Value {
    let mut out = vec![];
    match (lumen, bridge) {
        (Some(url), _) if http => out.push(json!({"type": "http", "name": "lumen", "url": url, "headers": []})),
        (Some(url), Some(program)) => out.push(json!({
            "name": "lumen",
            "command": program.to_string_lossy(),
            "args": ["mcp-stdio"],
            "env": [{"name": BRIDGE_URL_VAR, "value": url}],
        })),
        _ => {}
    }
    for g in servers {
        let pairs = |vs: &[(String, String, bool)]| -> Vec<Value> {
            vs.iter().map(|(k, v, _)| json!({"name": k, "value": v})).collect()
        };
        match g.transport {
            lumen_proto::McpTransport::Http if http => {
                out.push(json!({"type": "http", "name": g.name, "url": g.url, "headers": pairs(&g.headers)}))
            }
            lumen_proto::McpTransport::Http => {}
            _ => out.push(json!({"name": g.name, "command": g.command, "args": g.args, "env": pairs(&g.env)})),
        }
    }
    Value::Array(out)
}

/// The tools Pi is given at a held level, by its own names (`docs/cli.md` "Tools" in `@earendil-works/pi-coding-agent`
/// 1.7.0): its reading tools at Plan, with editing at Auto-edit; none at Auto and Full access (its own default).
pub fn pi_tools(access: lumen_proto::Access) -> Option<&'static [&'static str]> {
    use lumen_proto::Access::*;
    match access {
        Plan | Unknown => Some(&["read", "grep", "find", "ls"]),
        AcceptEdits => Some(&["read", "grep", "find", "ls", "edit", "write"]),
        Auto | FullAccess => None,
    }
}

/// The extension Lumen gives Pi for one run, in a file of its own (`-e <file>`, owner-only in Lumen's data folder,
/// removed when the run ends; Pi's own settings and her project are never written). It registers Lumen's tools and her
/// servers for this session (`pi.registerMcpServer`, `exposure: "direct"`), their secrets as `${NAME}` in Pi's
/// environment; and at Plan and Auto-edit it holds every tool call to the level (Pi's `tool_call` event, which every
/// MCP call passes, codemode's too): the level's own tools, `tool_search`, the MCP resource tools (read-only by Pi's
/// word), Lumen's tools (the engine judges each), and an MCP tool whose server marks it `readOnlyHint` (Pi's
/// `getAllTools()` annotations); anything else is refused with words the agent can act on. An older Pi without
/// `registerMcpServer` still runs, with no servers given.
pub fn pi(ctx: &RunCtx) -> Handed {
    let mut h = Handed::default();
    let mut servers = Map::new();
    if let Some((base, token)) = lumen_url(ctx).and_then(split) {
        servers.insert(
            "lumen".into(),
            json!({"url": base, "headers": {"Authorization": "Bearer ${LUMEN_TOOLS_TOKEN}"}, "timeout": 900}),
        );
        h.env.push(("LUMEN_TOOLS_TOKEN".into(), Some(token)));
    }
    servers.extend(entries(&ctx.servers, Style::Pi, &mut h));
    for v in servers.values_mut() {
        v["exposure"] = json!("direct");
    }
    let held = pi_tools(ctx.access);
    if servers.is_empty() && held.is_none() {
        return h;
    }
    let level = match ctx.access {
        lumen_proto::Access::AcceptEdits => "Auto-edit",
        lumen_proto::Access::Auto => "Auto",
        lumen_proto::Access::FullAccess => "Full access",
        _ => "Plan",
    };
    let body = format!(
        "// Lumen Next's extension for one run of Pi: written by Lumen in its own folder, removed when the run ends.\n\
         const SERVERS = {servers};\nconst HELD = {held};\nconst LEVEL = {level};\n{PI_EXTENSION}",
        servers = Value::Object(servers),
        held = json!(held),
        level = json!(level),
    );
    let runs = ctx.home.join("runs");
    let _ = std::fs::create_dir_all(&runs);
    let file = runs.join(format!("{}-pi-lumen.ts", ctx.thread_id));
    if crate::agents::claude::write_private(&file, &body).is_err() {
        return Handed::default();
    }
    h.args = vec!["-e".into(), file.to_string_lossy().into_owned()];
    h.file = Some(file);
    h
}

/// The extension's code after its three constants.
const PI_EXTENSION: &str = r#"const RESOURCE = new Set(["list_mcp_resources", "list_mcp_resource_templates", "read_mcp_resource"]);
export default function (pi) {
  if (typeof pi.registerMcpServer === "function") {
    for (const [name, config] of Object.entries(SERVERS)) {
      try { pi.registerMcpServer(name, config); } catch (e) { console.error(`Lumen: the MCP server ${name} was not given: ${e && e.message}`); }
    }
  }
  if (!Array.isArray(HELD)) return;
  pi.on("tool_call", async (event) => {
    const name = String((event && event.toolName) || "");
    if (HELD.includes(name) || name === "tool_search" || RESOURCE.has(name) || name.startsWith("mcp__lumen__")) return undefined;
    if (name.startsWith("mcp__")) {
      let tool;
      try { tool = (pi.getAllTools() || []).find((t) => t && t.name === name); } catch (e) { tool = undefined; }
      if (tool && tool.annotations && tool.annotations.readOnlyHint === true) return undefined;
      return { block: true, reason: `At ${LEVEL} Lumen lets Pi use only the MCP tools their server marks read-only, and ${name} is not marked so. Nothing was done. If the person wants it, they can raise this thread's level in Lumen.` };
    }
    return { block: true, reason: `At ${LEVEL} Lumen gives Pi only ${HELD.join(", ")} and the read-only MCP tools; ${name} is not among them. Nothing was done.` };
  });
}
"#;

/// Muse's `-c mcpServers.<name>=…` for her servers, in a thread's run or a bot's job, above Plan: only a server with no
/// secret, as Muse takes servers only on its command line (where the computer's other users can read them) and no
/// published Muse package says its `-c` values read the environment. Returns the arguments and the servers left out.
pub fn muse(ctx: &RunCtx) -> (Vec<String>, Vec<String>) {
    if !gives_unheld(ctx.access) {
        return (vec![], vec![]);
    }
    let (mut a, mut out) = (vec![], vec![]);
    for g in &ctx.servers {
        if g.has_secret() {
            out.push(g.name.clone());
            continue;
        }
        let kv = |vs: &[(String, String, bool)]| -> Map<String, Value> {
            vs.iter().map(|(k, v, _)| (k.clone(), json!(v))).collect()
        };
        let s = match g.transport {
            lumen_proto::McpTransport::Http => json!({"transport": "streamable_http", "url": g.url,
                "headers": Value::Object(kv(&g.headers)), "mode": "optional"}),
            _ => json!({"transport": "stdio", "command": g.command, "args": g.args,
                "env": Value::Object(kv(&g.env)), "mode": "optional"}),
        };
        a.extend(["-c".into(), format!("mcpServers.{}={s}", g.name)]);
    }
    (a, out)
}

/// Whether an agent Lumen can neither ask through nor hold to reads (Muse, Cursor) is given her servers at a level:
/// not at Plan, which changes nothing; at the others it runs her servers' tools by its own rules, as its commands.
pub fn gives_unheld(access: lumen_proto::Access) -> bool {
    matches!(access, lumen_proto::Access::AcceptEdits | lumen_proto::Access::Auto | lumen_proto::Access::FullAccess)
}

#[cfg(test)]
mod tests {
    use lumen_proto::{Access, McpTransport};

    use super::*;

    #[test]
    fn toml_is_quoted() {
        assert_eq!(toml("a\"b"), "\"a\\\"b\"");
        assert_eq!(toml_table(&[("X-Key".into(), "V".into())]), "{\"X-Key\" = \"V\"}");
        assert_eq!(var(2, "x-api-key"), "LUMEN_MCP_2_X_API_KEY");
        assert_eq!(split("http://127.0.0.1:9/mcp/abc"), Some(("http://127.0.0.1:9/mcp".into(), "abc".into())));
    }

    const SECRET: &str = "ghp_s3cret!$value";

    /// Her two servers: a stdio one with a secret, an HTTP one with none.
    fn servers() -> Vec<Given> {
        vec![
            Given {
                name: "github".into(),
                transport: McpTransport::Stdio,
                command: Some("npx".into()),
                args: vec!["-y".into(), "server-github".into()],
                url: None,
                env: vec![("GITHUB_TOKEN".into(), SECRET.into(), true), ("GITHUB_HOST".into(), "!x $HOME".into(), false)],
                headers: vec![],
            },
            Given {
                name: "docs".into(),
                transport: McpTransport::Http,
                command: None,
                args: vec![],
                url: Some("https://docs.example/mcp".into()),
                env: vec![],
                headers: vec![("X-Team".into(), "core".into(), false)],
            },
        ]
    }

    /// A bot's job's context: its own address for Lumen's tools, no thread's.
    fn job(home: &std::path::Path, access: Access) -> RunCtx {
        let mut c = RunCtx::for_tests(home.to_path_buf(), access);
        c.tools = Some(crate::bots::ToolsCtx { url: "http://127.0.0.1:9/mcp/jobtoken".into() });
        c.servers = servers();
        c
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lumen-hand-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("runs")).unwrap();
        d
    }

    fn no_secret(args: &[String]) {
        assert!(!args.iter().any(|a| a.contains("ghp_s3cret") || a.contains("jobtoken")), "{args:?}");
    }

    #[test]
    fn a_bot_s_job_on_claude_code_has_her_servers_and_never_strict() {
        let home = tmp("claude");
        let h = claude(&job(&home, Access::Plan));
        no_secret(&h.args);
        assert!(!h.args.iter().any(|a| a == "--strict-mcp-config"), "{:?}", h.args);
        assert_eq!(h.args[2..], ["--allowedTools".to_string(), "mcp__lumen".to_string()]);
        let file = PathBuf::from(&h.args[1]);
        let body: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(body["mcpServers"]["lumen"]["url"], "http://127.0.0.1:9/mcp/jobtoken");
        // R25-WAKE.md: Lumen's server has its own time limit, so Claude Code never cuts a waiting call at a minute.
        assert_eq!(body["mcpServers"]["lumen"]["timeout"], 900_000);
        assert!(body["mcpServers"]["docs"].get("timeout").is_none(), "her servers keep their own");
        assert_eq!(body["mcpServers"]["github"]["type"], "stdio");
        assert_eq!(body["mcpServers"]["github"]["env"]["GITHUB_TOKEN"], "${LUMEN_MCP_1_GITHUB_TOKEN}");
        assert_eq!(body["mcpServers"]["docs"]["type"], "http");
        assert!(!body.to_string().contains("ghp_s3cret"));
        assert_eq!(h.env, vec![("LUMEN_MCP_1_GITHUB_TOKEN".to_string(), Some(SECRET.to_string()))]);
        drop(h);
        assert!(!file.exists(), "the file goes with the run");
    }

    #[test]
    fn a_bot_s_job_on_codex_has_her_servers_and_its_token_in_the_environment() {
        let home = tmp("codex");
        let h = codex(&job(&home, Access::Auto));
        no_secret(&h.args);
        let a = h.args.join(" ");
        assert!(a.contains("mcp_servers.lumen.url=\"http://127.0.0.1:9/mcp\""), "{a}");
        assert!(a.contains("mcp_servers.lumen.bearer_token_env_var=\"LUMEN_TOOLS_TOKEN\""), "{a}");
        assert!(a.contains("mcp_servers.github.command=\"npx\"") && a.contains("mcp_servers.github.env_vars=[\"GITHUB_TOKEN\"]"), "{a}");
        assert!(a.contains("mcp_servers.docs.url=\"https://docs.example/mcp\""), "{a}");
        assert!(h.env.contains(&("LUMEN_TOOLS_TOKEN".into(), Some("jobtoken".into()))));
        assert!(h.env.contains(&("GITHUB_TOKEN".into(), Some(SECRET.into()))));
        // R25-LIMITS.md: Codex 0.172 cuts a call at 300 s without this, and at exactly this with it (measured).
        assert!(a.contains(&format!("mcp_servers.lumen.tool_timeout_sec={CALL_SECS}")), "{a}");
        assert!(!a.contains("mcp_servers.docs.tool_timeout_sec"), "her servers keep their own");
    }

    /// R25-LIMITS.md: Muse 1.4.25 refuses a whole run over any key its `-c mcpServers.<name>` doesn't know, and it knows
    /// no time limit there (`tool_timeout_sec`, `startup_timeout_sec`, `timeout`, `timeout_ms` were each refused):
    /// Lumen's server is given with exactly the keys Muse takes, and Muse's waits stay at the unknown 50 seconds.
    #[test]
    fn muse_is_given_lumen_s_server_with_no_key_it_would_refuse() {
        let a = crate::bots::muse_args(Some(&crate::bots::ToolsCtx { url: "http://127.0.0.1:9/mcp/t".into() }));
        assert_eq!(a[0], "-c");
        let (k, v) = a[1].split_once('=').unwrap();
        assert_eq!(k, "mcpServers.lumen");
        let v: Value = serde_json::from_str(v).unwrap();
        let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(|k| k.as_str()).collect();
        keys.sort();
        assert_eq!(keys, ["mode", "transport", "url"]);
        assert_eq!(crate::tools::call_wait("muse").as_secs(), crate::tools::UNKNOWN_WAIT);
    }

    #[test]
    fn acp_takes_her_servers_and_lumen_s_in_a_job_as_in_a_thread() {
        let v = acp(Some("http://127.0.0.1:9/mcp/jobtoken"), &servers(), true, None);
        let names: Vec<&str> = v.as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["lumen", "github", "docs"]);
        let v = acp(Some("http://127.0.0.1:9/mcp/jobtoken"), &servers(), false, None);
        let names: Vec<&str> = v.as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["github"], "stdio only where it takes no HTTP");
        // r17-terms: with the bridge, Lumen's tools go as a stdio server, the address (and its token) in its
        // environment, never its arguments; nothing goes by address.
        let v = acp(Some("http://127.0.0.1:9/mcp/jobtoken"), &servers(), false, Some(std::path::Path::new("/opt/lumen-engine")));
        let a = v.as_array().unwrap();
        let names: Vec<&str> = a.iter().map(|s| s["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["lumen", "github"]);
        assert_eq!(a[0]["command"], "/opt/lumen-engine");
        assert_eq!(a[0]["args"], json!(["mcp-stdio"]));
        assert_eq!(a[0]["env"], json!([{"name": BRIDGE_URL_VAR, "value": "http://127.0.0.1:9/mcp/jobtoken"}]));
        assert!(a.iter().all(|s| s.get("type") != Some(&json!("http"))));
    }

    #[test]
    fn pi_is_given_an_extension_that_holds_each_level() {
        let home = tmp("pi");
        for access in [Access::Plan, Access::AcceptEdits, Access::Auto, Access::FullAccess] {
            let mut ctx = RunCtx::for_tests(home.clone(), access);
            ctx.thread_tools = Some("http://127.0.0.1:9/mcp/runtoken".into());
            ctx.servers = servers();
            let h = pi(&ctx);
            assert_eq!(h.args[0], "-e");
            assert!(!h.args.iter().any(|a| a.contains("runtoken")));
            let file = PathBuf::from(&h.args[1]);
            let code = std::fs::read_to_string(&file).unwrap();
            assert!(!code.contains("runtoken") && !code.contains("ghp_s3cret"), "{code}");
            assert!(code.contains(r#""Authorization":"Bearer ${LUMEN_TOOLS_TOKEN}""#), "{code}");
            assert!(code.contains(r#""GITHUB_TOKEN":"${LUMEN_MCP_1_GITHUB_TOKEN}""#), "{code}");
            // A plain value is read back as itself: `$` and `!` escaped, so it is never a command Pi runs.
            assert!(code.contains(r#""GITHUB_HOST":"$!x $$HOME""#), "{code}");
            assert!(code.contains(r#""exposure":"direct""#));
            match access {
                Access::Plan => assert!(code.contains(r#"const HELD = ["read","grep","find","ls"];"#), "{code}"),
                Access::AcceptEdits => assert!(code.contains(r#"const HELD = ["read","grep","find","ls","edit","write"];"#)),
                _ => assert!(code.contains("const HELD = null;"), "{code}"),
            }
            assert!(h.env.contains(&("LUMEN_TOOLS_TOKEN".into(), Some("runtoken".into()))));
            assert!(h.env.contains(&("LUMEN_MCP_1_GITHUB_TOKEN".into(), Some(SECRET.into()))));
            drop(h);
            assert!(!file.exists());
        }
        // Nothing to give and nothing to hold: no extension at all.
        let h = pi(&RunCtx::for_tests(home.clone(), Access::FullAccess));
        assert!(h.args.is_empty());
    }

    #[test]
    fn pi_plain_values_survive_its_templates() {
        assert_eq!(pi_plain("plain"), "plain");
        assert_eq!(pi_plain("!echo hi"), "$!echo hi");
        assert_eq!(pi_plain("a$b${C}"), "a$$b$${C}");
    }

    #[test]
    fn muse_has_her_servers_without_a_secret_above_plan() {
        let home = tmp("muse");
        let (a, out) = muse(&job(&home, Access::Plan));
        assert!(a.is_empty() && out.is_empty(), "Plan: none");
        for access in [Access::AcceptEdits, Access::Auto, Access::FullAccess] {
            let (a, out) = muse(&job(&home, access));
            no_secret(&a);
            assert_eq!(out, ["github"], "a server with a secret stays out");
            assert_eq!(a.len(), 2);
            assert_eq!(a[0], "-c");
            let (k, v) = a[1].split_once('=').unwrap();
            assert_eq!(k, "mcpServers.docs");
            let v: Value = serde_json::from_str(v).unwrap();
            assert_eq!((v["transport"].as_str(), v["url"].as_str()), (Some("streamable_http"), Some("https://docs.example/mcp")));
            assert_eq!(v["headers"]["X-Team"], "core");
        }
    }

    #[test]
    fn a_bot_s_job_on_cursor_names_its_secrets_in_its_environment() {
        let home = tmp("cursor");
        let folder = home.join("bots").join("b1");
        std::fs::create_dir_all(&folder).unwrap();
        let mut ctx = job(&home, Access::Auto);
        ctx.cwd = folder.clone();
        let (file, env) = crate::bots::cursor_mcp_file(&ctx).unwrap();
        let body: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(body["mcpServers"]["lumen"]["url"], "http://127.0.0.1:9/mcp/jobtoken");
        assert_eq!(body["mcpServers"]["github"]["env"]["GITHUB_TOKEN"], "${env:LUMEN_MCP_1_GITHUB_TOKEN}");
        assert_eq!(body["mcpServers"]["docs"]["url"], "https://docs.example/mcp");
        assert!(!body.to_string().contains("ghp_s3cret"));
        assert_eq!(env, vec![("LUMEN_MCP_1_GITHUB_TOKEN".to_string(), Some(SECRET.to_string()))]);
        // At Plan only Lumen's own; never in a folder that is not a bot's.
        ctx.access = Access::Plan;
        let (file, env) = crate::bots::cursor_mcp_file(&ctx).unwrap();
        let body: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(body["mcpServers"].as_object().unwrap().len(), 1);
        assert!(env.is_empty());
        ctx.cwd = home.join("work");
        assert!(crate::bots::cursor_mcp_file(&ctx).is_none());
    }

    /// The extension's hold on each call, run by Node where this computer has it (skipped otherwise): a fake `pi`
    /// stands in for Pi's extension API, as `docs/extensions.md` in `@earendil-works/pi-coding-agent` 1.7.0 gives it.
    #[test]
    fn pi_s_extension_holds_calls_to_the_read_only_ones() {
        let Some(node) = crate::proc::Search { path: std::env::var_os("PATH"), instance: None }.find("node") else {
            eprintln!("node is not here: the extension's hold is not run");
            return;
        };
        let home = tmp("pi-node");
        let mut ctx = RunCtx::for_tests(home.clone(), Access::Plan);
        ctx.thread_tools = Some("http://127.0.0.1:9/mcp/runtoken".into());
        ctx.servers = servers();
        let h = pi(&ctx);
        let code = std::fs::read_to_string(&h.args[1]).unwrap();
        let module = home.join("ext.mjs");
        std::fs::write(&module, code).unwrap();
        let harness = home.join("run.mjs");
        std::fs::write(
            &harness,
            r#"
const ext = (await import(process.argv[2])).default;
let gate; const registered = [];
ext({
  registerMcpServer: (n, c) => registered.push(n),
  on: (e, f) => { if (e === "tool_call") gate = f; },
  getAllTools: () => [
    { name: "mcp__github__get_issue", annotations: { readOnlyHint: true } },
    { name: "mcp__github__create_issue", annotations: { readOnlyHint: false } },
    { name: "mcp__docs__search" },
  ],
});
const out = {};
for (const n of ["read", "bash", "write", "tool_search", "read_mcp_resource", "mcp__lumen__list_threads",
  "mcp__github__get_issue", "mcp__github__create_issue", "mcp__docs__search", "codemode"]) {
  const r = await gate({ toolName: n, input: {} });
  out[n] = r && r.block ? "block" : "allow";
}
console.log(JSON.stringify({ registered, out }));
"#,
        )
        .unwrap();
        let o = std::process::Command::new(node).arg(&harness).arg(&module).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        let mut registered: Vec<String> = serde_json::from_value(v["registered"].clone()).unwrap();
        registered.sort();
        assert_eq!(registered, ["docs", "github", "lumen"]);
        let want = json!({"read": "allow", "bash": "block", "write": "block", "tool_search": "allow",
            "read_mcp_resource": "allow", "mcp__lumen__list_threads": "allow", "mcp__github__get_issue": "allow",
            "mcp__github__create_issue": "block", "mcp__docs__search": "block", "codemode": "block"});
        assert_eq!(v["out"], want);
    }
}

/// r17-terms: `lumen-engine mcp-stdio`: MCP over standard input and output for an agent that takes no MCP by address,
/// each message passed to Lumen's own tools server at `LUMEN_NEXT_MCP_URL` (127.0.0.1 only) and its answer written back
/// as one line. A notification has no answer. Ends when its input ends.
pub fn bridge_main() -> i32 {
    use std::io::{BufRead, Write};
    let Ok(url) = std::env::var(BRIDGE_URL_VAR) else {
        eprintln!("lumen-engine mcp-stdio: {BRIDGE_URL_VAR} is not set");
        return 2;
    };
    if !url.starts_with("http://127.0.0.1:") {
        eprintln!("lumen-engine mcp-stdio: only Lumen's own tools on 127.0.0.1");
        return 2;
    }
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return 1 };
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let Ok(msg) = serde_json::from_str::<Value>(line.trim()) else { continue };
        let asks = |m: &Value| m.get("id").is_some_and(|i| !i.is_null()) && m.get("method").is_some();
        let wants = if let Some(a) = msg.as_array() { a.iter().any(asks) } else { asks(&msg) };
        let answer = rt.block_on(super::server::mcp_post(&url, &msg));
        if !wants {
            continue;
        }
        let reply = answer.unwrap_or_else(|e| {
            json!({"jsonrpc": "2.0", "id": msg.get("id").cloned().unwrap_or(Value::Null),
                   "error": {"code": -32603, "message": format!("Lumen's tools did not answer: {e}")}})
        });
        if writeln!(out, "{reply}").is_err() || out.flush().is_err() {
            break;
        }
    }
    0
}
