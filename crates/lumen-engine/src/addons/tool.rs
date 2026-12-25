//! Lumen's `addon` tool for agents (ADDONS.md §7): `list`, `read` and `check` at any level; `write` and `update` from
//! Auto-edit. `write` only ever puts an install card in the caller's thread: nothing runs until she allows it, and
//! nothing the tool does allows anything (ADDONS.md §1.4). Its words are lane addons-gallery's (`words.rs`).

use std::sync::Arc;

use lumen_proto::*;
use serde_json::Value;

use super::{Files, methods::refused};
use crate::{
    engine::Engine,
    tools::{Caller, Fail, Who, arg, need},
    util::{b64_decode, cap_chars},
};

fn bad(why: String) -> Fail {
    Fail::Refused(ToolRefusal::Bad, format!("{why} Nothing was done."))
}

/// The files an agent gives: `files` as text, `filesBase64` as base64 (a picture, a font).
fn files_of(args: &Value) -> Result<Files, Fail> {
    let mut out = Files::new();
    for (p, v) in args.get("files").and_then(Value::as_object).into_iter().flatten() {
        match v {
            // words.rs: a picture or a font as "base64:<data>".
            Value::String(t) if t.starts_with("base64:") && matches!(p.rsplit('.').next(), Some("png" | "webp" | "woff2")) => {
                let b = b64_decode(&t["base64:".len()..]).ok_or_else(|| bad(format!("files.{p} is not base64 after base64:.")))?;
                out.insert(p.clone(), b);
            }
            Value::String(t) => {
                out.insert(p.clone(), t.as_bytes().to_vec());
            }
            Value::Null => {}
            _ => return Err(bad(format!("files.{p} must be the file's text."))),
        }
    }
    for (p, v) in args.get("filesBase64").and_then(Value::as_object).into_iter().flatten() {
        let b = v.as_str().and_then(b64_decode).ok_or_else(|| bad(format!("filesBase64.{p} is not base64.")))?;
        out.insert(p.clone(), b);
    }
    Ok(out)
}

impl Engine {
    pub(crate) async fn tool_addon(self: &Arc<Self>, caller: &Caller, args: &Value) -> Result<String, Fail> {
        let action = arg(args, "action").unwrap_or_default();
        match action.as_str() {
            "list" => {
                // Round 26: a built-in add-on (boat) is Lumen's, not one an agent reads or updates.
                let all: Vec<AddonInfo> = self.addons.infos().into_iter().filter(|a| !self.addons.is_built_in(&a.id)).collect();
                if all.is_empty() {
                    return Ok("No add-ons on this computer yet.".into());
                }
                let lines: Vec<String> = all
                    .iter()
                    .map(|a| {
                        let parts: Vec<String> = a.parts.iter().map(|p| format!("{} {}{}", p.part.kind.as_str(), p.part.id, if p.active { "" } else { " (inactive)" })).collect();
                        format!("- {} (id {}), version {}, {}{}: {}", a.name, a.id, a.version, a.origin.as_str(), if a.enabled { "" } else { ", off" }, parts.join(", "))
                    })
                    .collect();
                Ok(format!("The add-ons on this computer:\n{}", lines.join("\n")))
            }
            "read" => {
                let id = arg(args, "id").ok_or_else(|| bad("read needs an id (list shows them).".into()))?;
                if id == "guide" {
                    return Ok(super::words::GUIDE.to_string());
                }
                let a = self.addons.get(&id).ok_or_else(|| bad(format!("There is no add-on {id}.")))?;
                let files = self.addons.files(&id);
                let mut out = format!("Add-on {id}, version {}. Its manifest:\n{}\nIts files:", a.manifest.version, serde_json::to_string_pretty(&a.manifest).expect("serializes"));
                let mut budget = 60_000usize;
                for (p, b) in &files {
                    if p == ADDON_MANIFEST_FILE {
                        continue;
                    }
                    match std::str::from_utf8(b) {
                        Ok(t) if budget > 0 && !matches!(p.rsplit('.').next(), Some("png" | "webp" | "woff2")) => {
                            let t = cap_chars(t, budget);
                            budget = budget.saturating_sub(t.len());
                            out.push_str(&format!("\n--- {p}\n{t}"));
                        }
                        _ => out.push_str(&format!("\n--- {p} ({} bytes)", b.len())),
                    }
                }
                Ok(out)
            }
            "check" => {
                let m = args.get("manifest").cloned().ok_or_else(|| bad("check needs a manifest.".into()))?;
                let files = files_of(args)?;
                let p = super::look::check_with_looks(&m, &files);
                Ok(if p.is_empty() {
                    "It passes: write with the same manifest and files puts its install card in this thread. Nothing was saved.".into()
                } else {
                    let list: Vec<String> = p.iter().enumerate().map(|(i, x)| format!("{}. {}: {}", i + 1, x.field, x.problem)).collect();
                    format!("{} to fix, all of them listed; nothing was saved:\n{}", p.len(), list.join("\n"))
                })
            }
            "write" | "update" => {
                need(caller.level, Access::AcceptEdits, "making or changing an add-on")?;
                let Who::Thread { tid } = &caller.who else {
                    return Err(bad("Add-ons are written from a thread, where the person allows them.".into()));
                };
                let (manifest, files) = if action == "update" {
                    let id = arg(args, "id").ok_or_else(|| bad("update needs the id of an add-on (list shows them).".into()))?;
                    let cur = self.addons.get(&id).ok_or_else(|| bad(format!("There is no add-on {id}; write makes a new one.")))?;
                    let manifest = match args.get("manifest") {
                        Some(m) => m.clone(),
                        None => serde_json::to_value(&cur.manifest).expect("serializes"),
                    };
                    if manifest.get("id").and_then(Value::as_str) != Some(id.as_str()) {
                        return Err(bad(format!("The manifest's id must stay {id}.")));
                    }
                    let mut files = self.addons.files(&id);
                    files.remove(ADDON_MANIFEST_FILE);
                    for (p, v) in args.get("files").and_then(Value::as_object).into_iter().flatten() {
                        if v.is_null() {
                            files.remove(p);
                        }
                    }
                    files.extend(files_of(args)?);
                    (manifest, files)
                } else {
                    let m = args.get("manifest").cloned().ok_or_else(|| bad("write needs a manifest.".into()))?;
                    if let Some(id) = m.get("id").and_then(Value::as_str)
                        && self.addons.get(id).is_some()
                    {
                        return Err(bad(format!("An add-on {id} is here already; use update for a new version of it.")));
                    }
                    (m, files_of(args)?)
                };
                let problems = super::look::check_with_looks(&manifest, &files);
                if !problems.is_empty() {
                    return Err(bad(refused(&problems)));
                }
                let r = self.addon_write(Some(tid), &manifest, files, AddonOrigin::Agent).map_err(|e| bad(e.message))?;
                Ok(match (r.pending_id, r.addon) {
                    (_, Some(a)) => format!("{} is now version {} (it asks for nothing new, so it went in at once).", a.name, a.version),
                    (Some(_), None) if action == "update" => "The new version waits for the person: it asks for more than the one in use, which keeps running until they allow it on the card in this thread.".into(),
                    _ => "Its install card is in this thread. Nothing runs until the person allows it there; tell them what it adds and what it asks for.".into(),
                })
            }
            "" => Err(bad("The call needs an action: list, read, check, write or update.".into())),
            other => Err(bad(format!("{other} is not an action; use list, read, check, write or update."))),
        }
    }
}
