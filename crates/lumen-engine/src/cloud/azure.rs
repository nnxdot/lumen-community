//! Azure for Cloud (r17; docs/CLOUD.md, "Azure"), brought from the current Lumen's `store/AzureCloud.kt` (read, not
//! copied whole). Azure has no token to paste: she signs in with Microsoft in her system browser (OAuth 2.0
//! authorization code with PKCE, as a public client: no secret anywhere), which comes back to a listener on this
//! computer's loopback (`http://localhost:<port>`, one of the two return addresses Lumen's Microsoft registration
//! names). What the keystore keeps is the refresh token Microsoft gives, with the tenant and the subscription it is for.
//!
//! Each server is ONE resource group of its own, named as Lumen names the server and tagged as Lumen Next's, holding a
//! network security group that lets nothing in (checked once made), a private subnet, a Standard public IPv4 address
//! (its only way out), a network interface, and the virtual machine from Canonical's Ubuntu 24.04 LTS image whose admin
//! can't log in (no password; an Ed25519 key whose secret half is never kept). Delete takes the whole group away.
//! Every request goes to Microsoft's sign-in, Azure Resource Manager or Azure's public price list, and nowhere else.

use std::{sync::Mutex, time::Duration};

use lumen_proto::link::{b64url_decode, b64url_encode};
use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

use super::http::{self, Answer, Base};
use super::providers::{Fail, Machine, SHAPES};

/// Lumen's app registration in Microsoft Entra ID (made by the owner on 2026-11-18: a public client, all Microsoft
/// account users, return addresses `http://localhost` and `lumen://azure-signin`). Not a secret.
pub(crate) const CLIENT_ID: &str = "c5b97259-c658-43bb-8456-00768623f53c";
/// Where a sign-in goes when no directory is typed: work and school accounts, as the Azure CLI signs in (round 29, Sam's
/// 130). `common` sent a personal account to Microsoft's consumer side, where Azure Resource Manager isn't offered, so
/// Microsoft refused it ("You can't sign in here with a personal account") before anything came back. A personal account
/// that has Azure is a member of a directory of its own (made when it signed up for Azure), and an app that isn't
/// Microsoft's reaches it only at that directory's own address: its Tenant ID or its domain, which she types and which
/// wins. Every later token is asked for in the directory the sign-in came back with (`Cred::tenant`).
const AUTHORITY: &str = "organizations";
/// The tenant Microsoft gives personal accounts: one signed in there reaches Azure only through a directory of its own.
const CONSUMERS: &str = "9188040d-6c67-4c5b-b112-36a304b66dad";
const SCOPE: &str = "https://management.azure.com/user_impersonation offline_access openid profile";
const SUBSCRIPTIONS_API: &str = "2022-12-01";
const RESOURCES_API: &str = "2021-04-01";
const NETWORK_API: &str = "2024-05-01";
const COMPUTE_API: &str = "2024-07-01";
const SKUS_API: &str = "2021-07-01";
const ADMIN: &str = "lumenadmin";
/// Custom data Azure takes, base64 as sent.
const CUSTOM_DATA_MOST: usize = 65_535;
const HOURS: f64 = 730.0;
const DISK_GB: u32 = 30;
/// Signing in in the browser is given up after this long.
pub(crate) const SIGN_IN_MOST: Duration = Duration::from_secs(20 * 60);
/// A resource Azure is making is followed this long at most.
const MAKING_MOST: Duration = Duration::from_secs(30 * 60);
/// The tags on every resource group Lumen Next makes.
pub(crate) const TAG: &str = "made-by";
pub(crate) const TAG_VALUE: &str = "lumen-next";
const SERVER_TAG: &str = "lumen-server";
const SIZE_TAG: &str = "lumen-size";
const MADE_TAG: &str = "lumen-made";
/// Places offered first when no place is asked for, in this order, where the subscription has them.
const FIRST_PLACES: [&str; 4] = ["westeurope", "eastus", "northeurope", "uksouth"];

/// Where Microsoft's sign-in, Resource Manager and the price list are: Microsoft's, or a test's stand-in.
#[derive(Clone)]
pub(crate) struct Ends {
    pub login: String,
    pub arm: String,
    pub prices: String,
}

pub(crate) fn ends(standin: Option<&str>) -> Result<Ends, String> {
    let e = match standin {
        None => Ends {
            login: "https://login.microsoftonline.com".into(),
            arm: "https://management.azure.com".into(),
            prices: "https://prices.azure.com/api/retail/prices".into(),
        },
        Some(s) => {
            let s = s.trim_end_matches('/');
            Ends { login: format!("{s}/azure/login"), arm: format!("{s}/azure/arm"), prices: format!("{s}/azure/prices") }
        }
    };
    for u in [&e.login, &e.arm, &e.prices] {
        let b = Base::parse(u)?;
        if standin.is_some() && !b.is_standin() {
            return Err("a stand-in for Azure is taken only at http://127.0.0.1".into());
        }
    }
    Ok(e)
}

/// What the keystore keeps for Azure (account `azure`): never shown, never sent to a device.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Cred {
    pub refresh: String,
    pub tenant: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    /// Signed in with a personal account: Azure is reached through a directory, signed in to with its Tenant ID.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub personal: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<CloudSubscription>,
    /// Each subscription's own directory (its tokens are asked for there).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tenants: Vec<(String, String)>,
}

impl Cred {
    pub(crate) fn of(text: &str) -> Option<Cred> {
        serde_json::from_str(text).ok()
    }
    pub(crate) fn text(&self) -> String {
        serde_json::to_string(self).expect("serializes")
    }
    /// For the row: "who · subscription".
    pub(crate) fn label(&self) -> Option<String> {
        let w: Vec<&str> = [self.account.as_deref(), self.subscription_name.as_deref()].into_iter().flatten().collect();
        if w.is_empty() { None } else { Some(w.join(" · ")) }
    }
}

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

/// application/x-www-form-urlencoded, and a query's value.
pub(crate) fn enc(v: &str) -> String {
    let mut o = String::with_capacity(v.len());
    for b in v.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

fn dec(v: &str) -> String {
    let b = v.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => o.push(b' '),
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) {
                    Ok(x) => {
                        o.push(x);
                        i += 2;
                    }
                    Err(_) => o.push(b'%'),
                }
            }
            c => o.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}

pub(crate) fn query(raw: &str) -> Vec<(String, String)> {
    raw.split('&')
        .filter_map(|kv| kv.split_once('=').map(|(k, v)| (dec(k), dec(v))))
        .filter(|(k, _)| !k.is_empty())
        .collect()
}

fn form(fields: &[(&str, &str)]) -> Vec<u8> {
    fields.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&").into_bytes()
}

/// Microsoft's words for a sign-in that failed, for her: what happened and what to do.
pub(crate) fn sign_in_words(error: Option<&str>, description: Option<&str>) -> String {
    let d = description.unwrap_or("");
    let code = d.find("AADSTS").map(|i| d[i..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>());
    let c = code.as_deref().unwrap_or("");
    match (error.unwrap_or(""), c) {
        ("access_denied", _) | (_, "AADSTS65004") => "Signing in was cancelled in the browser, so nothing was kept.".into(),
        (_, "AADSTS50011") => "Microsoft didn't take Lumen's return address, so nothing was kept.".into(),
        (_, "AADSTS700016") => "Microsoft doesn't know this build of Lumen's registration. Nothing was kept.".into(),
        (_, "AADSTS65001") | (_, "AADSTS90094") => "Your organization lets only its administrators allow apps like Lumen to reach Azure. Ask one to allow it, or sign in with another account.".into(),
        (_, "AADSTS50020") => "That account isn't in the directory it was signed in to. Sign in with an account of that directory.".into(),
        // Round 29 (130): a personal account at `organizations` (or at a directory it isn't in).
        (_, "AADSTS500200") | (_, "AADSTS50194") | (_, "AADSTS9002331") => PERSONAL_WORDS.into(),
        ("interaction_required", _) | (_, "AADSTS50076") | (_, "AADSTS50079") => "Microsoft wants you to sign in again, with your second step, in the browser.".into(),
        ("invalid_grant", _) | (_, "AADSTS50173") | (_, "AADSTS700082") | (_, "AADSTS70008") => "Your Microsoft sign-in has ended (it ran out, or its password changed). Sign in again.".into(),
        _ if !c.is_empty() => format!("Microsoft didn't sign you in ({c})."),
        _ => "Microsoft didn't sign you in.".into(),
    }
}

/// What a personal account does instead, in Lumen's words rather than Microsoft's.
pub(crate) const PERSONAL_WORDS: &str = "That's a personal Microsoft account. It reaches Azure through the directory made when it signed up for Azure: choose Personal Microsoft account and sign in with that directory's Tenant ID.";

/// An access token for Resource Manager, the refresh token that came with it (the newest: keep it) and the id token's
/// claims.
pub(crate) struct Tok {
    pub access: String,
    pub refresh: Option<String>,
    pub claims: Value,
}

fn good_tenant(t: &str) -> bool {
    !t.is_empty() && t.len() <= 100 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

/// A Tenant ID as the portal shows it (a GUID), or a directory's domain (contoso.onmicrosoft.com).
pub(crate) fn is_tenant(t: &str) -> bool {
    good_tenant(t) && t != AUTHORITY && (t.len() == 36 && t.matches('-').count() == 4 || t.contains('.'))
}

/// Asks Microsoft's token endpoint, as a public client (no secret), in one tenant.
pub(crate) async fn token(e: &Ends, tenant: &str, fields: &[(&str, &str)]) -> Result<Tok, Fail> {
    if !good_tenant(tenant) {
        return Err(Fail::Refused(400, "not a tenant".into()));
    }
    let base = Base::parse(&e.login).map_err(Fail::Unreachable)?;
    let mut all: Vec<(&str, &str)> = vec![("client_id", CLIENT_ID)];
    all.extend_from_slice(fields);
    all.push(("scope", SCOPE));
    let a = http::request_with(
        &base,
        None,
        "POST",
        &format!("/{tenant}/oauth2/v2.0/token"),
        Some(("application/x-www-form-urlencoded", form(&all))),
    )
    .await
    .map_err(|w| Fail::Unreachable(format!("Microsoft's sign-in: {w}")))?;
    let Some(access) = s(&a.body, "access_token").filter(|_| (200..300).contains(&a.status)) else {
        let words = sign_in_words(s(&a.body, "error"), s(&a.body, "error_description"));
        return Err(match s(&a.body, "error") {
            Some("invalid_grant" | "interaction_required") => Fail::Token(words),
            _ if a.status == 401 => Fail::Token(words),
            _ => Fail::Refused(a.status, words),
        });
    };
    if s(&a.body, "token_type").is_some_and(|t| !t.eq_ignore_ascii_case("bearer"))
        || s(&a.body, "scope").is_some_and(|x| !x.contains("management.azure.com"))
    {
        return Err(Fail::Refused(400, "Microsoft's answer wasn't a sign-in for Azure Resource Manager, so nothing was kept.".into()));
    }
    let claims = s(&a.body, "id_token")
        .and_then(|t| t.split('.').nth(1))
        .and_then(b64url_decode)
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    Ok(Tok { access: access.to_string(), refresh: s(&a.body, "refresh_token").map(str::to_string), claims })
}

// ---------------------------------------------------------------------------------------------------------------
// Signing in

/// A sign-in started: the page to open, and what to wait on.
pub(crate) struct Started {
    pub address: String,
    listener: TcpListener,
    listener6: Option<TcpListener>,
    redirect: String,
    verifier: String,
    state: String,
    tenant: String,
}

/// Starts a sign-in: a listener on this computer's loopback (127.0.0.1, and ::1 on the same port where it can, as
/// `localhost` may be either), and Microsoft's page with this sign-in's PKCE challenge and state.
pub(crate) async fn begin(e: &Ends, tenant: Option<&str>) -> Result<Started, String> {
    let tenant = tenant.map(str::trim).filter(|t| !t.is_empty()).unwrap_or(AUTHORITY).to_string();
    if !good_tenant(&tenant) {
        return Err("That isn't a Tenant ID or a directory's domain.".into());
    }
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.map_err(|x| format!("no loopback listener ({x})"))?;
    let port = listener.local_addr().map_err(|x| x.to_string())?.port();
    let listener6 = TcpListener::bind(("::1", port)).await.ok();
    let verifier = b64url_encode(&crate::remote::random_bytes::<32>());
    let state = b64url_encode(&crate::remote::random_bytes::<16>());
    let challenge = b64url_encode(ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes()).as_ref());
    let redirect = format!("http://localhost:{port}");
    let q = [
        ("client_id", CLIENT_ID),
        ("response_type", "code"),
        ("redirect_uri", redirect.as_str()),
        ("response_mode", "query"),
        ("scope", SCOPE),
        ("state", state.as_str()),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("prompt", "select_account"),
    ];
    let address = format!(
        "{}/{tenant}/oauth2/v2.0/authorize?{}",
        e.login,
        q.iter().map(|(k, v)| format!("{k}={}", enc(v))).collect::<Vec<_>>().join("&")
    );
    Ok(Started { address, listener, listener6, redirect, verifier, state, tenant })
}

const PAGE_DONE: &str = "<!doctype html><meta charset=utf-8><title>Lumen</title><body style=\"font:15px system-ui;margin:48px\"><h1 style=\"font-size:20px\">Lumen has your Microsoft sign-in.</h1><p>You can close this tab and go back to Lumen.</p>";

/// Waits for the browser's answer at `/` with this sign-in's state (anything else is answered 404 and ignored), then
/// redeems its code with the PKCE verifier that never left this computer. One answer; given up after SIGN_IN_MOST.
pub(crate) async fn finish(e: &Ends, st: Started) -> Result<Cred, String> {
    let wait = async {
        loop {
            let accepted = match &st.listener6 {
                Some(l6) => tokio::select! { a = st.listener.accept() => a, a = l6.accept() => a },
                None => st.listener.accept().await,
            };
            let Ok((mut sock, _)) = accepted else { continue };
            let mut buf = vec![0u8; 16 * 1024];
            let mut n = 0;
            let read = tokio::time::timeout(Duration::from_secs(10), async {
                while n < buf.len() {
                    match sock.read(&mut buf[n..]).await {
                        Ok(0) | Err(_) => break,
                        Ok(k) => n += k,
                    }
                    if buf[..n].windows(4).any(|w| w == b"\r\n\r\n") {
                        break;
                    }
                }
            })
            .await;
            if read.is_err() {
                continue;
            }
            let head = String::from_utf8_lossy(&buf[..n]).into_owned();
            let target = head.split(' ').nth(1).unwrap_or("");
            let (path, raw) = target.split_once('?').unwrap_or((target, ""));
            let q = query(raw);
            let get = |k: &str| q.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone());
            let ours = head.starts_with("GET ")
                && path == "/"
                && get("state").is_some_and(|x| same(&x, &st.state))
                && (get("code").is_some() || get("error").is_some());
            let (status, body) = if ours { ("200 OK", PAGE_DONE) } else { ("404 Not Found", "Not found") };
            let _ = sock
                .write_all(
                    format!(
                        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await;
            if ours {
                return q;
            }
        }
    };
    let q = tokio::time::timeout(SIGN_IN_MOST, wait)
        .await
        .map_err(|_| "Signing in with Microsoft took longer than 20 minutes, so it was given up. Sign in again.".to_string())?;
    let get = |k: &str| q.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone());
    if let Some(err) = get("error") {
        return Err(sign_in_words(Some(&err), get("error_description").as_deref()));
    }
    let code = get("code").unwrap_or_default();
    let t = token(
        e,
        &st.tenant,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &st.redirect),
            ("code_verifier", &st.verifier),
        ],
    )
    .await
    .map_err(|f| f.words(CloudProvider::Azure))?;
    let refresh = t.refresh.ok_or("Microsoft gave no lasting sign-in, so Lumen couldn't keep one. Try again.")?;
    let tid = s(&t.claims, "tid").unwrap_or(&st.tenant).to_string();
    let account = s(&t.claims, "preferred_username").or(s(&t.claims, "name")).map(|a| a.chars().take(80).collect());
    let personal = tid == CONSUMERS;
    Ok(Cred {
        refresh,
        tenant: if personal { AUTHORITY.into() } else { tid },
        subscription: None,
        subscription_name: None,
        account,
        personal,
        choices: Vec::new(),
        tenants: Vec::new(),
    })
}

/// Each byte equal, in time that doesn't depend on where they differ.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// Why nothing can be made in a subscription in this state, in words; `None` when it can be used.
pub(crate) fn subscription_why(state: &str) -> Option<String> {
    match state {
        s if s.eq_ignore_ascii_case("Enabled") || s.eq_ignore_ascii_case("PastDue") => None,
        s if s.eq_ignore_ascii_case("Disabled") => Some("Disabled: its credit ran out, it reached its spending limit, or its bill is past due. Turn it on again in the Azure portal.".into()),
        s if s.eq_ignore_ascii_case("Warned") => Some("Warned: Azure makes nothing in it until its warning is dealt with in the Azure portal.".into()),
        s => Some(format!("{s}: Azure makes nothing in it.")),
    }
}

/// Every subscription the sign-in can see, in every directory its account is in (Resource Manager's tenants, then each
/// tenant's own token from the same refresh token). A directory that wants a second step is left out. The newest
/// refresh token is kept in `cred`.
pub(crate) async fn subscriptions(e: &Ends, cred: &mut Cred) -> Result<Vec<CloudSubscription>, Fail> {
    if cred.personal {
        return Ok(Vec::new());
    }
    let first = token(e, &cred.tenant, &[("grant_type", "refresh_token"), ("refresh_token", &cred.refresh.clone())]).await?;
    if let Some(r) = first.refresh.clone() {
        cred.refresh = r;
    }
    let mut tenants: Vec<String> = arm_list(e, &first.access, &format!("/tenants?api-version={SUBSCRIPTIONS_API}"))
        .await?
        .iter()
        .filter_map(|t| s(t, "tenantId").map(str::to_string))
        .collect();
    tenants.push(cred.tenant.clone());
    tenants.retain(|t| t != AUTHORITY && good_tenant(t));
    tenants.dedup();
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for t in tenants.into_iter().take(8) {
        let access = if t == cred.tenant {
            first.access.clone()
        } else {
            match token(e, &t, &[("grant_type", "refresh_token"), ("refresh_token", &cred.refresh.clone())]).await {
                Ok(x) => {
                    if let Some(r) = x.refresh {
                        cred.refresh = r;
                    }
                    x.access
                }
                Err(_) => continue,
            }
        };
        for item in arm_list(e, &access, &format!("/subscriptions?api-version={SUBSCRIPTIONS_API}")).await? {
            let Some(id) = s(&item, "subscriptionId").filter(|i| good_name(i)) else { continue };
            if !seen.insert(id.to_string()) {
                continue;
            }
            let state = s(&item, "state").unwrap_or("Enabled");
            out.push(CloudSubscription {
                id: id.to_string(),
                name: s(&item, "displayName").unwrap_or(id).chars().take(80).collect(),
                why: subscription_why(state),
            });
            // A subscription's own tenant is the one to ask for its tokens.
            let tt = s(&item, "tenantId").filter(|x| good_tenant(x)).unwrap_or(&t).to_string();
            cred.tenants.retain(|(a, _)| a != id);
            cred.tenants.push((id.to_string(), tt));
        }
    }
    Ok(out)
}

/// A name Azure gives (a GUID, a region, a size): letters, digits, `-`, `_`, `.`; it goes into a path.
fn good_name(x: &str) -> bool {
    !x.is_empty() && x.len() <= 80 && x.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

/// A server's name as Lumen names it: the only resource group names Lumen ever reads, writes or deletes.
pub(crate) fn lumen_name(x: &str) -> bool {
    x.len() == 12 && x.starts_with("lumen-") && x[6..].bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// The path part of an address Resource Manager gave (a nextLink), only when it is Resource Manager's own.
fn arm_path<'a>(arm: &str, url: &'a str) -> Option<&'a str> {
    let rest = url.strip_prefix(arm)?;
    if rest.starts_with('/') && !rest.contains(['\r', '\n', ' ', '#', '@']) { Some(rest) } else { None }
}

async fn arm_raw(e: &Ends, access: &str, method: &str, path: &str, body: Option<&Value>) -> Result<Answer, Fail> {
    let base = Base::parse(&e.arm).map_err(Fail::Unreachable)?;
    let mut tries = 0;
    loop {
        let b = body.map(|b| ("application/json", b.to_string().into_bytes()));
        let a = http::request_with(&base, Some(access), method, path, b)
            .await
            .map_err(|w| Fail::Unreachable(w))?;
        if a.status == 429 && tries < 3 {
            tries += 1;
            tokio::time::sleep(Duration::from_secs(10)).await;
            continue;
        }
        return Ok(a);
    }
}

fn arm_fail(a: &Answer, what: Option<&str>) -> Fail {
    let said: String = a
        .body
        .pointer("/error/message")
        .and_then(Value::as_str)
        .unwrap_or("")
        .chars()
        .take(300)
        .collect();
    let said = match what {
        Some(w) if !said.is_empty() => format!("making {w}: {said}"),
        Some(w) => format!("making {w}"),
        None => said,
    };
    match a.status {
        401 | 403 => Fail::Token(said),
        s => Fail::Refused(s, said),
    }
}

/// Every item of a Resource Manager listing (its `value`, following `nextLink`, 20 pages at most).
async fn arm_list(e: &Ends, access: &str, path: &str) -> Result<Vec<Value>, Fail> {
    let mut out = Vec::new();
    let mut next = Some(path.to_string());
    for _ in 0..20 {
        let Some(p) = next.take() else { break };
        let a = arm_raw(e, access, "GET", &p, None).await?;
        if !(200..300).contains(&a.status) {
            return Err(arm_fail(&a, None));
        }
        out.extend(a.body.get("value").and_then(Value::as_array).cloned().unwrap_or_default());
        next = match s(&a.body, "nextLink") {
            Some(n) => Some(
                arm_path(&e.arm, n)
                    .ok_or(Fail::Refused(400, "Azure pointed somewhere that isn't Azure Resource Manager, so Lumen didn't follow it.".into()))?
                    .to_string(),
            ),
            None => None,
        };
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------------------------
// One sign-in's Azure, in one subscription

pub(crate) struct Az {
    ends: Ends,
    cred: Mutex<Cred>,
    access: tokio::sync::Mutex<Option<String>>,
    /// Told the newest refresh token, to keep.
    renewed: Box<dyn Fn(&Cred) + Send + std::marker::Sync>,
}

impl Az {
    pub(crate) fn new(cred_text: &str, standin: Option<&str>, renewed: Box<dyn Fn(&Cred) + Send + std::marker::Sync>) -> Result<Az, String> {
        let cred = Cred::of(cred_text).ok_or("This computer's Azure sign-in couldn't be read. Sign in again.")?;
        if cred.subscription.is_none() {
            return Err("Choose the Azure subscription to make servers in first.".into());
        }
        Ok(Az { ends: ends(standin)?, cred: Mutex::new(cred), access: tokio::sync::Mutex::new(None), renewed })
    }

    fn sub(&self) -> String {
        format!("/subscriptions/{}", self.cred.lock().unwrap_or_else(|p| p.into_inner()).subscription.clone().unwrap_or_default())
    }

    async fn access(&self, fresh: bool) -> Result<String, Fail> {
        let mut a = self.access.lock().await;
        if !fresh && let Some(x) = a.as_ref() {
            return Ok(x.clone());
        }
        let (tenant, refresh) = {
            let c = self.cred.lock().unwrap_or_else(|p| p.into_inner());
            (c.tenant.clone(), c.refresh.clone())
        };
        let t = token(&self.ends, &tenant, &[("grant_type", "refresh_token"), ("refresh_token", &refresh)]).await?;
        if let Some(r) = t.refresh.filter(|r| *r != refresh) {
            let c = {
                let mut c = self.cred.lock().unwrap_or_else(|p| p.into_inner());
                c.refresh = r;
                c.clone()
            };
            (self.renewed)(&c);
        }
        *a = Some(t.access.clone());
        Ok(t.access)
    }

    /// A Resource Manager request, with one fresh token if Azure says this one ran out.
    async fn arm(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Answer, Fail> {
        let a = arm_raw(&self.ends, &self.access(false).await?, method, path, body).await?;
        if a.status == 401 {
            return arm_raw(&self.ends, &self.access(true).await?, method, path, body).await;
        }
        Ok(a)
    }

    async fn ok(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, Fail> {
        let a = self.arm(method, path, body).await?;
        if !(200..300).contains(&a.status) {
            return Err(arm_fail(&a, None));
        }
        Ok(a.body)
    }

    async fn list(&self, path: &str) -> Result<Vec<Value>, Fail> {
        arm_list(&self.ends, &self.access(false).await?, path).await
    }

    pub(crate) async fn accepted(&self) -> Result<(), Fail> {
        self.ok("GET", &format!("{}?api-version={SUBSCRIPTIONS_API}", self.sub()), None).await.map(|_| ())
    }

    /// Compute and Network turned on in the subscription (a free switch Azure needs before it makes a machine there).
    async fn registered(&self) -> Result<(), Fail> {
        for ns in ["Microsoft.Compute", "Microsoft.Network"] {
            let p = format!("{}/providers/{ns}?api-version={RESOURCES_API}", self.sub());
            let v = self.ok("GET", &p, None).await?;
            if s(&v, "registrationState").is_some_and(|x| x.eq_ignore_ascii_case("Registered")) {
                continue;
            }
            self.ok("POST", &format!("{}/providers/{ns}/register?api-version={RESOURCES_API}", self.sub()), None).await?;
            let started = std::time::Instant::now();
            loop {
                let v = self.ok("GET", &p, None).await?;
                if s(&v, "registrationState").is_some_and(|x| x.eq_ignore_ascii_case("Registered")) {
                    break;
                }
                if started.elapsed() > Duration::from_secs(600) {
                    return Err(Fail::Refused(409, format!("Azure is still turning on {ns} in your subscription. Try again in a few minutes.")));
                }
                tokio::time::sleep(Duration::from_secs(10)).await;
            }
        }
        Ok(())
    }

    /// The places the subscription offers (Azure's physical regions), and the three sizes in `place` (or the first
    /// place offered): the cheapest x86 size of each shape that isn't restricted for this subscription there, priced
    /// from Azure's public list (Linux, pay as you go, US dollars) with its disk and public address added.
    pub(crate) async fn offers(&self, place: Option<&str>) -> Result<CloudOffers, Fail> {
        let mut places: Vec<CloudPlace> = self
            .list(&format!("{}/locations?api-version={SUBSCRIPTIONS_API}", self.sub()))
            .await?
            .iter()
            .filter(|p| p.pointer("/metadata/regionType").and_then(Value::as_str).is_none_or(|t| t.eq_ignore_ascii_case("Physical")))
            .filter_map(|p| {
                let id = s(p, "name").filter(|i| good_name(i))?;
                Some(CloudPlace { id: id.to_string(), name: s(p, "displayName").unwrap_or(id).chars().take(60).collect() })
            })
            .collect();
        places.sort_by_key(|p| FIRST_PLACES.iter().position(|f| *f == p.id).unwrap_or(FIRST_PLACES.len()));
        let region = match place {
            Some(p) if places.iter().any(|x| x.id == p) => p.to_string(),
            Some(_) => return Err(Fail::Refused(400, "Azure doesn't offer that place to your subscription.".into())),
            None => match places.first() {
                Some(p) => p.id.clone(),
                None => return Ok(CloudOffers { provider: CloudProvider::Azure, sizes: Vec::new(), places }),
            },
        };
        self.registered().await?;
        let cands = self.candidates(&region).await?;
        let prices = self.prices(&region, &cands.iter().map(|c| c.0.clone()).collect::<Vec<_>>()).await.unwrap_or_default();
        let extra = self.extra(&region).await.unwrap_or(0.0);
        let sizes = cands
            .into_iter()
            .map(|(name, cpus, mem, _)| CloudSize {
                monthly: prices.get(&name.to_ascii_lowercase()).map(|h| Money {
                    amount: ((h * HOURS + extra) * 100.0).round() / 100.0,
                    currency: "USD".into(),
                }),
                id: name,
                cpus,
                memory_gb: mem,
                disk_gb: DISK_GB,
                places: vec![region.clone()],
                suggested: false,
            })
            .collect();
        Ok(CloudOffers { provider: CloudProvider::Azure, sizes: super::providers::offered(sizes), places })
    }

    /// The VM sizes of the three shapes in `region`: name, vCPUs, GB of memory, Gen 2.
    async fn candidates(&self, region: &str) -> Result<Vec<(String, u32, f64, bool)>, Fail> {
        let f = enc(&format!("location eq '{region}'"));
        let list = self.list(&format!("{}/providers/Microsoft.Compute/skus?api-version={SKUS_API}&$filter={f}", self.sub())).await?;
        Ok(list
            .iter()
            .filter(|k| s(k, "resourceType") == Some("virtualMachines"))
            .filter_map(|k| {
                let name = s(k, "name").filter(|n| good_name(n))?.to_string();
                let caps: Vec<(&str, &str)> = k
                    .get("capabilities")
                    .and_then(Value::as_array)?
                    .iter()
                    .filter_map(|c| Some((s(c, "name")?, s(c, "value")?)))
                    .collect();
                let cap = |n: &str| caps.iter().find(|(a, _)| *a == n).map(|(_, v)| *v);
                if cap("CpuArchitectureType").is_some_and(|a| a != "x64") {
                    return None;
                }
                let cpus: u32 = cap("vCPUs")?.parse().ok()?;
                let mem: f64 = cap("MemoryGB")?.parse().ok()?;
                if !SHAPES.iter().any(|(c, m)| *c == cpus && (m - mem).abs() < 0.01) {
                    return None;
                }
                let restricted = k
                    .get("restrictions")
                    .and_then(Value::as_array)
                    .is_some_and(|r| r.iter().any(|x| s(x, "type") == Some("Location")));
                if restricted {
                    return None;
                }
                Some((name, cpus, mem, cap("HyperVGenerations").unwrap_or("").contains("V2")))
            })
            .collect())
    }

    /// Azure's public price list (no sign-in), five pages at most.
    async fn retail(&self, filter: &str) -> Result<Vec<Value>, Fail> {
        let base = Base::parse(&self.ends.prices).map_err(Fail::Unreachable)?;
        let mut out = Vec::new();
        let mut path = format!("?currencyCode='USD'&$filter={}", enc(filter));
        for _ in 0..5 {
            let a = http::request_with(&base, None, "GET", &path, None).await.map_err(Fail::Unreachable)?;
            if !(200..300).contains(&a.status) {
                return Err(Fail::Refused(a.status, "Azure's price list".into()));
            }
            out.extend(a.body.get("Items").and_then(Value::as_array).cloned().unwrap_or_default());
            match s(&a.body, "NextPageLink").and_then(|n| n.split_once('?')) {
                Some((_, q)) if !q.contains(['\r', '\n', ' ', '#']) => path = format!("?{q}"),
                _ => break,
            }
        }
        Ok(out)
    }

    /// Linux pay-as-you-go prices by the hour, by lower-cased size name.
    async fn prices(&self, region: &str, names: &[String]) -> Result<std::collections::HashMap<String, f64>, Fail> {
        let mut out = std::collections::HashMap::new();
        if names.is_empty() {
            return Ok(out);
        }
        let f = format!(
            "serviceName eq 'Virtual Machines' and armRegionName eq '{region}' and priceType eq 'Consumption' and ({})",
            names.iter().map(|n| format!("armSkuName eq '{n}'")).collect::<Vec<_>>().join(" or ")
        );
        for i in self.retail(&f).await? {
            let (product, sku) = (s(&i, "productName").unwrap_or(""), s(&i, "skuName").unwrap_or(""));
            if product.contains("Windows") || sku.contains("Spot") || sku.contains("Low Priority") || s(&i, "unitOfMeasure") != Some("1 Hour") {
                continue;
            }
            let (Some(n), Some(p)) = (s(&i, "armSkuName"), i.get("retailPrice").and_then(Value::as_f64)) else { continue };
            let e = out.entry(n.to_ascii_lowercase()).or_insert(f64::MAX);
            *e = e.min(p);
        }
        Ok(out)
    }

    /// What is billed a month beside the machine: its Standard SSD OS disk (E4) and its Standard public IPv4 address.
    async fn extra(&self, region: &str) -> Result<f64, Fail> {
        let disk = self
            .retail(&format!("serviceName eq 'Storage' and armRegionName eq '{region}' and productName eq 'Standard SSD Managed Disks' and skuName eq 'E4 LRS'"))
            .await?
            .iter()
            .find(|i| s(i, "unitOfMeasure").is_some_and(|u| u.contains("Month")) && s(i, "meterName").is_some_and(|m| m.contains("Disk")))
            .and_then(|i| i.get("retailPrice").and_then(Value::as_f64))
            .unwrap_or(0.0);
        let ip = self
            .retail(&format!("serviceName eq 'Virtual Network' and armRegionName eq '{region}' and productName eq 'IP Addresses' and skuName eq 'Standard'"))
            .await?
            .iter()
            .find(|i| s(i, "meterName").is_some_and(|m| m.contains("Static")) && s(i, "unitOfMeasure") == Some("1 Hour"))
            .and_then(|i| i.get("retailPrice").and_then(Value::as_f64))
            .unwrap_or(0.0);
        Ok(disk + ip * HOURS)
    }

    fn id(&self, name: &str, kind: &str, item: &str) -> String {
        format!("{}/resourceGroups/{name}/providers/{kind}/{item}", self.sub())
    }

    /// PUT, then followed until Azure says it is made (its provisioningState).
    async fn put(&self, path: &str, api: &str, what: &str, body: Value) -> Result<(), Fail> {
        let p = format!("{path}?api-version={api}");
        let a = self.arm("PUT", &p, Some(&body)).await?;
        if !(200..300).contains(&a.status) {
            return Err(arm_fail(&a, Some(what)));
        }
        let started = std::time::Instant::now();
        let mut state = a.body.pointer("/properties/provisioningState").and_then(Value::as_str).map(str::to_string);
        loop {
            match state.as_deref() {
                None | Some("Succeeded") => return Ok(()),
                Some("Failed" | "Canceled") => return Err(Fail::Refused(500, format!("Azure couldn't make {what}."))),
                _ => {}
            }
            if started.elapsed() > MAKING_MOST {
                return Err(Fail::Unreachable(format!("Azure is still making {what} after half an hour")));
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
            state = self.ok("GET", &p, None).await?.pointer("/properties/provisioningState").and_then(Value::as_str).map(str::to_string);
        }
    }

    /// The resource group named `name`, and whether it is Lumen Next's (tagged for this server). `None`: no such group.
    async fn group(&self, name: &str) -> Result<Option<(Value, bool)>, Fail> {
        let a = self.arm("GET", &format!("{}/resourcegroups/{name}?api-version={RESOURCES_API}", self.sub()), None).await?;
        if a.status == 404 {
            return Ok(None);
        }
        if !(200..300).contains(&a.status) {
            return Err(arm_fail(&a, None));
        }
        let ours = a.body.pointer(&format!("/tags/{TAG}")).and_then(Value::as_str) == Some(TAG_VALUE)
            && a.body.pointer(&format!("/tags/{SERVER_TAG}")).and_then(Value::as_str) == Some(name);
        Ok(Some((a.body, ours)))
    }

    fn not_ours(name: &str) -> Fail {
        Fail::Refused(
            409,
            format!("A resource group named {name} is in your subscription and isn't labelled as Lumen's, so Lumen leaves it alone."),
        )
    }

    /// Makes one server (the module's head says what): each step followed to its end. A step Azure refuses after the
    /// group exists takes the whole group away again.
    pub(crate) async fn create(&self, name: &str, size: &str, place: &str, user_data: &str) -> Result<Machine, Fail> {
        if !lumen_name(name) || !good_name(size) || !good_name(place) {
            return Err(Fail::Refused(400, "not a Lumen name, size or place".into()));
        }
        let custom = super::userdata::base64(user_data.as_bytes());
        if custom.len() > CUSTOM_DATA_MOST {
            return Err(Fail::Refused(400, "Lumen's setup is too big for Azure's custom data. Nothing was made.".into()));
        }
        self.registered().await?;
        let gen2 = self.candidates(place).await?.iter().find(|c| c.0.eq_ignore_ascii_case(size)).map(|c| c.3);
        let Some(gen2) = gen2 else {
            return Err(Fail::Refused(400, "Azure doesn't offer that size in this place now. Nothing was made.".into()));
        };
        if self.group(name).await?.is_some() {
            return Err(Fail::Refused(409, format!("A resource group named {name} is already in your subscription. Nothing was made; try again.")));
        }
        let key = nobodys_key();
        let made = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let tags = json!({ TAG: TAG_VALUE, SERVER_TAG: name });
        let g = self
            .arm(
                "PUT",
                &format!("{}/resourcegroups/{name}?api-version={RESOURCES_API}", self.sub()),
                Some(&json!({ "location": place, "tags": { TAG: TAG_VALUE, SERVER_TAG: name, SIZE_TAG: size, MADE_TAG: made.to_string() } })),
            )
            .await?;
        if !(200..300).contains(&g.status) {
            return Err(arm_fail(&g, Some("its resource group")));
        }
        let steps = async {
            let nsg = self.id(name, "Microsoft.Network", &format!("networkSecurityGroups/{name}-nsg"));
            self.put(&nsg, NETWORK_API, "its network security group", json!({
                "location": place, "tags": tags,
                "properties": { "securityRules": [{ "name": "lumen-nothing-in", "properties": {
                    "priority": 100, "direction": "Inbound", "access": "Deny", "protocol": "*",
                    "sourceAddressPrefix": "*", "sourcePortRange": "*", "destinationAddressPrefix": "*", "destinationPortRange": "*" } }] }
            }))
            .await?;
            // Checked as Azure now has it: Lumen's deny-all, and no rule that lets anything in.
            let now = self.ok("GET", &format!("{nsg}?api-version={NETWORK_API}"), None).await?;
            let rules = now.pointer("/properties/securityRules").and_then(Value::as_array).cloned().unwrap_or_default();
            let opens = rules.iter().any(|r| {
                r.pointer("/properties/direction").and_then(Value::as_str) == Some("Inbound")
                    && r.pointer("/properties/access").and_then(Value::as_str) == Some("Allow")
            });
            let denies = rules.iter().any(|r| s(r, "name") == Some("lumen-nothing-in") && r.pointer("/properties/access").and_then(Value::as_str) == Some("Deny"));
            if opens || !denies {
                return Err(Fail::Refused(409, "Azure's network security group for it doesn't let nothing in as Lumen asked, so nothing more was made.".into()));
            }
            let vnet = self.id(name, "Microsoft.Network", &format!("virtualNetworks/{name}-net"));
            self.put(&vnet, NETWORK_API, "its network", json!({
                "location": place, "tags": tags,
                "properties": { "addressSpace": { "addressPrefixes": ["10.77.0.0/16"] }, "subnets": [{ "name": "lumen", "properties": {
                    "addressPrefix": "10.77.0.0/24", "defaultOutboundAccess": false, "networkSecurityGroup": { "id": nsg } } }] }
            }))
            .await?;
            let ip = self.id(name, "Microsoft.Network", &format!("publicIPAddresses/{name}-ip"));
            self.put(&ip, NETWORK_API, "its public address", json!({
                "location": place, "tags": tags, "sku": { "name": "Standard", "tier": "Regional" },
                "properties": { "publicIPAllocationMethod": "Static", "publicIPAddressVersion": "IPv4" }
            }))
            .await?;
            let nic = self.id(name, "Microsoft.Network", &format!("networkInterfaces/{name}-nic"));
            self.put(&nic, NETWORK_API, "its network interface", json!({
                "location": place, "tags": tags,
                "properties": { "networkSecurityGroup": { "id": nsg }, "ipConfigurations": [{ "name": "lumen", "properties": {
                    "privateIPAllocationMethod": "Dynamic", "subnet": { "id": format!("{vnet}/subnets/lumen") }, "publicIPAddress": { "id": ip } } }] }
            }))
            .await?;
            let vm = self.id(name, "Microsoft.Compute", &format!("virtualMachines/{name}"));
            self.put(&vm, COMPUTE_API, "the virtual machine", json!({
                "location": place, "tags": tags,
                "properties": {
                    "hardwareProfile": { "vmSize": size },
                    "storageProfile": {
                        "imageReference": { "publisher": "Canonical", "offer": "ubuntu-24_04-lts", "sku": if gen2 { "server" } else { "server-gen1" }, "version": "latest" },
                        "osDisk": { "createOption": "FromImage", "deleteOption": "Delete", "managedDisk": { "storageAccountType": "StandardSSD_LRS" } }
                    },
                    "osProfile": {
                        "computerName": name, "adminUsername": ADMIN, "customData": custom,
                        "linuxConfiguration": { "disablePasswordAuthentication": true, "provisionVMAgent": true,
                            "ssh": { "publicKeys": [{ "path": format!("/home/{ADMIN}/.ssh/authorized_keys"), "keyData": key }] } }
                    },
                    "networkProfile": { "networkInterfaces": [{ "id": nic, "properties": { "primary": true, "deleteOption": "Delete" } }] },
                    "diagnosticsProfile": { "bootDiagnostics": { "enabled": true } }
                }
            }))
            .await
        };
        if let Err(f) = steps.await {
            if matches!(f, Fail::Unreachable(_)) {
                return Err(f);
            }
            // Refused after the group exists: the whole group taken away again.
            let gone = self.delete(name).await.unwrap_or(false);
            let w = match &f {
                Fail::Token(w) | Fail::Refused(_, w) | Fail::Unreachable(w) => w.clone(),
            };
            return Err(Fail::Refused(
                409,
                if gone {
                    format!("{w} Lumen took away what it had made (the resource group {name}), so nothing of it is billed.")
                } else {
                    format!("{w} The resource group {name} holds what was made: delete it in the Azure portal.")
                },
            ));
        }
        self.machine(name).await?.ok_or(Fail::Unreachable("Azure made it and then didn't show it".into()))
    }

    /// What Azure says of the server; `None` when its resource group isn't there.
    pub(crate) async fn machine(&self, name: &str) -> Result<Option<Machine>, Fail> {
        if !lumen_name(name) {
            return Err(Fail::Refused(400, "not a machine id".into()));
        }
        let Some((group, ours)) = self.group(name).await? else { return Ok(None) };
        if !ours {
            return Err(Self::not_ours(name));
        }
        let place = s(&group, "location").map(str::to_string);
        let a = self
            .arm("GET", &format!("{}?$expand=instanceView&api-version={COMPUTE_API}", self.id(name, "Microsoft.Compute", &format!("virtualMachines/{name}"))), None)
            .await?;
        let created = group.pointer(&format!("/tags/{MADE_TAG}")).and_then(Value::as_str).and_then(|t| t.parse().ok());
        if a.status == 404 {
            let deleting = group.pointer("/properties/provisioningState").and_then(Value::as_str) == Some("Deleting");
            return Ok(Some(Machine {
                id: name.into(),
                name: name.into(),
                power: if deleting { Some(CloudPower::Stopping) } else { None },
                size: group.pointer(&format!("/tags/{SIZE_TAG}")).and_then(Value::as_str).map(str::to_string),
                place,
                created_at: created,
                running: false,
            }));
        }
        if !(200..300).contains(&a.status) {
            return Err(arm_fail(&a, None));
        }
        let codes: Vec<&str> = a
            .body
            .pointer("/properties/instanceView/statuses")
            .and_then(Value::as_array)
            .map(|x| x.iter().filter_map(|c| s(c, "code")).collect())
            .unwrap_or_default();
        let has = |c: &str| codes.contains(&c);
        let power = if has("PowerState/running") {
            Some(CloudPower::On)
        } else if has("PowerState/deallocated") || has("PowerState/stopped") {
            Some(CloudPower::Off)
        } else if has("PowerState/starting") {
            Some(CloudPower::Starting)
        } else if has("PowerState/deallocating") || has("PowerState/stopping") {
            Some(CloudPower::Stopping)
        } else {
            None
        };
        let running = a.body.pointer("/properties/provisioningState").and_then(Value::as_str) == Some("Succeeded") && has("PowerState/running");
        Ok(Some(Machine {
            id: name.into(),
            name: name.into(),
            power,
            size: a.body.pointer("/properties/hardwareProfile/vmSize").and_then(Value::as_str).map(str::to_string),
            place,
            created_at: created,
            running,
        }))
    }

    /// Resource groups tagged as Lumen Next's in the subscription, named as Lumen names its servers.
    pub(crate) async fn lumen_machines(&self) -> Result<Vec<Machine>, Fail> {
        let f = enc(&format!("tagName eq '{TAG}' and tagValue eq '{TAG_VALUE}'"));
        Ok(self
            .list(&format!("{}/resourcegroups?$filter={f}&api-version={RESOURCES_API}", self.sub()))
            .await?
            .iter()
            .filter_map(|g| {
                let name = s(g, "name").filter(|n| lumen_name(n))?;
                Some(Machine {
                    id: name.into(),
                    name: name.into(),
                    power: None,
                    size: g.pointer(&format!("/tags/{SIZE_TAG}")).and_then(Value::as_str).map(str::to_string),
                    place: s(g, "location").map(str::to_string),
                    created_at: g.pointer(&format!("/tags/{MADE_TAG}")).and_then(Value::as_str).and_then(|t| t.parse().ok()),
                    running: false,
                })
            })
            .collect())
    }

    /// Switch Off: Deallocate (it stops and gives back its hardware, so its compute stops billing; its disk and address
    /// still do). Switch On: Start. Sent, not followed: what it is then is read with [`Az::machine`].
    pub(crate) async fn power(&self, name: &str, on: bool) -> Result<(), Fail> {
        if !lumen_name(name) {
            return Err(Fail::Refused(400, "not a machine id".into()));
        }
        let vm = self.id(name, "Microsoft.Compute", &format!("virtualMachines/{name}"));
        let a = self.arm("POST", &format!("{vm}/{}?api-version={COMPUTE_API}", if on { "start" } else { "deallocate" }), None).await?;
        if !(200..300).contains(&a.status) {
            return Err(arm_fail(&a, None));
        }
        Ok(())
    }

    /// Takes the server's resource group away with everything in it (only ever a group that is Lumen Next's). False
    /// when there was no such group. Azure deletes it in the background; its bill stops once it is gone.
    pub(crate) async fn delete(&self, name: &str) -> Result<bool, Fail> {
        if !lumen_name(name) {
            return Err(Fail::Refused(400, "not a machine id".into()));
        }
        let Some((_, ours)) = self.group(name).await? else { return Ok(false) };
        if !ours {
            return Err(Self::not_ours(name));
        }
        let a = self.arm("DELETE", &format!("{}/resourcegroups/{name}?api-version={RESOURCES_API}", self.sub()), None).await?;
        match a.status {
            404 => Ok(false),
            200..=299 => Ok(true),
            _ => Err(arm_fail(&a, None)),
        }
    }
}

impl Az {
    /// A machine's resource id as Lumen takes it into a path: in this subscription, a virtual machine, plain letters.
    pub(crate) fn good_vm(&self, id: &str) -> bool {
        let sub = self.sub().to_ascii_lowercase();
        let l = id.to_ascii_lowercase();
        let parts: Vec<&str> = id.split('/').collect();
        l.starts_with(&format!("{sub}/resourcegroups/"))
            && l.contains("/providers/microsoft.compute/virtualmachines/")
            && parts.len() == 9
            && !id.contains("..")
            && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"/-_.()".contains(&b))
    }

    /// Round 22: every virtual machine in the subscription, in every resource group, with its power from the same
    /// listing asked for its status. Machines in a group of Lumen's are marked so.
    pub(crate) async fn everything(&self) -> Result<Vec<super::providers::Found>, Fail> {
        use super::providers::Found;
        let path = format!("{}/providers/Microsoft.Compute/virtualMachines?api-version={COMPUTE_API}", self.sub());
        let vms = self.list(&path).await?;
        // Power, from the listing with each machine's status (one more listing; unknown when it fails).
        let status: std::collections::HashMap<String, Vec<String>> = self
            .list(&format!("{path}&statusOnly=true"))
            .await
            .unwrap_or_default()
            .iter()
            .filter_map(|v| {
                let id = s(v, "id")?.to_ascii_lowercase();
                let codes = v
                    .pointer("/properties/instanceView/statuses")
                    .and_then(Value::as_array)?
                    .iter()
                    .filter_map(|c| s(c, "code").map(str::to_string))
                    .collect();
                Some((id, codes))
            })
            .collect();
        Ok(vms
            .iter()
            .filter_map(|v| {
                let id = s(v, "id")?.to_string();
                if !self.good_vm(&id) {
                    return None;
                }
                let name: String = s(v, "name").unwrap_or("").chars().take(64).collect();
                let group = id.split('/').nth(4).unwrap_or("");
                let codes = status.get(&id.to_ascii_lowercase());
                let has = |c: &str| codes.is_some_and(|x| x.iter().any(|y| y == c));
                let power = if has("PowerState/running") {
                    Some(CloudPower::On)
                } else if has("PowerState/deallocated") || has("PowerState/stopped") {
                    Some(CloudPower::Off)
                } else if has("PowerState/starting") {
                    Some(CloudPower::Starting)
                } else if has("PowerState/deallocating") || has("PowerState/stopping") {
                    Some(CloudPower::Stopping)
                } else {
                    None
                };
                let os = match v.pointer("/properties/storageProfile/osDisk/osType").and_then(Value::as_str) {
                    Some("Linux") => Some(CloudOs::Linux),
                    Some("Windows") => Some(CloudOs::Windows),
                    _ => None,
                };
                let image = v.pointer("/properties/storageProfile/imageReference");
                let system = image.and_then(|i| match (s(i, "offer"), s(i, "sku")) {
                    (Some(o), Some(k)) => Some(format!("{o} {k}").chars().take(60).collect()),
                    _ => None,
                });
                let size = v.pointer("/properties/hardwareProfile/vmSize").and_then(Value::as_str).map(str::to_string);
                let arm = size.as_deref().is_some_and(|z| {
                    // Azure's Arm sizes carry a "p" in their features (Dpsv5, Epsv6, Bpsv2).
                    let l = z.to_ascii_lowercase();
                    l.contains("ps_v") || l.contains("pls_v") || l.contains("pds_v") || l.contains("plds_v")
                });
                Some(Found {
                    m: Machine {
                        id: id.clone(),
                        name,
                        power,
                        size,
                        place: s(v, "location").map(str::to_string),
                        created_at: v.pointer("/properties/timeCreated").and_then(Value::as_str).and_then(super::providers::time_of),
                        running: power == Some(CloudPower::On),
                    },
                    cpus: None,
                    memory_gb: None,
                    monthly: None,
                    os,
                    system,
                    address: None,
                    arm,
                    lumens: lumen_name(group) && s(v, "name") == Some(group),
                })
            })
            .collect())
    }

    /// Round 22: a machine's public address, for SSH: its first network card's public IP, if it has one.
    pub(crate) async fn address_of(&self, vm: &str) -> Result<Option<String>, Fail> {
        if !self.good_vm(vm) {
            return Err(Fail::Refused(400, "not a machine id".into()));
        }
        let v = self.ok("GET", &format!("{vm}?api-version={COMPUTE_API}"), None).await?;
        let good = |x: &str| x.starts_with("/subscriptions/") && !x.contains("..") && x.bytes().all(|b| b.is_ascii_alphanumeric() || b"/-_.()".contains(&b));
        let Some(nic) = v
            .pointer("/properties/networkProfile/networkInterfaces")
            .and_then(Value::as_array)
            .and_then(|n| n.first())
            .and_then(|n| s(n, "id"))
            .filter(|x| good(x))
        else {
            return Ok(None);
        };
        let n = self.ok("GET", &format!("{nic}?api-version={NETWORK_API}"), None).await?;
        let Some(pip) = n
            .pointer("/properties/ipConfigurations")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find_map(|c| c.pointer("/properties/publicIPAddress/id").and_then(Value::as_str))
            .filter(|x| good(x))
        else {
            return Ok(None);
        };
        let p = self.ok("GET", &format!("{pip}?api-version={NETWORK_API}"), None).await?;
        Ok(p.pointer("/properties/ipAddress").and_then(Value::as_str).map(str::to_string))
    }

    /// Round 22: Azure's Run Command (`RunShellScript`, as root, through the machine's own agent) with one script, and
    /// what it said (Azure keeps the last 4,096 bytes). Followed to its end: Azure answers 202 with where to look.
    pub(crate) async fn run_command(&self, vm: &str, script: &str) -> Result<String, Fail> {
        if !self.good_vm(vm) {
            return Err(Fail::Refused(400, "not a machine id".into()));
        }
        let body = json!({ "commandId": "RunShellScript", "script": [script] });
        let a = self.arm("POST", &format!("{vm}/runCommand?api-version={COMPUTE_API}"), Some(&body)).await?;
        let said = |b: &Value| -> String {
            b.get("value")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|x| s(x, "message"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        match a.status {
            200 => return Ok(said(&a.body)),
            202 => {}
            _ => return Err(arm_fail(&a, None)),
        }
        let Some(look) = a.location.as_deref().and_then(|l| arm_path(&self.ends.arm, l)).map(str::to_string) else {
            return Ok(String::new());
        };
        // Azure runs a script for 90 minutes at most.
        let started = std::time::Instant::now();
        while started.elapsed() < Duration::from_secs(95 * 60) {
            tokio::time::sleep(Duration::from_secs(if cfg!(test) { 1 } else { 10 })).await;
            let r = self.arm("GET", &look, None).await?;
            match r.status {
                200 => return Ok(said(&r.body)),
                202 => continue,
                _ => return Err(arm_fail(&r, None)),
            }
        }
        Err(Fail::Unreachable("Azure's Run Command didn't end in 90 minutes".into()))
    }
}

/// An SSH public key whose secret half is never kept (Azure insists every Linux machine has an admin with a key or a
/// password; this admin has neither a password nor a key anyone holds, and SSH is masked and let in by nothing).
fn nobodys_key() -> String {
    let rng = ring::rand::SystemRandom::new();
    let pk = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng)
        .ok()
        .and_then(|p| ring::signature::Ed25519KeyPair::from_pkcs8(p.as_ref()).ok())
        .map(|k| ring::signature::KeyPair::public_key(&k).as_ref().to_vec())
        .unwrap_or_else(|| crate::remote::random_bytes::<32>().to_vec());
    let mut blob = Vec::new();
    for part in [b"ssh-ed25519".as_slice(), pk.as_slice()] {
        blob.extend_from_slice(&(part.len() as u32).to_be_bytes());
        blob.extend_from_slice(part);
    }
    format!("ssh-ed25519 {} nobody", super::userdata::base64(&blob))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_lumens_names_are_touched() {
        assert!(lumen_name("lumen-ab12cd"));
        assert!(!lumen_name("lumen-AB12cd"));
        assert!(!lumen_name("prod-servers"));
        assert!(!lumen_name("lumen-ab12cd/../x"));
    }

    #[test]
    fn a_next_link_is_followed_only_on_resource_manager() {
        let arm = "https://management.azure.com";
        assert_eq!(arm_path(arm, "https://management.azure.com/subscriptions?x=1"), Some("/subscriptions?x=1"));
        assert_eq!(arm_path(arm, "https://management.azure.com.evil.example/x"), None);
        assert_eq!(arm_path(arm, "https://evil.example/https://management.azure.com/x"), None);
    }

    #[test]
    fn sign_in_failures_in_words() {
        assert!(sign_in_words(Some("access_denied"), None).contains("cancelled"));
        assert!(sign_in_words(Some("invalid_grant"), Some("AADSTS70008: expired")).contains("ended"));
        assert!(sign_in_words(None, Some("AADSTS90094: admin")).contains("administrators"));
        // Round 29 (130): a personal account turned away is told what to do, in plain words.
        let w = sign_in_words(Some("invalid_request"), Some("AADSTS500200: User account 'alex@example.org' is a personal Microsoft account."));
        assert!(w.contains("Tenant ID") && !w.contains("AADSTS"), "{w}");
    }

    /// Round 29 (130): no directory typed signs in at `organizations` (never `common`, which sends a personal account
    /// to Microsoft's consumer side); a typed Tenant ID or domain wins.
    #[tokio::test]
    async fn signs_in_at_organizations_unless_a_directory_is_typed() {
        let e = ends(Some("http://127.0.0.1:9")).unwrap();
        let a = begin(&e, None).await.unwrap();
        assert!(a.address.starts_with("http://127.0.0.1:9/azure/login/organizations/oauth2/v2.0/authorize?"), "{}", a.address);
        assert_eq!(a.tenant, "organizations");
        let t = "3f1c8a2e-5b7d-4e19-9a6c-0d2b4f8e7a11";
        let b = begin(&e, Some(&format!(" {t} "))).await.unwrap();
        assert!(b.address.starts_with(&format!("http://127.0.0.1:9/azure/login/{t}/oauth2/v2.0/authorize?")), "{}", b.address);
        let d = begin(&e, Some("example.onmicrosoft.com")).await.unwrap();
        assert!(d.address.contains("/azure/login/example.onmicrosoft.com/oauth2/"), "{}", d.address);
        assert!(!is_tenant("organizations") && !is_tenant("common") && is_tenant(t));
    }

    #[test]
    fn a_query_reads_back() {
        let q = query("code=a%2Bb&state=x_y-z&e=1+2");
        assert_eq!(q[0], ("code".into(), "a+b".into()));
        assert_eq!(q[2], ("e".into(), "1 2".into()));
        assert_eq!(dec(&enc("location eq 'west europe'")), "location eq 'west europe'");
    }

    #[test]
    fn the_key_is_an_ssh_ed25519_key() {
        let k = nobodys_key();
        assert!(k.starts_with("ssh-ed25519 AAAAC3NzaC1lZDI1NTE5"));
    }
}
