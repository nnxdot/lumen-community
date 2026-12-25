//! Settings (`docs/SETTINGS.md`): what new threads start with, the name this computer is shown by, what the engine
//! is, and the ACP agents in `acp-agents.json`, added and removed while the engine runs.

use std::{collections::BTreeMap, path::Path, sync::Arc};

use lumen_proto::*;
use serde_json::{Map, Value};

use crate::{
    agents::{
        AgentDriver,
        acp::{self, Acp, AcpConfig},
    },
    engine::{ApiError, ApiResult, Engine, State},
};

/// One change to the ACP list at a time (the file is read, changed and written whole).
static ACP_EDIT: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const TEXT_MAX: usize = 200;

fn plain(s: &str) -> bool {
    !s.chars().any(char::is_control)
}

fn unauthorized(m: &str) -> ApiError {
    ApiError::new(ErrorCode::Unauthorized, m)
}

/// A model or an effort as a setting: at most 200 characters, one line.
fn short_text(field: &str, v: &str) -> ApiResult<()> {
    if v.chars().count() > TEXT_MAX || !plain(v) {
        return Err(ApiError::bad(format!("{field}: at most {TEXT_MAX} characters on one line")));
    }
    Ok(())
}

fn merge(
    into: &mut BTreeMap<String, String>,
    change: BTreeMap<String, String>,
    known: &[String],
    field: &str,
) -> ApiResult<()> {
    for (agent, v) in change {
        if !known.contains(&agent) {
            return Err(ApiError::bad(format!("{field}: no agent {agent}")));
        }
        if v.is_empty() {
            into.remove(&agent);
        } else {
            short_text(field, &v)?;
            into.insert(agent, v);
        }
    }
    Ok(())
}

/// r23-dictionary: her list as given, trimmed: a word on one line of 1 to 60 characters, its sounds the same, at most
/// five, none twice and none the word itself; a word given twice is kept once, with the sounds of both. One wrong entry
/// changes nothing.
pub(crate) fn dictionary(given: Vec<DictWord>) -> ApiResult<Vec<DictWord>> {
    let text = |what: &str, s: &str| -> ApiResult<String> {
        let t = s.trim();
        if t.is_empty() || t.chars().count() > DICT_TEXT_MAX || !plain(t) {
            return Err(ApiError::bad(format!("dictionary: a {what} is 1 to {DICT_TEXT_MAX} characters on one line")));
        }
        Ok(t.split_whitespace().collect::<Vec<_>>().join(" "))
    };
    let mut out: Vec<DictWord> = Vec::new();
    for w in given {
        let word = text("word", &w.word)?;
        let at = match out.iter().position(|o| o.word.to_lowercase() == word.to_lowercase()) {
            Some(i) => i,
            None => {
                out.push(DictWord { word: word.clone(), sounds: vec![] });
                out.len() - 1
            }
        };
        for s in w.sounds {
            let s = text("sound", &s)?;
            let e = &mut out[at];
            let low = s.to_lowercase();
            if low != e.word.to_lowercase() && !e.sounds.iter().any(|x| x.to_lowercase() == low) {
                e.sounds.push(s);
            }
        }
        if out[at].sounds.len() > DICT_SOUNDS_MAX {
            return Err(ApiError::bad(format!("dictionary: at most {DICT_SOUNDS_MAX} sounds for a word")));
        }
    }
    if out.len() > DICT_MAX {
        return Err(ApiError::bad(format!("dictionary: at most {DICT_MAX} words")));
    }
    Ok(out)
}

impl State {
    /// Keeps the settings and tells every synced connection.
    pub(crate) fn put_settings(&mut self, next: Settings) {
        if next == self.settings {
            return;
        }
        let shown = next.machine_name.clone().unwrap_or_else(|| self.host.clone());
        let renamed = shown != self.machine.name;
        self.settings = next;
        self.store.put_meta("settings", serde_json::to_string(&self.settings).expect("settings serialize"));
        if renamed {
            self.machine.name = shown;
            // SET.md: members see every computer of the set; a guest this one alone.
            crate::set::door::emit_machines(self);
        }
        let settings = self.settings.clone();
        self.emit(Event::Settings(SettingsEvent { settings }));
    }
}

impl Engine {
    fn about(&self, st: &State, local: bool) -> About {
        About {
            version: self.info.version.clone(),
            protocol: self.info.protocol,
            os: st.machine.os,
            arch: std::env::consts::ARCH.to_string(),
            host_name: st.host.clone(),
            started_at: self.started_at,
            pid: std::process::id(),
            data_dir: local.then(|| self.home.to_string_lossy().into_owned()),
        }
    }

    pub(crate) fn settings_get(&self, local: bool) -> SettingsGetReply {
        let st = self.lock();
        let acp = local.then(|| {
            acp::configs(&self.home)
                .into_iter()
                .map(|c| AcpAgent {
                    id: c.id,
                    name: c.name,
                    command: c.command,
                    arguments: c.arguments,
                    env: {
                        let mut k: Vec<String> = c.environment.into_keys().collect();
                        k.sort();
                        k
                    },
                    bot: c.bot,
                })
                .collect()
        });
        let fake = self.drivers_now().iter().any(|d| d.id() == "fake");
        let instances =
            local.then(|| crate::agents::instance::load(&self.home, fake).iter().map(|d| d.shown()).collect());
        SettingsGetReply { settings: st.settings.clone(), about: self.about(&st, local), acp, instances }
    }

    pub(crate) fn settings_set(&self, local: bool, p: SettingsSetParams) -> ApiResult<SettingsReply> {
        let known: Vec<String> = self.drivers_now().iter().map(|d| d.id().to_string()).collect();
        let mut st = self.lock();
        let mut next = st.settings.clone();
        if let Some(a) = p.default_agent {
            if a.is_empty() {
                next.default_agent = None;
            } else if known.contains(&a) {
                next.default_agent = Some(a);
            } else {
                return Err(ApiError::bad(format!("defaultAgent: no agent {a}")));
            }
        }
        if let Some(m) = p.utility_models {
            for (agent, choice) in &m {
                if choice.is_empty() {continue;}
                if let Some(local)=choice.strip_prefix(crate::utility::LOCAL) {
                    if !crate::utility::valid(local) || local.to_ascii_lowercase().contains("cloud") {return Err(ApiError::bad("Use a local model name"))}
                } else if !crate::utility::valid(choice) || !st.agents.iter().any(|a| a.id==*agent && a.models.iter().any(|model|model.id==*choice)) {
                    return Err(ApiError::bad("Unknown utility model"));
                }
            }
            merge(&mut next.utility_models,m,&known,"utilityModels")?;
        }
        if let Some(m) = p.default_models {
            merge(&mut next.default_models, m, &known, "defaultModels")?;
        }
        if let Some(m) = p.default_efforts {
            merge(&mut next.default_efforts, m, &known, "defaultEfforts")?;
        }
        if let Some(a) = p.default_access {
            if a == Access::Unknown {
                return Err(ApiError::bad("defaultAccess: unknown access level"));
            }
            if a == Access::FullAccess && !local {
                return Err(unauthorized("Full access as the default is set at the computer"));
            }
            next.default_access = a;
        }
        if let Some(w) = p.default_worktree {
            next.default_worktree = w;
        }
        if let Some(a) = p.auto_done {
            if a.days > 365 {
                return Err(ApiError::bad("autoDone: at most 365 days"));
            }
            next.auto_done = (a.days > 0 || a.merged).then_some(a);
        }
        if let Some(a) = p.auto_archive {
            if matches!(a, AutoArchive::AfterDays { days } if !(1..=365).contains(&days)) {
                return Err(ApiError::bad("autoArchive: 1 to 365 days"));
            }
            next.auto_archive = a;
        }
        if let Some(n) = p.machine_name {
            if !local {
                return Err(unauthorized("the computer's name is set at the computer"));
            }
            let n = n.trim();
            if n.is_empty() {
                next.machine_name = None;
            } else if n.chars().count() > MACHINE_NAME_MAX || !plain(n) {
                return Err(ApiError::bad(format!("machineName: 1 to {MACHINE_NAME_MAX} characters on one line")));
            } else {
                next.machine_name = Some(n.to_string());
            }
        }
        if let Some(on) = p.threads_use_lumen {
            next.threads_use_lumen = on;
        }
        // r22-reach (REACH.md): reaching her other computers.
        if let Some(m) = p.threads_reach {
            if m == ReachMode::Unknown {
                return Err(ApiError::bad("threadsReach: off, ask or allowed"));
            }
            next.threads_reach = Some(m);
        }
        if let Some(l) = p.reach_computers {
            next.reach_computers = (!l.is_empty()).then_some(l);
        }
        if let Some(l) = p.reach_always {
            next.reach_always.retain(|m| l.contains(m));
        }
        if let Some(k) = p.keep_awake {
            next.keep_awake = (!k).then_some(false);
        }
        if let Some(n) = p.name_threads {
            next.name_threads = (!n).then_some(false);
        }
        if let Some(d) = p.dictionary {
            next.dictionary = dictionary(d)?;
        }
        // r26-helpers (item 3): the level helpers run at, or "" for the rule (`spawn::helper_access`).
        if let Some(a) = p.helper_access {
            next.helper_access = match a.trim() {
                "" => None,
                a => Some(
                    serde_json::from_value::<Access>(serde_json::json!(a))
                        .ok()
                        .filter(|a| *a != Access::Unknown)
                        .ok_or_else(|| ApiError::bad("helperAccess: plan, acceptEdits, auto, fullAccess or \"\""))?,
                ),
            };
        }
        // Round 26 (lane newthread): her stars, as a whole list (lumen-proto `favourites.rs`).
        if let Some(f) = p.favourites {
            next.favourites = f.tidy().map_err(ApiError::bad)?;
        }
        // Round 27 (lane lists, Sam's 96): her own order of the Inbox and Threads (lumen-proto `list_order.rs`).
        if let Some(o) = p.list_orders {
            next.list_orders = o.tidy().map_err(ApiError::bad)?;
        }
        // Round 28 (lane folders, Sam's 105): her folders (lumen-proto `thread_folders.rs`); a gone folder leaves her order.
        if let Some(f) = p.thread_folders {
            next.thread_folders = tidy_folders(f).map_err(ApiError::bad)?;
        }
        orders_without_gone_folders(&mut next.list_orders, &next.thread_folders);
        if let Some(t) = p.default_theme {
            next.default_theme = Engine::theme_default_from(&st, t.trim())?;
        }
        let archive = next.auto_archive != st.settings.auto_archive || next.auto_done != st.settings.auto_done;
        st.put_settings(next);
        self.awake.set_on(st.settings.keep_awake != Some(false), &self.runs_alive);
        let reply = SettingsReply { settings: st.settings.clone() };
        drop(st);
        // The clock looks at once under a new archive rule (filing.rs).
        if archive {
            self.snooze.notify_one();
        }
        Ok(reply)
    }

    /// Adds an ACP agent or replaces one, in the file and in the list, and looks for it.
    pub(crate) async fn acp_put(self: &Arc<Self>, p: AcpPutParams) -> ApiResult<AcpPutReply> {
        let id = p.id.trim().to_string();
        if id.is_empty() || id.len() > 40 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Err(ApiError::bad("id: 1 to 40 letters, digits, - or _"));
        }
        let command = p.command.trim().to_string();
        if command.is_empty() || command.len() > 4096 || !plain(&command) {
            return Err(ApiError::bad("command: a program on one line"));
        }
        let name = p.name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
        if name.as_ref().is_some_and(|n| n.chars().count() > 64 || !plain(n)) {
            return Err(ApiError::bad("name: at most 64 characters on one line"));
        }
        let arguments = p.arguments.unwrap_or_default();
        if arguments.len() > 64 || arguments.iter().any(|a| a.len() > 4096 || a.contains('\0')) {
            return Err(ApiError::bad("arguments: at most 64, each one 4,096 bytes at most"));
        }
        if let Some(env) = &p.env {
            let name_ok = |k: &str| {
                let mut c = k.chars();
                c.next().is_some_and(|f| f.is_ascii_alphabetic() || f == '_')
                    && c.all(|x| x.is_ascii_alphanumeric() || x == '_')
            };
            if env.len() > 64
                || env.iter().any(|(k, v)| !name_ok(k) || k.len() > 128 || v.contains('\0') || v.len() > 8192)
            {
                return Err(ApiError::bad("env: names of letters, digits and _, values without NUL"));
            }
        }
        let agent_id = format!("acp:{id}");
        let _edit = ACP_EDIT.lock().await;
        self.busy_agent(&agent_id)?;
        let mut list = acp::entries(&self.home);
        let at = list.iter().position(|v| v.get("id").and_then(Value::as_str) == Some(id.as_str()));
        let mut entry = Map::new();
        entry.insert("id".into(), Value::String(id.clone()));
        if let Some(n) = &name {
            entry.insert("name".into(), Value::String(n.clone()));
        }
        entry.insert("command".into(), Value::String(command));
        entry.insert("arguments".into(), Value::Array(arguments.into_iter().map(Value::String).collect()));
        let environment = match p.env {
            Some(env) => Some(Value::Object(env.into_iter().map(|(k, v)| (k, Value::String(v))).collect())),
            None => at.and_then(|i| list[i].get("environment").cloned()),
        };
        if let Some(e) = environment {
            entry.insert("environment".into(), e);
        }
        // ICONS.md: a bot, as given, or as the entry was.
        let bot =
            p.bot.unwrap_or_else(|| at.and_then(|i| list[i].get("bot").and_then(Value::as_bool)).unwrap_or(false));
        if bot {
            entry.insert("bot".into(), Value::Bool(true));
        }
        let entry = Value::Object(entry);
        let config: AcpConfig = serde_json::from_value(entry.clone()).map_err(|e| ApiError::bad(e.to_string()))?;
        match at {
            Some(i) => list[i] = entry,
            None => list.push(entry),
        }
        write_list(&self.home, &list).await?;
        let driver: Arc<dyn AgentDriver> = Arc::new(Acp::new(config));
        let agent = driver.detect(&self.search).await;
        {
            let mut ds = self.drivers.write().unwrap_or_else(|p| p.into_inner());
            match ds.iter().position(|d| d.id() == agent_id) {
                Some(i) => ds[i] = driver,
                // Before the demo agent, which is always last.
                None => {
                    let i = ds.iter().position(|d| d.id() == "fake").unwrap_or(ds.len());
                    ds.insert(i, driver);
                }
            }
        }
        let order: Vec<String> = self.drivers_now().iter().map(|d| d.id().to_string()).collect();
        let mut st = self.lock();
        st.forget_acp_models(&agent_id);
        let mut agents: Vec<Agent> = Vec::with_capacity(order.len());
        for oid in &order {
            if *oid == agent_id {
                agents.push(agent.clone());
            } else if let Some(a) = st.agents.iter().find(|a| &a.id == oid) {
                agents.push(a.clone());
            } else {
                agents.push(crate::agents::placeholder(oid));
            }
        }
        st.agents = agents;
        let agents = st.agents.clone();
        st.emit(Event::Agents(AgentsEvent { agents }));
        if !st.usage.iter().any(|u| u.agent_id == agent_id) {
            st.usage.push(crate::usage::unreadable(&agent_id));
            let usage = st.usage.clone();
            st.emit(Event::Usage(UsageEvent { usage }));
        }
        Ok(AcpPutReply { agent })
    }

    /// Takes an ACP agent off the file and the list. Its threads stay.
    pub(crate) async fn acp_remove(&self, id: &str) -> ApiResult<()> {
        let id = id.strip_prefix("acp:").unwrap_or(id).to_string();
        let agent_id = format!("acp:{id}");
        let _edit = ACP_EDIT.lock().await;
        self.busy_agent(&agent_id)?;
        let mut list = acp::entries(&self.home);
        let before = list.len();
        list.retain(|v| v.get("id").and_then(Value::as_str) != Some(id.as_str()));
        if list.len() == before {
            return Err(ApiError::not_found(format!("no ACP agent {id}")));
        }
        write_list(&self.home, &list).await?;
        self.drivers.write().unwrap_or_else(|p| p.into_inner()).retain(|d| d.id() != agent_id);
        let mut st = self.lock();
        st.forget_acp_models(&agent_id);
        st.agents.retain(|a| a.id != agent_id);
        let agents = st.agents.clone();
        st.emit(Event::Agents(AgentsEvent { agents }));
        if st.usage.iter().any(|u| u.agent_id == agent_id) {
            st.usage.retain(|u| u.agent_id != agent_id);
            let usage = st.usage.clone();
            st.emit(Event::Usage(UsageEvent { usage }));
        }
        let mut next = st.settings.clone();
        if next.default_agent.as_deref() == Some(agent_id.as_str()) {
            next.default_agent = None;
        }
        next.utility_models.remove(&agent_id);
        next.default_models.remove(&agent_id);
        next.default_efforts.remove(&agent_id);
        next.favourites.forget(&agent_id);
        st.put_settings(next);
        drop(st);
        // r13-agents: its own environment values go with it, secrets and all.
        self.agent_env_forget(&agent_id);
        Ok(())
    }

    /// r11-more (AGENTSETUP.md, "Several of one agent"): adds another instance of an agent, or changes one, in the
    /// file and in the list, and looks for it.
    pub(crate) async fn instance_put(self: &Arc<Self>, p: InstancePutParams) -> ApiResult<InstancePutReply> {
        use crate::agents::instance::{self, Instance, InstanceDef};
        let name = p.name.trim().to_string();
        if name.is_empty() || name.chars().count() > 64 || !plain(&name) {
            return Err(ApiError::bad("name: 1 to 64 characters on one line"));
        }
        let path_ok = |v: &str| v.len() <= 4096 && plain(v) && Path::new(v).is_absolute();
        if p.home.as_deref().is_some_and(|h| !h.is_empty() && !path_ok(h)) {
            return Err(ApiError::bad("home: a whole path to a folder"));
        }
        if p.program.as_deref().is_some_and(|h| !h.is_empty() && !path_ok(h)) {
            return Err(ApiError::bad("program: a whole path to a program"));
        }
        let _edit = ACP_EDIT.lock().await;
        let fake = self.drivers_now().iter().any(|d| d.id() == "fake");
        let mut list = instance::load(&self.home, fake);
        let def = match &p.id {
            Some(id) => {
                let Some(was) = list.iter().find(|d| &d.id == id).cloned() else {
                    return Err(ApiError::not_found(format!("no instance {id}")));
                };
                self.busy_agent(id)?;
                InstanceDef {
                    name,
                    home: match p.home.as_deref() {
                        Some("") => instance::own_home(&self.home, id).to_string_lossy().into_owned(),
                        Some(h) => h.to_string(),
                        None => was.home.clone(),
                    },
                    program: match p.program.as_deref() {
                        Some("") => None,
                        Some(x) => Some(x.to_string()),
                        None => was.program.clone(),
                    },
                    ..was
                }
            }
            None => {
                let base = p.base.clone().unwrap_or_default();
                if !(INSTANCE_BASES.contains(&base.as_str()) || (fake && base == "fake")) {
                    return Err(ApiError::bad(format!("base: {base} can't have another instance here")));
                }
                if self.driver(&base).is_none() {
                    return Err(ApiError::not_found(format!("no agent {base}")));
                }
                let mut taken: Vec<String> = list.iter().map(|d| d.id.clone()).collect();
                taken.extend(self.drivers_now().iter().map(|d| d.id().to_string()));
                let id = instance::own_id(&base, &name, &taken);
                let home = match p.home.as_deref() {
                    Some(h) if !h.is_empty() => h.to_string(),
                    _ => instance::own_home(&self.home, &id).to_string_lossy().into_owned(),
                };
                InstanceDef { id, base, name, home, program: p.program.clone().filter(|x| !x.is_empty()), tint: None }
            }
        };
        if !instance::valid(&def, fake) {
            return Err(ApiError::bad("not an instance Lumen can keep"));
        }
        // Lumen's own folder is made at once, readable by this user only: it will hold a sign-in.
        if Path::new(&def.home).starts_with(&self.home) {
            std::fs::create_dir_all(&def.home).map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&def.home, std::fs::Permissions::from_mode(0o700));
            }
        }
        match list.iter().position(|d| d.id == def.id) {
            Some(i) => list[i] = def.clone(),
            None => list.push(def.clone()),
        }
        // r12-activity: a new one is given its tint here, kept from now on.
        instance::fill_tints(&mut list);
        let def = list.iter().find(|d| d.id == def.id).cloned().unwrap_or(def);
        write_file(&self.home, instance::FILE, &instance::file_list(&self.home, fake, &list)).await?;
        let base = self.driver(&def.base).ok_or_else(|| ApiError::not_found(format!("no agent {}", def.base)))?;
        let driver: Arc<dyn AgentDriver> = Arc::new(Instance::new(def.clone(), base));
        let mut agent = driver.detect(&self.search).await;
        self.restore_agy(&mut agent).await;
        // r12-settings: its sign-in is its own, read by its own look (its folder, its program). Until that look ends it
        // is "checking": `detect` reads no sign-in, so before this it showed as signed in until Check was pressed.
        agent.checking = agent.installed;
        {
            let mut ds = self.drivers.write().unwrap_or_else(|p| p.into_inner());
            match ds.iter().position(|d| d.id() == def.id) {
                Some(i) => ds[i] = driver,
                // After its agent and the agent's other instances.
                None => {
                    let i = ds.iter().rposition(|d| base_of(d.id()) == def.base).map(|i| i + 1).unwrap_or(ds.len());
                    ds.insert(i, driver);
                }
            }
        }
        self.list_agent(&agent);
        if agent.checking {
            let (me, id) = (self.clone(), def.id.clone());
            tokio::spawn(async move { me.probe_only(Some(&id)).await });
        }
        Ok(InstancePutReply { instance: def.shown(), agent })
    }

    /// r11-more: takes another instance off the file and the list. Its threads stay; its config folder (its sign-in)
    /// is left where it is.
    pub(crate) async fn instance_remove(&self, id: &str) -> ApiResult<()> {
        use crate::agents::instance;
        if base_of(id) == id {
            return Err(ApiError::bad(format!("{id} is an agent's first instance, which stays")));
        }
        let _edit = ACP_EDIT.lock().await;
        self.busy_agent(id)?;
        let fake = self.drivers_now().iter().any(|d| d.id() == "fake");
        let mut list = instance::load(&self.home, fake);
        let before = list.len();
        list.retain(|d| d.id != id);
        if list.len() == before {
            return Err(ApiError::not_found(format!("no instance {id}")));
        }
        write_file(&self.home, instance::FILE, &instance::file_list(&self.home, fake, &list)).await?;
        self.unlist_agent(id);
        if let Some(path) = self.lock().agy_scopes.remove(id) {
            let _ = std::fs::remove_file(path);
        }
        // r13-agents: its own environment values go with it, secrets and all.
        self.agent_env_forget(id);
        Ok(())
    }

    /// An agent just looked for, in the list in the drivers' order, and its usage.
    fn list_agent(&self, agent: &Agent) {
        self.list_agent_now(agent);
        // r22-updates: how it is updated here.
        self.update_ways_now();
    }

    fn list_agent_now(&self, agent: &Agent) {
        let order: Vec<String> = self.drivers_now().iter().map(|d| d.id().to_string()).collect();
        let mut st = self.lock();
        let mut agents: Vec<Agent> = Vec::with_capacity(order.len());
        for oid in &order {
            if *oid == agent.id {
                agents.push(agent.clone());
            } else if let Some(a) = st.agents.iter().find(|a| &a.id == oid) {
                agents.push(a.clone());
            } else {
                agents.push(crate::agents::placeholder(oid));
            }
        }
        st.agents = agents;
        let agents = st.agents.clone();
        st.emit(Event::Agents(AgentsEvent { agents }));
        if !st.usage.iter().any(|u| u.agent_id == agent.id) {
            st.usage.push(crate::usage::unreadable(&agent.id));
            let usage = st.usage.clone();
            st.emit(Event::Usage(UsageEvent { usage }));
        }
    }

    /// An agent off the drivers, the list, its usage and the settings that name it.
    fn unlist_agent(&self, agent_id: &str) {
        self.drivers.write().unwrap_or_else(|p| p.into_inner()).retain(|d| d.id() != agent_id);
        let mut st = self.lock();
        st.agents.retain(|a| a.id != agent_id);
        let agents = st.agents.clone();
        st.emit(Event::Agents(AgentsEvent { agents }));
        if st.usage.iter().any(|u| u.agent_id == agent_id) {
            st.usage.retain(|u| u.agent_id != agent_id);
            let usage = st.usage.clone();
            st.emit(Event::Usage(UsageEvent { usage }));
        }
        let mut next = st.settings.clone();
        if next.default_agent.as_deref() == Some(agent_id) {
            next.default_agent = None;
        }
        next.utility_models.remove(agent_id);
        next.default_models.remove(agent_id);
        next.default_efforts.remove(agent_id);
        next.favourites.forget(agent_id);
        st.put_settings(next);
    }

    /// `conflict` while a thread with this agent is working or waiting.
    fn busy_agent(&self, agent_id: &str) -> ApiResult<()> {
        let st = self.lock();
        let busy = st.threads.values().any(|t| {
            t.rec.shell.agent_id == agent_id && matches!(t.rec.shell.run, RunState::Working | RunState::Waiting)
        });
        if busy { Err(ApiError::conflict(format!("a thread with {agent_id} is working"))) } else { Ok(()) }
    }
}

/// r11-more: a list file of the data folder written whole, readable by this user only (as `write_list`).
async fn write_file(home: &Path, file: &'static str, list: &Value) -> ApiResult<()> {
    let text = serde_json::to_string_pretty(list).expect("a list serializes") + "\n";
    let home = home.to_path_buf();
    tokio::task::spawn_blocking(move || -> std::io::Result<()> {
        use std::io::Write;
        let tmp = home.join(format!("{file}.new"));
        let mut f = crate::util::create_private(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, home.join(file))
    })
    .await
    .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?
    .map_err(|e| ApiError::new(ErrorCode::Internal, format!("{file}: {e}")))
}

/// Writes `acp-agents.json` whole, readable by this user only (an environment may hold a key): a new file beside it,
/// then moved over it.
async fn write_list(home: &Path, list: &[Value]) -> ApiResult<()> {
    let text = serde_json::to_string_pretty(list).expect("a list serializes") + "\n";
    let home = home.to_path_buf();
    tokio::task::spawn_blocking(move || -> std::io::Result<()> {
        use std::io::Write;
        let tmp = home.join("acp-agents.json.new");
        let mut f = crate::util::create_private(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, home.join("acp-agents.json"))
    })
    .await
    .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?
    .map_err(|e| ApiError::new(ErrorCode::Internal, format!("acp-agents.json: {e}")))
}
