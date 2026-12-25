//! ADDONS.md §3.1 `look`, lane gallery: a theme carried by an add-on goes into the theme store (THEMES.md) as any
//! other theme does: checked by the same `check`, kept with versions, synced to linked computers, shown in Settings →
//! Appearance. The add-on puts it in when it is allowed and enabled, and again when a new version carries a changed
//! theme (the same file again is no new version). Removing the add-on keeps the theme as hers or removes it, as she
//! chooses on the Remove sheet.
//!
//! Rules this module keeps:
//! - A look's theme id is the add-on's id or starts with `<add-on id>-`, so a look can never replace a theme she or
//!   another add-on made (and never a built-in one, which the theme store refuses anyway).
//! - A theme with that id that this add-on didn't put there is never replaced.
//! - Which add-on put which theme is kept in `addons/looks.json` in the engine's home (`{"<theme id>": "<add-on id>"}`).
//!
//! Core calls [`Engine::addon_look_put`] from `addon.allow` / `addon.enable` / an update that goes in, and
//! [`Engine::addon_look_remove`] from `addon.remove`; [`look_problems`] from `addon.check`.

use std::{collections::BTreeMap, path::PathBuf, sync::Mutex};

use lumen_proto::*;

use crate::engine::{ApiError, ApiResult, Engine};

/// Only one change to `looks.json` at a time.
static LOOKS: Mutex<()> = Mutex::new(());

fn looks_path(home: &std::path::Path) -> PathBuf {
    home.join("addons").join("looks.json")
}

fn read_looks(home: &std::path::Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(looks_path(home)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write_looks(home: &std::path::Path, looks: &BTreeMap<String, String>) -> ApiResult<()> {
    let path = looks_path(home);
    let tmp = path.with_extension("json.part");
    let text = serde_json::to_string_pretty(looks).expect("serializes") + "\n";
    std::fs::create_dir_all(path.parent().unwrap())
        .and_then(|_| std::fs::write(&tmp, text))
        .and_then(|_| std::fs::rename(&tmp, &path))
        .map_err(|e| ApiError::bad(format!("Couldn't keep which add-on carries which theme: {e}")))
}

/// Whether a theme id may be carried by this add-on.
pub fn id_is_the_addons(addon_id: &str, theme_id: &str) -> bool {
    theme_id == addon_id || theme_id.strip_prefix(addon_id).is_some_and(|rest| rest.starts_with('-') && rest.len() > 1)
}

/// The theme file a `look` part names, read and checked: the theme, or every problem at once, each with its field
/// (`parts[<part>].theme`) for `addon.check`.
pub fn look_problems(addon_id: &str, part_id: &str, text: &str) -> Result<Theme, Vec<(String, String)>> {
    let field = format!("parts[{part_id}].theme");
    let mut theme: Theme = match serde_json::from_str(text) {
        Ok(t) => t,
        Err(e) => return Err(vec![(field, format!("isn't a lumen-theme/1 file Lumen can read: {e}"))]),
    };
    let mut out = Vec::new();
    if !id_is_the_addons(addon_id, &theme.id) {
        out.push((field.clone(), format!(
            "its id \"{}\" must be the add-on's id \"{addon_id}\" or start with \"{addon_id}-\", so it can't replace a theme someone else made",
            theme.id
        )));
    }
    theme.share.credits = fill_credits(&theme);
    out.extend(check(&theme).into_iter().map(|p| (field.clone(), p)));
    if out.is_empty() { Ok(theme) } else { Err(out) }
}

impl Engine {
    /// Puts an add-on's look into the theme store: `by` is who made the add-on (`agent` for one an agent wrote,
    /// `person` for hers and for imported ones), the note says which add-on and version.
    pub fn addon_look_put(
        &self,
        addon_id: &str,
        addon_name: &str,
        version: &str,
        part_id: &str,
        by: ThemeBy,
        text: &str,
    ) -> ApiResult<ThemeKept> {
        let theme = look_problems(addon_id, part_id, text).map_err(|ps| {
            ApiError::bad(format!(
                "The add-on's look was not put on: {}",
                ps.iter().map(|(f, p)| format!("{f}: {p}")).collect::<Vec<_>>().join("; ")
            ))
        })?;
        let _g = LOOKS.lock().unwrap_or_else(|e| e.into_inner());
        let mut looks = read_looks(&self.home);
        let theirs = looks.get(&theme.id).is_some_and(|a| a == addon_id);
        if !theirs && self.lock().theme_newest(&theme.id).is_some() {
            return Err(ApiError::bad(format!(
                "A theme \"{}\" is already kept and this add-on didn't put it there; it is left as it is.",
                theme.id
            )));
        }
        let id = theme.id.clone();
        let kept = self.theme_save(theme, by, Some(format!("From the add-on {addon_name} {version}")))?;
        if !theirs {
            looks.insert(id, addon_id.to_string());
            write_looks(&self.home, &looks)?;
        }
        Ok(kept)
    }

    /// The themes an add-on put into the store, by id.
    pub fn addon_looks(&self, addon_id: &str) -> Vec<String> {
        let _g = LOOKS.lock().unwrap_or_else(|e| e.into_inner());
        read_looks(&self.home).into_iter().filter(|(_, a)| a == addon_id).map(|(t, _)| t).collect()
    }

    /// When the add-on is removed: with `keep`, its themes stay and are hers from now on (no add-on owns them any
    /// more); without, they are deleted from the store (a deleted theme that was the computer's default leaves Next
    /// as the default, as any deleted theme does). Answers the themes it touched.
    pub fn addon_look_remove(&self, addon_id: &str, keep: bool) -> ApiResult<Vec<String>> {
        let _g = LOOKS.lock().unwrap_or_else(|e| e.into_inner());
        let mut looks = read_looks(&self.home);
        let ids: Vec<String> = looks.iter().filter(|(_, a)| *a == addon_id).map(|(t, _)| t.clone()).collect();
        for id in &ids {
            if !keep && self.lock().theme_newest(id).is_some() {
                self.theme_delete(id)?;
            }
            looks.remove(id);
        }
        write_looks(&self.home, &looks)?;
        Ok(ids)
    }
}

/// `addon.check` with the look parts' themes checked too (proto's `check_addon` can't reach the theme store's check):
/// every problem at once, the manifest's first, then each look's with its field `parts[<id>].theme`.
pub fn check_with_looks(manifest: &serde_json::Value, files: &super::Files) -> Vec<AddonProblem> {
    let mut out = check_addon(manifest, files);
    let id = manifest.get("id").and_then(serde_json::Value::as_str).unwrap_or("");
    for p in manifest.get("parts").and_then(serde_json::Value::as_array).into_iter().flatten() {
        if p.get("kind").and_then(serde_json::Value::as_str) != Some("look") {
            continue;
        }
        let (Some(part), Some(path)) = (p.get("id").and_then(serde_json::Value::as_str), p.get("theme").and_then(serde_json::Value::as_str)) else { continue };
        let Some(text) = files.get(path).and_then(|b| std::str::from_utf8(b).ok()) else { continue };
        if let Err(ps) = look_problems(id, part, text) {
            out.extend(ps.into_iter().map(|(field, problem)| AddonProblem { field, problem }));
        }
    }
    out
}
