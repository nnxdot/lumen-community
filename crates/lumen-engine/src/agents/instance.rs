//! Several of one agent (r11-more; `docs/AGENTSETUP.md`, "Several of one agent"). Another instance of Claude Code,
//! Codex, Cursor, OpenCode, Antigravity or Muse is its agent's own driver run with its own config folder (so it signs
//! in on its own and keeps its own settings), its own program where it has one, and its own name; it is listed, run,
//! counted and limited apart under its own id, `<base>~<name>`. The first instance of each is the agent as it always
//! was, so nothing made before changes.
//!
//! Kept in `agent-instances.json` in the engine's data folder:
//! `[{"id": "claude~work", "base": "claude", "name": "Claude Code (work)", "home": "/…/instances/claude~work"}]`.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use lumen_proto::{Agent, AgentInstance, INSTANCE_BASES, INSTANCE_SEP, INSTANCE_TINTS, base_of};
use serde::{Deserialize, Serialize};

use super::{AgentDriver, BoxFuture, RunCtx, RunOutcome, RunSink};
use crate::proc::{InstanceRun, Search};

/// One instance as the file keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstanceDef {
    pub id: String,
    pub base: String,
    pub name: String,
    pub home: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    /// r12-activity: its tint in the app's palette, given when it is added and kept, so removing another never
    /// re-colours it. One kept before tints were (none in the file) is given one in the file's order (`fill_tints`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint: Option<u8>,
}

pub const FILE: &str = "agent-instances.json";

/// The variables an agent's config folder is given in, from each agent's own docs: Claude Code's
/// `CLAUDE_CONFIG_DIR` (code.claude.com/docs/en/env-vars), Codex's `CODEX_HOME` (developers.openai.com/codex),
/// Cursor's `CURSOR_CONFIG_DIR` (cursor.com/docs/cli/reference/configuration), OpenCode's XDG folders (its config in
/// `$XDG_CONFIG_HOME/opencode`, its sign-in in `$XDG_DATA_HOME/opencode`), Muse's `XDG_CONFIG_HOME` (its installer's
/// launcher keeps the sign-in in `$XDG_CONFIG_HOME/muse/auth.json`). Antigravity names none: its home folder is moved
/// (`HOME`, and `USERPROFILE` on a PC), which moves everything it keeps. The demo agent keeps nothing; it is given
/// `LUMEN_NEXT_INSTANCE_HOME` so a test can see the folder reach it.
pub fn config_vars(base: &str) -> &'static [&'static str] {
    match base {
        "claude" => &["CLAUDE_CONFIG_DIR"],
        "codex" => &["CODEX_HOME"],
        "cursor" => &["CURSOR_CONFIG_DIR"],
        "opencode" => &["XDG_CONFIG_HOME", "XDG_DATA_HOME"],
        "muse" => &["XDG_CONFIG_HOME"],
        // r13-agents: Pi's agent directory (settings, sign-in, models, sessions; its `docs/configuration.md`).
        "pi" => &["PI_CODING_AGENT_DIR"],
        "antigravity" if cfg!(windows) => &["HOME", "USERPROFILE"],
        "antigravity" => &["HOME"],
        "fake" => &["LUMEN_NEXT_INSTANCE_HOME"],
        _ => &[],
    }
}

/// The instances in the file; entries that cannot be read, or whose agent is not one that can have instances, are
/// left out.
pub fn load(home: &Path, fake: bool) -> Vec<InstanceDef> {
    let Ok(text) = std::fs::read_to_string(home.join(FILE)) else { return vec![] };
    let Ok(list) = serde_json::from_str::<Vec<serde_json::Value>>(&text) else {
        eprintln!("lumen-engine: {FILE} is not a list");
        return vec![];
    };
    let mut defs: Vec<InstanceDef> =
        list.into_iter().filter_map(|v| serde_json::from_value::<InstanceDef>(v).ok()).filter(|d| valid(d, fake)).collect();
    // r12-activity: instances kept before tints get theirs in the order they were added, and keep them from now on.
    if fill_tints(&mut defs) {
        keep_now(home, &file_list(home, fake, &defs));
    }
    defs
}

/// r26-engine (item 50): the entries `load` leaves out only because the scripted agent is off here (another Demo
/// agent, kept by a build whose app had it): written back as they were, never lost when the list is written.
fn kept_apart(home: &Path, fake: bool) -> Vec<serde_json::Value> {
    if fake {
        return vec![];
    }
    let Ok(text) = std::fs::read_to_string(home.join(FILE)) else { return vec![] };
    let Ok(list) = serde_json::from_str::<Vec<serde_json::Value>>(&text) else { return vec![] };
    list.into_iter()
        .filter(|v| serde_json::from_value::<InstanceDef>(v.clone()).is_ok_and(|d| !valid(&d, false) && valid(&d, true)))
        .collect()
}

/// The list as the file keeps it: `list`, then what `load` set aside (`kept_apart`).
pub fn file_list(home: &Path, fake: bool, list: &[InstanceDef]) -> serde_json::Value {
    let mut out: Vec<serde_json::Value> =
        list.iter().map(|d| serde_json::to_value(d).expect("an instance serializes")).collect();
    out.extend(kept_apart(home, fake));
    serde_json::Value::Array(out)
}

/// r12-activity: gives each instance without a tint one, in the list's order: the first of the palette that no other
/// instance of its agent wears, or, when all are worn, the one fewest wear (the earliest of those). `true` when one
/// was given.
pub fn fill_tints(list: &mut [InstanceDef]) -> bool {
    let mut given = false;
    for i in 0..list.len() {
        if list[i].tint.is_some_and(|t| t < INSTANCE_TINTS) {
            continue;
        }
        let mut worn = [0u32; INSTANCE_TINTS as usize];
        for d in list.iter().filter(|d| d.base == list[i].base) {
            if let Some(t) = d.tint.filter(|t| *t < INSTANCE_TINTS) {
                worn[t as usize] += 1;
            }
        }
        let least = *worn.iter().min().unwrap_or(&0);
        list[i].tint = worn.iter().position(|n| *n == least).map(|t| t as u8);
        given = true;
    }
    given
}

/// Writes the list back at once (a temporary file moved over the old, so a reader never sees half of it). A failure
/// only means the tints are worked out again next time, the same way.
fn keep_now(home: &Path, list: &serde_json::Value) {
    let Ok(text) = serde_json::to_string_pretty(list) else { return };
    let tmp = home.join(format!("{FILE}.tint"));
    if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, home.join(FILE)).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// An id `<base>~<name>` of letters, digits, `-` and `_` after the sign, of an agent that can have instances.
pub fn valid(d: &InstanceDef, fake: bool) -> bool {
    let Some((base, own)) = d.id.split_once(INSTANCE_SEP) else { return false };
    base == d.base
        && (INSTANCE_BASES.contains(&base) || (fake && base == "fake"))
        && !own.is_empty()
        && own.len() <= 40
        && own.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && !d.home.is_empty()
}

/// A new instance's own part of its id, from its name: "Claude Code (work)" is `work`; one already taken gets `-2`.
pub fn own_id(base: &str, name: &str, taken: &[String]) -> String {
    let base_name = super::describe(base).0.to_lowercase();
    let lower = name.to_lowercase();
    let rest = lower.strip_prefix(&base_name).unwrap_or(&lower);
    let mut s: String = rest
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    s.truncate(32);
    if s.is_empty() {
        s = "2".into();
    }
    let mut id = format!("{base}{INSTANCE_SEP}{s}");
    let mut n = 2;
    while taken.contains(&id) {
        id = format!("{base}{INSTANCE_SEP}{s}-{n}");
        n += 1;
    }
    id
}

impl InstanceDef {
    pub fn shown(&self) -> AgentInstance {
        AgentInstance {
            id: self.id.clone(),
            base: self.base.clone(),
            name: self.name.clone(),
            home: self.home.clone(),
            env: config_vars(&self.base).iter().map(|v| v.to_string()).collect(),
            program: self.program.clone(),
        }
    }

    /// What a run, a look and a sign-in of this instance are given: its program, and its config folder in its agent's
    /// variables.
    pub fn run(&self) -> Arc<InstanceRun> {
        let home = self.home.clone();
        Arc::new(InstanceRun {
            base: self.base.clone(),
            id: self.id.clone(),
            program: self.program.as_ref().map(PathBuf::from),
            env: config_vars(&self.base).iter().map(|v| (v.to_string(), home.clone())).collect(),
            own: vec![],
        })
    }
}

/// An instance: its agent's driver, given its own folder, program and name.
pub struct Instance {
    def: InstanceDef,
    base: Arc<dyn AgentDriver>,
}

impl Instance {
    pub fn new(def: InstanceDef, base: Arc<dyn AgentDriver>) -> Instance {
        Instance { def, base }
    }
}

impl AgentDriver for Instance {
    fn id(&self) -> &str {
        &self.def.id
    }

    fn detect(&self, search: &Search) -> BoxFuture<Agent> {
        let search = search.for_instance(self.def.run());
        let base = self.base.clone();
        let (id, name, base_id, tint) = (self.def.id.clone(), self.def.name.clone(), self.def.base.clone(), self.def.tint);
        Box::pin(async move {
            let mut a = base.detect(&search).await;
            a.id = id;
            a.name = name;
            a.base = Some(base_id);
            a.tint = tint;
            a
        })
    }

    fn run(&self, mut ctx: RunCtx, sink: RunSink) -> BoxFuture<RunOutcome> {
        let run = self.def.run();
        // Its folder is made before its first start: an agent may refuse a config folder that is not there.
        let _ = std::fs::create_dir_all(&self.def.home);
        ctx.search = ctx.search.for_instance(run.clone());
        let sink = sink.as_instance(&run.base, &run.id);
        self.base.run(ctx, sink)
    }
}

/// An instance's folder of Lumen's own, in the data folder.
pub fn own_home(data: &Path, id: &str) -> PathBuf {
    data.join("instances").join(id.replace(INSTANCE_SEP, "-"))
}

/// Whether an id is another instance's.
pub fn is_instance(id: &str) -> bool {
    base_of(id) != id
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(id: &str, base: &str) -> InstanceDef {
        InstanceDef { id: id.into(), base: base.into(), name: "x".into(), home: "/h".into(), program: None, tint: None }
    }

    #[test]
    fn each_instance_keeps_its_own_tint() {
        // Kept before tints: given in the order they were added, each agent's apart.
        let mut l = vec![def("claude~two", "claude"), def("claude~work", "claude"), def("codex~two", "codex")];
        assert!(fill_tints(&mut l));
        assert_eq!(l.iter().map(|d| d.tint).collect::<Vec<_>>(), [Some(0), Some(1), Some(0)]);
        assert!(!fill_tints(&mut l), "nothing more to give");
        // Removing one never re-colours the others; a new one takes the tint that was freed.
        l.remove(0);
        l.push(def("claude~three", "claude"));
        fill_tints(&mut l);
        assert_eq!(l.iter().map(|d| (d.id.as_str(), d.tint)).collect::<Vec<_>>(), [("claude~work", Some(1)), ("codex~two", Some(0)), ("claude~three", Some(0))]);
        // More than the palette: the one fewest wear.
        let mut l: Vec<InstanceDef> = (0..6).map(|i| def(&format!("claude~n{i}"), "claude")).collect();
        fill_tints(&mut l);
        assert_eq!(l.iter().map(|d| d.tint.unwrap()).collect::<Vec<_>>(), [0, 1, 2, 3, 0, 1]);
        // A tint this version does not have is given again.
        let mut l = vec![InstanceDef { tint: Some(9), ..def("claude~x", "claude") }];
        fill_tints(&mut l);
        assert_eq!(l[0].tint, Some(0));
    }

    #[test]
    fn tints_are_kept_in_the_file_when_first_given() {
        let dir = std::env::temp_dir().join(format!("lumen-tints-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(FILE), r#"[{"id":"claude~a","base":"claude","name":"A","home":"/h"},{"id":"claude~b","base":"claude","name":"B","home":"/h"}]"#).unwrap();
        let l = load(&dir, false);
        assert_eq!(l.iter().map(|d| d.tint).collect::<Vec<_>>(), [Some(0), Some(1)]);
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(text.contains(r#""tint": 1"#), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_instance_id_is_its_agent_and_a_plain_name() {
        assert!(valid(&def("claude~work", "claude"), false));
        assert!(!valid(&def("claude~", "claude"), false));
        assert!(!valid(&def("claude~a b", "claude"), false));
        assert!(!valid(&def("codex~work", "claude"), false), "its id's agent is its agent");
        assert!(!valid(&def("acp:goose~2", "acp:goose"), false), "an ACP agent is added again as another entry");
        assert!(!valid(&def("fake~two", "fake"), false));
        assert!(valid(&def("fake~two", "fake"), true), "the demo agent where it runs (tests)");
    }

    #[test]
    fn a_new_ones_id_comes_from_its_name() {
        assert_eq!(own_id("claude", "Claude Code (work)", &[]), "claude~work");
        assert_eq!(own_id("claude", "Personal", &[]), "claude~personal");
        assert_eq!(own_id("codex", "Codex", &[]), "codex~2");
        assert_eq!(own_id("claude", "Work", &["claude~work".into()]), "claude~work-2");
    }

    #[test]
    fn each_agent_keeps_its_folder_in_its_own_variable() {
        assert_eq!(config_vars("claude"), ["CLAUDE_CONFIG_DIR"]);
        assert_eq!(config_vars("codex"), ["CODEX_HOME"]);
        assert_eq!(config_vars("cursor"), ["CURSOR_CONFIG_DIR"]);
        assert_eq!(config_vars("opencode"), ["XDG_CONFIG_HOME", "XDG_DATA_HOME"]);
        let r = InstanceDef { home: "/data/instances/claude-work".into(), ..def("claude~work", "claude") }.run();
        assert_eq!(r.env, vec![("CLAUDE_CONFIG_DIR".to_string(), "/data/instances/claude-work".to_string())]);
    }
}
