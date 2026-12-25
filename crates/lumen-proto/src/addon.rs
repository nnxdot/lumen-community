//! Round 19 (lane addons-core): add-ons (`docs/ADDONS.md`). The manifest `lumen-addon/1`, its check (every problem
//! at once, each with its field), what a device is told of an add-on (`AddonInfo`), the `.lumen-addon` file, and the
//! params, replies and events of the methods of ADDONS.md §4. The app's mirror is `app/src/lib/addons/types.ts`.
//!
//! The check also holds an add-on's screens to the theme that is on (ADDONS.md Amendment 1, item 2): its CSS (`.css`
//! files, `<style>` blocks and `style` attributes in `.html`) never names a literal colour, a font that isn't one of
//! the theme's, or a corner that isn't built from `var(--radius)`, and never imports or brings fonts; an SVG's fill and
//! stroke are `currentColor` or a `var(--…)`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::*;

pub const ADDON_FORMAT: &str = "lumen-addon/1";
pub const ADDON_FILE_FORMAT: &str = "lumen-addon-file/1";
/// The manifest's own file in a bundle.
pub const ADDON_MANIFEST_FILE: &str = "addon.json";

// ADDONS.md §1.9: the caps.
pub const ADDON_BUNDLE_BYTES: usize = 5 * 1024 * 1024;
pub const ADDON_FILE_BYTES: usize = 2 * 1024 * 1024;
pub const ADDON_FILES_MOST: usize = 200;
pub const ADDON_STORAGE_BYTES: usize = 1024 * 1024;
pub const ADDONS_MOST: usize = 50;
pub const ADDON_FETCH_ANSWER_BYTES: usize = 4 * 1024 * 1024;
pub const ADDON_FETCH_SECS: u64 = 15;
pub const ADDON_FETCH_PER_MINUTE: usize = 30;
pub const ADDON_HOOK_PER_MINUTE: usize = 10;
/// A request's body through the proxy (not in the contract; the file cap).
pub const ADDON_FETCH_BODY_BYTES: usize = 2 * 1024 * 1024;

pub const ADDON_ID_CHARS: usize = 40;
pub const ADDON_NAME_CHARS: usize = 40;
pub const ADDON_DESCRIPTION_CHARS: usize = 300;
pub const ADDON_PARTS_MOST: usize = 40;
pub const ADDON_CARD_HEIGHT: u32 = 600;
pub const ADDON_CARD_HEIGHT_GROWN: u32 = 1200;
pub const ADDON_BADGE_EVERY: u32 = 60;
pub const ADDON_USAGE_EVERY: u32 = 300;
pub const ADDON_HOSTS_MOST: usize = 20;
pub const ADDON_SECRETS_MOST: usize = 20;
/// A secret's value (a token): at most this many bytes.
pub const ADDON_SECRET_BYTES: usize = 8 * 1024;
/// A storage key's characters.
pub const ADDON_STORAGE_KEY_CHARS: usize = 200;

/// The file kinds a bundle may hold (ADDONS.md §2).
pub const ADDON_FILE_KINDS: &[&str] = &["html", "js", "css", "png", "svg", "webp", "woff2", "json", "md"];

string_enum!(
    /// Who made it (ADDONS.md §1.7). Set by the engine, never by the file.
    AddonOrigin { Mine = "mine", Agent = "agent", Imported = "imported" }
);

string_enum!(
    AddonPartKind {
        Pane = "pane", Card = "card", Command = "command", Template = "template", Badge = "badge", Usage = "usage",
        Hook = "hook", Tools = "tools", NotifyAction = "notify-action", Share = "share", Look = "look",
    }
);

string_enum!(
    /// Where a part shows: a computer, a phone, the Fold open and tablets, or everywhere.
    AddonOn { Computer = "computer", Phone = "phone", Fold = "fold", All = "all" }
);

string_enum!(AddonPaneScope { Thread = "thread", Global = "global" });
string_enum!(AddonShareThread { Pick = "pick", New = "new" });
string_enum!(AddonThreadsPerm { Read = "read", Write = "write" });
string_enum!(AddonFileMode { Read = "read", Write = "write" });
string_enum!(AddonCreditFor { Font = "font", Icons = "icons", Picture = "picture", Code = "code" });
string_enum!(AddonTone { Ok = "ok", Warn = "warn", Bad = "bad", Info = "info" });

/// What starts a hook (and a notify-action's `when`).
pub const ADDON_WHENS: &[&str] = &[
    "turn.finished",
    "turn.failed",
    "request.waiting",
    "question.waiting",
    "thread.message",
    "file.changed",
    "log.line",
    "schedule",
];

/// One credit (the theme file's, plus `for: "code"`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonCredit {
    #[serde(rename = "for")]
    pub for_: AddonCreditFor,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub licence: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub link: String,
}

/// A hook's `match`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonMatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cron: Option<String>,
}

/// A tools part's `agents`: `"all"` or a list of agent ids.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(untagged)]
pub enum AddonAgents {
    List(Vec<String>),
    All(String),
}

/// One part (ADDONS.md §3.1). One struct for every kind: each kind reads the fields its row names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonPart {
    pub kind: AddonPartKind,
    pub id: String,
    #[serde(default = "on_all", skip_serializing_if = "is_on_all")]
    pub on: Vec<AddonOn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// pane, card: the html file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<AddonPaneScope>,
    /// card: initial px, at most 600.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// command: its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// The logic function that answers for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handler: Option<String>,
    /// template: its text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// badge, usage: seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every: Option<u32>,
    /// usage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// hook, notify-action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    #[serde(default, rename = "match", skip_serializing_if = "Option::is_none")]
    pub match_: Option<AddonMatch>,
    /// tools.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agents: Option<AddonAgents>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bots: Option<bool>,
    /// share.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<AddonShareThread>,
    /// look: a `lumen-theme/1` file in the bundle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
}

fn on_all() -> Vec<AddonOn> {
    vec![AddonOn::All]
}

fn is_on_all(v: &Vec<AddonOn>) -> bool {
    v.as_slice() == [AddonOn::All]
}

impl AddonPart {
    /// Whether it shows on a device of this kind.
    pub fn shows_on(&self, device: AddonOn) -> bool {
        self.on.iter().any(|o| *o == AddonOn::All || *o == device)
    }

    /// It runs the add-on's logic (ADDONS.md §3.1's last column).
    pub fn needs_logic(&self) -> bool {
        match self.kind {
            AddonPartKind::Command => self.handler.is_some(),
            AddonPartKind::Badge
            | AddonPartKind::Usage
            | AddonPartKind::Hook
            | AddonPartKind::Tools
            | AddonPartKind::NotifyAction => true,
            _ => false,
        }
    }
}

/// A files grant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonFilesPerm {
    pub project: String,
    pub path: String,
    pub mode: AddonFileMode,
}

/// What an add-on asks for, or was granted (ADDONS.md §3.2).
///
/// `logic` is this lane's addition to the contract: an add-on whose manifest names `logic` asks for it, and its logic
/// runs only once it is granted (a `mine` or `agent` add-on gets it with Allow; an `imported` one only when she grants
/// it on its page, ADDONS.md §1.7).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonPermissions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threads: Option<AddonThreadsPerm>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub net: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<AddonFilesPerm>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub commands: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub notify: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub secrets: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub logic: bool,
}

impl AddonPermissions {
    pub fn is_empty(&self) -> bool {
        *self == AddonPermissions::default()
    }

    /// Reads threads at least.
    pub fn threads_read(&self) -> bool {
        matches!(self.threads, Some(AddonThreadsPerm::Read | AddonThreadsPerm::Write))
    }

    pub fn threads_write(&self) -> bool {
        self.threads == Some(AddonThreadsPerm::Write)
    }

    /// Everything `other` holds is in this one.
    pub fn covers(&self, other: &AddonPermissions) -> bool {
        other.minus(self).is_empty()
    }

    /// What `self` holds that `other` doesn't, as one-permission names ([`AddonPermissions::one`]): `threads:write`,
    /// `net:api.vercel.com`, `files:<project>:<path>:<mode>`, `commands`, `notify`, `secrets:NAME`, `events:<when>`,
    /// `logic`.
    pub fn minus(&self, other: &AddonPermissions) -> Vec<String> {
        let mut out = Vec::new();
        match (self.threads, other.threads) {
            (Some(AddonThreadsPerm::Write), Some(AddonThreadsPerm::Write)) => {}
            (Some(AddonThreadsPerm::Write), _) => out.push("threads:write".into()),
            (Some(AddonThreadsPerm::Read), None) => out.push("threads:read".into()),
            _ => {}
        }
        for h in &self.net {
            if !other.net.iter().any(|o| o.eq_ignore_ascii_case(h)) {
                out.push(format!("net:{h}"));
            }
        }
        for f in &self.files {
            let held = other.files.iter().any(|o| {
                o.project == f.project && o.path == f.path && (o.mode == f.mode || o.mode == AddonFileMode::Write)
            });
            if !held {
                out.push(format!("files:{}:{}:{}", f.project, f.path, f.mode.as_str()));
            }
        }
        if self.commands && !other.commands {
            out.push("commands".into());
        }
        if self.notify && !other.notify {
            out.push("notify".into());
        }
        for s in &self.secrets {
            if !other.secrets.contains(s) {
                out.push(format!("secrets:{s}"));
            }
        }
        for e in &self.events {
            if !other.events.contains(e) {
                out.push(format!("events:{e}"));
            }
        }
        if self.logic && !other.logic {
            out.push("logic".into());
        }
        out
    }

    /// Only what both hold.
    pub fn and(&self, other: &AddonPermissions) -> AddonPermissions {
        AddonPermissions {
            threads: match (self.threads, other.threads) {
                (Some(AddonThreadsPerm::Write), Some(AddonThreadsPerm::Write)) => Some(AddonThreadsPerm::Write),
                (Some(_), Some(_)) => Some(AddonThreadsPerm::Read),
                _ => None,
            },
            net: self.net.iter().filter(|h| other.net.iter().any(|o| o.eq_ignore_ascii_case(h))).cloned().collect(),
            files: self
                .files
                .iter()
                .filter_map(|f| {
                    let o = other.files.iter().find(|o| o.project == f.project && o.path == f.path)?;
                    let mode = if f.mode == AddonFileMode::Write && o.mode == AddonFileMode::Write {
                        AddonFileMode::Write
                    } else {
                        AddonFileMode::Read
                    };
                    Some(AddonFilesPerm { mode, ..f.clone() })
                })
                .collect(),
            commands: self.commands && other.commands,
            notify: self.notify && other.notify,
            secrets: self.secrets.iter().filter(|s| other.secrets.contains(s)).cloned().collect(),
            events: self.events.iter().filter(|e| other.events.contains(e)).cloned().collect(),
            logic: self.logic && other.logic,
        }
    }

    /// Both together.
    pub fn or(&self, other: &AddonPermissions) -> AddonPermissions {
        let mut out = self.clone();
        out.threads = match (self.threads, other.threads) {
            (Some(AddonThreadsPerm::Write), _) | (_, Some(AddonThreadsPerm::Write)) => Some(AddonThreadsPerm::Write),
            (Some(_), _) | (_, Some(_)) => Some(AddonThreadsPerm::Read),
            _ => None,
        };
        for h in &other.net {
            if !out.net.iter().any(|o| o.eq_ignore_ascii_case(h)) {
                out.net.push(h.clone());
            }
        }
        for f in &other.files {
            match out.files.iter_mut().find(|o| o.project == f.project && o.path == f.path) {
                Some(o) if f.mode == AddonFileMode::Write => o.mode = AddonFileMode::Write,
                Some(_) => {}
                None => out.files.push(f.clone()),
            }
        }
        out.commands |= other.commands;
        out.notify |= other.notify;
        for s in &other.secrets {
            if !out.secrets.contains(s) {
                out.secrets.push(s.clone());
            }
        }
        for e in &other.events {
            if !out.events.contains(e) {
                out.events.push(e.clone());
            }
        }
        out.logic |= other.logic;
        out
    }

    /// The permission a one-permission name ([`AddonPermissions::minus`]) stands for, taken from `asked`
    /// (`threads`, `net`, `files`, `secrets` and `events` alone mean all of that kind it asked for).
    pub fn one(asked: &AddonPermissions, name: &str) -> Option<AddonPermissions> {
        let (kind, rest) = match name.split_once(':') {
            Some((k, r)) => (k, Some(r)),
            None => (name, None),
        };
        let mut p = AddonPermissions::default();
        match (kind, rest) {
            ("threads", None) => p.threads = asked.threads,
            ("threads", Some("read")) => p.threads = asked.threads.map(|_| AddonThreadsPerm::Read),
            ("threads", Some("write")) => p.threads = asked.threads.filter(|t| *t == AddonThreadsPerm::Write),
            ("net", None) => p.net = asked.net.clone(),
            ("net", Some(h)) => p.net = asked.net.iter().filter(|x| x.eq_ignore_ascii_case(h)).cloned().collect(),
            ("files", None) => p.files = asked.files.clone(),
            ("files", Some(r)) => {
                p.files = asked
                    .files
                    .iter()
                    .filter(|f| format!("{}:{}:{}", f.project, f.path, f.mode.as_str()) == r || format!("{}:{}", f.project, f.path) == r)
                    .cloned()
                    .collect()
            }
            ("commands", None) => p.commands = asked.commands,
            ("notify", None) => p.notify = asked.notify,
            ("secrets", None) => p.secrets = asked.secrets.clone(),
            ("secrets", Some(s)) => p.secrets = asked.secrets.iter().filter(|x| *x == s).cloned().collect(),
            ("events", None) => p.events = asked.events.clone(),
            ("events", Some(e)) => p.events = asked.events.iter().filter(|x| *x == e).cloned().collect(),
            ("logic", None) => p.logic = asked.logic,
            _ => return None,
        }
        (!p.is_empty()).then_some(p)
    }

    /// How many single permissions it holds (each host, path, secret and event one).
    pub fn count(&self) -> usize {
        self.minus(&AddonPermissions::default()).len()
    }
}

/// The manifest, `lumen-addon/1` (ADDONS.md §3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonManifest {
    pub format: String,
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub licence: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub credits: Vec<AddonCredit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logic: Option<String>,
    pub parts: Vec<AddonPart>,
    #[serde(default, skip_serializing_if = "AddonPermissions::is_empty")]
    pub permissions: AddonPermissions,
}

impl AddonManifest {
    /// What it asks for: its permissions, the events its hooks and notify-actions imply, and `logic` when it has some.
    pub fn asked(&self) -> AddonPermissions {
        let mut p = self.permissions.clone();
        p.logic = false;
        for part in &self.parts {
            if matches!(part.kind, AddonPartKind::Hook | AddonPartKind::NotifyAction)
                && let Some(w) = &part.when
                && !p.events.contains(w)
            {
                p.events.push(w.clone());
            }
        }
        if self.logic.is_some() {
            p.logic = true;
        }
        p
    }

    /// The part kinds it has, each once, in the table's order.
    pub fn kinds(&self) -> Vec<AddonPartKind> {
        let mut k: Vec<AddonPartKind> = Vec::new();
        for p in &self.parts {
            if !k.contains(&p.kind) {
                k.push(p.kind);
            }
        }
        k
    }

    pub fn part(&self, id: &str) -> Option<&AddonPart> {
        self.parts.iter().find(|p| p.id == id)
    }
}

/// What the screens-only rule gives an `imported` add-on (ADDONS.md §1.7): a part with no logic that needs no
/// permission. Everything else waits for her grant.
pub fn screens_only(p: &AddonPart) -> bool {
    matches!(
        p.kind,
        AddonPartKind::Pane | AddonPartKind::Card | AddonPartKind::Command | AddonPartKind::Template | AddonPartKind::Look
    ) && !p.needs_logic()
}

/// What a part needs granted before it runs, or why it is inactive: `None` when everything is granted.
pub fn part_inactive(m: &AddonManifest, p: &AddonPart, granted: &AddonPermissions) -> Option<String> {
    if p.needs_logic() && !granted.logic {
        return Some("logic".into());
    }
    match p.kind {
        AddonPartKind::Hook | AddonPartKind::NotifyAction => {
            if let Some(w) = &p.when
                && !granted.events.contains(w)
            {
                return Some(format!("events:{w}"));
            }
            if p.kind == AddonPartKind::NotifyAction && !granted.notify {
                return Some("notify".into());
            }
        }
        AddonPartKind::Share | AddonPartKind::Command | AddonPartKind::Template => {}
        _ => {}
    }
    let _ = m;
    None
}

/// One problem: the field it is in (`parts[2].entry`, `files.logic.js`) and what is wrong, in words an agent can act on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonProblem {
    pub field: String,
    pub problem: String,
}

fn problem(field: impl Into<String>, p: impl Into<String>) -> AddonProblem {
    AddonProblem { field: field.into(), problem: p.into() }
}

/// What a device is told of one part: every field of the part as the manifest gives it (so a device never needs
/// `addon.files` to read the manifest), and whether it runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonPartInfo {
    #[serde(flatten)]
    pub part: AddonPart,
    pub active: bool,
    /// Why it is inactive: the permission it waits for (`logic`, `events:turn.finished`, `notify`), `off`, or `held`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// A new version kept back until she allows what it adds (ADDONS.md §1.8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonHeld {
    pub version: String,
    pub hash: String,
    /// What the held version asks for, so Allow can grant it.
    pub asked: AddonPermissions,
    /// What is new: one-permission names (`net:api.vercel.com`) and `part:<kind>` for each new part kind.
    pub adds: Vec<String>,
}

/// What a device is told of an add-on (`addons.list`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonInfo {
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub project: Option<Id>,
    #[serde(default, skip_serializing_if="BTreeMap::is_empty")]
    pub history: BTreeMap<String,String>,
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub licence: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub credits: Vec<AddonCredit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub origin: AddonOrigin,
    pub hash: String,
    pub parts: Vec<AddonPartInfo>,
    pub asked: AddonPermissions,
    pub granted: AddonPermissions,
    pub enabled: bool,
    /// Her paired devices, each with its name and whether the add-on is on there.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub devices: BTreeMap<String, AddonDeviceOn>,
    /// It has logic (a logic.js that runs on the computer).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub logic: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<AddonHeld>,
    /// This lane's addition: the names of the secrets she has set (never a value), so its page can say which are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub secrets_set: Vec<String>,
    pub installed_at: Time,
    pub updated_at: Time,
}

/// One device's on/off for an add-on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonDeviceOn {
    pub name: String,
    pub on: bool,
}

/// A `.lumen-addon` file (ADDONS.md §2): the manifest and every file as base64.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonFile {
    pub format: String,
    pub manifest: Value,
    pub files: BTreeMap<String, String>,
}

/// The install card: a pending of kind `addon` in a thread (ADDONS.md §4 `addon.write`, §8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonPending {
    pub id: Id,
    pub thread_id: Id,
    pub at: Time,
    pub addon_id: String,
    pub name: String,
    pub version: String,
    pub hash: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub parts: Vec<AddonPartInfo>,
    pub asked: AddonPermissions,
    /// An update of an add-on she has: the version it would replace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// What the update adds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adds: Vec<String>,
    /// The new version as `addons.list` would give it, nothing granted (lane addons-manage draws the card from it).
    pub addon: Box<AddonInfo>,
}

// -------------------------------------------------------------------------------------------------------------------
// Methods' params and replies (ADDONS.md §4)

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonsListReply {
    pub addons: Vec<AddonInfo>,
    /// The calling device's own id (left out on the computer itself).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonFilesParams {
    pub id: String,
    pub hash: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonFilesReply {
    /// path → base64. Includes `addon.json`.
    pub files: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonCheckParams {
    pub manifest: Value,
    /// path → base64.
    #[serde(default)]
    pub files: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonCheckReply {
    pub ok: bool,
    pub problems: Vec<AddonProblem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonInstallParams {
    /// A `.lumen-addon` file: the object, or its text.
    pub file: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonReply {
    pub addon: AddonInfo,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonWriteParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
    pub manifest: Value,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonWriteReply {
    /// The install card's id; left out when an update with nothing new went in at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_id: Option<Id>,
    /// An update that went in at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addon: Option<AddonInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonAllowParams {
    pub id: String,
    pub version: String,
    #[serde(default)]
    pub grant: AddonPermissions,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonEnableParams {
    pub id: String,
    pub enabled: bool,
    /// A device's id, or `"all"`; left out: the add-on itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonRevokeParams {
    pub id: String,
    /// A one-permission name (`net:api.vercel.com`), or a kind for all of it (`net`).
    pub permission: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonExportReply {
    pub file: AddonFile,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonSecretParams {
    pub id: String,
    pub name: String,
    /// `""` takes it away.
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonCallParams {
    pub id: String,
    pub handler: String,
    #[serde(default)]
    pub args: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonFetchParams {
    pub id: String,
    pub url: String,
    #[serde(default = "get")]
    pub method: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    /// The request's body as base64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}

fn get() -> String {
    "GET".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonFetchReply {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    /// base64.
    pub body: String,
}

string_enum!(AddonStorageOp { Get = "get", Set = "set", Delete = "delete", List = "list" });

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonStorageParams {
    pub id: String,
    pub op: AddonStorageOp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonStorageReply {
    /// get: the value (left out when there is none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    /// list: the keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keys: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonPostParams {
    pub id: String,
    pub thread_id: Id,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonPostReply {
    pub entry_id: Id,
}

/// Amendment 2: one of Lumen's own examples (`addons.examples`), as its card would show it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonExample {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub licence: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub credits: Vec<AddonCredit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub parts: Vec<AddonPartInfo>,
    pub asked: AddonPermissions,
    /// One of that id is installed here (its version may differ).
    pub installed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonExamplesReply {
    pub examples: Vec<AddonExample>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonExampleParams {
    pub id: String,
    /// The thread to put the install card in; left out (Settings → Add-ons), the card is returned to be shown there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonExampleReply {
    /// The card (a `Pending` of type `addon`).
    pub pending: Pending,
}

/// Amendment 2: `addon.remove`'s params.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonRemoveParams {
    pub id: String,
    /// Keep the themes its look parts put in the theme store (the default); false takes them away too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_looks: Option<bool>,
}

/// A thread as an add-on with `threads: read` is told of it (`addon.threads`, `addon.thread`; the bridge's
/// `thread.current()` and `threads.list()`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonThreadItem {
    pub id: Id,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_name: Option<String>,
    pub agent_id: String,
    pub agent_name: String,
    pub run: RunState,
    pub created_at: Time,
    pub updated_at: Time,
    pub done: bool,
    /// What it needs of her, as her row says it (round 19 addfix: Standup's Stuck reads it).
    pub attention: Attention,
    /// Its change since it began, when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<ChangeCount>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonThreadsParams {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonThreadsReply {
    pub threads: Vec<AddonThreadItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonThreadParams {
    pub id: String,
    pub thread_id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonThreadReply {
    pub thread: AddonThreadItem,
    /// Its newest entries, oldest first (at most 200).
    pub entries: Vec<Entry>,
}

/// A message posted by an add-on (`addon.post`): a notice `addon-note` with this. It never reaches an agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonNote {
    pub addon_id: String,
    pub name: String,
    pub text: String,
}

/// The most characters of an add-on's message in a thread.
pub const ADDON_NOTE_CHARS: usize = 8_000;

// Events (ADDONS.md §4)

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonsEvent {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonBadgeEvent {
    pub addon_id: String,
    pub thread_id: Id,
    /// `""`: none now.
    pub text: String,
    pub tone: AddonTone,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonUsageEvent {
    pub addon_id: String,
    pub part_id: String,
    pub used: f64,
    pub limit: f64,
    pub unit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<Time>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonNotifyAction {
    pub part_id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonNotifyEvent {
    pub addon_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_id: Option<String>,
    pub title: String,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
    #[serde(default)]
    pub actions: Vec<AddonNotifyAction>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AddonSayEvent {
    pub addon_id: String,
    pub part_id: String,
    pub data: Value,
}

/// `EngineInfo.features`: add-ons.
pub const FEATURE_ADDONS: &str = "addons";

// -------------------------------------------------------------------------------------------------------------------
// The check

fn plain(s: &str, most: usize) -> bool {
    s.chars().count() <= most && !s.chars().any(char::is_control)
}

fn id_ok(s: &str, most: usize) -> bool {
    !s.is_empty() && s.len() <= most && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// `MAJOR.MINOR.PATCH` with an optional `-pre` and `+build` (semver).
pub fn semver_ok(v: &str) -> bool {
    let core = v.split(['-', '+']).next().unwrap_or("");
    let rest = &v[core.len()..];
    let nums: Vec<&str> = core.split('.').collect();
    nums.len() == 3
        && nums.iter().all(|n| !n.is_empty() && n.len() <= 9 && n.chars().all(|c| c.is_ascii_digit()) && (n.len() == 1 || !n.starts_with('0')))
        && v.len() <= 64
        && rest.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
}

/// Semver order of two versions that pass [`semver_ok`] (pre-release lower than its release; build ignored).
pub fn semver_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    fn parts(v: &str) -> ([u64; 3], Option<&str>) {
        let v = v.split('+').next().unwrap_or(v);
        let (core, pre) = match v.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (v, None),
        };
        let mut n = [0u64; 3];
        for (i, x) in core.split('.').take(3).enumerate() {
            n[i] = x.parse().unwrap_or(0);
        }
        (n, pre)
    }
    let (na, pa) = parts(a);
    let (nb, pb) = parts(b);
    na.cmp(&nb).then(match (pa, pb) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (Some(_), None) => std::cmp::Ordering::Less,
        (Some(x), Some(y)) => x.cmp(y),
    })
}

fn licence_ok(l: &str) -> bool {
    l.chars().count() <= 64 && l.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | ' ' | '(' | ')'))
}

fn link_ok(l: &str) -> bool {
    l.is_empty() || (l.starts_with("https://") && l.len() <= 300 && !l.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | '\'' | '\\')))
}

/// A path inside a bundle: relative, `/` between parts, no `..`, `.` or empty part, no backslash, a known kind.
pub fn bundle_path_ok(p: &str) -> Result<(), String> {
    if p.is_empty() || p.len() > 200 {
        return Err("a path of 1 to 200 characters".into());
    }
    if p.starts_with('/') || p.contains('\\') || p.contains(':') || p.chars().any(|c| c.is_control()) {
        return Err("a relative path with / between its parts (no \\, no :, not starting with /)".into());
    }
    if p.split('/').any(|s| s.is_empty() || s == "." || s == ".." || s.starts_with('.')) {
        return Err("no empty, . or .. part, and no part starting with a dot".into());
    }
    if !p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '-' | '_')) {
        return Err("letters, digits, - _ . and / only".into());
    }
    let ext = p.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    if !ADDON_FILE_KINDS.contains(&ext) {
        return Err(format!("a file of one of these kinds: {}", ADDON_FILE_KINDS.join(", ")));
    }
    Ok(())
}

fn ext(p: &str) -> &str {
    p.rsplit_once('.').map(|(_, e)| e).unwrap_or("")
}

/// A `net` host: a name (not an address), `*.` once at the front at most, and at least two labels after it.
pub fn net_host_ok(h: &str) -> bool {
    let h = h.to_ascii_lowercase();
    let name = h.strip_prefix("*.").unwrap_or(&h);
    let labels: Vec<&str> = name.split('.').collect();
    !name.is_empty()
        && h.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(|l| !l.is_empty() && l.len() <= 63 && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !l.starts_with('-') && !l.ends_with('-'))
        // Not an address: the last label of a name is never all digits.
        && !labels.last().unwrap().chars().all(|c| c.is_ascii_digit())
        && !matches!(name, "localhost" | "local" | "internal" | "home.arpa")
        && !name.ends_with(".localhost")
        && !name.ends_with(".local")
        && !name.ends_with(".internal")
        && !name.ends_with(".home.arpa")
        && !name.ends_with(".lan")
        // `*.com`: a wildcard over a whole top-level name says nothing.
        && !(h.starts_with("*.") && labels.len() < 2)
}

/// Whether `host` is one of the hosts granted (`*.sentry.io` takes `a.sentry.io` and `b.a.sentry.io`, not
/// `sentry.io`).
pub fn net_host_granted(granted: &[String], host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    granted.iter().any(|g| {
        let g = g.to_ascii_lowercase();
        match g.strip_prefix("*.") {
            Some(base) => host.ends_with(&format!(".{base}")),
            None => host == g,
        }
    })
}

/// A secret's name: like an environment variable's.
pub fn secret_name_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && !s.starts_with(|c: char| c.is_ascii_digit())
}

/// A logic function's name: a JavaScript identifier of plain letters.
fn handler_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
        && !s.starts_with(|c: char| c.is_ascii_digit())
}

fn cron_ok(c: &str) -> bool {
    let f: Vec<&str> = c.split_whitespace().collect();
    f.len() == 5 && f.iter().all(|x| x.chars().all(|c| c.is_ascii_digit() || matches!(c, '*' | '/' | ',' | '-')))
}

fn str_field<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

/// Every problem with a manifest and its files, at once (ADDONS.md §2, §3, and Amendment 1's theme rules). Empty: it
/// passes. Nothing is saved. `files` holds the bundle's files by path (the manifest may be among them as
/// `addon.json`; it is not checked twice).
pub fn check_addon(manifest: &Value, files: &BTreeMap<String, Vec<u8>>) -> Vec<AddonProblem> {
    let mut out = Vec::new();
    let Some(m) = manifest.as_object() else {
        return vec![problem("manifest", "the manifest must be a JSON object (the addon.json file).")];
    };
    // Fields this version doesn't know are refused: a typo would otherwise be lost silently.
    const KNOWN: &[&str] = &[
        "format", "id", "name", "version", "description", "author", "licence", "credits", "icon", "logic", "parts",
        "permissions",
    ];
    for k in m.keys() {
        if !KNOWN.contains(&k.as_str()) {
            out.push(problem(k.clone(), format!("{k} is not a manifest field; the fields are {}.", KNOWN.join(", "))));
        }
    }
    if str_field(manifest, "format") != Some(ADDON_FORMAT) {
        out.push(problem("format", format!("format must be \"{ADDON_FORMAT}\".")));
    }
    match str_field(manifest, "id") {
        Some(id) if id_ok(id, ADDON_ID_CHARS) && id.len() >= 2 => {}
        _ => out.push(problem("id", format!("id must be 2 to {ADDON_ID_CHARS} of a-z, 0-9 and -."))),
    }
    match str_field(manifest, "name") {
        Some(n) if !n.trim().is_empty() && plain(n, ADDON_NAME_CHARS) => {}
        _ => out.push(problem("name", format!("name must be 1 to {ADDON_NAME_CHARS} characters of plain text."))),
    }
    match str_field(manifest, "version") {
        Some(v) if semver_ok(v) => {}
        _ => out.push(problem("version", "version must be a semver version such as \"1.0.0\".")),
    }
    for (k, most) in [("description", ADDON_DESCRIPTION_CHARS), ("author", 60)] {
        match m.get(k) {
            None => {}
            Some(Value::String(s)) if plain(s, most) => {}
            _ => out.push(problem(k, format!("{k} must be at most {most} characters of plain text."))),
        }
    }
    match m.get("licence") {
        None => {}
        Some(Value::String(l)) if licence_ok(l) => {}
        _ => out.push(problem("licence", "licence must be an SPDX name such as MIT or Apache-2.0.")),
    }
    match m.get("credits") {
        None => {}
        Some(Value::Array(cs)) => {
            if cs.len() > 30 {
                out.push(problem("credits", "credits has more than 30 entries."));
            }
            for (i, c) in cs.iter().enumerate().take(30) {
                let f = format!("credits[{i}]");
                if !matches!(str_field(c, "for"), Some("font" | "icons" | "picture" | "code")) {
                    out.push(problem(format!("{f}.for"), "for must be font, icons, picture or code."));
                }
                match str_field(c, "name") {
                    Some(n) if !n.trim().is_empty() && plain(n, 80) => {}
                    _ => out.push(problem(format!("{f}.name"), "name must be 1 to 80 characters of plain text.")),
                }
                if !str_field(c, "author").is_none_or(|a| plain(a, 80)) {
                    out.push(problem(format!("{f}.author"), "author must be at most 80 characters of plain text."));
                }
                if !str_field(c, "licence").is_none_or(licence_ok) {
                    out.push(problem(format!("{f}.licence"), "licence must be an SPDX name such as OFL-1.1."));
                }
                if !str_field(c, "link").is_none_or(link_ok) {
                    out.push(problem(format!("{f}.link"), "link must be empty or an https:// address."));
                }
            }
        }
        _ => out.push(problem("credits", "credits must be a list of {for, name, author, licence, link}.")),
    }
    let has = |p: &str| files.contains_key(p);
    match m.get("icon") {
        None => {}
        Some(Value::String(i)) if i.starts_with("icon:") => {
            let n = &i[5..];
            if !id_ok(n, 40) {
                out.push(problem("icon", "icon:<name> must name one of Lumen's icons (a-z, 0-9 and -)."));
            }
        }
        Some(Value::String(i)) => {
            if !matches!(ext(i), "svg" | "png" | "webp") || !has(i) {
                out.push(problem("icon", format!("icon must be an .svg, .png or .webp file in the bundle, or \"icon:<name>\"; {i} is not one.")));
            }
        }
        _ => out.push(problem("icon", "icon must be a file's path or \"icon:<name>\".")),
    }
    let logic = match m.get("logic") {
        None => None,
        Some(Value::String(l)) if ext(l) == "js" && has(l) => Some(l.clone()),
        Some(_) => {
            out.push(problem("logic", "logic must be the path of a .js file in the bundle."));
            None
        }
    };

    // Parts
    let mut ids: Vec<String> = Vec::new();
    let mut commands: Vec<String> = Vec::new();
    match m.get("parts") {
        Some(Value::Array(ps)) if !ps.is_empty() => {
            if ps.len() > ADDON_PARTS_MOST {
                out.push(problem("parts", format!("parts has {} entries; at most {ADDON_PARTS_MOST}.", ps.len())));
            }
            for (i, p) in ps.iter().enumerate().take(ADDON_PARTS_MOST) {
                check_part(&mut out, i, p, files, logic.is_some(), &mut ids, &mut commands);
            }
        }
        _ => out.push(problem("parts", "parts must be a list of at least one part.")),
    }

    // Permissions
    match m.get("permissions") {
        None => {}
        Some(p @ Value::Object(_)) => check_permissions(&mut out, p),
        Some(_) => out.push(problem("permissions", "permissions must be an object.")),
    }

    // Files
    let mut total = 0usize;
    let n = files.keys().filter(|k| *k != ADDON_MANIFEST_FILE).count();
    if n + 1 > ADDON_FILES_MOST {
        out.push(problem("files", format!("the bundle has {} files; at most {ADDON_FILES_MOST}.", n + 1)));
    }
    for (path, bytes) in files {
        total += bytes.len();
        if path == ADDON_MANIFEST_FILE {
            continue;
        }
        let f = format!("files.{path}");
        if let Err(why) = bundle_path_ok(path) {
            out.push(problem(f.clone(), format!("{path} is not a path a bundle may hold: {why}.")));
            continue;
        }
        if bytes.len() > ADDON_FILE_BYTES {
            out.push(problem(f.clone(), format!("{path} is {} bytes; a file is at most 2 MiB.", bytes.len())));
            continue;
        }
        let text_kind = matches!(ext(path), "html" | "js" | "css" | "svg" | "json" | "md");
        if text_kind && std::str::from_utf8(bytes).is_err() {
            out.push(problem(f.clone(), format!("{path} is not UTF-8 text.")));
            continue;
        }
        if let Ok(text) = std::str::from_utf8(bytes) {
            match ext(path) {
                "css" => theme_css(&mut out, &f, text),
                "html" => theme_html(&mut out, &f, text),
                "svg" => theme_svg(&mut out, &f, text),
                "json" if serde_json::from_str::<Value>(text).is_err() => {
                    out.push(problem(f, format!("{path} is not JSON.")))
                }
                _ => {}
            }
        }
    }
    if total > ADDON_BUNDLE_BYTES {
        out.push(problem("files", format!("the bundle is {total} bytes; at most 5 MiB.")));
    }
    out
}

fn check_part(
    out: &mut Vec<AddonProblem>,
    i: usize,
    p: &Value,
    files: &BTreeMap<String, Vec<u8>>,
    has_logic: bool,
    ids: &mut Vec<String>,
    commands: &mut Vec<String>,
) {
    let f = |k: &str| format!("parts[{i}].{k}");
    let Some(o) = p.as_object() else {
        out.push(problem(format!("parts[{i}]"), "a part must be an object with kind, id and on."));
        return;
    };
    let kind = str_field(p, "kind").map(|k| serde_json::from_value::<AddonPartKind>(Value::String(k.into())).unwrap_or(AddonPartKind::Unknown));
    let Some(kind) = kind.filter(|k| *k != AddonPartKind::Unknown) else {
        out.push(problem(f("kind"), "kind must be one of pane, card, command, template, badge, usage, hook, tools, notify-action, share, look."));
        return;
    };
    match str_field(p, "id") {
        Some(id) if id_ok(id, 40) => {
            if ids.iter().any(|x| x == id) {
                out.push(problem(f("id"), format!("id {id} is used by another part; each part's id is its own.")));
            }
            ids.push(id.to_string());
        }
        _ => out.push(problem(f("id"), "id must be 1 to 40 of a-z, 0-9 and -.")),
    }
    let mut on_phone_only = true;
    match o.get("on") {
        None => on_phone_only = false,
        Some(Value::Array(on)) if !on.is_empty() => {
            for x in on {
                match x.as_str() {
                    Some("computer" | "all") => on_phone_only = false,
                    Some("phone" | "fold") => {}
                    _ => out.push(problem(f("on"), "on must list computer, phone, fold or all.")),
                }
            }
        }
        _ => out.push(problem(f("on"), "on must be a list of computer, phone, fold or all (or left out for all).")),
    }
    let fields: &[&str] = match kind {
        AddonPartKind::Pane => &["title", "entry", "icon", "scope"],
        AddonPartKind::Card => &["entry", "title", "height"],
        AddonPartKind::Command => &["name", "description", "template", "handler"],
        AddonPartKind::Template => &["title", "text"],
        AddonPartKind::Badge => &["handler", "every"],
        AddonPartKind::Usage => &["label", "handler", "every"],
        AddonPartKind::Hook => &["when", "match", "handler"],
        AddonPartKind::Tools => &["handler", "agents", "bots"],
        AddonPartKind::NotifyAction => &["title", "when", "handler"],
        AddonPartKind::Share => &["title", "prompt", "thread"],
        AddonPartKind::Look => &["theme"],
        AddonPartKind::Unknown => &[],
    };
    for k in o.keys() {
        if !matches!(k.as_str(), "kind" | "id" | "on") && !fields.contains(&k.as_str()) {
            out.push(problem(f(k), format!("a {} part has no field {k}; its fields are {}.", kind.as_str(), fields.join(", "))));
        }
    }
    let title_ok = |out: &mut Vec<AddonProblem>, k: &str, need: bool| match o.get(k) {
        None if !need => {}
        Some(Value::String(t)) if !t.trim().is_empty() && plain(t, 60) => {}
        _ => out.push(problem(f(k), format!("{k} must be 1 to 60 characters of plain text."))),
    };
    let html_ok = |out: &mut Vec<AddonProblem>| match str_field(p, "entry") {
        Some(e) if ext(e) == "html" && files.contains_key(e) => {}
        Some(e) => out.push(problem(f("entry"), format!("entry must be an .html file in the bundle; {e} is not one."))),
        None => out.push(problem(f("entry"), "entry must name the part's .html file.")),
    };
    let handler_need = |out: &mut Vec<AddonProblem>, need: bool| match o.get("handler") {
        None if !need => {}
        Some(Value::String(h)) if handler_ok(h) => {
            if !has_logic {
                out.push(problem(f("handler"), "a handler needs the add-on's logic: name a .js file as logic."));
            }
        }
        Some(_) => out.push(problem(f("handler"), "handler must be the name of a function in logic.js (letters, digits, _).")),
        None => out.push(problem(f("handler"), format!("a {} part needs a handler: the function in logic.js that answers it.", kind.as_str()))),
    };
    let template_text = |out: &mut Vec<AddonProblem>, k: &str| match o.get(k) {
        Some(Value::String(t)) if !t.is_empty() && t.chars().count() <= 8_000 => {}
        _ => out.push(problem(f(k), format!("{k} must be text of 1 to 8,000 characters."))),
    };
    let when_ok = |out: &mut Vec<AddonProblem>| match str_field(p, "when") {
        Some(w) if ADDON_WHENS.contains(&w) => {}
        _ => out.push(problem(f("when"), format!("when must be one of {}.", ADDON_WHENS.join(", ")))),
    };
    match kind {
        AddonPartKind::Pane => {
            title_ok(out, "title", true);
            html_ok(out);
            if !str_field(p, "icon").is_none_or(|i| i.starts_with("icon:") || files.contains_key(i)) {
                out.push(problem(f("icon"), "icon must be a file in the bundle or \"icon:<name>\"."));
            }
            if !matches!(o.get("scope"), None | Some(Value::String(_))) || !str_field(p, "scope").is_none_or(|s| matches!(s, "thread" | "global")) {
                out.push(problem(f("scope"), "scope must be thread or global."));
            }
        }
        AddonPartKind::Card => {
            html_ok(out);
            title_ok(out, "title", false);
            match o.get("height") {
                None => {}
                Some(h) if h.as_u64().is_some_and(|h| (20..=ADDON_CARD_HEIGHT as u64).contains(&h)) => {}
                _ => out.push(problem(f("height"), format!("height must be 20 to {ADDON_CARD_HEIGHT} (px); a card may ask to grow to {ADDON_CARD_HEIGHT_GROWN} later."))),
            }
        }
        AddonPartKind::Command => {
            match str_field(p, "name") {
                Some(n) if id_ok(n, 40) => {
                    if commands.iter().any(|c| c == n) {
                        out.push(problem(f("name"), format!("another command is named {n}.")));
                    }
                    commands.push(n.to_string());
                }
                _ => out.push(problem(f("name"), "name must be 1 to 40 of a-z, 0-9 and - (typed after /).")),
            }
            if !str_field(p, "description").is_none_or(|d| plain(d, 120)) {
                out.push(problem(f("description"), "description must be at most 120 characters of plain text."));
            }
            match (o.get("template"), o.get("handler")) {
                (Some(_), None) => template_text(out, "template"),
                (None, Some(_)) => handler_need(out, true),
                _ => out.push(problem(f("template"), "a command has either a template (text) or a handler (logic returns the text), one of the two.")),
            }
        }
        AddonPartKind::Template => {
            title_ok(out, "title", true);
            template_text(out, "text");
        }
        AddonPartKind::Badge | AddonPartKind::Usage => {
            handler_need(out, true);
            let least = if kind == AddonPartKind::Badge { ADDON_BADGE_EVERY } else { ADDON_USAGE_EVERY };
            match o.get("every") {
                None => {}
                Some(e) if e.as_u64().is_some_and(|e| e >= least as u64 && e <= 86_400) => {}
                _ => out.push(problem(f("every"), format!("every must be {least} to 86,400 (seconds)."))),
            }
            if kind == AddonPartKind::Usage {
                title_ok(out, "label", true);
            }
        }
        AddonPartKind::Hook => {
            when_ok(out);
            handler_need(out, true);
            if let Some(mt) = o.get("match") {
                match mt.as_object() {
                    Some(mo) => {
                        for (k, v) in mo {
                            if !matches!(k.as_str(), "project" | "agent" | "path" | "file" | "pattern" | "cron") || !v.is_string() {
                                out.push(problem(f("match"), format!("match.{k}: match takes project, agent, path, file, pattern and cron, each as text.")));
                            }
                        }
                        let w = str_field(p, "when").unwrap_or("");
                        if let Some(c) = mo.get("cron").and_then(Value::as_str)
                            && !cron_ok(c)
                        {
                            out.push(problem(f("match.cron"), "cron must be five fields: minute hour day month weekday."));
                        }
                        if w == "schedule" && mo.get("cron").is_none() {
                            out.push(problem(f("match.cron"), "a schedule hook needs match.cron."));
                        }
                        if let Some(pt) = mo.get("pattern").and_then(Value::as_str)
                            && pt.len() > 400
                        {
                            out.push(problem(f("match.pattern"), "pattern must be at most 400 characters."));
                        }
                    }
                    None => out.push(problem(f("match"), "match must be an object.")),
                }
            } else if str_field(p, "when") == Some("schedule") {
                out.push(problem(f("match.cron"), "a schedule hook needs match.cron."));
            }
        }
        AddonPartKind::Tools => {
            handler_need(out, false);
            if !has_logic {
                out.push(problem(f("kind"), "a tools part needs the add-on's logic (tools() and tool(name, args) in logic.js)."));
            }
            match o.get("agents") {
                None => {}
                Some(Value::String(s)) if s == "all" => {}
                Some(Value::Array(a)) if a.iter().all(Value::is_string) => {}
                _ => out.push(problem(f("agents"), "agents must be \"all\" or a list of agent ids.")),
            }
            if !matches!(o.get("bots"), None | Some(Value::Bool(_))) {
                out.push(problem(f("bots"), "bots must be true or false."));
            }
        }
        AddonPartKind::NotifyAction => {
            title_ok(out, "title", true);
            when_ok(out);
            handler_need(out, true);
        }
        AddonPartKind::Share => {
            title_ok(out, "title", true);
            template_text(out, "prompt");
            if !str_field(p, "thread").is_some_and(|t| matches!(t, "pick" | "new")) {
                out.push(problem(f("thread"), "thread must be pick or new."));
            }
            if !on_phone_only {
                out.push(problem(f("on"), "a share part shows in a phone's share sheet: on must be phone, fold or both."));
            }
        }
        AddonPartKind::Look => match str_field(p, "theme") {
            Some(t) if ext(t) == "json" && files.contains_key(t) => {
                let ok = std::str::from_utf8(&files[t]).ok().and_then(|s| serde_json::from_str::<Value>(s).ok());
                if !ok.as_ref().is_some_and(|v| v.get("format").and_then(Value::as_str) == Some("lumen-theme/1")) {
                    out.push(problem(f("theme"), format!("{t} must be a lumen-theme/1 file (THEMES.md).")));
                }
            }
            _ => out.push(problem(f("theme"), "theme must be a lumen-theme/1 .json file in the bundle.")),
        },
        AddonPartKind::Unknown => {}
    }
}

fn check_permissions(out: &mut Vec<AddonProblem>, p: &Value) {
    let o = p.as_object().expect("an object");
    for (k, v) in o {
        let f = format!("permissions.{k}");
        match k.as_str() {
            "threads" => {
                if !matches!(v.as_str(), Some("read" | "write")) {
                    out.push(problem(f, "threads must be read or write."));
                }
            }
            "net" => match v.as_array() {
                Some(a) => {
                    if a.len() > ADDON_HOSTS_MOST {
                        out.push(problem(f.clone(), format!("net names {} hosts; at most {ADDON_HOSTS_MOST}.", a.len())));
                    }
                    for (i, h) in a.iter().enumerate() {
                        match h.as_str() {
                            Some(h) if net_host_ok(h) => {}
                            _ => out.push(problem(format!("{f}[{i}]"), "each host must be a name on the internet such as api.vercel.com or *.sentry.io (https only; no address, no port, no localhost or .local name).")),
                        }
                    }
                }
                None => out.push(problem(f, "net must be a list of hosts.")),
            },
            "files" => match v.as_array() {
                Some(a) => {
                    for (i, x) in a.iter().enumerate() {
                        let ok = str_field(x, "project").is_some_and(|s| !s.is_empty() && plain(s, 120))
                            && str_field(x, "path").is_some_and(|s| !s.is_empty() && s.len() <= 200 && !s.starts_with('/') && !s.contains('\\') && !s.split('/').any(|q| q == ".."))
                            && matches!(str_field(x, "mode"), Some("read" | "write"));
                        if !ok {
                            out.push(problem(format!("{f}[{i}]"), "each must be {project: a name or *, path: a glob inside the project (no .., not starting with /), mode: read or write}."));
                        }
                    }
                }
                None => out.push(problem(f, "files must be a list of {project, path, mode}.")),
            },
            "commands" | "notify" => {
                if !v.is_boolean() {
                    out.push(problem(f, format!("{k} must be true or false.")));
                }
            }
            "secrets" => match v.as_array() {
                Some(a) => {
                    if a.len() > ADDON_SECRETS_MOST {
                        out.push(problem(f.clone(), format!("at most {ADDON_SECRETS_MOST} secrets.")));
                    }
                    for (i, s) in a.iter().enumerate() {
                        if !s.as_str().is_some_and(secret_name_ok) {
                            out.push(problem(format!("{f}[{i}]"), "a secret's name is like an environment variable's: A-Z, 0-9 and _ (VERCEL_TOKEN)."));
                        }
                    }
                }
                None => out.push(problem(f, "secrets must be a list of names.")),
            },
            "events" => match v.as_array() {
                Some(a) => {
                    for (i, e) in a.iter().enumerate() {
                        if !e.as_str().is_some_and(|e| ADDON_WHENS.contains(&e)) {
                            out.push(problem(format!("{f}[{i}]"), format!("an event is one of {}.", ADDON_WHENS.join(", "))));
                        }
                    }
                }
                None => out.push(problem(f, "events must be a list.")),
            },
            "logic" => out.push(problem(f, "logic is asked for by naming a logic file at the top of the manifest, not here.")),
            _ => out.push(problem(f, format!("{k} is not a permission; they are threads, net, files, commands, notify, secrets and events."))),
        }
    }
}

// -------------------------------------------------------------------------------------------------------------------
// The theme rules for an add-on's screens (ADDONS.md Amendment 1, item 2)

/// CSS's named colours (and the system colours), which a screen may not use: the theme's tokens instead.
const NAMED_COLOURS: &[&str] = &[
    "aliceblue", "antiquewhite", "aqua", "aquamarine", "azure", "beige", "bisque", "black", "blanchedalmond", "blue",
    "blueviolet", "brown", "burlywood", "cadetblue", "chartreuse", "chocolate", "coral", "cornflowerblue", "cornsilk",
    "crimson", "cyan", "darkblue", "darkcyan", "darkgoldenrod", "darkgray", "darkgreen", "darkgrey", "darkkhaki",
    "darkmagenta", "darkolivegreen", "darkorange", "darkorchid", "darkred", "darksalmon", "darkseagreen",
    "darkslateblue", "darkslategray", "darkslategrey", "darkturquoise", "darkviolet", "deeppink", "deepskyblue",
    "dimgray", "dimgrey", "dodgerblue", "firebrick", "floralwhite", "forestgreen", "fuchsia", "gainsboro", "ghostwhite",
    "gold", "goldenrod", "gray", "green", "greenyellow", "grey", "honeydew", "hotpink", "indianred", "indigo", "ivory",
    "khaki", "lavender", "lavenderblush", "lawngreen", "lemonchiffon", "lightblue", "lightcoral", "lightcyan",
    "lightgoldenrodyellow", "lightgray", "lightgreen", "lightgrey", "lightpink", "lightsalmon", "lightseagreen",
    "lightskyblue", "lightslategray", "lightslategrey", "lightsteelblue", "lightyellow", "lime", "limegreen", "linen",
    "magenta", "maroon", "mediumaquamarine", "mediumblue", "mediumorchid", "mediumpurple", "mediumseagreen",
    "mediumslateblue", "mediumspringgreen", "mediumturquoise", "mediumvioletred", "midnightblue", "mintcream",
    "mistyrose", "moccasin", "navajowhite", "navy", "oldlace", "olive", "olivedrab", "orange", "orangered", "orchid",
    "palegoldenrod", "palegreen", "paleturquoise", "palevioletred", "papayawhip", "peachpuff", "peru", "pink", "plum",
    "powderblue", "purple", "rebeccapurple", "red", "rosybrown", "royalblue", "saddlebrown", "salmon", "sandybrown",
    "seagreen", "seashell", "sienna", "silver", "skyblue", "slateblue", "slategray", "slategrey", "snow", "springgreen",
    "steelblue", "tan", "teal", "thistle", "tomato", "turquoise", "violet", "wheat", "white", "whitesmoke", "yellow",
    "yellowgreen", "canvas", "canvastext", "buttonface", "buttontext", "buttonborder", "field", "fieldtext",
    "highlight", "highlighttext", "linktext", "visitedtext", "activetext", "graytext", "mark", "marktext",
    "accentcolor", "accentcolortext", "selecteditem", "selecteditemtext",
];

/// Colour functions that write a colour out.
const COLOUR_FUNCTIONS: &[&str] =
    &["rgb(", "rgba(", "hsl(", "hsla(", "hwb(", "lab(", "lch(", "oklab(", "oklch(", "color("];

/// The token to use instead of a literal colour, by property.
fn colour_token(prop: &str) -> &'static str {
    let p = prop.trim_start_matches('-');
    if p.contains("background") {
        "var(--color-g) for the page, var(--color-s1) or var(--color-s2) for a surface, var(--color-acc) for a key"
    } else if p.contains("border") || p.contains("outline") || p.starts_with("column-rule") {
        "var(--color-line) (or var(--color-rule))"
    } else if p == "fill" || p == "stroke" {
        "currentColor or var(--color-tx), var(--color-acc)"
    } else if p.contains("shadow") {
        "no shadow (Lumen draws none), or var(--color-line)"
    } else {
        "var(--color-tx) for text, var(--color-m1) or var(--color-m2) for quieter text, var(--color-acc-tx) for a link"
    }
}

/// Removes comments and the insides of quoted strings (kept as `""`), so only values are read.
fn css_bare(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let b: Vec<char> = css.chars().collect();
    let mut i = 0;
    while i < b.len() {
        if b[i] == '/' && b.get(i + 1) == Some(&'*') {
            i += 2;
            while i < b.len() && !(b[i] == '*' && b.get(i + 1) == Some(&'/')) {
                i += 1;
            }
            i += 2;
            out.push(' ');
            continue;
        }
        if b[i] == '"' || b[i] == '\'' {
            let q = b[i];
            i += 1;
            while i < b.len() && b[i] != q {
                if b[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i += 1;
            out.push(q);
            out.push(q);
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

/// A value's first literal colour, if it has one.
fn literal_colour(value: &str) -> Option<String> {
    let v = value.to_ascii_lowercase();
    let b = v.as_bytes();
    for (i, c) in v.char_indices() {
        if c == '#' {
            let hex: String = v[i + 1..].chars().take_while(|c| c.is_ascii_hexdigit()).collect();
            let after = v[i + 1 + hex.len()..].chars().next();
            if matches!(hex.len(), 3 | 4 | 6 | 8) && !after.is_some_and(|a| a.is_ascii_alphanumeric() || a == '-' || a == '_') {
                return Some(format!("#{hex}"));
            }
        }
    }
    for f in COLOUR_FUNCTIONS {
        let mut from = 0;
        while let Some(at) = v[from..].find(f) {
            let at = from + at;
            let before = if at == 0 { None } else { Some(b[at - 1] as char) };
            if !before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                return Some(f.trim_end_matches('(').to_string() + "(…)");
            }
            from = at + f.len();
        }
    }
    // Words: a named colour standing as a word of its own, not a function's name, a custom property's or a var's.
    let mut word = String::new();
    let mut start = 0;
    let chars: Vec<char> = v.chars().collect();
    for (i, &c) in chars.iter().enumerate().chain(std::iter::once((chars.len(), &' '))) {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
            if word.is_empty() {
                start = i;
            }
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            let prev = if start == 0 { None } else { chars.get(start - 1).copied() };
            let is_fn = c == '(';
            let in_name = word.starts_with("--") || prev == Some('-') || prev == Some('#') || prev == Some('.');
            if !is_fn && !in_name && NAMED_COLOURS.contains(&word.as_str()) {
                return Some(word);
            }
            word.clear();
        }
    }
    None
}

/// Splits a value at its top-level spaces and commas (not inside brackets).
fn top_level(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for c in value.chars() {
        match c {
            '(' => {
                depth += 1;
                cur.push(c);
            }
            ')' => {
                depth -= 1;
                cur.push(c);
            }
            ' ' | '\t' | '\n' | '\r' | ',' | '/' if depth == 0 => {
                if !cur.trim().is_empty() {
                    out.push(cur.trim().to_string());
                }
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

const CSS_WIDE: &[&str] = &["inherit", "initial", "unset", "revert", "revert-layer"];

/// One declaration's problems.
fn theme_decl(out: &mut Vec<AddonProblem>, field: &str, prop: &str, value: &str) {
    let prop = prop.trim().to_ascii_lowercase();
    let (value, important) = match value.to_ascii_lowercase().find("!important") {
        Some(i) => (value[..i].trim().to_string(), true),
        None => (value.trim().to_string(), false),
    };
    if prop.is_empty() {
        return;
    }
    let lower = value.to_ascii_lowercase();
    let mut themed = false;
    if let Some(c) = literal_colour(&value) {
        themed = true;
        out.push(problem(
            field,
            format!("{prop}: {c} is a colour written out; screens follow the theme that is on, so use {}.", colour_token(&prop)),
        ));
    } else if prop.contains("color") || prop.contains("background") || prop == "fill" || prop == "stroke" {
        themed = true;
    }
    if prop == "font-family" {
        themed = true;
        if !CSS_WIDE.contains(&lower.as_str()) && !top_level(&lower).iter().all(|f| f.starts_with("var(--font-")) {
            out.push(problem(field, format!("font-family: {value} is not one of the theme's fonts; use var(--font-sans), var(--font-mono) or var(--font-title).")));
        }
    }
    if prop == "font" {
        themed = true;
        if !CSS_WIDE.contains(&lower.as_str()) && !lower.contains("var(--font-") {
            out.push(problem(field, "font: a font shorthand must name the theme's font, var(--font-sans), var(--font-mono) or var(--font-title) (or set font-size and font-weight alone)."));
        }
    }
    if prop.ends_with("radius") && (prop.contains("border") || prop.starts_with("--") == false) {
        themed = true;
        let ok = CSS_WIDE.contains(&lower.as_str())
            || top_level(&lower).iter().all(|x| matches!(x.as_str(), "0" | "0px" | "0%" | "0rem" | "0em") || x.contains("var(--radius"));
        if !ok {
            out.push(problem(field, format!("{prop}: {value} is a corner of its own; build it from the theme's, var(--radius) (calc(var(--radius) * 2) for a bigger one), or 0.")));
        }
    }
    if important && themed {
        out.push(problem(field, format!("{prop} has !important; the theme must be able to set it, so leave !important out.")));
    }
}

/// An add-on's CSS against the theme rules.
fn theme_css(out: &mut Vec<AddonProblem>, field: &str, css: &str) {
    let bare = css_bare(css);
    let low = bare.to_ascii_lowercase();
    if low.contains("@import") {
        out.push(problem(field, "@import is not taken: everything a screen uses is in its bundle, and the theme's styles come with lumen.css."));
    }
    if low.contains("@font-face") {
        out.push(problem(field, "@font-face is not taken: a screen uses the theme's fonts, var(--font-sans), var(--font-mono) or var(--font-title)."));
    }
    // Declarations: what sits between ; { } as prop: value. Selectors (before a {) are skipped.
    let mut cur = String::new();
    for c in bare.chars() {
        match c {
            '{' => cur.clear(),
            ';' | '}' => {
                decl_of(out, field, &cur);
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    decl_of(out, field, &cur);
}

fn decl_of(out: &mut Vec<AddonProblem>, field: &str, d: &str) {
    if let Some((p, v)) = d.split_once(':') {
        let p = p.trim();
        if !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            theme_decl(out, field, p, v);
        }
    }
}

/// The attributes of the tags in an html or svg text: (tag name, [(attribute, value)]).
fn tags(text: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut out = Vec::new();
    let b = text.as_bytes();
    let mut i = 0;
    while let Some(lt) = text[i..].find('<') {
        let s = i + lt + 1;
        if text[s..].starts_with("!--") {
            i = text[s..].find("-->").map(|e| s + e + 3).unwrap_or(text.len());
            continue;
        }
        let name: String = text[s..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == ':').collect();
        if name.is_empty() {
            i = s;
            continue;
        }
        let mut j = s + name.len();
        let mut attrs = Vec::new();
        loop {
            while j < b.len() && (b[j] as char).is_whitespace() {
                j += 1;
            }
            if j >= b.len() || b[j] == b'>' || (b[j] == b'/' && b.get(j + 1) == Some(&b'>')) {
                break;
            }
            let an: String = text[j..].chars().take_while(|c| !c.is_whitespace() && !matches!(c, '=' | '>' | '/')).collect();
            if an.is_empty() {
                j += 1;
                continue;
            }
            j += an.len();
            while j < b.len() && (b[j] as char).is_whitespace() {
                j += 1;
            }
            let mut val = String::new();
            if j < b.len() && b[j] == b'=' {
                j += 1;
                while j < b.len() && (b[j] as char).is_whitespace() {
                    j += 1;
                }
                if j < b.len() && (b[j] == b'"' || b[j] == b'\'') {
                    let q = b[j];
                    let end = text[j + 1..].find(q as char).map(|e| j + 1 + e).unwrap_or(text.len());
                    val = text[j + 1..end].to_string();
                    j = (end + 1).min(text.len());
                } else {
                    let v: String = text[j..].chars().take_while(|c| !c.is_whitespace() && *c != '>').collect();
                    j += v.len();
                    val = v;
                }
            }
            attrs.push((an.to_ascii_lowercase(), val));
        }
        out.push((name.to_ascii_lowercase(), attrs));
        i = j.min(text.len());
        if i < text.len() {
            i += 1;
        }
    }
    out
}

/// The insides of each `<style>` block.
fn style_blocks(html: &str) -> Vec<String> {
    let low = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = low[from..].find("<style") {
        let s = from + at;
        let Some(gt) = low[s..].find('>') else { break };
        let body = s + gt + 1;
        let end = low[body..].find("</style").map(|e| body + e).unwrap_or(low.len());
        out.push(html[body..end].to_string());
        from = end;
    }
    out
}

/// fill and stroke (as attributes or in style) must be `currentColor`, a `var(--…)`, or `none`.
fn paint_ok(v: &str) -> bool {
    let v = v.trim().to_ascii_lowercase();
    v.is_empty() || matches!(v.as_str(), "none" | "currentcolor" | "inherit" | "transparent") || v.starts_with("var(--") || v.starts_with("url(#")
}

fn theme_html(out: &mut Vec<AddonProblem>, field: &str, html: &str) {
    for css in style_blocks(html) {
        theme_css(out, &format!("{field} <style>"), &css);
    }
    for (tag, attrs) in tags(html) {
        for (a, v) in &attrs {
            match a.as_str() {
                "style" => theme_css(out, &format!("{field} <{tag} style>"), v),
                "color" | "bgcolor" | "text" | "link" | "vlink" | "alink" if tag != "input" => out.push(problem(
                    format!("{field} <{tag} {a}>"),
                    format!("the {a} attribute writes a colour out; use CSS with {}.", colour_token(if a == "bgcolor" { "background" } else { "color" })),
                )),
                "fill" | "stroke" | "stop-color" | "flood-color" | "lighting-color" if !paint_ok(v) => out.push(problem(
                    format!("{field} <{tag} {a}>"),
                    format!("{a}=\"{v}\": an SVG's colours are currentColor or a var(--color-…) so it follows the theme."),
                )),
                "face" if tag == "font" => out.push(problem(format!("{field} <font face>"), "use CSS font-family: var(--font-sans), var(--font-mono) or var(--font-title).")),
                _ => {}
            }
        }
    }
}

fn theme_svg(out: &mut Vec<AddonProblem>, field: &str, svg: &str) {
    for (tag, attrs) in tags(svg) {
        for (a, v) in &attrs {
            match a.as_str() {
                "fill" | "stroke" | "stop-color" | "flood-color" | "lighting-color" if !paint_ok(v) => out.push(problem(
                    format!("{field} <{tag} {a}>"),
                    format!("{a}=\"{v}\": an SVG file's colours are currentColor or a var(--color-…) so it follows the theme."),
                )),
                "style" => {
                    for d in v.split(';') {
                        if let Some((p, val)) = d.split_once(':') {
                            let p = p.trim().to_ascii_lowercase();
                            if matches!(p.as_str(), "fill" | "stroke" | "stop-color" | "flood-color" | "lighting-color" | "color") && !paint_ok(val) {
                                out.push(problem(format!("{field} <{tag} style>"), format!("{p}: {}: an SVG file's colours are currentColor or a var(--color-…).", val.trim())));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    for css in style_blocks(svg) {
        let bare = css_bare(&css);
        let mut cur = String::new();
        for c in bare.chars() {
            match c {
                '{' => cur.clear(),
                ';' | '}' => {
                    if let Some((p, val)) = cur.split_once(':') {
                        let p = p.trim().to_ascii_lowercase();
                        if matches!(p.as_str(), "fill" | "stroke" | "stop-color" | "color") && !paint_ok(val) {
                            out.push(problem(format!("{field} <style>"), format!("{p}: {}: an SVG file's colours are currentColor or a var(--color-…).", val.trim())));
                        }
                    }
                    cur.clear();
                }
                _ => cur.push(c),
            }
        }
    }
}

/// Reads a `.lumen-addon` file (the object, or its text): the manifest and the files decoded, or why not.
pub fn read_addon_file(v: &Value, b64: impl Fn(&str) -> Option<Vec<u8>>) -> Result<(Value, BTreeMap<String, Vec<u8>>), Vec<AddonProblem>> {
    let parsed;
    let v = match v {
        Value::String(s) => {
            parsed = serde_json::from_str::<Value>(s).map_err(|e| vec![problem("file", format!("the file is not JSON: {e}."))])?;
            &parsed
        }
        v => v,
    };
    let f: AddonFile = serde_json::from_value(v.clone())
        .map_err(|e| vec![problem("file", format!("the file is not a .lumen-addon file: {e}."))])?;
    if f.format != ADDON_FILE_FORMAT {
        return Err(vec![problem("file.format", format!("format must be \"{ADDON_FILE_FORMAT}\"."))]);
    }
    let files = decode_files(&f.files, b64)?;
    Ok((f.manifest, files))
}

/// Files given as base64, decoded; every one that doesn't decode named.
pub fn decode_files(
    files: &BTreeMap<String, String>,
    b64: impl Fn(&str) -> Option<Vec<u8>>,
) -> Result<BTreeMap<String, Vec<u8>>, Vec<AddonProblem>> {
    let mut out = BTreeMap::new();
    let mut bad = Vec::new();
    if files.len() > ADDON_FILES_MOST + 1 {
        return Err(vec![problem("files", format!("the bundle has {} files; at most {ADDON_FILES_MOST}.", files.len()))]);
    }
    for (p, b) in files {
        if b.len() > ADDON_FILE_BYTES / 3 * 4 + 8 {
            bad.push(problem(format!("files.{p}"), format!("{p} is over 2 MiB.")));
            continue;
        }
        match b64(b) {
            Some(x) => {
                out.insert(p.clone(), x);
            }
            None => bad.push(problem(format!("files.{p}"), format!("{p} is not base64."))),
        }
    }
    if bad.is_empty() { Ok(out) } else { Err(bad) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn files(list: &[(&str, &str)]) -> BTreeMap<String, Vec<u8>> {
        list.iter().map(|(p, t)| (p.to_string(), t.as_bytes().to_vec())).collect()
    }

    fn standup() -> Value {
        json!({
            "format": "lumen-addon/1", "id": "standup", "name": "Standup", "version": "1.0.0",
            "description": "Writes today's standup from your threads.", "author": "Sam", "licence": "MIT",
            "icon": "icon:calendar", "logic": "logic.js",
            "parts": [
                {"kind": "command", "id": "standup", "name": "standup", "handler": "standup"},
                {"kind": "pane", "id": "today", "title": "Today", "entry": "today.html", "scope": "global"},
                {"kind": "hook", "id": "done", "when": "turn.finished", "handler": "done"}
            ],
            "permissions": {"threads": "read", "net": ["api.vercel.com", "*.sentry.io"], "secrets": ["VERCEL_TOKEN"]}
        })
    }

    fn standup_files() -> BTreeMap<String, Vec<u8>> {
        files(&[
            ("logic.js", "function standup(){return 'x'}"),
            ("today.html", "<html><body style=\"color: var(--color-tx)\"><h1>Today</h1></body></html>"),
        ])
    }

    #[test]
    fn a_good_manifest_passes_and_reads() {
        let p = check_addon(&standup(), &standup_files());
        assert!(p.is_empty(), "{p:?}");
        let m: AddonManifest = serde_json::from_value(standup()).unwrap();
        let a = m.asked();
        assert!(a.logic);
        assert_eq!(a.events, vec!["turn.finished"]);
        assert_eq!(m.kinds(), vec![AddonPartKind::Command, AddonPartKind::Pane, AddonPartKind::Hook]);
        assert!(m.parts[0].needs_logic() && !m.parts[1].needs_logic());
    }

    #[test]
    fn every_problem_at_once() {
        let m = json!({"format": "x", "id": "A", "name": "", "version": "1", "nope": 1, "parts": [
            {"kind": "pane", "id": "p"}, {"kind": "wat", "id": "q"}, {"kind": "badge", "id": "p", "every": 5}
        ], "permissions": {"net": ["127.0.0.1", "localhost", "printer.local", "ok.example.com"], "secrets": ["lower"], "x": true}});
        let p = check_addon(&m, &BTreeMap::new());
        let fields: Vec<&str> = p.iter().map(|x| x.field.as_str()).collect();
        for f in ["nope", "format", "id", "name", "version", "parts[0].title", "parts[0].entry", "parts[1].kind", "parts[2].id", "parts[2].handler", "parts[2].every", "permissions.net[0]", "permissions.net[1]", "permissions.net[2]", "permissions.secrets[0]", "permissions.x"] {
            assert!(fields.contains(&f), "{f} missing from {fields:?}");
        }
        assert!(!fields.contains(&"permissions.net[3]"));
    }

    #[test]
    fn paths_and_caps() {
        for bad in ["../x.js", "/x.js", "a//b.js", "a\\b.js", ".hidden.js", "x.exe", "x"] {
            assert!(bundle_path_ok(bad).is_err(), "{bad}");
        }
        assert!(bundle_path_ok("ui/pane.html").is_ok());
        let mut f = standup_files();
        f.insert("big.png".into(), vec![0; ADDON_FILE_BYTES + 1]);
        let p = check_addon(&standup(), &f);
        assert!(p.iter().any(|x| x.field == "files.big.png"), "{p:?}");
        let mut many = standup_files();
        for i in 0..ADDON_FILES_MOST {
            many.insert(format!("f{i}.md"), b"x".to_vec());
        }
        assert!(check_addon(&standup(), &many).iter().any(|x| x.field == "files"));
    }

    #[test]
    fn hosts() {
        assert!(net_host_ok("api.vercel.com") && net_host_ok("*.sentry.io"));
        for bad in ["localhost", "10.0.0.1", "a.localhost", "x.local", "*.com", "com", "a..b", "-a.b", "host:443", "http://x.com", "[::1]"] {
            assert!(!net_host_ok(bad), "{bad}");
        }
        let g = vec!["api.vercel.com".to_string(), "*.sentry.io".to_string()];
        assert!(net_host_granted(&g, "API.vercel.com") && net_host_granted(&g, "o1.ingest.sentry.io"));
        assert!(!net_host_granted(&g, "sentry.io") && !net_host_granted(&g, "vercel.com") && !net_host_granted(&g, "api.vercel.com.evil.net"));
    }

    #[test]
    fn permissions_sums() {
        let asked: AddonPermissions = serde_json::from_value(json!({"threads": "write", "net": ["a.com", "b.com"], "commands": true, "secrets": ["T"]})).unwrap();
        let none = AddonPermissions::default();
        let mut m = asked.minus(&none);
        m.sort();
        assert_eq!(m, vec!["commands", "net:a.com", "net:b.com", "secrets:T", "threads:write"]);
        let one = AddonPermissions::one(&asked, "net:b.com").unwrap();
        assert_eq!(one.net, vec!["b.com"]);
        assert!(AddonPermissions::one(&asked, "notify").is_none(), "not asked, so nothing");
        assert!(AddonPermissions::one(&asked, "net:c.com").is_none());
        let g = none.or(&one);
        assert_eq!(g.and(&asked), g);
        assert_eq!(asked.minus(&asked.or(&g)), Vec::<String>::new());
        assert_eq!(asked.count(), 5);
    }

    #[test]
    fn semver() {
        assert!(semver_ok("1.0.0") && semver_ok("10.2.33-beta.1+x"));
        assert!(!semver_ok("1.0") && !semver_ok("01.0.0") && !semver_ok("v1.0.0"));
        assert_eq!(semver_cmp("1.0.0", "1.0.0-beta"), std::cmp::Ordering::Greater);
        assert_eq!(semver_cmp("1.2.0", "1.10.0"), std::cmp::Ordering::Less);
    }

    fn css_problems(css: &str) -> Vec<String> {
        let mut out = Vec::new();
        theme_css(&mut out, "files.a.css", css);
        out.into_iter().map(|p| p.problem).collect()
    }

    #[test]
    fn theme_css_rules() {
        // Fine: tokens, keywords, 0 corners, radius built from var(--radius), strings and comments ignored.
        let ok = "body{color:var(--color-tx);background:var(--color-g);font-family:var(--font-sans);border-radius:var(--radius)}\
                  .a{border:1px solid var(--color-line);border-radius:0;color:currentColor;background:transparent}\
                  .b{border-radius:calc(var(--radius) * 2) 0;content:\"red #fff\";/* color: red */ color:inherit}\
                  .c{grid-template-areas:\"white black\";width:calc(100% - 2px);transform:rotate(1turn);font-size:13px}\
                  .d{background-color:color-mix(in srgb, var(--color-acc) 20%, transparent)} .e{white-space:nowrap}";
        assert_eq!(css_problems(ok), Vec::<String>::new());
        let cases = [
            ("a{color:#fff}", "var(--color-tx)"),
            ("a{background:rgb(1,2,3)}", "var(--color-g)"),
            ("a{border-color:hsl(1 2% 3%)}", "var(--color-line)"),
            ("a{color:red}", "var(--color-tx)"),
            ("a{--my:#123456}", "var(--color-tx)"),
            ("a{font-family:Arial, sans-serif}", "var(--font-sans)"),
            ("a{font:12px Georgia}", "var(--font-sans)"),
            ("a{border-radius:4px}", "var(--radius)"),
            ("a{border-top-left-radius:50%}", "var(--radius)"),
            ("a{color:var(--color-tx) !important}", "!important"),
            ("@import url(x.css);", "@import"),
            ("@font-face{font-family:x;src:url(x.woff2)}", "@font-face"),
            ("a{box-shadow:0 0 2px black}", "no shadow"),
        ];
        for (css, want) in cases {
            let p = css_problems(css);
            assert!(p.iter().any(|x| x.contains(want)), "{css}: {p:?}");
        }
    }

    #[test]
    fn theme_html_and_svg_rules() {
        let html = "<html><head><style>h1{color:#f00}</style></head><body><p style='font-family: Comic Sans MS'>x</p>\
                    <font color=red face=Arial>y</font><svg><path fill=\"#000\"/><path fill=\"currentColor\" stroke=\"var(--color-acc)\"/></svg>\
                    <div class=\"red\">ok</div><!-- <p style=\"color:red\"> --></body></html>";
        let mut out = Vec::new();
        theme_html(&mut out, "files.a.html", html);
        let fields: Vec<String> = out.iter().map(|p| p.field.clone()).collect();
        assert!(fields.contains(&"files.a.html <style>".to_string()), "{fields:?}");
        assert!(fields.contains(&"files.a.html <p style>".to_string()));
        assert!(fields.contains(&"files.a.html <font color>".to_string()));
        assert!(fields.contains(&"files.a.html <font face>".to_string()));
        assert!(fields.contains(&"files.a.html <path fill>".to_string()));
        assert_eq!(out.len(), 5, "{out:?}");
        let mut out = Vec::new();
        theme_svg(&mut out, "files.i.svg", "<svg><path fill='currentColor'/><rect stroke=\"#fff\" style=\"fill: red\"/><path fill=\"none\"/></svg>");
        assert_eq!(out.len(), 2, "{out:?}");
        let mut out = Vec::new();
        theme_svg(&mut out, "files.i.svg", "<svg><style>.a{fill:#123}</style><g fill=\"var(--color-tx)\"/></svg>");
        assert_eq!(out.len(), 1, "{out:?}");
    }

    #[test]
    fn info_and_file_round_trip() {
        let f = json!({"format": ADDON_FILE_FORMAT, "manifest": standup(), "files": {"logic.js": "ZnVuY3Rpb24gc3RhbmR1cCgpe30="}});
        let (m, files) = read_addon_file(&Value::String(f.to_string()), |s| if s.is_empty() { None } else { Some(s.as_bytes().to_vec()) }).unwrap();
        assert_eq!(m, standup());
        assert!(files.contains_key("logic.js"));
        assert!(read_addon_file(&json!({"format": "x", "manifest": {}, "files": {}}), |_| None).is_err());
    }
}
