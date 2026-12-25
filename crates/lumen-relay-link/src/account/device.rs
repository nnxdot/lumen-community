//! GitHub's device flow (RFC 8628), the two requests both sides make: the relay's account sign-in
//! (`lumen-relay`'s `account/provider.rs`) and the engine's own GitHub sign-in (`lumen-engine`'s `github_auth.rs`).
//! Each caller chooses its own client id and scope, keeps (or drops) the token itself, and decides how long to wait.
//!
//! A request that never got an answer (no connection, TLS, a timeout) is `Err(Net)`; an answer GitHub gave that is
//! not one of the flow's is `Err(Said)`. Neither ever holds the token.

use std::time::Duration;

use serde_json::Value;

use super::http::{Endpoint, form};

const TIME: Duration = Duration::from_secs(15);
const FORM: &str = "application/x-www-form-urlencoded";
const GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

/// A started device flow.
#[derive(Debug, Clone)]
pub struct DeviceStart {
    /// The provider's own code for the flow: it never leaves the one who asked.
    pub device_code: String,
    /// The code the person types.
    pub user_code: String,
    /// Where they type it.
    pub verify_at: String,
    pub expires_in: u64,
    pub interval: u64,
}

/// Why a request of the flow failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fail {
    /// No answer came: the network, TLS or a timeout, in the client's words.
    Net(String),
    /// GitHub answered, but not as the flow does: its error code or status, in words.
    Said(String),
    /// GitHub's `device_flow_disabled`: the app's owner hasn't ticked Enable Device Flow.
    Disabled,
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fail::Net(s) | Fail::Said(s) => f.write_str(s),
            Fail::Disabled => f.write_str("GitHub: device_flow_disabled"),
        }
    }
}

/// One look at the token endpoint.
#[derive(Clone, PartialEq, Eq)]
pub enum Poll {
    Pending,
    /// Ask less often: the wait grows by 5 s, or to GitHub's own `interval` where it gives a longer one.
    SlowDown(Option<u64>),
    Denied,
    Expired,
    /// Yes: the token and the scopes GitHub granted (its words, `"repo,gist"`).
    Token { token: String, scope: String },
}

impl std::fmt::Debug for Poll {
    // Never the token, even in a test's failure message.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Poll::Pending => f.write_str("Pending"),
            Poll::SlowDown(i) => write!(f, "SlowDown({i:?})"),
            Poll::Denied => f.write_str("Denied"),
            Poll::Expired => f.write_str("Expired"),
            Poll::Token { scope, .. } => write!(f, "Token {{ scope: {scope:?} }}"),
        }
    }
}

fn json(body: &[u8]) -> Result<Value, Fail> {
    serde_json::from_slice(body).map_err(|_| Fail::Said("GitHub's answer is not JSON".into()))
}

/// The wait after a `slow_down`: 5 s more than before, or GitHub's own interval where it is longer.
pub fn slower(now: u64, given: Option<u64>) -> u64 {
    (now + 5).max(given.unwrap_or(0)).min(120)
}

/// `POST /login/device/code`: a code for the person to type.
pub async fn start(web: &Endpoint, client_id: &str, scope: &str) -> Result<DeviceStart, Fail> {
    let body = form(&[("client_id", client_id), ("scope", scope)]);
    let a = web.request("POST", "/login/device/code", &[], Some((FORM, body.as_bytes())), TIME).await.map_err(Fail::Net)?;
    let v = serde_json::from_slice::<Value>(&a.body).unwrap_or(Value::Null);
    if v.get("error").and_then(Value::as_str) == Some("device_flow_disabled") {
        return Err(Fail::Disabled);
    }
    if a.status != 200 {
        return Err(Fail::Said(format!("GitHub answered {} to starting a sign-in", a.status)));
    }
    let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let n = |k: &str| v.get(k).and_then(Value::as_u64);
    match (s("device_code"), s("user_code"), s("verification_uri")) {
        (Some(device_code), Some(user_code), Some(verify_at)) => Ok(DeviceStart {
            device_code,
            user_code,
            verify_at,
            expires_in: n("expires_in").unwrap_or(900).min(1800),
            interval: n("interval").unwrap_or(5).clamp(1, 60),
        }),
        _ => Err(Fail::Said(format!("GitHub's sign-in answer lacks a code: {}", v.get("error").unwrap_or(&Value::Null)))),
    }
}

/// `POST /login/oauth/access_token`: whether the person said yes yet.
pub async fn poll(web: &Endpoint, client_id: &str, device_code: &str) -> Result<Poll, Fail> {
    let body = form(&[("client_id", client_id), ("device_code", device_code), ("grant_type", GRANT)]);
    let a = web
        .request("POST", "/login/oauth/access_token", &[], Some((FORM, body.as_bytes())), TIME)
        .await
        .map_err(Fail::Net)?;
    // GitHub busy or down: no answer of the flow's, as for a network that isn't there.
    if a.status >= 500 {
        return Err(Fail::Net(format!("GitHub answered {}", a.status)));
    }
    let v = json(&a.body)?;
    if let Some(e) = v.get("error").and_then(Value::as_str) {
        return Ok(match e {
            "authorization_pending" => Poll::Pending,
            "slow_down" => Poll::SlowDown(v.get("interval").and_then(Value::as_u64)),
            "access_denied" => Poll::Denied,
            "expired_token" | "token_expired" => Poll::Expired,
            "device_flow_disabled" => return Err(Fail::Disabled),
            other => return Err(Fail::Said(format!("GitHub: {other}"))),
        });
    }
    match v.get("access_token").and_then(Value::as_str) {
        Some(t) if !t.is_empty() && !t.contains(|c: char| c.is_whitespace() || c.is_control()) => Ok(Poll::Token {
            token: t.to_string(),
            scope: v.get("scope").and_then(Value::as_str).unwrap_or("").to_string(),
        }),
        _ => Err(Fail::Said("GitHub's answer has neither a token nor an error".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_down_adds_five_seconds_or_takes_githubs_longer_wait() {
        assert_eq!(slower(5, None), 10);
        assert_eq!(slower(5, Some(6)), 10);
        assert_eq!(slower(5, Some(15)), 15);
        assert_eq!(slower(118, None), 120);
    }

    #[test]
    fn a_token_never_shows_in_debug() {
        let p = Poll::Token { token: "gho_secret_secret".into(), scope: "repo".into() };
        assert!(!format!("{p:?}").contains("gho_"));
    }
}
