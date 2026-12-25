//! A new phone joining her devices by one approval (`docs/JOIN.md`, "In the engine"). The engine is the approving
//! side for this computer and for the member devices that reach it: it answers a request when she starts approving
//! here, opens what the phone reveals, checks the six digits she types, has the add signed by the device she approves
//! on (its own key through its shell, or this computer's), applies it to the set, and seals the result to the phone.
//! The account only carries: it never approves (`ACCOUNT.md`).
//!
//! What runs: nothing until she presses Approve…; then one held `wait` at the service until the phone reveals, the
//! join ends, or its ten minutes are up.

use std::sync::Arc;

use lumen_proto::*;
use lumen_relay_link::account::{
    AccountError, JoinSeen,
    join::{Approver, JoinInfo, Joined, RESULT_MAX},
};
use serde_json::{Value, json};

use crate::{
    account::AccountRt,
    engine::{ApiError, ApiResult, Engine},
    set::list,
};

/// A join a device of this computer is approving.
pub(crate) struct JoinRt {
    state: AccountJoinState,
    at: Time,
    expires_at: Time,
    approver: Option<Approver>,
    joined: Option<Joined>,
    info: Option<JoinInfo>,
    /// `signing`: the add a member device signs, and that device.
    pending: Option<(Statement, Id)>,
    confirm: Option<String>,
    why: Option<AccountJoinWhy>,
    task: Option<tokio::task::AbortHandle>,
}

impl JoinRt {
    pub(crate) fn stop(self) {
        if let Some(t) = self.task {
            t.abort();
        }
    }

    fn view(&self, id: &str) -> AccountJoin {
        AccountJoin {
            id: id.to_string(),
            at: self.at,
            expires_at: self.expires_at,
            state: self.state,
            name: self.info.as_ref().map(|i| i.name.clone()),
            os: self.info.as_ref().map(|i| if i.os == "ios" { DeviceOs::Ios } else { DeviceOs::Android }),
            confirm: self.confirm.clone(),
            sign: self.pending.as_ref().map(|(s, _)| s.clone()),
            why: self.why,
        }
    }
}

fn refused(m: &str) -> ApiError {
    ApiError::new(ErrorCode::Unauthorized, m)
}

impl Engine {
    /// The joins as `AccountState` shows them: the ones a device here approves, then the requests no device has
    /// answered yet, and those another device is answering. A join this computer asked never shows (it asks none).
    pub(crate) fn joins_state(&self, rt: &AccountRt) -> Vec<AccountJoin> {
        let now = self.clock.now();
        let mut out: Vec<AccountJoin> = Vec::new();
        if let Some(list) = rt.list.as_ref() {
            for j in list.joins.iter().filter(|j| !j.asked && j.expires_at > now) {
                if let Some(l) = rt.joins.get(&j.id) {
                    out.push(l.view(&j.id));
                    continue;
                }
                let state = match j.state.as_str() {
                    "asked" => AccountJoinState::Asks,
                    // Answered by this computer and put away here: nothing more to show.
                    "answered" | "revealed" if j.answered => continue,
                    "answered" | "revealed" => AccountJoinState::Elsewhere,
                    _ => continue,
                };
                out.push(AccountJoin {
                    id: j.id.clone(),
                    at: j.at,
                    expires_at: j.expires_at,
                    state,
                    name: None,
                    os: None,
                    confirm: None,
                    sign: None,
                    why: None,
                });
            }
        }
        for (id, l) in &rt.joins {
            if l.expires_at > now && !out.iter().any(|j| j.id == *id) {
                out.push(l.view(id));
            }
        }
        out.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
        out
    }

    fn join_set(&self, id: &str, f: impl FnOnce(&mut JoinRt)) {
        if let Some(j) = self.account_rt_pub().joins.get_mut(id) {
            f(j);
        }
    }

    fn join_ended(&self, id: &str, why: AccountJoinWhy) {
        self.join_set(id, |j| {
            j.state = AccountJoinState::Ended;
            j.why = Some(why);
            j.approver = None;
            j.joined = None;
            j.pending = None;
            j.confirm = None;
            if let Some(t) = j.task.take() {
                t.abort();
            }
        });
    }

    /// Ends the join at the service and here.
    async fn join_end_both(self: &Arc<Self>, id: &str, why: AccountJoinWhy) {
        if let Some((svc, session)) = self.session() {
            let _ = svc.join_end(&session, id, why == AccountJoinWhy::Refused).await;
        }
        self.join_ended(id, why);
    }

    /// `account.join.*` (JOIN.md). `full`: the caller is this computer's own app or a member device of the set;
    /// `device`: the member device calling, when it is one.
    pub(crate) async fn account_join_call(
        self: &Arc<Self>,
        full: bool,
        device: Option<&str>,
        method: &str,
        p: Value,
    ) -> ApiResult<Value> {
        if !full {
            return Err(refused("only a device or computer of her set approves a new phone"));
        }
        let state = |me: &Arc<Self>| serde_json::to_value(me.account_state()).expect("JSON");
        match method {
            AccountJoinStart::NAME => {
                let p: IdParams = from(p)?;
                self.join_start(&p.id).await?;
            }
            AccountJoinApprove::NAME => {
                let p: AccountJoinApproveParams = from(p)?;
                self.join_approve(&p.id, &p.digits, device).await?;
            }
            AccountJoinSigned::NAME => {
                let p: AccountJoinSignedParams = from(p)?;
                self.join_signed(&p.id, &p.sig, p.pqsig.as_deref(), device).await?;
            }
            AccountJoinRefuse::NAME => {
                let p: IdParams = from(p)?;
                let local = self.account_rt_pub().joins.remove(&p.id);
                if let Some(j) = local {
                    j.stop();
                }
                if let Some((svc, session)) = self.session() {
                    let _ = svc.join_end(&session, &p.id, true).await;
                }
                self.refresh().await;
            }
            AccountJoinDismiss::NAME => {
                let p: IdParams = from(p)?;
                let local = self.account_rt_pub().joins.remove(&p.id);
                if let Some(j) = local {
                    j.stop();
                }
                self.account_emit();
            }
            other => return Err(ApiError::bad(format!("no method {other}"))),
        }
        Ok(state(self))
    }

    fn seen(&self, id: &str) -> Option<JoinSeen> {
        let rt = self.account_rt_pub();
        rt.list.as_ref()?.joins.iter().find(|j| j.id == id).cloned()
    }

    /// Approve…: answers the request, then waits for the phone's reveal.
    async fn join_start(self: &Arc<Self>, id: &str) -> ApiResult<()> {
        let Some((svc, session)) = self.session() else { return Err(ApiError::bad("not signed in")) };
        if self.account_rt_pub().joins.contains_key(id) {
            return Ok(());
        }
        let Some(seen) = self.seen(id).filter(|j| j.state == "asked" && !j.asked) else {
            return Err(ApiError::conflict("that request has been answered, or has ended"));
        };
        let approver = Approver::new();
        let answer = approver.answer();
        self.account_rt_pub().joins.insert(
            id.to_string(),
            JoinRt {
                state: AccountJoinState::Waiting,
                at: seen.at,
                expires_at: seen.expires_at,
                approver: Some(approver),
                joined: None,
                info: None,
                pending: None,
                confirm: None,
                why: None,
                task: None,
            },
        );
        match svc.join_answer(&session, id, &answer).await {
            Ok(()) => {}
            Err(e) => {
                if let Some(j) = self.account_rt_pub().joins.remove(id) {
                    j.stop();
                }
                self.refresh().await;
                return Err(match e {
                    AccountError::Refused { status: 409, .. } => {
                        ApiError::conflict("another device of yours is answering this request")
                    }
                    other => ApiError::new(ErrorCode::Unavailable, other.to_string()),
                });
            }
        }
        let me = self.clone();
        let jid = id.to_string();
        let task = tokio::spawn(async move { me.join_wait_reveal(&jid).await });
        self.join_set(id, |j| j.task = Some(task.abort_handle()));
        self.account_emit();
        Ok(())
    }

    async fn join_wait_reveal(self: &Arc<Self>, id: &str) {
        loop {
            let Some((svc, session)) = self.session() else { return };
            match svc.join_wait(&session, id, "answered").await {
                Ok(r) if r.state == "answered" => continue,
                Ok(r) if r.state == "revealed" => {
                    let Some(reveal) = r.reveal else {
                        self.join_end_both(id, AccountJoinWhy::Mismatch).await;
                        break;
                    };
                    let approver = self.account_rt_pub().joins.get_mut(id).and_then(|j| j.approver.take());
                    let Some(approver) = approver else { break };
                    match approver.take(id, &r.commit, &reveal) {
                        Some((joined, info)) => self.join_set(id, |j| {
                            j.state = AccountJoinState::Typing;
                            j.joined = Some(joined);
                            j.info = Some(info);
                            j.task = None;
                        }),
                        // What the phone revealed does not match what it committed to, or is not a phone's info:
                        // something between changed it. Ended for both.
                        None => self.join_end_both(id, AccountJoinWhy::Mismatch).await,
                    }
                    break;
                }
                Ok(r) => {
                    let why = if r.why.as_deref() == Some("refused") {
                        AccountJoinWhy::Refused
                    } else {
                        AccountJoinWhy::Ended
                    };
                    self.join_ended(id, why);
                    break;
                }
                Err(e) if e.code() == Some("not-found") => {
                    self.join_ended(id, AccountJoinWhy::Expired);
                    break;
                }
                Err(_) => tokio::time::sleep(std::time::Duration::from_secs(2)).await,
            }
        }
        self.account_emit();
    }

    /// She typed the six digits: checked (one try); then the add is made and signed by the device she is on.
    async fn join_approve(self: &Arc<Self>, id: &str, digits: &str, device: Option<&str>) -> ApiResult<()> {
        let typed: String = digits.chars().filter(|c| !c.is_whitespace()).collect();
        let (right, info) = {
            let rt = self.account_rt_pub();
            let Some(j) = rt.joins.get(id).filter(|j| j.state == AccountJoinState::Typing) else {
                return Err(ApiError::conflict("that request is not waiting for its digits"));
            };
            let joined = j.joined.as_ref().expect("typing has a key");
            (joined.digits() == typed, j.info.clone().expect("typing has an info"))
        };
        if !right {
            // One try: wrong digits end the join for both sides.
            self.join_end_both(id, AccountJoinWhy::Digits).await;
            self.account_emit();
            return Ok(());
        }
        let made = {
            let st = self.lock();
            if !st.set.loaded {
                return Err(ApiError::new(ErrorCode::Unavailable, "this computer's set is held"));
            }
            if st.set.view.by_token_hash(&info.token_hash).is_some() {
                None
            } else {
                // Signed by the device she approves on: a member device with a key signs it itself.
                let signer = device
                    .filter(|d| st.set.view.member(d).is_some_and(|m| m.key.is_some()))
                    .map(str::to_string);
                let member = Member {
                    id: crate::util::new_id("s"),
                    kind: MemberKind::Device,
                    name: info.name.trim().to_string(),
                    os: Some(if info.os == "ios" { DeviceOs::Ios } else { DeviceOs::Android }),
                    key: Some(info.key.clone()),
                    token_hash: Some(info.token_hash.clone()),
                    machine: None,
                    pq: None,
                };
                Some(match signer {
                    Some(d) => {
                        let s = Statement {
                            v: 1,
                            set: st.set.view.set_id.clone(),
                            kind: StatementKind::Add,
                            member,
                            by: d.clone(),
                            at: self.clock.now(),
                            keep: vec![],
                            sig: String::new(),
                            pqsig: String::new(),
                        };
                        Err((s, d))
                    }
                    None => Ok(self.set_statement(&st, StatementKind::Add, member, vec![])),
                })
            }
        };
        match made {
            None => {
                self.join_end_both(id, AccountJoinWhy::Mismatch).await;
                self.account_emit();
            }
            Some(Ok(s)) => self.join_finish(id, s).await,
            Some(Err(pending)) => {
                self.join_set(id, |j| {
                    j.state = AccountJoinState::Signing;
                    j.pending = Some(pending);
                });
                self.account_emit();
            }
        }
        Ok(())
    }

    /// The member device's own signature over the add it was given.
    ///
    /// R20-PQ-IDS: with its ML-DSA signature too (`pqsig`), which the list needs when the device has a `pqkey`.
    async fn join_signed(
        self: &Arc<Self>,
        id: &str,
        sig: &str,
        pqsig: Option<&str>,
        device: Option<&str>,
    ) -> ApiResult<()> {
        let pending = {
            let rt = self.account_rt_pub();
            let Some(j) = rt.joins.get(id).filter(|j| j.state == AccountJoinState::Signing) else {
                return Err(ApiError::conflict("that request is not waiting for a signature"));
            };
            j.pending.clone().expect("signing has a statement")
        };
        let (mut s, signer) = pending;
        if device != Some(signer.as_str()) {
            return Err(refused("only the device that approved signs its approval"));
        }
        let key = self.lock().set.view.member(&signer).and_then(|m| m.key.clone());
        s.sig = sig.to_string();
        let good = key.is_some_and(|k| list::verify(&k, &lumen_proto::statement_signed_bytes(&s), sig));
        if !good {
            return Err(ApiError::bad("that is not this device's signature over its approval"));
        }
        s.pqsig = pqsig.unwrap_or_default().to_string();
        if let crate::set::list::PqOf::Key(k) = self.lock().set.view.pq_of(&signer)
            && !lumen_client::pq::verify_b64(
                &k,
                lumen_client::pq::CTX_STATEMENT,
                &lumen_proto::statement_signed_bytes(&s),
                &s.pqsig,
            )
        {
            return Err(ApiError::bad("this device has a post-quantum key: its approval needs that signature too"));
        }
        self.join_finish(id, s).await;
        Ok(())
    }

    /// The add is applied to the set (and carried to its computers); the result is sealed to the phone; the four
    /// digits are shown. A result that can't be sent takes the add back.
    async fn join_finish(self: &Arc<Self>, id: &str, add: Statement) {
        let member_id = add.member.id.clone();
        let result = {
            let mut st = self.lock();
            if !self.set_merge(&mut st, vec![add.clone()], None) || !st.set.is_member(&member_id) {
                None
            } else {
                // The phone reaches this computer: the remote listener is on while a member device may connect.
                if !st.remote.enabled
                    && let Err(e) = self.remote_on(&mut st)
                {
                    eprintln!("lumen-engine: {}", e.message);
                }
                let reach = crate::set::link::my_reach(self, &st);
                let me = st.set.my_member().cloned();
                let approver = st.set.view.member(&add.by).map(|m| m.name.clone()).unwrap_or_default();
                // R20-PQ-IDS: the phone gets the add without its 3,309-byte `pqsig` (outside the signed bytes and the
                // id, so its checks and the four digits are the same): the sealed result must fit the service's cap.
                let mut for_phone = add.clone();
                for_phone.pqsig.clear();
                Some(json!({
                    "v": 1,
                    "setId": st.set.view.set_id,
                    "add": for_phone,
                    "via": {
                        "memberId": st.set.me,
                        "machine": self.info.machine_id,
                        "name": me.as_ref().map(|m| m.name.clone()).unwrap_or_default(),
                        "os": me.as_ref().and_then(|m| m.os),
                        "addresses": reach.addresses,
                        "fingerprint": reach.fingerprint,
                        "relay": reach.relay,
                    },
                    "approver": { "id": add.by, "name": approver },
                }))
            }
        };
        let Some(mut result) = result else {
            self.join_end_both(id, AccountJoinWhy::Mismatch).await;
            self.account_emit();
            return;
        };
        let sealed = {
            let rt = self.account_rt_pub();
            let Some(joined) = rt.joins.get(id).and_then(|j| j.joined.as_ref()) else { return };
            let mut sealed = joined.seal_result(result.to_string().as_bytes());
            // A long list of addresses is cut until it fits.
            while sealed.len() > RESULT_MAX
                && result["via"]["addresses"].as_array().is_some_and(|a| !a.is_empty())
            {
                result["via"]["addresses"].as_array_mut().expect("an array").pop();
                sealed = joined.seal_result(result.to_string().as_bytes());
            }
            (sealed, joined.confirm(&list::statement_id(&add)))
        };
        let sent = match self.session() {
            Some((svc, session)) => svc.join_result(&session, id, &sealed.0).await.is_ok(),
            None => false,
        };
        if !sent {
            // The phone never hears it: the member made for it goes again, everywhere.
            let mut st = self.lock();
            let _ = self.set_remove(&mut st, &member_id);
            drop(st);
            self.join_ended(id, AccountJoinWhy::Ended);
            self.account_emit();
            return;
        }
        self.join_set(id, |j| {
            j.state = AccountJoinState::Confirm;
            j.confirm = Some(sealed.1);
            j.pending = None;
        });
        self.account_emit();
    }
}

fn from<T: serde::de::DeserializeOwned>(p: Value) -> ApiResult<T> {
    let p = if p.is_null() { Value::Object(Default::default()) } else { p };
    serde_json::from_value(p).map_err(|e| ApiError::bad(e.to_string()))
}
