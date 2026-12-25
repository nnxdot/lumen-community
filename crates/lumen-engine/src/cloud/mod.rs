//! Cloud (docs/CLOUD.md): a Lumen engine on a machine in her own Hetzner or DigitalOcean account, made from the app.
//!
//! - **The token** is kept in the system's keystore under `Lumen Community Cloud` (`tools::keystore`), read for each call
//!   and sent to that provider's own API alone (`providers.rs`, `http.rs`). Never in a file, a reply or an event.
//! - **The records** are in `cloud.json` (owner only, written whole): one per machine asked for, written before the
//!   provider is asked, with the join code's SHA-256 and its end, never the code.
//! - **The join code**: made for one machine, put in its user data (`userdata.rs`), taken once by that machine's join
//!   (`set/link.rs` asks [`Engine::cloud_take_code`]), dead after two hours.
//! - **Nothing runs while nothing changes**: one watch task per machine on its way (made, setting up), and a poll of a
//!   machine's power for three minutes after a press. Opening Cloud looks at the providers again (`cloud.get`), at
//!   most once a minute.
//!
//! Lock order: the state's lock may be held while this one is taken, never the other way round.

pub(crate) mod azure;
pub mod existing;
mod http;
pub mod join;
pub(crate) mod providers;
pub mod setup;
pub mod ssh;
pub mod userdata;

use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Notify;

use self::providers::{Api, Fail};
use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    tools::keystore,
};

/// The keystore's service name for her providers' tokens.
pub const KEYSTORE: &str = "Lumen Community Cloud";
/// Every provider, in the order the sheet shows them.
const PROVIDERS: [CloudProvider; 3] = [CloudProvider::Hetzner, CloudProvider::Digitalocean, CloudProvider::Azure];
const FILE: &str = "cloud.json";
/// The lowest set-up script this build takes (`LUMEN_CLOUD_SETUP_VERSION` in `Next/cloud/lumen-server.sh`). 3 (round
/// 20): the first that takes the engine `setup.json` pins (`setup::Pins`), checked here with all three signatures;
/// an older script would read the list again on the machine and check Ed25519 alone.
pub const SETUP_MIN: u32 = 3;
/// How long a join code works.
pub const CODE_LIFE_MS: i64 = 2 * 3600 * 1000;
/// Machines on their way at once.
const ON_THE_WAY_MOST: usize = 8;
/// How long a provider may take to start a machine.
const MAKING_MOST_MS: i64 = 10 * 60 * 1000;
/// How long a running machine may take to set itself up and join.
const SETUP_MOST_MS: i64 = 30 * 60 * 1000;
/// A create whose answer was lost: looked for by its name this often, for this long.
const LOST_LOOK: Duration = Duration::from_secs(60);
const LOST_MOST_MS: i64 = 10 * 60 * 1000;
/// While a provider makes a machine, and after a press: looked at this often.
const LOOK_EVERY: Duration = Duration::from_secs(5);
const POWER_MOST: Duration = Duration::from_secs(180);
/// Opening Cloud looks at the providers again when it last did longer ago than this.
const LOOK_AGAIN: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rec {
    server: CloudServer,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    provider_id: Option<String>,
    /// The join code's SHA-256, hex, while it can still be taken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    code_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    code_until: Option<Time>,
    /// The provider's answer to the create was lost: it is looked for by its name.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    answer_lost: bool,
    /// The SHA-256 of the key the machine reports its setting up with (`setup.rs`). Kept with the record, so a report
    /// that comes after the end is told to stop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    report_hash: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    v: u32,
    servers: Vec<Rec>,
}

#[derive(Default)]
struct Inner {
    loaded: bool,
    /// The file is there and could not be read: nothing is written over it.
    held: Option<String>,
    recs: Vec<Rec>,
    others: Vec<CloudOther>,
    problems: HashMap<CloudProvider, String>,
    looked: Option<Instant>,
    watching: HashSet<Id>,
    /// Which providers have a token in the keystore, read once (a keystore may be slow, or ask) and kept current.
    tokens: Option<HashMap<CloudProvider, bool>>,
    /// Azure: a sign-in open in the browser, and what the kept sign-in says (who, its subscriptions to choose from).
    azure_signing_in: bool,
    azure_view: Option<azure::Cred>,
    /// Round 22: every other machine in her accounts, as the last look listed them.
    machines: Vec<CloudMachine>,
    /// When `cloud.refresh` last looked.
    refreshed: Option<Instant>,
}

/// What the engine holds for Cloud.
pub struct CloudRt {
    inner: Mutex<Inner>,
    /// A local stand-in for both providers' APIs (tests and checkers): `http://127.0.0.1:<port>`.
    standin: Option<String>,
    /// Told when a machine joins or reports, so its watch looks again at once.
    joined: Notify,
    /// What came to this computer through its relay (R18-CLOUD.md): a server that can't report is told apart from one
    /// whose report got as far as this computer and broke there.
    relay_seen: Mutex<RelaySeen>,
    /// Round 22: SSH to a machine she already has (`ssh.rs`): the system's, a test's fake, or none where a stand-in is.
    ssh: Arc<dyn ssh::Ssh>,
}

/// The connections that came through this computer's relay, as a late step's words need them.
#[derive(Default, Clone)]
pub(crate) struct RelaySeen {
    /// When the last one came.
    pub(crate) last: Option<Time>,
    /// The last one that came and broke before it said anything (TLS or the WebSocket), and how.
    pub(crate) broke: Option<(Time, String)>,
}

impl CloudRt {
    pub(crate) fn new(standin: Option<String>, given_ssh: Option<Arc<dyn ssh::Ssh>>) -> CloudRt {
        // Only a loopback http address is taken: a token is never sent anywhere else by it.
        let standin = standin.filter(|s| match providers::base_of(CloudProvider::Hetzner, Some(s)) {
            Ok(_) => true,
            Err(e) => {
                eprintln!("lumen-engine: LUMEN_CLOUD_STANDIN is not used: {e}");
                false
            }
        });
        // An engine with a stand-in for the providers (a test, a checker) never makes a real SSH connection.
        let ssh: Arc<dyn ssh::Ssh> = match given_ssh {
            Some(s) => s,
            None if standin.is_some() => Arc::new(ssh::Refused),
            None => Arc::new(ssh::System),
        };
        CloudRt { inner: Mutex::new(Inner::default()), standin, joined: Notify::new(), relay_seen: Mutex::default(), ssh }
    }

    /// A connection came through the relay (`relay.rs`); `broke`: it ended before it said anything, and how.
    pub(crate) fn relay_came(&self, now: Time, broke: Option<&str>) {
        let mut r = self.relay_seen.lock().unwrap_or_else(|p| p.into_inner());
        r.last = Some(now);
        if let Some(b) = broke {
            r.broke = Some((now, b.to_string()));
        }
    }

    fn relay_seen(&self) -> RelaySeen {
        self.relay_seen.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// A server that joined and whose last step, Ready, is still on its way.
fn not_ready(s: &CloudServer) -> bool {
    s.setup.as_ref().is_some_and(|x| {
        x.steps.iter().any(|t| t.id == CloudStepId::Ready && matches!(t.state, CloudStepState::Waiting | CloudStepState::Working))
    })
}

/// The SHA-256 of a code, hex.
fn hash_hex(code: &str) -> String {
    crate::remote::sha256(code.trim().to_ascii_uppercase().as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("json.new");
    {
        // Owner only: 0600 on Unix, and on Windows an access list of its own (not the folder's).
        let mut f = crate::util::create_private(&tmp)?;
        std::io::Write::write_all(&mut f, bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

fn token_of(p: CloudProvider) -> Option<String> {
    keystore::get_in(KEYSTORE, p.as_str())
}

/// A token's shape: printable, no spaces, 16 to 200 characters.
fn good_token(t: &str) -> bool {
    (16..=200).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_graphic())
}

/// Round 26: a name she gives a server, as every provider takes it: lowercase letters, numbers and dashes, a letter
/// first and no dash last, 1 to 40 long.
fn good_name(n: &str) -> bool {
    let b = n.as_bytes();
    (1..=40).contains(&b.len())
        && b[0].is_ascii_lowercase()
        && b[b.len() - 1] != b'-'
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

fn new_name() -> String {
    const A: &[u8] = b"abcdefghijkmnpqrstuvwxyz23456789";
    let r: [u8; 6] = crate::remote::random_bytes();
    format!("lumen-{}", r.iter().map(|b| A[(*b as usize) % A.len()] as char).collect::<String>())
}

fn bad(m: impl Into<String>) -> ApiError {
    ApiError::bad(m)
}
fn unavailable(m: impl Into<String>) -> ApiError {
    ApiError::new(ErrorCode::Unavailable, m)
}
fn fail_error(f: &Fail, p: CloudProvider) -> ApiError {
    match f {
        Fail::Token(_) => ApiError::new(ErrorCode::Unauthorized, f.words(p)),
        Fail::Unreachable(_) => unavailable(f.words(p)),
        Fail::Refused(..) => bad(f.words(p)),
    }
}

impl Engine {
    // ---------------------------------------------------------------------------------------------------------
    // Keeping

    /// Reads `cloud.json` and takes up the machines on their way. At the engine's start.
    pub(crate) fn cloud_load(self: &Arc<Self>) {
        let path = self.home.join(FILE);
        let mut c = self.cloud.lock();
        match std::fs::read(&path) {
            Ok(b) => match serde_json::from_slice::<Kept>(&b) {
                Ok(k) => c.recs = k.servers,
                Err(e) => c.held = Some(format!("Cloud's list ({FILE}) can't be read: {e}")),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => c.held = Some(format!("Cloud's list ({FILE}) can't be read: {e}")),
        }
        c.loaded = true;
        let on_the_way: Vec<Id> = c
            .recs
            .iter()
            .filter(|r| {
                matches!(r.server.stage, CloudStage::Asked | CloudStage::Making | CloudStage::SettingUp)
                    || (r.server.stage == CloudStage::Joined && not_ready(&r.server))
            })
            .map(|r| r.server.id.clone())
            .collect();
        drop(c);
        for id in on_the_way {
            self.cloud_watch(&id);
        }
    }

    fn cloud_save(&self, c: &Inner) {
        if c.held.is_some() || !c.loaded {
            return;
        }
        let k = Kept { v: 1, servers: c.recs.clone() };
        if let Err(e) = write_private(&self.home.join(FILE), &serde_json::to_vec_pretty(&k).expect("records serialize"))
        {
            eprintln!("lumen-engine: Cloud's list could not be written: {e}");
        }
    }

    fn cloud_ready(&self) -> CloudReady {
        if self.updates.signed_base().is_none() {
            CloudReady::NotBuilt
        } else if !keystore::available() {
            CloudReady::NoKeystore
        } else {
            CloudReady::Yes
        }
    }

    /// The state, with this computer's relay read from `st`.
    pub(crate) fn cloud_state_in(&self, st: &State) -> CloudState {
        let relay = st.remote.relay.address.is_some() && st.remote.relay.host_id.is_some();
        let ready = self.cloud_ready();
        let c = self.cloud.lock();
        let providers = PROVIDERS
            .into_iter()
            .map(|p| {
                let az = (p == CloudProvider::Azure).then_some(c.azure_view.as_ref()).flatten();
                let personal = az.is_some_and(|z| z.personal && z.subscription.is_none());
                CloudProviderState {
                    provider: p,
                    token: ready == CloudReady::Yes && c.tokens.as_ref().and_then(|t| t.get(&p).copied()).unwrap_or(false),
                    problem: c.problems.get(&p).cloned().or_else(|| c.held.clone()).or_else(|| {
                        personal.then(|| "You signed in with a personal Microsoft account, which reaches Azure through a directory of its own. Sign in to it with its Tenant ID (Azure portal → Microsoft Entra ID → Overview).".to_string())
                    }),
                    account: az.and_then(|z| z.label()),
                    signing_in: p == CloudProvider::Azure && c.azure_signing_in,
                    subscriptions: az.filter(|z| z.subscription.is_none()).map(|z| z.choices.clone()).unwrap_or_default(),
                }
            })
            .collect();
        let mut machines = c.machines.clone();
        let computers: Vec<(Id, String)> =
            st.set.view.computers().map(|m| (m.member.id.clone(), m.member.name.clone())).collect();
        existing::match_members(&mut machines, &computers);
        CloudState {
            ready,
            relay,
            providers,
            servers: c.recs.iter().map(|r| r.server.clone()).collect(),
            others: c.others.clone(),
            machines,
        }
    }

    pub(crate) fn cloud_state(&self) -> CloudState {
        self.cloud_tokens_read();
        let st = self.lock();
        self.cloud_state_in(&st)
    }

    /// Reads which providers have a token, the first time (outside every lock).
    fn cloud_tokens_read(&self) {
        if self.cloud.lock().tokens.is_some() || !keystore::available() {
            return;
        }
        let az = token_of(CloudProvider::Azure).and_then(|t| azure::Cred::of(&t));
        let t: HashMap<CloudProvider, bool> = PROVIDERS
            .into_iter()
            .map(|p| match p {
                CloudProvider::Azure => (p, az.as_ref().is_some_and(|z| z.subscription.is_some())),
                _ => (p, token_of(p).is_some()),
            })
            .collect();
        let mut c = self.cloud.lock();
        c.tokens = Some(t);
        c.azure_view = az;
    }

    fn cloud_token_kept(&self, p: CloudProvider, kept: bool) {
        self.cloud_tokens_read();
        if let Some(t) = self.cloud.lock().tokens.as_mut() {
            t.insert(p, kept);
        }
    }

    fn cloud_emit(&self) {
        self.cloud_tokens_read();
        let mut st = self.lock();
        let cloud = self.cloud_state_in(&st);
        st.emit(Event::Cloud(CloudEvent { cloud }));
    }

    /// Changes one record, keeps the list and says so. Nothing when the record is gone.
    fn cloud_change(&self, id: &str, f: impl FnOnce(&mut Rec)) -> bool {
        {
            let mut c = self.cloud.lock();
            let Some(r) = c.recs.iter_mut().find(|r| r.server.id == id) else { return false };
            f(r);
            self.cloud_save(&c);
        }
        self.cloud_emit();
        true
    }

    fn cloud_rec(&self, id: &str) -> Option<Rec> {
        self.cloud.lock().recs.iter().find(|r| r.server.id == id).cloned()
    }

    // ---------------------------------------------------------------------------------------------------------
    // The join code (called by set/link.rs under the state's lock)

    /// A code a machine of Cloud's joins with: when it is one that waits, it is spent (and kept so) and the record's
    /// id and name come back. Compared by its SHA-256 in constant time; one past its end is dropped.
    pub(crate) fn cloud_take_code(&self, given: &str, now: Time) -> Option<(Id, String)> {
        let mut c = self.cloud.lock();
        if !c.loaded || c.held.is_some() {
            return None;
        }
        let want = hash_hex(given);
        let mut changed = false;
        let mut found = None;
        for r in c.recs.iter_mut() {
            if let (Some(h), Some(until)) = (&r.code_hash, r.code_until) {
                if until <= now {
                    r.code_hash = None;
                    changed = true;
                } else if crate::util::same_secret(h.as_bytes(), want.as_bytes()) && found.is_none() {
                    r.code_hash = None;
                    changed = true;
                    found = Some((r.server.id.clone(), r.server.name.clone()));
                }
            }
        }
        if changed {
            self.cloud_save(&c);
        }
        found
    }

    /// The machine joined as `member`: its record says so. Under the state's lock.
    pub(crate) fn cloud_joined(&self, st: &mut State, id: &str, member: &str, machine: Option<String>) {
        let now = self.clock.now();
        {
            let mut c = self.cloud.lock();
            if let Some(r) = c.recs.iter_mut().find(|r| r.server.id == id) {
                r.server.stage = CloudStage::Joined;
                r.server.joined_at = Some(now);
                r.server.member = Some(member.to_string());
                r.server.machine_id = machine;
                r.server.problem = None;
                r.server.power = Some(CloudPower::On);
                if let Some(s) = r.server.setup.as_mut() {
                    setup::done(s, CloudStepId::Joined, now);
                }
            }
            self.cloud_save(&c);
        }
        self.cloud.joined.notify_waiters();
        let cloud = self.cloud_state_in(st);
        st.emit(Event::Cloud(CloudEvent { cloud }));
    }

    // ---------------------------------------------------------------------------------------------------------
    // Methods

    pub(crate) async fn cloud_call(self: &Arc<Self>, method: &str, p: Value) -> Option<ApiResult<Value>> {
        let to = |v: ApiResult<CloudState>| v.map(|s| serde_json::to_value(s).expect("state serializes"));
        Some(match method {
            CloudGet::NAME => {
                self.cloud_look_soon();
                to(Ok(self.cloud_state()))
            }
            CloudToken::NAME => match crate::set::parse::<CloudTokenParams>(&p) {
                Ok(p) => to(self.cloud_token(p).await),
                Err(e) => Err(e),
            },
            CloudOffersGet::NAME => match crate::set::parse::<CloudProviderParams>(&p) {
                Ok(p) => self
                    .cloud_offers(p.provider, p.place.as_deref())
                    .await
                    .map(|o| serde_json::to_value(o).expect("offers serialize")),
                Err(e) => Err(e),
            },
            CloudSignIn::NAME => match crate::set::parse::<CloudProviderParams>(&p) {
                Ok(p) => self
                    .cloud_sign_in(p)
                    .await
                    .map(|r| serde_json::to_value(r).expect("serializes")),
                Err(e) => Err(e),
            },
            CloudSubscriptionSet::NAME => match crate::set::parse::<CloudSubscriptionParams>(&p) {
                Ok(p) => to(self.cloud_subscription(p)),
                Err(e) => Err(e),
            },
            CloudCreate::NAME => match crate::set::parse::<CloudCreateParams>(&p) {
                Ok(p) => self
                    .cloud_create(p)
                    .await
                    .map(|server| serde_json::to_value(CloudServerReply { server }).expect("serializes")),
                Err(e) => Err(e),
            },
            CloudPowerSet::NAME => match crate::set::parse::<CloudPowerParams>(&p) {
                Ok(p) => to(self.cloud_power(&p.id, p.on).await),
                Err(e) => Err(e),
            },
            CloudDelete::NAME => match crate::set::parse::<CloudDeleteParams>(&p) {
                Ok(p) => to(self.cloud_delete(p).await),
                Err(e) => Err(e),
            },
            CloudForget::NAME => match crate::set::parse::<IdParams>(&p) {
                Ok(p) => to(self.cloud_forget(&p.id)),
                Err(e) => Err(e),
            },
            CloudRefresh::NAME => {
                self.cloud_refresh();
                to(Ok(self.cloud_state()))
            }
            CloudHostKeyGet::NAME => match crate::set::parse::<CloudHostKeyParams>(&p) {
                Ok(p) => self.cloud_host_key(p).await.map(|r| serde_json::to_value(r).expect("serializes")),
                Err(e) => Err(e),
            },
            CloudSetUp::NAME => match crate::set::parse::<CloudSetUpParams>(&p) {
                Ok(p) => self.cloud_set_up(p).await.map(|r| serde_json::to_value(r).expect("serializes")),
                Err(e) => Err(e),
            },
            CloudRetry::NAME => match crate::set::parse::<IdParams>(&p) {
                Ok(p) => self
                    .cloud_retry(&p.id)
                    .await
                    .map(|server| serde_json::to_value(CloudServerReply { server }).expect("serializes")),
                Err(e) => Err(e),
            },
            _ => return None,
        })
    }

    fn cloud_api(&self, p: CloudProvider) -> ApiResult<Api> {
        if self.cloud_ready() != CloudReady::Yes {
            return Err(unavailable(match self.cloud_ready() {
                CloudReady::NotBuilt => "Cloud isn't set up in this build.",
                _ => "This computer has no keystore Lumen can keep a token in.",
            }));
        }
        let Some(token) = token_of(p) else {
            if p == CloudProvider::Azure {
                return Err(ApiError::not_found("Sign in with Microsoft first."));
            }
            return Err(ApiError::not_found(format!("Give a {} token first.", providers::name(p))));
        };
        Api::new(p, &token, self.cloud.standin.as_deref()).map_err(bad)
    }

    async fn cloud_token(self: &Arc<Self>, p: CloudTokenParams) -> ApiResult<CloudState> {
        let token = p.token.trim().to_string();
        if p.provider == CloudProvider::Unknown {
            return Err(bad("provider: hetzner or digitalocean"));
        }
        if token.is_empty() {
            let kept = self.cloud.lock().recs.iter().any(|r| r.server.provider == p.provider);
            if kept {
                return Err(ApiError::conflict(format!(
                    "Delete its servers first: the token is how Lumen switches them off and deletes them. A new {} token can be given in its place.",
                    providers::name(p.provider)
                )));
            }
            keystore::delete_in(KEYSTORE, p.provider.as_str());
            self.cloud_token_kept(p.provider, false);
            if p.provider == CloudProvider::Azure {
                self.cloud.lock().azure_view = None;
            }
            self.cloud.lock().problems.remove(&p.provider);
            self.cloud_emit();
            return Ok(self.cloud_state());
        }
        match self.cloud_ready() {
            CloudReady::Yes => {}
            CloudReady::NotBuilt => return Err(unavailable("Cloud isn't set up in this build.")),
            _ => return Err(unavailable("This computer has no keystore Lumen can keep a token in.")),
        }
        if p.provider == CloudProvider::Azure {
            return Err(bad("Azure has no token to paste: sign in with Microsoft instead."));
        }
        if !good_token(&token) {
            return Err(bad("That doesn't look like an API token: paste it whole, with no spaces."));
        }
        let api = Api::new(p.provider, &token, self.cloud.standin.as_deref()).map_err(bad)?;
        api.accepted().await.map_err(|f| fail_error(&f, p.provider))?;
        keystore::put_in(KEYSTORE, p.provider.as_str(), &token).map_err(unavailable)?;
        self.cloud_token_kept(p.provider, true);
        {
            let mut c = self.cloud.lock();
            c.problems.remove(&p.provider);
            c.looked = None;
        }
        self.cloud_look_soon();
        self.cloud_emit();
        Ok(self.cloud_state())
    }

    async fn cloud_offers(&self, p: CloudProvider, place: Option<&str>) -> ApiResult<CloudOffers> {
        let api = self.cloud_api(p)?;
        api.offers_in(place).await.map_err(|f| fail_error(&f, p))
    }

    /// `cloud.signIn` (Azure): starts a sign-in with Microsoft. The reply is the page the app opens in the system
    /// browser; the engine waits at this computer's loopback for its answer and keeps what Microsoft gives, then lists
    /// the subscriptions (one usable one is chosen by itself). How it went comes as `cloud` events.
    async fn cloud_sign_in(self: &Arc<Self>, p: CloudProviderParams) -> ApiResult<CloudSignInReply> {
        if p.provider != CloudProvider::Azure {
            return Err(bad("Only Azure signs in; give the others a token."));
        }
        match self.cloud_ready() {
            CloudReady::Yes => {}
            CloudReady::NotBuilt => return Err(unavailable("Cloud isn't set up in this build.")),
            _ => return Err(unavailable("This computer has no keystore Lumen can keep a sign-in in.")),
        }
        if let Some(t) = p.tenant.as_deref().map(str::trim).filter(|t| !t.is_empty())
            && !azure::is_tenant(t)
        {
            return Err(bad("That isn't a Tenant ID (as the Azure portal shows it) or a directory's domain."));
        }
        let ends = azure::ends(self.cloud.standin.as_deref()).map_err(bad)?;
        let started = azure::begin(&ends, p.tenant.as_deref()).await.map_err(unavailable)?;
        let address = started.address.clone();
        {
            let mut c = self.cloud.lock();
            c.azure_signing_in = true;
            c.problems.remove(&CloudProvider::Azure);
        }
        self.cloud_emit();
        let e = self.clone();
        tokio::spawn(async move {
            let got = match azure::finish(&ends, started).await {
                Ok(mut cred) => match azure::subscriptions(&ends, &mut cred).await {
                    Ok(subs) => {
                        let usable: Vec<&CloudSubscription> = subs.iter().filter(|x| x.why.is_none()).collect();
                        if usable.len() == 1 {
                            choose(&mut cred, usable[0].id.clone(), usable[0].name.clone());
                        }
                        cred.choices = subs;
                        Ok(cred)
                    }
                    Err(f) => Err(f.words(CloudProvider::Azure)),
                },
                Err(w) => Err(w),
            };
            let words = match got {
                Ok(cred) if !cred.personal && cred.choices.is_empty() => Some(
                    "That Microsoft account has no Azure subscription Lumen can see. Make one in the Azure portal, or sign in with another account.".to_string(),
                ),
                Ok(cred) => match keystore::put_in(KEYSTORE, CloudProvider::Azure.as_str(), &cred.text()) {
                    Ok(()) => {
                        e.cloud_token_kept(CloudProvider::Azure, cred.subscription.is_some());
                        let mut c = e.cloud.lock();
                        c.azure_view = Some(cred);
                        c.looked = None;
                        None
                    }
                    Err(w) => Some(w),
                },
                Err(w) => Some(w),
            };
            {
                let mut c = e.cloud.lock();
                c.azure_signing_in = false;
                if let Some(w) = words {
                    c.problems.insert(CloudProvider::Azure, w);
                }
            }
            e.cloud_look_soon();
            e.cloud_emit();
        });
        Ok(CloudSignInReply { address })
    }

    /// `cloud.subscription` (Azure): the subscription servers are made in, from those the sign-in can see.
    fn cloud_subscription(self: &Arc<Self>, p: CloudSubscriptionParams) -> ApiResult<CloudState> {
        if p.provider != CloudProvider::Azure {
            return Err(bad("Only Azure has subscriptions."));
        }
        let Some(mut cred) = token_of(CloudProvider::Azure).and_then(|t| azure::Cred::of(&t)) else {
            return Err(ApiError::not_found("Sign in with Microsoft first."));
        };
        if cred.subscription.as_deref() != Some(p.id.as_str())
            && self.cloud.lock().recs.iter().any(|r| r.server.provider == CloudProvider::Azure)
        {
            return Err(ApiError::conflict(
                "Delete its servers first: Lumen switches them off and deletes them in the subscription they were made in.",
            ));
        }
        let Some(x) = cred.choices.iter().find(|x| x.id == p.id).cloned() else {
            return Err(bad("That isn't a subscription this sign-in can see."));
        };
        if let Some(why) = x.why {
            return Err(bad(why));
        }
        choose(&mut cred, x.id, x.name);
        keystore::put_in(KEYSTORE, CloudProvider::Azure.as_str(), &cred.text()).map_err(unavailable)?;
        self.cloud_token_kept(CloudProvider::Azure, true);
        {
            let mut c = self.cloud.lock();
            c.azure_view = Some(cred);
            c.looked = None;
        }
        self.cloud_look_soon();
        self.cloud_emit();
        Ok(self.cloud_state())
    }

    async fn cloud_create(self: &Arc<Self>, p: CloudCreateParams) -> ApiResult<CloudServer> {
        let given = p.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
        if let Some(n) = &given {
            if !good_name(n) {
                return Err(bad(
                    "A name is lowercase letters, numbers and dashes, starts with a letter, and is at most 40 long.",
                ));
            }
            if self.cloud.lock().recs.iter().any(|r| &r.server.name == n && r.server.stage != CloudStage::Gone) {
                return Err(ApiError::conflict(format!(
                    "A server named {n} is yours already. Give this one another name."
                )));
            }
        }
        let api = self.cloud_api(p.provider)?;
        let Some((base, keys)) = self.updates.signed_base() else {
            return Err(unavailable("Cloud isn't set up in this build."));
        };
        if self.cloud.lock().held.is_some() {
            return Err(unavailable("Cloud's list can't be read, so nothing is made until it can."));
        }
        // Where the machine finds this computer: its relay and the listener's certificate.
        let relay = {
            let mut st = self.lock();
            let relay = match (&st.remote.relay.address, &st.remote.relay.host_id) {
                (Some(a), Some(h)) => lumen_proto::link::LinkRelay { address: a.clone(), host_id: h.clone() },
                _ => {
                    return Err(unavailable(
                        "A cloud server reaches your devices through a relay. Lumen's relay comes with Lumen Pro, or set your own in Devices.",
                    ));
                }
            };
            // Already tried and turned away (or failing): the machine could never reach this computer, so nothing
            // is made. Connecting, or off until just now, is let through: the late step says so if it stays.
            if st.remote.enabled
                && let Some(r) = st.relay_state()
                && r.reach == lumen_proto::RelayReach::Waiting
                && let Some(why) = setup::relay_away(Some(&r))
            {
                return Err(unavailable(format!("Nothing was made: {why} Its relay is in Settings → Devices; try again once it is online there.")));
            }
            if !st.remote.enabled {
                self.remote_on(&mut st)?;
                st.emit_remote();
            }
            relay
        };
        let (_, fingerprint) = self.tls()?;
        {
            let c = self.cloud.lock();
            let on_way = c
                .recs
                .iter()
                .filter(|r| matches!(r.server.stage, CloudStage::Asked | CloudStage::Making | CloudStage::SettingUp))
                .count();
            if on_way >= ON_THE_WAY_MOST {
                return Err(ApiError::conflict(
                    "As many servers as Lumen sets up at once are on their way. Wait for one to finish.",
                ));
            }
        }
        // What the machine will download, checked here first: a server that could never set itself up is never
        // made (or billed).
        let offered = setup::site_offers(&base, &keys, SETUP_MIN)
            .await
            .map_err(|why| unavailable(format!("Nothing was made: {why}.")))?;
        // The size and place as the provider offers them now.
        let offers = api.offers_in(Some(&p.place)).await.map_err(|f| fail_error(&f, p.provider))?;
        let Some(size) = offers.sizes.iter().find(|z| z.id == p.size).cloned() else {
            return Err(bad(format!("{} doesn't offer that size now.", providers::name(p.provider))));
        };
        if !size.places.contains(&p.place) {
            return Err(bad(format!("{} can't make that size there now.", providers::name(p.provider))));
        }
        let place = offers
            .places
            .iter()
            .find(|x| x.id == p.place)
            .cloned()
            .unwrap_or(CloudPlace { id: p.place.clone(), name: p.place.clone() });
        let code = crate::remote::new_code();
        let name = given.unwrap_or_else(new_name);
        let now = self.clock.now();
        let server = CloudServer {
            id: crate::util::new_id("c"),
            provider: p.provider,
            name: name.clone(),
            size,
            place,
            asked_at: now,
            running_at: None,
            joined_at: None,
            stage: CloudStage::Asked,
            power: None,
            member: None,
            machine_id: None,
            problem: None,
            busy: None,
            setup: Some(CloudSetup { script: Some(offered.script), engine_build: Some(offered.engine_build), ..setup::waiting() }),
            existing: false,
            way: None,
        };
        let user_data = userdata::build(&userdata::Given {
            name: &name,
            base: &base,
            keys: &keys,
            min: SETUP_MIN,
            pins: Some(&offered.pins),
            fingerprint: &fingerprint,
            relay: &relay,
            code: &code,
        });
        // The record first: a lost answer must never leave a billed machine nobody knows about.
        {
            let mut c = self.cloud.lock();
            c.recs.push(Rec {
                server: server.clone(),
                provider_id: None,
                code_hash: Some(hash_hex(&code)),
                code_until: Some(now + CODE_LIFE_MS),
                answer_lost: false,
                report_hash: Some(setup::report_hash(&code)),
            });
            self.cloud_save(&c);
        }
        self.cloud_emit();
        let e = self.clone();
        let (id, size_id, place_id) = (server.id.clone(), server.size.id.clone(), server.place.id.clone());

        tokio::spawn(async move {
            let made = match api.firewall().await {
                Err(words) => Err((words, false)),
                Ok(fw) => match api.create(&name, &size_id, &place_id, &user_data, fw.as_deref()).await {
                    Ok(m) => Ok(m),
                    Err(Fail::Unreachable(_)) => Err((String::new(), true)),
                    Err(f) => Err((f.words(api.provider), false)),
                },
            };
            match made {
                Ok(m) => {
                    e.cloud_change(&id, |r| {
                        r.provider_id = Some(m.id.clone());
                        r.server.stage = if m.running { CloudStage::SettingUp } else { CloudStage::Making };
                        if m.running {
                            r.server.running_at = Some(e.clock.now());
                                            setup::begin(r.server.setup.get_or_insert_with(setup::waiting), e.clock.now());
                        }
                        r.server.power = m.power;
                    });
                }
                Err((_, true)) => {
                    e.cloud_change(&id, |r| r.answer_lost = true);
                }
                Err((words, false)) => {
                    e.cloud_change(&id, |r| {
                        r.server.stage = CloudStage::Failed;
                        r.server.problem = Some(format!("Nothing was made. {words}"));
                        r.code_hash = None;
                    });
                    return;
                }
            }
            e.cloud_watch(&id);
        });
        Ok(server)
    }

    /// Follows one machine on its way, once: made, running, joined (or failed, or gone). One task per machine.
    fn cloud_watch(self: &Arc<Self>, id: &str) {
        if !self.cloud.lock().watching.insert(id.to_string()) {
            return;
        }
        let e = self.clone();
        let id = id.to_string();
        tokio::spawn(async move {
            e.cloud_watch_inner(&id).await;
            e.cloud.lock().watching.remove(&id);
        });
    }

    async fn cloud_watch_inner(self: &Arc<Self>, id: &str) {
        loop {
            let Some(r) = self.cloud_rec(id) else { return };
            let now = self.clock.now();
            let provider = r.server.provider;
            match r.server.stage {
                CloudStage::Asked => {
                    let Ok(api) = self.cloud_api(provider) else { return };
                    if r.provider_id.is_some() {
                        self.cloud_change(id, |x| x.server.stage = CloudStage::Making);
                        continue;
                    }
                    if !r.answer_lost && now - r.server.asked_at < 30_000 {
                        // The create is still being asked (by the task that made the record).
                        tokio::time::sleep(LOOK_EVERY).await;
                        continue;
                    }
                    match api.named(&r.server.name).await {
                        Ok(Some(m)) => {
                            self.cloud_change(id, |x| {
                                x.provider_id = Some(m.id.clone());
                                x.answer_lost = false;
                                x.server.stage = CloudStage::Making;
                                x.server.power = m.power;
                            });
                            continue;
                        }
                        Ok(None) if now - r.server.asked_at > LOST_MOST_MS => {
                            // The token is still taken (the list was read) and there is no such machine: never made.
                            self.cloud.lock().recs.retain(|x| x.server.id != id);
                            {
                                let c = self.cloud.lock();
                                self.cloud_save(&c);
                            }
                            self.cloud_emit();
                            return;
                        }
                        _ => {}
                    }
                    tokio::time::sleep(LOST_LOOK).await;
                }
                CloudStage::Making => {
                    let Ok(api) = self.cloud_api(provider) else { return };
                    let Some(pid) = r.provider_id.clone() else { return };
                    match api.machine(&pid).await {
                        Ok(Some(m)) if m.running => {
                            self.cloud_change(id, |x| {
                                x.server.stage = CloudStage::SettingUp;
                                x.server.running_at = Some(self.clock.now());
                                x.server.power = m.power;
                                setup::begin(x.server.setup.get_or_insert_with(setup::waiting), self.clock.now());
                            });
                            continue;
                        }
                        Ok(None) => {
                            self.cloud_change(id, |x| {
                                x.server.stage = CloudStage::Gone;
                                x.server.problem = Some(format!("{} no longer has it.", providers::name(provider)));
                                x.code_hash = None;
                            });
                            return;
                        }
                        Ok(Some(m)) => {
                            if m.power != r.server.power {
                                self.cloud_change(id, |x| x.server.power = m.power);
                            }
                        }
                        Err(_) => {}
                    }
                    if now - r.server.asked_at > MAKING_MOST_MS {
                        self.cloud_change(id, |x| {
                            x.server.stage = CloudStage::Failed;
                            x.server.problem = Some(format!(
                                "{} didn't start it in 10 minutes. Delete it, and try again.",
                                providers::name(provider)
                            ));
                            x.code_hash = None;
                        });
                        return;
                    }
                    tokio::time::sleep(LOOK_EVERY).await;
                }
                CloudStage::SettingUp if r.server.existing => {
                    // Her own machine: a pasted command waits as long as its code works; SSH and Run Command half
                    // an hour from when they ran.
                    let until = if r.server.way == Some(CloudWay::Command) {
                        r.code_until.unwrap_or(r.server.asked_at + existing::CODE_DAY_MS)
                    } else {
                        r.server.asked_at + existing::JOIN_MOST_MS
                    };
                    if until - now <= 0 {
                        self.cloud_change(id, |x| {
                            if x.server.stage == CloudStage::SettingUp {
                                x.server.stage = CloudStage::Failed;
                                x.code_hash = None;
                                x.server.problem = Some(if x.server.way == Some(CloudWay::Command) {
                                    "The command's code ran out before the machine joined. Make a new command.".into()
                                } else {
                                    "It hasn't joined your devices in 30 minutes.".into()
                                });
                            }
                        });
                        return;
                    }
                    let joined = self.cloud.joined.notified();
                    tokio::select! {
                        _ = joined => {}
                        _ = tokio::time::sleep(Duration::from_millis((until - now).clamp(1, 60_000) as u64)) => {}
                    }
                }
                CloudStage::SettingUp => {
                    let started = r.server.running_at.unwrap_or(r.server.asked_at);
                    let mut left = started + SETUP_MOST_MS - now;
                    // Each step by its own limit: the one past it is late, in words, and the card offers Try again.
                    if let Some(due) = self.cloud_step_timing(id, now) {
                        left = left.min(due - now).max(1);
                    }
                    if started + SETUP_MOST_MS - now <= 0 {
                        self.cloud_change(id, |x| {
                            if x.server.stage == CloudStage::SettingUp {
                                x.server.stage = CloudStage::Failed;
                                x.server.problem = Some(
                                    "It hasn't joined your devices in 30 minutes.".into(),
                                );
                            }
                        });
                        return;
                    }
                    let joined = self.cloud.joined.notified();
                    tokio::select! {
                        _ = joined => {}
                        _ = tokio::time::sleep(Duration::from_millis(left as u64)) => {}
                    }
                }
                CloudStage::Joined if not_ready(&r.server) => {
                    // Ready: this computer holds a link with it.
                    let member = r.server.member.clone().unwrap_or_default();
                    let linked = matches!(self.set_linked(&member), Some(crate::set::LinkState::Direct | crate::set::LinkState::Relay));
                    let since = r.server.joined_at.unwrap_or(now);
                    if linked {
                        self.cloud_change(id, |x| {
                            if let Some(s) = x.server.setup.as_mut() {
                                setup::done(s, CloudStepId::Ready, now);
                            }
                            x.server.problem = None;
                        });
                        return;
                    }
                    if now - since >= setup::limit(CloudStepId::Ready) as i64 * 1000 {
                        self.cloud_step_timing(id, now);
                        return;
                    }
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
                _ => return,
            }
        }
    }

    /// Marks a server's step late when it is past its limit (said once, in the record's problem); when the step on its
    /// way is due next, if one is.
    fn cloud_step_timing(&self, id: &str, now: Time) -> Option<Time> {
        // Read before the cloud's lock, never inside it.
        let relay = self.lock().relay_state();
        let away = setup::relay_away(relay.as_ref());
        let seen = self.cloud.relay_seen();
        let (due, changed) = {
            let mut c = self.cloud.lock();
            let r = c.recs.iter_mut().find(|r| r.server.id == id && !r.server.existing)?;
            let provider = providers::name(r.server.provider);
            let since = r.server.running_at.unwrap_or(r.server.asked_at);
            let path = setup::Path { relay: relay.as_ref().map(|x| x.address.as_str()), since, seen: &seen };
            let s = r.server.setup.as_mut()?;
            let (words, due) = setup::timing(s, now, provider, away.as_deref(), &path);
            let changed = words.is_some();
            if let Some(w) = words {
                r.server.problem = Some(w);
            }
            if changed {
                self.cloud_save(&c);
            }
            (due, changed)
        };
        if changed {
            self.cloud_emit();
        }
        due
    }

    /// A report from a machine on its way (`setup.rs`), read by the link listener: `{t: "ok", joined, done}`, or
    /// `{t: "no", why}`. `done` tells the machine to stop reporting.
    pub(crate) fn cloud_report(&self, v: &Value) -> Value {
        let no = |why: &str| serde_json::json!({ "t": "no", "why": why });
        let Some(h) = v.get("key").and_then(Value::as_str).and_then(setup::hash_of_given) else {
            return no("not a report");
        };
        let now = self.clock.now();
        let reply = {
            let mut c = self.cloud.lock();
            if !c.loaded || c.held.is_some() {
                return no("this computer's list of servers isn't ready");
            }
            let found = c.recs.iter_mut().find(|r| {
                r.report_hash.as_deref().is_some_and(|x| crate::util::same_secret(x.as_bytes(), h.as_bytes()))
            });
            let Some(r) = found else { return no("no server of this computer's sets itself up with that key") };
            if r.server.stage == CloudStage::Making {
                // Heard from, so it runs, whatever the provider says yet.
                r.server.stage = CloudStage::SettingUp;
                r.server.running_at = Some(now);
            }
            let start = r.server.running_at.unwrap_or(now);
            let s = r.server.setup.get_or_insert_with(setup::waiting);
            setup::begin(s, start);
            let failure = setup::take(s, v, now);
            let late = setup::current(s).is_some_and(|x| x.state == CloudStepState::Late);
            if r.server.stage == CloudStage::SettingUp {
                if let Some(f) = failure {
                    r.server.stage = CloudStage::Failed;
                    r.server.problem = Some(f);
                    r.code_hash = None;
                } else if !late {
                    r.server.problem = None;
                }
            }
            let joined = r.server.stage == CloudStage::Joined;
            let done = matches!(r.server.stage, CloudStage::Failed | CloudStage::Gone)
                || (joined && !not_ready(&r.server));
            self.cloud_save(&c);
            serde_json::json!({ "t": "ok", "joined": joined, "done": done })
        };
        self.cloud.joined.notify_waiters();
        self.cloud_emit();
        reply
    }

    /// Try again: the machine that didn't finish is deleted at the provider (its bill stops) and a new one of the same
    /// size in the same place is asked for, with a new code.
    async fn cloud_retry(self: &Arc<Self>, id: &str) -> ApiResult<CloudServer> {
        let r = self.cloud_rec(id).ok_or_else(|| ApiError::not_found("No such server here."))?;
        if r.server.existing {
            return Err(ApiError::conflict(format!(
                "Lumen didn't make {}, so it never deletes or remakes it. Set it up again from its row.",
                r.server.name
            )));
        }
        if r.server.member.is_some() || r.server.stage == CloudStage::Joined {
            return Err(ApiError::conflict("It has joined your devices, so there is nothing to try again."));
        }
        if r.server.busy.is_some() {
            return Err(ApiError::conflict("It's still changing from the last press."));
        }
        let again = CloudCreateParams {
            provider: r.server.provider,
            size: r.server.size.id.clone(),
            place: r.server.place.id.clone(),
            name: None,
        };
        self.cloud_delete(CloudDeleteParams { id: Some(id.to_string()), provider: None, provider_id: None }).await?;
        self.cloud_create(again).await.map_err(|e| {
            ApiError::new(e.code, format!("{} was deleted, and a new one couldn't be asked for: {}", r.server.name, e.message))
        })
    }

    async fn cloud_power(self: &Arc<Self>, id: &str, on: bool) -> ApiResult<CloudState> {
        let r = self.cloud_rec(id).ok_or_else(|| ApiError::not_found("No such server here."))?;
        if r.server.busy.is_some() {
            return Err(ApiError::conflict("It's still changing from the last press."));
        }
        let Some(pid) = r.provider_id.clone() else { return Err(ApiError::conflict("It isn't made yet.")) };
        let api = self.cloud_api(r.server.provider)?;
        let want = if on { CloudPower::On } else { CloudPower::Off };
        if r.server.power == Some(want) {
            return Ok(self.cloud_state());
        }
        match api.power(&pid, on).await {
            Ok(()) => {}
            Err(Fail::Refused(409 | 422 | 423, _)) => {
                return Err(ApiError::conflict(format!(
                    "{} is still changing it from the last press.",
                    providers::name(r.server.provider)
                )));
            }
            Err(Fail::Refused(404, _)) => {
                self.cloud_change(id, |x| {
                    x.server.stage = CloudStage::Gone;
                    x.server.problem = Some(format!("{} no longer has it.", providers::name(x.server.provider)));
                });
                return Ok(self.cloud_state());
            }
            Err(f) => return Err(fail_error(&f, r.server.provider)),
        }
        self.cloud_change(id, |x| {
            x.server.busy = Some(if on { CloudBusy::On } else { CloudBusy::Off });
            x.server.power = Some(if on { CloudPower::Starting } else { CloudPower::Stopping });
        });
        let e = self.clone();
        let id = id.to_string();
        tokio::spawn(async move {
            let until = Instant::now() + POWER_MOST;
            let mut last: Option<CloudPower> = None;
            while Instant::now() < until {
                tokio::time::sleep(LOOK_EVERY).await;
                if let Ok(Some(m)) = api.machine(&pid).await {
                    last = m.power;
                    if m.power == Some(want) {
                        break;
                    }
                }
            }
            e.cloud_change(&id, |x| {
                x.server.busy = None;
                x.server.power = last;
                x.server.problem = if last == Some(want) {
                    None
                } else {
                    Some(format!(
                        "Whether it switched {} isn't known. {} says it is {}.",
                        if on { "on" } else { "off" },
                        providers::name(x.server.provider),
                        last.map_or("unknown", |p| p.as_str())
                    ))
                };
            });
        });
        Ok(self.cloud_state())
    }

    async fn cloud_delete(self: &Arc<Self>, p: CloudDeleteParams) -> ApiResult<CloudState> {
        if let (None, Some(provider), Some(pid)) = (&p.id, p.provider, &p.provider_id) {
            // A machine labelled as Lumen's with no record here: only one the provider lists as Lumen's.
            let api = self.cloud_api(provider)?;
            let ours = api.lumen_machines().await.map_err(|f| fail_error(&f, provider))?;
            if !ours.iter().any(|m| m.id == *pid) {
                return Err(ApiError::not_found(format!(
                    "{} has no machine of Lumen's by that id.",
                    providers::name(provider)
                )));
            }
            api.delete(pid).await.map_err(|f| fail_error(&f, provider))?;
            self.cloud.lock().others.retain(|o| !(o.provider == provider && o.provider_id == *pid));
            self.cloud_emit();
            return Ok(self.cloud_state());
        }
        let id = p.id.ok_or_else(|| bad("id, or provider and providerId"))?;
        let r = self.cloud_rec(&id).ok_or_else(|| ApiError::not_found("No such server here."))?;
        if r.server.existing {
            return Err(ApiError::conflict(format!(
                "Lumen didn't make {}, so it never deletes it. Forget takes it off this list; it stays at {}.",
                r.server.name,
                providers::name(r.server.provider)
            )));
        }
        if r.server.busy == Some(CloudBusy::Delete) {
            return Err(ApiError::conflict("It's being deleted."));
        }
        let provider = r.server.provider;
        let api = self.cloud_api(provider)?;
        self.cloud_change(&id, |x| x.server.busy = Some(CloudBusy::Delete));
        // A record whose answer was lost: its machine is found by its name first.
        let pid = match r.provider_id.clone() {
            Some(pid) => Some(pid),
            None => match api.named(&r.server.name).await {
                Ok(m) => m.map(|m| m.id),
                Err(f) => {
                    self.cloud_change(&id, |x| x.server.busy = None);
                    return Err(fail_error(&f, provider));
                }
            },
        };
        if let Some(pid) = pid
            && let Err(f) = api.delete(&pid).await
        {
            self.cloud_change(&id, |x| x.server.busy = None);
            return Err(fail_error(&f, provider));
        }
        // Out of her set too: every computer drops it.
        if let Some(member) = &r.server.member {
            let mut st = self.lock();
            if st.set.view.is_member(member) {
                let _ = self.set_remove(&mut st, member);
            }
        }
        {
            let mut c = self.cloud.lock();
            c.recs.retain(|x| x.server.id != id);
            self.cloud_save(&c);
        }
        self.cloud_emit();
        Ok(self.cloud_state())
    }

    fn cloud_forget(self: &Arc<Self>, id: &str) -> ApiResult<CloudState> {
        let r = self.cloud_rec(id).ok_or_else(|| ApiError::not_found("No such server here."))?;
        // Her own machine: forgetting it touches nothing there (and voids a code that still waits).
        let may = r.server.existing
            || r.server.stage == CloudStage::Gone
            || (r.server.stage == CloudStage::Failed && r.provider_id.is_none() && !r.answer_lost);
        if !may {
            return Err(ApiError::conflict(format!(
                "It may still be at {}, and billed: Delete it instead.",
                providers::name(r.server.provider)
            )));
        }
        {
            let mut c = self.cloud.lock();
            c.recs.retain(|x| x.server.id != id);
            c.looked = None;
            self.cloud_save(&c);
        }
        self.cloud_look_soon();
        self.cloud_emit();
        Ok(self.cloud_state())
    }

    /// `cloud.refresh` (round 22): the Refresh key. Looks at the providers now, unless it did in the last 5 seconds.
    fn cloud_refresh(self: &Arc<Self>) {
        {
            let mut c = self.cloud.lock();
            if c.refreshed.is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
                return;
            }
            c.refreshed = Some(Instant::now());
            c.looked = None;
        }
        self.cloud_look_soon();
    }

    /// Looks at each provider with a token again, in the background, when it last did more than a minute ago: each
    /// machine's power, machines gone, machines labelled as Lumen's with no record here.
    fn cloud_look_soon(self: &Arc<Self>) {
        {
            let mut c = self.cloud.lock();
            if c.looked.is_some_and(|t| t.elapsed() < LOOK_AGAIN) {
                return;
            }
            c.looked = Some(Instant::now());
        }
        if self.cloud_ready() != CloudReady::Yes {
            return;
        }
        let e = self.clone();
        tokio::spawn(async move {
            let mut others = Vec::new();
            for p in PROVIDERS {
                let Ok(api) = e.cloud_api(p) else { continue };
                match api.lumen_machines().await {
                    Ok(list) => {
                        let mut c = e.cloud.lock();
                        c.problems.remove(&p);
                        let known: HashSet<String> = c
                            .recs
                            .iter()
                            .filter(|r| r.server.provider == p)
                            .flat_map(|r| [r.provider_id.clone().unwrap_or_default(), r.server.name.clone()])
                            .collect();
                        for r in c.recs.iter_mut().filter(|r| r.server.provider == p && !r.server.existing) {
                            let Some(pid) = &r.provider_id else { continue };
                            match list.iter().find(|m| m.id == *pid) {
                                Some(m) if r.server.busy.is_none() => r.server.power = m.power,
                                Some(_) => {}
                                // The list was read with the token, so it is still taken: the machine is gone.
                                None if r.server.stage != CloudStage::Asked => {
                                    r.server.stage = CloudStage::Gone;
                                    r.server.problem = Some(format!("{} no longer has it.", providers::name(p)));
                                    r.code_hash = None;
                                }
                                None => {}
                            }
                        }
                        others.extend(list.iter().filter(|m| !known.contains(&m.id) && !known.contains(&m.name)).map(
                            |m| CloudOther {
                                provider: p,
                                provider_id: m.id.clone(),
                                name: m.name.clone(),
                                size: m.size.clone(),
                                place: m.place.clone(),
                                created_at: m.created_at,
                            },
                        ));
                        e.cloud_save(&c);
                    }
                    Err(f) => {
                        let words = match &f {
                            Fail::Token(_) => {
                                format!("{} no longer takes the token. Give a new one.", providers::name(p))
                            }
                            _ => f.words(p),
                        };
                        e.cloud.lock().problems.insert(p, words);
                    }
                }
            }
            // Round 22: every other machine in her accounts, and her own machines Lumen is set up on (their power,
            // or gone). One listing per provider; nothing else runs.
            let mut machines = Vec::new();
            for p in PROVIDERS {
                let Ok(api) = e.cloud_api(p) else { continue };
                match api.everything().await {
                    Ok(found) => {
                        let mut c = e.cloud.lock();
                        for r in c.recs.iter_mut().filter(|r| r.server.provider == p && r.server.existing) {
                            let Some(pid) = &r.provider_id else { continue };
                            match found.iter().find(|f| f.m.id == *pid) {
                                Some(f) if r.server.busy.is_none() => r.server.power = f.m.power,
                                Some(_) => {}
                                None => {
                                    r.server.stage = CloudStage::Gone;
                                    r.server.problem = Some(format!("{} no longer has it.", providers::name(p)));
                                    r.code_hash = None;
                                }
                            }
                        }
                        machines.extend(existing::listed(p, &found, &c.recs));
                        e.cloud_save(&c);
                    }
                    Err(f) => {
                        e.cloud.lock().problems.entry(p).or_insert_with(|| f.words(p));
                    }
                }
            }
            {
                let mut c = e.cloud.lock();
                c.others = others;
                c.machines = machines;
            }
            e.cloud_emit();
        });
    }
}

/// The subscription chosen, and its own directory to ask for tokens in.
fn choose(cred: &mut azure::Cred, id: String, name: String) {
    if let Some((_, t)) = cred.tenants.iter().find(|(s, _)| *s == id) {
        cred.tenant = t.clone();
    }
    cred.subscription = Some(id);
    cred.subscription_name = Some(name);
}

#[cfg(test)]
mod name_tests {
    use super::good_name;

    /// Round 26: the names a server may be given, as every provider takes them.
    #[test]
    fn names_she_may_give() {
        assert!(good_name("lumen-ams-1"));
        assert!(good_name("a"));
        assert!(good_name(&"a".repeat(40)));
        assert!(!good_name(""));
        assert!(!good_name(&"a".repeat(41)));
        assert!(!good_name("1lumen"));
        assert!(!good_name("lumen-"));
        assert!(!good_name("Lumen"));
        assert!(!good_name("lumen ams"));
        assert!(!good_name("lumen_ams"));
    }
}
