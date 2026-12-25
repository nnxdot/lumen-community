//! r29-spending (Sam's 132, "general agent use as part of the token and money costs"): what the agents used outside
//! Lumen, read from their own histories on this computer, beside what Lumen's own replies used (`SpendReport.outside`).
//!
//! Read on ask (each `spend.get`, at most once a minute, never on a timer), file by file, each file only from where the
//! last read stopped. Sessions Lumen ran are left out (they are in the ledger already). Money is what a history wrote
//! (Pi, OpenCode, an older Claude Code); for the rest it is worked out from a short list of list prices (`worked`),
//! which is what that use would cost at those prices, never what was paid (a subscription pays by the month).

use serde::{Deserialize, Serialize};

use crate::*;

/// What a set of the agents' own messages used. `sum.usd` is what their histories wrote they cost (`sum.priced` of
/// them); `worked` the dollars worked out from list prices for the others; `unpriced` those with neither (a model not
/// on the list), counted in tokens only. `sum.replies` counts the agents' messages that said what they used.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct OutsideSum {
    #[serde(flatten)]
    pub sum: SpendSum,
    pub worked: f64,
    pub unpriced: u32,
}

/// One row: an agent (`claude`, `codex`, `pi`, `opencode`) or a model (as its history named it, `""` for none).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct OutsideRow {
    pub key: String,
    #[serde(flatten)]
    pub sum: OutsideSum,
}

/// One of the page's ranges: its sum, and its rows by agent and by model, costliest first (written and worked-out
/// dollars together, then tokens).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct OutsideRange {
    pub sum: OutsideSum,
    pub agents: Vec<OutsideRow>,
    pub models: Vec<OutsideRow>,
}

/// An agent whose history was found on this computer: how many of its files (or databases) were read, and whether
/// they write what a message cost.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct OutsideSource {
    pub agent: String,
    pub files: u32,
    pub money: bool,
}

/// `SpendReport.outside`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendOutside {
    /// Settings → Spending's switch (on unless turned off). Off: nothing is read and the rest is empty.
    pub on: bool,
    /// A read of the histories is going now; what shows is the last read's. A `spend` event follows when it found
    /// something new.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reading: bool,
    /// When the histories were last read through; absent before the first read ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<Time>,
    /// The agents whose histories were found, in a fixed order.
    pub sources: Vec<OutsideSource>,
    /// The month on the computer's calendar, and the last 24 hours, 30 and 90 days back from the report's `now`.
    pub month: OutsideRange,
    pub day: OutsideRange,
    pub days30: OutsideRange,
    pub days90: OutsideRange,
    /// As the report's `daily` and `hourly`, by agent; a series' `usd` is written and worked-out dollars together.
    pub daily: SpendDaily,
    pub hourly: SpendHourly,
}

/// `spend.outside`: turns the reading of the agents' own histories on or off (kept by the engine).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendOutsideParams {
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendOutsideReply {
    pub on: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_reads_flat() {
        let r = OutsideRow {
            key: "codex".into(),
            sum: OutsideSum { sum: SpendSum { replies: 2, input: 5, ..Default::default() }, worked: 0.5, unpriced: 1 },
        };
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(v["key"], "codex");
        assert_eq!(v["input"], 5);
        assert_eq!(v["worked"], 0.5);
        assert_eq!(v["unpriced"], 1);
        assert_eq!(serde_json::from_value::<OutsideRow>(v).unwrap(), r);
        let o = SpendOutside { on: true, ..Default::default() };
        let v = serde_json::to_value(&o).unwrap();
        assert!(v.get("reading").is_none() && v.get("readAt").is_none());
    }
}
