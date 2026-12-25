//! r24-tools (Sam's item 12, "make sure it updates like the ones on the app so we dont have to release a whole lumen
//! update just for this"): the models and effort levels agents see through Lumen's tools are the engine's live list,
//! the same `Agent.models` / `Model.efforts` / `Agent.efforts` the app's model menu reads (`effortsOf` in
//! `app/src/lib/agents-a.ts`), as each agent's own program last gave them (`probe.rs` and each agent's probe). Nothing
//! here names a model or a level: a model or a level an agent's program starts listing reaches agents at once.
//!
//! - `list_agents` gives each agent's models with their provider and their own levels, its default model and effort
//!   (her settings first, as the app's New Thread does), and whether it is signed out ([`listed`]).
//! - `spawn_agent`, `configure_thread`, `create_schedule` and `computer_start_agent` take `effort`, checked against the
//!   chosen model's levels: a level it doesn't have is refused with the ones it does ([`choose`], [`check_effort`]).

use lumen_proto::*;
use serde_json::{Value, json};

/// A model's effort levels as the app's menu offers them: its own where the engine gives them (`[]` says none), else
/// the agent's, else none. A model the list doesn't hold takes the agent's.
pub(crate) fn levels_of(agent: &Agent, model: Option<&str>) -> Vec<String> {
    let m = model.and_then(|id| agent.models.iter().find(|m| m.id == id));
    m.and_then(|m| m.efforts.clone()).or_else(|| agent.efforts.clone()).unwrap_or_default()
}

/// A model named in a call, as the agent's list has it: its id, or a model's name said in any case ("Gemini 4 Neon"
/// is `gemini-4-neon`). One the list doesn't hold is passed on as given (an agent may take ids it doesn't list).
pub(crate) fn model_id(agent: &Agent, given: &str) -> String {
    let g = given.trim();
    if agent.models.iter().any(|m| m.id == g) {
        return g.to_string();
    }
    let named: Vec<&Model> = agent.models.iter().filter(|m| m.name.eq_ignore_ascii_case(g)).collect();
    match named.as_slice() {
        [one] => one.id.clone(),
        _ => g.to_string(),
    }
}

/// Daybreak choices are only valid on the Codex account which advertises them.
/// Unlike a custom model id they must never be passed through unchecked.
pub(crate) fn check_program(agent: &Agent, model: Option<&str>) -> Result<(), String> {
    let Some(id) = model else { return Ok(()) };
    if crate::daybreak::program(Some(id)).is_some()
        && (lumen_proto::base_of(&agent.id) != "codex"
            || agent.problem.is_some()
            || !agent.models.iter().any(|m| m.id == id))
    {
        return Err("This agent does not list that Daybreak model. Check list_agents for available models".into());
    }
    Ok(())
}

/// A level said loosely ("High", "x-high", "x high") as the list spells it; `None` when the list doesn't have it.
fn level_in(levels: &[String], given: &str) -> Option<String> {
    let key = |s: &str| s.trim().to_lowercase().replace([' ', '-', '_'], "");
    let want = key(given);
    levels.iter().find(|l| key(l) == want).cloned()
}

fn model_words(agent: &Agent, model: Option<&str>) -> String {
    match model {
        Some(id) => {
            let name = agent.models.iter().find(|m| m.id == id).map(|m| m.name.as_str()).unwrap_or(id);
            format!("{name} on {}", agent.name)
        }
        None => format!("{}'s own default model", agent.name),
    }
}

/// An effort named in a call, checked against the model's levels: the level as the list spells it, or why not (a
/// sentence without its "Nothing was …", which the caller adds).
pub(crate) fn check_effort(agent: &Agent, model: Option<&str>, effort: &str) -> Result<String, String> {
    let levels = levels_of(agent, model);
    if let Some(l) = level_in(&levels, effort) {
        return Ok(l);
    }
    let what = model_words(agent, model);
    Err(if levels.is_empty() {
        format!("{what} takes no effort level, so leave effort out (list_agents gives each model's levels)")
    } else {
        format!("{what} has no effort level \"{}\": it takes {}", effort.trim(), levels.join(", "))
    })
}

/// The model and effort a new thread or helper starts on.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Chosen {
    pub model: Option<String>,
    pub effort: Option<String>,
}

/// The model and effort a thread a tool starts runs at, checked: the ones given (an effort the model doesn't have is
/// refused), else what she set for new threads with that agent (`defaultModels`, `defaultEfforts`; an effort only
/// where the model has it), else the agent's own. `inherit`: a helper running its thread's own agent starts on that
/// thread's model and effort where none is given. An agent the list doesn't hold (not read yet, or another computer's
/// list not known) passes what was given unchecked; whoever starts it judges the agent.
pub(crate) fn choose(
    agents: &[Agent],
    settings: Option<&Settings>,
    agent_id: &str,
    model: Option<String>,
    effort: Option<String>,
    inherit: Option<(Option<String>, Option<String>)>,
    defaults: bool,
) -> Result<Chosen, String> {
    let effort = effort.map(|e| e.trim().to_string()).filter(|e| !e.is_empty());
    let Some(agent) = agents.iter().find(|a| a.id == agent_id) else {
        return Ok(Chosen { model, effort });
    };
    let set_effort = settings.and_then(|s| s.default_efforts.get(agent_id)).cloned().filter(|_| defaults);
    let (model, fallback) = match model.as_deref().map(|m| model_id(agent, m)) {
        // A helper on its thread's agent keeps the thread's effort on another model where that model has it.
        Some(m) => (Some(m), inherit.as_ref().and_then(|(_, e)| e.clone()).or(set_effort)),
        None => match inherit {
            Some((m, e)) => (m, e),
            None if defaults => (
                settings.and_then(|s| s.default_models.get(agent_id)).cloned().or_else(|| agent.default_model.clone()),
                set_effort,
            ),
            None => (None, None),
        },
    };
    check_program(agent, model.as_deref())?;
    let effort = match effort {
        Some(e) => Some(check_effort(agent, model.as_deref(), &e)?),
        None => fallback.and_then(|f| level_in(&levels_of(agent, model.as_deref()), &f)),
    };
    Ok(Chosen { model, effort })
}

/// "Antigravity, Gemini 4 Neon, high effort": what a started thread runs on, for the tool's answer.
pub(crate) fn chosen_words(agents: &[Agent], agent_id: &str, c: &Chosen) -> String {
    let agent = agents.iter().find(|a| a.id == agent_id);
    let model = c.model.as_deref().map(|id| {
        agent.and_then(|a| a.models.iter().find(|m| m.id == id)).map(|m| m.name.clone()).unwrap_or_else(|| id.to_string())
    });
    let agent_name = agent.map(|a| a.name.clone()).unwrap_or_else(|| agent_id.to_string());
    let effort = c.effort.as_deref().map(|e| format!("{e} effort")).unwrap_or_else(|| "its default effort".into());
    match model {
        Some(m) => format!("{agent_name}, {m}, {effort}"),
        None => format!("{agent_name}, its default model, {effort}"),
    }
}

/// One agent as `list_agents` gives it: the live list, each model's levels resolved as the app resolves them.
pub(crate) fn listed(a: &Agent, settings: &Settings) -> Value {
    let default_model = settings.default_models.get(&a.id).cloned().or_else(|| a.default_model.clone());
    let default_effort =
        settings.default_efforts.get(&a.id).and_then(|e| level_in(&levels_of(a, default_model.as_deref()), e));
    let models: Vec<Value> = a
        .models
        .iter()
        .map(|m| {
            let mut v = json!({"id": m.id, "name": m.name, "efforts": levels_of(a, Some(&m.id))});
            if lumen_proto::base_of(&a.id) == "codex" {
                v["daybreak"] = json!(crate::daybreak::state(Some(&m.id)));
                v["baseModel"] = json!(crate::daybreak::split(&m.id).1);
            }
            if let Some(p) = &m.provider {
                v["provider"] = json!(p);
            }
            v
        })
        .collect();
    let mut v = json!({
        "agentId": a.id,
        "name": a.name,
        "signedOut": a.problem == Some(AgentProblem::NotSignedIn),
        "defaultModel": default_model,
        "defaultEffort": default_effort,
        "efforts": a.efforts.clone().unwrap_or_default(),
        "models": models,
    });
    if a.checking {
        v["checking"] = json!(true);
    }
    if a.models.is_empty() {
        v["modelsNote"] = json!("Its models aren't read yet; leave model out to use its own default.");
    }
    v
}

/// What `list_agents` says above the list.
pub(crate) const LIST_HEAD: &str = "Each model's efforts are the levels it takes ([] means it takes none: leave effort out). \
     These lists are read live from each agent's own program, the same ones the person's model menu shows. Give \
     spawn_agent, configure_thread, create_schedule or computer_start_agent a model's id and one of its efforts. For Codex, select the exact listed model id for the desired daybreak state (off, Blue or Red).";

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    /// Antigravity as her engine listed it from `agy models` 1.5.22 (`docs/realrun/r18/agy-model.jsonl` on
    /// `realrun/r17`): Gemini 4 Neon with low, medium, high and xhigh.
    fn agy() -> Agent {
        let m = |id: &str, name: &str, e: &[&str]| Model {
            id: id.into(),
            name: name.into(),
            efforts: Some(s(e)),
            ..Default::default()
        };
        Agent {
            installed: true,
            models: vec![
                m("gemini-4-neon", "Gemini 4 Neon", &["low", "medium", "high", "xhigh"]),
                m("gemini-4-carbon", "Gemini 4 Carbon", &["low", "medium", "high"]),
                m("gemini-pro-orchestrator", "gemini-pro-orchestrator", &[]),
            ],
            efforts: Some(s(&["low", "medium", "high", "xhigh"])),
            ..crate::agents::placeholder("antigravity")
        }
    }

    #[test]
    fn a_models_levels_are_its_own_else_the_agents() {
        let mut a = agy();
        assert_eq!(levels_of(&a, Some("gemini-4-neon")), s(&["low", "medium", "high", "xhigh"]));
        assert_eq!(levels_of(&a, Some("gemini-pro-orchestrator")), Vec::<String>::new(), "[] says none");
        assert_eq!(levels_of(&a, Some("not-listed")), s(&["low", "medium", "high", "xhigh"]), "the agent's");
        a.models[1].efforts = None;
        assert_eq!(levels_of(&a, Some("gemini-4-carbon")), s(&["low", "medium", "high", "xhigh"]));
        a.efforts = None;
        assert_eq!(levels_of(&a, Some("gemini-4-carbon")), Vec::<String>::new());
    }

    #[test]
    fn neon_on_high_is_taken_and_a_level_it_lacks_is_refused_with_its_own() {
        let a = agy();
        assert_eq!(check_effort(&a, Some("gemini-4-neon"), "high").as_deref(), Ok("high"));
        assert_eq!(check_effort(&a, Some("gemini-4-neon"), "X-High").as_deref(), Ok("xhigh"));
        let e = check_effort(&a, Some("gemini-4-carbon"), "xhigh").unwrap_err();
        assert!(e.contains("Gemini 4 Carbon on Antigravity") && e.ends_with("it takes low, medium, high"), "{e}");
        let e = check_effort(&a, Some("gemini-pro-orchestrator"), "high").unwrap_err();
        assert!(e.contains("takes no effort level"), "{e}");
    }

    #[test]
    fn choose_takes_what_is_given_else_her_defaults_else_the_agents() {
        let agents = vec![agy()];
        let mut set = Settings::default();
        // Given by name and loosely: the id and the level as the list spells them.
        let c =
            choose(&agents, Some(&set), "antigravity", Some("gemini 4 neon".into()), Some("High".into()), None, true);
        assert_eq!(c, Ok(Chosen { model: Some("gemini-4-neon".into()), effort: Some("high".into()) }));
        // Nothing given, nothing set: the agent's own.
        let c = choose(&agents, Some(&set), "antigravity", None, None, None, true).unwrap();
        assert_eq!(c, Chosen::default());
        // Her defaults for new threads with it.
        set.default_models.insert("antigravity".into(), "gemini-4-carbon".into());
        set.default_efforts.insert("antigravity".into(), "high".into());
        let c = choose(&agents, Some(&set), "antigravity", None, None, None, true).unwrap();
        assert_eq!(c, Chosen { model: Some("gemini-4-carbon".into()), effort: Some("high".into()) });
        // Her default effort only where the model has it.
        set.default_efforts.insert("antigravity".into(), "xhigh".into());
        let c = choose(&agents, Some(&set), "antigravity", Some("gemini-4-carbon".into()), None, None, true).unwrap();
        assert_eq!(c.effort, None);
        // A helper on its thread's own agent starts on the thread's model and effort.
        let c = choose(
            &agents,
            Some(&set),
            "antigravity",
            None,
            None,
            Some((Some("gemini-4-neon".into()), Some("xhigh".into()))),
            true,
        );
        assert_eq!(c, Ok(Chosen { model: Some("gemini-4-neon".into()), effort: Some("xhigh".into()) }));
        // A schedule keeps only what was given (it follows her defaults when it runs).
        let c = choose(&agents, Some(&set), "antigravity", None, None, None, false).unwrap();
        assert_eq!(c, Chosen::default());
        // Refused, with its levels.
        assert!(
            choose(&agents, Some(&set), "antigravity", Some("gemini-4-carbon".into()), Some("max".into()), None, true)
                .is_err()
        );
        // An agent the list doesn't hold: passed on unchecked.
        let c = choose(&agents, Some(&set), "elsewhere", Some("m".into()), Some("odd".into()), None, true).unwrap();
        assert_eq!(c, Chosen { model: Some("m".into()), effort: Some("odd".into()) });
    }

    #[test]
    fn daybreak_choices_are_explicit_and_scoped_to_the_instance() {
        let mut a = agy();
        a.id = "codex~work".into();
        let mut m = a.models[0].clone();
        m.id = "daybreakBlue:gpt-test".into();
        m.name = "GPT Test · Daybreak Blue".into();
        a.models.push(m);
        let v = listed(&a, &Settings::default());
        assert_eq!(v["models"][0]["daybreak"], "off");
        let blue = v["models"].as_array().unwrap().last().unwrap();
        assert_eq!(blue["daybreak"], "Blue");
        assert_eq!(blue["baseModel"], "gpt-test");
        let pick = |id: &str| choose(std::slice::from_ref(&a), None, &a.id, Some(id.into()), None, None, false);
        assert_eq!(pick("GPT Test · Daybreak Blue").unwrap().model.as_deref(), Some("daybreakBlue:gpt-test"));
        assert!(pick("daybreakRed:gpt-test").is_err());
        assert!(pick("gpt-test").is_ok());
    }

    #[test]
    fn list_agents_carries_each_models_levels_provider_and_defaults() {
        let mut a = agy();
        a.models[0].provider = Some("Google".into());
        let mut set = Settings::default();
        set.default_efforts.insert("antigravity".into(), "High".into());
        set.default_models.insert("antigravity".into(), "gemini-4-neon".into());
        let v = listed(&a, &set);
        assert_eq!(v["defaultModel"], "gemini-4-neon");
        assert_eq!(v["defaultEffort"], "high");
        assert_eq!(
            v["models"][0],
            json!({"id": "gemini-4-neon", "name": "Gemini 4 Neon", "provider": "Google", "efforts": ["low", "medium", "high", "xhigh"]})
        );
        assert_eq!(v["models"][2]["efforts"], json!([]));
        assert_eq!(v["signedOut"], false);
        a.problem = Some(AgentProblem::NotSignedIn);
        assert_eq!(listed(&a, &Settings::default())["signedOut"], true);
        assert_eq!(listed(&a, &Settings::default())["defaultEffort"], Value::Null);
    }
}
