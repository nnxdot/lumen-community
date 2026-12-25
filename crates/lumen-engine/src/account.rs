//! The account (`docs/ACCOUNT.md`): the engine signs in to an account service (part of the relay program), lists
//! this computer there as a sealed card when the person turns that on at this computer, and reads the cards of the
//! computers of her set. It never pairs or approves anything: a request for a code is shown to her, and Show a code
//! is the ordinary pairing code (`remote.pair.start`).
//!
//! - **The session token** lives in `account.json` in the data folder (owner-only) and in memory; no method or
//!   event carries it.
//! - **What runs:** signed out, nothing. Signing in, one held request at a time to the service. Signed in, one held
//!   watch (pinged every 4 minutes, opened again with a pause from 1 s to 60 s). No timer otherwise.
//! - **The set:** until `link` lands, this computer is a set of one; [`set_ident`] stands a secret of its own in for
//!   the set's id. When `SET.md`'s `Engine::set_me` is in the tree, that function is the one line to change.

mod profile;
mod teams;
mod lumi;
pub(crate) use lumi::named_destination;

use std::{sync::Arc, time::Duration};

use lumen_proto::*;
use lumen_relay_link::account::{
    AccountError, AccountList, Card, CardRelay, Service, SigninWait, WatchEvent, new_ask_code, new_id, open, seal,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::engine::{ApiError, ApiResult, Engine};

/// How long a sign-in may wait for the person at the provider's page.
const SIGNIN_MOST: Duration = Duration::from_secs(15 * 60);

/// What the engine keeps on disk while signed in (`account.json`, owner-only).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Kept {
    service: String,
    session: String,
    account_id: String,
    login: String,
    provider: String,
    since: Time,
    listed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    live_profile: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lumi: Option<lumi::Link>,
    /// This computer's entry at the service: made at sign-in.
    entry_id: String,
}

/// The account's state in the engine. Locked on its own, never while the state's lock is held.
#[derive(Default)]
pub(crate) struct AccountRt {
    loaded: bool,
    kept: Option<Kept>,
    signing: Option<AccountSigningIn>,
    /// The sign-in's task, the watch's task.
    signing_task: Option<tokio::task::AbortHandle>,
    watch_task: Option<tokio::task::AbortHandle>,
    lumi_task: Option<tokio::task::AbortHandle>,
    // One-shot report reviews are never persisted or restored across sign-ins.
    reports: Vec<lumi::Review>,
    team_reviews: Vec<teams::LocalReview>,
    profile_task: Option<tokio::task::AbortHandle>,
    pub(crate) list: Option<AccountList>,
    refresh_seq: u64,
    /// A watch refresh can start while a manual refresh is awaiting the relay.
    /// Only an already applied reply can supersede that manual refresh.
    refresh_applied: u64,
    asking: Option<(AccountAsking, String)>,
    problem: Option<AccountProblem>,
    /// The sealed card's plain contents as last written, so an unchanged card is not written again.
    written: Option<String>,
    /// JOIN.md: the joins a device of this computer is approving, by id.
    pub(crate) joins: std::collections::HashMap<String, crate::account_join::JoinRt>,
}

fn problem_of(e: &AccountError) -> AccountProblem {
    match e {
        AccountError::Unreachable(_) => AccountProblem::Unreachable,
        AccountError::NotAService(_) => AccountProblem::NotAService,
        AccountError::Refused { code, .. } => match code.as_str() {
            "unauthorized" => AccountProblem::Ended,
            "too-many" => AccountProblem::TooMany,
            "full" => AccountProblem::Full,
            "provider" => AccountProblem::Provider,
            _ => AccountProblem::Refused,
        },
    }
}

fn ended(e: &AccountError) -> bool {
    e.code() == Some("unauthorized")
}

impl Engine {
    fn kept_path(&self) -> std::path::PathBuf {
        self.home.join("account.json")
    }

    /// This computer's member id and its set's id (`SET.md`). Until the set is in this tree, this computer is a set
    /// of one: its machine id, and a secret of its own made the first time (`account-set`, owner-only), which no one
    /// but this computer and the devices that reach it through it ever learn.
    pub(crate) fn set_ident(&self) -> (String, String) {
        // JOIN.md: the set is in the tree: its own member id and id, so every member of it opens the card.
        if let Some(me) = self.set_me() {
            return (me.member_id, me.set_id);
        }
        let path = self.home.join("account-set");
        let secret = match std::fs::read_to_string(&path) {
            Ok(s) if s.trim().len() >= 40 => s.trim().to_string(),
            _ => {
                let mut b = [0u8; 32];
                getrandom::fill(&mut b).expect("the system's random numbers");
                let s = crate::util::b64_encode(&b);
                let _ = write_private(&path, s.as_bytes());
                s
            }
        };
        (self.info.machine_id.clone(), secret)
    }

    /// The last service signed in at, kept after signing out (an address, not a secret), so Sign in finds it again.
    fn last_service(&self) -> Option<String> {
        std::fs::read_to_string(self.home.join("account-service"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    fn save_kept(&self, k: Option<&Kept>) {
        match k {
            Some(k) => {
                let _ = write_private(&self.kept_path(), &serde_json::to_vec_pretty(k).expect("JSON"));
                let _ = write_private(&self.home.join("account-service"), k.service.as_bytes());
            }
            None => {
                let _ = std::fs::remove_file(self.kept_path());
            }
        }
    }

    /// The account's state, for `account_join`.
    pub(crate) fn account_rt_pub(&self) -> std::sync::MutexGuard<'_, AccountRt> {
        self.account_rt()
    }

    fn account_rt(&self) -> std::sync::MutexGuard<'_, AccountRt> {
        let mut rt = self.account.lock().unwrap();
        if !rt.loaded {
            rt.loaded = true;
            rt.kept = std::fs::read(self.kept_path()).ok().and_then(|b| serde_json::from_slice(&b).ok());
        }
        rt
    }

    /// The service the person signed in at, or the relay set in Devices.
    fn service_of(&self, given: Option<&str>) -> ApiResult<(String, Service)> {
        let address = match given.map(str::trim).filter(|s| !s.is_empty()) {
            Some(a) => a.to_string(),
            None => {
                let kept = self.account_rt().kept.as_ref().map(|k| k.service.clone());
                let own = self.lock().remote.relay.own.clone();
                match kept.or_else(|| self.last_service()).or(own).or_else(|| self.lumen_service.clone()) {
                    Some(a) => a,
                    None => {
                        return Err(ApiError::bad(
                            "Lumen's relay isn't set up in this build: give the account service's address",
                        ));
                    }
                }
            }
        };
        let relay = crate::relay::check_relay(&address)?;
        Ok((relay.address(), Service::at_relay(&relay)))
    }

    /// The account as the apps see it.
    pub(crate) fn account_state(&self) -> AccountState {
        let relay = self
            .last_service()
            .or_else(|| self.lock().remote.relay.own.clone())
            .or_else(|| self.lumen_service.clone());
        let (member, set) = self.set_ident();
        let rt = self.account_rt();
        let mut s = AccountState {
            service: rt.kept.as_ref().map(|k| k.service.clone()).or(relay),
            signed_in: rt.kept.as_ref().map(|k| AccountSignedIn {
                founder: rt.list.as_ref().is_some_and(|l| l.founder && l.account.id == k.account_id && l.account.provider == k.provider),
                business: rt.list.as_ref().is_some_and(|l| l.business && l.account.id == k.account_id && l.account.provider == k.provider),
                login: k.login.clone(),
                provider: k.provider.clone(),
                since: k.since,
            }),
            signing_in: rt.signing.clone(),
            listed: rt.kept.as_ref().is_some_and(|k| k.listed),
            computers: Vec::new(),
            asks: Vec::new(),
            asking: rt.asking.as_ref().map(|(a, _)| a.clone()),
            problem: rt.problem,
            joins: Vec::new(),
            built_in: false,
        };
        s.joins = self.joins_state(&rt);
        // r12-settings: whether the service is the build's own (the app words its problems by it).
        let norm = |a: &str| crate::relay::check_relay(a).map(|r| r.address()).unwrap_or_else(|_| a.trim().to_string());
        s.built_in = match (&s.service, &self.lumen_service) {
            (Some(a), Some(b)) => norm(a) == norm(b),
            _ => false,
        };
        if let (Some(k), Some(list)) = (&rt.kept, &rt.list) {
            for e in &list.entries {
                let mine = e.id == k.entry_id;
                let found = match open(&e.card, &set, &k.account_id, &e.id) {
                    Some(c) => FoundComputer {
                        entry_id: e.id.clone(),
                        at: e.at,
                        locked: false,
                        name: Some(c.name),
                        os: Some(c.os),
                        relay: c.relay.map(|r| FoundRelay { address: r.address, host_id: r.host_id }),
                        is_self: mine || c.member_id == member,
                        joined: true,
                    },
                    None => FoundComputer {
                        entry_id: e.id.clone(),
                        at: e.at,
                        locked: true,
                        name: None,
                        os: None,
                        relay: None,
                        is_self: false,
                        joined: false,
                    },
                };
                s.computers.push(found);
            }
            // This computer first, then by name; locked ones last, newest first.
            s.computers.sort_by(|a, b| {
                (!a.is_self, a.locked, a.name.clone().unwrap_or_default().to_lowercase(), -a.at).cmp(&(
                    !b.is_self,
                    b.locked,
                    b.name.clone().unwrap_or_default().to_lowercase(),
                    -b.at,
                ))
            });
            if k.listed {
                let now = self.clock.now();
                s.asks = list
                    .asks
                    .iter()
                    .filter(|a| a.to == k.entry_id && a.expires_at > now)
                    .filter(|a| rt.asking.as_ref().is_none_or(|(_, id)| *id != a.id))
                    .map(|a| AccountAsk {
                        id: a.id.clone(),
                        kind: if a.kind == "computer" { AskKind::Computer } else { AskKind::Phone },
                        code: a.code.clone(),
                        at: a.at,
                        expires_at: a.expires_at,
                    })
                    .collect();
            }
        }
        s
    }

    pub(crate) fn account_emit(&self) {
        let account = self.account_state();
        self.lock().emit(Event::Account(AccountEvent { account }));
    }

    fn set_problem(&self, p: Option<AccountProblem>) {
        self.account_rt().problem = p;
    }

    /// Forgets the session here: the watch stops, the file goes, Lumen's relay stops being used.
    fn forget_session(self: &Arc<Self>, problem: Option<AccountProblem>) {
        let mut rt = self.account_rt();
        rt.team_reviews.clear();
        rt.kept = None;
        rt.list = None;
        rt.asking = None;
        rt.written = None;
        rt.problem = problem;
        if let Some(t) = rt.lumi_task.take() { t.abort(); }
        if let Some(t) = rt.profile_task.take() { t.abort(); }
        if let Some(t) = rt.watch_task.take() {
            t.abort();
        }
        for (_, j) in rt.joins.drain() {
            j.stop();
        }
        drop(rt);
        self.save_kept(None);
        self.relay_lumen(None);
    }

    /// At the engine's start: a session kept from before is used again (its watch opens, and the card is written).
    pub(crate) fn account_start(self: &Arc<Self>) {
        let kept = self.account_rt().kept.as_ref().map(|k| k.service.clone());
        if let Some(service) = kept {
            // JOIN.md: signed in, Lumen's relay is this computer's (unless she set her own).
            self.relay_lumen(Some(service));
            self.watch_start();
        }
    }

    /// At the engine's end.
    pub(crate) fn account_stop(&self) {
        let mut rt = self.account.lock().unwrap();
        for t in [rt.signing_task.take(), rt.watch_task.take(), rt.profile_task.take(), rt.lumi_task.take()].into_iter().flatten() {
            t.abort();
        }
        for (_, j) in rt.joins.drain() {
            j.stop();
        }
    }

    /// Writes this computer's card when it is listed and its contents changed (its name, its relay).
    pub(crate) fn account_card_changed(self: &Arc<Self>) {
        let me = self.clone();
        tokio::spawn(async move { me.write_card(false).await });
    }

    async fn write_card(self: &Arc<Self>, force: bool) {
        let (name, os, relay) = {
            let st = self.lock();
            let relay = match (&st.remote.relay.address, &st.remote.relay.host_id) {
                (Some(a), Some(h)) => Some(CardRelay { address: a.clone(), host_id: h.clone() }),
                _ => None,
            };
            (st.machine.name.clone(), st.machine.os.as_str().to_string(), relay)
        };
        let (member, set) = self.set_ident();
        let (svc, session, account_id, entry_id, plain) = {
            let rt = self.account_rt();
            let Some(k) = rt.kept.as_ref().filter(|k| k.listed) else { return };
            let plain = serde_json::json!([name, os, relay.as_ref().map(|r| (&r.address, &r.host_id)), set, member])
                .to_string();
            if !force && rt.written.as_deref() == Some(plain.as_str()) {
                return;
            }
            let Ok(r) = crate::relay::check_relay(&k.service) else { return };
            (Service::at_relay(&r), k.session.clone(), k.account_id.clone(), k.entry_id.clone(), plain)
        };
        let card = Card { v: 1, name, os, relay, set_id: set, member_id: member, at: self.clock.now() };
        let sealed = seal(&card, &account_id, &entry_id);
        match svc.put_entry(&session, &entry_id, &sealed).await {
            Ok(_) => {
                let mut rt = self.account_rt();
                rt.written = Some(plain);
                if rt.problem.is_some_and(|p| p != AccountProblem::Ended) {
                    rt.problem = None;
                }
            }
            Err(e) if ended(&e) => self.forget_session(Some(AccountProblem::Ended)),
            Err(e) => self.set_problem(Some(problem_of(&e))),
        }
        self.refresh().await;
    }

    /// Reads the list again. Ends the session here when the service says it has ended.
    pub(crate) async fn refresh(self: &Arc<Self>) {
        let Some((svc, session)) = self.session() else { return };
        let seq = {
            let mut rt = self.account_rt();
            if !rt.kept.as_ref().is_some_and(|k| k.session == session) { return; }
            rt.refresh_seq = rt.refresh_seq.wrapping_add(1);
            rt.refresh_seq
        };
        let answer = svc.list(&session).await;
        let mut rt = self.account_rt();
        if seq <= rt.refresh_applied || !rt.kept.as_ref().is_some_and(|k| k.session == session) {
            return;
        }
        match answer {
            Ok(list) => {
                if !rt.kept.as_ref().is_some_and(|k| k.account_id == list.account.id && k.provider == list.account.provider) {
                    return;
                }
                // A request this computer made that the service no longer holds has been answered or has ended.
                if let Some((_, id)) = &rt.asking
                    && !list.asks.iter().any(|a| a.id == *id)
                {
                    rt.asking = None;
                }
                rt.refresh_applied = seq;
                rt.list = Some(list);
                if rt.problem.is_some_and(|p| {
                    matches!(p, AccountProblem::Unreachable | AccountProblem::NotAService | AccountProblem::TooMany)
                }) {
                    rt.problem = None;
                }
            }
            Err(e) if ended(&e) => {
                drop(rt);
                self.forget_session(Some(AccountProblem::Ended));
                self.account_emit();
                return;
            }
            Err(e) if rt.refresh_seq == seq => {
                rt.refresh_applied = seq;
                rt.problem = Some(problem_of(&e));
            }
            Err(_) => return,
        }
        drop(rt);
        self.account_emit();
    }

    pub(crate) fn session(&self) -> Option<(Service, String)> {
        let rt = self.account_rt();
        let k = rt.kept.as_ref()?;
        let r = crate::relay::check_relay(&k.service).ok()?;
        Some((Service::at_relay(&r), k.session.clone()))
    }

    /// Holds the watch while signed in: reads the list when it says so; ends the session here when it ends.
    fn watch_start(self: &Arc<Self>) {
        let me = self.clone();
        let task = tokio::spawn(async move {
            let mut pause = Duration::from_secs(1);
            // The card first (it may have changed while the engine was off), then the list.
            me.write_card(true).await;
            loop {
                let Some((svc, session)) = me.session() else { return };
                match svc.watch(&session).await {
                    Ok(mut w) => {
                        pause = Duration::from_secs(1);
                        me.refresh().await;
                        loop {
                            match w.next().await {
                                Ok(WatchEvent::Changed(what)) => {
                                    // JOIN.md: the account's yes or no for Lumen's relay changed: a ticket again.
                                    if what == "relay" {
                                        me.relay_ticket_ask();
                                    }
                                    me.refresh().await
                                }
                                Ok(WatchEvent::Ended) => {
                                    me.forget_session(Some(AccountProblem::Ended));
                                    me.account_emit();
                                    return;
                                }
                                Err(_) => break,
                            }
                        }
                    }
                    Err(e) if ended(&e) => {
                        me.forget_session(Some(AccountProblem::Ended));
                        me.account_emit();
                        return;
                    }
                    Err(e) => {
                        me.set_problem(Some(problem_of(&e)));
                        me.account_emit();
                    }
                }
                tokio::time::sleep(pause).await;
                pause = (pause * 2).min(Duration::from_secs(60));
            }
        });
        let mut rt = self.account_rt();
        let engine = Arc::downgrade(self);
        let updater = tokio::spawn(async move {
            let mut last = Value::Null;
            loop {
                tokio::time::sleep(Duration::from_secs(60)).await;
                let Some(engine) = engine.upgrade() else { return };
                engine.refresh_profile(&mut last).await;
            }
        });
        self.listen_lumi(&mut rt);
        if let Some(old) = rt.profile_task.replace(updater.abort_handle()) { old.abort(); }
        if let Some(old) = rt.watch_task.replace(task.abort_handle()) {
            old.abort();
        }
    }

    // ---------------------------------------------------------------------------------------------------------
    // Methods

    /// `account.*` (ACCOUNT.md, "In the engine"). Those in `ACCOUNT_LOCAL_ONLY` are the computer's own.
    pub(crate) async fn account_call(self: &Arc<Self>, device: bool, method: &str, p: Value) -> ApiResult<Value> {
        let state = |me: &Arc<Self>| serde_json::to_value(me.account_state()).expect("JSON");
        if device && ACCOUNT_LOCAL_ONLY.contains(&method) {
            return Err(ApiError::new(ErrorCode::Unauthorized, "only the computer itself may do that"));
        }
        match method {
            AccountGet::NAME => Ok(state(self)),
            AccountSignin::NAME => {
                let p: AccountSigninParams = from(p)?;
                self.signin(p.service.as_deref()).await?;
                Ok(state(self))
            }
            AccountSigninCancel::NAME => {
                let mut rt = self.account_rt();
                rt.signing = None;
                if let Some(t) = rt.signing_task.take() {
                    t.abort();
                }
                drop(rt);
                self.account_emit();
                Ok(state(self))
            }
            AccountSignout::NAME => {
                let p: AccountSignoutParams = from(p)?;
                self.signout(p.everywhere.unwrap_or(false), false).await;
                Ok(state(self))
            }
            AccountDelete::NAME => {
                let _: Empty = from(p)?;
                self.signout(true, true).await;
                Ok(state(self))
            }
            AccountListSet::NAME => {
                let p: AccountListParams = from(p)?;
                self.list_set(p.listed).await?;
                Ok(state(self))
            }
            AccountProfile::NAME if !device => self.profile_call(from(p)?).await,
            AccountProfile::NAME => Err(ApiError::new(ErrorCode::Unauthorized, "Join this set to manage profiles.")),
            AccountBusiness::NAME => {
                let mut p: BusinessParams = from(p)?;
                let teams = p.command["op"] == "teams";
                let personal = teams && p.command["managed"] == false;
                if teams && matches!(p.command["action"].as_str(),Some("finish"|"ready")) {
                    return Err(ApiError::bad("Only a matching run can publish a reply."));
                }
                let denied = || ApiError::new(ErrorCode::Unauthorized, "Business access unavailable");
                let (svc, session) = {
                    let rt = self.account_rt();
                    let k = rt.kept.as_ref().ok_or_else(denied)?;
                    let relay = crate::relay::check_relay(&k.service)?;
                    let built_in = self.lumen_service.as_deref().ok_or_else(denied)?;
                    if k.since != p.since || k.provider != "github"
                        || relay.address() != crate::relay::check_relay(built_in)?.address()
                        || !personal && !rt.list.as_ref().is_some_and(|l| l.business && l.account.id == k.account_id
                            && l.account.provider == k.provider)
                    {
                        return Err(denied());
                    }
                    (Service::at_relay(&relay), k.session.clone())
                };
                let prepared=if teams{self.team_local(&svc,&session,&mut p.command).await?}else{None};
                if !self.account_rt().kept.as_ref().is_some_and(|k|k.session==session){return Err(denied())}
                if teams && p.command["action"]!="run" && let Some(local)=prepared.as_ref(){return Ok(local.clone())}
                let run = if teams && p.command["action"] == "run" {
                    Some(self.prepare_team_run(&mut p.command,prepared)?)
                } else { None };
                let review = if teams && matches!(p.command["action"].as_str(), Some("publish"|"discard")) {
                    Some(self.bind_team_review(&mut p.command, &session)?)
                } else { None };
                let reading = teams && p.command["action"] == "read";
                let answer = svc.business(&session, p.command).await;
                if !self.account_rt().kept.as_ref().is_some_and(|k| k.session == session) {
                    return Err(denied());
                }
                match answer {
                    Ok(value) if run.is_some() => self.start_team_run(svc, session, run.unwrap(), value).await,
                    Ok(mut value) => {
                        if let Some(key) = review {
                            self.account_rt().team_reviews.retain(|r|r.key!=key);
                        }
                        if reading { self.attach_team_session(&mut value); self.attach_team_review(&mut value,&session); }
                        Ok(value)
                    },
                    Err(AccountError::Refused { status: 409, message, .. }) =>
                        Err(ApiError::new(ErrorCode::Conflict, message)),
                    Err(AccountError::Refused { status: 400, message, .. }) => Err(ApiError::bad(message)),
                    Err(AccountError::Refused { status: 401 | 403, .. }) => {
                        self.refresh().await;
                        Err(denied())
                    }
                    Err(_) => Err(ApiError::new(ErrorCode::Unavailable, "Could not reach Business")),
                }
            }
            AccountRefresh::NAME => {
                let _: Empty = from(p)?;
                self.refresh().await;
                Ok(state(self))
            }
            AccountAskFor::NAME => {
                let p: AccountAskParams = from(p)?;
                self.ask(&p.entry_id, if device { "phone" } else { "computer" }).await?;
                Ok(state(self))
            }
            AccountAskCancel::NAME => {
                let _: Empty = from(p)?;
                let asking = self.account_rt().asking.take();
                if let (Some((_, id)), Some((svc, session))) = (asking, self.session()) {
                    let _ = svc.delete_ask(&session, &id).await;
                }
                self.refresh().await;
                Ok(state(self))
            }
            AccountAnswer::NAME => {
                let p: AccountAnswerParams = from(p)?;
                let Some((svc, session)) = self.session() else { return Err(ApiError::bad("not signed in")) };
                let known = self.account_state().asks.iter().any(|a| a.id == p.id);
                if !known {
                    return Err(ApiError::not_found("no such request"));
                }
                // Taken off for every device, then (when she chose to) the ordinary code, shown here to scan.
                let _ = svc.delete_ask(&session, &p.id).await;
                if p.show {
                    self.remote_pair_start()?;
                }
                self.refresh().await;
                Ok(state(self))
            }
            other => Err(ApiError::bad(format!("no method {other}"))),
        }
    }

    async fn signin(self: &Arc<Self>, given: Option<&str>) -> ApiResult<()> {
        let (address, svc) = self.service_of(given)?;
        {
            let mut rt = self.account_rt();
            if let Some(t) = rt.signing_task.take() {
                t.abort();
            }
            rt.signing = None;
        }
        let start = match svc.signin().await {
            Ok(s) => s,
            Err(e) => {
                self.set_problem(Some(problem_of(&e)));
                self.account_emit();
                return Ok(());
            }
        };
        let expires_at = self.clock.now() + (start.expires_in.min(SIGNIN_MOST.as_secs()) * 1000) as i64;
        let signing =
            AccountSigningIn { user_code: start.user_code.clone(), verify_at: start.verify_at.clone(), expires_at };
        let me = self.clone();
        let flow = start.flow.clone();
        let task = tokio::spawn(async move {
            let deadline = tokio::time::Instant::now() + Duration::from_secs(start.expires_in).min(SIGNIN_MOST);
            let outcome = loop {
                if tokio::time::Instant::now() >= deadline {
                    break Err(AccountProblem::Expired);
                }
                match svc.signin_wait(&flow).await {
                    Ok(SigninWait::Waiting) => continue,
                    Ok(SigninWait::Denied) => break Err(AccountProblem::Denied),
                    Ok(SigninWait::Expired) => break Err(AccountProblem::Expired),
                    Ok(SigninWait::Done { session, account }) => break Ok((session, account)),
                    Err(e) if e.code() == Some("not-found") => break Err(AccountProblem::Expired),
                    Err(e) => {
                        // A blip on the way: say so, and wait on.
                        me.set_problem(Some(problem_of(&e)));
                        me.account_emit();
                        tokio::time::sleep(Duration::from_secs(2)).await;
                    }
                }
            };
            let signed = {
                let mut rt = me.account_rt();
                rt.signing = None;
                rt.signing_task = None;
                match outcome {
                    Ok((session, account)) => {
                        let k = Kept {
                            service: address,
                            session,
                            account_id: account.id,
                            login: account.login.unwrap_or_default(),
                            provider: account.provider,
                            since: me.clock.now(),
                            listed: false,
                            live_profile: false,
                            lumi: None,
                            entry_id: new_id(),
                        };
                        rt.kept = Some(k.clone());
                        rt.list = None;
                        rt.written = None;
                        rt.problem = None;
                        drop(rt);
                        me.save_kept(Some(&k));
                        // JOIN.md: Lumen's relay comes with the account.
                        me.relay_lumen(Some(k.service.clone()));
                        true
                    }
                    Err(p) => {
                        rt.problem = Some(p);
                        false
                    }
                }
            };
            me.account_emit();
            if signed {
                me.watch_start();
            }
        });
        let mut rt = self.account_rt();
        rt.signing = Some(signing);
        rt.signing_task = Some(task.abort_handle());
        rt.problem = None;
        drop(rt);
        self.account_emit();
        Ok(())
    }

    /// Signs out here (and everywhere, or deletes the account). This computer's card goes first, since nothing will
    /// keep it true once signed out. The session is forgotten here even when the service cannot be reached.
    async fn signout(self: &Arc<Self>, everywhere: bool, delete: bool) {
        if let Some((svc, session)) = self.session() {
            let (listed, entry) = {
                let rt = self.account_rt();
                (rt.kept.as_ref().is_some_and(|k| k.listed), rt.kept.as_ref().map(|k| k.entry_id.clone()))
            };
            if delete {
                let _ = svc.delete_account(&session).await;
            } else {
                if listed && let Some(e) = entry {
                    let _ = svc.delete_entry(&session, &e).await;
                }
                let _ = if everywhere { svc.signout_all(&session).await } else { svc.signout(&session).await };
            }
        }
        {
            let mut rt = self.account_rt();
            rt.signing = None;
            if let Some(t) = rt.signing_task.take() {
                t.abort();
            }
        }
        self.forget_session(None);
        self.account_emit();
    }

    async fn list_set(self: &Arc<Self>, listed: bool) -> ApiResult<()> {
        let (svc, session, entry) = {
            let mut rt = self.account_rt();
            let Some(k) = rt.kept.as_mut() else { return Err(ApiError::bad("not signed in")) };
            k.listed = listed;
            let k = k.clone();
            rt.written = None;
            drop(rt);
            self.save_kept(Some(&k));
            let r = crate::relay::check_relay(&k.service)?;
            (Service::at_relay(&r), k.session, k.entry_id)
        };
        if listed {
            self.write_card(true).await;
        } else {
            match svc.delete_entry(&session, &entry).await {
                Ok(()) => {}
                Err(e) if e.code() == Some("not-found") => {}
                Err(e) if ended(&e) => self.forget_session(Some(AccountProblem::Ended)),
                Err(e) => self.set_problem(Some(problem_of(&e))),
            }
            self.refresh().await;
        }
        Ok(())
    }

    async fn ask(self: &Arc<Self>, entry_id: &str, kind: &str) -> ApiResult<()> {
        let Some((svc, session)) = self.session() else { return Err(ApiError::bad("not signed in")) };
        let locked = self.account_state().computers.iter().any(|c| c.entry_id == entry_id && c.locked);
        if !locked {
            return Err(ApiError::not_found(
                "no computer to ask for a code: it is not listed, or this one has joined it",
            ));
        }
        let code = new_ask_code();
        match svc.ask(&session, entry_id, kind, &code).await {
            Ok(made) => {
                let mut rt = self.account_rt();
                if let Some((_, old)) = rt.asking.take() {
                    let (svc, session) = (svc.clone(), session.clone());
                    tokio::spawn(async move { svc.delete_ask(&session, &old).await });
                }
                rt.asking = Some((
                    AccountAsking { entry_id: entry_id.to_string(), code, expires_at: made.expires_at },
                    made.id,
                ));
                rt.problem = None;
            }
            Err(e) if ended(&e) => self.forget_session(Some(AccountProblem::Ended)),
            Err(e) => self.set_problem(Some(problem_of(&e))),
        }
        self.refresh().await;
        Ok(())
    }
}

fn from<T: serde::de::DeserializeOwned>(p: Value) -> ApiResult<T> {
    let p = if p.is_null() { Value::Object(Default::default()) } else { p };
    serde_json::from_value(p).map_err(|e| ApiError::bad(e.to_string()))
}

/// Writes a file readable by this user only, then moves it into place.
fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    {
        let mut f = crate::util::create_private(&tmp)?;
        std::io::Write::write_all(&mut f, bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}
