//! What is read from the agents' own programs without a session that spends tokens (PROTOCOL-2.md, "Agents"):
//! whether they are signed in (`claude auth status --json`, `codex login status`), their models (Claude Code's
//! answer to `initialize`, the Codex app-server's `model/list`) and Codex's limits (`account/rateLimits/read`).
//! At start and on `agents.refresh` and `usage.refresh`; nothing else starts them. And one short question in a side
//! run that changes nothing, for a proposed commit message.
//!
//! Each of these programs is started with `LUMEN_NEXT_PROBE=1` in its environment (the tests' stand-in plays a
//! probe's script by it, without counting it as a run).

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use lumen_proto::*;
use serde_json::{Value, json};

use crate::{
    agents::child::AgentChild,
    engine::{ApiError, ApiResult, Engine},
    proc::Search,
    util::random_chars,
};

pub(crate) mod discord;
mod speed;
use speed::{codex_fast, inventory};
pub(crate) use speed::{fast_choice, turn_tier};

/// The most a probe may take.
const PROBE_TIME: Duration = Duration::from_secs(20);
/// The most a side question may take.
const SIDE_TIME: Duration = Duration::from_secs(120);

/// What a probe found. Absent: not known.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    pub reset_tickets: Option<ResetTickets>,
    pub signed_in: Option<bool>,
    pub models: Vec<Model>,
    pub efforts: Vec<String>,
    pub commands: Option<Vec<SlashCommand>>,
    pub usage: Option<Vec<UsageWindow>>,
    /// The model the agent runs when it is not told one, where it says (AGENTS-B.md).
    pub default_model: Option<String>,
    /// r12-settings: the plan its account is on, as the program reports it (AGENTSETUP.md, "Each agent's plan").
    pub plan: Option<String>,
    /// Round 19 (addfix): the look fell back to a list that says no model's effort levels (OpenCode's `opencode
    /// models` at a fresh start, with nothing kept from before): read it again by itself (`Engine::levels_again`).
    pub levels_later: bool,
}

/// Round 19 (addfix): the waits before each read again of an agent whose look gave no levels: soon (its server may
/// just have been slow to start), then a few minutes apart, four times at most.
pub const LEVELS_AGAIN: [Duration; 4] =
    [Duration::from_secs(20), Duration::from_secs(120), Duration::from_secs(300), Duration::from_secs(600)];

/// Round 15 (lane keys): a model's own effort levels as its agent lists them, for `Model.efforts`: `supports` false
/// (Claude Code's `supportsEffort`) or an empty list is `Some([])`, none; a list is that list, in its order, each
/// once; no list and no word either way is `None`, the agent's list. Read live from the agent each time, so a new
/// model's levels need no Lumen update.
pub(crate) fn own_levels(supports: &Value, list: Option<Vec<&str>>) -> Option<Vec<String>> {
    if *supports == false {
        return Some(vec![]);
    }
    let mut out: Vec<String> = Vec::new();
    for e in list? {
        let e = e.trim();
        if !e.is_empty() && !out.iter().any(|x| x == e) {
            out.push(e.to_string());
        }
    }
    Some(out)
}

/// The agent's list: every model's levels merged, first seen first (what an app that reads only `Agent.efforts`
/// offers).
pub(crate) fn merge_levels(all: &mut Vec<String>, own: Option<&[String]>) {
    for e in own.into_iter().flatten() {
        if !all.iter().any(|x| x == e) {
            all.push(e.clone());
        }
    }
}

/// Round 17 (lane compose, Sam's 10): a Claude Code model's name with its version. Claude Code names its models by
/// family only ("Opus", "Sonnet"), signed in with an API key above all, and says the version in its description
/// ("Opus 5.5 · Most capable for complex work"); the menu showed "Opus, Fable, Sonnet, Haiku" where every other agent's
/// shows its models' versions. The name is the description's first words where they are that family and a version,
/// else a full id's (`claude-opus-5-5` is "Opus 5.5"), else the name as given.
pub fn claude_model_name(value: &str, display: Option<&str>, description: Option<&str>) -> String {
    let display = display.map(str::trim).filter(|d| !d.is_empty()).unwrap_or(value);
    if display.chars().any(|c| c.is_ascii_digit()) {
        return display.to_string();
    }
    let family = display.split_whitespace().next().unwrap_or(display);
    let is_version = |t: &str| t.chars().next().is_some_and(|c| c.is_ascii_digit()) && t.chars().all(|c| c.is_ascii_digit() || c == '.');
    if let Some(d) = description {
        let mut w = d.split(|c: char| c.is_whitespace() || c == '·' || c == ',' || c == '(' || c == ')').filter(|t| !t.is_empty());
        while let Some(t) = w.next() {
            if t.eq_ignore_ascii_case(family) {
                if let Some(v) = w.next().filter(|v| is_version(v)) {
                    return format!("{display} {v}");
                }
                break;
            }
            if !t.eq_ignore_ascii_case("claude") {
                break;
            }
        }
    }
    // A full id: `claude-opus-5-5`, `claude-sonnet-5-5-20261101`.
    let parts: Vec<&str> = value.split('-').collect();
    if let Some(i) = parts.iter().position(|p| p.eq_ignore_ascii_case(family)) {
        let nums: Vec<&str> = parts[i + 1..].iter().copied().take_while(|p| p.len() <= 2 && is_version(p)).collect();
        if !nums.is_empty() {
            return format!("{display} {}", nums.join("."));
        }
    }
    display.to_string()
}

/// A word as a name: its first letter capital ("plus" is "Plus").
fn title(w: &str) -> String {
    let w = w.trim().replace(['_', '-'], " ");
    let mut c = w.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// r12-settings: Claude Code's plan, from what `auth status --json` (or its answer to `initialize`, `account`) says:
/// its subscription ("max" is Claude Max), or that it signs in with a key or through the Console. Nothing where it
/// says neither.
pub fn claude_plan(v: &Value) -> Option<String> {
    let acct = if v["account"].is_object() { &v["account"] } else { v };
    let sub = ["subscriptionType", "subscription_type", "subscription"]
        .iter()
        .find_map(|k| acct[*k].as_str().or(v[*k].as_str()))
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "null");
    if let Some(s) = sub {
        return Some(format!("Claude {}", title(s)));
    }
    let method = ["authMethod", "tokenSource", "apiKeySource"]
        .iter()
        .find_map(|k| acct[*k].as_str().or(v[*k].as_str()))
        .unwrap_or("")
        .to_lowercase();
    if method.contains("console") {
        Some("Anthropic Console".into())
    } else if method.contains("api") && method.contains("key") {
        Some("Anthropic API key".into())
    } else {
        None
    }
}

/// r12-settings: Codex's plan, from the app-server's `account/read` (`{type: "chatgpt", planType}` or
/// `{type: "apiKey"}`), else the plan its limits name (`rateLimits.planType`).
pub fn codex_plan(account: &Value, limits: &Value) -> Option<String> {
    let a = &account["account"];
    let kind = a["type"].as_str().unwrap_or("").to_lowercase();
    if kind == "apikey" || kind == "api_key" {
        return Some("OpenAI API key".into());
    }
    let plan = a["planType"].as_str().or(a["plan_type"].as_str()).or(limits["planType"].as_str()).or(limits["plan_type"].as_str());
    match plan.map(str::trim).filter(|p| !p.is_empty() && *p != "unknown") {
        Some(p) => Some(format!("ChatGPT {}", title(p))),
        None => None,
    }
}

fn env() -> Vec<(String, Option<String>)> {
    let mut v = vec![
        ("CLAUDECODE".into(), None),
        ("CLAUDE_CODE_ENTRYPOINT".into(), None),
        ("CLAUDE_CODE_SSE_PORT".into(), None),
        ("LUMEN_NEXT_PROBE".into(), Some("1".into())),
    ];
    // r11-more: another instance of an agent is asked with its own config folder (its own sign-in and limits).
    v.extend(INSTANCE_ENV.try_with(|e| e.clone()).unwrap_or_default());
    v
}

tokio::task_local! {
    /// r11-more: while another instance of an agent is probed, its config folder's variables.
    static INSTANCE_ENV: Vec<(String, Option<String>)>;
}

/// A folder of its own for a probe, under the data folder; removed afterwards.
pub(crate) struct Scratch(pub(crate) PathBuf);

impl Scratch {
    pub(crate) fn new(home: &Path) -> Scratch {
        let p = home.join("tmp").join(format!("probe-{}", random_chars(8)));
        let _ = std::fs::create_dir_all(&p);
        Scratch(p)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(crate) async fn ask(
    exe: &Path,
    args: &[&str],
    cwd: &Path,
    input: Option<String>,
    limit: Duration,
) -> Option<(i32, String)> {
    ask_output(exe, args, cwd, input, limit, true).await
}

async fn ask_output(
    exe: &Path, args: &[&str], cwd: &Path, input: Option<String>, limit: Duration, diagnostics: bool,
) -> Option<(i32, String)> {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let (exe, mut pre) = crate::proc::launch(exe);
    pre.extend(args);
    let mut c = crate::proc::command(&exe);
    c.args(&pre)
        .current_dir(cwd)
        .stdin(if input.is_some() { std::process::Stdio::piped() } else { std::process::Stdio::null() })
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    for (k, v) in env() {
        match v {
            Some(v) => c.env(k, v),
            None => c.env_remove(k),
        };
    }
    let mut child = c.spawn().ok()?;
    if let (Some(text), Some(mut sin)) = (input, child.stdin.take()) {
        use tokio::io::AsyncWriteExt;
        tokio::spawn(async move {
            let _ = sin.write_all(text.as_bytes()).await;
            let _ = sin.shutdown().await;
        });
    }
    let out = tokio::time::timeout(limit, child.wait_with_output()).await.ok()?.ok()?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    if diagnostics { text.push_str(&String::from_utf8_lossy(&out.stderr)); }
    Some((out.status.code().unwrap_or(-1), text))
}

/// Sends JSON lines to a program and reads its lines until `done` says so (or the time is up), then closes its
/// input and lets it end by itself for a while before it is stopped.
async fn exchange(exe: &Path, args: &[&str], cwd: &Path, send: &[Value], done: impl Fn(&Value) -> bool) -> Vec<Value> {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let Ok(mut child) = AgentChild::start(exe, &args, cwd, &env()).await else { return vec![] };
    for m in send {
        child.send(m.to_string());
    }
    let mut got = Vec::new();
    let mut pages = std::collections::HashSet::new();
    let page_models = send.iter().any(|v| v["method"] == "model/list" && v["id"] == 2);
    let _ = tokio::time::timeout(PROBE_TIME, async {
        while let Some(l) = child.next_line().await {
            let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
            if page_models && v["id"] == 2
                && let Some(cursor) = crate::daybreak::next_page(&v["result"], &mut pages)
            {
                child.send(json!({"jsonrpc":"2.0","id":2,"method":"model/list","params":{"cursor":cursor}}).to_string());
                got.push(v);
                continue;
            }
            let end = done(&v);
            got.push(v);
            if end {
                break;
            }
        }
    })
    .await;
    // A program asked while it refreshes its sign-in must not lose it: it ends by itself after its input closes.
    child.stop_gently(Duration::from_secs(10)).await;
    got
}

/// Claude Code: signed in, and its models and commands from its answer to `initialize`.
pub async fn claude(search: &Search, home: &Path) -> Option<Found> {
    let exe = search.find("claude")?;
    let scratch = Scratch::new(home);
    let mut found = Found::default();
    if let Some((code, text)) = ask(&exe, &["auth", "status", "--json"], &scratch.0, None, PROBE_TIME).await {
        found.signed_in = match text.find('{').and_then(|i| serde_json::from_str::<Value>(&text[i..]).ok()) {
            Some(v) => {
                if v["loggedIn"] == true {
                    found.plan = claude_plan(&v);
                }
                Some(v["loggedIn"] == true)
            }
            None => Some(code == 0),
        };
    }
    let init =
        json!({"type":"control_request","request_id":"lumen-probe","request":{"subtype":"initialize","hooks":null}});
    let got = exchange(
        &exe,
        &["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose"],
        &scratch.0,
        &[init],
        |v| v["type"] == "control_response",
    )
    .await;
    if let Some(r) = got.iter().find(|v| v["type"] == "control_response").map(|v| &v["response"]["response"]) {
        if let Some(list) = r["commands"].as_array() {
            found.commands = Some(crate::agents::claude::slash_commands(list));
        }
        if found.plan.is_none() && found.signed_in != Some(false) && r["account"].is_object() {
            found.plan = claude_plan(&r["account"]);
        }
        for m in r["models"].as_array().into_iter().flatten() {
            let Some(value) = m["value"].as_str().filter(|v| *v != "default") else { continue };
            let id = value.to_string();
            if found.models.iter().any(|x| x.id == id) {
                continue;
            }
            let name = claude_model_name(value, m["displayName"].as_str(), m["description"].as_str());
            // Round 15 (lane keys): each model keeps its own levels, in its own order (none where it says it has no
            // effort); the agent's list is still all of them merged, for older apps. A model that doesn't say either
            // way takes the agent's list (`None`).
            let efforts = own_levels(
                &m["supportsEffort"],
                m["supportedEffortLevels"].as_array().map(|l| l.iter().filter_map(Value::as_str).collect()),
            );
            merge_levels(&mut found.efforts, efforts.as_deref());
            let fast_tier = (m["supportsFastMode"] == true && found.signed_in != Some(false)).then(|| "fast".into());
            found.models.push(Model { id, name, efforts, fast_tier, ..Default::default() });
        }
    }
    Some(found)
}

fn codex_hello() -> Value {
    json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"clientInfo":{"name":"lumen-next","title":"Lumen Next","version":env!("CARGO_PKG_VERSION")}}})
}

/// Codex: signed in, its models from the app-server's `model/list`, its limits from `account/rateLimits/read`.
pub async fn codex(search: &Search, home: &Path) -> Option<Found> {
    let exe = search.find("codex")?;
    let scratch = Scratch::new(home);
    let mut found = Found::default();
    if let Some((code, text)) = ask(&exe, &["login", "status"], &scratch.0, None, PROBE_TIME).await {
        let lower = text.to_lowercase();
        found.signed_in = Some(code == 0 && lower.contains("logged in") && !lower.contains("not logged in"));
    }
    let hello = codex_hello();
    let got = exchange(
        &exe,
        &["app-server"],
        &scratch.0,
        &[
            hello,
            json!({"jsonrpc":"2.0","method":"initialized"}),
            // r12-settings: its account (the plan), read from its own sign-in without refreshing it. Asked first, and
            // never waited for: an app-server that does not know it answers with an error, or nothing.
            json!({"jsonrpc":"2.0","id":4,"method":"account/read","params":{"refreshToken":false}}),
            json!({"jsonrpc":"2.0","id":2,"method":"model/list","params":{}}),
            json!({"jsonrpc":"2.0","id":3,"method":"account/rateLimits/read","params":{}}),
        ],
        {
            let seen = std::sync::Mutex::new((false, false, false));
            move |v: &Value| {
                let mut s = seen.lock().unwrap();
                if v["id"] == 2 {
                    s.0 = true;
                }
                if v["id"] == 3 {
                    s.1 = true;
                    // Older app-servers may never reply to account/read.
                    if v["result"]["rateLimitResetCredits"]["availableCount"].as_u64().unwrap_or(0) == 0 {
                        s.2 = true;
                    }
                }
                if v["id"] == 4 {
                    s.2 = true;
                }
                s.0 && s.1 && s.2
            }
        },
    )
    .await;
    let account = got.iter().find(|v| v["id"] == 4).map(|v| v["result"].clone()).unwrap_or(Value::Null);
    let limits = got.iter().find(|v| v["id"] == 3).map(|v| v["result"]["rateLimits"].clone()).unwrap_or(Value::Null);
    if found.signed_in != Some(false) {
        found.plan = codex_plan(&account, &limits);
    }
    for v in &got {
        if v["id"] == 2 {
            for m in v["result"]["data"].as_array().into_iter().flatten() {
                if m["hidden"] == true {
                    continue;
                }
                let Some(id) = m["id"].as_str() else { continue };
                let name = m["displayName"].as_str().unwrap_or(id).to_string();
                // Round 15 (lane keys): each model's own reasoning efforts, in its order; the agent's list merged.
                let efforts = own_levels(
                    &Value::Null,
                    m["supportedReasoningEfforts"]
                        .as_array()
                        .map(|l| l.iter().filter_map(|e| e["reasoningEffort"].as_str().or(e.as_str())).collect()),
                );
                merge_levels(&mut found.efforts, efforts.as_deref());
                if crate::daybreak::retired(id) || crate::daybreak::program(Some(id)).is_some() {
                    continue;
                }
                if crate::daybreak::standard(m) {
                    if m["isDefault"] == true {
                        found.default_model = Some(id.to_string());
                    }
                    found.models.push(Model {
                        id: id.to_string(), name: name.clone(), efforts: efforts.clone(),
                        fast_tier: codex_fast(m), ..Default::default()
                    });
                }
                use crate::daybreak::Program;
                for mode in [Program::Blue, Program::Red] {
                    if found.signed_in != Some(false) && mode.offered(m) {
                        found.models.push(Model {
                            fast_tier: codex_fast(m),
                            id: mode.key(id), name: format!("{name} · Daybreak {}", mode.label()),
                            efforts: efforts.clone(), ..Default::default()
                        });
                    }
                }
            }
        } else if v["id"] == 3 {
            if found.signed_in != Some(false) {
                found.reset_tickets = inventory(&account, &v["result"]);
            }
            let w = crate::agents::codex::usage_windows(&v["result"]["rateLimits"]);
            if !w.is_empty() || found.reset_tickets.is_some() {
                found.usage = Some(w);
            }
        }
    }
    Some(found)
}

/// One short question to an agent's own program, in an empty folder, with no tools: the answer as text.
pub async fn side_answer(engine: &Engine, agent: &str, prompt: &str, model: Option<&str>) -> ApiResult<String> {
    // r11-more: another instance answers as its agent, in its own config folder.
    let base = lumen_proto::base_of(agent);
    if base != agent {
        let env = engine.instance_search(agent).instance_env();
        let base = base.to_string();
        return INSTANCE_ENV.scope(env, Box::pin(side_answer(engine, &base, prompt,model))).await;
    }
    let unavailable = || ApiError::new(ErrorCode::Unavailable, format!("{agent} cannot be asked"));
    let scratch = Scratch::new(&engine.home);
    let answer = match agent {
        "fake" => {
            Some("Update the project\n\nThe demo agent proposes this message; it read the changes only.".to_string())
        }
        "claude" => {
            let exe = engine.search.find("claude").ok_or_else(unavailable)?;
            let mut args=vec!["-p", "--output-format", "text", "--tools", ""];
            if let Some(name)=model {args.extend(["--model",name]);}
            match ask(
                &exe,
                &args,
                &scratch.0,
                Some(prompt.to_string()),
                SIDE_TIME,
            )
            .await
            {
                Some((0, text)) => Some(text),
                _ => None,
            }
        }
        "codex" => {
            let exe = engine.search.find("codex").ok_or_else(unavailable)?;
            let mut args = vec!["exec", "-s", "read-only", "-c", "approval_policy=\"never\"", "--skip-git-repo-check", "--json"];
            if let Some(name)=model {args.extend(["--model",name]);}
            args.push("-");
            match ask(&exe, &args, &scratch.0, Some(prompt.to_string()), SIDE_TIME).await {
                Some((0, text)) => text
                    .lines()
                    .filter_map(|l| serde_json::from_str::<Value>(l).ok())
                    .filter(|v| v["type"] == "item.completed" && v["item"]["type"] == "agent_message")
                    .filter_map(|v| v["item"]["text"].as_str().map(str::to_string))
                    .next_back(),
                _ => None,
            }
        }
        _ => return Err(unavailable()),
    };
    let text = answer.map(|t| clean_answer(&t)).filter(|t| !t.is_empty());
    text.ok_or_else(|| ApiError::conflict(format!("{agent} gave no answer")))
}

/// An answer without the code fence a model may put around it.
pub fn clean_answer(t: &str) -> String {
    let t = t.trim();
    let t = t.strip_prefix("```").map(|r| r.split_once('\n').map(|x| x.1).unwrap_or("")).unwrap_or(t);
    let t = t.strip_suffix("```").unwrap_or(t);
    t.trim().to_string()
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Pass {
    Startup,
    Agents,
    Usage,
}

impl Engine {
    async fn probe_search(&self, id: &str) -> Search {
        let (home, agent) = (self.home.clone(), id.to_owned());
        let own = tokio::task::spawn_blocking(move || crate::agent_env::given(&home, &agent)).await.unwrap_or_default();
        self.instance_search(id).with_own(id, own)
    }

    pub(crate) async fn restore_agy(&self, agent: &mut Agent) {
        use crate::agents::antigravity;
        if base_of(&agent.id) != antigravity::ID {
            return;
        }
        let search = self.probe_search(&agent.id).await;
        let scope = antigravity::listing_path(&self.home, &search);
        let mut st = self.lock();
        let Some(scope) = scope.filter(|_| agent.installed) else {
            st.agy_scopes.remove(&agent.id);
            return;
        };
        if st.agy_scopes.get(&agent.id) == Some(&scope)
            && let Some(old) = st.agents.iter().find(|a| a.id == agent.id && !a.models.is_empty())
        {
            agent.models.clone_from(&old.models);
            agent.efforts.clone_from(&old.efforts);
            agent.default_model.clone_from(&old.default_model);
            return;
        }
        st.agy_scopes.insert(agent.id.clone(), scope.clone());
        drop(st);
        antigravity::restore(&scope, agent);
    }

    /// Round 19 (addfix, the real run on 41c4455eb: OpenCode's 359 models with no levels at a fresh engine's start
    /// until a refresh): each agent whose look fell back is read again by itself after `levels_again`'s waits, until a
    /// look gives levels; the look sends the agents event as any does. One round at a time per agent.
    pub(crate) fn levels_again(self: &Arc<Self>, ids: Vec<String>) {
        for id in ids {
            if !self.lock().levels_again.insert(id.clone()) {
                continue;
            }
            let me = Arc::downgrade(self);
            let waits = self.levels_again.clone();
            tokio::spawn(async move {
                for w in waits {
                    tokio::time::sleep(w).await;
                    let Some(e) = me.upgrade() else { return };
                    if !e.probe_only(Some(&id)).await.contains(&id) {
                        break;
                    }
                }
                if let Some(e) = me.upgrade() {
                    e.lock().levels_again.remove(&id);
                }
            });
        }
    }

    /// AGENTSETUP.md: one agent's, after it is installed or signed in; every agent's with `None`.
    pub(crate) async fn probe_only(&self, only: Option<&str>) -> Vec<String> {
        self.probe_pass(only, Pass::Agents).await
    }

    pub(crate) async fn probe_pass(&self, only: Option<&str>, pass: Pass) -> Vec<String> {
        let mut later = Vec::new();
        let installed: Vec<String> = self
            .lock()
            .agents
            .iter()
            .filter(|a| a.installed && only.is_none_or(|o| o == a.id))
            .map(|a| a.id.clone())
            .collect();
        for id in installed {
            let started = crate::util::now_ms();
            // r11-more: another instance is probed as its agent, with its own program and config folder; r13-agents:
            // and every agent with its own environment values (secrets read off the runtime's threads).
            let search = self.probe_search(&id).await;
            let env = search.instance_env();
            let home = self.home.clone();
            let base = lumen_proto::base_of(&id).to_string();
            // r23-usage2: where OpenCode Go's meters are asked for (a test's stand-in in a test's engine).
            let go = {
                let st = self.lock();
                crate::agents::opencode_go::GoReach {
                    url: st.channels.services.opencode_go.clone(),
                    standins_only: st.channels.services.standins_only,
                }
            };
            let agent_id = &id;
            let scope = if base == "antigravity" {
                crate::agents::antigravity::listing_path(&home, &search)
            } else {
                None
            };
            let model_scope = scope.as_ref();
            let probe = async move {
                match base.as_str() {
                    "claude" => claude(&search, &home).await,
                    "codex" => codex(&search, &home).await,
                    "cursor" => crate::agents::cursor::probe(&search, &home).await,
                    "opencode" => crate::agents::opencode::probe(&search, &home, &go).await,
                    "antigravity" => {
                        use crate::agents::antigravity;
                        // Quota-only refresh must not run model discovery. Publish a successful
                        // listing immediately, before waiting for the separate quota command.
                        if pass != Pass::Usage
                            && let Some(f) = antigravity::models(&search, &home, pass == Pass::Agents).await
                        {
                            let mut st = self.lock();
                            if st.agy_scopes.get(agent_id) == model_scope
                                && let Some(a) = st.agents.iter_mut().find(|a| a.id == *agent_id && a.installed)
                            {
                                let before = a.clone();
                                a.models = f.models;
                                a.efforts = (!f.efforts.is_empty()).then_some(f.efforts);
                                a.default_model = f.default_model;
                                if *a != before {
                                    let agents = st.agents.clone();
                                    st.emit(Event::Agents(AgentsEvent { agents }));
                                }
                            }
                        }
                        Some(Found { usage: antigravity::read_usage(&search, &home).await, ..Default::default() })
                    }
                    "muse" => crate::agents::muse::probe(&search, &home).await,
                    "devin" => crate::agents::devin::probe(&search, &home).await,
                    "pi" => crate::agents::pi::probe(&search, &home).await,
                    _ => None,
                }
            };
            let found = INSTANCE_ENV.scope(env, probe).await;
            if found.as_ref().is_some_and(|f| f.levels_later) {
                later.push(id.clone());
            }
            let Some(f) = found else {
                // r12-settings: a look that found nothing to read still ends "checking".
                let mut st = self.lock();
                if let Some(a) = st.agents.iter_mut().find(|a| a.id == id && a.checking) {
                    a.checking = false;
                    let agents = st.agents.clone();
                    st.emit(Event::Agents(AgentsEvent { agents }));
                }
                continue;
            };
            let mut st = self.lock();
            if base_of(&id) == "antigravity" && st.agy_scopes.get(&id) != scope.as_ref() {
                continue;
            }
            let mut changed = false;
            let since_problem = st.problem_at.get(&id).is_none_or(|t| *t < started);
            if let Some(a) = st.agents.iter_mut().find(|a| a.id == id) {
                let before = a.clone();
                // r12-settings: what its own look says, and its plan as its program reports it (none: none).
                a.checking = false;
                a.plan = if f.signed_in == Some(false) { None } else { f.plan.clone() };
                match f.signed_in {
                    Some(false) => {
                        a.problem = Some(AgentProblem::NotSignedIn);
                        a.sign_in = crate::agents::sign_in_command(&id);
                    }
                    Some(true) if a.problem == Some(AgentProblem::NotSignedIn) && since_problem => {
                        a.problem = None;
                        a.sign_in = None;
                        a.signed_out_at = None;
                    }
                    _ => {}
                }
                if !f.models.is_empty() {
                    a.models = f.models.clone();
                } else if lumen_proto::base_of(&id) == "codex" {
                    a.models.retain(|m| crate::daybreak::program(Some(&m.id)).is_none() && !crate::daybreak::retired(&m.id));
                }
                if f.models.is_empty() || f.signed_in == Some(false) {
                    for m in &mut a.models { m.fast_tier = None; }
                }
                if !f.efforts.is_empty() {
                    a.efforts = Some(f.efforts.clone());
                }
                if f.default_model.is_some() {
                    a.default_model = f.default_model.clone();
                }
                // r13-agents: an API key in its own values or this computer's environment signs it in.
                self.dress_agents(std::slice::from_mut(a));
                changed = *a != before;
            }
            if changed {
                let agents = st.agents.clone();
                st.emit(Event::Agents(AgentsEvent { agents }));
            }
            if let Some(c) = f.commands {
                self.set_agent_commands(&mut st, &id, c);
            }
            if f.usage.is_none() && lumen_proto::base_of(&id) == "codex"
                && let Some(u) = st.usage.iter_mut().find(|u| u.agent_id == id)
                && u.reset_tickets.take().is_some() {
                let usage = st.usage.clone();
                st.emit(Event::Usage(UsageEvent { usage }));
            }
            if let Some(w) = f.usage {
                let usage = Usage {
                    reset_tickets: f.reset_tickets,
                    agent_id: id.clone(),
                    readable: true,
                    windows: w,
                    read_at: Some(crate::util::now_ms()),
                    no_limits: false,
                };
                match st.usage.iter_mut().find(|u| u.agent_id == id) {
                    Some(u) if *u == usage => {}
                    Some(u) => {
                        *u = usage;
                        let usage = st.usage.clone();
                        st.emit(Event::Usage(UsageEvent { usage }));
                    }
                    None => {
                        st.usage.push(usage);
                        let usage = st.usage.clone();
                        st.emit(Event::Usage(UsageEvent { usage }));
                    }
                }
            }
        }
        later
    }
}

/// AGENTS-B.md: a program's answer to `args`, run in a folder of its own under the data folder with no input, as a
/// probe (`LUMEN_NEXT_PROBE=1`): its exit code and what it wrote (standard output, then standard error).
pub(crate) async fn ask_text(exe: &Path, args: &[&str], home: &Path) -> Option<(i32, String)> {
    let scratch = Scratch::new(home);
    ask(exe, args, &scratch.0, None, PROBE_TIME).await
}

/// AGENTS-B.md: JSON lines sent to a program run as a probe, and what it answered until `done` said so.
pub(crate) async fn exchange_lines(
    exe: &Path,
    args: &[&str],
    home: &Path,
    send: &[Value],
    done: impl Fn(&Value) -> bool,
) -> Vec<Value> {
    let scratch = Scratch::new(home);
    exchange(exe, args, &scratch.0, send, done).await
}

/// r17-agents: JSON-RPC requests sent one at a time, each after the answer to the one before (an ACP agent answers
/// `session/new` only once `initialize` has been answered: Devin's `session/new` sent beside it read no models), and
/// what it answered until the last one's answer.
pub(crate) async fn exchange_in_turn(exe: &Path, args: &[&str], home: &Path, send: &[Value]) -> Vec<Value> {
    let scratch = Scratch::new(home);
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let Ok(mut child) = AgentChild::start(exe, &args, &scratch.0, &env()).await else { return vec![] };
    let mut got = Vec::new();
    let mut next = 0;
    if let Some(m) = send.first() {
        child.send(m.to_string());
        next = 1;
    }
    let _ = tokio::time::timeout(PROBE_TIME, async {
        while let Some(l) = child.next_line().await {
            let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
            let answers = v.get("method").is_none() && send.get(next - 1).is_some_and(|m| m["id"] == v["id"]);
            got.push(v);
            if answers {
                match send.get(next) {
                    Some(m) => {
                        child.send(m.to_string());
                        next += 1;
                    }
                    None => break,
                }
            }
        }
    })
    .await;
    child.stop_gently(Duration::from_secs(10)).await;
    got
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_models_own_levels() {
        assert_eq!(own_levels(&json!(false), Some(vec!["low"])), Some(vec![]), "says it has no effort");
        assert_eq!(own_levels(&json!(true), Some(vec![])), Some(vec![]), "an empty list");
        assert_eq!(
            own_levels(&json!(true), Some(vec!["high", "low", "high", " "])),
            Some(vec!["high".to_string(), "low".into()])
        );
        assert_eq!(own_levels(&Value::Null, None), None, "says nothing: the agent's list");
        let mut all = vec!["low".to_string()];
        merge_levels(&mut all, Some(&["low".to_string(), "max".into()]));
        merge_levels(&mut all, None);
        assert_eq!(all, ["low", "max"]);
    }

    #[test]
    fn claude_models_are_named_with_their_versions() {
        // Round 17 (Sam's 10): the family from its name and the version from its description, or from a full id.
        assert_eq!(claude_model_name("opus", Some("Opus"), Some("Opus 5.5 · Most capable for complex work")), "Opus 5.5");
        assert_eq!(claude_model_name("fable", Some("Fable"), Some("Fable 5.2 for talk and research")), "Fable 5.2");
        assert_eq!(claude_model_name("haiku", Some("Haiku"), Some("Claude Haiku 5.5 · Fastest")), "Haiku 5.5");
        assert_eq!(claude_model_name("claude-sonnet-5-5-20261101", Some("Sonnet"), None), "Sonnet 5.5");
        assert_eq!(claude_model_name("opus[1m]", Some("Opus (1M context)"), Some("Opus 5.5 with a million tokens")), "Opus (1M context)");
        // A name that already has its version, and one with nothing to add, are left as they are.
        assert_eq!(claude_model_name("opus", Some("Opus 5.5"), Some("Sonnet 4")), "Opus 5.5");
        assert_eq!(claude_model_name("sonnet", Some("Sonnet"), Some("For daily use")), "Sonnet");
        assert_eq!(claude_model_name("sonnet", None, None), "sonnet");
    }

    #[test]
    fn answers_lose_their_fences() {
        assert_eq!(clean_answer("```\nFix it\n```\n"), "Fix it");
        assert_eq!(clean_answer("```text\nFix it\n\nBody\n```"), "Fix it\n\nBody");
        assert_eq!(clean_answer("  Fix it "), "Fix it");
    }
}

#[cfg(test)]
mod plan_tests {
    use super::*;

    #[test]
    fn each_programs_plan_as_it_says_it() {
        assert_eq!(claude_plan(&json!({"loggedIn": true, "authMethod": "claude.ai", "subscriptionType": "max"})).as_deref(), Some("Claude Max"));
        assert_eq!(claude_plan(&json!({"account": {"email": "x", "subscriptionType": "pro"}})).as_deref(), Some("Claude Pro"));
        assert_eq!(claude_plan(&json!({"loggedIn": true, "authMethod": "console"})).as_deref(), Some("Anthropic Console"));
        assert_eq!(claude_plan(&json!({"loggedIn": true, "authMethod": "api_key"})).as_deref(), Some("Anthropic API key"));
        assert_eq!(claude_plan(&json!({"loggedIn": true, "authMethod": "claude.ai"})), None, "says none: none");
        assert_eq!(codex_plan(&json!({"account": {"type": "chatgpt", "email": "x", "planType": "plus"}}), &Value::Null).as_deref(), Some("ChatGPT Plus"));
        assert_eq!(codex_plan(&json!({"account": {"type": "apiKey"}}), &Value::Null).as_deref(), Some("OpenAI API key"));
        assert_eq!(codex_plan(&Value::Null, &json!({"planType": "pro"})).as_deref(), Some("ChatGPT Pro"));
        assert_eq!(codex_plan(&Value::Null, &Value::Null), None);
    }

    #[test]
    fn cursor_opencode_and_muse_say_theirs_or_nothing() {
        use crate::agents::{cursor, muse, opencode};
        // Cursor: only a line of its own that names a plan; who is signed in is not a plan.
        assert_eq!(cursor::plan_from("\u{1b}[32m✓\u{1b}[0m Logged in as sam@example.com\nPlan: Pro\n").as_deref(), Some("Cursor Pro"));
        assert_eq!(cursor::plan_from("Subscription: Cursor Business").as_deref(), Some("Cursor Business"));
        assert_eq!(cursor::plan_from("✓ Logged in as sam@example.com"), None);
        assert_eq!(cursor::plan_from("Plan: unknown"), None);
        // OpenCode: the providers it is signed in to, by the catalogue's names where it has them.
        let names: std::collections::HashMap<String, String> = [("opencode-go", "OpenCode Go"), ("openrouter", "OpenRouter")].into_iter().map(|(a, b)| (a.into(), b.into())).collect();
        assert_eq!(opencode::providers_plan(r#"[{"provider":"opencode-go"},{"provider":"openrouter"}]"#, &names).as_deref(), Some("OpenCode Go, OpenRouter"));
        assert_eq!(opencode::providers_plan(r#"{"anthropic":{},"zai":{},"openrouter":{},"opencode-go":{}}"#, &names).as_deref(), Some("anthropic, OpenCode Go, and 2 more"));
        assert_eq!(opencode::providers_plan("[]", &names), None);
        assert_eq!(opencode::providers_plan("not json", &names), None);
        // Muse: r17-terms: its sign-in file is never opened, so nothing is said of it; a key in the environment is.
        let dir = std::env::temp_dir().join(format!("lumen-plan-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("auth.json");
        std::fs::write(&f, r#"{"providers":{"meta":{"mechanism":"oauth"}}}"#).unwrap();
        let oauth = muse::plan_of(Some(&f));
        let _ = std::fs::remove_dir_all(&dir);
        if std::env::var_os("META_API_KEY").is_none() {
            assert_eq!(oauth, None);
        }
    }

    #[test]
    fn opencode_names_its_models_from_its_own_catalogue() {
        use crate::agents::opencode;
        let mut ms = opencode::models_listed("opencode-go/deepseek-v4-pro\nopenrouter/x-free\nnobody/kept-as-is\n");
        let cat = json!({
            "opencode-go": {"name": "OpenCode Go", "models": {"deepseek-v4-pro": {"name": "DeepSeek V4 Pro", "cost": {"input": 1.0, "output": 2.0}}}},
            "openrouter": {"name": "OpenRouter", "models": {"x-free": {"name": "X (free)", "cost": {"input": 0, "output": 0}}}}
        });
        opencode::named_from_catalogue(&mut ms, &cat);
        let got: Vec<(&str, Option<&str>)> = ms.iter().map(|m| (m.name.as_str(), m.provider.as_deref())).collect();
        assert_eq!(got, vec![("DeepSeek V4 Pro", Some("OpenCode Go")), ("X (free)", Some("OpenRouter")), ("kept-as-is", Some("nobody"))]);
        assert_eq!(ms[0].paid, Some(lumen_proto::ModelPaid::Plan), "OpenCode Go is a subscription");
        assert_eq!(ms[1].paid, Some(lumen_proto::ModelPaid::Free));
        assert_eq!(ms[2].paid, None, "a model the catalogue does not hold keeps what it had");
    }
}
