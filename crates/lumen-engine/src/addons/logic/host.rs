//! ADDONS.md §6's host calls, judged against the add-on's grants as they are at the moment of each call (a grant
//! revoked counts at once), and against what started the call (§1.5: it never sees what isn't granted).
//!
//! There is no host call that answers a request, changes an access level, adds a rule or skips a question (§1.4):
//! any name not below is refused.

use std::{
    path::{Component, Path, PathBuf},
    sync::{Arc, Weak},
};

use lumen_proto::*;
use serde_json::{Value, json};

use super::{
    CallCtx, Purpose,
    sandbox::{Host, HostFuture},
    store::{Addon, Permissions},
};
use crate::{engine::Engine, util::now_ms};

/// The most text `files.read` gives and `files.write` takes; the most names `files.list` gives.
pub const FILE_MAX: usize = 1024 * 1024;
pub const LIST_MAX: usize = 2_000;
/// Notifications an add-on may show her in an hour.
pub const NOTES_PER_HOUR: usize = 30;

pub(crate) struct EngineHost {
    pub engine: Weak<Engine>,
    pub addon: Addon,
    pub ctxs: Vec<CallCtx>,
}

impl Host for EngineHost {
    fn call(&self, call: usize, name: String, args: Value) -> HostFuture {
        let engine = self.engine.clone();
        let addon = self.addon.clone();
        let ctx = self.ctxs.get(call).cloned().unwrap_or(CallCtx {
            purpose: Purpose::Hook,
            thread_id: None,
            project_id: None,
        });
        Box::pin(async move {
            let e = engine.upgrade().ok_or("Lumen is closing.")?;
            e.addon_host(&addon, &ctx, &name, args).await
        })
    }
}

/// The calls that change something: never made for an agent's tool call at Plan (TOOLS.md, "Plan changes nothing").
fn changes(name: &str) -> bool {
    matches!(name, "post" | "files.write" | "run" | "notify")
}

fn refused(what: &str) -> String {
    format!(
        "This add-on hasn't been granted {what}. Nothing was done. She can grant it on its page in Settings → Add-ons."
    )
}

impl Engine {
    pub(crate) async fn addon_host(
        self: &Arc<Self>,
        a: &Addon,
        ctx: &CallCtx,
        name: &str,
        args: Value,
    ) -> Result<Value, String> {
        let Some((store, core)) = self.addon_store() else { return Err("Add-ons aren't ready.".into()) };
        let g: Permissions = store.granted(&a.id);
        if let Purpose::Tool { level, .. } = &ctx.purpose
            && changes(name)
            && crate::tools::rank(*level) == 0
        {
            return Err(
                "The agent that called this tool works at Plan, which changes nothing. Nothing was done.".into()
            );
        }
        let s = |k: &str| args.get(k).and_then(Value::as_str).map(str::to_string);
        match name {
            "log" => {
                let line = s("text").unwrap_or_default();
                self.lock().addon_logic.log(&a.id, &line);
                Ok(Value::Null)
            }
            "say" => {
                let part = s("partId").unwrap_or_default();
                if a.part(&part).is_none() {
                    return Err(format!("It has no part {part}."));
                }
                core.emit(
                    "addon.say",
                    json!({"addonId": a.id, "partId": part, "data": args.get("data").cloned().unwrap_or(Value::Null)}),
                );
                Ok(Value::Null)
            }
            "storage.get" | "storage.set" | "storage.delete" | "storage.list" => {
                let op = &name["storage.".len()..];
                core.storage(&a.id, op, s("key"), args.get("value").cloned()).await
            }
            "threads.list" => {
                if !g.reads_threads() {
                    return Err(refused("threads"));
                }
                let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(50).clamp(1, 200) as usize;
                Ok(self.addon_logic_threads(limit, self.addons.project_scope(&a.id)))
            }
            "thread.read" => {
                if !g.reads_threads() {
                    return Err(refused("threads"));
                }
                let tid = s("id").ok_or("thread.read needs a thread's id.")?;
                if self.addons.project_scope(&a.id).is_some_and(|id| self.lock().threads.get(&tid).and_then(|t| t.rec.shell.project_id.as_ref())!=Some(&id)) {
                    return Err(refused("the current project"));
                }
                self.addon_thread_read(&tid).await
            }
            "post" => {
                if !g.writes_threads() {
                    return Err(refused("threads: write"));
                }
                let tid = s("threadId").ok_or("post needs a thread's id.")?;
                let text = s("text").filter(|t| !t.trim().is_empty()).ok_or("post needs some text.")?;
                {
                    let st = self.lock();
                    crate::tools::local_thread(&st, &tid).map_err(|_| "No such thread.".to_string())?;
                }
                core.post(&a.id, &tid, &text).await
            }
            "fetch" => {
                // Lane core's proxy holds §1.2 (the granted hosts, https, the caps, `{{secret:NAME}}`); here only
                // that it was granted the network at all.
                if g.net.is_empty() {
                    return Err(refused("the network"));
                }
                let url = s("url").ok_or("fetch needs an address.")?;
                let init = args.get("init").cloned().unwrap_or(json!({}));
                let req = json!({"url": url, "method": init.get("method").cloned().unwrap_or(json!("GET")),
                    "headers": init.get("headers").cloned().unwrap_or(json!({})), "body": init.get("body").cloned().unwrap_or(Value::Null)});
                let f = core.fetch(&a.id, req).await?;
                Ok(fetched_for_logic(f))
            }
            "files.read" | "files.write" | "files.list" => self.addon_files(a, &g, name, &args).await,
            "run" => {
                if !g.commands {
                    return Err(refused("commands"));
                }
                let project = s("project").ok_or("run needs a project.")?;
                let command = s("command").filter(|c| !c.trim().is_empty()).ok_or("run needs a command.")?;
                if self.addons.project_scope(&a.id).is_some_and(|scope|scope!=project){return Err(refused("the current project"))}
                self.addon_run(a, ctx, &project, &command).await
            }
            "notify" => {
                if !g.notify {
                    return Err(refused("notifications"));
                }
                let title = crate::util::cap_chars(s("title").unwrap_or_default().trim(), 80);
                let body = crate::util::cap_chars(s("body").unwrap_or_default().trim(), 300);
                if title.is_empty() {
                    return Err("notify needs a title.".into());
                }
                {
                    let mut st = self.lock();
                    let now = now_ms();
                    let v = st.addon_logic.notes.entry(a.id.clone()).or_default();
                    v.retain(|t| now - *t < 3_600_000);
                    if v.len() >= NOTES_PER_HOUR {
                        return Err(format!(
                            "It has shown {NOTES_PER_HOUR} notifications in the last hour. Nothing was shown."
                        ));
                    }
                    v.push_back(now);
                }
                let thread_id = s("threadId");
                let actions: Vec<Value> = args
                    .get("actions")
                    .and_then(Value::as_array)
                    .map(|v| {
                        v.iter()
                            .filter_map(|x| {
                                let pid = x.get("partId").and_then(Value::as_str)?;
                                let part = a.part(pid).filter(|p| p.kind == "notify-action")?;
                                Some(json!({"partId": pid, "title": x.get("title").and_then(Value::as_str).or(part.title.as_deref()).unwrap_or(pid)}))
                            })
                            .take(3)
                            .collect()
                    })
                    .unwrap_or_default();
                core.emit(
                    "addon.notify",
                    json!({"addonId": a.id, "title": title, "body": body, "threadId": thread_id, "actions": actions}),
                );
                Ok(Value::Null)
            }
            other => Err(format!("Lumen has no host call {other}. Nothing was done.")),
        }
    }

    /// Her threads on this computer, newest first: never a bot's conversation or a side chat.
    fn addon_logic_threads(&self, limit: usize, scope: Option<String>) -> Value {
        let st = self.lock();
        let mut v: Vec<&ThreadShell> = st
            .threads
            .iter()
            .filter(|(id, t)| (scope.is_none() || scope == t.rec.shell.project_id) && !st.bots.is_bot_thread(id) && t.rec.shell.side_of.is_none())
            .map(|(_, t)| &t.rec.shell)
            .collect();
        v.sort_by_key(|s| std::cmp::Reverse(s.updated_at));
        // Round 19 (addfix): the same item a screen's `addon.threads` gives (run, done, attention, change, names), and
        // `state` as before. Standup read `run`, `done` and `attention`, which were never here, and said "Nothing".
        let list: Vec<Value> = v
            .into_iter()
            .take(limit)
            .map(|s| {
                let mut item = serde_json::to_value(Engine::thread_item(&st, s)).unwrap_or_else(|_| json!({}));
                item["state"] = json!(s.run.as_str());
                item
            })
            .collect();
        Value::Array(list)
    }

    async fn addon_thread_read(&self, tid: &str) -> Result<Value, String> {
        {
            let st = self.lock();
            crate::tools::local_thread(&st, tid).map_err(|_| "No such thread.".to_string())?;
        }
        let (entries, _) = self.store.entries_newest(tid, i64::MAX, 50).await.map_err(|e| e.to_string())?;
        // What it reads is her thread's words: data for the add-on, as it is for an agent's read_thread.
        let entries: Vec<Value> = entries
            .iter()
            .filter_map(|e| match e {
                Entry::User(u) => Some(json!({"id": u.id, "at": u.at, "from": "person", "text": u.text})),
                Entry::Agent(g) => Some(json!({"id": g.id, "at": g.at, "from": "agent", "text": g.text})),
                _ => None,
            })
            .collect();
        Ok(json!({"id": tid, "entries": entries}))
    }

    /// `files.read`, `files.write`, `files.list` (§3.2 `files`): inside a granted project, on a granted path, in a
    /// granted mode, and never through a link out of the project.
    async fn addon_files(&self, a: &Addon, g: &Permissions, name: &str, args: &Value) -> Result<Value, String> {
        let project = args.get("project").and_then(Value::as_str).ok_or("It needs a project.")?;
        let (pid, pname, root) = {
            let st = self.lock();
            let p = st
                .projects
                .values()
                .find(|p| p.id == project || p.name == project)
                .ok_or_else(|| format!("No project {project}."))?;
            (p.id.clone(), p.name.clone(), PathBuf::from(&p.path))
        };
        let write = name == "files.write";
        let granted = |rel: &str| {
            g.files.iter().any(|f| {
                (f.project == "*" || f.project == pid || f.project == pname)
                    && (!write || f.mode == "write")
                    && glob_match(&f.path, rel)
            })
        };
        if !g.files.iter().any(|f| f.project == "*" || f.project == pid || f.project == pname) {
            return Err(refused(&format!("files in {pname}")));
        }
        if self.addons.project_scope(&a.id).is_some_and(|scope|scope!=pid){return Err(refused("the current project"))}
        let root = std::fs::canonicalize(&root).map_err(|_| "The project's folder can't be read.".to_string())?;
        if name == "files.list" {
            let pattern = args.get("glob").and_then(Value::as_str).unwrap_or("**");
            let addon = a.id.clone();
            let mut out = Vec::new();
            walk(&root, &root, 0, &mut out);
            let _ = addon;
            let v: Vec<Value> = out
                .into_iter()
                .filter(|r| glob_match(pattern, r) && granted(r))
                .take(LIST_MAX)
                .map(Value::String)
                .collect();
            return Ok(Value::Array(v));
        }
        let rel = args.get("path").and_then(Value::as_str).ok_or("It needs a path.")?;
        let rel = plain_rel(rel).ok_or("A path inside the project, with / and no ..")?;
        if !granted(&rel) {
            return Err(refused(&format!("{} {rel} in {pname}", if write { "writing" } else { "reading" })));
        }
        let path = root.join(&rel);
        // The folder it is in, its links followed, must still be inside the project.
        let parent = path.parent().ok_or("A path inside the project.")?;
        let real_parent = std::fs::canonicalize(parent).map_err(|_| format!("No folder for {rel}."))?;
        if !real_parent.starts_with(&root) {
            return Err("That path leads out of the project. Nothing was done.".into());
        }
        let file = real_parent.join(path.file_name().ok_or("A file's path.")?);
        if let Ok(m) = std::fs::symlink_metadata(&file)
            && m.file_type().is_symlink()
        {
            let real = std::fs::canonicalize(&file).map_err(|_| "That link leads nowhere.".to_string())?;
            if !real.starts_with(&root) {
                return Err("That path leads out of the project. Nothing was done.".into());
            }
        }
        if write {
            let text = args.get("text").and_then(Value::as_str).ok_or("files.write needs text.")?;
            if text.len() > FILE_MAX {
                return Err("At most 1 MiB.".into());
            }
            tokio::fs::write(&file, text).await.map_err(|e| format!("It couldn't be written: {e}"))?;
            Ok(Value::Null)
        } else {
            let meta = tokio::fs::metadata(&file).await.map_err(|_| format!("No file {rel}."))?;
            if meta.len() as usize > FILE_MAX {
                return Err("At most 1 MiB.".into());
            }
            let bytes = tokio::fs::read(&file).await.map_err(|_| format!("No file {rel}."))?;
            String::from_utf8(bytes).map(Value::String).map_err(|_| format!("{rel} isn't text."))
        }
    }
}

/// LANES.md r19 Amendment 2, item 4: `{status, headers, body, base64}`, the body as text where it is UTF-8, else
/// still base64 (`addon.fetch` itself stays base64 on the wire).
pub fn fetched_for_logic(f: super::store::Fetched) -> Value {
    let bytes = crate::util::b64_decode(&f.body);
    match bytes.map(String::from_utf8) {
        Some(Ok(text)) => json!({"status": f.status, "headers": f.headers, "body": text, "base64": false}),
        _ => json!({"status": f.status, "headers": f.headers, "body": f.body, "base64": true}),
    }
}

/// A relative path made of plain parts, with `/`.
pub fn plain_rel(p: &str) -> Option<String> {
    let path = Path::new(p);
    let mut parts = Vec::new();
    for c in path.components() {
        match c {
            Component::Normal(s) => parts.push(s.to_str()?.to_string()),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!parts.is_empty() && !p.contains('\\')).then(|| parts.join("/"))
}

/// A glob over `/`-paths: `**` any depth, `*` within a part, `?` one character.
pub fn glob_match(glob: &str, path: &str) -> bool {
    let mut re = String::from("^");
    let mut it = glob.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '*' if it.peek() == Some(&'*') => {
                it.next();
                if it.peek() == Some(&'/') {
                    it.next();
                    re.push_str("(?:.*/)?");
                } else {
                    re.push_str(".*");
                }
            }
            '*' => re.push_str("[^/]*"),
            '?' => re.push_str("[^/]"),
            c => re.push_str(&regex::escape(&c.to_string())),
        }
    }
    re.push('$');
    regex::Regex::new(&re).is_ok_and(|r| r.is_match(path))
}

fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<String>) {
    if depth > 12 || out.len() >= LIST_MAX * 4 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name == ".git" || name == "node_modules" {
            continue;
        }
        let Ok(ft) = e.file_type() else { continue };
        let p = e.path();
        if ft.is_dir() {
            walk(root, &p, depth + 1, out);
        } else if ft.is_file()
            && let Ok(rel) = p.strip_prefix(root)
        {
            out.push(
                rel.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join("/"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetch_answers_text_or_base64() {
        use crate::addons::logic::store::Fetched;
        let text = Fetched { status: 200, body: crate::util::b64_encode("héllo".as_bytes()), ..Default::default() };
        assert_eq!(fetched_for_logic(text)["body"], json!("héllo"));
        let bin = Fetched { status: 200, body: crate::util::b64_encode(&[0xff, 0xfe, 0x00]), ..Default::default() };
        let v = fetched_for_logic(bin);
        assert_eq!(v["base64"], json!(true));
        assert_eq!(crate::util::b64_decode(v["body"].as_str().unwrap()).unwrap(), vec![0xff, 0xfe, 0x00]);
    }

    #[test]
    fn globs_and_paths() {
        assert!(glob_match("logs/**", "logs/a/b.txt"));
        assert!(glob_match("logs/**", "logs/a.txt"));
        assert!(!glob_match("logs/**", "src/a.txt"));
        assert!(glob_match("**/*.md", "README.md"));
        assert!(glob_match("**/*.md", "docs/a/b.md"));
        assert!(!glob_match("*.md", "docs/b.md"));
        assert!(glob_match("文書/?.md", "文書/🌳.md"));
        assert!(!glob_match("文書/?.md", "文書/森林.md"));
        assert!(glob_match("a+[b].*", "a+[b].txt"));
        assert_eq!(plain_rel("./a/b.txt").as_deref(), Some("a/b.txt"));
        assert_eq!(plain_rel("../x"), None);
        assert_eq!(plain_rel("/etc/passwd"), None);
        assert_eq!(plain_rel("a/../../x"), None);
    }
}
