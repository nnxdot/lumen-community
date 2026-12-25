use super::{
    api::{Provider, Read},
    rows,
};
use crate::connector_store as store;
use reqwest::{Client, header::HeaderValue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

const SERVICE: &str = "Lumen Next Review";
const MAX_RESPONSE: usize = 2 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum Action {
    Save { provider: Provider, cloud: String, credential: Credential },
    Forget { provider: Provider, cloud: String },
    Read { provider: Provider, cloud: String, read: Read },
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Credential {
    pub email: String,
    pub token: String,
}

impl Credential {
    pub(super) fn validate(&self, provider: Provider) -> Result<(), &'static str> {
        let email = &self.email;
        let basic = matches!(provider, Provider::Jira | Provider::Bitbucket);
        if self.token.is_empty()
            || self.token.len() > 2048
            || !self.token.bytes().all(|b| b.is_ascii_graphic())
            || if basic {
                email.len() > 254
                    || !email.contains('@')
                    || email.contains(':')
                    || !email.bytes().all(|b| b.is_ascii_graphic())
            } else {
                !email.is_empty()
            }
        {
            return Err("credential");
        }
        Ok(())
    }
}

pub(super) async fn run(action: Action) -> Result<Value, &'static str> {
    let (provider, cloud) = match &action {
        Action::Save { provider, cloud, .. }
        | Action::Forget { provider, cloud }
        | Action::Read { provider, cloud, .. } => (*provider, cloud),
    };
    let account = provider.account(cloud)?;
    let operation = match &action {
        Action::Read { read, .. } => Some(read.plan(provider, cloud)?),
        _ => None,
    };
    let credential = tokio::task::spawn_blocking(move || -> Result<Option<Credential>, &'static str> {
        match action {
            Action::Save { credential, .. } => {
                credential.validate(provider)?;
                let data = serde_json::to_string(&credential).map_err(|_| "credential")?;
                store::put_in(SERVICE, &account, &data).map_err(|_| "store")?;
                Ok(None)
            }
            Action::Forget { .. } => {
                store::delete_in(SERVICE, &account);
                if store::get_in(SERVICE, &account).is_some() {
                    return Err("store");
                }
                Ok(None)
            }
            Action::Read { .. } => {
                let data = store::get_in(SERVICE, &account).ok_or("missing")?;
                let saved: Credential = serde_json::from_str(&data).map_err(|_| "missing")?;
                saved.validate(provider)?;
                Ok(Some(saved))
            }
        }
    })
    .await
    .map_err(|_| "store")??;
    let (Some(plan), Some(saved)) = (operation, credential) else { return Ok(Value::Null) };

    let roots = rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let tls = rustls::ClientConfig::builder_with_provider(lumen_tls::provider())
        .with_safe_default_protocol_versions()
        .map_err(|_| "network")?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let client = Client::builder()
        .tls_backend_preconfigured(tls)
        .https_only(true)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(20))
        .user_agent("Lumen-Next")
        .build()
        .map_err(|_| "network")?;
    let req = match plan.body.as_ref() {
        None => client.get(plan.url.clone()),
        Some(body) => client.post(plan.url.clone()).header("Content-Type", "application/json").body(body.to_string()),
    }
    .header("Accept", "application/json");
    let req = match provider {
        Provider::Jira | Provider::Bitbucket => req.basic_auth(saved.email, Some(saved.token)),
        _ => {
            let (name, prefix) = match provider {
                Provider::Gitlab => ("PRIVATE-TOKEN", ""),
                Provider::Gitea => ("Authorization", "token "),
                _ => ("Authorization", ""),
            };
            let mut value = HeaderValue::from_str(&format!("{prefix}{}", saved.token)).map_err(|_| "credential")?;
            value.set_sensitive(true);
            req.header(name, value)
        }
    };
    let mut response = req.send().await.map_err(|_| "network")?;
    match response.status().as_u16() {
        200 => {}
        401 | 403 => return Err("access"),
        404 => return Err("unavailable"),
        429 => return Err("limited"),
        400 | 422 => return Err("query"),
        _ => return Err("network"),
    }
    let last = response.headers().get("x-next-page").is_some_and(|h| h.as_bytes().is_empty());
    let mut bytes = Vec::new();
    while let Some(part) = response.chunk().await.map_err(|_| "network")? {
        if part.len() > MAX_RESPONSE - bytes.len() {
            return Err("large");
        }
        bytes.extend_from_slice(&part);
    }
    let data: Value = serde_json::from_slice(&bytes).map_err(|_| "response")?;
    rows::page(&plan, &data, last)
}
