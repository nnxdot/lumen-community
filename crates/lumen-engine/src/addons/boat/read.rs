//! What boat prints with `--json`, read (docs.boat.dev, "CLI reference" and the API's `Sandbox` and `limits.info`):
//! `boat list --all --json` (one object with `sandboxes`, or JSON Lines of sandboxes, both taken), `boat usage <id>
//! --json` (`dollars`), `boat limits --json` (`planIncluded`, `overagePrices`, `sandboxPlanDollars`), and the last line a
//! command that fails prints, `{"event":"error","error":"…","code":"…"}`.

use lumen_proto::{BoatMonth, BoatPlan, BoatSandbox, Time};
use serde_json::Value;

use crate::import::model::time_of;

/// boat keeps a stopped sandbox's disk at least this long.
pub const KEPT_MS: i64 = 14 * 24 * 3600 * 1000;
/// The words of a refusal that are shown, at most.
const PROBLEM_CHARS: usize = 200;

/// boat's states of a sandbox that is up or running (its `r` group, and `provisioned`).
pub fn is_running(state: &str) -> bool {
    matches!(state, "ready" | "cloning" | "idle" | "running" | "provisioned")
}

fn when(v: &Value) -> Option<Time> {
    let t = time_of(v);
    (t > 0).then_some(t)
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64().filter(|x| x.is_finite())
}

/// One sandbox from boat's object; `None` for what isn't one (or one boat has given up on).
pub fn sandbox(v: &Value) -> Option<BoatSandbox> {
    let id = v["id"].as_str().filter(|s| !s.is_empty())?.to_string();
    let state = v["state"].as_str()?.to_string();
    if state == "cancelled" {
        return None;
    }
    let stopped_at = when(&v["stoppedAt"]);
    let kept_until =
        if state == "archived" && v["dataExpiredAt"].is_null() { stopped_at.map(|t| t + KEPT_MS) } else { None };
    Some(BoatSandbox {
        name: v["name"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&id).to_string(),
        running: is_running(&state),
        size: v["type"].as_str().map(str::to_string),
        vcpu: v["vcpu"].as_u64().map(|x| x as u32),
        memory_gb: v["memoryGB"].as_u64().or_else(|| v["memoryGb"].as_u64()).map(|x| x as u32),
        since: None,
        created_at: when(&v["createdAt"]),
        stopped_at,
        stops_at: when(&v["archiveAfter"]),
        kept_until,
        dollars: num(&v["cost"]["dollars"]),
        desktop: v["desktopAvailable"].as_bool().unwrap_or(false),
        threads: Vec::new(),
        id,
        state,
    })
}

/// The refusal in what a failed command printed: its error line's words, or its first line of text.
pub fn problem(out: &str, err: &str) -> String {
    let line = out
        .lines()
        .rev()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .find(|v| v["event"] == "error" || v["ok"] == false)
        .and_then(|v| {
            v["error"].as_str().or(v["message"].as_str()).or(v["error"]["message"].as_str()).map(str::to_string)
        })
        .or_else(|| err.lines().map(str::trim).find(|l| !l.is_empty()).map(str::to_string))
        .unwrap_or_else(|| "boat gave no answer.".into());
    crate::util::cap_chars(&line, PROBLEM_CHARS)
}

/// Every value in what a command printed: the whole as one JSON value, or each line of JSON Lines.
fn values(out: &str) -> Vec<Value> {
    if let Ok(v) = serde_json::from_str::<Value>(out.trim()) {
        return vec![v];
    }
    out.lines().filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok()).collect()
}

/// `boat list --all --json`: the sandboxes, or the refusal it printed.
pub fn list(out: &str) -> Result<Vec<BoatSandbox>, String> {
    let mut all = Vec::new();
    for v in values(out) {
        if v["event"] == "error" || v["ok"] == false {
            return Err(problem(out, ""));
        }
        match v.get("sandboxes").and_then(Value::as_array) {
            Some(list) => all.extend(list.iter().filter_map(sandbox)),
            None => match &v {
                Value::Array(list) => all.extend(list.iter().filter_map(sandbox)),
                _ => all.extend(sandbox(&v)),
            },
        }
    }
    let mut seen = std::collections::HashSet::new();
    all.retain(|s| seen.insert(s.id.clone()));
    Ok(all)
}

/// `boat usage <id> --json`: what it has cost, in dollars at list price.
pub fn dollars(out: &str) -> Option<f64> {
    values(out).iter().find_map(|v| num(&v["dollars"]).or_else(|| num(&v["usage"]["dollars"])))
}

#[derive(Default)]
pub struct Limits {
    pub month: Option<BoatMonth>,
    pub plan: Option<BoatPlan>,
    pub wallet: Option<f64>,
}

/// Keep plan hours even when no overage price is reported. A wallet can exist without a plan.
pub fn limits(out: &str) -> Limits {
    let Some(v) = values(out).into_iter().find(|v| v.get("planIncluded").is_some() || v.get("wallet").is_some()) else {
        return Limits::default();
    };
    if v["ok"] == false || v["event"] == "error" {
        return Limits::default();
    }
    let p = &v["planIncluded"];
    let resets_at = when(&p["periodEnd"]);
    let plan = num(&p["vmHours"])
        .zip(num(&p["vmHoursRemaining"]))
        .filter(|(all, _)| *all > 0.0)
        .map(|(hours, left)| BoatPlan { hours, remaining: left.clamp(0.0, hours), resets_at });
    let month = plan.as_ref().zip(num(&v["overagePrices"]["vmHourDollars"])).map(|(p, rate)| BoatMonth {
        used: ((p.hours - p.remaining) * rate * 100.0).round() / 100.0,
        of: num(&v["sandboxPlanDollars"]),
        resets_at,
    });
    Limits { plan, month, wallet: num(&v["wallet"]["balanceDollars"]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list as boat's API documents it, one running, one stopped, one cancelled.
    pub const LIST: &str = r#"{"ok":true,"type":"sandbox.list","sandboxes":[
      {"id":"bx_23456789","name":"import-test","state":"running","type":"default","vcpu":4,"memoryGB":8,
       "createdAt":"2026-12-06T10:00:00Z","archiveAfter":"2026-12-06T11:00:00Z","desktopAvailable":true,
       "desktopUrl":"https://desktop.example/stream.html?token=redacted","snapshotAvailable":false,"cost":{"since":"2026-12-01T00:00:00Z","seconds":720,"dollars":0.01}},
      {"id":"bx_3456789a","name":"musicplayer-ci","state":"archived","type":"small","stoppedAt":"2026-12-05T18:00:00Z",
       "dataExpiredAt":null,"desktopAvailable":false,"snapshotAvailable":true},
      {"id":"bx_456789ab","state":"cancelled","desktopAvailable":false,"snapshotAvailable":false}
    ]}"#;

    #[test]
    fn the_list_reads_whole() {
        let l = list(LIST).unwrap();
        assert_eq!(l.len(), 2);
        let a = &l[0];
        assert_eq!(
            (a.name.as_str(), a.running, a.size.as_deref(), a.vcpu, a.memory_gb),
            ("import-test", true, Some("default"), Some(4), Some(8))
        );
        assert_eq!(a.dollars, Some(0.01));
        assert_eq!(a.stops_at, Some(a.created_at.unwrap() + 3_600_000));
        assert!(a.desktop);
        let b = &l[1];
        assert!(!b.running);
        assert_eq!(b.kept_until, Some(b.stopped_at.unwrap() + KEPT_MS));
        // The desktop's address carries a secret: it is never kept.
        assert!(!serde_json::to_string(&l).unwrap().contains("token"));
    }

    #[test]
    fn json_lines_and_a_refusal() {
        let lines = "{\"id\":\"bx_23456789\",\"name\":\"a\",\"state\":\"idle\",\"desktopAvailable\":false}\n{\"id\":\"bx_3456789a\",\"state\":\"init\"}\n";
        let l = list(lines).unwrap();
        assert_eq!(
            l.iter().map(|s| (s.name.as_str(), s.running)).collect::<Vec<_>>(),
            vec![("a", true), ("bx_3456789a", false)]
        );
        let err = "{\"event\":\"error\",\"error\":\"You are not signed in. Run boat login.\",\"code\":\"unauthorized\",\"status\":401}\n";
        assert_eq!(list(err).unwrap_err(), "You are not signed in. Run boat login.");
        assert_eq!(problem("", "error: unknown flag\nmore"), "error: unknown flag");
    }

    #[test]
    fn usage_and_the_month() {
        assert_eq!(dollars(r#"{"seconds":720,"dollars":0.0072,"sandboxType":"default","running":true}"#), Some(0.0072));
        let l = limits(
            r#"{"ok":true,"type":"limits.info","sandboxPlanDollars":20,"wallet":{"balanceDollars":52.4},
            "planIncluded":{"vmHours":555.56,"vmHoursRemaining":441.12,"periodEnd":"2026-12-31T00:00:00.000Z"},
            "overagePrices":{"vmHourDollars":0.036}}"#,
        );
        assert_eq!(l.wallet, Some(52.4));
        let p = l.plan.unwrap();
        assert_eq!((p.hours, p.remaining), (555.56, 441.12));
        let m = l.month.unwrap();
        assert_eq!((m.used, m.of), (4.12, Some(20.0)));
        assert!(m.resets_at.is_some());
    }

    #[test]
    fn partial_limits() {
        let l = limits(r#"{"planIncluded":null,"wallet":{"balanceDollars":0}}"#);
        assert!(l.plan.is_none() && l.month.is_none());
        assert_eq!(l.wallet, Some(0.0));
        let l = limits(r#"{"planIncluded":{"vmHours":100,"vmHoursRemaining":0}}"#);
        assert!(l.wallet.is_none() && l.month.is_none());
        assert_eq!(l.plan.unwrap().remaining, 0.0);
    }
}
