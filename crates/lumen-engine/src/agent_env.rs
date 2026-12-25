//! r13-agents (Sam's item 16; `docs/AGENTSETUP.md`, "An agent's own environment values"): `key = value` pairs given
//! to one agent's own process only, its runs and its looks (`probe.rs`), never Lumen's own environment or another
//! agent's. Kept in `agent-env.json` in the data folder (readable by this user alone), by agent id, in her order; a
//! value that is a secret is not in that file but in the system's keystore (`tools/keystore.rs`, service
//! `Lumen Community Agents`, account `<agent>/<KEY>`), or, on a computer with none (Linux with no Secret Service), in
//! `agent-env-secrets.json` beside it, also readable by this user alone. A secret is never sent back to an app, never
//! written into a reply (the run hides it as it hides a secret she gave, `secret.rs`), and a run given one is not
//! carried on through a restart (its keeper would hold it in a file).
//!
//! And sign-in by key: an agent whose API key is in its own values or in this computer's environment (each agent's
//! variables from its own docs, [`key_vars`]) is signed in with it, `Agent.apiKey`, even where its own sign-in check
//! says it is signed out.

use std::{collections::BTreeMap, path::Path};

use lumen_proto::*;
use serde_json::Value;

use crate::{
    engine::{ApiError, ApiResult, Engine},
    tools::keystore,
};

pub const FILE: &str = "agent-env.json";
pub const SECRETS_FILE: &str = "agent-env-secrets.json";
pub const SERVICE: &str = "Lumen Community Agents";

/// The variables each agent takes an API key in, from its own docs: Claude Code's `ANTHROPIC_API_KEY` and
/// `ANTHROPIC_AUTH_TOKEN` (code.claude.com/docs/en/env-vars, "Authentication precedence"); Codex's `OPENAI_API_KEY`
/// and `CODEX_API_KEY` (developers.openai.com/codex); Cursor's `CURSOR_API_KEY` (cursor.com/docs/cli); Muse's
/// `META_API_KEY`; Devin's `WINDSURF_API_KEY` (its `devin acp` reference); and for OpenCode and Pi, which take many
/// providers, each provider's own (opencode.ai/docs/providers, Pi's `docs/providers.md`).
///
/// r17-terms: each is a key she made with that company herself (an API key under its own terms), never a sign-in's
/// token: no `*_OAUTH_*` variable is named here or kept (`oauth_refused`), and Antigravity names none: it signs in
/// inside `agy`, and Lumen never holds that sign-in.
pub fn key_vars(base: &str) -> &'static [&'static str] {
    const PROVIDERS: &[&str] = &[
        "ANTHROPIC_API_KEY",
        "OPENAI_API_KEY",
        "GEMINI_API_KEY",
        "OPENROUTER_API_KEY",
        "OPENCODE_API_KEY",
        "DEEPSEEK_API_KEY",
        "MISTRAL_API_KEY",
        "GROQ_API_KEY",
        "XAI_API_KEY",
        "CEREBRAS_API_KEY",
        "COPILOT_GITHUB_TOKEN",
        "AI_GATEWAY_API_KEY",
        "ZAI_API_KEY",
        "MOONSHOT_API_KEY",
        "KIMI_API_KEY",
        "MINIMAX_API_KEY",
        "FIREWORKS_API_KEY",
        "TOGETHER_API_KEY",
        "HF_TOKEN",
        "AZURE_OPENAI_API_KEY",
        "AWS_BEARER_TOKEN_BEDROCK",
        "RADIUS_API_KEY",
    ];
    match base_of(base) {
        "claude" => &["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"],
        "codex" => &["OPENAI_API_KEY", "CODEX_API_KEY"],
        "cursor" => &["CURSOR_API_KEY"],
        "muse" => &["META_API_KEY"],
        "devin" => &["WINDSURF_API_KEY"],
        "opencode" | "pi" => PROVIDERS,
        "harness" => &["OPENCODE_GO_API_KEY", "OPENCODE_API_KEY", "OPENAI_API_KEY", "ANTHROPIC_API_KEY", "GEMINI_API_KEY", "OPENROUTER_API_KEY"],
        _ => &[],
    }
}

/// r17-terms: why a value's name is refused: a sign-in's token (`CLAUDE_CODE_OAUTH_TOKEN`, `ANTHROPIC_OAUTH_TOKEN`,
/// anything named for OAuth) is the agent's own to keep; Lumen never takes one.
pub fn oauth_refused(key: &str) -> Option<String> {
    key.to_ascii_uppercase().contains("OAUTH").then(|| {
        format!(
            "{key}: Lumen never keeps a sign-in's token. Sign in inside the agent itself, or give an API key you made with its company."
        )
    })
}

/// The key an agent is signed in with: one of its variables in its own values (a secret kept, or a value given),
/// else in this computer's environment (`computer`, a variable's value there).
pub fn key_found(id: &str, own: &[McpValue], computer: &dyn Fn(&str) -> Option<String>) -> Option<AgentKey> {
    let vars = key_vars(id);
    let given = |v: &McpValue| if v.secret { v.set } else { v.value.as_deref().is_some_and(|x| !x.trim().is_empty()) };
    if let Some(v) = vars.iter().find_map(|k| own.iter().find(|v| v.key == *k && given(v))) {
        return Some(AgentKey { name: v.key.clone(), own: true });
    }
    vars.iter()
        .find(|k| computer(k).is_some_and(|x| !x.trim().is_empty()))
        .map(|k| AgentKey { name: k.to_string(), own: false })
}

/// A name that looks like a secret's: what Settings marks secret by itself (she can change it).
pub fn looks_secret(key: &str) -> bool {
    let k = key.to_ascii_uppercase();
    ["KEY", "TOKEN", "SECRET", "PASSWORD", "PASSWD", "CREDENTIAL", "AUTH", "PRIVATE", "SESSION", "COOKIE"]
        .iter()
        .any(|w| k.contains(w))
}

/// An environment variable's name, and not one of Lumen's own (`LUMEN_…`), which a run and a look depend on.
fn good_key(k: &str) -> bool {
    (1..=120).contains(&k.len())
        && k.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !k.to_ascii_uppercase().starts_with("LUMEN_")
}

fn one_line(s: &str) -> bool {
    !s.chars().any(|c| c == '\n' || c == '\r' || c == '\0')
}

/// Every agent's values as the file keeps them. Round 16 (recover): a file that is there and can't be read as them
/// (damaged, half-written, unreadable, huge) is set aside, kept, and said in Health, and reads as none: before, it read
/// as none and her next change wrote a new file over it, losing every agent's values.
pub fn load(home: &Path) -> BTreeMap<String, Vec<McpValue>> {
    use crate::setup::recover::{Shape, read_or_set_aside, set_aside, note};
    let Some(b) = read_or_set_aside(home, FILE, Shape::Object, "the agents' environment values") else { return BTreeMap::new() };
    match serde_json::from_slice(&b) {
        Ok(m) => m,
        Err(e) => {
            // JSON, but not values as Lumen writes them.
            match set_aside(home, FILE) {
                Some(kept) => note(home, format!("{FILE} (the agents' environment values) didn't read as values ({e}). It is kept as {kept}; the agents started with none.")),
                None => note(home, format!("{FILE} (the agents' environment values) didn't read as values ({e}).")),
            }
            BTreeMap::new()
        }
    }
}

/// One agent's values, secrets without their values.
pub fn values_of(home: &Path, agent: &str) -> Vec<McpValue> {
    load(home).remove(agent).unwrap_or_default()
}

/// Writes a file whole, readable by this user alone (a temporary file moved over the old one).
fn write_private(home: &Path, name: &str, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = home.join(format!("{name}.new"));
    {
        // On disk before it is moved over the old one: a computer that loses power never leaves an empty file.
        let mut f = crate::util::create_private(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, home.join(name)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

fn account(agent: &str, key: &str) -> String {
    format!("{agent}/{key}")
}

fn file_secrets(home: &Path) -> BTreeMap<String, String> {
    use crate::setup::recover::{Shape, read_or_set_aside, set_aside, note};
    let Some(b) = read_or_set_aside(home, SECRETS_FILE, Shape::Object, "the agents' secret environment values") else {
        return BTreeMap::new();
    };
    serde_json::from_slice(&b).unwrap_or_else(|e| {
        if let Some(kept) = set_aside(home, SECRETS_FILE) {
            note(home, format!("{SECRETS_FILE} didn't read as secrets ({e}). It is kept as {kept}; give those values again."));
        }
        BTreeMap::new()
    })
}

/// Where a secret given now goes: the keystore where this computer has one.
pub fn store_here() -> SecretStore {
    if keystore::available() { SecretStore::Keystore } else { SecretStore::File }
}

fn put_secret(home: &Path, agent: &str, key: &str, value: &str) -> Result<(), String> {
    if keystore::available() {
        return keystore::put_in(SERVICE, &account(agent, key), value);
    }
    let mut kept = file_secrets(home);
    kept.insert(account(agent, key), value.to_string());
    write_private(home, SECRETS_FILE, &serde_json::to_string(&kept).expect("a map serializes"))
        .map_err(|e| format!("the engine's own store refused it: {e}"))
}

fn get_secret(home: &Path, agent: &str, key: &str) -> Option<String> {
    if keystore::available()
        && let Some(v) = keystore::get_in(SERVICE, &account(agent, key))
    {
        return Some(v);
    }
    file_secrets(home).remove(&account(agent, key))
}

fn delete_secret(home: &Path, agent: &str, key: &str) {
    if keystore::available() {
        keystore::delete_in(SERVICE, &account(agent, key));
    }
    let mut kept = file_secrets(home);
    if kept.remove(&account(agent, key)).is_some() {
        let _ = write_private(home, SECRETS_FILE, &serde_json::to_string(&kept).expect("a map serializes"));
    }
}

/// An agent's values for its process, `(key, value, secret)`, secrets read from where they are kept. Blocking (the
/// keystore may ask the session's bus): never under the state's lock. A secret that can't be read is left out.
pub fn given(home: &Path, agent: &str) -> Vec<(String, String, bool)> {
    values_of(home, agent)
        .into_iter()
        .filter_map(|v| {
            if v.secret {
                get_secret(home, agent, &v.key).map(|x| (v.key, x, true))
            } else {
                Some((v.key, v.value.unwrap_or_default(), false))
            }
        })
        .collect()
}

/// Sets `Agent.apiKey` from its own values and this computer's environment, and, where a key is found and the agent
/// was only said to be signed out by its own check (no reply has found its sign-in stopped working since), lets it
/// be signed in with the key.
pub fn dress(a: &mut Agent, own: &[McpValue], computer: &dyn Fn(&str) -> Option<String>) {
    if a.id == "harness" { crate::agents::harness::configure(a, own, computer); }
    a.api_key = if a.installed { key_found(&a.id, own, computer) } else { None };
    if a.id == "harness" { return; }
    if a.api_key.is_some() && a.problem == Some(AgentProblem::NotSignedIn) && a.signed_out_at.is_none() {
        a.problem = None;
        a.sign_in = None;
    }
}

impl Engine {
    /// This computer's environment as the key check reads it: none in a test's engine (its search path is forced, so
    /// nothing of the machine it runs on counts).
    fn computer_env(&self) -> impl Fn(&str) -> Option<String> + use<> {
        let real = self.search.path.is_none();
        move |k: &str| if real { std::env::var(k).ok() } else { None }
    }

    /// Every agent in the list dressed by its own values and this computer's environment (`dress`).
    pub(crate) fn dress_agents(&self, agents: &mut [Agent]) {
        let all = load(&self.home);
        let env = self.computer_env();
        for a in agents.iter_mut() {
            dress(a, all.get(&a.id).map(Vec::as_slice).unwrap_or(&[]), &env);
        }
    }

    /// One agent of the state's list dressed again and the list sent, after its values changed.
    fn redress(&self, agent: &str) {
        let own = values_of(&self.home, agent);
        let env = self.computer_env();
        let mut st = self.lock();
        if let Some(a) = st.agents.iter_mut().find(|a| a.id == agent) {
            // New values may hold a key that works where the old one did not.
            a.signed_out_at = None;
            dress(a, &own, &env);
            let agents = st.agents.clone();
            st.emit(Event::Agents(AgentsEvent { agents }));
        }
    }

    pub(crate) async fn agent_env_call(self: &std::sync::Arc<Self>, method: &str, p: Value) -> Option<ApiResult<Value>> {
        let r = self.agent_env_call_now(method, p).await;
        // A file found damaged on the way is in Health's list now (setup/recover.rs).
        self.recovered_take();
        r
    }

    async fn agent_env_call_now(self: &std::sync::Arc<Self>, method: &str, p: Value) -> Option<ApiResult<Value>> {
        let reply = |agent: String, values: Vec<McpValue>, store: SecretStore| {
            Ok(serde_json::to_value(AgentEnvReply { agent_id: agent, values, store }).expect("a reply serializes"))
        };
        Some(match method {
            AgentEnv::NAME => match serde_json::from_value::<AgentEnvParams>(p) {
                Ok(p) => {
                    if self.driver(&p.agent_id).is_none() {
                        return Some(Err(ApiError::not_found(format!("no agent {}", p.agent_id))));
                    }
                    let store = tokio::task::spawn_blocking(store_here).await.unwrap_or(SecretStore::File);
                    reply(p.agent_id.clone(), values_of(&self.home, &p.agent_id), store)
                }
                Err(e) => Err(ApiError::bad(e.to_string())),
            },
            AgentEnvSet::NAME => match serde_json::from_value::<AgentEnvSetParams>(p) {
                Ok(p) => {
                    let (e, agent) = (self.clone(), p.agent_id.clone());
                    match tokio::task::spawn_blocking(move || e.agent_env_set(p)).await {
                        Ok(Ok(values)) => {
                            self.redress(&agent);
                            // Its own look again, with its new values (its sign-in may be theirs now).
                            let (me, a) = (self.clone(), agent.clone());
                            if lumen_proto::base_of(&a) == "antigravity" {
                                self.lock().agy_scopes.remove(&a);
                                tokio::spawn(async move { me.redetect(&a).await });
                            } else {
                                tokio::spawn(async move { me.probe_only(Some(&a)).await });
                            }
                            let store = tokio::task::spawn_blocking(store_here).await.unwrap_or(SecretStore::File);
                            reply(agent, values, store)
                        }
                        Ok(Err(e)) => Err(e),
                        Err(_) => Err(ApiError::new(ErrorCode::Internal, "the values could not be kept")),
                    }
                }
                Err(e) => Err(ApiError::bad(e.to_string())),
            },
            _ => return None,
        })
    }

    /// Checks and keeps one agent's whole list (blocking: the keystore).
    fn agent_env_set(&self, p: AgentEnvSetParams) -> ApiResult<Vec<McpValue>> {
        if self.driver(&p.agent_id).is_none() {
            return Err(ApiError::not_found(format!("no agent {}", p.agent_id)));
        }
        if p.agent_id == "harness" {
            crate::agents::harness::validate(&p.values).map_err(ApiError::bad)?;
        }
        if p.values.len() > AGENT_ENV_MAX {
            return Err(ApiError::bad(format!("at most {AGENT_ENV_MAX} values")));
        }
        let mut keys = std::collections::HashSet::new();
        for v in &p.values {
            let k = v.key.trim();
            if !good_key(k) || !keys.insert(k.to_ascii_uppercase()) {
                return Err(ApiError::bad(format!(
                    "{}: a name is letters, digits and _, not starting with a digit or LUMEN_, and each once",
                    v.key
                )));
            }
            if let Some(why) = oauth_refused(k) {
                return Err(ApiError::bad(why));
            }
            if v.value.as_deref().is_some_and(|x| !one_line(x) || x.len() > 8192) {
                return Err(ApiError::bad(format!("{}: a value on one line", v.key)));
            }
        }
        let mut all = load(&self.home);
        let was = all.get(&p.agent_id).cloned().unwrap_or_default();
        let mut kept = Vec::new();
        for v in &p.values {
            let key = v.key.trim().to_string();
            if v.secret {
                let had = was.iter().any(|w| w.key == key && w.secret && w.set);
                match v.value.as_deref().filter(|x| !x.is_empty()) {
                    Some(value) => put_secret(&self.home, &p.agent_id, &key, value).map_err(ApiError::bad)?,
                    None if had => {}
                    None => return Err(ApiError::bad(format!("{key}: the secret's value"))),
                }
                kept.push(McpValue { key, value: None, secret: true, set: true });
            } else {
                kept.push(McpValue { key, value: Some(v.value.clone().unwrap_or_default()), secret: false, set: false });
            }
        }
        // A secret taken out, or made plain, leaves where it was kept.
        for w in was.iter().filter(|w| w.secret && !kept.iter().any(|k| k.secret && k.key == w.key)) {
            delete_secret(&self.home, &p.agent_id, &w.key);
        }
        if kept.is_empty() {
            all.remove(&p.agent_id);
        } else {
            all.insert(p.agent_id.clone(), kept.clone());
        }
        write_private(&self.home, FILE, &serde_json::to_string_pretty(&all).expect("a map serializes"))
            .map_err(|e| ApiError::new(ErrorCode::Internal, format!("the values could not be kept: {e}")))?;
        Ok(kept)
    }

    /// Takes an agent's values out, secrets and all: an instance or an ACP agent that was removed.
    pub(crate) fn agent_env_forget(&self, agent: &str) {
        let mut all = load(&self.home);
        let Some(was) = all.remove(agent) else { return };
        for w in was.iter().filter(|w| w.secret) {
            delete_secret(&self.home, agent, &w.key);
        }
        let _ = write_private(&self.home, FILE, &serde_json::to_string_pretty(&all).expect("a map serializes"));
    }

    /// A run's own values: given to its agent's process alone through its search, every secret among them hidden from
    /// the reply. `true` when a secret is among them (the run is then not kept through a restart).
    pub(crate) async fn agent_env_for_run(&self, tid: &str, run: u64, agent: &str, ctx: &mut crate::agents::RunCtx) -> bool {
        let (home, a) = (self.home.clone(), agent.to_string());
        let own = tokio::task::spawn_blocking(move || given(&home, &a)).await.unwrap_or_default();
        if own.is_empty() {
            return false;
        }
        let secrets: Vec<String> = own.iter().filter(|v| v.2).map(|v| v.1.clone()).collect();
        if !secrets.is_empty() {
            let mut st = self.lock();
            if let Some(r) = st.threads.get_mut(tid).and_then(|t| t.run.as_mut()).filter(|r| r.id == run) {
                r.secrets.extend(secrets.iter().cloned());
            }
        }
        ctx.search = ctx.search.with_own(agent, own);
        !secrets.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(k: &str, v: &str) -> McpValue {
        McpValue { key: k.into(), value: Some(v.into()), secret: false, set: false }
    }

    #[test]
    fn a_key_in_its_own_values_comes_before_the_computers() {
        let none = |_: &str| None;
        let computer = |k: &str| (k == "OPENAI_API_KEY").then(|| "sk-x".to_string());
        assert_eq!(key_found("claude", &[], &none), None);
        let own = [McpValue { key: "ANTHROPIC_API_KEY".into(), value: None, secret: true, set: true }];
        assert_eq!(key_found("claude", &own, &none), Some(AgentKey { name: "ANTHROPIC_API_KEY".into(), own: true }));
        assert_eq!(key_found("claude~work", &own, &none).map(|k| k.name), Some("ANTHROPIC_API_KEY".into()), "an instance's");
        assert_eq!(key_found("codex", &[], &computer), Some(AgentKey { name: "OPENAI_API_KEY".into(), own: false }));
        assert_eq!(key_found("codex", &[plain("OPENAI_API_KEY", " ")], &none), None, "an empty value is no key");
        // r17-terms: a sign-in's token is never a key Lumen signs an agent in with, and Antigravity names none.
        assert_eq!(key_found("claude", &[plain("CLAUDE_CODE_OAUTH_TOKEN", "t")], &none), None);
        assert!(oauth_refused("CLAUDE_CODE_OAUTH_TOKEN").is_some() && oauth_refused("anthropic_oauth_token").is_some());
        assert!(oauth_refused("ANTHROPIC_API_KEY").is_none());
        assert_eq!(key_found("antigravity", &[plain("GEMINI_API_KEY", "k")], &none), None, "Antigravity signs in inside agy");
        assert_eq!(key_found("pi", &[plain("OPENROUTER_API_KEY", "k")], &none).map(|k| k.own), Some(true));
        assert_eq!(key_found("devin", &[], &|k: &str| (k == "WINDSURF_API_KEY").then(|| "w".into())).map(|k| k.name), Some("WINDSURF_API_KEY".into()));
        assert_eq!(key_found("acp:goose", &[plain("OPENAI_API_KEY", "k")], &none), None, "an ACP agent names none");
    }

    #[test]
    fn a_key_signs_it_in_unless_a_reply_found_it_stopped_working() {
        let mut a = crate::agents::placeholder("claude");
        a.installed = true;
        a.problem = Some(AgentProblem::NotSignedIn);
        a.sign_in = Some("claude /login".into());
        let own = [plain("ANTHROPIC_API_KEY", "sk-ant")];
        dress(&mut a, &own, &|_| None);
        assert_eq!((a.problem, a.sign_in.as_deref()), (None, None));
        assert_eq!(a.api_key.as_ref().map(|k| k.name.as_str()), Some("ANTHROPIC_API_KEY"));
        let mut b = crate::agents::placeholder("claude");
        b.installed = true;
        b.problem = Some(AgentProblem::NotSignedIn);
        b.signed_out_at = Some(1);
        dress(&mut b, &own, &|_| None);
        assert_eq!(b.problem, Some(AgentProblem::NotSignedIn), "the key itself stopped working");
        let mut c = crate::agents::placeholder("claude");
        dress(&mut c, &own, &|_| None);
        assert_eq!(c.api_key, None, "not installed: nothing to sign in");
    }

    #[test]
    fn names_are_checked_and_secrets_are_seen_by_their_names() {
        assert!(good_key("ANTHROPIC_API_KEY"));
        assert!(good_key("_x1"));
        assert!(!good_key("1X"));
        assert!(!good_key("A-B"));
        assert!(!good_key("LUMEN_NEXT_THREAD"), "Lumen's own");
        assert!(!good_key(""));
        assert!(looks_secret("OPENAI_API_KEY") && looks_secret("GH_TOKEN") && looks_secret("db_password"));
        assert!(!looks_secret("HTTPS_PROXY") && !looks_secret("NODE_OPTIONS"));
    }
}
