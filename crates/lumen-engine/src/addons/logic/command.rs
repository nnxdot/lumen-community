//! ADDONS.md §1.4: `lumen.run(project, command)`. It runs in the project's folder at the level that project's threads
//! use (Settings' level for a new thread: no project has one of its own yet) and asks her exactly as an agent's
//! command asks: a request card (`RequestPending`, tool `run`) in a thread of that project, Allow or Deny. At Plan an
//! agent runs no command, so neither does an add-on. At every other level, Full access included, an add-on's command
//! asks her each time (the Coordinator's decision of round 19: an add-on is never trusted as far as an agent).
//!
//! Nothing an add-on does allows a request: no host call answers one (`host.rs`), its card is never answered by an
//! agent's `answer_inbox` (that looks only in a run's own pendings), its Allow is this once only (no scope is offered,
//! so nothing it asks becomes a rule), her rules for agents never allow it, and an answer can't carry a level.
//!
//! A card with no run under it is held here, not in the thread's run: the thread's row shows it as it shows an agent's
//! request (attention `request`), and `thread.open`, `pending.get` and `pending.answer` find it (one line each).

use std::{process::Stdio, sync::Arc, time::Duration};

use lumen_proto::*;
use serde_json::{Value, json};
use tokio::io::AsyncReadExt;

use super::{AskRt, CallCtx, store::Addon};
use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    util::{new_id, now_ms},
};

/// The most a command's output gives back (§6), and how long it may run.
pub const OUTPUT_MAX: usize = 64 * 1024;
pub const RUN_MAX: Duration = Duration::from_secs(600);

/// Takes the card away when what asked stops waiting (its session ended, its time ran out).
struct Withdraw {
    engine: std::sync::Weak<Engine>,
    id: Id,
}

impl Drop for Withdraw {
    fn drop(&mut self) {
        if let Some(e) = self.engine.upgrade() {
            let mut st = e.lock();
            e.addon_ask_gone(&mut st, &self.id, PendingOutcome::Withdrawn);
        }
    }
}

impl Engine {
    pub(crate) async fn addon_run(
        self: &Arc<Self>,
        a: &Addon,
        ctx: &CallCtx,
        project: &str,
        command: &str,
    ) -> Result<Value, String> {
        let (root, level, ask_in) = {
            let st = self.lock();
            let p = st
                .projects
                .values()
                .find(|p| p.id == project || p.name == project)
                .ok_or_else(|| format!("No project {project}."))?;
            let level = st.settings.default_access;
            (std::path::PathBuf::from(&p.path), level, ask_thread_in(&st, &p.id, ctx.thread_id.as_deref()))
        };
        let level = if level == Access::Unknown { Access::Plan } else { level };
        if crate::tools::rank(level) == 0 {
            return Err("Threads in this project work at Plan, where no command runs. Nothing was run.".into());
        }
        // Round 19's join: asked at every level, Full access included (ADDONS.md §11).
        {
            let tid = ask_in.ok_or_else(|| {
                format!("A command needs a thread in {project} to ask her in, and it has none. Nothing was run.")
            })?;
            let (rx, guard) = {
                let mut st = self.lock();
                self.addon_ask(&mut st, a, &tid, command, &root)
            };
            let allowed = rx.await.unwrap_or(false);
            drop(guard);
            if !allowed {
                return Err("She said no. Nothing was run.".into());
            }
        }
        run_command(&root, command).await
    }

    /// The card: in the thread, in her Inbox, a notice on her devices, as an agent's request is.
    fn addon_ask(
        self: &Arc<Self>,
        st: &mut State,
        a: &Addon,
        tid: &str,
        command: &str,
        cwd: &std::path::Path,
    ) -> (tokio::sync::oneshot::Receiver<bool>, Withdraw) {
        let id = new_id("q");
        let name = if a.name.trim().is_empty() { a.id.clone() } else { a.name.trim().to_string() };
        let pending = RequestPending {
            id: id.clone(),
            thread_id: tid.to_string(),
            at: now_ms(),
            tool: RequestTool::Run,
            title: Some(format!("The add-on {name} wants to run a command")),
            command: Some(crate::util::cap_chars(command, 4_000)),
            cwd: Some(cwd.to_string_lossy().to_string()),
            path: None,
            url: None,
            reason: Some(format!("Asked by the add-on “{name}”, not by an agent. Allow runs it this once.")),
            scopes: vec![Scope::Once],
            plan: None,
            diff: None,
            diff_more: None,
            addon: Some(name.to_string()),
            reach: None,
            computer: None,
            always: None,
        };
        let (tx, rx) = tokio::sync::oneshot::channel();
        if let Some(t) = st.threads.get_mut(tid) {
            t.rec.shell.updated_at = now_ms();
        }
        st.pending_index.insert(id.clone(), tid.to_string());
        // The row names it as an agent's request (`needs::square_in`, at the shell below and at every later one):
        // "Run tests asks to run npm test", her Inbox's Needs you, a notice. An agent's own request keeps the row first.
        st.addon_logic
            .asks
            .insert(id.clone(), AskRt { thread_id: tid.to_string(), pending: pending.clone(), reply: tx, before: None });
        let p = Pending::Request(pending);
        st.emit(Event::Pending(PendingEvent { thread_id: tid.to_string(), pending: p.clone() }));
        st.emit_shell(&self.store, tid, true);
        if st.threads.get(tid).is_some_and(|t| t.rec.shell.attention.pending_id.as_deref() == Some(id.as_str())) {
            self.raise_alert(st, tid, Some(&p));
        }
        (rx, Withdraw { engine: Arc::downgrade(self), id })
    }

    /// The card goes (answered or withdrawn): the thread's row as it was.
    pub(crate) fn addon_ask_gone(&self, st: &mut State, id: &str, outcome: PendingOutcome) -> Option<AskRt> {
        let ask = st.addon_logic.asks.remove(id)?;
        st.pending_index.remove(id);
        let tid = ask.thread_id.clone();
        if let Some(t) = st.threads.get_mut(&tid)
            && t.rec.shell.attention.pending_id.as_deref() == Some(id)
        {
            let now = now_ms();
            t.rec.shell.attention = match ask.before.clone() {
                // A turn that was working when it asked and has ended since: its end was kept as `before` then, so
                // this is a turn still at work, or one gone with no word: nothing to say.
                Some(b) if b.kind == AttentionKind::Working && t.run.is_none() => Attention::none(now),
                Some(b) => b,
                None => Attention::none(now),
            };
        }
        st.emit(Event::PendingGone(PendingGoneEvent { thread_id: tid.clone(), id: id.to_string(), outcome }));
        st.emit_shell(&self.store, &tid, true);
        Some(ask)
    }

    /// `pending.answer` for an add-on's card, or `None` when the id is not one. Allow or Deny only; a level or a
    /// scope beyond this once is refused, never quietly taken.
    pub(crate) fn addon_ask_answer(&self, p: &PendingAnswerParams) -> Option<ApiResult<()>> {
        let mut st = self.lock();
        st.addon_logic.asks.get(&p.id)?;
        if p.access.is_some() {
            return Some(Err(ApiError::bad("an add-on's request is answered with allow or deny, never a level")));
        }
        if matches!(p.scope, Some(Scope::Thread | Scope::Project)) {
            return Some(Err(ApiError::bad("an add-on's request is allowed this once only")));
        }
        let allow = match p.decision {
            Some(Decision::Allow) => true,
            Some(Decision::Deny) => false,
            _ => return Some(Err(ApiError::bad("a request is answered with allow or deny"))),
        };
        let outcome = if allow { PendingOutcome::Allowed } else { PendingOutcome::Denied };
        let ask = self.addon_ask_gone(&mut st, &p.id, outcome)?;
        let _ = ask.reply.send(allow);
        Some(Ok(()))
    }
}

/// The cards an add-on holds in a thread (for `thread.open` and `pending.get`).
pub(crate) fn asks_in(st: &State, tid: &str) -> Vec<Pending> {
    st.addon_logic.asks.values().filter(|a| a.thread_id == tid).map(|a| Pending::Request(a.pending.clone())).collect()
}

/// The thread to ask in: the one the call is about, if it is in the project; else the project's newest.
fn ask_thread_in(st: &State, pid: &str, about: Option<&str>) -> Option<Id> {
    let local =
        |id: &str| crate::tools::local_thread(st, id).ok().filter(|t| t.rec.shell.project_id.as_deref() == Some(pid));
    if let Some(t) = about.and_then(local) {
        return Some(t.rec.shell.id.clone());
    }
    st.threads.keys().filter_map(|id| local(id)).max_by_key(|t| t.rec.shell.updated_at).map(|t| t.rec.shell.id.clone())
}

/// What `cmd` is given after its name on Windows: the command as she wrote it, whole. `/S` strips only the outer quotes
/// put here, so the command's own quotes are kept as written (round 19 addfix: `.arg(command)` quoted it once more and
/// `cmd /c echo ok` printed `ok"` on her PC).
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn cmd_line(command: &str) -> String {
    format!("/S /C \"{command}\"")
}

/// The shell a command runs in: `cmd` on Windows, given [`cmd_line`] as it is (no quoting of Rust's), else `sh -c`.
fn shell(command: &str) -> tokio::process::Command {
    #[cfg(windows)]
    {
        let mut c = crate::proc::command(std::path::Path::new("cmd"));
        c.raw_arg(cmd_line(command));
        c
    }
    #[cfg(not(windows))]
    {
        let mut c = tokio::process::Command::new("sh");
        c.arg("-c").arg(command);
        c
    }
}

/// Runs it in the project's folder with a plain environment (§1.5: no agent's values, no sign-ins), its output
/// capped, ended after [`RUN_MAX`].
async fn run_command(root: &std::path::Path, command: &str) -> Result<Value, String> {
    let mut c = shell(command);
    c.current_dir(root)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    for k in [
        "PATH",
        "HOME",
        "USER",
        "LOGNAME",
        "LANG",
        "LC_ALL",
        "TMPDIR",
        "TEMP",
        "TMP",
        "SystemRoot",
        "SystemDrive",
        "USERPROFILE",
        "ComSpec",
        "PATHEXT",
        "WINDIR",
    ] {
        if let Some(v) = std::env::var_os(k) {
            c.env(k, v);
        }
    }
    let mut child = c.spawn().map_err(|e| format!("It couldn't start: {e}"))?;
    let mut out = child.stdout.take();
    let mut err = child.stderr.take();
    let read = async {
        let mut a = Vec::new();
        let mut b = Vec::new();
        let ra = async {
            if let Some(o) = out.as_mut() {
                let _ = o.take(OUTPUT_MAX as u64 * 2).read_to_end(&mut a).await;
            }
        };
        let rb = async {
            if let Some(o) = err.as_mut() {
                let _ = o.take(OUTPUT_MAX as u64).read_to_end(&mut b).await;
            }
        };
        tokio::join!(ra, rb);
        let status = child.wait().await;
        (a, b, status)
    };
    let (a, b, status) =
        tokio::time::timeout(RUN_MAX, read).await.map_err(|_| "It ran past 10 minutes and was ended.".to_string())?;
    let mut text = String::from_utf8_lossy(&a).to_string();
    if !b.is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&String::from_utf8_lossy(&b));
    }
    let output = crate::util::cap_chars(&text, OUTPUT_MAX);
    let code = status.ok().and_then(|s| s.code());
    Ok(json!({"exitCode": code, "output": output}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_gets_the_command_whole_inside_one_pair_of_quotes_cmd_strips() {
        assert_eq!(cmd_line("echo ok"), "/S /C \"echo ok\"");
        assert_eq!(cmd_line("cmd /c echo ok"), "/S /C \"cmd /c echo ok\"");
        assert_eq!(cmd_line(r#"npm test -- --grep "a b""#), r#"/S /C "npm test -- --grep "a b"""#);
    }

    /// Her PC's case, run for real by `cmd` (Windows only): no stray quote after the output.
    #[cfg(windows)]
    #[tokio::test]
    async fn on_windows_echo_prints_its_words_and_no_quote() {
        let dir = std::env::temp_dir();
        for (cmd, want) in [("echo ok", "ok"), ("cmd /c echo ok", "ok"), (r#"echo "a b""#, r#""a b""#)] {
            let v = run_command(&dir, cmd).await.unwrap();
            assert_eq!(v["output"].as_str().unwrap().trim_end(), want, "{cmd}");
            assert_eq!(v["exitCode"], serde_json::json!(0));
        }
    }
}
