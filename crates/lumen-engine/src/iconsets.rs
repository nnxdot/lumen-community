//! Round 17: an approved open-licence icon set a theme names (`icons: "set"`, `iconSet: {set, map}`), fetched once by
//! the engine from Iconify's official API (`api.iconify.design`, nothing else) and kept in the engine's home, then
//! handed to the app by `theme.icons`. The app never loads an icon from the internet.
//!
//! - **Approved.** The set is one of `ICON_SETS`, and the licence Iconify's own collection info gives for it now is in
//!   `ICON_LICENCES` (read on each fetch; a set whose licence changed is refused).
//! - **Whole coverage.** Every icon name the app uses (`app_icon_names`, the list `r16phosphor` holds the pixel set to)
//!   must have a glyph: its own name in the set, or the name the theme's map gives. A theme with any name still missing
//!   is refused, and the refusal lists them, so an agent can fix its map.
//! - **Clean.** Each glyph's SVG is rebuilt from an allow-list of shape elements and attributes: no script, no foreign
//!   object, no style, no picture, no link or reference outside the glyph itself (`url(#…)` and `href="#…"` only). A
//!   glyph with anything else is not taken (it counts as missing).
//! - **Caps.** An answer at most [`ANSWER_MAX`]; a glyph at most [`GLYPH_MAX`] bytes of SVG.

use std::{collections::BTreeMap, path::Path, sync::Arc, time::Duration};

use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    bots::channels::http,
    engine::{ApiError, ApiResult, Engine},
};

/// Iconify's API.
pub const BASE: &str = "https://api.iconify.design";
pub const ANSWER_MAX: usize = 2 * 1024 * 1024;
pub const GLYPH_MAX: usize = 8 * 1024;
const TIME: Duration = Duration::from_secs(20);

/// What is kept of a set: its credit and the glyphs fetched so far, by the set's own names.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KeptSet {
    pub credit: String,
    pub glyphs: BTreeMap<String, ThemeGlyph>,
}

fn base() -> String {
    std::env::var("LUMEN_ICONIFY_STANDIN").ok().filter(|b| !b.is_empty()).map(|b| b.trim_end_matches('/').to_string()).unwrap_or_else(|| BASE.into())
}

// ---------- cleaning ----------

const TAGS: &[&str] = &[
    "path", "g", "circle", "rect", "ellipse", "line", "polyline", "polygon", "defs", "clipPath", "mask", "use",
    "linearGradient", "radialGradient", "stop",
];
const ATTRS: &[&str] = &[
    "d", "fill", "stroke", "stroke-width", "stroke-linecap", "stroke-linejoin", "stroke-miterlimit", "stroke-dasharray",
    "stroke-dashoffset", "opacity", "fill-opacity", "stroke-opacity", "fill-rule", "clip-rule", "transform", "cx", "cy",
    "r", "rx", "ry", "x", "y", "width", "height", "x1", "y1", "x2", "y2", "points", "id", "clip-path", "mask", "offset",
    "stop-color", "stop-opacity", "gradientUnits", "gradientTransform", "href", "xlink:href", "vector-effect", "color",
    "pathLength", "maskUnits", "clipPathUnits", "fx", "fy",
];

fn value_ok(name: &str, v: &str) -> bool {
    if v.len() > GLYPH_MAX || v.chars().any(|c| matches!(c, '<' | '>' | '\\' | '\0') || c.is_control()) {
        return false;
    }
    let l = v.to_ascii_lowercase();
    if l.contains("javascript:") || l.contains("data:") || l.contains("http") || l.contains("//") || l.contains("expression") {
        return false;
    }
    if name == "href" || name == "xlink:href" {
        return v.starts_with('#') && v[1..].bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_');
    }
    // A reference only to something inside the glyph: url(#id).
    let mut rest = l.as_str();
    while let Some(i) = rest.find("url(") {
        let after = &rest[i + 4..];
        let ok = after.starts_with('#') && after.find(')').is_some_and(|j| after[1..j].bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'));
        if !ok {
            return false;
        }
        rest = after;
    }
    true
}

/// A glyph's body rebuilt from shapes only; `None` when it holds anything else.
pub fn clean_svg(body: &str) -> Option<String> {
    if body.len() > GLYPH_MAX {
        return None;
    }
    let mut out = String::with_capacity(body.len());
    let mut open: Vec<String> = Vec::new();
    let mut rest = body;
    while !rest.is_empty() {
        let Some(lt) = rest.find('<') else {
            // Only white space between tags: a glyph has no words.
            if !rest.trim().is_empty() {
                return None;
            }
            break;
        };
        if !rest[..lt].trim().is_empty() {
            return None;
        }
        rest = &rest[lt..];
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = &r[r.find("-->")? + 3..];
            continue;
        }
        let gt = rest.find('>')?;
        let tag = &rest[1..gt];
        rest = &rest[gt + 1..];
        if let Some(name) = tag.strip_prefix('/') {
            if open.pop().as_deref() != Some(name.trim()) {
                return None;
            }
            out.push_str(&format!("</{}>", name.trim()));
            continue;
        }
        let (tag, closes) = match tag.strip_suffix('/') {
            Some(t) => (t, true),
            None => (tag, false),
        };
        let tag = tag.trim();
        let (name, mut attrs) = match tag.find(|c: char| c.is_whitespace()) {
            Some(i) => (&tag[..i], tag[i..].trim()),
            None => (tag, ""),
        };
        if !TAGS.contains(&name) {
            return None;
        }
        out.push('<');
        out.push_str(name);
        while !attrs.is_empty() {
            let eq = attrs.find('=')?;
            let an = attrs[..eq].trim();
            let after = attrs[eq + 1..].trim_start();
            let q = after.chars().next()?;
            if q != '"' && q != '\'' {
                return None;
            }
            let end = after[1..].find(q)? + 1;
            let v = &after[1..end];
            attrs = after[end + 1..].trim_start();
            if !ATTRS.contains(&an) || !value_ok(an, v) {
                return None;
            }
            out.push_str(&format!(" {an}=\"{}\"", v.replace('"', "&quot;")));
        }
        if closes {
            out.push_str("/>");
        } else {
            out.push('>');
            open.push(name.to_string());
        }
    }
    open.is_empty().then_some(out)
}

// ---------- fetching ----------

async fn get_json(url: &str) -> Result<Value, String> {
    let standin = !url.starts_with(BASE);
    let a = http::request_max(url, standin, "GET", &[("Accept", "application/json"), ("User-Agent", "lumen-next")], None, TIME, ANSWER_MAX)
        .await
        .map_err(|e| format!("Iconify could not be reached ({e})."))?;
    if !a.ok() {
        return Err(format!("Iconify answered {}.", a.status));
    }
    serde_json::from_slice(&a.body).map_err(|_| "Iconify's answer did not read.".to_string())
}

/// The set's credit, from Iconify's own collection info, when its licence is one Lumen takes.
pub async fn credit_of(base: &str, set: &str) -> Result<String, String> {
    let info = get_json(&format!("{base}/collections?prefix={set}")).await?;
    let i = info.get(set).ok_or_else(|| format!("Iconify has no set \"{set}\"."))?;
    let spdx = i.pointer("/license/spdx").and_then(Value::as_str).unwrap_or("");
    if !ICON_LICENCES.contains(&spdx) {
        return Err(format!("the set's licence ({}) is not one Lumen takes ({}).", if spdx.is_empty() { "none given" } else { spdx }, ICON_LICENCES.join(", ")));
    }
    let name = i.get("name").and_then(Value::as_str).unwrap_or(set);
    let author = i.pointer("/author/name").and_then(Value::as_str).unwrap_or("");
    let title = i.pointer("/license/title").and_then(Value::as_str).unwrap_or(spdx);
    Ok(if author.is_empty() { format!("{name}, {title}") } else { format!("{name} by {author}, {title}") })
}

/// The glyphs of `names` in a set, cleaned: what Iconify has and is clean; aliases followed one step.
pub async fn glyphs_of(base: &str, set: &str, names: &[String]) -> Result<BTreeMap<String, ThemeGlyph>, String> {
    let mut out = BTreeMap::new();
    for chunk in names.chunks(100) {
        let d = get_json(&format!("{base}/{set}.json?icons={}", chunk.join(","))).await?;
        let (w0, h0) = (d.get("width").and_then(Value::as_u64).unwrap_or(16), d.get("height").and_then(Value::as_u64).unwrap_or(16));
        let icons = d.get("icons").and_then(Value::as_object).cloned().unwrap_or_default();
        let aliases = d.get("aliases").and_then(Value::as_object).cloned().unwrap_or_default();
        for n in chunk {
            let (icon, extra) = match icons.get(n) {
                Some(i) => (Some(i), None),
                None => match aliases.get(n) {
                    // An alias that turns or flips its parent is not taken (Lumen would draw it unturned).
                    Some(a) if a.as_object().is_some_and(|o| o.keys().all(|k| matches!(k.as_str(), "parent" | "width" | "height"))) => {
                        (a.get("parent").and_then(Value::as_str).and_then(|p| icons.get(p)), Some(a))
                    }
                    _ => (None, None),
                },
            };
            let Some(icon) = icon else { continue };
            let Some(body) = icon.get("body").and_then(Value::as_str).and_then(clean_svg) else { continue };
            let dim = |k: &str, d: u64| extra.and_then(|e| e.get(k)).or(icon.get(k)).and_then(Value::as_u64).unwrap_or(d).clamp(1, 1024) as u32;
            out.insert(n.clone(), ThemeGlyph { body, width: dim("width", w0), height: dim("height", h0) });
        }
    }
    Ok(out)
}

// ---------- the sets Lumen carries whole (round 18) ----------

/// A set the engine carries, every icon Lumen draws mapped (`iconsets/<set>.json`, made by `app/tools/iconsets/build.mjs`
/// from the set's own `@iconify-json` npm package; its version is in `themeshare/known.json`).
#[derive(Debug, Deserialize)]
pub struct Packed {
    pub set: String,
    pub name: String,
    pub author: String,
    pub licence: String,
    #[serde(rename = "licenceTitle")]
    pub licence_title: String,
    pub version: String,
    /// Lumen's name -> the set's name and its glyph.
    pub glyphs: BTreeMap<String, PackedGlyph>,
}

#[derive(Debug, Deserialize)]
pub struct PackedGlyph {
    pub name: String,
    pub body: String,
    pub width: u32,
    pub height: u32,
}

impl Packed {
    pub fn credit(&self) -> String {
        format!("{} by {}, {}", self.name, self.author, self.licence_title)
    }
}

const PACKED: &[(&str, &str)] = &[
    ("lucide", include_str!("../iconsets/lucide.json")),
    ("tabler", include_str!("../iconsets/tabler.json")),
    ("ph", include_str!("../iconsets/ph.json")),
    ("mdi", include_str!("../iconsets/mdi.json")),
    ("bi", include_str!("../iconsets/bi.json")),
    ("material-symbols", include_str!("../iconsets/material-symbols.json")),
];

/// The set as the engine carries it, when it does.
pub fn packed(set: &str) -> Option<&'static Packed> {
    static ALL: std::sync::OnceLock<Vec<Packed>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| PACKED.iter().map(|(_, t)| serde_json::from_str(t).expect("a packaged icon set reads")).collect()).iter().find(|p| p.set == set)
}

/// The set's name for each of Lumen's icon names: the theme's map first, then the packaged set's own mapping.
fn wanted_in(s: &ThemeIconSet, p: Option<&Packed>) -> Vec<(String, String)> {
    app_icon_names()
        .iter()
        .map(|n| (n.clone(), s.map.get(n).cloned().or_else(|| p.and_then(|p| p.glyphs.get(n)).map(|g| g.name.clone())).unwrap_or_else(|| n.clone())))
        .collect()
}

/// What is kept of a set, with every glyph Lumen carries of it added (cleaned again here).
fn seed(k: &mut KeptSet, p: Option<&Packed>) {
    let Some(p) = p else { return };
    for g in p.glyphs.values() {
        if let Some(body) = clean_svg(&g.body) {
            k.glyphs.entry(g.name.clone()).or_insert(ThemeGlyph { body, width: g.width.clamp(1, 1024), height: g.height.clamp(1, 1024) });
        }
    }
    if k.credit.is_empty() {
        k.credit = p.credit();
    }
}

fn kept(path: &Path) -> KeptSet {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// The set's name for each of Lumen's icon names.
pub fn wanted(s: &ThemeIconSet) -> Vec<(String, String)> {
    app_icon_names().iter().map(|n| (n.clone(), s.map.get(n).cloned().unwrap_or_else(|| n.clone()))).collect()
}

static FETCHING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

impl Engine {
    /// Every glyph a theme's set needs, by Lumen's names, with the set's credit; or the refusal in words (the names
    /// still missing listed).
    pub(crate) async fn icon_set(&self, s: &ThemeIconSet) -> Result<ThemeIconsReply, String> {
        if !ICON_SETS.iter().any(|(p, _, _)| *p == s.set) {
            return Err(format!("\"{}\" is not an approved icon set.", s.set));
        }
        let path = self.home.join("icons").join(format!("{}.json", s.set));
        let p = packed(&s.set);
        let want = wanted_in(s, p);
        let _one = FETCHING.lock().await;
        let mut k = kept(&path);
        // A set Lumen carries needs nothing fetched unless the theme's map names a glyph it doesn't carry.
        seed(&mut k, p);
        let need: Vec<String> = {
            let mut v: Vec<String> = want.iter().map(|(_, x)| x.clone()).filter(|x| icon_name_ok(x) && !k.glyphs.contains_key(x)).collect();
            v.sort();
            v.dedup();
            v
        };
        if !need.is_empty() || k.credit.is_empty() {
            let b = base();
            if b == BASE && self.lock().channels.services.standins_only {
                return Err("this engine calls only stand-ins (a test), and none is set for Iconify".into());
            }
            let credit = credit_of(&b, &s.set).await?;
            let got = glyphs_of(&b, &s.set, &need).await?;
            k.credit = credit;
            k.glyphs.extend(got);
            if let Some(d) = path.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let tmp = path.with_extension("part");
            std::fs::write(&tmp, serde_json::to_string(&k).expect("json")).map_err(|e| format!("the set could not be kept ({e})."))?;
            std::fs::rename(&tmp, &path).map_err(|e| format!("the set could not be kept ({e})."))?;
        }
        let missing: Vec<String> = want
            .iter()
            .filter(|(_, x)| !k.glyphs.contains_key(x))
            .map(|(n, x)| if n == x { n.clone() } else { format!("{n} (as {x})") })
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "{} covers {} of Lumen's {} icons; a theme's icon set must cover every one. Missing ({}): {}. Give iconSet.map entries from these Lumen names to names {} has.",
                s.set,
                want.len() - missing.len(),
                want.len(),
                missing.len(),
                missing.join(", "),
                s.set
            ));
        }
        let icons = want.into_iter().map(|(n, x)| (n, k.glyphs[&x].clone())).collect();
        Ok(ThemeIconsReply { set: s.set.clone(), credit: k.credit, icons })
    }

    /// A theme's icon set, when it has one, whole; the refusal in words otherwise.
    pub(crate) async fn theme_icon_set(&self, t: &Theme) -> Result<(), String> {
        match (&t.icons, &t.icon_set) {
            (ThemeIcons::Set, Some(s)) => self.icon_set(s).await.map(|_| ()).map_err(|why| format!("iconSet: {why}")),
            _ => Ok(()),
        }
    }

    pub(crate) async fn theme_icons(self: &Arc<Self>, p: &Value) -> ApiResult<Value> {
        let p: ThemeIconsParams = serde_json::from_value(p.clone()).map_err(|e| ApiError::bad(e.to_string()))?;
        let r = self.icon_set(&p.icon_set).await.map_err(ApiError::bad)?;
        Ok(serde_json::to_value(r).expect("reply serializes"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[test]
    fn a_glyph_is_shapes_only() {
        let ok = clean_svg(r#"<g fill="none" stroke="currentColor" stroke-width="2"><path d="M4 4h16v16H4z"/><circle cx="12" cy="12" r="3"/></g>"#).unwrap();
        assert!(ok.contains("<path d=\"M4 4h16v16H4z\"/>") && ok.ends_with("</g>"), "{ok}");
        assert!(clean_svg(r##"<defs><clipPath id="a"><rect width="4" height="4"/></clipPath></defs><path clip-path="url(#a)" d="M0 0"/><use href="#a"/>"##).is_some());
        for bad in [
            r#"<script>alert(1)</script>"#,
            r#"<foreignObject><div/></foreignObject>"#,
            r#"<path d="M0 0" onload="x()"/>"#,
            r#"<image href="https://x.example/a.png"/>"#,
            r##"<use href="https://x.example/s.svg#a"/>"##,
            r##"<path fill="url(https://x.example/#a)" d="M0"/>"##,
            r#"<style>path{}</style>"#,
            r##"<a href="#x"><path d="M0"/></a>"##,
            r#"<path d="M0 0">words</path>"#,
            r#"<g><path d="M0"/>"#,
            r#"<path d='M0' fill="javascript:x"/>"#,
            r#"<animate attributeName="d"/>"#,
        ] {
            assert!(clean_svg(bad).is_none(), "{bad}");
        }
    }

    /// A stand-in for Iconify: set `full` (MIT) has a glyph for every name Lumen uses (and `gear` for `settings`
    /// under an alias); `nolicence` has an unknown licence; `half` lacks everything after the first 20 names; one
    /// glyph of `full` named `bad-*` holds a script.
    async fn standin() -> String {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = l.accept().await else { return };
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 16384];
                    let n = s.read(&mut buf).await.unwrap_or(0);
                    let head = String::from_utf8_lossy(&buf[..n]).to_string();
                    let path = head.split_whitespace().nth(1).unwrap_or("").to_string();
                    let names = app_icon_names();
                    let body = if let Some(p) = path.strip_prefix("/collections?prefix=") {
                        let spdx = if p == "nolicence" { "Proprietary" } else { "MIT" };
                        serde_json::json!({ p: { "name": "Stand-in", "author": { "name": "Test" }, "license": { "title": "MIT License", "spdx": spdx } } }).to_string()
                    } else if let Some((set, q)) = path.trim_start_matches('/').split_once(".json?icons=") {
                        let asked: Vec<&str> = q.split(',').collect();
                        let mut icons = serde_json::Map::new();
                        let mut aliases = serde_json::Map::new();
                        for a in asked {
                            let i = names.iter().position(|x| x == a);
                            if set == "half" && i.is_none_or(|i| i >= 20) {
                                continue;
                            }
                            if a == "gear" {
                                aliases.insert("gear".into(), serde_json::json!({ "parent": "the-gear" }));
                                icons.insert("the-gear".into(), serde_json::json!({ "body": "<path d=\"M1 1\"/>" }));
                            } else if a.starts_with("bad-") {
                                icons.insert(a.into(), serde_json::json!({ "body": "<script>x</script>" }));
                            } else if i.is_some() || a.starts_with("ok-") {
                                icons.insert(a.into(), serde_json::json!({ "body": format!("<path d=\"M0 0h{}\"/>", a.len()) }));
                            }
                        }
                        serde_json::json!({ "prefix": set, "icons": icons, "aliases": aliases, "width": 24, "height": 24 }).to_string()
                    } else {
                        "{}".into()
                    };
                    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = s.write_all(head.as_bytes()).await;
                    let _ = s.write_all(body.as_bytes()).await;
                });
            }
        });
        base
    }

    #[tokio::test]
    async fn a_set_is_taken_whole_or_refused_with_what_is_missing() {
        let b = standin().await;
        assert_eq!(credit_of(&b, "full").await.unwrap(), "Stand-in by Test, MIT License");
        let e = credit_of(&b, "nolicence").await.unwrap_err();
        assert!(e.contains("Proprietary") && e.contains("not one Lumen takes"), "{e}");
        let names: Vec<String> = app_icon_names().to_vec();
        assert!(names.len() > 150, "{}", names.len());
        let got = glyphs_of(&b, "full", &names).await.unwrap();
        assert_eq!(got.len(), names.len());
        assert_eq!(got[&names[0]].width, 24);
        let half = glyphs_of(&b, "half", &names).await.unwrap();
        assert_eq!(half.len(), 20);
        // An alias is followed; a glyph with a script is not taken.
        let more = glyphs_of(&b, "full", &["gear".into(), "bad-one".into(), "ok-two".into()]).await.unwrap();
        assert!(more.contains_key("gear") && more.contains_key("ok-two") && !more.contains_key("bad-one"), "{more:?}");
    }

    #[test]
    fn every_packaged_set_is_whole_clean_and_credited() {
        let names = app_icon_names();
        let known: Vec<_> = packaged_icon_sets().collect();
        assert_eq!(known.len(), PACKED.len());
        for (set, _) in PACKED {
            let p = packed(set).unwrap();
            let k = known.iter().find(|k| k.set == *set).expect("in known.json");
            assert_eq!((p.licence.as_str(), p.version.as_str()), (k.licence.as_str(), k.version.as_str()), "{set}");
            let bad: Vec<String> = names
                .iter()
                .filter(|n| p.glyphs.get(*n).is_none_or(|g| clean_svg(&g.body).is_none() || !icon_name_ok(&g.name)))
                .map(|n| format!("{n}: {:?}", p.glyphs.get(n).map(|g| &g.body)))
                .collect();
            assert!(bad.is_empty(), "{set}: {} missing or unclean: {bad:#?}", bad.len());
            let w = wanted_in(&ThemeIconSet { set: set.to_string(), map: Default::default() }, Some(p));
            assert!(w.iter().all(|(n, x)| p.glyphs[n].name == *x));
        }
    }

    /// A packaged set comes whole with nothing fetched; a map naming a glyph it doesn't carry still needs Iconify.
    #[test]
    fn a_packaged_set_needs_no_fetch() {
        for (set, _) in PACKED {
            let p = packed(set);
            let mut k = KeptSet::default();
            seed(&mut k, p);
            let w = wanted_in(&ThemeIconSet { set: set.to_string(), map: Default::default() }, p);
            assert!(w.iter().all(|(_, x)| k.glyphs.contains_key(x)), "{set}");
            assert!(k.credit.contains(&p.unwrap().licence_title), "{}", k.credit);
            let mut map = BTreeMap::new();
            map.insert(app_icon_names()[0].clone(), "not-carried-here".to_string());
            let w = wanted_in(&ThemeIconSet { set: set.to_string(), map }, p);
            assert!(w.iter().any(|(_, x)| !k.glyphs.contains_key(x)));
        }
    }

    #[test]
    fn the_map_reads_lumens_names_to_the_sets() {
        let n = &app_icon_names()[0];
        let s = ThemeIconSet { set: "tabler".into(), map: [(n.clone(), "box".to_string())].into() };
        let w = wanted(&s);
        assert_eq!(w.len(), app_icon_names().len());
        assert_eq!(w[0], (n.clone(), "box".to_string()));
    }
}
