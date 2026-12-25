//! Usage: what the engine knows of each agent's limits. Nothing is invented: an agent whose
//! limits the engine has not read is `readable: false`.

use lumen_proto::{Usage, UsageWindow, UsageWindowName};

/// An agent's usage before anything was read. An ACP agent never reports limits (the protocol has
/// no such message), so it is marked as reporting none; and r23-usage2, Pi: it has no limits of its own to read (each
/// provider's key is billed by that provider), so it has no place in Usage either.
pub fn unreadable(agent_id: &str) -> Usage {
    Usage {
        reset_tickets: None,
        agent_id: agent_id.to_string(),
        readable: false,
        windows: vec![],
        read_at: None,
        no_limits: !matches!(lumen_proto::base_of(agent_id), "claude" | "codex" | "antigravity" | "opencode" | "fake"),
    }
}

/// The order windows are listed in: the shortest first, a model's own week after the agent's week. r18-agyuse: a
/// group's windows (Antigravity's) stay together, after the agent's own, the groups in the order first seen.
pub fn sort(windows: &mut [UsageWindow]) {
    let mut groups: Vec<String> = Vec::new();
    for g in windows.iter().filter_map(|w| w.group.clone()) {
        if !groups.contains(&g) {
            groups.push(g);
        }
    }
    windows.sort_by_key(|w| {
        let n = match w.name {
            UsageWindowName::FiveHours => 0,
            UsageWindowName::Week => 1,
            UsageWindowName::Month => 2,
            UsageWindowName::Unknown => 3,
        };
        let g = w.group.as_ref().map_or(0, |g| 1 + groups.iter().position(|x| x == g).unwrap_or(0));
        (g, n, w.model.is_some(), w.model.clone())
    });
}

/// Two reports are the same when only the time they were read differs.
pub fn same_figures(a: &Usage, b: &Usage) -> bool {
    a.agent_id == b.agent_id && a.readable == b.readable && a.windows == b.windows && a.no_limits == b.no_limits && a.reset_tickets == b.reset_tickets
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_acp_agent_reports_no_limits_and_windows_sort_by_length_then_model() {
        for id in ["acp:goose", "devin", "devin~work", "cursor", "muse", "unknown"] {
            assert!(unreadable(id).no_limits);
        }
        assert!(unreadable("pi").no_limits && unreadable("pi~work").no_limits);
        assert!(!unreadable("claude").no_limits && !unreadable("claude").readable);
        let w = |name, model: Option<&str>| UsageWindow {
            name,
            used_pct: 1.0,
            resets_at: None,
            model: model.map(Into::into),
            group: None,
            group_models: vec![],
        };
        let mut v = vec![
            w(UsageWindowName::Month, None),
            w(UsageWindowName::Week, Some("opus")),
            w(UsageWindowName::Week, None),
            w(UsageWindowName::FiveHours, None),
        ];
        sort(&mut v);
        let got: Vec<_> = v.iter().map(|w| (w.name, w.model.clone())).collect();
        assert_eq!(
            got,
            vec![
                (UsageWindowName::FiveHours, None),
                (UsageWindowName::Week, None),
                (UsageWindowName::Week, Some("opus".into())),
                (UsageWindowName::Month, None)
            ]
        );
    }
}
