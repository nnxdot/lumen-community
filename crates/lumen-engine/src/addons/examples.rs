//! Lumen's own example add-ons (ADDONS.md Amendment 2, item 1): listed by `addons.examples`, installed with origin
//! `mine` by `addon.example`, through the same install card as an agent's. The examples themselves are lane
//! addons-gallery's (`crates/lumen-engine/addons/examples/`, carried by `gallery.rs`); this gives core's methods each
//! one's manifest as JSON and its files by path (every file but `addon.json`).

use serde_json::Value;

use super::Files;

/// One example: its manifest (as `addon.json` reads) and its files by path.
pub struct Example {
    pub manifest: Value,
    pub files: Files,
}

/// Every example Lumen ships, in the order Examples lists them.
pub fn bundled() -> Vec<Example> {
    super::gallery::EXAMPLES
        .iter()
        .map(|e| Example {
            manifest: e.manifest(),
            files: e.files.iter().filter(|(p, _)| *p != lumen_proto::ADDON_MANIFEST_FILE).map(|(p, b)| ((*p).to_string(), b.to_vec())).collect(),
        })
        .collect()
}
