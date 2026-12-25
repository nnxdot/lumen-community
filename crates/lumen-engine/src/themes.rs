//! Themes (`docs/THEMES.md`): kept in the engine's home, every save a new version, shared with the set's other
//! computers, and Lumen's `theme` tool for agents.
//!
//! - **Files.** `themes/<id>.json` is the newest version of each theme, a plain theme file; `themes/versions/<id>.json`
//!   its last [`THEME_VERSIONS_KEPT`] versions as kept (`ThemeKept`, oldest first); `themes/gone.json` when each was
//!   deleted, so an old copy carried in by a link does not bring it back. Built-in themes are the app's files
//!   (`lumen_proto::builtin_themes`), never written here.
//! - **The default.** `settings.defaultTheme`; the last 50 defaults are kept (`themes/defaults.json`) so the tool's
//!   `undo` without an id takes the computer back to the look before.
//! - **The set.** A link message `{"t":"themes","themes":[ThemeKept…],"gone":{id: at}}` goes on each link's start and
//!   after each change, to every link: each theme's newest version, and the deletions. For each theme the newest
//!   `savedAt` wins; one newer than this computer's newest is kept here as a new version (with its own note, when and by
//!   whom), so History on each computer holds what reached it. A deletion newer than the newest version removes it. A
//!   computer that took something tells its own links, so a third computer hears it. Each computer keeps its own
//!   default.
//! - **The live check.** A device that puts a theme on its page checks it there and says so (`theme.report`). A tool
//!   call that changed the look waits a little for the first report; a refusal puts back what was there and is the
//!   tool's answer.

use std::{collections::BTreeMap, path::PathBuf, sync::Arc, time::Duration};

use lumen_proto::*;
use serde_json::{Value, json};
use tokio::sync::oneshot;

use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    tools::{Caller, Fail, arg, need},
};

/// How long a tool call that changed the look waits for a device's live check.
const REPORT_WAIT: Duration = Duration::from_secs(3);
/// Defaults kept for `undo`.
const DEFAULTS_KEPT: usize = 50;

/// The themes as the engine keeps them.
#[derive(Default)]
pub struct ThemesSt {
    /// Each theme's versions, oldest first.
    pub list: BTreeMap<String, Vec<ThemeKept>>,
    /// When each deleted theme went.
    pub gone: BTreeMap<String, Time>,
    /// The defaults before this one, oldest first.
    pub defaults: Vec<String>,
    /// Tool calls waiting for a device's live check of a version.
    waiting: Vec<(String, u32, oneshot::Sender<Vec<String>>)>,
    pub loaded: bool,
    /// r17-agy: a theme file written straight into the folder that its checks refused, by file, with the file's
    /// modified time and why: not checked again until the file changes, and said by the tool's `list`.
    pub loose_refused: BTreeMap<String, (i64, String)>,
}

fn dir(home: &std::path::Path) -> PathBuf {
    home.join("themes")
}

fn write(path: &std::path::Path, text: &str) {
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = path.with_extension("json.part");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

fn pretty<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string_pretty(v).expect("serializes") + "\n"
}

fn builtin_kept(t: &Theme) -> ThemeKept {
    ThemeKept { theme: t.clone(), version: 1, saved_at: 0, saved_by: ThemeBy::Lumen, note: None, builtin: true }
}

/// The words of a refusal from [`check`].
/// Round 17: every problem at once, numbered, so an agent fixes them all on its next try; an unreadable text said
/// plainly as Lumen's rule (an odd or ugly theme is fine, an unreadable one is not).
fn refused(problems: &[String]) -> String {
    let readable = problems.iter().any(|p| p.contains(":1; text needs"));
    let list: Vec<String> = problems.iter().enumerate().map(|(i, p)| format!("{}. {p}", i + 1)).collect();
    format!(
        "This theme was not saved: {} to fix, all of them listed here.{} {} (theme check takes the same fields and answers this way without saving.)",
        problems.len(),
        if readable { " Lumen keeps text readable: a theme may look however the person likes, odd or ugly included, but every text must read 4.5:1 on its ground." } else { "" },
        list.join(" ")
    )
}

impl State {
    /// The newest version of a theme, built in or kept.
    pub(crate) fn theme_newest(&self, id: &str) -> Option<ThemeKept> {
        builtin_theme(id).map(builtin_kept).or_else(|| self.themes.list.get(id).and_then(|v| v.last().cloned()))
    }

    /// The computer's default theme's id (Next when the one named is gone).
    pub(crate) fn theme_default(&self) -> String {
        self.settings
            .default_theme
            .clone()
            .filter(|d| self.theme_newest(d).is_some())
            .unwrap_or_else(|| THEME_DEFAULT.to_string())
    }

    fn theme_list(&self) -> ThemeListReply {
        let mut themes: Vec<ThemeKept> = builtin_themes().iter().map(builtin_kept).collect();
        let mut kept: Vec<ThemeKept> = self.themes.list.values().filter_map(|v| v.last().cloned()).collect();
        kept.sort_by(|a, b| {
            a.theme.name.to_lowercase().cmp(&b.theme.name.to_lowercase()).then(a.theme.id.cmp(&b.theme.id))
        });
        themes.extend(kept);
        ThemeListReply { themes, default_theme: self.theme_default() }
    }

    fn themes_save_files(&self, home: &std::path::Path, id: &str) {
        let d = dir(home);
        match self.themes.list.get(id) {
            Some(v) if !v.is_empty() => {
                write(&d.join(format!("{id}.json")), &pretty(&v.last().unwrap().theme));
                write(&d.join("versions").join(format!("{id}.json")), &pretty(v));
            }
            _ => {
                let _ = std::fs::remove_file(d.join(format!("{id}.json")));
                let _ = std::fs::remove_file(d.join("versions").join(format!("{id}.json")));
            }
        }
        write(&d.join("gone.json"), &pretty(&self.themes.gone));
    }

    /// Keeps a new version of a theme that passed [`check`]: its files, its event, the set's other computers told.
    fn theme_put(
        &mut self,
        home: &std::path::Path,
        mut theme: Theme,
        by: ThemeBy,
        note: Option<String>,
        at: Option<Time>,
    ) -> ThemeKept {
        if theme.by == ThemeBy::Lumen || theme.by == ThemeBy::Unknown {
            theme.by = by;
        }
        let now = self.clock.now();
        let id = theme.id.clone();
        let v = self.themes.list.entry(id.clone()).or_default();
        let version = v.last().map(|k| k.version + 1).unwrap_or(1);
        let kept = ThemeKept { theme, version, saved_at: at.unwrap_or(now), saved_by: by, note, builtin: false };
        v.push(kept.clone());
        if v.len() > THEME_VERSIONS_KEPT {
            let extra = v.len() - THEME_VERSIONS_KEPT;
            v.drain(..extra);
        }
        self.themes.gone.remove(&id);
        self.themes_save_files(home, &id);
        self.emit(Event::Theme(ThemeEvent { theme: kept.clone() }));
        self.themes_tell(None);
        kept
    }

    fn theme_remove(&mut self, home: &std::path::Path, id: &str, at: Time) {
        self.themes.list.remove(id);
        self.themes.gone.insert(id.to_string(), at);
        self.themes_save_files(home, id);
        self.emit(Event::ThemeGone(GoneEvent { id: id.to_string() }));
        if self.settings.default_theme.as_deref() == Some(id) {
            self.theme_set_default(home, THEME_DEFAULT);
        }
        self.themes_tell(None);
    }

    /// Makes a theme the computer's default (every device following it repaints on the settings event).
    fn theme_set_default(&mut self, home: &std::path::Path, id: &str) {
        let before = self.theme_default();
        if before == id {
            return;
        }
        self.themes.defaults.push(before);
        if self.themes.defaults.len() > DEFAULTS_KEPT {
            self.themes.defaults.remove(0);
        }
        write(&dir(home).join("defaults.json"), &pretty(&self.themes.defaults));
        let mut next = self.settings.clone();
        next.default_theme = (id != THEME_DEFAULT).then(|| id.to_string());
        self.put_settings(next);
    }

    /// What this computer tells the set's other computers: each theme's newest version, and the deletions.
    fn themes_shared(&self) -> tokio_tungstenite::tungstenite::Utf8Bytes {
        let themes: Vec<&ThemeKept> = self.themes.list.values().filter_map(|v| v.last()).collect();
        json!({ "t": "themes", "themes": themes, "gone": self.themes.gone }).to_string().into()
    }

    /// Tells one link, or every link, the themes this computer keeps.
    pub(crate) fn themes_tell(&mut self, only: Option<u64>) {
        if !self.set.loaded || !self.themes.loaded {
            return;
        }
        let f = self.themes_shared();
        let conns: Vec<u64> = match only {
            Some(c) => vec![c],
            None => self.set.links.values().map(|l| l.conn).collect(),
        };
        for c in conns {
            self.push_to(c, f.clone());
        }
    }

    /// What another computer of the set told: for each theme, the newest of its versions and its deletion.
    pub(crate) fn themes_heard(&mut self, home: &std::path::Path, v: &Value) {
        let mut took = false;
        for (id, at) in v.get("gone").and_then(Value::as_object).into_iter().flatten() {
            let Some(at) = at.as_i64() else { continue };
            if builtin_theme(id).is_some() || self.themes.gone.get(id).is_some_and(|t| *t >= at) {
                continue;
            }
            let newest = self.themes.list.get(id).and_then(|v| v.last()).map(|k| k.saved_at);
            if newest.is_some_and(|n| n >= at) {
                continue;
            }
            if newest.is_some() {
                self.themes.list.remove(id);
                self.emit(Event::ThemeGone(GoneEvent { id: id.clone() }));
            }
            self.themes.gone.insert(id.clone(), at);
            self.themes_save_files(home, id);
            if self.settings.default_theme.as_deref() == Some(id.as_str()) {
                self.theme_set_default(home, THEME_DEFAULT);
            }
            took = true;
        }
        for k in v.get("themes").and_then(Value::as_array).into_iter().flatten() {
            let Ok(k) = serde_json::from_value::<ThemeKept>(k.clone()) else { continue };
            let id = k.theme.id.clone();
            if builtin_theme(&id).is_some() || !check(&k.theme).is_empty() {
                continue;
            }
            if self.themes.gone.get(&id).is_some_and(|t| *t >= k.saved_at) {
                continue;
            }
            let newest = self.themes.list.get(&id).and_then(|v| v.last());
            if newest.is_some_and(|n| n.saved_at >= k.saved_at || n.theme == k.theme) {
                continue;
            }
            if newest.is_none() && self.themes.list.len() >= THEMES_MOST {
                continue;
            }
            let note = k.note.clone().or_else(|| Some("From another of her computers".into()));
            // theme_put tells the links; that is how a third computer hears it.
            let saved_by = k.saved_by;
            let kept = {
                let v = self.themes.list.entry(id.clone()).or_default();
                let version = v.last().map(|x| x.version + 1).unwrap_or(1);
                let kept = ThemeKept { theme: k.theme, version, saved_at: k.saved_at, saved_by, note, builtin: false };
                v.push(kept.clone());
                if v.len() > THEME_VERSIONS_KEPT {
                    let extra = v.len() - THEME_VERSIONS_KEPT;
                    v.drain(..extra);
                }
                kept
            };
            self.themes_save_files(home, &id);
            self.emit(Event::Theme(ThemeEvent { theme: kept }));
            took = true;
        }
        if took {
            self.themes_tell(None);
        }
    }
}

fn ok<T: serde::Serialize>(v: T) -> ApiResult<Value> {
    Ok(serde_json::to_value(v).expect("reply serializes"))
}

fn params<T: serde::de::DeserializeOwned>(v: Value) -> ApiResult<T> {
    serde_json::from_value(v).map_err(|e| ApiError::bad(e.to_string()))
}

impl Engine {
    /// Reads the kept themes once, at start.
    pub(crate) fn load_themes(&self) {
        let d = dir(&self.home);
        let mut list = BTreeMap::new();
        if let Ok(rd) = std::fs::read_dir(d.join("versions")) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().is_none_or(|x| x != "json") {
                    continue;
                }
                match std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str::<Vec<ThemeKept>>(&t).ok()) {
                    Some(v) if !v.is_empty() => {
                        let id = v.last().unwrap().theme.id.clone();
                        if builtin_theme(&id).is_none() {
                            list.insert(id, v);
                        }
                    }
                    _ => eprintln!("lumen-engine: a theme's versions could not be read: {}", p.display()),
                }
            }
        }
        let gone = std::fs::read_to_string(d.join("gone.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let defaults = std::fs::read_to_string(d.join("defaults.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let mut st = self.lock();
        st.themes.list = list;
        st.themes.gone = gone;
        st.themes.defaults = defaults;
        st.themes.loaded = true;
    }

    /// The themes' methods; `None` for a method that is not one of them.
    pub(crate) fn themes_call(self: &Arc<Self>, method: &str, p: Value) -> Option<ApiResult<Value>> {
        Some(match method {
            ThemeList::NAME => ok(self.lock().theme_list()),
            ThemeGet::NAME => params::<ThemeGetParams>(p).and_then(|p| self.theme_get(&p.id, p.version)).and_then(ok),
            ThemeSave::NAME => params::<ThemeSaveParams>(p)
                .and_then(|p| self.theme_save(p.theme, ThemeBy::Person, p.note))
                .and_then(|theme| ok(ThemeReply { theme })),
            ThemeDelete::NAME => {
                params::<IdParams>(p).and_then(|p| self.theme_delete(&p.id)).and_then(|_| ok(Empty {}))
            }
            ThemeRestore::NAME => params::<ThemeRestoreParams>(p)
                .and_then(|p| self.theme_restore(&p.id, p.version, ThemeBy::Person))
                .and_then(|theme| ok(ThemeReply { theme })),
            ThemeUse::NAME => params::<ThemeUseParams>(p)
                .and_then(|p| self.theme_use(&p.id))
                .and_then(|default_theme| ok(ThemeUseReply { default_theme })),
            ThemeReport::NAME => {
                params::<ThemeReportParams>(p).map(|p| self.theme_report(p)).and_then(|_| ok(Empty {}))
            }
            _ => return None,
        })
    }

    pub(crate) fn theme_get(&self, id: &str, version: Option<u32>) -> ApiResult<ThemeGetReply> {
        if let Some(t) = builtin_theme(id) {
            let k = builtin_kept(t);
            if version.is_some_and(|v| v != 1) {
                return Err(ApiError::not_found("a built-in theme has one version"));
            }
            let history = vec![ThemeVersion { version: 1, saved_at: 0, saved_by: ThemeBy::Lumen, note: None }];
            return Ok(ThemeGetReply { theme: k, history });
        }
        let st = self.lock();
        let v = st.themes.list.get(id).ok_or_else(|| ApiError::not_found(format!("no theme {id}")))?;
        let k = match version {
            Some(n) => v
                .iter()
                .find(|k| k.version == n)
                .ok_or_else(|| ApiError::not_found(format!("{id} has no version {n} kept")))?,
            None => v.last().expect("a kept theme has a version"),
        };
        let history = v
            .iter()
            .rev()
            .map(|k| ThemeVersion {
                version: k.version,
                saved_at: k.saved_at,
                saved_by: k.saved_by,
                note: k.note.clone(),
            })
            .collect();
        Ok(ThemeGetReply { theme: k.clone(), history })
    }

    /// Saves a theme after its checks; built-in ids are never written.
    pub(crate) fn theme_save(&self, theme: Theme, by: ThemeBy, note: Option<String>) -> ApiResult<ThemeKept> {
        if builtin_theme(&theme.id).is_some() {
            return Err(ApiError::bad(format!(
                "\"{}\" is a built-in theme and can't be changed; save it under another id (theme create from it).",
                theme.id
            )));
        }
        let mut theme = theme;
        theme.share.credits = fill_credits(&theme);
        let problems = check(&theme);
        if !problems.is_empty() {
            return Err(ApiError::bad(refused(&problems)));
        }
        let mut st = self.lock();
        if !st.themes.list.contains_key(&theme.id) && st.themes.list.len() >= THEMES_MOST {
            return Err(ApiError::bad(format!("This computer keeps {THEMES_MOST} themes at most; delete one first.")));
        }
        if st.themes.list.get(&theme.id).and_then(|v| v.last()).is_some_and(|k| k.theme == theme) {
            return Ok(st.themes.list[&theme.id].last().unwrap().clone());
        }
        let note = note.map(|n| crate::util::cap_chars(n.trim(), 200)).filter(|n| !n.is_empty());
        Ok(st.theme_put(&self.home, theme, by, note, None))
    }

    pub(crate) fn theme_delete(&self, id: &str) -> ApiResult<()> {
        if builtin_theme(id).is_some() {
            return Err(ApiError::bad(format!("\"{id}\" is built in and can't be deleted.")));
        }
        let mut st = self.lock();
        if !st.themes.list.contains_key(id) {
            return Err(ApiError::not_found(format!("no theme {id}")));
        }
        let now = st.clock.now();
        st.theme_remove(&self.home, id, now);
        Ok(())
    }

    /// Puts a kept version back, as a new version (nothing is lost: the newest stays in History).
    pub(crate) fn theme_restore(&self, id: &str, version: u32, by: ThemeBy) -> ApiResult<ThemeKept> {
        let mut st = self.lock();
        let v = st.themes.list.get(id).ok_or_else(|| ApiError::not_found(format!("no theme {id}")))?;
        let old = v
            .iter()
            .find(|k| k.version == version)
            .ok_or_else(|| ApiError::not_found(format!("{id} has no version {version} kept")))?;
        let theme = old.theme.clone();
        Ok(st.theme_put(&self.home, theme, by, Some(format!("Restored version {version}")), None))
    }

    pub(crate) fn theme_use(&self, id: &str) -> ApiResult<String> {
        let mut st = self.lock();
        if st.theme_newest(id).is_none() {
            return Err(ApiError::not_found(format!("no theme {id}")));
        }
        st.theme_set_default(&self.home, id);
        Ok(st.theme_default())
    }

    /// `settings.set`'s `defaultTheme`: `""` is Next.
    pub(crate) fn theme_default_from(st: &State, id: &str) -> ApiResult<Option<String>> {
        if id.is_empty() || id == THEME_DEFAULT {
            return Ok(None);
        }
        if st.theme_newest(id).is_none() {
            return Err(ApiError::bad(format!("defaultTheme: no theme {id}")));
        }
        Ok(Some(id.to_string()))
    }

    /// A device's live check: wakes the tool calls waiting on that version.
    pub(crate) fn theme_report(&self, p: ThemeReportParams) {
        let mut st = self.lock();
        let waiting = std::mem::take(&mut st.themes.waiting);
        for (id, version, tx) in waiting {
            if id == p.id && version == p.version {
                let _ = tx.send(p.problems.iter().map(|s| crate::util::cap_chars(s, 300)).take(10).collect());
            } else if !tx.is_closed() {
                st.themes.waiting.push((id, version, tx));
            }
        }
    }

    /// Waits for the first device's live check of a version, when any device is connected to hear the change. `None`:
    /// nobody answered in time.
    async fn theme_heard_check(&self, id: &str, version: u32) -> Option<Vec<String>> {
        let rx = {
            let mut st = self.lock();
            if !st.conns.values().any(|c| c.synced) {
                return None;
            }
            let (tx, rx) = oneshot::channel();
            st.themes.waiting.push((id.to_string(), version, tx));
            rx
        };
        tokio::time::timeout(REPORT_WAIT, rx).await.ok().and_then(Result::ok)
    }

    // -----------------------------------------------------------------------------------------------------------
    // The tool

    /// Lumen's `theme` tool: `list` and `get` at any level; `create`, `update`, `delete`, `use` and `undo` from
    /// Auto-edit (none of them on a built-in theme).
    pub(crate) async fn tool_theme(self: &Arc<Self>, caller: &Caller, args: &Value) -> Result<String, Fail> {
        let action = arg(args, "action").unwrap_or_default();
        let tool_bad = |why: String| Fail::Refused(ToolRefusal::Bad, format!("{why} Nothing was done."));
        if matches!(action.as_str(), "list" | "get") {
            Box::pin(self.themes_adopt()).await;
        }
        match action.as_str() {
            "list" => {
                let l = self.lock().theme_list();
                let lines: Vec<String> = l
                    .themes
                    .iter()
                    .map(|k| {
                        format!(
                            "- {} (id {}){}{}, version {}",
                            k.theme.name,
                            k.theme.id,
                            if k.theme.id == l.default_theme { ", in use" } else { "" },
                            if k.builtin { ", built in" } else { "" },
                            k.version
                        )
                    })
                    .collect();
                Ok(format!(
                    "Lumen's themes on this computer:\n{}\nThe one in use is {}. A device can choose its own; the rest follow this default.{}",
                    lines.join("\n"),
                    l.default_theme,
                    self.themes_loose_words()
                ))
            }
            "get" => {
                let id = arg(args, "id").unwrap_or_else(|| self.lock().theme_default());
                let version = args.get("version").and_then(Value::as_u64).map(|v| v as u32);
                let g = self.theme_get(&id, version).map_err(|e| tool_bad(e.message))?;
                Ok(format!(
                    "Theme {} version {} (of {} kept). Its file, as JSON; tokens it leaves out keep Next's value (get lumen to see them all):\n{}",
                    g.theme.theme.id,
                    g.theme.version,
                    g.history.len(),
                    serde_json::to_string_pretty(&g.theme.theme).expect("serializes")
                ))
            }
            // Round 17: a theme looked at as create or update would save it, every problem at once, nothing saved.
            "check" => {
                let from = arg(args, "id").or_else(|| arg(args, "from")).unwrap_or_else(|| THEME_DEFAULT.into());
                let base = self.lock().theme_newest(&from).ok_or_else(|| tool_bad(format!("There is no theme {from} to check against.")))?;
                let t = patch(base.theme, args.get("theme")).map_err(tool_bad)?;
                let mut problems = check(&t);
                if problems.is_empty()
                    && let Err(why) = self.theme_assets(&t).await
                {
                    problems.push(why);
                }
                Ok(if problems.is_empty() {
                    "It passes: create or update with the same fields will save it (each device still checks it as it shows it). Nothing was saved.".into()
                } else {
                    let list: Vec<String> = problems.iter().enumerate().map(|(i, p)| format!("{}. {p}", i + 1)).collect();
                    format!("{} to fix, all of them listed; nothing was saved. Change each, then check again:\n{}", problems.len(), list.join("\n"))
                })
            }
            "create" | "update" | "delete" | "use" | "undo" => {
                need(caller.level, Access::AcceptEdits, "changing how Lumen looks")?;
                self.tool_theme_change(caller, &action, args).await
            }
            "" => Err(tool_bad("The call needs an action: list, get, check, create, update, delete, use or undo.".into())),
            other => Err(tool_bad(format!(
                "{other} is not an action; use list, get, check, create, update, delete, use or undo."
            ))),
        }
    }

    async fn tool_theme_change(self: &Arc<Self>, caller: &Caller, action: &str, args: &Value) -> Result<String, Fail> {
        let tool_bad = |why: String| Fail::Refused(ToolRefusal::Bad, format!("{why} Nothing was done."));
        let note = Some(self.theme_note(caller));
        let was_default = self.lock().theme_default();
        match action {
            "create" => {
                let from = arg(args, "from").unwrap_or_else(|| THEME_DEFAULT.into());
                let base = self
                    .lock()
                    .theme_newest(&from)
                    .ok_or_else(|| tool_bad(format!("There is no theme {from} to start from.")))?;
                let name = arg(args, "name")
                    .or_else(|| args.pointer("/theme/name").and_then(Value::as_str).map(str::to_string));
                let Some(name) = name else { return Err(tool_bad("A new theme needs a name.".into())) };
                let id = arg(args, "id").unwrap_or_else(|| slug(&name));
                if self.lock().theme_newest(&id).is_some() {
                    return Err(tool_bad(format!(
                        "A theme with id {id} is there already; update it, or give another id."
                    )));
                }
                let mut t = base.theme;
                t.id = id;
                t.name = name;
                t.by = ThemeBy::Agent;
                let t = patch(t, args.get("theme")).map_err(tool_bad)?;
                if check(&t).is_empty() {
                    self.theme_assets(&t).await.map_err(tool_bad)?;
                }
                let k = self.theme_save(t, ThemeBy::Agent, note).map_err(|e| tool_bad(e.message))?;
                let mut words = format!("Made theme {} (id {}), version {}.", k.theme.name, k.theme.id, k.version);
                if args.get("use").and_then(Value::as_bool) == Some(true) {
                    self.theme_use(&k.theme.id).map_err(|e| tool_bad(e.message))?;
                    words.push_str(&self.theme_after(&k, Some(&was_default)).await);
                } else {
                    words.push_str(" It is not in use; call theme with action use to put it on every device that follows this computer's default.");
                }
                Ok(words)
            }
            "update" => {
                let id = arg(args, "id").unwrap_or_else(|| self.lock().theme_default());
                let cur = self.lock().theme_newest(&id).ok_or_else(|| tool_bad(format!("There is no theme {id}.")))?;
                if cur.builtin {
                    return Err(tool_bad(format!(
                        "{} is built in and can't be changed; create a theme from it (action create, from {id}) and change that.",
                        cur.theme.name
                    )));
                }
                let mut t = patch(cur.theme.clone(), args.get("theme")).map_err(tool_bad)?;
                if let Some(n) = arg(args, "name") {
                    t.name = n;
                }
                t.id = cur.theme.id.clone();
                if t == cur.theme {
                    return Ok(format!("Theme {id} is already like that (version {}); nothing changed.", cur.version));
                }
                if check(&t).is_empty() {
                    self.theme_assets(&t).await.map_err(tool_bad)?;
                }
                let k = self.theme_save(t, ThemeBy::Agent, note).map_err(|e| tool_bad(e.message))?;
                let mut words = format!("Saved theme {} as version {}.", k.theme.name, k.version);
                words.push_str(&self.theme_after(&k, None).await);
                Ok(words)
            }
            // Round 28 (item 119): any theme that is not built in, whoever made it. The theme in use is swapped for
            // Next first (every device following this computer repaints), and the words say so.
            "delete" => {
                let id = arg(args, "id")
                    .ok_or_else(|| tool_bad("delete needs the id of a theme (list shows them).".into()))?;
                let cur = self.lock().theme_newest(&id).ok_or_else(|| tool_bad(format!("There is no theme {id}.")))?;
                if cur.builtin {
                    return Err(tool_bad(format!(
                        "{} is built in and can't be deleted; a theme made from it (action create, from {id}) can be.",
                        cur.theme.name
                    )));
                }
                let in_use = was_default == id;
                if in_use {
                    self.theme_use(THEME_DEFAULT).map_err(|e| tool_bad(e.message))?;
                }
                self.theme_delete(&id).map_err(|e| tool_bad(e.message))?;
                Ok(if in_use {
                    format!(
                        "{} was this computer's theme, so Next is on again first; then {} (id {id}) was deleted, here and on the person's other computers.",
                        cur.theme.name, cur.theme.name
                    )
                } else {
                    format!("Deleted theme {} (id {id}), here and on the person's other computers.", cur.theme.name)
                })
            }
            "use" => {
                let id =
                    arg(args, "id").ok_or_else(|| tool_bad("use needs the id of a theme (list shows them).".into()))?;
                self.theme_use(&id).map_err(|e| tool_bad(e.message))?;
                let k = self.lock().theme_newest(&id).expect("just used");
                let mut words = format!("{} is now this computer's theme.", k.theme.name);
                words.push_str(&self.theme_after(&k, Some(&was_default)).await);
                Ok(words)
            }
            _ => {
                // undo: one version back for a theme; with no id, the look before (the default before this one).
                if let Some(id) = arg(args, "id") {
                    let v = self
                        .lock()
                        .themes
                        .list
                        .get(&id)
                        .cloned()
                        .ok_or_else(|| tool_bad(format!("There is no theme {id} with versions to go back to.")))?;
                    if v.len() < 2 {
                        return Err(tool_bad(format!("{id} has only one version; there is nothing to go back to.")));
                    }
                    let back = v[v.len() - 2].version;
                    let k = self.theme_restore(&id, back, ThemeBy::Agent).map_err(|e| tool_bad(e.message))?;
                    let mut words =
                        format!("Theme {} is back to version {back} (kept as version {}).", k.theme.name, k.version);
                    words.push_str(&self.theme_after(&k, None).await);
                    return Ok(words);
                }
                let prev = {
                    let mut st = self.lock();
                    let p = st.themes.defaults.pop();
                    if p.is_some() {
                        let d = st.themes.defaults.clone();
                        write(&dir(&self.home).join("defaults.json"), &pretty(&d));
                    }
                    p
                };
                let Some(prev) = prev.filter(|p| self.lock().theme_newest(p).is_some()) else {
                    return Err(tool_bad("There is no earlier look to go back to.".into()));
                };
                {
                    let mut st = self.lock();
                    let mut next = st.settings.clone();
                    next.default_theme = (prev != THEME_DEFAULT).then(|| prev.clone());
                    st.put_settings(next);
                }
                Ok(format!("This computer is back to the look before: {prev}."))
            }
        }
    }

    /// What a tool call says after it changed the look: how the first device's live check went. A refusal puts back
    /// what was there: the default before (`was_default`), or the version before.
    async fn theme_after(&self, k: &ThemeKept, was_default: Option<&str>) -> String {
        match self.theme_heard_check(&k.theme.id, k.version).await {
            None => " No device checked it within 3 seconds (none is showing it, or none is open); each checks it as it shows it.".into(),
            Some(p) if p.is_empty() => " A device put it on and it passed the live check.".into(),
            Some(p) => {
                let mut st = self.lock();
                let put_back = if let Some(d) = was_default.filter(|d| *d != k.theme.id) {
                    st.theme_set_default(&self.home, d);
                    format!("This computer's theme is {d} again.")
                } else if let Some(prev) = st.themes.list.get(&k.theme.id).and_then(|v| v.iter().rev().nth(1)).cloned() {
                    let note = format!("Put back: a device's live check refused version {}", k.version);
                    st.theme_put(&self.home, prev.theme, ThemeBy::Agent, Some(note), None);
                    format!("Version {} is back (as a new version).", prev.version)
                } else {
                    st.theme_set_default(&self.home, THEME_DEFAULT);
                    "This computer is back on Next.".into()
                };
                format!(" A device refused it after putting it on: {} It went back: {put_back} Fix those and try again.", p.join(" "))
            }
        }
    }

    fn theme_note(&self, caller: &Caller) -> String {
        let st = self.lock();
        let agent = st
            .agents
            .iter()
            .find(|a| a.id == caller.agent_id)
            .map(|a| a.name.clone())
            .unwrap_or_else(|| caller.agent_id.clone());
        match &caller.who {
            crate::tools::Who::Bot { name, .. } => format!("Made by {name}"),
            crate::tools::Who::Thread { tid } => {
                let title = st.threads.get(tid).map(|t| t.rec.shell.title.trim().to_string()).unwrap_or_default();
                if title.is_empty() {
                    format!("Made by {agent}")
                } else {
                    format!("Made by {agent} in “{}”", crate::util::cap_chars(&title, 60))
                }
            }
        }
    }
}

/// r17-agy: when a file was last modified, in ms since the epoch.
fn modified_ms(p: &std::path::Path) -> Option<i64> {
    let t = std::fs::metadata(p).ok()?.modified().ok()?;
    Some(t.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64)
}

/// r17-agy: the files of `themes/` that are no theme of their own (the engine's own lists, a write in progress).
fn not_a_theme_file(name: &str) -> bool {
    !name.ends_with(".json") || matches!(name, "gone.json" | "defaults.json")
}

impl Engine {
    /// r17-agy (picture 40): a theme file written straight into the themes folder, by an agent or by hand, is taken as
    /// a theme made through the tool is: read on the engine's start, at the end of every turn, on `theme.list` and on
    /// the tool's `list` and `get`; checked by the same rules (`check`, and its web fonts and icon set); kept as a new
    /// version with History, the set told and every device's list updated (the `theme` event). Nobody restarts. A file
    /// older than the newest version kept, the same as it, or older than the theme's deletion is left alone; one the
    /// checks refuse is left as it is and not looked at again until it changes. Nothing is read at idle. The ids taken.
    pub(crate) async fn themes_adopt(self: &Arc<Self>) -> Vec<String> {
        let d = dir(&self.home);
        let Ok(rd) = std::fs::read_dir(&d) else { return vec![] };
        let mut found: Vec<(String, i64, Theme)> = Vec::new();
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if !p.is_file() || not_a_theme_file(&name) {
                continue;
            }
            let Some(at) = modified_ms(&p) else { continue };
            let refused_before = self.lock().themes.loose_refused.get(&name).is_some_and(|(m, _)| *m == at);
            if refused_before {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&p) else { continue };
            let theme = match serde_json::from_str::<Theme>(&text) {
                Ok(t) => t,
                Err(e) => {
                    let why = format!("{name} is not a lumen-theme/1 file: {e}");
                    eprintln!("lumen-engine: {why}");
                    self.lock().themes.loose_refused.insert(name, (at, why));
                    continue;
                }
            };
            if builtin_theme(&theme.id).is_some() {
                let why = format!("{name} names the built-in theme {}, which can't be changed; give it an id of its own.", theme.id);
                self.lock().themes.loose_refused.insert(name, (at, why));
                continue;
            }
            // Times compared are the files' own: the engine's clock may not be the disk's. Its own last write of the
            // theme is its versions file; of a deletion, `gone.json`.
            let kept_at = modified_ms(&d.join("versions").join(format!("{}.json", theme.id)));
            let gone_at = modified_ms(&d.join("gone.json"));
            let st = self.lock();
            let newest = st.themes.list.get(&theme.id).and_then(|v| v.last());
            let stale = newest.is_some_and(|k| k.theme == theme || kept_at.is_some_and(|k| k >= at))
                || (st.themes.gone.contains_key(&theme.id) && gone_at.is_some_and(|g| g >= at));
            drop(st);
            if !stale {
                found.push((name, at, theme));
            }
        }
        let mut taken = Vec::new();
        for (name, at, theme) in found {
            let mut problems = check(&theme);
            if problems.is_empty()
                && let Err(why) = self.theme_assets(&theme).await
            {
                problems.push(why);
            }
            let mut st = self.lock();
            if problems.is_empty() && !st.themes.list.contains_key(&theme.id) && st.themes.list.len() >= THEMES_MOST {
                problems.push(format!("This computer keeps {THEMES_MOST} themes at most; delete one first."));
            }
            if !problems.is_empty() {
                let why = format!("{name} was not taken: {}", refused(&problems));
                eprintln!("lumen-engine: {why}");
                st.themes.loose_refused.insert(name, (at, why));
                continue;
            }
            st.themes.loose_refused.remove(&name);
            let id = theme.id.clone();
            let note = Some("Written into the themes folder; Lumen checked it and kept it".to_string());
            st.theme_put(&self.home, theme, ThemeBy::Agent, note, None);
            taken.push(id);
        }
        taken
    }

    /// r17-agy: what the tool's `list` says of theme files in the folder that weren't taken, and why.
    pub(crate) fn themes_loose_words(&self) -> String {
        let st = self.lock();
        if st.themes.loose_refused.is_empty() {
            return String::new();
        }
        let lines: Vec<String> = st.themes.loose_refused.values().map(|(_, w)| format!("- {w}")).collect();
        format!("\nFiles in the themes folder that weren't taken (use the theme tool, which says every problem at once):\n{}", lines.join("\n"))
    }
}

/// An id from a name: lowercase letters, digits and dashes.
fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    let s: String = s.trim_end_matches('-').chars().take(THEME_ID_CHARS).collect();
    if s.is_empty() { "theme".into() } else { s }
}

/// A theme with a patch's fields put on it: the colours token by token (`""` or `null` takes a token back to Next's),
/// `fonts`, `shape` and `background` field by field, `work` part by part and field by field (round 26: `null` or `""`
/// takes a field, a part or the whole back to Next's), everything else replaced.
fn patch(t: Theme, p: Option<&Value>) -> Result<Theme, String> {
    let Some(p) = p else { return Ok(t) };
    if !p.is_object() {
        return Err("theme must be an object of the fields to change.".into());
    }
    let mut v = serde_json::to_value(&t).expect("serializes");
    for (k, x) in p.as_object().unwrap() {
        match k.as_str() {
            "modes" => {
                for mode in ["light", "dark"] {
                    let Some(m) = x.get(mode) else { continue };
                    let Some(m) = m.as_object() else {
                        return Err(format!("modes.{mode} must be an object of token: colour."));
                    };
                    let into = v["modes"][mode].as_object_mut().expect("an object");
                    for (tok, c) in m {
                        match c {
                            Value::Null => {
                                into.remove(tok);
                            }
                            Value::String(s) if s.is_empty() => {
                                into.remove(tok);
                            }
                            Value::String(_) => {
                                into.insert(tok.clone(), c.clone());
                            }
                            _ => return Err(format!("modes.{mode}.{tok} must be a colour as text.")),
                        }
                    }
                }
            }
            "fonts" | "shape" => {
                let Some(o) = x.as_object() else { return Err(format!("{k} must be an object.")) };
                for (f, val) in o {
                    v[k][f] = val.clone();
                }
            }
            "background" if x.is_object() && v["background"].is_object() => {
                for (f, val) in x.as_object().unwrap() {
                    v["background"][f] = val.clone();
                }
            }
            "work" if x.is_object() => {
                if !v["work"].is_object() {
                    v["work"] = json!({});
                }
                for (part, val) in x.as_object().unwrap() {
                    match val {
                        Value::Null => {
                            v["work"].as_object_mut().unwrap().remove(part);
                        }
                        Value::Object(o) => {
                            if !v["work"][part].is_object() {
                                v["work"][part] = json!({});
                            }
                            for (f, fv) in o {
                                if fv.is_null() || fv.as_str() == Some("") {
                                    v["work"][part].as_object_mut().unwrap().remove(f);
                                } else {
                                    v["work"][part][f] = fv.clone();
                                }
                            }
                        }
                        _ => return Err(format!("work.{part} must be an object of the fields to change.")),
                    }
                }
            }
            "id" | "format" | "by" => {}
            _ => v[k] = x.clone(),
        }
    }
    if v.get("background").is_some_and(Value::is_null) {
        v.as_object_mut().unwrap().remove("background");
    }
    if v.get("iconSet").is_some_and(Value::is_null) {
        v.as_object_mut().unwrap().remove("iconSet");
    }
    if v.get("marks").is_some_and(Value::is_null) {
        v.as_object_mut().unwrap().remove("marks");
    }
    if v.get("work").is_some_and(|w| w.is_null() || w.as_object().is_some_and(|o| o.is_empty())) {
        v.as_object_mut().unwrap().remove("work");
    }
    if v.get("css").is_some_and(|c| c.is_null() || c.as_str() == Some("")) {
        v.as_object_mut().unwrap().remove("css");
    }
    // Round 28: `fillMotion` null or "" goes back to what the material gives.
    if v.get("fillMotion").is_some_and(|c| c.is_null() || c.as_str() == Some("")) {
        v.as_object_mut().unwrap().remove("fillMotion");
    }
    serde_json::from_value(v).map_err(|e| format!("The theme's fields don't read: {e}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_patch_changes_only_what_it_names() {
        let base = base_theme().clone();
        let t = patch(
            base.clone(),
            Some(&json!({"modes": {"light": {"acc": "#2459b8"}}, "shape": {"radius": 0}, "rules": "hairline"})),
        )
        .unwrap();
        assert_eq!(t.modes.light["acc"], "#2459b8");
        assert_eq!(t.modes.dark, base.modes.dark);
        assert_eq!(t.shape.radius, 0.0);
        assert_eq!(t.rules, ThemeRules::Hairline);
        assert_eq!(t.fonts, base.fonts);
        let t = patch(t, Some(&json!({"modes": {"light": {"acc": ""}}}))).unwrap();
        assert!(!t.modes.light.contains_key("acc"));
        assert!(patch(base, Some(&json!({"density": 3}))).is_err());
        assert_eq!(slug("My Phosphor, warmer!"), "my-phosphor-warmer");
    }

    #[test]
    fn a_patch_sets_the_effort_colours_and_the_fill_motion() {
        let base = base_theme().clone();
        assert_eq!(base.fill_motion, Some(ThemeFillMotion::Sheen), "Next's file says sheen");
        let t = patch(
            base.clone(),
            Some(&json!({"fillMotion": "pixels", "modes": {"light": {"effort-1": "#0b3d91", "effort-2": "#0b3d91", "effort-3": "#0b3d91", "effort-word": "#ffffff"}}})),
        )
        .unwrap();
        assert_eq!(t.fill_motion, Some(ThemeFillMotion::Pixels));
        assert_eq!(t.modes.light["effort-2"], "#0b3d91");
        assert!(check(&t).is_empty(), "{:?}", check(&t));
        // "" takes it back to what the material gives; a word Lumen doesn't know is refused, with the field named.
        let t = patch(t, Some(&json!({"fillMotion": ""}))).unwrap();
        assert_eq!(t.fill_motion, None);
        let t = patch(base.clone(), Some(&json!({"fillMotion": "confetti"}))).unwrap();
        assert!(check(&t).iter().any(|m| m.starts_with("fillMotion")), "{:?}", check(&t));
        // The name on the fill is held to 4.5:1 on each shade.
        let t = patch(base, Some(&json!({"modes": {"dark": {"effort-3": "#f0f0f0", "effort-word": "#ffffff"}}}))).unwrap();
        assert!(check(&t).iter().any(|m| m.contains("effort-word on effort-3")), "{:?}", check(&t));
    }

    #[test]
    fn a_patch_sets_the_working_marks_part_by_part() {
        let base = base_theme().clone();
        assert!(base.work.is_none());
        let t = patch(base.clone(), Some(&json!({"work": {"line": {"colour": "acc", "thickness": 3}}}))).unwrap();
        let line = t.work.clone().unwrap().line.unwrap();
        assert_eq!(line.colour.as_deref(), Some("acc"));
        assert_eq!(line.thickness, Some(3.0));
        assert!(check(&t).is_empty(), "{:?}", check(&t));
        // Another field of the same part keeps the first; another part leaves the line alone.
        let t = patch(t, Some(&json!({"work": {"line": {"speed": "still"}, "glow": {"shape": "ring"}}}))).unwrap();
        let w = t.work.clone().unwrap();
        assert_eq!(w.line.as_ref().unwrap().colour.as_deref(), Some("acc"));
        assert_eq!(w.line.as_ref().unwrap().speed, Some(ThemeWorkSpeed::Still));
        assert_eq!(w.glow.as_ref().unwrap().shape, Some(ThemeWorkGlowShape::Ring));
        // A field set to "" goes back to Next's; a part set to null too; and the whole.
        let t = patch(t, Some(&json!({"work": {"line": {"colour": ""}, "glow": null}}))).unwrap();
        let w = t.work.clone().unwrap();
        assert_eq!(w.line.as_ref().unwrap().colour, None);
        assert!(w.glow.is_none());
        let t = patch(t, Some(&json!({"work": null}))).unwrap();
        assert!(t.work.is_none());
        assert!(patch(base.clone(), Some(&json!({"work": {"line": 3}}))).is_err());
        // What the check refuses is said, as for any field.
        let t = patch(base, Some(&json!({"work": {"glow": {"thickness": 9}}}))).unwrap();
        assert!(check(&t).iter().any(|m| m.starts_with("work.glow.thickness")));
    }
}
