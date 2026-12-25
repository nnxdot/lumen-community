//! Devin (Cognition's Devin CLI), a built-in agent that speaks the Agent Client Protocol: `devin acp` runs it as an
//! ACP server over its standard streams (its reference, "devin acp"), so every run is the engine's ACP driver's
//! (`acp.rs`): `initialize`, `session/new` or `session/load`, `session/set_mode` for the level, `session/prompt`,
//! and what it asks (`session/request_permission`) asked of the person.
//!
//! What is Devin's own: its program (`devin`, found as every agent is: `~/.local/bin`, Homebrew's, and on a PC
//! `%LOCALAPPDATA%\devin\cli\bin`, `proc.rs`), its mark, the model given on its command line (`devin acp --model
//! <m>`, which takes the names its `/model` takes), its permission mode for each level, given both as its global flag
//! `--permission-mode` and as that flag's variable `DEVIN_PERMISSION_MODE` (its reference: `normal`, `accept-edits`,
//! `smart`, `dangerous`; `autonomous` needs `--sandbox` and is not used) as well as the session's mode, its sign-in read
//! with `devin auth status` (it reads `WINDSURF_API_KEY` first, then what `devin auth login` kept), and its models
//! where its answer to `session/new` lists them (ACP's `models` or a `configOptions` entry of category `model`).
//!
//! r16-devin, against its docs (docs.devin.ai: cli, cli/acp, cli/reference/commands, permissions): Auto is `smart`
//! (it was `normal`, which asks about every command, so Auto asked where its table said a fast model of Devin's
//! judges), and the mode is on its command line too. Plan is its plan mode where its session lists one (ACP
//! `session/set_mode`, as its `/mode plan`), else `normal`, where every write is asked.
//!
//! None of it was seen from a real `devin acp` by this engine (`docs/reports/R13-AGENTS.md`): the mode ids it lists
//! are not known, so the generic ACP candidates (with Devin's `smart`, `normal` and `bypass` added) choose among what
//! it says; whatever it asks about at a level below Full access is asked of the person.

use std::path::{Path, PathBuf};

use lumen_proto::*;
use serde_json::{Value, json};

use super::{AgentDriver, BoxFuture, RunCtx, RunOutcome, RunSink, acp, describe, line_turn};
use crate::{probe::Found, proc::Search};

pub struct Devin;

pub const ID: &str = "devin";
pub const PROGRAM: &str = "devin";
pub const SIGN_IN: &str = "devin auth login";
/// Files named by their path, its plan rows (ACP `plan`), and (r17-agents) its thinking level, which Devin 3000.15
/// offers as a session config option `thought_level` (Low to Max, by model) set with `session/set_config_option`.
/// Steering and a fork of its session are not offered through ACP here.
/// Round 18, lane warm: pictures, as ACP image blocks, where its `initialize` says `promptCapabilities.image`
/// (otherwise named by their paths, as before; `acp.rs`).
pub const ABILITIES: &[AgentAbility] = &[AgentAbility::Files, AgentAbility::Images, AgentAbility::Plan, AgentAbility::Effort];

pub fn access_table() -> AccessTable {
    use AccessKind::*;
    super::table(Asks, Asks, Reviewed, Unasked)
}

pub fn access_notes() -> AccessNotes {
    AccessNotes {
        auto: Some(
            "Devin's Smart mode: a fast model of Devin's decides which commands are safe to run, and asks you about \
             the rest. Where your organisation turns Smart off, it asks about every command."
                .into(),
        ),
        ..AccessNotes::default()
    }
}

/// Its permission mode for each level (its session's mode is set too, where it lists one).
pub fn permission_mode(access: Access) -> &'static str {
    match access {
        // A level this engine does not know is never run; were it reached, it is the narrowest, never Full access.
        Access::Plan | Access::Unknown => "normal",
        Access::AcceptEdits => "accept-edits",
        Access::Auto => "smart",
        Access::FullAccess => "dangerous",
    }
}

/// `devin --permission-mode <level's> acp`, with the thread's model where it has one. The mode is a global flag, so
/// it comes before the command.
pub fn arguments(access: Access, model: Option<&str>) -> Vec<String> {
    let mut a = vec!["--permission-mode".to_string(), permission_mode(access).to_string(), "acp".to_string()];
    if let Some(m) = model.filter(|m| !m.is_empty() && *m != "default") {
        a.extend(["--model".into(), m.to_string()]);
    }
    a
}

fn program(search: &Search) -> Option<PathBuf> {
    search.find(PROGRAM)
}

impl AgentDriver for Devin {
    fn id(&self) -> &str {
        ID
    }

    fn detect(&self, search: &Search) -> BoxFuture<Agent> {
        let search = search.clone();
        Box::pin(async move {
            let (name, mark, access) = describe(ID);
            let found = program(&search);
            let version = match &found {
                Some(p) => line_turn::version(p, &["devin cli", "devin"]).await,
                None => None,
            };
            Agent {
                id: ID.into(),
                name: name.into(),
                mark: mark.into(),
                installed: found.is_some(),
                problem: (found.is_some() && version.is_none()).then_some(AgentProblem::FailedToStart),
                version,
                models: vec![],
                default_model: None,
                efforts: None,
                access,
                can: ABILITIES.to_vec(),
                sign_in: None,
                bot: false,
                access_notes: Some(access_notes()),
                signed_out_at: None,
                checking: false,
                plan: None,
                base: None,
                tint: None,
                api_key: None,
                latest: None,
                can_update: false,
                update_way: None,
                auto_update: true,
            }
        })
    }

    fn run(&self, ctx: RunCtx, sink: RunSink) -> BoxFuture<RunOutcome> {
        if let Some(refused) = super::refuse_unknown(&ctx) {
            return Box::pin(async move { refused });
        }
        let found = program(&ctx.search);
        Box::pin(async move {
            let Some(program) = found else {
                return line_turn::fail("Devin is not installed", None, vec![]);
            };
            let config = acp::AcpConfig {
                id: ID.into(),
                name: Some("Devin".into()),
                command: PROGRAM.into(),
                arguments: arguments(ctx.access, ctx.model.as_deref()),
                environment: [("DEVIN_PERMISSION_MODE".to_string(), permission_mode(ctx.access).to_string())].into(),
                bot: false,
            };
            acp::run(ctx, sink, program, config, ID.into(), "Devin".into()).await
        })
    }
}

/// Signed in, from what `devin auth status` says: words that say it is not first, then words that say it is, else
/// its exit code.
pub fn signed_in_from(code: i32, text: &str) -> bool {
    let t = text.to_lowercase();
    let no = ["not logged in", "not signed in", "not authenticated", "logged out", "no credentials", "unauthenticated"];
    if no.iter().any(|w| t.contains(w)) {
        return false;
    }
    let yes = ["logged in", "signed in", "authenticated"];
    yes.iter().any(|w| t.contains(w)) || code == 0
}

/// Its models from its answer to `session/new`: ACP's `models` (`availableModels`, `currentModelId`), else a
/// `configOptions` entry of category `model` (its options, grouped or not, and `currentValue`).
pub fn models_from(result: &Value) -> (Vec<Model>, Option<String>) {
    let (models, current, _) = acp::catalogue::choices(result);
    (models, current)
}

/// What is read without a turn: its sign-in (`devin auth status`), and, signed in, its models from a session it opens
/// for the question in an empty folder of Lumen's own (`initialize`, then `session/new`; no prompt, nothing spent).
pub async fn probe(search: &Search, home: &Path) -> Option<Found> {
    let exe = program(search)?;
    let mut found = Found::default();
    if let Some((code, text)) = crate::probe::ask_text(&exe, &["auth", "status"], home).await {
        found.signed_in = Some(signed_in_from(code, &text));
    }
    if found.signed_in == Some(false) {
        return Some(found);
    }
    let scratch = crate::probe::Scratch::new(home);
    let cwd = scratch.0.to_string_lossy().into_owned();
    // r17-agents: `session/new` only after `initialize` is answered (sent beside it, Devin's answer read no models).
    let got = crate::probe::exchange_in_turn(
        &exe,
        &["acp"],
        home,
        &[
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": 1, "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false}, "clientInfo": {"name": "lumen-next", "title": "Lumen Next", "version": env!("CARGO_PKG_VERSION")}}}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "session/new", "params": {"cwd": cwd, "mcpServers": []}}),
        ],
    )
    .await;
    if let Some(r) = got.iter().find(|v| v["id"] == 2) {
        if r["error"]["code"] == -32000 {
            found.signed_in = Some(false);
        }
        let (mut models, current) = models_from(&r["result"]);
        // r17-agents: its thinking levels, as its session lists them for the model it opened with (the agent's list;
        // that model's own).
        if let Some((_, levels)) = acp::config_option(&r["result"], "thought_level") {
            crate::probe::merge_levels(&mut found.efforts, Some(&levels));
            if let Some(m) = models.iter_mut().find(|m| Some(&m.id) == current.as_ref()) {
                m.efforts = Some(levels);
            }
        }
        found.models = models;
        found.default_model = current;
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_level_is_one_of_devins_own_modes() {
        assert_eq!(Access::ALL.map(permission_mode), ["normal", "accept-edits", "smart", "dangerous"]);
        assert_eq!(permission_mode(Access::Unknown), permission_mode(Access::Plan));
        assert_eq!(arguments(Access::Auto, Some("opus")), ["--permission-mode", "smart", "acp", "--model", "opus"]);
        assert_eq!(arguments(Access::Plan, None), ["--permission-mode", "normal", "acp"]);
        assert_eq!(arguments(Access::FullAccess, Some("default")), ["--permission-mode", "dangerous", "acp"]);
        let have = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let modes = have(&["normal", "plan", "accept-edits", "smart", "bypass"]);
        let pick = |a| acp::choose_mode(a, &modes);
        assert_eq!(
            Access::ALL.map(pick),
            [Some("plan".into()), Some("accept-edits".into()), Some("smart".into()), Some("bypass".into())]
        );
    }

    #[test]
    fn its_sign_in_and_models_as_it_says_them() {
        assert!(signed_in_from(0, "Logged in as sam@example.com"));
        assert!(!signed_in_from(0, "Not logged in. Run devin auth login."));
        assert!(!signed_in_from(1, ""));
        let (m, cur) = models_from(&json!({"sessionId": "s", "models": {"availableModels": [{"modelId": "adaptive", "name": "Adaptive"}, {"modelId": "opus"}], "currentModelId": "adaptive"}}));
        assert_eq!(m.iter().map(|x| (x.id.as_str(), x.name.as_str())).collect::<Vec<_>>(), [("adaptive", "Adaptive"), ("opus", "opus")]);
        assert_eq!(cur.as_deref(), Some("adaptive"));
        let (m, cur) = models_from(&json!({"configOptions": [{"id": "mode", "category": "mode"}, {"id": "model", "category": "model", "currentValue": "swe", "options": [{"group": "g", "name": "Fast", "options": [{"value": "swe", "name": "SWE-1.6"}]}, {"value": "gpt", "name": "GPT"}]}]}));
        assert_eq!(m.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["swe", "gpt"]);
        assert_eq!(cur.as_deref(), Some("swe"));
        assert!(models_from(&json!({"sessionId": "s"})).0.is_empty());
        // r17-agents: Devin 3000.15's session lists its modes and thinking levels as config options.
        let r = json!({"configOptions": [
            {"id": "mode", "category": "mode", "currentValue": "accept-edits", "options": [{"value": "accept-edits", "name": "Code"}, {"value": "smart"}, {"value": "ask"}, {"value": "plan"}, {"value": "bypass"}]},
            {"id": "thought_level", "category": "thought_level", "currentValue": "medium", "options": [{"value": "low"}, {"value": "medium"}, {"value": "high"}, {"value": "xhigh"}, {"value": "max"}]},
            {"id": "speed", "options": [{"value": "standard"}]}
        ]});
        let (id, modes) = acp::config_option(&r, "mode").unwrap();
        assert_eq!((id.as_str(), modes.len()), ("mode", 5));
        assert_eq!(Access::ALL.map(|a| acp::choose_mode(a, &modes)), [Some("plan".into()), Some("accept-edits".into()), Some("smart".into()), Some("bypass".into())]);
        assert_eq!(acp::config_option(&r, "thought_level").unwrap().1, ["low", "medium", "high", "xhigh", "max"]);
        assert!(acp::config_option(&r, "model").is_none());
    }
}
