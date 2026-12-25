use super::*;
use crate::{outside::{self, read::Bucket}, spend::Rec};
use serde_json::json;
use std::collections::BTreeMap;

const DAY: Time = 86_400_000;

// Aggregate measured counters from Spending. Never include raw session
// history, model prices, forecasts, quotas, account labels or custom agent IDs.
fn activity<'a>(records: impl Iterator<Item = &'a Rec>, outside: impl Iterator<Item = &'a Bucket>, now: Time) -> Value {
    let day = now.div_euclid(DAY);
    let mut days = vec![0u64; 364];
    let mut by_day = vec![BTreeMap::<&str, u64>::new(); days.len()];
    let mut agents = BTreeMap::<&str, u64>::new();
    let mut total = 0u64;
    let known = mark_agents();
    let replies = records.map(|r| (r.at, r.agent.as_str(), [r.i, r.o, r.cr, r.cw]));
    let hours = outside.map(|b| (b.hour, b.agent, [b.sum.i, b.sum.o, b.sum.cr, b.sum.cw]));
    for (at, agent, counts) in replies.chain(hours) {
        let age = day - at.div_euclid(DAY);
        if !(0..364).contains(&age) || at > now {
            continue;
        }
        let key = base_of(agent);
        let key = key.strip_prefix("acp:").unwrap_or(key);
        let tokens = counts.into_iter().fold(0u64, u64::saturating_add);
        if tokens == 0 || matches!(key, "fake" | "demo") {
            continue;
        }
        let label = known.need.iter().chain(&known.may).find(|s| s.as_str() == key)
            .map(String::as_str).unwrap_or("other");
        let count = agents.entry(label).or_default();
        *count = count.saturating_add(tokens);
        let index = 363 - age as usize;
        let per_agent = by_day[index].entry(label).or_default();
        *per_agent = per_agent.saturating_add(tokens);
        let d = &mut days[index];
        *d = d.saturating_add(tokens);
        total = total.saturating_add(tokens);
    }
    let mut agents = agents.into_iter().collect::<Vec<_>>();
    agents.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let agents = agents.iter().map(|(name, tokens)| json!({ "name": name, "tokens": tokens })).collect::<Vec<_>>();
    // Break exact ties alphabetically, independently of peer or replay order.
    let top = by_day.into_iter().map(|row| {
        row.into_iter().min_by_key(|(_, n)| std::cmp::Reverse(*n)).map_or("", |(name, _)| name)
    }).collect::<Vec<_>>();
    json!({ "total": total, "day": day, "days": days, "agents": agents, "top": top })
}

fn selected(mut stats: Value, total: bool, daily: bool, agents: bool, top: bool) -> Value {
    if !total {
        return json!({});
    }
    if let Some(map) = stats.as_object_mut() {
        if !(daily && agents && top) {
            map.remove("top");
        }
        if !daily {
            map.remove("days");
            map.remove("day");
        }
        if !agents {
            map.remove("agents");
        }
    }
    stats
}

impl Engine {
    fn profile_activity(self: &Arc<Self>, include: bool) -> Value {
        let now = self.clock.now();
        let st = self.lock();
        let replies = st.ledger.recs.iter().chain(st.set.peers.values().flat_map(|p| &p.spending.recs));
        if !include || st.ledger.outside_off {
            return activity(replies, std::iter::empty(), now);
        }
        self.warm_outside(&st);
        let snap = st.ledger.outside.snap();
        let (lumen, rows) = outside::spending_rows(&st, &snap);
        activity(replies, rows.filter(|b| outside::outside_only(b, &lumen, now)), now)
    }

    // Only the session that last enabled Live can refresh. Re-read the current
    // policy before collecting counts. Sync never creates a publication.
    pub(super) async fn refresh_profile(self: &Arc<Self>, last: &mut Value) {
        let (svc, session) = {
            let rt = self.account_rt();
            let Some(k) = rt.kept.as_ref().filter(|k| k.live_profile && k.provider == "github") else { return };
            let Some(host) = self.lumen_service.as_deref() else { return };
            let (Ok(relay), Ok(built_in)) = (crate::relay::check_relay(&k.service), crate::relay::check_relay(host)) else { return };
            if relay.address() != built_in.address() { return; }
            (Service::at_relay(&relay), k.session.clone())
        };
        let Ok(info) = svc.profile_for_sync(&session).await else { return };
        let flags = &info["sharing"];
        if info["pro"] != true || info["liveHere"] != true || flags["total"] != true || !info["link"].is_string() {
            self.profile_opt_in(&session, false);
            return;
        }
        let stats = selected(self.profile_activity(info["liveOutside"] == true), true,
            flags["daily"] == true, flags["agents"] == true, flags["top"] == true);
        let update = json!({"op":"sync","revision":info["revision"],"stats":stats});
        if *last != update && self.account_rt().kept.as_ref().is_some_and(|k| k.session == session && k.live_profile)
            && svc.profile(&session, update.clone()).await.is_ok() {
            *last = update;
        }
    }

    fn profile_opt_in(&self, session: &str, enabled: bool) {
        let mut rt = self.account_rt();
        if let Some(k) = rt.kept.as_mut().filter(|k| k.session == session && k.live_profile != enabled) {
            k.live_profile = enabled;
            self.save_kept(Some(k));
        }
    }

    pub(super) async fn profile_call(self: &Arc<Self>, p: ProfileParams) -> ApiResult<Value> {
        let denied = || ApiError::new(ErrorCode::Unauthorized, "Check your Lumen sign-in.");
        let (svc, session) = {
            let rt = self.account_rt();
            let k = rt.kept.as_ref().ok_or_else(denied)?;
            let relay = crate::relay::check_relay(&k.service)?;
            let built_in = self.lumen_service.as_deref().ok_or_else(denied)?;
            if k.since != p.since || k.provider != "github"
                || relay.address() != crate::relay::check_relay(built_in)?.address()
            {
                return Err(denied());
            }
            (Service::at_relay(&relay), k.session.clone())
        };
        let mut snapshot = None;
        let policy_change = matches!(&p.command, ProfileCommand::Publish { .. } | ProfileCommand::Unpublish { .. } | ProfileCommand::Delete { .. });
        let command = match p.command {
            ProfileCommand::Publish { revision, total, daily, agents, top, named, live } => {
                let counts = self.profile_activity(p.outside);
                let stats = selected(counts.clone(), total, daily, agents, top);
                snapshot = Some(counts);
                let mut publish = json!({"op":"publish", "revision":revision, "stats":stats});
                if named { publish["named"] = json!(true); }
                if live {
                    publish["live"] = json!(true);
                    publish["outside"] = json!(p.outside && !self.lock().ledger.outside_off);
                }
                publish
            }
            command => json!(command),
        };
        let result = svc.profile(&session, command).await;
        if !self.account_rt().kept.as_ref().is_some_and(|k| k.session == session) {
            return Err(denied());
        }
        let mut result = match result {
            Ok(v) if v["pro"].is_boolean() => v,
            Err(AccountError::Refused { status: 409, message, .. }) => return Err(ApiError::new(ErrorCode::Conflict, message)),
            Err(AccountError::Refused { status: 400, message, .. }) => return Err(ApiError::bad(message)),
            Err(AccountError::Refused { status: 401 | 403, .. }) => return Err(denied()),
            _ => return Err(ApiError::new(ErrorCode::Unavailable, "Could not reach Lumen Profiles.")),
        };
        if policy_change || result["liveHere"] == true {
            self.profile_opt_in(&session, result["liveHere"] == true);
        }
        if result["pro"] == true && result["identity"].is_object() {
            result["outsideEnabled"] = json!(!self.lock().ledger.outside_off);
            result["activity"] = snapshot.unwrap_or_else(|| self.profile_activity(p.outside));
        }
        if let Some(key) = result["link"].as_str() {
            if !lumen_relay_link::wire::is_base32(key, 26) {
                return Err(ApiError::bad("Invalid profile link."));
            }
            let origin = svc.endpoint().origin();
            let site = if origin == "https://relay-next.nnx.fyi" { "https://lumen.nnx.fyi" } else { &origin };
            result["link"] = if result["named"] == true {
                let handle = result["identity"]["handle"].as_str().unwrap_or_default();
                if !(3..=16).contains(&handle.len()) || !handle.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
                    return Err(ApiError::bad("Invalid profile username."));
                }
                json!(format!("{site}/u/{handle}"))
            } else {
                json!(format!("{site}/p/{key}"))
            };
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_reported_reply_tokens_within_the_window() {
        let rec = |agent: &str, at, i| Rec {
            id: String::new(), thread: "secret".into(), project: None, model: None,
            agent: agent.into(), at, i, o: 0, cr: 0, cw: 0, usd: Some(3.0), session: None,
        };
        let rows = [
            rec("codex~personal", DAY, 5),
            Rec { cr: 2, cw: 3, o: 4, ..rec("codex", 364 * DAY, 1) },
            rec("demo", DAY, 20), rec("devin", DAY, 0), rec("claude", DAY - 1, 100),
            rec("claude", 364 * DAY + 1, 5), rec("acp:private", DAY, 2),
        ];
        let v = activity(rows.iter(), std::iter::empty(), 364 * DAY);
        let outside = Bucket {
            hour: DAY, session: "private".into(), agent: "codex", model: "sensitive".into(),
            sum: outside::read::Sum { i: 40, o: 2, ..Default::default() },
        };
        let combined = activity(rows.iter(), [&outside].into_iter(), 364 * DAY);
        assert_eq!(combined["total"], 59);
        assert_eq!(combined["agents"][0]["tokens"], 57);
        assert!(!combined.to_string().contains("private"));
        assert_eq!(v["days"][0], 7);
        assert_eq!(v["days"][363], 10);
        assert_eq!(v["agents"], json!([{"name":"codex","tokens":15},{"name":"other","tokens":2}]));
        let mixed = [rec("codex", DAY, 4), rec("claude", DAY, 6), rec("codex", DAY, 3),
            rec("codex", DAY * 2, 7), rec("claude", DAY * 2, 7)];
        let counts = activity(mixed.iter(), std::iter::empty(), 364 * DAY);
        assert_eq!(counts["top"][0], "codex");
        assert_eq!(counts["top"][1], "claude");
        assert_eq!(counts["top"][2], "");
        for (daily, agents, top) in [(false, true, true), (true, false, true), (true, true, false)] {
            assert!(selected(counts.clone(), true, daily, agents, top).get("top").is_none());
        }
        assert_eq!(selected(counts.clone(), true, true, true, true), counts);
        assert_eq!(selected(v.clone(), true, false, false, true), json!({"total":17}));
        assert_eq!(selected(v, false, true, true, true), json!({}));
    }
}
