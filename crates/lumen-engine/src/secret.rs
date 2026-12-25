//! THREAD-52: an agent asks for a secret (an API key, a token, a password) without the person pasting it into the
//! chat, as the current Lumen's `request_secret` does: one of Lumen's tools for a thread (`tools/`, `docs/TOOLS.md`).
//! The person answers a card with a hidden field on any of their devices.
//!
//! - **deliver: agent** (the default): the value goes back to the agent as the tool's answer, and from then on the
//!   run never writes it into the reply (its text, its steps, a command's output): it shows as `[hidden]`.
//! - **deliver: env_file**: it is written into a file of the folder (`.env` unless the agent names another, never
//!   outside the folder), as `NAME=value`, and the file is added to `.gitignore` when git does not ignore it yet.
//!   The agent learns only that it was saved.
//!
//! The engine never stores the value: not in the pending, the thread, its log or its database.

use std::path::Path;

use lumen_proto::*;
use serde_json::{Value, json};

use crate::{
    agents::{RunCtx, RunOutcome, RunSink, Stopped},
    util::{cap_chars, now_ms},
};

/// What a secret is shown as wherever the run would have written it.
pub const HIDDEN: &str = "[hidden]";
/// Shorter values are not hidden in text: they would hide ordinary words.
const SHORTEST: usize = 6;

// ---------------------------------------------------------------------------------------------------------------
// Keeping a secret out of the reply

/// The text with every secret replaced by `[hidden]`.
pub fn hide(secrets: &[String], text: &str) -> String {
    let mut out = text.to_string();
    for s in secrets.iter().filter(|s| s.chars().count() >= SHORTEST) {
        if out.contains(s.as_str()) {
            out = out.replace(s.as_str(), HIDDEN);
        }
    }
    out
}

/// How many bytes at the end of `text` could be the start of a secret, to hold back until more text comes.
pub fn held_tail(secrets: &[String], text: &str) -> usize {
    let mut held = 0;
    for s in secrets.iter().filter(|s| s.chars().count() >= SHORTEST) {
        for (i, _) in s.char_indices().skip(1) {
            if text.ends_with(&s[..i]) {
                held = held.max(i);
            }
        }
    }
    held
}

/// A step with every secret hidden in what it shows.
pub fn hide_step(secrets: &[String], step: &mut Step) {
    if secrets.is_empty() {
        return;
    }
    for v in [&mut step.title, &mut step.detail, &mut step.command, &mut step.path].into_iter().flatten() {
        *v = hide(secrets, v);
    }
    for l in step.output.iter_mut().flatten() {
        *l = hide(secrets, l);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Asking

/// What an agent asked for, checked.
#[derive(Debug, Clone, PartialEq)]
pub struct SecretAsk {
    pub name: String,
    pub purpose: Option<String>,
    pub delivery: SecretDelivery,
    pub file: String,
}

/// An environment variable's name: a letter or `_`, then letters, digits and `_`.
fn good_name(n: &str) -> bool {
    let mut c = n.chars();
    matches!(c.next(), Some(f) if f.is_ascii_alphabetic() || f == '_')
        && c.all(|x| x.is_ascii_alphanumeric() || x == '_')
        && n.len() <= 120
}

/// A file inside the folder, given relative to it: no root, no drive, no `..`.
fn inside(file: &str) -> bool {
    let p = Path::new(file);
    !file.is_empty()
        && !p.is_absolute()
        && !file.starts_with(['/', '\\'])
        && !file.chars().nth(1).is_some_and(|c| c == ':')
        && p.components().all(|c| matches!(c, std::path::Component::Normal(_)))
}

/// The tool's arguments read and checked, or the words the agent gets back.
pub fn read_ask(args: &Value) -> Result<SecretAsk, String> {
    let s = |k: &str| args.get(k).and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
    let name = s("name").unwrap_or_default();
    if !good_name(&name) {
        return Err("`name` must be an environment variable name, like STRIPE_SECRET_KEY.".into());
    }
    let delivery = match s("deliver").as_deref() {
        None | Some("agent") => SecretDelivery::Agent,
        Some("env_file") | Some("env-file") => SecretDelivery::EnvFile,
        Some(_) => return Err("`deliver` is agent or env_file.".into()),
    };
    let file = s("file").unwrap_or_else(|| ".env".into());
    if delivery == SecretDelivery::EnvFile && !inside(&file) {
        return Err("`file` must be inside the project's folder, given from it (\".env\").".into());
    }
    Ok(SecretAsk { name, purpose: s("purpose").map(|p| cap_chars(&p, 500)), delivery, file })
}

/// Whether git ignores a file of the folder already.
pub(crate) async fn ignored(cwd: &Path, file: &str) -> bool {
    crate::git::run(cwd, &["check-ignore", "-q", file]).await.is_some()
}

/// The file's text with `NAME=value` set: the line replaced where it is there, added otherwise.
pub fn env_text(existing: &str, name: &str, value: &str) -> String {
    // A value with spaces, quotes or a `#` is quoted, as dotenv reads it.
    let v = if value.chars().any(|c| c.is_whitespace() || c == '#' || c == '"' || c == '\'') {
        format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        value.to_string()
    };
    let line = format!("{name}={v}");
    let mut found = false;
    let mut lines: Vec<String> = existing
        .lines()
        .map(|l| {
            let key = l.trim_start().strip_prefix("export ").unwrap_or(l.trim_start());
            if key.split_once('=').is_some_and(|(k, _)| k.trim() == name) {
                found = true;
                line.clone()
            } else {
                l.to_string()
            }
        })
        .collect();
    if !found {
        lines.push(line);
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Writes the secret into the folder's env file, and the file into `.gitignore` when git does not ignore it.
pub(crate) async fn save(cwd: &Path, ask: &SecretAsk, value: &str, was_ignored: bool) -> std::io::Result<()> {
    let path = cwd.join(&ask.file);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    crate::agents::claude::write_private(&path, &env_text(&existing, &ask.name, value))?;
    if !was_ignored {
        let gi = cwd.join(".gitignore");
        let mut rules = std::fs::read_to_string(&gi).unwrap_or_default();
        let entry = ask.file.replace('\\', "/");
        if !rules.lines().any(|l| l.trim() == entry || l.trim() == format!("/{entry}")) {
            if !rules.is_empty() && !rules.ends_with('\n') {
                rules.push('\n');
            }
            rules.push_str(&entry);
            rules.push('\n');
            std::fs::write(&gi, rules)?;
        }
    }
    Ok(())
}

/// Asks the person and delivers: the words the agent gets back, and whether the call failed.
pub async fn request(sink: &RunSink, cwd: &Path, ask: SecretAsk) -> (String, bool) {
    let was_ignored = ask.delivery == SecretDelivery::EnvFile && ignored(cwd, &ask.file).await;
    let pending = SecretPending {
        id: String::new(),
        thread_id: String::new(),
        at: 0,
        name: ask.name.clone(),
        purpose: ask.purpose.clone(),
        delivery: ask.delivery,
        file: (ask.delivery == SecretDelivery::EnvFile).then(|| ask.file.clone()),
        ignored: was_ignored,
    };
    let name = &ask.name;
    let Some(value) = sink.secret(pending).await else {
        return (format!("The user chose not to give {name}. Continue without it, or say what it is needed for."), false);
    };
    match ask.delivery {
        SecretDelivery::EnvFile => match save(cwd, &ask, &value, was_ignored).await {
            Ok(()) => (
                format!(
                    "Saved {name} to {} (value not shown). {} is ignored by git. Read it from the environment or that file in code; never print it.",
                    ask.file, ask.file
                ),
                false,
            ),
            Err(e) => (format!("Could not save {name} to {}: {e}", ask.file), true),
        },
        _ => (
            format!(
                "{name}, entered privately by the user (Lumen hides it from the conversation; nobody else sees it):\n{value}\n\nUse it only where it is needed. Never print, log, echo or commit it, and do not repeat it in your replies."
            ),
            false,
        ),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The tool, as Lumen's tools for a thread list it (`tools/`)

/// `request_secret` as a thread's agent is given it (`tools/mod.rs` lists it).
pub fn tool() -> Value {
    json!({
        "name": "request_secret",
        "description": "Ask the user for a secret (API key, token, password) instead of having them paste it in the chat. Lumen shows them a private field on whichever device they use and gives you the value as this tool's answer; Lumen hides it from the conversation everywhere. Use it where it is needed (an environment variable for a command, a config value, an API call); never print, log, echo or commit it. With deliver: env_file it is written to the project's env file instead (ignored by git) and you only learn that it was saved.",
        "inputSchema": {"type": "object", "properties": {
            "name": {"type": "string", "description": "What it is, as an environment variable name, e.g. STRIPE_SECRET_KEY."},
            "purpose": {"type": "string", "description": "One sentence on what it is for, shown to the user."},
            "deliver": {"type": "string", "enum": ["agent", "env_file"], "description": "agent (default): the value comes back to you. env_file: it is saved to the project's env file instead."},
            "file": {"type": "string", "description": "With deliver: env_file, the env file from the project's folder. Default .env."}
        }, "required": ["name", "purpose"]},
        "annotations": {"readOnlyHint": true}
    })
}

// ---------------------------------------------------------------------------------------------------------------
// The fake agent

/// The fake agent's `ask-secret` script: it calls `request_secret` through the run's tools, as a real agent would, then
/// says what it got back with the value in it, so a test can see that the reply never holds it.
pub async fn fake_asks(ctx: &RunCtx, sink: &RunSink, env: bool) -> Result<RunOutcome, Stopped> {
    sink.text("I need a key to call the payments API. ");
    let Some(url) = ctx.thread_tools.clone() else {
        sink.text("Lumen's tools are not reachable in this run.");
        return Ok(RunOutcome::Done);
    };
    let mut args = json!({"name": "STRIPE_SECRET_KEY", "purpose": "To run the checkout tests against Stripe's test mode."});
    if env {
        args["deliver"] = json!("env_file");
    }
    let mut step = Step::new(sink.step_id(), StepKind::Tool, now_ms());
    step.title = Some("mcp__lumen__request_secret".into());
    step.detail = Some("STRIPE_SECRET_KEY".into());
    sink.step(step.clone());
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "request_secret", "arguments": args}});
    let reply = tokio::select! {
        r = crate::tools::mcp_post(&url, &call) => r.ok(),
        _ = ctx.stopped() => return Err(Stopped),
    };
    let text = reply
        .as_ref()
        .and_then(|r| r["result"]["content"][0]["text"].as_str())
        .unwrap_or("")
        .to_string();
    step.state = StepState::Ok;
    step.ms = Some(now_ms() - step.started_at);
    sink.step(step);
    if ctx.is_stopped() {
        return Err(Stopped);
    }
    if text.contains("chose not to give") {
        sink.text("You chose not to share it, so I will skip the checkout tests.");
    } else if env {
        sink.text("It is saved in .env, which git ignores. The checkout tests can read it now.");
    } else {
        // A careless agent repeats what it was given: the reply must still never hold it.
        let value = text.lines().nth(1).unwrap_or("");
        sink.text(&format!("I have it: {value}. The checkout tests pass with it."));
    }
    Ok(RunOutcome::Done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_hidden_even_when_split() {
        let s = vec!["sk_test_51Hq".to_string()];
        assert_eq!(hide(&s, "key sk_test_51Hq here"), "key [hidden] here");
        assert_eq!(held_tail(&s, "the key is sk_te"), 5);
        assert_eq!(held_tail(&s, "nothing here"), 0);
        // Short values hide nothing.
        assert_eq!(hide(&["abc".to_string()], "abc abc"), "abc abc");
    }

    #[test]
    fn asks_are_checked() {
        assert!(read_ask(&json!({"name": "STRIPE_SECRET_KEY", "purpose": "tests"})).is_ok());
        assert!(read_ask(&json!({"name": "1BAD", "purpose": "x"})).is_err());
        assert!(read_ask(&json!({"name": "A", "deliver": "env_file", "file": "../x.env"})).is_err());
        assert!(read_ask(&json!({"name": "A", "deliver": "env_file", "file": "/etc/x"})).is_err());
        assert!(read_ask(&json!({"name": "A", "deliver": "env_file", "file": "C:\\x"})).is_err());
        let a = read_ask(&json!({"name": "A", "deliver": "env_file"})).unwrap();
        assert_eq!((a.delivery, a.file.as_str()), (SecretDelivery::EnvFile, ".env"));
    }

    #[test]
    fn env_lines_are_set_once() {
        assert_eq!(env_text("", "A", "1"), "A=1\n");
        assert_eq!(env_text("B=2\nA=old\n", "A", "new"), "B=2\nA=new\n");
        assert_eq!(env_text("export A=old", "A", "two words"), "A=\"two words\"\n");
    }
}
