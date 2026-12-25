//! A thread's smaller parts (PROTOCOL-2.md, step 1): its entries in pages, export as Markdown, search across
//! threads, saved prompts, files for an `@` mention and what "/" offers.

use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
};

use lumen_proto::*;
use serde_json::Value;

use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    git,
    util::{cap_chars, new_id},
};

/// The most saved prompts, and the longest name and text one may have.
pub const PROMPTS_CAP: usize = 500;
const PROMPT_NAME: usize = 200;
const PROMPT_TEXT: usize = 64 * 1024;
/// The most files a folder's listing for `@` reads before it stops.
pub const FILES_CAP: usize = 50_000;
/// Folders a listing outside git never goes into.
const SKIP: &[&str] = &["node_modules", "build", "dist", "target", "DerivedData", "Pods", "__pycache__", "venv"];

/// What "/" offers from Lumen itself, in every thread: each is a method the UI calls (PROTOCOL-2.md, "Slash
/// commands"). Agents' own commands come after them.
pub const LUMEN_COMMANDS: &[&str] =
    &["fork", "undo", "retry", "export", "worktree", "merge", "discard", "commit", "pr", "remember"];

fn internal(e: impl std::fmt::Display) -> ApiError {
    ApiError::new(ErrorCode::Internal, e.to_string())
}

// A compact read is a projection of the page, never a change to the saved
// entry. Preserve positions, live output, failure context and all message text.
pub(crate) fn compact_entry(entry: &mut Entry) {
    let Entry::Agent(a) = entry else { return };
    if a.state == AgentEntryState::Working { return; }
    for step in &mut a.steps {
        if step.state != StepState::Ok { continue; }
        match step.kind {
            StepKind::Run if !step.background && step.output.as_ref().is_some_and(|o| !o.is_empty()) => {
                step.output = None;
            }
            StepKind::Think if step.answer.as_ref().is_some_and(|t| t.len() > 256) => {
                let text = step.answer.take().unwrap();
                if step.detail.as_ref().is_none_or(|d| d.trim().is_empty()) {
                    step.detail = Some(cap_chars(&text, 160));
                }
            }
            _ => continue,
        }
        step.detail_entry = Some(a.id.clone());
    }
}

impl Engine {
    pub(crate) async fn thread_step(&self, p: ThreadStepParams) -> ApiResult<Step> {
        self.lock().thread(&p.id)?;
        let Some(Entry::Agent(a)) = self.store.entry(&p.id, &p.entry_id).await.map_err(internal)? else {
            return Err(ApiError::not_found("no such reply"));
        };
        a.steps.into_iter().find(|s| s.id == p.step_id).ok_or_else(|| ApiError::not_found("no such step"))
    }

    pub(crate) async fn thread_entries(&self, p: ThreadEntriesParams, compact: bool) -> ApiResult<ThreadEntriesReply> {
        if p.limit == 0 || p.limit > ENTRIES_LIMIT {
            return Err(ApiError::bad("limit is 1 to 500"));
        }
        let live = {
            let mut st = self.lock();
            let t = st.thread(&p.id)?;
            t.run.as_ref().map(|r| r.entry.clone())
        };
        let (mut entries, more) = self
            .store
            .history_before(&p.id, &p.before, p.limit, compact)
            .await
            .map_err(internal)?
            .ok_or_else(|| ApiError::not_found("no such entry"))?;
        if let Some(live) = live
            && let Some(slot) = entries.iter_mut().find(|e| e.id() == Some(live.id.as_str()))
        {
            *slot = Entry::Agent(live);
        }
        Ok(ThreadEntriesReply { entries, more })
    }

    // -----------------------------------------------------------------------------------------
    // Export

    pub(crate) async fn thread_export(&self, p: IdParams) -> ApiResult<ThreadExportReply> {
        let (shell, below, live, agents) = {
            let mut st = self.lock();
            let t = st.thread(&p.id)?;
            let live = t.run.as_ref().map(|r| r.entry.clone());
            let s = (t.rec.shell.clone(), t.rec.next_ord, live);
            (s.0, s.1, s.2, st.agents.clone())
        };
        let mut entries = self.store.entries(&p.id, below).await.map_err(internal)?;
        if let Some(live) = live
            && let Some(slot) = entries.iter_mut().find(|e| e.id() == Some(live.id.as_str()))
        {
            *slot = Entry::Agent(live);
        }
        let agent_name =
            |id: &str| agents.iter().find(|a| a.id == id).map(|a| a.name.clone()).unwrap_or(id.to_string());
        Ok(ThreadExportReply {
            markdown: export_markdown(&shell, &entries, &agent_name),
            filename: export_filename(&shell.title),
        })
    }

    // -----------------------------------------------------------------------------------------
    // Search

    pub(crate) async fn search(&self, p: SearchParams) -> ApiResult<SearchReply> {
        if p.limit == 0 || p.limit > SEARCH_LIMIT {
            return Err(ApiError::bad("limit is 1 to 50"));
        }
        let words: Vec<String> = p.query.split_whitespace().map(str::to_lowercase).collect();
        if words.is_empty() {
            return Ok(SearchReply { hits: vec![], away: vec![] });
        }
        let limit = p.limit as usize;
        // Titles first: every word in the title, the most recent first.
        let (mut hits, titles) = {
            let st = self.lock();
            let mut by_title: Vec<&ThreadShell> = st
                .threads
                .values()
                .map(|t| &t.rec.shell)
                .filter(|s| !st.bots.is_bot_thread(&s.id) && s.side_of.is_none())
                .filter(|s| {
                    let t = s.title.to_lowercase();
                    words.iter().all(|w| t.contains(w.as_str()))
                })
                .collect();
            by_title.sort_by_key(|s| std::cmp::Reverse(s.updated_at));
            let hits: Vec<SearchHit> = by_title
                .into_iter()
                .take(limit)
                .map(|s| SearchHit {
                    thread_id: s.id.clone(),
                    entry_id: None,
                    title: s.title.clone(),
                    snippet: s.title.clone(),
                    at: s.updated_at,
                    said_by: None,
                    agent_id: None,
                })
                .collect();
            let titles: std::collections::HashMap<Id, String> = st
                .threads
                .values()
                .filter(|t| !st.bots.is_bot_thread(&t.rec.shell.id) && t.rec.shell.side_of.is_none())
                .map(|t| (t.rec.shell.id.clone(), t.rec.shell.title.clone()))
                .collect();
            (hits, titles)
        };
        if hits.len() < limit {
            // Then what was said, by rank. Each word is a prefix, quoted, so nothing in it is read as a query.
            let query = words.iter().map(|w| format!("\"{}\"*", w.replace('"', "\"\""))).collect::<Vec<_>>().join(" ");
            let found = self.store.search(query, (limit - hits.len()) as u32 * 2).await.unwrap_or_default();
            for f in found {
                if hits.len() >= limit {
                    break;
                }
                let Some(title) = titles.get(&f.thread_id) else { continue };
                let said_by = match f.kind.as_deref() {
                    Some("user") => Some(SaidBy::User),
                    Some("agent") => Some(SaidBy::Agent),
                    _ => None,
                };
                hits.push(SearchHit {
                    thread_id: f.thread_id,
                    entry_id: Some(f.entry_id),
                    title: title.clone(),
                    snippet: one_line_snippet(&f.snippet),
                    at: f.at,
                    agent_id: if said_by == Some(SaidBy::Agent) { f.agent_id } else { None },
                    said_by,
                });
            }
        }
        Ok(SearchReply { hits, away: vec![] })
    }

    // -----------------------------------------------------------------------------------------
    // Saved prompts

    pub(crate) fn prompts_list(&self) -> PromptsReply {
        PromptsReply { prompts: self.lock().sorted_prompts() }
    }

    pub(crate) fn prompts_put(&self, p: PromptsPutParams) -> ApiResult<PromptReply> {
        let name = p.name.trim().to_string();
        if name.is_empty() || p.text.trim().is_empty() {
            return Err(ApiError::bad("a prompt needs a name and a text"));
        }
        if name.chars().count() > PROMPT_NAME || p.text.len() > PROMPT_TEXT {
            return Err(ApiError::bad("the name is at most 200 characters and the text 64 KB"));
        }
        let mut st = self.lock();
        let prompt = match &p.id {
            Some(id) => {
                let existing =
                    st.prompts.iter_mut().find(|x| &x.id == id).ok_or_else(|| ApiError::not_found("no such prompt"))?;
                existing.name = name;
                existing.text = p.text;
                if let Some(o) = p.order {
                    existing.order = o;
                }
                if let Some(favorite) = p.favorite {
                    existing.favorite = favorite;
                }
                existing.clone()
            }
            None => {
                if st.prompts.len() >= PROMPTS_CAP {
                    return Err(ApiError::conflict("there are 500 saved prompts already"));
                }
                let order = p.order.unwrap_or_else(|| st.prompts.iter().map(|x| x.order + 1).max().unwrap_or(0));
                let prompt = SavedPrompt { id: new_id("sp"), name, text: p.text, order, favorite: p.favorite.unwrap_or(false) };
                st.prompts.push(prompt.clone());
                prompt
            }
        };
        self.store.put_prompt(&prompt);
        let prompts = st.sorted_prompts();
        st.emit(Event::Prompts(PromptsEvent { prompts }));
        Ok(PromptReply { prompt })
    }

    pub(crate) fn prompts_remove(&self, p: IdParams) -> ApiResult<Value> {
        let mut st = self.lock();
        let before = st.prompts.len();
        st.prompts.retain(|x| x.id != p.id);
        if st.prompts.len() == before {
            return Err(ApiError::not_found("no such prompt"));
        }
        self.store.delete_prompt(&p.id);
        let prompts = st.sorted_prompts();
        st.emit(Event::Prompts(PromptsEvent { prompts }));
        Ok(serde_json::json!({}))
    }

    // -----------------------------------------------------------------------------------------
    // Files for `@`

    pub(crate) async fn files_search(&self, p: FilesSearchParams) -> ApiResult<FilesSearchReply> {
        if p.limit == 0 || p.limit > SEARCH_LIMIT {
            return Err(ApiError::bad("limit is 1 to 50"));
        }
        let folder = {
            let st = self.lock();
            match (&p.thread_id, &p.project_id) {
                (Some(t), _) => {
                    if !st.threads.contains_key(t) {
                        return Err(ApiError::not_found("no such thread"));
                    }
                    self.thread_folder(&st, t)
                }
                (None, Some(pid)) => {
                    PathBuf::from(&st.projects.get(pid).ok_or_else(|| ApiError::not_found("no such project"))?.path)
                }
                (None, None) => return Err(ApiError::bad("a thread or a project")),
            }
        };
        let files = list_files(&folder).await;
        Ok(FilesSearchReply { paths: rank_files(files, &p.query, p.limit as usize) })
    }

    // -----------------------------------------------------------------------------------------
    // Slash commands

    /// An agent's own commands, as it reported them: kept, and sent to every open thread of that agent.
    pub(crate) fn set_agent_commands(&self, st: &mut State, agent: &str, mut commands: Vec<SlashCommand>) {
        commands.retain(|c| !c.name.is_empty());
        commands.truncate(500);
        if st.agent_commands.get(agent) == Some(&commands) {
            return;
        }
        self.store.put_meta_owned(format!("commands:{agent}"), serde_json::to_string(&commands).unwrap_or_default());
        st.agent_commands.insert(agent.to_string(), commands);
        let open: Vec<Id> = st
            .threads
            .values()
            .filter(|t| t.rec.shell.agent_id == agent && st.is_open_anywhere(&t.rec.shell.id))
            .map(|t| t.rec.shell.id.clone())
            .collect();
        for tid in open {
            let commands = st.commands_for(agent);
            st.emit(Event::Commands(CommandsEvent { thread_id: tid, commands }));
        }
    }
}

impl State {
    pub(crate) fn sorted_prompts(&self) -> Vec<SavedPrompt> {
        let mut v = self.prompts.clone();
        v.sort_by(|a, b| (!a.favorite, a.order, &a.name).cmp(&(!b.favorite, b.order, &b.name)));
        v
    }

    /// What "/" offers in a thread of this agent: Lumen's, then the agent's own.
    pub(crate) fn commands_for(&self, agent: &str) -> Vec<SlashCommand> {
        let mut out: Vec<SlashCommand> = LUMEN_COMMANDS
            .iter()
            .map(|n| SlashCommand { name: n.to_string(), description: None, source: CommandSource::Lumen })
            .collect();
        if let Some(own) = self.agent_commands.get(agent) {
            out.extend(own.iter().filter(|c| !LUMEN_COMMANDS.contains(&c.name.as_str())).cloned());
        }
        out
    }
}

/// A search snippet on one line.
fn one_line_snippet(s: &str) -> String {
    cap_chars(&s.split_whitespace().collect::<Vec<_>>().join(" "), 300)
}

// ---------------------------------------------------------------------------------------------
// Export

/// The thread as Markdown, as Lumen exports it: `# <title>`, a line in italics with the agent, model and date,
/// prompts as quotes, replies as written, each step as a line, failures as `> ⚠️ …`, and how long each reply took.
pub fn export_markdown(shell: &ThreadShell, entries: &[Entry], agent_name: &dyn Fn(&str) -> String) -> String {
    let mut s = String::new();
    let title = if shell.title.trim().is_empty() { "Untitled thread" } else { shell.title.trim() };
    let _ = writeln!(s, "# {title}\n");
    let mut line = vec![agent_name(&shell.agent_id)];
    if let Some(m) = &shell.model {
        line.push(m.clone());
    }
    line.push(date(shell.created_at));
    let _ = writeln!(s, "_{}_\n", line.join(" · "));
    for e in entries {
        match e {
            Entry::User(u) => {
                for l in u.text.lines() {
                    let _ = writeln!(s, "> {l}");
                }
                for a in u.attachments.iter().flatten() {
                    let _ = writeln!(s, "> 📎 {}", a.name);
                }
                s.push('\n');
            }
            Entry::Agent(a) => {
                for step in &a.steps {
                    if let Some(l) = step_line(step) {
                        let _ = writeln!(s, "- `{}`", l.replace('`', "'"));
                    }
                }
                if !a.steps.is_empty() {
                    s.push('\n');
                }
                if !a.text.trim().is_empty() {
                    let _ = writeln!(s, "{}\n", a.text.trim_end());
                }
                if let Some(f) = &a.failure {
                    let _ = writeln!(s, "> ⚠️ {}\n", f.message.lines().next().unwrap_or(""));
                }
                if let Some(ms) = a.worked_ms {
                    let _ = writeln!(s, "_Worked {}_\n", duration(ms));
                }
            }
            _ => {}
        }
    }
    s.trim_end().to_string() + "\n"
}

fn step_line(step: &Step) -> Option<String> {
    let path = step.path.clone().unwrap_or_default();
    Some(match step.kind {
        StepKind::Run => format!("Ran {}", step.command.as_deref().unwrap_or("a command")),
        StepKind::Read => format!("Read {path}"),
        StepKind::Edit => format!("Edited {path}"),
        StepKind::Write => format!("Wrote {path}"),
        StepKind::Search => format!("Searched {}", step.detail.as_deref().unwrap_or("")),
        StepKind::Fetch => format!("Fetched {}", step.detail.as_deref().unwrap_or("")),
        StepKind::Tool => format!("Used {}", step.title.as_deref().unwrap_or("a tool")),
        StepKind::Agent => format!("Asked {}", step.title.as_deref().unwrap_or("a sub-agent")),
        StepKind::Think | StepKind::Unknown => return None,
    })
}

/// `12s`, `3m 4s`, `1h 2m`.
fn duration(ms: i64) -> String {
    let s = (ms / 1000).max(0);
    if s < 60 {
        format!("{s}s")
    } else if s < 3600 {
        format!("{}m {}s", s / 60, s % 60)
    } else {
        format!("{}h {}m", s / 3600, (s % 3600) / 60)
    }
}

/// A Unix time in milliseconds as `2026-11-23` (UTC).
pub fn date(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02}", if m <= 2 { y + 1 } else { y }, m, d)
}

/// The title with only letters, digits, spaces, `-` and `_`, at most 60 characters, or `thread`, then `.md`.
pub fn export_filename(title: &str) -> String {
    let kept: String = title.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).collect();
    let kept = cap_chars(kept.split_whitespace().collect::<Vec<_>>().join(" ").trim(), 60).trim().to_string();
    format!("{}.md", if kept.is_empty() { "thread" } else { &kept })
}

// ---------------------------------------------------------------------------------------------
// Files for `@`

/// A folder's files, relative with `/`: in a repository its tracked and untracked files without what git ignores;
/// elsewhere the folder without hidden files and build folders, never following a link out of it. At most
/// [`FILES_CAP`].
pub async fn list_files(folder: &Path) -> Vec<String> {
    if let Some(mut files) = git::list_files(folder).await {
        files.truncate(FILES_CAP);
        return files;
    }
    let folder = folder.to_path_buf();
    tokio::task::spawn_blocking(move || walk(&folder)).await.unwrap_or_default()
}

fn walk(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, rel)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut items: Vec<_> = rd.filter_map(|e| e.ok()).collect();
        items.sort_by_key(|e| e.file_name());
        for e in items {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            // file_type does not follow links: a link is neither a folder to go into nor listed.
            let Ok(ft) = e.file_type() else { continue };
            let path = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            if ft.is_dir() {
                if !SKIP.contains(&name.as_str()) {
                    stack.push((e.path(), path));
                }
            } else if ft.is_file() {
                out.push(path);
                if out.len() >= FILES_CAP {
                    return out;
                }
            }
        }
    }
    out
}

/// The paths that match `query` (any case), best first: the file's name exactly, then starting with it, then
/// containing it, then the path containing it, then its letters in order; shorter paths first within each.
pub fn rank_files(files: Vec<String>, query: &str, limit: usize) -> Vec<String> {
    let q = query.trim().to_lowercase();
    let mut scored: Vec<(u8, usize, String)> = files
        .into_iter()
        .filter_map(|p| {
            if q.is_empty() {
                return Some((0, p.matches('/').count(), p));
            }
            let lower = p.to_lowercase();
            let name = lower.rsplit('/').next().unwrap_or(&lower);
            let score = if name == q {
                0
            } else if name.starts_with(&q) {
                1
            } else if name.contains(&q) {
                2
            } else if lower.contains(&q) {
                3
            } else if in_order(&lower, &q) {
                4
            } else {
                return None;
            };
            Some((score, p.len(), p))
        })
        .collect();
    scored.sort();
    scored.into_iter().take(limit).map(|(_, _, p)| p).collect()
}

fn in_order(hay: &str, needle: &str) -> bool {
    let mut it = hay.chars();
    needle.chars().filter(|c| !c.is_whitespace()).all(|c| it.any(|h| h == c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_names() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(1_795_000_000_000), "2026-11-18");
        assert_eq!(export_filename("Fix: the *flaky* upload/test!"), "Fix the flaky uploadtest.md");
        assert_eq!(export_filename("???"), "thread.md");
        assert_eq!(duration(12_400), "12s");
        assert_eq!(duration(184_000), "3m 4s");
    }

    #[test]
    fn files_rank_best_first() {
        let files = vec![
            "docs/uploads.md".to_string(),
            "src/upload.ts".to_string(),
            "src/deep/nested/upload.ts".to_string(),
            "src/upload.test.ts".to_string(),
            "README.md".to_string(),
            "src/u_p_l.rs".to_string(),
        ];
        let r = rank_files(files.clone(), "upload.ts", 10);
        // The name itself first, then the letters in order elsewhere.
        assert_eq!(r, vec!["src/upload.ts", "src/deep/nested/upload.ts", "src/upload.test.ts"]);
        let r = rank_files(files.clone(), "UPL", 10);
        assert_eq!(r[0], "src/upload.ts");
        assert!(r.contains(&"src/u_p_l.rs".to_string()));
        assert!(!r.contains(&"README.md".to_string()));
        assert_eq!(rank_files(files, "", 2).len(), 2);
    }
}
