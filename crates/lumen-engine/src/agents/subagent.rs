//! r26-helpers (item 1): a sub-agent an agent starts with a tool of its own, whatever its agent calls that tool, as a
//! sub-agent's step (kind `agent`, HELPERS.md): in the same block as Lumen's helpers, with its name, its job, its
//! state and its answer, never a plain tool step.
//!
//! The names are the agents' own: Claude Code's `Task` and `Agent` (also through its ACP adapter, which titles the
//! call with its description and names the tool in `_meta.claudeCode.toolName`), OpenCode's `task` (`subagent` in
//! OpenCode 2), Devin's `run_subagent`, Gemini's and Antigravity's `delegate_to_agent` and their named sub-agents
//! (`codebase_investigator`, `browser_subagent`), Qwen's `task`, Pi's and Muse's `subagent`. Lumen's own
//! `spawn_agent` is never one of them: its helper has a card of its own (`spawn.rs`). Codex names its sub-agents in
//! events of their own (`codex.rs`), and so does Muse (`muse.rs`).

use lumen_proto::*;
use serde_json::Value;

use crate::util::{cap_chars, now_ms};

/// The tool names an agent starts a sub-agent of its own with, in lower case.
const NAMES: &[&str] = &[
    "task",
    "agent",
    "subagent",
    "sub_agent",
    "sub-agent",
    "run_subagent",
    "runsubagent",
    "spawn_subagent",
    "start_subagent",
    "launch_subagent",
    "invoke_subagent",
    "create_subagent",
    "dispatch_agent",
    "delegate_to_agent",
    "delegate_task",
];
/// Sub-agents an agent has by name, each its own tool: titled by that name.
const NAMED: &[&str] = &["codebase_investigator", "browser_subagent"];

/// The input fields a sub-agent's kind or name is in, in the order they are read.
const NAME_KEYS: &[&str] = &[
    "subagent_type",
    "subagentType",
    "agent_type",
    "agentType",
    "agent_name",
    "agentName",
    "agent",
    "name",
    "title",
    "profile",
];
/// The input fields its job is in.
const JOB_KEYS: &[&str] = &["description", "task", "prompt", "objective", "query", "message", "instructions", "goal"];

/// A tool name as an agent's own: without an MCP server's prefix it would be called by, and `Run ` before it.
fn bare(name: &str) -> String {
    let n = name.trim();
    let n = n.strip_prefix("Run ").unwrap_or(n);
    n.to_ascii_lowercase()
}

/// Whether a tool call by this name is one of Lumen's own (`mcp__lumen__spawn_agent`, `mcp_lumen_spawn_agent`,
/// `lumen.spawn_agent`): those are never an agent's own sub-agent.
fn lumens(name: &str) -> bool {
    let n = bare(name);
    n.starts_with("mcp__lumen__")
        || n.starts_with("mcp_lumen_")
        || n.starts_with("lumen.")
        || n.starts_with("lumen/")
        || n.starts_with("lumen:")
}

/// Whether a tool by this name starts one of the agent's own sub-agents. A tool of an MCP server (`mcp__x__task`) is
/// the server's, not the agent's.
pub fn is_own(name: &str) -> bool {
    let n = bare(name);
    !lumens(name)
        && !n.contains("__")
        && !n.starts_with("mcp_")
        && (NAMES.contains(&n.as_str()) || NAMED.contains(&n.as_str()))
}

/// Whether a call's input looks like a sub-agent's: a kind of sub-agent and a job (Claude Code's `subagent_type` and
/// `prompt`, Devin's `task` and `profile`). For an agent that names the call by its description only.
pub fn looks_own(input: &Value) -> bool {
    let has = |k: &str| input.get(k).is_some_and(|v| v.as_str().is_some_and(|s| !s.trim().is_empty()));
    ((has("subagent_type") || has("subagentType") || has("agent_type"))
        && (has("prompt") || has("description") || has("task")))
        || (has("task") && has("profile"))
}

fn first_str(input: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| {
        input.get(*k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
    })
}

/// The first line of a text with something in it, on one line.
pub fn first_line(t: &str) -> String {
    super::one_line(t.lines().find(|l| !l.trim().is_empty()).unwrap_or(""))
}

/// Started in the background: it works on after the call that started it has answered.
pub fn background(input: &Value) -> bool {
    ["run_in_background", "is_background", "background"].iter().any(|k| input.get(*k) == Some(&Value::Bool(true)))
}

/// The sub-agent's step for a call of `name` with `input`: titled by its kind or name (else `fallback`, else
/// "Sub-agent"), its job the first line of what it was asked.
pub fn step(id: Id, name: &str, input: &Value, fallback: Option<&str>) -> Step {
    let mut s = Step::new(id, StepKind::Agent, now_ms());
    let named = Some(name.trim()).filter(|n| NAMED.contains(&bare(n).as_str()));
    s.title = named
        .map(str::to_string)
        .or_else(|| first_str(input, NAME_KEYS))
        .or_else(|| fallback.map(str::to_string))
        .map(|t| cap_chars(&super::one_line(&t), 80))
        .or_else(|| Some("Sub-agent".into()));
    s.detail = first_str(input, JOB_KEYS).map(|j| cap_chars(&first_line(&j), 200)).filter(|j| !j.is_empty());
    s.background = background(input);
    s
}

/// What a finished sub-agent's call answered, as its answer (its agent's own wrapper taken out, HELPERS.md).
pub fn answer(text: &str) -> Option<String> {
    let (t, _) = crate::helpers::hand_back(text);
    let t = t.trim();
    (!t.is_empty()).then(|| cap_chars(t, ANSWER_CHARS))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_agents_own_name_and_never_lumens() {
        for n in [
            "Task",
            "Agent",
            "task",
            "subagent",
            "run_subagent",
            "delegate_to_agent",
            "codebase_investigator",
            "Run run_subagent",
        ] {
            assert!(is_own(n), "{n}");
        }
        for n in [
            "mcp__lumen__spawn_agent",
            "mcp_lumen_spawn_agent",
            "spawn_agent",
            "mcp__tasks__task",
            "Bash",
            "read_subagent",
            "TodoWrite",
        ] {
            assert!(!is_own(n), "{n}");
        }
        assert!(looks_own(&json!({"subagent_type": "Explore", "prompt": "Find it"})));
        assert!(looks_own(
            &json!({"title": "Find the callers", "task": "Find every caller", "profile": "subagent_explore"})
        ));
        assert!(!looks_own(&json!({"command": "ls"})));
    }

    #[test]
    fn its_step_says_who_and_what() {
        let s = step(
            "a".into(),
            "Task",
            &json!({"subagent_type": "Explore", "description": "Find the callers", "prompt": "Long words"}),
            None,
        );
        assert_eq!(
            (s.kind, s.title.as_deref(), s.detail.as_deref(), s.background),
            (StepKind::Agent, Some("Explore"), Some("Find the callers"), false)
        );
        // Devin's run_subagent: its title, its task's first line, in the background.
        let s = step(
            "b".into(),
            "run_subagent",
            &json!({"title": "Callers", "task": "\nFind every caller\nof foo", "profile": "subagent_explore", "is_background": true}),
            None,
        );
        assert_eq!(
            (s.title.as_deref(), s.detail.as_deref(), s.background),
            (Some("Callers"), Some("Find every caller"), true)
        );
        // A named sub-agent of Gemini's or Antigravity's: its own name.
        let s = step("c".into(), "codebase_investigator", &json!({"objective": "Map the engine"}), None);
        assert_eq!((s.title.as_deref(), s.detail.as_deref()), (Some("codebase_investigator"), Some("Map the engine")));
        let s = step("d".into(), "task", &json!({}), Some("Check the tests"));
        assert_eq!(s.title.as_deref(), Some("Check the tests"));
        assert_eq!(step("e".into(), "task", &json!({}), None).title.as_deref(), Some("Sub-agent"));
        assert_eq!(answer("  Found two.  ").as_deref(), Some("Found two."));
        assert_eq!(answer("  "), None);
    }
}
