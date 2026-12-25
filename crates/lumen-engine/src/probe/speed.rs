//! Per-model speed choices and earned resets. Provider credentials and credit IDs never cross the client boundary.
use super::*;

// Only provider-advertised modes are selectable. Never infer a billing tier from a display name alone.
pub(super) fn codex_fast(m: &Value) -> Option<String> {
    let supported = |v: &str| matches!(v, "fast" | "priority");
    if let Some(tiers) = m["serviceTiers"].as_array().filter(|a| !a.is_empty()) {
        return tiers.iter().filter_map(|v| v["id"].as_str()).find(|v| supported(v)).map(str::to_owned);
    }
    m["additionalSpeedTiers"].as_array()?.iter().filter_map(Value::as_str).find(|v| supported(v)).map(str::to_owned)
}

fn offered<'a>(agents: &'a [Agent], agent: &str, model: Option<&str>) -> Option<&'a Model> {
    let a = agents.iter().find(|a| a.id == agent && a.installed && a.problem.is_none())?;
    let id = model.or(a.default_model.as_deref())?;
    a.models.iter().find(|m| m.id == id && m.fast_tier.is_some())
}

pub(crate) fn fast_choice(agents: &[Agent], agent: &str, model: Option<&str>) -> ApiResult<String> {
    offered(agents, agent, model)
        .map(|m| m.id.clone())
        .ok_or_else(|| ApiError::conflict("Fast mode is unavailable for this model. Check the agent again."))
}

pub(crate) fn turn_tier(agents: &[Agent], s: &ThreadShell) -> Option<String> {
    let m = offered(agents, &s.agent_id, s.model.as_deref())?;
    if s.fast_models.contains(&m.id) { m.fast_tier.clone() } else { Some("default".into()) }
}

pub(super) fn inventory(account: &Value, result: &Value) -> Option<ResetTickets> {
    let credits = &result["rateLimitResetCredits"];
    let count = u32::try_from(credits["availableCount"].as_u64()?).ok()?;
    if count == 0 || !account["account"].is_object() {
        return None;
    }
    let ids: Vec<_> = credits["credits"].as_array().into_iter().flatten().filter_map(|r| r["id"].as_str()).collect();
    let data = json!([account["account"], count, ids]).to_string();
    let digest = ring::digest::digest(&ring::digest::SHA256, data.as_bytes());
    let revision = digest.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    Some(ResetTickets { count, revision })
}

fn reset_result(v: &Value) -> ApiResult<()> {
    match v["result"]["outcome"].as_str() {
        Some("reset" | "alreadyRedeemed") => Ok(()),
        Some("noCredit") => Err(ApiError::conflict("No reset tickets remain.")),
        Some("nothingToReset") => Err(ApiError::conflict("No eligible limit needs a reset.")),
        _ => Err(ApiError::conflict("The provider did not confirm the reset. Check Usage before retrying.")),
    }
}

static RESET_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

impl Engine {
    pub(crate) async fn consume_reset(self: &Arc<Self>, p: UsageResetParams) -> ApiResult<()> {
        let _guard = RESET_LOCK.try_lock().map_err(|_| ApiError::conflict("A reset is already in progress."))?;
        if p.idempotency_key.len() != 36 || !p.idempotency_key.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
            return Err(ApiError::bad("Invalid reset request ID."));
        }
        {
            let st = self.lock();
            self.check_agent(&st, &p.agent_id)?;
            if base_of(&p.agent_id) != "codex"
                || !st.usage.iter().any(|u| {
                    u.agent_id == p.agent_id && u.reset_tickets.as_ref().is_some_and(|t| t.revision == p.revision)
                })
            {
                return Err(ApiError::conflict("The ticket balance changed. Check Usage again."));
            }
        }
        let (home, id) = (self.home.clone(), p.agent_id.clone());
        let own = tokio::task::spawn_blocking(move || crate::agent_env::given(&home, &id))
            .await
            .map_err(|_| ApiError::conflict("Could not load the selected agent."))?;
        let search = self.instance_search(&p.agent_id).with_own(&p.agent_id, own);
        let exe = search.find("codex").ok_or_else(|| ApiError::conflict("Codex is unavailable."))?;
        let scratch = Scratch::new(&self.home);
        let result = INSTANCE_ENV.scope(search.instance_env(), async {
            let mut child = AgentChild::start(&exe, &["app-server".to_string()], &scratch.0, &env()).await
                .map_err(|_| ApiError::conflict("Could not start Codex."))?;
            // Recheck the same account and inventory in the process that will spend the ticket.
            let reply = tokio::time::timeout(PROBE_TIME, async {
                child.send(codex_hello().to_string());
                child.send(json!({"jsonrpc":"2.0","method":"initialized"}).to_string());
                child.send(json!({"jsonrpc":"2.0","id":4,"method":"account/read","params":{"refreshToken":false}}).to_string());
                child.send(json!({"jsonrpc":"2.0","id":3,"method":"account/rateLimits/read","params":{}}).to_string());
                let (mut account, mut limits) = (None, None);
                let mut sent = false;
                while let Some(line) = child.next_line().await {
                    let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
                    match v["id"].as_u64() {
                        Some(4) => account = Some(v["result"].clone()),
                        Some(3) => limits = Some(v["result"].clone()),
                        Some(5) if sent => return reset_result(&v),
                        _ => continue,
                    }
                    if !sent && let (Some(a), Some(l)) = (&account, &limits) {
                        if !inventory(a, l).is_some_and(|t| t.revision == p.revision) {
                            return Err(ApiError::conflict("The account or tickets changed. Check Usage again."));
                        }
                        let mut params = json!({"idempotencyKey":p.idempotency_key});
                        if let Some(id) = l["rateLimitResetCredits"]["credits"].as_array().into_iter().flatten()
                            .find(|r| r["status"] == "available").and_then(|r| r["id"].as_str()) {
                            params["creditId"] = json!(id);
                        }
                        sent = true;
                        child.send(json!({"jsonrpc":"2.0","id":5,"method":"account/rateLimitResetCredit/consume","params":params}).to_string());
                    }
                }
                reset_result(&Value::Null)
            }).await.unwrap_or_else(|_| reset_result(&Value::Null));
            child.stop_gently(Duration::from_secs(2)).await;
            reply
        }).await;
        self.probe_only(Some(&p.agent_id)).await;
        result
    }
}

#[cfg(test)]
mod speed_tests {
    use super::*;

    #[test]
    fn only_advertised_speed_tiers() {
        assert_eq!(codex_fast(&json!({"serviceTiers":[{"id":"priority","name":"Fast"}]})).as_deref(), Some("priority"));
        assert_eq!(codex_fast(&json!({"additionalSpeedTiers":["fast"]})).as_deref(), Some("fast"));
        assert_eq!(codex_fast(&json!({"id":"fast", "serviceTiers":[{"id":"flex"}]})), None);
    }

    #[test]
    fn earned_resets_follow_the_account_and_are_not_billing_credits() {
        let a = json!({"account":{"email":"a@example.test"}});
        let b = json!({"account":{"email":"b@example.test"}});
        let limits = json!({"rateLimitResetCredits":{"availableCount":3,"credits":null}});
        let x = inventory(&a, &limits).unwrap();
        assert_eq!(x.count, 3);
        assert_ne!(x.revision, inventory(&b, &limits).unwrap().revision);
        assert!(inventory(&a, &json!({"credits":{"balance":5}})).is_none());
        assert!(inventory(&a, &json!({"rateLimitResetCredits":{"availableCount":0}})).is_none());
        for status in ["reset", "alreadyRedeemed", "noCredit", "nothingToReset", "unknown"] {
            assert_eq!(
                reset_result(&json!({"result":{"outcome":status}})).is_ok(),
                matches!(status, "reset" | "alreadyRedeemed")
            );
        }
    }
}
