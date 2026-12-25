//! Model discovery for user-configured ACP programs. Never run an arbitrary command just to fill a menu.
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

use lumen_proto::{Agent, AgentAbility, AgentsEvent, Event, Model};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{AcpConfig, config_option};
use crate::engine::State;

pub(crate) type Cache = HashMap<String, Catalogue>;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Catalogue {
    key: [u8; 32],
    models: Vec<Model>,
    default: Option<String>,
    option: Option<String>,
    pub(super) effort: Option<(String, Vec<String>)>,
}

// Bind a saved list to the program, arguments and environment without storing those values in the database.
pub(super) fn key(config: &AcpConfig) -> [u8; 32] {
    let env: BTreeMap<_, _> = config.environment.iter().collect();
    let bytes = serde_json::to_vec(&(&config.command, &config.arguments, env)).expect("ACP settings serialize");
    ring::digest::digest(&ring::digest::SHA256, &bytes).as_ref().try_into().unwrap()
}

pub(crate) fn restore(home: &Path, json: Option<&str>) -> Cache {
    let Some(mut saved) = json.and_then(|s| serde_json::from_str::<Cache>(s).ok()) else { return Cache::new() };
    super::configs(home)
        .into_iter()
        .filter_map(|config| {
            let id = format!("acp:{}", config.id);
            saved.remove(&id).filter(|c| c.key == key(&config)).map(|c| (id, c))
        })
        .collect()
}

impl State {
    fn save_acp_models(&self) {
        self.store.put_meta("acpModels", serde_json::to_string(&self.acp_models).expect("model lists serialize"));
    }

    pub(crate) fn forget_acp_models(&mut self, id: &str) {
        if self.acp_models.remove(id).is_some() {
            self.save_acp_models();
        }
    }

    pub(crate) fn restore_acp_models(&self, agent: &mut Agent) {
        if agent.installed
            && let Some(c) = self.acp_models.get(&agent.id)
        {
            c.apply(agent);
        }
    }

    /// A load may omit options. Retain the last real list and never promote a resumed thread's model
    /// to the agent-wide default.
    pub(super) fn session_catalogue(
        &mut self,
        id: &str,
        key: [u8; 32],
        result: &Value,
        loading: bool,
    ) -> Option<Catalogue> {
        let old = self.acp_models.get(id).filter(|c| c.key == key);
        let (models, current, option) = choices(result);
        if models.is_empty() {
            return old.cloned();
        }
        let default = if loading { old.and_then(|c| c.default.clone()) } else { current };
        let default = default.filter(|d| models.iter().any(|m| &m.id == d));
        let effort = config_option(result, "thought_level").filter(|(_, values)| !values.is_empty());
        let c = Catalogue { key, models, default, option, effort };
        if old != Some(&c) {
            let agent = self.agents.iter_mut().find(|a| a.id == id)?;
            c.apply(agent);
            self.acp_models.insert(id.to_owned(), c.clone());
            self.save_acp_models();
            self.emit(Event::Agents(AgentsEvent { agents: self.agents.clone() }));
        }
        Some(c)
    }
}

impl Catalogue {
    fn apply(&self, a: &mut Agent) {
        a.models.clone_from(&self.models);
        a.default_model.clone_from(&self.default);
        a.can.retain(|v| *v != AgentAbility::Effort);
        if self.effort.is_some() {
            a.can.push(AgentAbility::Effort);
        }
        a.efforts = self.effort.as_ref().map(|(_, levels)| levels.clone());
    }

    pub(super) fn resolve(&self, want: &str) -> Option<&str> {
        if let Some(m) = self.models.iter().find(|m| m.id == want) {
            return Some(&m.id);
        }
        let mut named = self.models.iter().filter(|m| m.name.eq_ignore_ascii_case(want));
        let hit = named.next()?;
        named.next().is_none().then_some(hit.id.as_str())
    }

    pub(super) fn option(&self) -> Option<&str> {
        self.option.as_deref()
    }
}

/// The legacy model list or a flat/grouped model selector. Only retain fields used by the picker.
pub(crate) fn choices(result: &Value) -> (Vec<Model>, Option<String>, Option<String>) {
    let mut models = Vec::<Model>::new();
    fn add(models: &mut Vec<Model>, v: &Value, id: Option<&str>) {
        let Some(id) = id.filter(|s| !s.trim().is_empty()) else { return };
        if models.iter().any(|m| m.id == id) {
            return;
        }
        let name = v["name"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or(id);
        models.push(Model { id: id.to_owned(), name: name.to_owned(), ..Default::default() });
    }
    let m = &result["models"];
    if let Some(list) = m["availableModels"].as_array() {
        for x in list {
            add(&mut models, x, x["modelId"].as_str());
        }
        if !models.is_empty() {
            return (models, m["currentModelId"].as_str().map(str::to_owned), None);
        }
    }
    let opt = result["configOptions"].as_array().and_then(|opts| {
        opts.iter().find(|o| o["category"] == "model" || (o["category"].is_null() && o["id"] == "model"))
    });
    let Some(opt) = opt else { return (models, None, None) };
    let mut push = |x: &Value| add(&mut models, x, x["value"].as_str().or_else(|| x["id"].as_str()));
    for row in opt["options"].as_array().into_iter().flatten() {
        match row["options"].as_array() {
            Some(group) => group.iter().for_each(&mut push),
            None => push(row),
        }
    }
    (models, opt["currentValue"].as_str().map(str::to_owned), opt["id"].as_str().map(str::to_owned))
}
