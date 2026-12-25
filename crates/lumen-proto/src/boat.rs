//! Round 26 (lane boat, Sam's 30): the built-in add-on `boat`, which shows whether an agent works in a boat sandbox
//! (boat.dev's cloud Linux machines) and which sandboxes are running. The engine on her computer reads
//! `boat list --all --json` there on a slow tick and when asked, and reads each thread's own steps for the commands that
//! start or open a sandbox (`boat new`, `ssh`, `exec`, `prompt`, `scp`, `desktop`, `resume`, `fork`). Every device
//! gets the whole state as one `addon.say` event of the add-on (`addonId: "boat"`, `partId: "sandboxes"`, `data`:
//! [`BoatState`]), which a guest never hears (ADDONS.md §1.6), and asks for it with `addon.boat`.
//!
//! The methods ride on the add-on methods' route (`addon…`), so a guest is refused them as every add-on method:
//! - `addon.boat {}` → [`BoatState`], with `device` the caller's own id.
//! - `addon.boat.activity {id, threadId}` → {command?, line?} for one running step, never broadcast.
//! - `addon.boat.refresh {}` → `{}`: reads `boat list` again now; the state follows as `addon.say`.
//! - `addon.boat.desktop {id}` → `{}`: runs `boat desktop <id>` on the computer (its browser opens the desktop).
//! - `addon.boat.stop {id}` → `{}`: runs `boat stop <id>`. The app asks her first.
//!
//! The app's mirror is `app/src/lib/protocol/types-boat.ts` (checked by `schema-boat.ts`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Id, Time};

/// The built-in add-on's id, and the part its state is said to.
pub const BOAT_ADDON_ID: &str = "boat";
pub const BOAT_SAY_PART: &str = "sandboxes";

pub const BOAT_GET: &str = "addon.boat";
pub const BOAT_ACTIVITY: &str = "addon.boat.activity";
pub const BOAT_REFRESH: &str = "addon.boat.refresh";
pub const BOAT_DESKTOP: &str = "addon.boat.desktop";
pub const BOAT_STOP: &str = "addon.boat.stop";

/// One sandbox as `boat list` gives it, with what Lumen knows of it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BoatSandbox {
    /// boat's id (`bx_…`).
    pub id: String,
    /// Its name (`--name`, or boat's own "Boat <date>").
    pub name: String,
    /// boat's own word for its state: `ready`, `idle`, `running`, `cloning`, `init`, `provisioning`, `archiving`
    /// (stopping), `archived` (stopped), `error`…
    pub state: String,
    /// Up or running (boat's `r` group: ready, cloning, idle, running; and provisioned).
    pub running: bool,
    /// Its size: `small`, `default`, `large` or `xlarge`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vcpu: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_gb: Option<u32>,
    /// Running since: when Lumen saw it start or resume, else when it was made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<Time>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<Time>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped_at: Option<Time>,
    /// When it stops by itself (boat's `archiveAfter`); none when auto-stop is off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stops_at: Option<Time>,
    /// A stopped one: until when its disk is surely kept (its stop and 14 days, boat's promise).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_until: Option<Time>,
    /// What it has cost, in US dollars at list price, where boat says (`boat usage`, or the list's `cost`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dollars: Option<f64>,
    /// It has a desktop to open.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub desktop: bool,
    /// The threads whose agent used it, the newest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<Id>,
}

/// The month's use, where boat reports it (`boat limits`): the plan's included time used, in dollars.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BoatMonth {
    pub used: f64,
    /// The plan's monthly price, when boat says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<Time>,
}

/// Included compute time, in default-size VM hours. Independent of wallet credit.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BoatPlan {
    pub hours: f64,
    pub remaining: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<Time>,
}

/// Everything a device shows of boat. Sent whole, as `addon.say`'s `data`, whenever any of it changes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BoatState {
    /// The add-on is on (as a whole).
    pub on: bool,
    /// The devices it is turned off on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<String>,
    /// `boat` is on this computer.
    pub found: bool,
    /// When `boat list` last answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<Time>,
    /// What boat said when it last failed, in its words (signed out, no network).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    #[serde(default)]
    pub sandboxes: Vec<BoatSandbox>,
    /// The sandbox each thread's agent is in now: thread → sandbox id (or the name the agent gave, until boat lists
    /// it).
    #[serde(default)]
    pub threads: BTreeMap<Id, String>,
    /// The steps that ran inside a sandbox: thread → step → sandbox id (or name).
    #[serde(default)]
    pub steps: BTreeMap<Id, BTreeMap<Id, String>>,
    /// The step that started or first opened each sandbox in a thread, where its card goes: thread → step → sandbox
    /// id (or name).
    #[serde(default)]
    pub opens: BTreeMap<Id, BTreeMap<Id, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month: Option<BoatMonth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<BoatPlan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wallet_dollars: Option<f64>,
    /// In `addon.boat`'s reply only: the caller's own device id, to read `off` against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
}

/// `addon.boat.desktop`, `addon.boat.stop`: the sandbox's id.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BoatIdParams {
    pub id: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_state_reads_and_writes_its_wire_names() {
        let v = json!({
            "on": true, "found": true, "readAt": 5,
            "sandboxes": [{"id": "bx_23456789", "name": "import-test", "state": "running", "running": true, "size": "default",
                           "vcpu": 4, "memoryGb": 8, "since": 1, "stopsAt": 9, "dollars": 0.01, "desktop": true, "threads": ["t1"]}],
            "threads": {"t1": "bx_23456789"}, "steps": {"t1": {"s1": "bx_23456789"}}, "opens": {"t1": {"s0": "bx_23456789"}},
            "month": {"used": 4.12, "of": 20.0}
        });
        let s: BoatState = serde_json::from_value(v.clone()).unwrap();
        assert_eq!(s.sandboxes[0].memory_gb, Some(8));
        assert_eq!(s.threads["t1"], "bx_23456789");
        assert_eq!(serde_json::to_value(&s).unwrap(), v);
    }

    #[test]
    fn an_older_or_newer_state_still_reads() {
        let s: BoatState = serde_json::from_value(json!({"on": false, "found": false, "later": 1})).unwrap();
        assert!(s.sandboxes.is_empty() && s.month.is_none());
    }
}
