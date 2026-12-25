//! The tools that only ask her or tell her: `ask_user` (AGENTS-20: a question card for an agent that cannot ask by
//! itself), `request_secret` (THREAD-52, `secret.rs`) and `notify_user`. Every level may use them; they change
//! nothing but what waits for her.

use std::sync::Arc;

use lumen_proto::*;
use serde_json::Value;

use super::{Caller, Fail, Who, arg, bad, note_allowed};
use crate::{
    agents::{QuestionAsk, Questioned, RunSink},
    engine::Engine,
    util::{cap_chars, new_id, now_ms},
};

/// r16-answer: what `ask_user` says when the person has not answered before the agent's own wait would run out.
pub(crate) const STILL_ASKED: &str = "The person hasn't answered yet. The question stays on their screen, and their answer will come to you as their next message. Don't wait for it: carry on with what doesn't depend on it, or end your reply here.";

/// r16-answer: how long `ask_user` waits for her answer: a little inside the time the agent itself waits for one of
/// Lumen's calls (R25-WAKE.md: `tools::call_wait`; Claude Code was thought to wait as long as a call takes, and cut
/// it at a minute).
pub(crate) fn ask_wait(agent_id: &str) -> std::time::Duration {
    super::call_wait(agent_id)
}

/// r17-ask: `ask_user`'s question and choices, read from the shapes models write. OpenCode's GLM asked "Pick one: …"
/// with its options under `options`, each a `label` (the shape of OpenCode's and Claude Code's own question tools), and
/// Lumen read only `choices` of `title`s, so the card came with none. Read here: `choices` or `options`, as an array or
/// as an array written into a string; each a string, or an object named by `title`, `label`, `text`, `name` or `value`,
/// with `detail` or `description`. A `questions` list (those tools' shape) gives its first question.
pub(crate) fn read_ask(args: &Value) -> Option<(String, Vec<Choice>)> {
    let first = args.get("questions").and_then(Value::as_array).and_then(|q| q.first());
    let from = |k: &str| args.get(k).filter(|v| !v.is_null()).or_else(|| first.and_then(|f| f.get(k)));
    let question = ["question", "prompt", "text"]
        .iter()
        .find_map(|k| from(k).and_then(Value::as_str).map(str::trim).filter(|q| !q.is_empty()))?
        .to_string();
    let list = ["choices", "options"].iter().find_map(|k| {
        let v = from(k)?;
        match v {
            Value::Array(a) => Some(a.clone()),
            Value::String(s) => serde_json::from_str::<Vec<Value>>(s).ok(),
            _ => None,
        }
    });
    fn pick<'a>(c: &'a Value, keys: &[&str]) -> Option<&'a str> {
        keys.iter().find_map(|k| c.get(*k).and_then(Value::as_str)).map(str::trim)
    }
    let choices = list
        .unwrap_or_default()
        .iter()
        .filter_map(|c| {
            let title = c.as_str().map(str::trim).or_else(|| pick(c, &["title", "label", "text", "name", "value"]))?;
            (!title.is_empty()).then(|| Choice {
                id: String::new(),
                title: cap_chars(title, 200),
                detail: pick(c, &["detail", "description"]).filter(|d| !d.is_empty()).map(|d| cap_chars(d, 300)),
            })
        })
        .take(9)
        .enumerate()
        .map(|(i, mut c)| {
            c.id = format!("c{}", i + 1);
            c
        })
        .collect();
    Some((question, choices))
}

impl Engine {
    pub(super) async fn tool_ask(self: &Arc<Self>, caller: &Caller, name: &str, args: &Value) -> Result<String, Fail> {
        match name {
            "ask_user" => {
                let Who::Thread { .. } = caller.who else {
                    return Err(Fail::Failed("Lumen has no tool ask_user.".into()));
                };
                // r17-ask: the question and its choices in whichever shape the model wrote them (`read_ask`).
                let (question, choices) = read_ask(args).ok_or_else(|| bad("question"))?;
                let allow_text = args.get("allowText").and_then(Value::as_bool).unwrap_or(true) || choices.is_empty();
                // r17-ask: what the question says of itself, at the top or in a `questions` list's first.
                let first = args.get("questions").and_then(Value::as_array).and_then(|q| q.first()).unwrap_or(&Value::Null);
                let flag = |k: &str| args.get(k).or_else(|| first.get(k)).and_then(Value::as_bool);
                let multi = ["multi", "multiple", "multiSelect"].iter().any(|k| flag(k) == Some(true)) && !choices.is_empty();
                let header = arg(args, "header").or_else(|| first.get("header").and_then(Value::as_str).map(str::to_string));
                let sink = RunSink::new(self.clone(), &caller.run_tid, caller.run);
                let wrote = self.lock().tools.wrote_seq(&caller.run_tid);
                // r16-answer: answered before the agent's own wait for the call runs out. Past it the question stays on
                // her screen, nothing listens here any more, and her answer goes to the agent as her next message.
                // R25-WAKE.md: so too when she writes to the thread meanwhile: her message goes in at once.
                let asked = tokio::time::timeout(ask_wait(&caller.agent_id), sink
                    .question(QuestionAsk {
                        text: cap_chars(&question, 1_000),
                        choices,
                        allow_text,
                        multi,
                        header: header.map(|h| cap_chars(&h, 24)),
                        more: vec![],
                    }));
                let asked = tokio::select! {
                    a = asked => a,
                    _ = self.until_she_writes(&caller.run_tid, wrote) => {
                        return Ok(format!(
                            "{} The question stays on their screen; if their message doesn't answer it, their answer comes to you as a later message.",
                            super::SHE_WROTE
                        ));
                    }
                };
                let Ok(asked) = asked else {
                    return Ok(STILL_ASKED.into());
                };
                match asked {
                    Questioned::Answered { answers, choice_title, text, .. } => {
                        let words = answers.first().map(|a| a.words()).filter(|w| !w.is_empty()).unwrap_or_else(|| {
                            [choice_title, text].into_iter().flatten().collect::<Vec<_>>().join(": ")
                        });
                        Ok(format!("The person answered: {words}"))
                    }
                    Questioned::Skipped => Ok("The user chose not to answer. Continue with your best judgment.".into()),
                    Questioned::Withdrawn => {
                        Err(Fail::Failed("The question was withdrawn (the turn ended or was stopped).".into()))
                    }
                }
            }
            "request_secret" => {
                let Who::Thread { .. } = caller.who else {
                    return Err(Fail::Failed("A bot asks for a secret in its own chat.".into()));
                };
                let ask = crate::secret::read_ask(args).map_err(|w| Fail::Refused(ToolRefusal::Bad, w))?;
                let sink = RunSink::new(self.clone(), &caller.run_tid, caller.run);
                let (text, failed) = crate::secret::request(&sink, &caller.cwd, ask).await;
                if failed { Err(Fail::Failed(text)) } else { Ok(text) }
            }
            "notify_user" => {
                let text = arg(args, "text").ok_or_else(|| bad("text"))?;
                let mut st = self.lock();
                note_allowed(&mut st, &caller.run_tid)?;
                // A thread's note is about that thread; a bot's about its conversation, in its name.
                let (tid, bot) = match &caller.who {
                    Who::Thread { tid } => (tid.clone(), None),
                    Who::Bot { id, name } => (caller.run_tid.clone(), Some((id.clone(), name.clone()))),
                };
                let Some(t) = st.threads.get(&tid) else { return Err(Fail::Failed("This run has ended.".into())) };
                let shell = &t.rec.shell;
                let alert = Alert {
                    id: new_id("al"),
                    thread_id: tid.clone(),
                    kind: AlertKind::Note,
                    at: now_ms(),
                    title: shell.title.clone(),
                    agent_id: shell.agent_id.clone(),
                    project_id: shell.project_id.clone(),
                    pending_id: None,
                    tool: None,
                    command: None,
                    cwd: None,
                    path: None,
                    url: None,
                    detail: Some(cap_chars(&crate::agents::one_line(&text), 300)),
                    exit_code: None,
                    files: None,
                    bot_id: bot.as_ref().map(|b| b.0.clone()),
                    bot_name: bot.map(|b| b.1),
                    pct: None,
                    addon: None,
                };
                let paused = self.alerts.lock().unwrap_or_else(|p| p.into_inner()).paused;
                if paused {
                    return Ok("The person has paused notices, so it was not shown now. Say it in your reply.".into());
                }
                st.push_alert(&alert);
                st.emit(Event::Alert(AlertEvent { alert }));
                Ok("Sent to the person's devices.".into())
            }
            _ => Err(Fail::Failed(format!("Lumen has no tool {name}."))),
        }
    }
}
