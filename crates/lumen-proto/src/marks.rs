//! Round 18 (lane marks): a theme's own agent marks. A theme may give `marks`: one mark for every agent Lumen knows,
//! all drawn the same way, each in its own ink, and every place that draws an agent's mark (the app's
//! `ui/AgentIcon.svelte`, and a bot's face) draws the theme's instead of the agent's own logo.
//!
//! ```text
//! marks?: {
//!   kind: "pixel" | "path",
//!   grid: 5..16 (pixel: squares a side) | 8..48 (path: the viewBox, 0 0 grid grid),
//!   stroke?: 0 (filled) .. grid/4    // path only: one stroke width for every mark; pixel sets leave it out
//!   agents: { <key>: { rows: ["#..#", …] (pixel) | d: "M…" (path), ink: { light: "#rrggbb", dark: "#rrggbb" } } }
//! }
//! ```
//!
//! The keys are in `app/src/lib/marks/agents.json` (read by the app too): every key in `need` (the engine's own agents,
//! ACP, and `bot`, which takes no ink because each bot draws it in its own colour), and any of `may` (the known ACP
//! agents and the Demo agent, which wear the set's `acp` mark when it gives none). Phosphor's mascots are the first
//! set (`app/src/lib/marks/phosphor.json`), given to the built-in Phosphor theme by [`with_builtin_marks`]. The app
//! checks the same rules (`marks/rules.ts`).
use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::theme::{base_theme, contrast, over, parse_colour, readable_near, Effective, Theme};

string_enum!(
    /// `pixel`: square pixel grids, all one size; `path`: SVG paths on one grid, all one stroke.
    ThemeMarkKind { Pixel = "pixel", Path = "path" }
);

/// A mark's ink in each mode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ThemeMarkInk {
    pub light: String,
    pub dark: String,
}

/// One agent's mark: its rows (a pixel set) or its path (a path set), and its ink.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ThemeMark {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub d: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ink: Option<ThemeMarkInk>,
}

/// A theme's set of agent marks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ThemeMarks {
    pub kind: ThemeMarkKind,
    pub grid: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub stroke: f64,
    pub agents: BTreeMap<String, ThemeMark>,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// The lowest contrast a mark's ink may have on the ground and the tile it sits on (a picture, not text: 3:1).
pub const MARK_CONTRAST: f64 = 3.0;
/// The longest path a mark may have.
pub const MARK_PATH_CHARS: usize = 2000;

/// Which agents a set gives marks for (`app/src/lib/marks/agents.json`).
#[derive(Debug, Deserialize)]
pub struct MarkAgents {
    pub need: Vec<String>,
    pub may: Vec<String>,
    pub alias: BTreeMap<String, String>,
}

/// The agents a set must and may give marks for, read once.
pub fn mark_agents() -> &'static MarkAgents {
    static A: OnceLock<MarkAgents> = OnceLock::new();
    A.get_or_init(|| serde_json::from_str(include_str!("../../../app/src/lib/marks/agents.json")).expect("the marks' agent list reads"))
}

/// Phosphor's own mascots, the first set.
pub fn phosphor_marks() -> &'static ThemeMarks {
    static P: OnceLock<ThemeMarks> = OnceLock::new();
    P.get_or_init(|| serde_json::from_str(include_str!("../../../app/src/lib/marks/phosphor.json")).expect("Phosphor's marks read"))
}

/// A built-in theme as read from its file, with its marks: Phosphor wears its mascots (kept in their own file, so the
/// app's first script, which carries the built-in files, stays small).
pub fn with_builtin_marks(mut t: Theme) -> Theme {
    if t.id == "phosphor" && t.marks.is_none() {
        t.marks = Some(phosphor_marks().clone());
    }
    t
}

fn hex_ink(v: &str) -> bool {
    v.len() == 7 && v.starts_with('#') && v[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// A path's text: SVG path commands and numbers only, starting with a move.
fn path_ok(d: &str) -> bool {
    let d = d.trim_start();
    !d.is_empty()
        && d.len() <= MARK_PATH_CHARS
        && matches!(d.as_bytes()[0], b'M' | b'm')
        && d.bytes().all(|b| b"MmLlHhVvCcSsQqTtAaZz0123456789.,- ".contains(&b))
}

/// Every reason a theme's marks can't be used, in words an agent can act on; empty when they can (or it has none).
pub fn check_marks(t: &Theme) -> Vec<String> {
    let Some(m) = &t.marks else { return Vec::new() };
    let mut out = Vec::new();
    let a = mark_agents();
    let pixel = match m.kind {
        ThemeMarkKind::Pixel => true,
        ThemeMarkKind::Path => false,
        ThemeMarkKind::Unknown => {
            out.push("marks.kind must be pixel (square pixel grids) or path (SVG paths on one grid).".into());
            return out;
        }
    };
    let (lo, hi) = if pixel { (5, 16) } else { (8, 48) };
    let grid_ok = (lo..=hi).contains(&m.grid);
    if !grid_ok {
        out.push(format!("marks.grid must be {lo} to {hi} for a {} set, not {}.", m.kind.as_str(), m.grid));
    }
    if pixel && m.stroke != 0.0 {
        out.push("marks.stroke is for path sets only; a pixel set leaves it out.".into());
    }
    if !pixel && !(m.stroke.is_finite() && m.stroke >= 0.0 && m.stroke <= f64::from(m.grid) / 4.0) {
        out.push(format!("marks.stroke must be from 0 (filled) to {} (a quarter of the grid).", f64::from(m.grid) / 4.0));
    }
    let missing: Vec<&str> = a.need.iter().filter(|k| !m.agents.contains_key(*k)).map(String::as_str).collect();
    if !missing.is_empty() {
        out.push(format!(
            "marks.agents misses {} of the agents Lumen knows: {}. A set gives a mark for every one (bot is Lumi's and every bot's face).",
            missing.len(),
            missing.join(", ")
        ));
    }
    let unknown: Vec<&str> = m.agents.keys().filter(|k| !a.need.contains(k) && !a.may.contains(k)).map(String::as_str).collect();
    if !unknown.is_empty() {
        out.push(format!(
            "marks.agents names agents Lumen does not know: {}. The keys are {} (and, if you like, {}).",
            unknown.join(", "),
            a.need.join(", "),
            a.may.join(", ")
        ));
    }
    let base = base_theme();
    let modes = [("light", &t.modes.light, &base.modes.light), ("dark", &t.modes.dark, &base.modes.dark)];
    for (k, mk) in &m.agents {
        let at = format!("marks.agents.{k}");
        if pixel {
            if !mk.d.is_empty() {
                out.push(format!("{at} gives a path in a pixel set; every mark in a set is drawn the same way (rows here)."));
            } else if grid_ok {
                let n = m.grid as usize;
                let shaped = mk.rows.len() == n && mk.rows.iter().all(|r| r.len() == n && r.bytes().all(|b| b == b'#' || b == b'.'));
                if !shaped {
                    out.push(format!("{at}.rows must be {n} rows of {n} characters, each # (drawn) or . (empty), as the grid is {n}."));
                } else if !mk.rows.iter().any(|r| r.contains('#')) {
                    out.push(format!("{at}.rows draw nothing."));
                }
            }
        } else if !mk.rows.is_empty() {
            out.push(format!("{at} gives rows in a path set; every mark in a set is drawn the same way (d here)."));
        } else if !path_ok(&mk.d) {
            out.push(format!(
                "{at}.d must be an SVG path on the 0 0 {g} {g} grid: commands and numbers only (no e notation), starting with M, at most {MARK_PATH_CHARS} characters.",
                g = m.grid
            ));
        }
        match (k.as_str(), &mk.ink) {
            ("bot", Some(_)) => out.push("marks.agents.bot takes no ink: each bot draws its face in its own colour.".into()),
            ("bot", None) => {}
            (_, None) => out.push(format!("{at} needs ink {{light, dark}}: its colour in each mode, as #rrggbb.")),
            (_, Some(ink)) => {
                for (mode, own, b) in modes {
                    let v = if mode == "light" { &ink.light } else { &ink.dark };
                    if !hex_ink(v) {
                        out.push(format!("{at}.ink.{mode} \"{v}\" must be a colour as #rrggbb."));
                        continue;
                    }
                    let Some(f) = parse_colour(v) else { continue };
                    let e = Effective { own, base: b };
                    let page = e.colour("g").map(|c| over(&c, &[255.0, 255.0, 255.0, 1.0])).unwrap_or([255.0, 255.0, 255.0, 1.0]);
                    // The page's ground and the tile each mark sits on.
                    for ground in ["g", "s1"] {
                        let Some(g) = e.colour(ground) else { continue };
                        let g = if g[3] < 1.0 { over(&g, &page) } else { g };
                        let r = contrast(&f, &g);
                        if r < MARK_CONTRAST {
                            out.push(format!(
                                "In {mode}, {at}.ink.{mode} \"{v}\" is {:.2}:1 on {ground}; a mark needs {MARK_CONTRAST}:1 or more. For example \"{}\".",
                                (r * 100.0).floor() / 100.0,
                                readable_near(&f, &g)
                            ));
                            break;
                        }
                    }
                }
            }
        }
    }
    out
}

/// The credit for a theme's marks: made by Lumen for its own, else by the theme's author, else "Agent" for a set an
/// agent made (round 17's word for an agent's theme), else the person's own credit for them.
pub fn marks_credit(t: &Theme) -> Option<crate::themeshare::ThemeCredit> {
    use crate::theme::ThemeBy;
    use crate::themeshare::{ThemeCredit, ThemeCreditFor};
    t.marks.as_ref()?;
    if let Some(c) = t.share.credits.iter().find(|c| c.for_ == ThemeCreditFor::Marks) {
        return Some(c.clone());
    }
    let author = if !t.share.author.trim().is_empty() {
        t.share.author.trim().to_string()
    } else {
        match t.by {
            ThemeBy::Lumen => "Lumen".into(),
            ThemeBy::Agent => "Agent".into(),
            _ => String::new(),
        }
    };
    Some(ThemeCredit { for_: ThemeCreditFor::Marks, name: format!("{} agent marks", t.name.trim()), author, licence: t.share.licence.clone(), link: String::new() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{builtin_theme, check, THEME_DEFAULT};

    fn with(m: serde_json::Value) -> Theme {
        let mut t = builtin_theme(THEME_DEFAULT).unwrap().clone();
        t.marks = Some(serde_json::from_value(m).expect("marks read"));
        t
    }
    fn pixel_set() -> serde_json::Value {
        serde_json::to_value(phosphor_marks()).unwrap()
    }

    #[test]
    fn phosphor_is_the_first_whole_set_and_passes() {
        let p = builtin_theme("phosphor").expect("Phosphor is built in");
        let m = p.marks.as_ref().expect("Phosphor wears its marks");
        for k in &mark_agents().need {
            assert!(m.agents.contains_key(k), "Phosphor's set has {k}");
        }
        assert_eq!(check(p), Vec::<String>::new());
        // The same set on Next's grounds reads too.
        assert_eq!(check_marks(&with(pixel_set())), Vec::<String>::new());
    }

    #[test]
    fn a_set_that_misses_or_mixes_lists_every_problem() {
        let mut v = pixel_set();
        let a = v["agents"].as_object_mut().unwrap();
        a.remove("codex");
        a.remove("bot");
        a.insert("hal".into(), a["claude"].clone());
        a["cursor"] = serde_json::json!({"d": "M0 0h9v9z", "ink": {"light": "#000000", "dark": "#ffffff"}});
        a["muse"]["rows"][0] = "#.".into();
        a["pi"]["ink"]["light"] = "#f4f4f4".into();
        a["devin"]["ink"] = serde_json::Value::Null;
        let p = check_marks(&with(v));
        let has = |s: &str| p.iter().any(|x| x.contains(s));
        assert!(has("misses 2 of the agents Lumen knows: codex, bot"), "{p:?}");
        assert!(has("names agents Lumen does not know: hal"), "{p:?}");
        assert!(has("marks.agents.cursor gives a path in a pixel set"), "{p:?}");
        assert!(has("marks.agents.muse.rows must be 9 rows"), "{p:?}");
        assert!(has("In light, marks.agents.pi.ink.light \"#f4f4f4\""), "{p:?}");
        assert!(has("marks.agents.devin needs ink"), "{p:?}");
        assert_eq!(p.len(), 6, "{p:?}");
    }

    #[test]
    fn a_path_set_has_one_grid_and_one_stroke() {
        let ink = serde_json::json!({"light": "#1a1814", "dark": "#ece5d3"});
        let mut agents = serde_json::Map::new();
        for k in &mark_agents().need {
            let mut m = serde_json::json!({"d": "M4 4h16v16h-16z"});
            if k != "bot" {
                m["ink"] = ink.clone();
            }
            agents.insert(k.clone(), m);
        }
        let ok = serde_json::json!({"kind": "path", "grid": 24, "stroke": 2, "agents": agents.clone()});
        assert_eq!(check_marks(&with(ok)), Vec::<String>::new());
        let mut bad = serde_json::json!({"kind": "path", "grid": 24, "stroke": 9, "agents": agents});
        bad["agents"]["claude"]["d"] = "<script>".into();
        bad["agents"]["codex"] = serde_json::json!({"rows": ["#"], "ink": ink});
        bad["agents"]["bot"]["ink"] = ink;
        let p = check_marks(&with(bad));
        assert_eq!(p.len(), 4, "{p:?}");
        assert!(p[0].starts_with("marks.stroke must be from 0"), "{p:?}");
        let bad_kind = serde_json::json!({"kind": "emoji", "grid": 9, "agents": {}});
        assert_eq!(check_marks(&with(bad_kind)).len(), 1);
    }

    #[test]
    fn marks_round_trip_and_are_credited() {
        let mut t = with(pixel_set());
        t.by = crate::theme::ThemeBy::Agent;
        let text = serde_json::to_string(&t).unwrap();
        let back: Theme = serde_json::from_str(&text).unwrap();
        assert_eq!(back, t);
        let c = marks_credit(&t).unwrap();
        assert_eq!((c.name.as_str(), c.author.as_str()), ("Next agent marks", "Agent"));
        // A theme with none writes no field.
        assert!(!serde_json::to_string(builtin_theme(THEME_DEFAULT).unwrap()).unwrap().contains("\"marks\""));
    }
}
