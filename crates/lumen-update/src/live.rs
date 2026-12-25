//! Live snapshots are data. Each installation has one stable rollout bucket.
//! A previous snapshot remains signed on disk and is rechecked on every use.
use crate::{Keys, fetch, key::{Label, verify_hybrid}, sha256, state::write_whole};
use serde::{Deserialize, Serialize};
use std::path::Path;

const MOST: u64 = 16384;
const MAX_REVISION: u64 = 9_007_199_254_740_991;
const INVALID: &str = "The live update failed verification.";
const STORAGE: &str = "Could not save the live update.";
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Payload {
    pub about_lines: Option<u8>,
    pub accent_light: Option<String>,
    pub accent_dark: Option<String>,
    pub motion: Option<String>,
    pub about_note: Option<String>,
    pub feedback_hint: Option<String>,
}

impl Payload {
    fn valid(&self) -> bool {
        self.about_lines.is_none_or(|n| (1..=3).contains(&n))
            && self.motion.as_deref().is_none_or(|v| matches!(v, "ease-out" | "ease-in-out" | "linear"))
            && [&self.accent_light, &self.accent_dark].into_iter().flatten().all(|s| {
                s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
            })
            && [&self.about_note, &self.feedback_hint].into_iter().flatten().all(|s| {
                s.chars().count() <= 240 && !s.chars().any(char::is_control)
            })
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Patch {
    kind: String,
    v: u8,
    channel: String,
    platform: String,
    build: u64,
    share: u8,
    pub revision: u64,
    pub notes: String,
    pub payload: Payload,
}

pub struct Target {
    pub beta: bool,
    pub platform: String,
    pub build: u64,
    pub place: u8,
}

impl Target {
    pub fn channel(&self) -> &'static str {
        if self.beta { "beta" } else { "stable" }
    }

    pub fn path(&self) -> String {
        format!("live/{}/{}/{}.json", self.channel(), self.platform, self.build)
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Signed {
    body: String,
    sig: String,
    pq: String,
}

impl Signed {
    fn open(&self, keys: &Keys, target: &Target) -> Result<Patch> {
        if self.body.len() > MOST as usize || !keys.hybrid()
            || !verify_hybrid(keys, Label::Live, &sha256(self.body.as_bytes()), "", &self.sig, Some(&self.pq))
        {
            return Err(INVALID);
        }
        let p: Patch = serde_json::from_str(&self.body).map_err(|_| INVALID)?;
        if p.kind != "lumen-live" || p.v != 1 || !(1..=100).contains(&p.share)
            || !(1..=MAX_REVISION).contains(&p.revision) || p.build == 0 || p.build != target.build
            || p.platform != target.platform || p.channel != target.channel()
            || p.notes.chars().count() > 1000 || !p.payload.valid()
        {
            return Err(INVALID);
        }
        Ok(p)
    }
}

pub async fn download(base: &str, target: &Target) -> Result<Option<Signed>> {
    let url = format!("{base}/{}", target.path());
    let body = match fetch::get(&url, MOST).await {
        Ok(bytes) => String::from_utf8(bytes).map_err(|_| INVALID)?,
        Err(fetch::FetchError::Status(404)) => return Ok(None),
        Err(_) => return Err("Could not reach live updates."),
    };
    let sig = fetch::get(&format!("{url}.sig"), 1024).await.map_err(|_| INVALID)?;
    let pq = fetch::get(&crate::pq_sig_url(&url), crate::PQ_SIG_MOST).await.map_err(|_| INVALID)?;
    Ok(Some(Signed {
        body,
        sig: String::from_utf8(sig).map_err(|_| INVALID)?,
        pq: String::from_utf8(pq).map_err(|_| INVALID)?,
    }))
}

#[derive(Default, Deserialize, Serialize)]
pub struct Cache {
    highest: u64,
    current: Option<Signed>,
    previous: Option<Signed>,
    rolled_back: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub active: Option<Patch>,
    pub highest: u64,
    pub rolled_back: bool,
    pub previous: Option<u64>,
}

impl Cache {
    pub fn load(file: &Path) -> Result<Self> {
        match std::fs::read(file) {
            Ok(data) => serde_json::from_slice(&data).map_err(|_| INVALID),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(_) => Err("Could not read the live update cache."),
        }
    }

    pub fn save(&self, file: &Path) -> Result<()> {
        write_whole(file, &serde_json::to_vec(self).map_err(|_| STORAGE)?).map_err(|_| STORAGE)
    }

    pub fn view(&self, keys: &Keys, target: &Target) -> Result<View> {
        let checked = |s: &Signed| {
            let patch = s.open(keys, target)?;
            if patch.share <= target.place || patch.revision > self.highest { return Err(INVALID); }
            Ok(patch)
        };
        let active = self.current.as_ref().map(checked).transpose()?;
        let previous = self.previous.as_ref().and_then(|s| checked(s).ok()).map(|p| p.revision);
        Ok(View { active, highest: self.highest, rolled_back: self.rolled_back, previous })
    }

    pub fn accept(&mut self, signed: Signed, keys: &Keys, target: &Target) -> Result<bool> {
        let patch = signed.open(keys, target)?;
        if patch.revision < self.highest { return Err("The live update is older than one already seen."); }
        if patch.revision == self.highest { return Ok(false); }
        self.highest = patch.revision;
        if target.place < patch.share {
            self.previous = self.current.replace(signed);
            self.rolled_back = false;
        }
        Ok(true)
    }

    pub fn rollback(&mut self) {
        self.current = self.previous.take();
        self.rolled_back = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::HybridSecretKey;
    use serde_json::json;

    #[test]
    fn signed_stages_cache_and_rollback() {
        let key = HybridSecretKey::generate();
        let keys = key.keys();
        let mut t = Target { beta: true, platform: "android-aarch64".into(), build: 41, place: 10 };
        let sign = |revision, share, payload: serde_json::Value| {
            let body = json!({"kind":"lumen-live","v":1,"channel":"beta","platform":"android-aarch64",
                "build":41,"revision":revision,"share":share,"notes":"Test","payload":payload}).to_string();
            let (sig, pq) = key.sign(Label::Live, &sha256(body.as_bytes()), "");
            Signed { body, sig, pq }
        };
        let first = sign(1, 11, json!({"motion":"linear","accentDark":"#abcdef"}));
        let mut cache = Cache::default();
        t.beta = false;
        assert!(first.open(&keys, &t).is_err());
        t.beta = true;
        t.build = 42;
        assert!(first.open(&keys, &t).is_err());
        t.build = 41;
        t.platform = "ios-aarch64".into();
        assert!(first.open(&keys, &t).is_err());
        t.platform = "android-aarch64".into();
        let mut bad = first.clone();
        bad.pq.clear();
        assert!(bad.open(&keys, &t).is_err());
        assert!(cache.accept(sign(1, 100, json!({"script":"bad"})), &keys, &t).is_err());
        cache.accept(first.clone(), &keys, &t).unwrap();
        cache.accept(sign(2, 10, json!({})), &keys, &t).unwrap();
        assert_eq!(cache.view(&keys, &t).unwrap().active.unwrap().revision, 1);
        let last = sign(3, 100, json!({"aboutLines":1}));
        cache.accept(last.clone(), &keys, &t).unwrap();
        assert_eq!(cache.view(&keys, &t).unwrap().previous, Some(1));
        cache.rollback();
        let mut restored: Cache = serde_json::from_slice(&serde_json::to_vec(&cache).unwrap()).unwrap();
        assert!(!restored.accept(last, &keys, &t).unwrap());
        assert!(restored.accept(first, &keys, &t).is_err());
        assert_eq!(restored.view(&keys, &t).unwrap().active.unwrap().revision, 1);
        restored.current.as_mut().unwrap().body.push(' ');
        assert!(restored.view(&keys, &t).is_err());
        restored.rollback();
        assert!(restored.view(&keys, &t).unwrap().active.is_none());
    }
}
