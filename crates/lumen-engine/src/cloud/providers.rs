//! Hetzner's and DigitalOcean's APIs, as far as Cloud needs them (CLOUD.md, "The machine"), written to their published
//! references (docs.hetzner.cloud, docs.digitalocean.com/reference/api) and the current Lumen's `CloudServers.kt`.
//! Every call goes through [`Api::call`], which sends the token to that provider's own address and nowhere else.

use lumen_proto::*;
use serde_json::{Value, json};

use super::http::{self, Base};

/// The firewall Lumen puts its machines behind, and the label (Hetzner) and tag (DigitalOcean) it marks them with.
pub(crate) const FIREWALL: &str = "lumen-next-no-inbound";
pub(crate) const LABEL_KEY: &str = "made-by";
pub(crate) const LABEL_VALUE: &str = "lumen-next";
pub(crate) const TAG: &str = "lumen-next-cloud";

/// The three shapes offered: cpus and GB of memory. The middle one is suggested.
pub(crate) const SHAPES: [(u32, f64); 3] = [(2, 4.0), (4, 8.0), (8, 16.0)];

/// What a call came to, when it did not do what was asked.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Fail {
    /// The provider does not take the token (401; 403 on a token that can only read).
    Token(String),
    /// It could not be reached, or did not answer in time: whether anything happened isn't known.
    Unreachable(String),
    /// It answered no, in its own words.
    Refused(u16, String),
}

impl Fail {
    pub(crate) fn words(&self, provider: CloudProvider) -> String {
        let p = name(provider);
        match self {
            Fail::Token(w) if w.is_empty() => format!("{p} doesn't take this token."),
            Fail::Token(w) => format!("{p} doesn't take this token: {w}"),
            Fail::Unreachable(w) => format!("{p} can't be reached now ({w})."),
            Fail::Refused(s, w) if w.is_empty() => format!("{p} refused it ({s})."),
            Fail::Refused(_, w) => format!("{p} refused it: {w}"),
        }
    }
}

pub(crate) fn name(p: CloudProvider) -> &'static str {
    match p {
        CloudProvider::Hetzner => "Hetzner",
        CloudProvider::Azure => "Azure",
        _ => "DigitalOcean",
    }
}

/// A machine as the provider describes it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Machine {
    pub id: String,
    pub name: String,
    pub power: Option<CloudPower>,
    pub size: Option<String>,
    pub place: Option<String>,
    pub created_at: Option<Time>,
    /// The provider says it is up and running.
    pub running: bool,
}

pub(crate) struct Api {
    pub provider: CloudProvider,
    base: Base,
    token: String,
    /// Azure (r17): its sign-in, subscription and Resource Manager calls (`azure.rs`).
    azure: Option<super::azure::Az>,
}

/// The provider's real address, or the stand-in's (`<standin>/hetzner/v1`, `<standin>/digitalocean/v2`).
pub(crate) fn base_of(provider: CloudProvider, standin: Option<&str>) -> Result<Base, String> {
    let url = match (provider, standin) {
        (CloudProvider::Hetzner, None) => "https://api.hetzner.cloud/v1".to_string(),
        (_, None) => "https://api.digitalocean.com/v2".to_string(),
        (CloudProvider::Hetzner, Some(s)) => format!("{}/hetzner/v1", s.trim_end_matches('/')),
        (_, Some(s)) => format!("{}/digitalocean/v2", s.trim_end_matches('/')),
    };
    let b = Base::parse(&url)?;
    // A stand-in must be on this computer: Base::parse refuses plain http anywhere else, and https is refused too.
    if standin.is_some() && !b.is_standin() {
        return Err("a stand-in for a provider is taken only at http://127.0.0.1".into());
    }
    Ok(b)
}

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn id_of(v: &Value) -> Option<String> {
    match v.get("id")? {
        Value::Number(n) => Some(n.to_string()),
        Value::String(x) if !x.is_empty() => Some(x.clone()),
        _ => None,
    }
}

/// Only digits: a provider's id goes into a path.
fn good_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit())
}

/// `2026-11-25T10:00:00+00:00`, `…Z`, with or without fractions: Unix milliseconds (UTC; an offset other than zero
/// is taken into account).
pub(crate) fn time_of(t: &str) -> Option<Time> {
    let b = t.as_bytes();
    if b.len() < 19 {
        return None;
    }
    let n = |r: std::ops::Range<usize>| t.get(r)?.parse::<i64>().ok();
    let (y, mo, d, h, mi, se) = (n(0..4)?, n(5..7)?, n(8..10)?, n(11..13)?, n(14..16)?, n(17..19)?);
    let mut rest = &t[19..];
    if let Some(r) = rest.strip_prefix('.') {
        rest = r.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    let offset = match rest {
        "" | "Z" => 0,
        r if r.len() == 6 && (r.starts_with('+') || r.starts_with('-')) => {
            let sign = if r.starts_with('-') { -1 } else { 1 };
            sign * (r[1..3].parse::<i64>().ok()? * 60 + r[4..6].parse::<i64>().ok()?)
        }
        _ => return None,
    };
    // Days from the civil date (Howard Hinnant's algorithm).
    let (y2, m2) = if mo <= 2 { (y - 1, mo + 9) } else { (y, mo - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(((days * 86400 + h * 3600 + mi * 60 + se) - offset * 60) * 1000)
}

impl Api {
    pub(crate) fn new(provider: CloudProvider, token: &str, standin: Option<&str>) -> Result<Api, String> {
        if provider == CloudProvider::Azure {
            let az = super::azure::Az::new(
                token,
                standin,
                Box::new(|c: &super::azure::Cred| {
                    let _ = crate::tools::keystore::put_in(super::KEYSTORE, CloudProvider::Azure.as_str(), &c.text());
                }),
            )?;
            return Ok(Api { provider, base: base_of(CloudProvider::Hetzner, standin)?, token: String::new(), azure: Some(az) });
        }
        Ok(Api { provider, base: base_of(provider, standin)?, token: token.to_string(), azure: None })
    }

    /// Azure's own calls (round 22: its machines' addresses and Run Command).
    pub(crate) fn azure(&self) -> Option<&super::azure::Az> {
        self.azure.as_ref()
    }

    /// One call. 2xx is the answer; 401 (and 403, a token that may only read) is the token; 404 is given back as an
    /// answer for the caller to read; anything else is refused in the provider's words.
    async fn call(&self, method: &str, path: &str, body: Option<Value>) -> Result<http::Answer, Fail> {
        let a = http::request(&self.base, &self.token, method, path, body.as_ref()).await.map_err(Fail::Unreachable)?;
        let said = || {
            let w = match self.provider {
                CloudProvider::Hetzner => a.body.pointer("/error/message").and_then(Value::as_str),
                _ => a.body.get("message").and_then(Value::as_str),
            };
            w.map(|w| w.chars().take(300).collect::<String>()).unwrap_or_default()
        };
        match a.status {
            200..=299 | 404 => Ok(a),
            401 | 403 => Err(Fail::Token(said())),
            s => Err(Fail::Refused(s, said())),
        }
    }

    async fn ok(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value, Fail> {
        let a = self.call(method, path, body).await?;
        if a.status == 404 {
            return Err(Fail::Refused(404, String::new()));
        }
        Ok(a.body)
    }

    /// Every page of a list.
    async fn all(&self, path: &str, key: &str) -> Result<Vec<Value>, Fail> {
        let mut out = Vec::new();
        let join = if path.contains('?') { '&' } else { '?' };
        for page in 1..=20u32 {
            let per = if self.provider == CloudProvider::Hetzner { 50 } else { 200 };
            let v = self.ok("GET", &format!("{path}{join}per_page={per}&page={page}"), None).await?;
            out.extend(v.get(key).and_then(Value::as_array).cloned().unwrap_or_default());
            let more = match self.provider {
                CloudProvider::Hetzner => v.pointer("/meta/pagination/next_page").is_some_and(|n| !n.is_null()),
                _ => v.pointer("/links/pages/next").is_some_and(|n| !n.is_null()),
            };
            if !more {
                break;
            }
        }
        Ok(out)
    }

    /// Whether the provider takes the token, by a read that costs nothing.
    pub(crate) async fn accepted(&self) -> Result<(), Fail> {
        if let Some(z) = &self.azure {
            return z.accepted().await;
        }
        let path = match self.provider {
            CloudProvider::Hetzner => "/servers?per_page=1",
            _ => "/droplets?per_page=1",
        };
        self.ok("GET", path, None).await.map(|_| ())
    }

    // -------------------------------------------------------------------------------------------------------------
    // Sizes and places

    /// Azure's sizes differ by place: `place` asks for that place's (the others' are the same everywhere).
    pub(crate) async fn offers_in(&self, place: Option<&str>) -> Result<CloudOffers, Fail> {
        if let Some(z) = &self.azure {
            return z.offers(place).await;
        }
        let (sizes, places) = match self.provider {
            CloudProvider::Hetzner => self.hetzner_offers().await?,
            _ => self.do_offers().await?,
        };
        Ok(CloudOffers { provider: self.provider, sizes: offered(sizes), places })
    }

    async fn hetzner_offers(&self) -> Result<(Vec<CloudSize>, Vec<CloudPlace>), Fail> {
        let currency = self
            .ok("GET", "/pricing", None)
            .await
            .ok()
            .and_then(|p| p.pointer("/pricing/currency").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_else(|| "EUR".into());
        let mut places: Vec<CloudPlace> = self
            .all("/locations", "locations")
            .await?
            .iter()
            .filter_map(|l| {
                let id = s(l, "name")?.to_string();
                let words: Vec<&str> = [s(l, "city"), s(l, "country")].into_iter().flatten().collect();
                Some(CloudPlace { name: if words.is_empty() { id.clone() } else { words.join(", ") }, id })
            })
            .collect();
        let mut sizes = Vec::new();
        for t in self.all("/server_types", "server_types").await? {
            let Some(id) = s(&t, "name").map(str::to_string) else { continue };
            if t.get("deprecated").and_then(Value::as_bool) == Some(true)
                || t.get("deprecation").is_some_and(Value::is_object)
            {
                continue;
            }
            // x86 only (CLOUD.md, "Residues").
            if s(&t, "architecture").is_some_and(|a| a != "x86") {
                continue;
            }
            // Where it can be ordered now: under its `locations`, neither deprecated nor out of stock there; without
            // `locations`, where it has a price.
            let orderable: Option<Vec<String>> = t.get("locations").and_then(Value::as_array).map(|ls| {
                ls.iter()
                    .filter(|l| !l.get("deprecation").is_some_and(Value::is_object))
                    .filter(|l| l.get("available").and_then(Value::as_bool) != Some(false))
                    .filter_map(|l| s(l, "name").map(str::to_string))
                    .collect()
            });
            let mut cheapest: Option<f64> = None;
            let mut at = Vec::new();
            for p in t.get("prices").and_then(Value::as_array).into_iter().flatten() {
                let Some(loc) = s(p, "location") else { continue };
                if orderable.as_ref().is_some_and(|o| !o.iter().any(|x| x == loc)) {
                    continue;
                }
                let gross = p
                    .pointer("/price_monthly/gross")
                    .and_then(|g| g.as_str().and_then(|x| x.parse::<f64>().ok()).or_else(|| g.as_f64()));
                if let Some(g) = gross {
                    cheapest = Some(cheapest.map_or(g, |c: f64| c.min(g)));
                    at.push(loc.to_string());
                }
            }
            let (Some(cores), Some(memory)) =
                (t.get("cores").and_then(Value::as_u64), t.get("memory").and_then(Value::as_f64))
            else {
                continue;
            };
            if at.is_empty() {
                continue;
            }
            sizes.push(CloudSize {
                id,
                cpus: cores as u32,
                memory_gb: memory,
                disk_gb: t.get("disk").and_then(Value::as_u64).unwrap_or(0) as u32,
                monthly: cheapest.map(|amount| Money { amount: round2(amount), currency: currency.clone() }),
                places: at,
                suggested: false,
            });
        }
        places.sort_by(|a, b| a.name.cmp(&b.name));
        Ok((sizes, places))
    }

    async fn do_offers(&self) -> Result<(Vec<CloudSize>, Vec<CloudPlace>), Fail> {
        let regions = self.all("/regions", "regions").await?;
        let mut places: Vec<CloudPlace> = regions
            .iter()
            .filter(|r| r.get("available").and_then(Value::as_bool) != Some(false))
            .filter_map(|r| {
                let id = s(r, "slug")?.to_string();
                Some(CloudPlace { name: s(r, "name").unwrap_or(&id).to_string(), id })
            })
            .collect();
        let open: Vec<String> = places.iter().map(|p| p.id.clone()).collect();
        let mut sizes = Vec::new();
        for z in self.all("/sizes", "sizes").await? {
            let Some(id) = s(&z, "slug").map(str::to_string) else { continue };
            if z.get("available").and_then(Value::as_bool) == Some(false) {
                continue;
            }
            let (Some(cpus), Some(mem)) =
                (z.get("vcpus").and_then(Value::as_u64), z.get("memory").and_then(Value::as_f64))
            else {
                continue;
            };
            let at: Vec<String> = z
                .get("regions")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|r| open.iter().any(|o| o == r))
                .map(str::to_string)
                .collect();
            if at.is_empty() {
                continue;
            }
            sizes.push(CloudSize {
                id,
                cpus: cpus as u32,
                memory_gb: mem / 1024.0,
                disk_gb: z.get("disk").and_then(Value::as_u64).unwrap_or(0) as u32,
                monthly: z
                    .get("price_monthly")
                    .and_then(Value::as_f64)
                    .map(|amount| Money { amount: round2(amount), currency: "USD".into() }),
                places: at,
                suggested: false,
            });
        }
        places.sort_by(|a, b| a.name.cmp(&b.name));
        Ok((sizes, places))
    }

    // -------------------------------------------------------------------------------------------------------------
    // The firewall

    /// Lumen's firewall as it must be, checked now; Hetzner's id, to give at create.
    pub(crate) async fn firewall(&self) -> Result<Option<String>, String> {
        // Azure: each server's own network security group, made and checked with it in `create`.
        if self.azure.is_some() {
            return Ok(None);
        }
        let p = self.provider;
        let w = |f: Fail| f.words(p);
        match p {
            CloudProvider::Hetzner => {
                let all = self.all("/firewalls", "firewalls").await.map_err(w)?;
                for f in &all {
                    if s(f, "name") != Some(FIREWALL) && lets_in_hetzner(f) && applies_to_lumen(f) {
                        return Err(format!(
                            "Your Hetzner project has a firewall, {}, that applies to servers labelled {LABEL_KEY}={LABEL_VALUE} and lets traffic in. Lumen makes nothing it would open: change that firewall, or use another project.",
                            s(f, "name").unwrap_or("with no name")
                        ));
                    }
                }
                let id = match all.iter().find(|f| s(f, "name") == Some(FIREWALL)) {
                    Some(f) => {
                        let id = id_of(f).ok_or("Hetzner's firewall has no id.")?;
                        if f.get("rules").and_then(Value::as_array).is_some_and(|r| !r.is_empty()) {
                            // Someone added rules to Lumen's firewall: back to none, before a machine goes behind it.
                            self.ok(
                                "POST",
                                &format!("/firewalls/{id}/actions/set_rules"),
                                Some(json!({ "rules": [] })),
                            )
                            .await
                            .map_err(w)?;
                        }
                        id
                    }
                    None => {
                        let made = self
                            .ok(
                                "POST",
                                "/firewalls",
                                Some(json!({ "name": FIREWALL, "rules": [], "labels": { LABEL_KEY: LABEL_VALUE } })),
                            )
                            .await
                            .map_err(w)?;
                        made.get("firewall").and_then(id_of).ok_or("Hetzner made no firewall.")?
                    }
                };
                if !good_id(&id) {
                    return Err("Hetzner's firewall id isn't one Lumen reads.".into());
                }
                let now = self.ok("GET", &format!("/firewalls/{id}"), None).await.map_err(w)?;
                let rules = now.pointer("/firewall/rules").and_then(Value::as_array);
                if rules.is_none_or(|r| !r.is_empty()) {
                    return Err(format!(
                        "Hetzner's firewall {FIREWALL} has rules Lumen couldn't take off, so nothing was made. Delete that firewall in Hetzner, then try again."
                    ));
                }
                Ok(Some(id))
            }
            _ => {
                // The tag first: DigitalOcean wants a tag to exist before a firewall names it.
                if self.call("GET", &format!("/tags/{TAG}"), None).await.map_err(w)?.status == 404 {
                    match self.call("POST", "/tags", Some(json!({ "name": TAG }))).await {
                        Ok(_) | Err(Fail::Refused(400 | 422, _)) => {}
                        Err(f) => return Err(w(f)),
                    }
                }
                let all = self.all("/firewalls", "firewalls").await.map_err(w)?;
                for f in &all {
                    if s(f, "name") != Some(FIREWALL)
                        && tags(f).iter().any(|t| t == TAG)
                        && f.get("inbound_rules").and_then(Value::as_array).is_some_and(|r| !r.is_empty())
                    {
                        return Err(format!(
                            "Your DigitalOcean firewall {} applies to the tag {TAG} and lets traffic in. Lumen makes nothing it would open: take the tag off that firewall, then try again.",
                            s(f, "name").unwrap_or("with no name")
                        ));
                    }
                }
                let ours: Vec<&Value> = all.iter().filter(|f| s(f, "name") == Some(FIREWALL)).collect();
                if ours.is_empty() {
                    let mut body = do_rules();
                    body["name"] = json!(FIREWALL);
                    body["tags"] = json!([TAG]);
                    let made = self.ok("POST", "/firewalls", Some(body)).await.map_err(w)?;
                    if !made.get("firewall").is_some_and(right_do) {
                        return Err("DigitalOcean didn't make the firewall as asked, so nothing was made.".into());
                    }
                    return Ok(None);
                }
                for f in ours {
                    if right_do(f) {
                        continue;
                    }
                    let id = s(f, "id").ok_or("DigitalOcean's firewall has no id.")?;
                    if !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                        return Err("DigitalOcean's firewall id isn't one Lumen reads.".into());
                    }
                    let mut body = do_rules();
                    body["name"] = json!(FIREWALL);
                    let mut t = tags(f);
                    if !t.iter().any(|x| x == TAG) {
                        t.push(TAG.into());
                    }
                    body["tags"] = json!(t);
                    body["droplet_ids"] = f.get("droplet_ids").cloned().unwrap_or(json!([]));
                    let fixed = self.ok("PUT", &format!("/firewalls/{id}"), Some(body)).await.map_err(w)?;
                    if !fixed.get("firewall").is_some_and(right_do) {
                        return Err(format!(
                            "DigitalOcean's firewall {FIREWALL} isn't as Lumen needs it and couldn't be put right, so nothing was made. Delete it in DigitalOcean, then try again."
                        ));
                    }
                }
                Ok(None)
            }
        }
    }

    // -------------------------------------------------------------------------------------------------------------
    // Machines

    /// Asks for a machine. The answer may be lost: the caller then looks for it by its name.
    pub(crate) async fn create(
        &self,
        name: &str,
        size: &str,
        place: &str,
        user_data: &str,
        firewall: Option<&str>,
    ) -> Result<Machine, Fail> {
        if let Some(z) = &self.azure {
            return z.create(name, size, place, user_data).await;
        }
        let body = match self.provider {
            CloudProvider::Hetzner => {
                let mut b = json!({
                    "name": name,
                    "server_type": size,
                    "location": place,
                    "image": "ubuntu-24.04",
                    "user_data": user_data,
                    "start_after_create": true,
                    "labels": { LABEL_KEY: LABEL_VALUE },
                    "public_net": { "enable_ipv4": true, "enable_ipv6": true },
                });
                if let Some(f) = firewall.and_then(|f| f.parse::<u64>().ok()) {
                    b["firewalls"] = json!([{ "firewall": f }]);
                }
                b
            }
            _ => json!({
                "name": name,
                "region": place,
                "size": size,
                "image": "ubuntu-24-04-x64",
                "user_data": user_data,
                "ipv6": true,
                "monitoring": false,
                "backups": false,
                "tags": [TAG],
            }),
        };
        let path = if self.provider == CloudProvider::Hetzner { "/servers" } else { "/droplets" };
        let made = self.ok("POST", path, Some(body)).await?;
        // A root password comes back when no SSH key was given: never read past this line, never kept.
        let key = if self.provider == CloudProvider::Hetzner { "server" } else { "droplet" };
        made.get(key).and_then(|m| self.machine_of(m)).ok_or(Fail::Unreachable("its answer named no machine".into()))
    }

    /// The machine by the provider's id; `None` when the provider has no such machine (404).
    pub(crate) async fn machine(&self, id: &str) -> Result<Option<Machine>, Fail> {
        if let Some(z) = &self.azure {
            return z.machine(id).await;
        }
        if !good_id(id) {
            return Err(Fail::Refused(400, "not a machine id".into()));
        }
        let (path, key) = match self.provider {
            CloudProvider::Hetzner => (format!("/servers/{id}"), "server"),
            _ => (format!("/droplets/{id}"), "droplet"),
        };
        let a = self.call("GET", &path, None).await?;
        if a.status == 404 {
            return Ok(None);
        }
        a.body
            .get(key)
            .and_then(|m| self.machine_of(m))
            .map(Some)
            .ok_or(Fail::Unreachable("its answer about the machine couldn't be read".into()))
    }

    /// Lumen's machines in this account: labelled (Hetzner) or tagged (DigitalOcean) as Lumen's.
    pub(crate) async fn lumen_machines(&self) -> Result<Vec<Machine>, Fail> {
        if let Some(z) = &self.azure {
            return z.lumen_machines().await;
        }
        let list = match self.provider {
            CloudProvider::Hetzner => {
                self.all(&format!("/servers?label_selector={LABEL_KEY}%3D%3D{LABEL_VALUE}"), "servers").await?
            }
            _ => self.all(&format!("/droplets?tag_name={TAG}"), "droplets").await?,
        };
        Ok(list.iter().filter_map(|m| self.machine_of(m)).collect())
    }

    pub(crate) async fn named(&self, name: &str) -> Result<Option<Machine>, Fail> {
        Ok(self.lumen_machines().await?.into_iter().find(|m| m.name == name))
    }

    /// Hetzner's "Power off" and "Power on"; DigitalOcean's `power_off` and `power_on` (both cut power at once).
    pub(crate) async fn power(&self, id: &str, on: bool) -> Result<(), Fail> {
        if let Some(z) = &self.azure {
            return z.power(id, on).await;
        }
        if !good_id(id) {
            return Err(Fail::Refused(400, "not a machine id".into()));
        }
        match self.provider {
            CloudProvider::Hetzner => {
                self.ok("POST", &format!("/servers/{id}/actions/{}", if on { "poweron" } else { "poweroff" }), None)
                    .await?;
            }
            _ => {
                let t = if on { "power_on" } else { "power_off" };
                self.ok("POST", &format!("/droplets/{id}/actions"), Some(json!({ "type": t }))).await?;
            }
        }
        Ok(())
    }

    /// Deletes it; false when the provider had no such machine.
    pub(crate) async fn delete(&self, id: &str) -> Result<bool, Fail> {
        if let Some(z) = &self.azure {
            return z.delete(id).await;
        }
        if !good_id(id) {
            return Err(Fail::Refused(400, "not a machine id".into()));
        }
        let path = match self.provider {
            CloudProvider::Hetzner => format!("/servers/{id}"),
            _ => format!("/droplets/{id}"),
        };
        Ok(self.call("DELETE", &path, None).await?.status != 404)
    }

    fn machine_of(&self, m: &Value) -> Option<Machine> {
        let id = id_of(m)?;
        let status = s(m, "status").unwrap_or("");
        let (power, running) = match self.provider {
            CloudProvider::Hetzner => (
                match status {
                    "running" => Some(CloudPower::On),
                    "off" => Some(CloudPower::Off),
                    "starting" | "initializing" => Some(CloudPower::Starting),
                    "stopping" => Some(CloudPower::Stopping),
                    _ => None,
                },
                status == "running",
            ),
            _ => (
                match status {
                    "active" => Some(CloudPower::On),
                    "off" | "archive" => Some(CloudPower::Off),
                    "new" => Some(CloudPower::Starting),
                    _ => None,
                },
                status == "active",
            ),
        };
        let (size, place, created) = match self.provider {
            CloudProvider::Hetzner => (
                m.pointer("/server_type/name").and_then(Value::as_str).map(str::to_string),
                m.get("location").and_then(|l| {
                    let w: Vec<&str> = [s(l, "city"), s(l, "country")].into_iter().flatten().collect();
                    if w.is_empty() { s(l, "name").map(str::to_string) } else { Some(w.join(", ")) }
                }),
                s(m, "created").and_then(time_of),
            ),
            _ => (
                s(m, "size_slug").map(str::to_string),
                m.get("region").and_then(|r| s(r, "name").or(s(r, "slug"))).map(str::to_string),
                s(m, "created_at").and_then(time_of),
            ),
        };
        Some(Machine {
            id,
            name: s(m, "name").unwrap_or("").chars().take(64).collect(),
            power,
            size,
            place,
            created_at: created,
            running,
        })
    }
}

/// Round 22: a machine in her account as Cloud's list of every machine needs it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Found {
    pub m: Machine,
    pub cpus: Option<u32>,
    pub memory_gb: Option<f64>,
    pub monthly: Option<Money>,
    pub os: Option<CloudOs>,
    pub system: Option<String>,
    pub address: Option<String>,
    /// Arm (Hetzner's CAX): Lumen sets up x86 machines only.
    pub arm: bool,
    /// Labelled or tagged as Lumen's (Hetzner's label, DigitalOcean's tag, an Azure group of Lumen's).
    pub lumens: bool,
}

impl Api {
    /// Round 22: every machine in the account, Lumen's and hers, with what the list shows of each. One listing (every
    /// page); nothing else is asked of the provider.
    pub(crate) async fn everything(&self) -> Result<Vec<Found>, Fail> {
        if let Some(z) = &self.azure {
            return z.everything().await;
        }
        match self.provider {
            CloudProvider::Hetzner => {
                let currency = self
                    .ok("GET", "/pricing", None)
                    .await
                    .ok()
                    .and_then(|p| p.pointer("/pricing/currency").and_then(Value::as_str).map(str::to_string))
                    .unwrap_or_else(|| "EUR".into());
                Ok(self.all("/servers", "servers").await?.iter().filter_map(|v| self.found_hetzner(v, &currency)).collect())
            }
            _ => Ok(self.all("/droplets", "droplets").await?.iter().filter_map(|v| self.found_do(v)).collect()),
        }
    }

    fn found_hetzner(&self, v: &Value, currency: &str) -> Option<Found> {
        let mut m = self.machine_of(v)?;
        let loc = v.get("location").or_else(|| v.pointer("/datacenter/location"));
        if m.place.is_none() {
            m.place = loc.and_then(|l| {
                let w: Vec<&str> = [s(l, "city"), s(l, "country")].into_iter().flatten().collect();
                if w.is_empty() { s(l, "name").map(str::to_string) } else { Some(w.join(", ")) }
            });
        }
        let loc_name = loc.and_then(|l| s(l, "name"));
        let t = v.get("server_type");
        let monthly = t.and_then(|t| t.get("prices")).and_then(Value::as_array).and_then(|ps| {
            ps.iter().find(|p| s(p, "location") == loc_name).and_then(|p| {
                p.pointer("/price_monthly/gross")
                    .and_then(|g| g.as_str().and_then(|x| x.parse::<f64>().ok()).or_else(|| g.as_f64()))
            })
        });
        let image = v.get("image").filter(|i| i.is_object());
        let flavor = image.and_then(|i| s(i, "os_flavor"));
        let os = match flavor {
            Some("ubuntu" | "debian" | "centos" | "fedora" | "rocky" | "alma" | "opensuse" | "linux") => Some(CloudOs::Linux),
            Some("windows") => Some(CloudOs::Windows),
            Some(_) => Some(CloudOs::Other),
            None => None,
        };
        Some(Found {
            cpus: t.and_then(|t| t.get("cores")).and_then(Value::as_u64).map(|c| c as u32),
            memory_gb: t.and_then(|t| t.get("memory")).and_then(Value::as_f64),
            monthly: monthly.map(|amount| Money { amount: round2(amount), currency: currency.to_string() }),
            os,
            system: image.and_then(|i| s(i, "description")).map(|d| d.chars().take(60).collect()),
            address: v
                .pointer("/public_net/ipv4/ip")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| v.pointer("/public_net/ipv6/ip").and_then(Value::as_str).map(v6_host)),
            arm: t.and_then(|t| s(t, "architecture")).is_some_and(|a| a == "arm"),
            lumens: v.pointer(&format!("/labels/{LABEL_KEY}")).and_then(Value::as_str) == Some(LABEL_VALUE),
            m,
        })
    }

    fn found_do(&self, v: &Value) -> Option<Found> {
        let m = self.machine_of(v)?;
        let image = v.get("image").filter(|i| i.is_object());
        let distribution = image.and_then(|i| s(i, "distribution"));
        let os = match distribution.map(str::to_ascii_lowercase).as_deref() {
            Some("freebsd") => Some(CloudOs::Other),
            Some(_) => Some(CloudOs::Linux),
            None => None,
        };
        let public = |key: &str| {
            v.pointer(&format!("/networks/{key}"))
                .and_then(Value::as_array)
                .and_then(|n| n.iter().find(|x| s(x, "type") == Some("public")))
                .and_then(|x| s(x, "ip_address"))
                .map(str::to_string)
        };
        Some(Found {
            cpus: v.get("vcpus").and_then(Value::as_u64).map(|c| c as u32),
            memory_gb: v.get("memory").and_then(Value::as_f64).map(|mb| mb / 1024.0),
            monthly: v
                .pointer("/size/price_monthly")
                .and_then(Value::as_f64)
                .map(|amount| Money { amount: round2(amount), currency: "USD".into() }),
            os,
            system: match (distribution, image.and_then(|i| s(i, "name"))) {
                (Some(d), Some(n)) => Some(format!("{d} {n}").chars().take(60).collect()),
                (Some(d), None) => Some(d.to_string()),
                _ => None,
            },
            address: public("v4").or_else(|| public("v6")),
            arm: false,
            lumens: tags(v).iter().any(|t| t == TAG),
            m,
        })
    }
}

/// Hetzner gives a machine's IPv6 as its network (`2001:db8::/64`): its first address is the machine's.
fn v6_host(net: &str) -> String {
    let base = net.split('/').next().unwrap_or(net);
    if base.ends_with("::") { format!("{base}1") } else { base.to_string() }
}

/// The provider's page for a machine, where its console is.
pub(crate) fn console(p: CloudProvider, id: &str) -> Option<String> {
    match p {
        // A Hetzner token names no project, so the project list: the server, then its console (>_).
        CloudProvider::Hetzner => Some("https://console.hetzner.cloud/projects".into()),
        CloudProvider::Digitalocean if good_id(id) => Some(format!("https://cloud.digitalocean.com/droplets/{id}/terminal/ui/")),
        CloudProvider::Azure if id.starts_with("/subscriptions/") => Some(format!("https://portal.azure.com/#resource{id}/serialConsole")),
        _ => None,
    }
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

fn tags(f: &Value) -> Vec<String> {
    f.get("tags")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

fn lets_in_hetzner(f: &Value) -> bool {
    f.get("rules").and_then(Value::as_array).into_iter().flatten().any(|r| s(r, "direction") != Some("out"))
}

/// Whether a Hetzner firewall reaches Lumen's machines by a label selector (one it can't read counts as reaching).
fn applies_to_lumen(f: &Value) -> bool {
    f.get("applied_to").and_then(Value::as_array).into_iter().flatten().any(|t| {
        s(t, "type") == Some("label_selector")
            && selects(t.pointer("/label_selector/selector").and_then(Value::as_str).unwrap_or(""))
    })
}

/// Whether Hetzner's label selector matches `made-by=lumen-next` (alone): terms joined by commas, each `k`, `!k`,
/// `k=v`, `k==v`, `k!=v`, `k in (a,b)`, `k notin (a,b)`. A term it can't read counts as matching, so a firewall that
/// might open Lumen's machines is taken to.
pub(crate) fn selects(selector: &str) -> bool {
    let labels = [(LABEL_KEY, LABEL_VALUE)];
    let get = |k: &str| labels.iter().find(|(x, _)| *x == k).map(|(_, v)| *v);
    // Commas inside parentheses belong to a set.
    let mut terms = Vec::new();
    let (mut depth, mut start) = (0i32, 0usize);
    for (i, c) in selector.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                terms.push(&selector[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    terms.push(&selector[start..]);
    let terms: Vec<&str> = terms.into_iter().map(str::trim).filter(|t| !t.is_empty()).collect();
    if terms.is_empty() {
        return false;
    }
    terms.iter().all(|t| {
        let set = |word: &str| -> Option<(String, Vec<String>)> {
            let (k, rest) = t.split_once(&format!(" {word} "))?;
            let inner = rest.trim().strip_prefix('(')?.strip_suffix(')')?;
            Some((k.trim().to_string(), inner.split(',').map(|v| v.trim().to_string()).collect()))
        };
        if let Some((k, vals)) = set("notin") {
            return get(&k).is_none_or(|v| !vals.iter().any(|x| x == v));
        }
        if let Some((k, vals)) = set("in") {
            return get(&k).is_some_and(|v| vals.iter().any(|x| x == v));
        }
        if let Some(k) = t.strip_prefix('!') {
            return if k.contains(['=', ' ']) { true } else { get(k).is_none() };
        }
        if let Some((k, v)) = t.split_once("!=") {
            return get(k.trim()) != Some(v.trim());
        }
        if let Some((k, v)) = t.split_once("==").or_else(|| t.split_once('=')) {
            return get(k.trim()) == Some(v.trim());
        }
        if !t.contains([' ', '(', ')']) {
            return get(t).is_some();
        }
        true
    })
}

/// DigitalOcean's rules for Lumen's firewall: nothing in, everything out.
fn do_rules() -> Value {
    let out: Vec<Value> = ["tcp", "udp", "icmp"]
        .iter()
        .map(|p| {
            let mut r = json!({ "protocol": p, "destinations": { "addresses": ["0.0.0.0/0", "::/0"] } });
            if *p != "icmp" {
                r["ports"] = json!("0");
            }
            r
        })
        .collect();
    json!({ "inbound_rules": [], "outbound_rules": out })
}

/// Lumen's DigitalOcean firewall as it must be: no inbound rule, on the tag, everything out.
fn right_do(f: &Value) -> bool {
    if f.get("inbound_rules").and_then(Value::as_array).is_some_and(|r| !r.is_empty())
        || !tags(f).iter().any(|t| t == TAG)
    {
        return false;
    }
    let rules: Vec<&Value> = f.get("outbound_rules").and_then(Value::as_array).into_iter().flatten().collect();
    ["tcp", "udp", "icmp"].iter().all(|p| {
        rules.iter().any(|r| {
            s(r, "protocol") == Some(p)
                && (*p == "icmp" || matches!(s(r, "ports"), Some("0" | "all" | "1-65535")))
                && r.pointer("/destinations/addresses")
                    .and_then(Value::as_array)
                    .is_some_and(|a| ["0.0.0.0/0", "::/0"].iter().all(|x| a.iter().any(|y| y.as_str() == Some(x))))
        })
    })
}

/// The cheapest of each shape, the middle one suggested (the current Lumen's `offered`).
pub(crate) fn offered(all: Vec<CloudSize>) -> Vec<CloudSize> {
    let mut out = Vec::new();
    for (i, (cpus, mem)) in SHAPES.iter().enumerate() {
        let best = all.iter().filter(|z| z.cpus == *cpus && (z.memory_gb - mem).abs() < 0.01).min_by(|a, b| {
            let p = |z: &CloudSize| z.monthly.as_ref().map_or(f64::MAX, |m| m.amount);
            p(a).total_cmp(&p(b)).then_with(|| a.id.cmp(&b.id))
        });
        if let Some(b) = best {
            let mut b = b.clone();
            b.suggested = i == 1;
            out.push(b);
        }
    }
    if !out.iter().any(|z| z.suggested)
        && let Some(f) = out.first_mut()
    {
        f.suggested = true;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_with_their_offsets() {
        assert_eq!(time_of("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(time_of("2026-11-25T10:00:00+00:00"), Some(1_795_600_800_000));
        assert_eq!(time_of("2026-11-25T11:00:00+01:00"), Some(1_795_600_800_000));
        assert_eq!(time_of("2026-11-25T10:00:00.123Z"), Some(1_795_600_800_000));
        assert_eq!(time_of("nonsense"), None);
    }

    #[test]
    fn a_label_selector_that_might_reach_lumen_counts() {
        assert!(selects("made-by=lumen-next"));
        assert!(selects("made-by==lumen-next"));
        assert!(selects("made-by"));
        assert!(selects("made-by in (lumen-next, other)"));
        assert!(selects("env notin (prod)"));
        assert!(!selects("made-by=someone"));
        assert!(!selects("made-by!=lumen-next"));
        assert!(!selects("!made-by"));
        assert!(!selects("env=prod"));
        assert!(selects("weird ~~ thing"));
        assert!(!selects(""));
    }

    #[test]
    fn three_shapes_the_cheapest_of_each() {
        let z = |id: &str, c: u32, m: f64, p: f64| CloudSize {
            id: id.into(),
            cpus: c,
            memory_gb: m,
            disk_gb: 40,
            monthly: Some(Money { amount: p, currency: "EUR".into() }),
            places: vec!["fsn1".into()],
            suggested: false,
        };
        let got = offered(vec![
            z("a", 2, 4.0, 6.0),
            z("b", 2, 4.0, 5.0),
            z("c", 4, 8.0, 9.0),
            z("d", 8, 16.0, 18.0),
            z("e", 1, 2.0, 3.0),
            z("f", 4, 16.0, 12.0),
        ]);
        assert_eq!(got.iter().map(|z| z.id.as_str()).collect::<Vec<_>>(), ["b", "c", "d"]);
        assert!(got[1].suggested && !got[0].suggested && !got[2].suggested);
    }

    #[test]
    fn a_stand_in_is_only_on_this_computer() {
        assert!(base_of(CloudProvider::Hetzner, Some("http://127.0.0.1:9")).is_ok());
        assert!(base_of(CloudProvider::Hetzner, Some("https://evil.example")).is_err());
        assert!(base_of(CloudProvider::Digitalocean, Some("http://evil.example")).is_err());
    }
}
