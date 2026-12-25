//! The list (SET.md, "The list and its changes"): signed statements, and the members worked out from them, the same
//! way on every computer whatever order the statements came in.
//!
//! R20-PQ-IDS (CRYPTO.md, "Identities"): a member may have an ML-DSA-65 key too, given by its own `pqkey` statement
//! (signed with its Ed25519 key and with the new key itself). From then on each of its statements needs both
//! signatures, except those its `pqkey` lists in `keep` (the ones it signed before, on Ed25519 alone). The list is
//! worked out in two passes: the first as before round 20 (Ed25519 only), which says each member's Ed25519 key and
//! which `pqkey` statements stand; the second with those post-quantum keys required. A member with two different
//! `pqkey` keys (only someone holding its Ed25519 key can make the second) has nothing new accepted from then on.

use std::collections::{BTreeMap, HashMap, HashSet};

use lumen_client::pq::{self, PqKey};
use lumen_proto::{link::b64url_decode, link::b64url_encode, *};
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};

/// What a statement's signature is over, first.
pub const STATEMENT_CONTEXT: &[u8] = b"lumen-set-statement-v1\n";
/// The most statements a list keeps, and the most members it has.
pub const MAX_STATEMENTS: usize = 2000;
pub const MAX_MEMBERS: usize = 200;

/// The bytes a statement's signature is over.
pub fn signed_bytes(s: &Statement) -> Vec<u8> {
    // The one form, shared with a phone's shell (JOIN.md); STATEMENT_CONTEXT is its first line.
    lumen_proto::statement_signed_bytes(s)
}

/// A statement's id: the SHA-256 of its signed bytes, base64url.
pub fn statement_id(s: &Statement) -> String {
    b64url_encode(&crate::remote::sha256(&signed_bytes(s)))
}

/// Whether `sig` (base64url) is `key`'s (base64url) over `msg`.
pub fn verify(key: &str, msg: &[u8], sig: &str) -> bool {
    let (Some(k), Some(s)) = (b64url_decode(key), b64url_decode(sig)) else { return false };
    k.len() == 32 && s.len() == 64 && UnparsedPublicKey::new(&ED25519, &k).verify(msg, &s).is_ok()
}

/// Signs a statement with `pair`, filling its `sig`.
pub fn sign(pair: &Ed25519KeyPair, mut s: Statement) -> Statement {
    s.sig.clear();
    s.pqsig.clear();
    s.sig = b64url_encode(pair.sign(&signed_bytes(&s)).as_ref());
    s
}

/// Signs a statement with both keys (R20-PQ-IDS): `sig` by Ed25519 and `pqsig` by ML-DSA-65, over the same bytes.
pub fn sign_both(pair: &Ed25519KeyPair, pq: Option<&PqKey>, s: Statement) -> Statement {
    let mut s = sign(pair, s);
    if let Some(k) = pq {
        s.pqsig = k.sign_b64(pq::CTX_STATEMENT, &signed_bytes(&s));
    }
    s
}

/// How a member stands for post-quantum keys, as the list says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PqOf {
    /// No `pqkey` statement: Ed25519 alone, as before round 20.
    None,
    /// Its ML-DSA-65 public key, base64url.
    Key(String),
    /// Two different keys were given for it: nothing it signs from then on stands, and no hello of it is taken.
    Conflict,
}

/// The post-quantum keys the first pass found: by member, its keys, the statements that stand on Ed25519 alone
/// (every `pqkey` of it lists them; when there are several, only those all of them list), and its `pqkey` statements.
#[derive(Debug, Default)]
struct PqRule {
    keys: Vec<String>,
    keep: Option<HashSet<String>>,
    pqkeys: HashSet<String>,
}

pub fn public_b64(pair: &Ed25519KeyPair) -> String {
    b64url_encode(pair.public_key().as_ref())
}

/// A member in the list as it stands.
#[derive(Debug, Clone, PartialEq)]
pub struct InList {
    pub member: Member,
    pub added_at: Time,
    pub added_by: Id,
    /// Its add statement's id.
    pub add_id: String,
}

/// The list worked out from the statements.
#[derive(Debug, Clone, Default)]
pub struct View {
    pub set_id: String,
    /// In the list now, by id.
    pub members: BTreeMap<Id, InList>,
    /// The ids of the valid statements.
    pub valid: HashSet<String>,
    /// Members that were in the list and were removed.
    pub removed: HashSet<Id>,
    /// R20-PQ-IDS: members whose `pqkey` statements gave two different keys.
    pub pq_conflict: HashSet<Id>,
    /// R20-PQ-IDS: the `pqsig` that checked out, by statement id, when more than one copy of it came.
    pub good_pq: HashMap<String, String>,
}

impl View {
    pub fn is_member(&self, id: &str) -> bool {
        self.members.contains_key(id)
    }
    pub fn member(&self, id: &str) -> Option<&Member> {
        self.members.get(id).map(|m| &m.member)
    }
    /// R20-PQ-IDS: how this member stands for post-quantum keys.
    pub fn pq_of(&self, id: &str) -> PqOf {
        if self.pq_conflict.contains(id) {
            return PqOf::Conflict;
        }
        match self.member(id).and_then(|m| m.pq.clone()) {
            Some(k) => PqOf::Key(k),
            None => PqOf::None,
        }
    }
    pub fn computers(&self) -> impl Iterator<Item = &InList> {
        self.members.values().filter(|m| m.member.kind == MemberKind::Computer)
    }
    /// The computer member with this machine id.
    pub fn by_machine(&self, machine: &str) -> Option<&InList> {
        self.computers().find(|m| m.member.machine.as_deref() == Some(machine))
    }
    /// The device member whose token has this hash (hex).
    pub fn by_token_hash(&self, hash: &str) -> Option<&InList> {
        self.members.values().find(|m| {
            m.member.kind == MemberKind::Device
                && m.member
                    .token_hash
                    .as_deref()
                    .is_some_and(|h| crate::util::same_secret(h.as_bytes(), hash.as_bytes()))
        })
    }
}

struct Eval<'a> {
    set_id: &'a str,
    by_id: HashMap<String, &'a Statement>,
    adds: HashMap<&'a str, Vec<&'a Statement>>,
    removes: HashMap<&'a str, Vec<&'a Statement>>,
    /// `key` statements, by the member they give a key to.
    keys: HashMap<&'a str, Vec<&'a Statement>>,
    memo: HashMap<String, bool>,
    stack: HashSet<String>,
    /// Every distinct `pqsig` that came for each statement id (a copy passed on by an engine before round 20 has
    /// none; one sent by someone else may have a wrong one).
    pqsigs: HashMap<String, Vec<&'a str>>,
    /// The second pass: the post-quantum keys required, by member. `None` in the first.
    pq: Option<&'a HashMap<String, PqRule>>,
    good_pq: HashMap<String, String>,
}

impl<'a> Eval<'a> {
    /// The member's valid add, the earliest.
    fn add_of(&mut self, member: &str) -> Option<&'a Statement> {
        let list = self.adds.get(member)?.clone();
        list.into_iter().find(|s| self.valid(s))
    }

    /// The member's key, from its valid add (or, when the add has none, its first valid `key` statement).
    fn key_of(&mut self, member: &str) -> Option<String> {
        let add = self.add_of(member)?;
        if let Some(k) = add.member.key.clone() {
            return Some(k);
        }
        // JOIN.md: a device that sent its key after it joined (`set.key`) signs with it: its first valid `key`.
        let keys = self.keys.get(member)?.clone();
        keys.into_iter().find(|s| self.valid(s)).and_then(|s| s.member.key.clone())
    }

    fn valid(&mut self, s: &'a Statement) -> bool {
        let id = statement_id(s);
        if let Some(v) = self.memo.get(&id) {
            return *v;
        }
        if !self.stack.insert(id.clone()) {
            return false;
        }
        let v = self.check(s, &id);
        self.stack.remove(&id);
        self.memo.insert(id, v);
        v
    }

    /// A `pqkey` statement's own ML-DSA signature, by the key it gives (proof that its signer holds that key).
    fn pqkey_self(&mut self, s: &'a Statement, id: &str) -> bool {
        let Some(k) = s.member.pq.as_deref() else { return false };
        if s.by != s.member.id || !pq::is_public_b64(k) || s.keep.len() > MAX_STATEMENTS {
            return false;
        }
        self.pq_sig_by(k, s, id)
    }

    /// Whether one of the copies' `pqsig` is `key`'s over the statement; the one that is, is kept.
    fn pq_sig_by(&mut self, key: &str, s: &'a Statement, id: &str) -> bool {
        let bytes = signed_bytes(s);
        let alts = self.pqsigs.get(id).cloned().unwrap_or_default();
        for sig in alts {
            if pq::verify_b64(key, pq::CTX_STATEMENT, &bytes, sig) {
                self.good_pq.insert(id.to_string(), sig.to_string());
                return true;
            }
        }
        false
    }

    /// The second pass's rule: a statement by a member with a post-quantum key carries that key's signature, or is
    /// one its `pqkey` kept.
    fn pq_ok(&mut self, s: &'a Statement, id: &str) -> bool {
        let Some(rules) = self.pq else { return true };
        let Some(rule) = rules.get(s.by.as_str()) else { return true };
        if rule.keys.len() != 1 {
            // Two keys: what it signed before either still stands; nothing after.
            return rule.keep.as_ref().is_some_and(|k| k.contains(id)) && s.kind != StatementKind::PqKey;
        }
        if s.kind == StatementKind::PqKey {
            return rule.pqkeys.contains(id);
        }
        let key = rule.keys[0].clone();
        self.pq_sig_by(&key, s, id) || rule.keep.as_ref().is_some_and(|k| k.contains(id))
    }

    fn check(&mut self, s: &'a Statement, id: &str) -> bool {
        if s.v != 1 {
            return false;
        }
        // The first statement signs itself.
        if id == self.set_id {
            return s.set.is_empty()
                && s.kind == StatementKind::Add
                && s.member.kind == MemberKind::Computer
                && s.by == s.member.id
                && s.member.key.as_deref().is_some_and(|k| verify(k, &signed_bytes(s), &s.sig))
                && self.pq_ok(s, id);
        }
        if s.set != self.set_id || s.member.id.is_empty() || s.member.id.len() > 64 {
            return false;
        }
        // The signer was a member: its own add is valid, and the signature is its key's.
        let Some(key) = self.key_of(&s.by) else { return false };
        if !verify(&key, &signed_bytes(s), &s.sig) {
            return false;
        }
        // R20-PQ-IDS: and, when the signer has a post-quantum key, that key's too.
        if !self.pq_ok(s, id) {
            return false;
        }
        match s.kind {
            // A removal by anyone who was a member stands for good.
            StatementKind::Remove => return true,
            StatementKind::Add => {
                // A key of each kind is given by its own statement only: an add never carries `pq`.
                if s.member.kind == MemberKind::Computer && s.member.key.is_none() || s.member.pq.is_some() {
                    return false;
                }
            }
            StatementKind::Name | StatementKind::Key => {
                if s.member.pq.is_some() {
                    return false;
                }
            }
            StatementKind::PqKey => {
                if !self.pqkey_self(s, id) {
                    return false;
                }
            }
            StatementKind::Unknown => return false,
        }
        // Anything else signed by a member that was removed stands only if every removal of it kept it.
        let removals = self.removes.get(s.by.as_str()).cloned().unwrap_or_default();
        for r in removals {
            if self.valid(r) && !r.keep.iter().any(|k| k == id) {
                return false;
            }
        }
        true
    }
}

/// Works the list out from its statements: the first pass as before round 20, then the second with the post-quantum
/// keys the first found (R20-PQ-IDS).
pub fn evaluate(set_id: &str, statements: &[Statement]) -> View {
    let first = pass(set_id, statements, None);
    let mut rules: HashMap<String, PqRule> = HashMap::new();
    let mut pqkeys: Vec<&Statement> = statements
        .iter()
        .filter(|s| s.kind == StatementKind::PqKey && first.valid.contains(&statement_id(s)))
        .collect();
    pqkeys.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| statement_id(a).cmp(&statement_id(b))));
    for s in pqkeys {
        let (Some(k), id) = (s.member.pq.clone(), statement_id(s)) else { continue };
        let r = rules.entry(s.member.id.clone()).or_default();
        if r.pqkeys.contains(&id) {
            continue;
        }
        if !r.keys.contains(&k) {
            r.keys.push(k);
        }
        let keep: HashSet<String> = s.keep.iter().cloned().collect();
        r.keep = Some(match r.keep.take() {
            None => keep,
            Some(had) => had.intersection(&keep).cloned().collect(),
        });
        r.pqkeys.insert(id);
    }
    if rules.is_empty() {
        return first;
    }
    let mut view = pass(set_id, statements, Some(&rules));
    for (m, r) in &rules {
        if r.keys.len() > 1 {
            view.pq_conflict.insert(m.clone());
        } else if let Some(row) = view.members.get_mut(m) {
            row.member.pq = Some(r.keys[0].clone());
        }
    }
    view
}

fn pass(set_id: &str, statements: &[Statement], pq: Option<&HashMap<String, PqRule>>) -> View {
    let mut ev = Eval {
        set_id,
        by_id: HashMap::new(),
        adds: HashMap::new(),
        removes: HashMap::new(),
        keys: HashMap::new(),
        memo: HashMap::new(),
        stack: HashSet::new(),
        pqsigs: HashMap::new(),
        pq,
        good_pq: HashMap::new(),
    };
    for s in statements {
        let id = statement_id(s);
        if !s.pqsig.is_empty() {
            let alts = ev.pqsigs.entry(id.clone()).or_default();
            if !alts.contains(&s.pqsig.as_str()) && alts.len() < 4 {
                alts.push(s.pqsig.as_str());
            }
        }
        ev.by_id.entry(id).or_insert(s);
    }
    let mut all: Vec<&Statement> = ev.by_id.values().copied().collect();
    // One order everywhere: by the signer's clock, then by id.
    all.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| statement_id(a).cmp(&statement_id(b))));
    for s in &all {
        match s.kind {
            StatementKind::Add => ev.adds.entry(s.member.id.as_str()).or_default().push(s),
            StatementKind::Remove => ev.removes.entry(s.member.id.as_str()).or_default().push(s),
            StatementKind::Key => ev.keys.entry(s.member.id.as_str()).or_default().push(s),
            _ => {}
        }
    }
    let mut view = View { set_id: set_id.to_string(), ..View::default() };
    for s in &all {
        if ev.valid(s) {
            view.valid.insert(statement_id(s));
        }
    }
    let ids: Vec<&str> = ev.adds.keys().copied().collect();
    for m in ids {
        let Some(add) = ev.add_of(m) else { continue };
        let removed = ev.removes.get(m).cloned().unwrap_or_default().into_iter().any(|r| ev.valid(r));
        if removed {
            view.removed.insert(m.to_string());
            continue;
        }
        view.members.insert(
            m.to_string(),
            InList {
                member: add.member.clone(),
                added_at: add.at,
                added_by: add.by.clone(),
                add_id: statement_id(add),
            },
        );
    }
    // Renames: the newest wins; a key: the first, for a member that has none.
    for s in &all {
        if !view.valid.contains(&statement_id(s)) {
            continue;
        }
        let Some(m) = view.members.get_mut(&s.member.id) else { continue };
        match s.kind {
            StatementKind::Name if !s.member.name.trim().is_empty() => m.member.name = s.member.name.clone(),
            StatementKind::Key if m.member.key.is_none() => m.member.key = s.member.key.clone(),
            _ => {}
        }
    }
    view.good_pq = ev.good_pq;
    view
}

/// The statements `signer` signed, by id: what a removal of it keeps.
pub fn signed_by(statements: &[Statement], view: &View, signer: &str) -> Vec<String> {
    let mut v: Vec<String> = statements
        .iter()
        .filter(|s| s.by == signer && s.kind != StatementKind::Remove)
        .map(statement_id)
        .filter(|id| view.valid.contains(id))
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Keeps the valid statements only (and every valid removal), with no two alike. Of copies of one statement, the one
/// kept carries the `pqsig` that checked out (or, where none had to, the first that has one).
pub fn prune(statements: Vec<Statement>, view: &View) -> Vec<Statement> {
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<Statement> = Vec::new();
    for mut s in statements {
        let id = statement_id(&s);
        if !view.valid.contains(&id) {
            continue;
        }
        match at.get(&id) {
            Some(&i) => {
                if out[i].pqsig.is_empty() && !s.pqsig.is_empty() {
                    out[i].pqsig = std::mem::take(&mut s.pqsig);
                }
            }
            None => {
                at.insert(id, out.len());
                out.push(s);
            }
        }
    }
    for s in &mut out {
        if let Some(good) = view.good_pq.get(&statement_id(s)) {
            s.pqsig = good.clone();
        }
    }
    out.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| statement_id(a).cmp(&statement_id(b))));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> Ed25519KeyPair {
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap()
    }

    fn computer(id: &str, k: &Ed25519KeyPair) -> Member {
        Member {
            id: id.into(),
            kind: MemberKind::Computer,
            name: id.into(),
            os: Some(DeviceOs::Linux),
            key: Some(public_b64(k)),
            token_hash: None,
            machine: Some(format!("m{id}")),
            pq: None,
        }
    }

    fn device(id: &str) -> Member {
        Member {
            id: id.into(),
            kind: MemberKind::Device,
            name: id.into(),
            os: Some(DeviceOs::Android),
            key: None,
            token_hash: Some("ab".into()),
            machine: None,
            pq: None,
        }
    }

    fn st(
        set: &str,
        kind: StatementKind,
        member: Member,
        by: &str,
        at: Time,
        keep: Vec<String>,
        k: &Ed25519KeyPair,
    ) -> Statement {
        sign(k, Statement { v: 1, set: set.into(), kind, member, by: by.into(), at, keep, sig: String::new(), pqsig: String::new() })
    }

    /// The same, signed with both keys.
    #[allow(clippy::too_many_arguments)]
    fn st2(
        set: &str,
        kind: StatementKind,
        member: Member,
        by: &str,
        at: Time,
        keep: Vec<String>,
        k: &Ed25519KeyPair,
        q: &PqKey,
    ) -> Statement {
        sign_both(
            k,
            Some(q),
            Statement { v: 1, set: set.into(), kind, member, by: by.into(), at, keep, sig: String::new(), pqsig: String::new() },
        )
    }

    /// `who`'s `pqkey` statement: its key, signed by it with both keys, keeping what it signed before.
    fn pqkey(set: &str, who: &Member, at: Time, keep: Vec<String>, k: &Ed25519KeyPair, q: &PqKey) -> Statement {
        let m = Member {
            id: who.id.clone(),
            kind: who.kind,
            name: String::new(),
            os: None,
            key: None,
            token_hash: None,
            machine: None,
            pq: Some(q.public_b64()),
        };
        st2(set, StatementKind::PqKey, m, &who.id, at, keep, k, q)
    }

    /// What an engine before round 20 keeps of a statement: no `pqsig` (it has no such field).
    fn stripped(s: &Statement) -> Statement {
        let v = serde_json::to_value(s).unwrap();
        let mut c: Statement = serde_json::from_value(v).unwrap();
        c.pqsig.clear();
        c
    }

    #[test]
    fn a_pqkey_and_dual_signed_statements_stand() {
        let (ka, kb) = (key(), key());
        let (qa, _) = PqKey::make();
        let g = st("", StatementKind::Add, computer("a", &ka), "a", 1, vec![], &ka);
        let set = statement_id(&g);
        let pk = pqkey(&set, &computer("a", &ka), 2, vec![set.clone()], &ka, &qa);
        let add_b = st2(&set, StatementKind::Add, computer("b", &kb), "a", 3, vec![], &ka, &qa);
        let add_d = st2(&set, StatementKind::Add, device("d1"), "a", 4, vec![], &ka, &qa);
        let v = evaluate(&set, &[g.clone(), pk.clone(), add_b.clone(), add_d.clone()]);
        assert!(v.valid.contains(&statement_id(&pk)), "the pqkey stands");
        assert!(v.is_member("b") && v.is_member("d1"));
        assert_eq!(v.pq_of("a"), PqOf::Key(qa.public_b64()));
        assert_eq!(v.pq_of("b"), PqOf::None);
        // The first statement, signed before the key on Ed25519 alone, stands because the pqkey kept it.
        assert!(v.is_member("a"));
        // Pruned and read again: the same.
        let kept = prune(vec![g, pk, add_b, add_d], &v);
        assert_eq!(evaluate(&set, &kept).members.len(), 3);
    }

    #[test]
    fn a_statement_without_its_pq_signature_is_dropped_and_a_forged_one_refused() {
        let ka = key();
        let (qa, _) = PqKey::make();
        let (qx, _) = PqKey::make();
        let g = st("", StatementKind::Add, computer("a", &ka), "a", 1, vec![], &ka);
        let set = statement_id(&g);
        let pk = pqkey(&set, &computer("a", &ka), 2, vec![set.clone()], &ka, &qa);
        // Ed25519 alone, after the pqkey: what someone holding only a's Ed25519 key could make.
        let classic = st(&set, StatementKind::Add, device("d1"), "a", 3, vec![], &ka);
        // A pq signature by another key.
        let mut forged = st2(&set, StatementKind::Add, device("d2"), "a", 4, vec![], &ka, &qx);
        let v = evaluate(&set, &[g.clone(), pk.clone(), classic.clone(), forged.clone()]);
        assert!(!v.is_member("d1"), "no pq signature: dropped");
        assert!(!v.is_member("d2"), "a forged pq signature: refused");
        // A pq signature over other bytes (copied from another statement) is refused too.
        let other = st2(&set, StatementKind::Add, device("d3"), "a", 5, vec![], &ka, &qa);
        forged.pqsig = other.pqsig.clone();
        let v = evaluate(&set, &[g, pk, forged, other]);
        assert!(!v.is_member("d2") && v.is_member("d3"));
    }

    #[test]
    fn a_pqkey_must_prove_its_own_key_and_be_signed_by_its_member() {
        let (ka, kb) = (key(), key());
        let (qa, _) = PqKey::make();
        let (qb, _) = PqKey::make();
        let g = st("", StatementKind::Add, computer("a", &ka), "a", 1, vec![], &ka);
        let set = statement_id(&g);
        let add_b = st(&set, StatementKind::Add, computer("b", &kb), "a", 2, vec![], &ka);
        // b's key, signed by a (not b itself): refused.
        let by_other = pqkey(&set, &computer("b", &kb), 3, vec![], &ka, &qb);
        let mut by_other = by_other;
        by_other.by = "a".into();
        let by_other = sign_both(&ka, Some(&qb), by_other);
        // a's key whose pq signature is another key's (no proof it holds the key it names).
        let mut unproved = pqkey(&set, &computer("a", &ka), 4, vec![], &ka, &qa);
        unproved.pqsig = qb.sign_b64(pq::CTX_STATEMENT, &signed_bytes(&unproved));
        let v = evaluate(&set, &[g, add_b, by_other, unproved]);
        assert_eq!(v.pq_of("a"), PqOf::None);
        assert_eq!(v.pq_of("b"), PqOf::None);
    }

    #[test]
    fn a_copy_without_pqsig_from_an_old_engine_gives_way_to_the_full_one() {
        let ka = key();
        let (qa, _) = PqKey::make();
        let g = st("", StatementKind::Add, computer("a", &ka), "a", 1, vec![], &ka);
        let set = statement_id(&g);
        let pk = pqkey(&set, &computer("a", &ka), 2, vec![set.clone()], &ka, &qa);
        let add = st2(&set, StatementKind::Add, device("d1"), "a", 3, vec![], &ka, &qa);
        let rm = st2(&set, StatementKind::Remove, device("d1"), "a", 4, vec![], &ka, &qa);
        // An old engine passed the removal on without its pqsig: alone it does not stand...
        let v = evaluate(&set, &[g.clone(), pk.clone(), add.clone(), stripped(&rm)]);
        assert!(v.is_member("d1"));
        // ...and with the full copy beside it (either order), the removal stands and the copy kept is the full one.
        for list in [
            vec![g.clone(), pk.clone(), add.clone(), stripped(&rm), rm.clone()],
            vec![rm.clone(), stripped(&rm), g.clone(), pk.clone(), add.clone()],
        ] {
            let v = evaluate(&set, &list);
            assert!(!v.is_member("d1"));
            let kept = prune(list, &v);
            let r = kept.iter().find(|s| s.kind == StatementKind::Remove).unwrap();
            assert_eq!(r.pqsig, rm.pqsig);
        }
    }

    #[test]
    fn two_pq_keys_for_one_member_take_nothing_new_from_it() {
        // Only someone holding a's Ed25519 key can make a second pqkey for it: from then on nothing new of a stands
        // (not even with either key's signature), and what it signed before both still does.
        let ka = key();
        let (qa, _) = PqKey::make();
        let (qx, _) = PqKey::make();
        let g = st("", StatementKind::Add, computer("a", &ka), "a", 1, vec![], &ka);
        let set = statement_id(&g);
        let add_d = st(&set, StatementKind::Add, device("d1"), "a", 2, vec![], &ka);
        let keep = vec![set.clone(), statement_id(&add_d)];
        let pk = pqkey(&set, &computer("a", &ka), 3, keep.clone(), &ka, &qa);
        let forged_pk = pqkey(&set, &computer("a", &ka), 4, vec![set.clone()], &ka, &qx);
        let by_a = st2(&set, StatementKind::Add, device("d2"), "a", 5, vec![], &ka, &qa);
        let by_x = st2(&set, StatementKind::Add, device("d3"), "a", 6, vec![], &ka, &qx);
        let v = evaluate(&set, &[g, add_d, pk, forged_pk, by_a, by_x]);
        assert_eq!(v.pq_of("a"), PqOf::Conflict);
        assert!(v.is_member("a"), "its first statement was kept by both");
        assert!(!v.is_member("d1"), "kept by one of the two only");
        assert!(!v.is_member("d2") && !v.is_member("d3"));
    }

    #[test]
    fn an_old_engine_reads_a_new_list_and_drops_only_the_pqkey() {
        // What an engine before round 20 does: `pqkey` reads as `unknown` and that statement alone is dropped;
        // `pq` and `pqsig` are fields it does not have, and its signature check is over the same bytes.
        let (ka, kb) = (key(), key());
        let (qa, _) = PqKey::make();
        let g = st("", StatementKind::Add, computer("a", &ka), "a", 1, vec![], &ka);
        let set = statement_id(&g);
        let pk = pqkey(&set, &computer("a", &ka), 2, vec![set.clone()], &ka, &qa);
        let add_b = st2(&set, StatementKind::Add, computer("b", &kb), "a", 3, vec![], &ka, &qa);
        let text = serde_json::to_string(&vec![g, pk, add_b]).unwrap();
        // The old types: kind as a closed set with `unknown`, and no pq fields.
        #[derive(serde::Deserialize, serde::Serialize)]
        struct OldMember {
            id: String,
            kind: MemberKind,
            #[serde(default, skip_serializing_if = "String::is_empty")]
            name: String,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            os: Option<DeviceOs>,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            key: Option<String>,
            #[serde(default, skip_serializing_if = "Option::is_none", rename = "tokenHash")]
            token_hash: Option<String>,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            machine: Option<String>,
        }
        #[derive(serde::Deserialize, serde::Serialize)]
        struct Old {
            v: u32,
            set: String,
            kind: StatementKind,
            member: OldMember,
            by: String,
            at: Time,
            #[serde(default, skip_serializing_if = "Vec::is_empty")]
            keep: Vec<String>,
            #[serde(default, skip_serializing_if = "String::is_empty")]
            sig: String,
        }
        let old: Vec<Old> = serde_json::from_str(&text).expect("an old engine reads the whole list");
        assert_eq!(old[1].kind, StatementKind::PqKey); // this build knows it; an old one reads `unknown`
        let back: Vec<Statement> = serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
        // The old engine checks Ed25519 over the bytes it re-made: the same bytes, so a and b stand there.
        let mut as_old = back.clone();
        as_old[1].kind = StatementKind::Unknown;
        let v = pass(&set, &as_old, None);
        assert!(v.is_member("a") && v.is_member("b"));
        assert!(!v.valid.contains(&statement_id(&as_old[1])));
    }


    #[test]
    fn a_removal_wins_whatever_the_order_and_an_old_copy_cannot_undo_it() {
        let (ka, kb) = (key(), key());
        let g = st("", StatementKind::Add, computer("a", &ka), "a", 1, vec![], &ka);
        let set = statement_id(&g);
        let add_b = st(&set, StatementKind::Add, computer("b", &kb), "a", 2, vec![], &ka);
        let add_phone = st(&set, StatementKind::Add, device("d1"), "b", 3, vec![], &kb);
        let old = vec![g.clone(), add_b.clone(), add_phone.clone()];
        assert!(evaluate(&set, &old).is_member("d1"));
        let rm = st(&set, StatementKind::Remove, device("d1"), "a", 4, vec![], &ka);
        let mut now = old.clone();
        now.push(rm.clone());
        let v = evaluate(&set, &now);
        assert!(!v.is_member("d1") && v.removed.contains("d1"));
        // Merging an old copy (union) changes nothing; any order gives the same.
        let mut merged = vec![rm.clone(), add_phone.clone()];
        merged.extend(old.clone());
        merged.reverse();
        assert!(!evaluate(&set, &merged).is_member("d1"));
    }

    #[test]
    fn what_a_removed_member_signed_stands_only_if_kept() {
        let (ka, kb) = (key(), key());
        let g = st("", StatementKind::Add, computer("a", &ka), "a", 1, vec![], &ka);
        let set = statement_id(&g);
        let add_b = st(&set, StatementKind::Add, computer("b", &kb), "a", 2, vec![], &ka);
        let kept = st(&set, StatementKind::Add, device("d1"), "b", 3, vec![], &kb);
        let rm_b = st(&set, StatementKind::Remove, computer("b", &kb), "a", 4, vec![statement_id(&kept)], &ka);
        // Signed by b after its removal (a lost computer), or never seen by the remover: void.
        let late = st(&set, StatementKind::Add, device("d2"), "b", 5, vec![], &kb);
        let v = evaluate(&set, &[g, add_b, kept, rm_b, late]);
        assert!(!v.is_member("b"));
        assert!(v.is_member("d1"));
        assert!(!v.is_member("d2"));
    }

    #[test]
    fn a_stranger_cannot_add_and_a_bad_signature_is_dropped() {
        let (ka, kx) = (key(), key());
        let g = st("", StatementKind::Add, computer("a", &ka), "a", 1, vec![], &ka);
        let set = statement_id(&g);
        let forged = st(&set, StatementKind::Add, device("d9"), "a", 2, vec![], &kx);
        let stranger = st(&set, StatementKind::Add, device("d8"), "x", 2, vec![], &kx);
        let mut tampered = st(&set, StatementKind::Add, device("d7"), "a", 2, vec![], &ka);
        tampered.member.name = "other".into();
        let v = evaluate(&set, &[g, forged, stranger, tampered]);
        assert_eq!(v.members.len(), 1);
    }

    #[test]
    fn renames_newest_wins() {
        let ka = key();
        let g = st("", StatementKind::Add, computer("a", &ka), "a", 1, vec![], &ka);
        let set = statement_id(&g);
        let mut m = device("d1");
        let add = st(&set, StatementKind::Add, m.clone(), "a", 2, vec![], &ka);
        m.name = "Old".into();
        let n1 = st(&set, StatementKind::Name, m.clone(), "a", 3, vec![], &ka);
        m.name = "New".into();
        let n2 = st(&set, StatementKind::Name, m.clone(), "a", 4, vec![], &ka);
        let v = evaluate(&set, &[n2, g, n1, add]);
        assert_eq!(v.member("d1").unwrap().name, "New");
    }
}
