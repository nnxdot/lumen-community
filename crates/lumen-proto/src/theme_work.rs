//! Round 26 (lane look, item 42; Sam: "Allow themes to change the look of line under the row and glow on its icon,
//! existing and new themes must not break"): how a theme draws a working thread's mark, the glow round its picture
//! and the line under its row (Settings → Appearance → Working threads picks which one shows). Each part may give its
//! colour, its thickness, its speed (or stillness) and its shape; what a theme leaves out is drawn as Next draws it,
//! so a theme without `work` looks exactly as before. The app checks the same rules (`lib/theme/work.ts`) and draws
//! them (`lib/theme/compile.ts`, `styles/comet.css`); a theme's stylesheet layer reaches the same two parts by their
//! hooks, `.wkl` (the line) and `.wkg` (the glow) (`theme.rs` `CSS_HOOKS`).
//!
//! ```text
//! work?: {
//!   line?: { colour?: "agent" | <token>, thickness?: 1..4 (px), speed?: still | slow | normal | fast, shape?: round | square },
//!   glow?: { colour?: "agent" | <token>, thickness?: 1..4 (px), speed?: still | slow | normal | fast, shape?: comet | ring }
//! }
//! ```
use serde::{Deserialize, Serialize};

use crate::theme::{theme_tokens, Theme};

string_enum!(
    /// How fast a working mark moves: `still` holds it as reduced motion does; `normal` is Next's.
    ThemeWorkSpeed { Still = "still", Slow = "slow", Normal = "normal", Fast = "fast" }
);
string_enum!(
    /// The line's ends: Next's `round`, or `square`.
    ThemeWorkLineShape { Round = "round", Square = "square" }
);
string_enum!(
    /// The glow: Next's `comet` (a tail turning round the picture), or a whole `ring` that breathes.
    ThemeWorkGlowShape { Comet = "comet", Ring = "ring" }
);

/// The thinnest and thickest a working mark may be drawn, in pixels.
pub const WORK_THICKNESS: (f64, f64) = (1.0, 4.0);
/// A working mark drawn in its agent's own colour (`ag-*`), as Next does.
pub const WORK_COLOUR_AGENT: &str = "agent";

/// The line under a working row.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeWorkLine {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<ThemeWorkSpeed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<ThemeWorkLineShape>,
}

/// The glow round a working row's picture.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeWorkGlow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<ThemeWorkSpeed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<ThemeWorkGlowShape>,
}

/// A theme's working marks.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeWork {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<ThemeWorkLine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glow: Option<ThemeWorkGlow>,
}

fn part(out: &mut Vec<String>, name: &str, colour: &Option<String>, thickness: Option<f64>, speed: Option<ThemeWorkSpeed>, shape_unknown: bool, shapes: &str) {
    if let Some(c) = colour {
        if c != WORK_COLOUR_AGENT && !theme_tokens().contains(c) {
            out.push(format!("work.{name}.colour \"{c}\" must be \"agent\" (each agent's own colour) or a token name (theme get lumen lists them)."));
        }
    }
    if let Some(t) = thickness {
        let (lo, hi) = WORK_THICKNESS;
        if !(t.is_finite() && t.fract() == 0.0 && (lo..=hi).contains(&t)) {
            out.push(format!("work.{name}.thickness must be a whole number of pixels from {lo} to {hi}, not {t}."));
        }
    }
    if speed == Some(ThemeWorkSpeed::Unknown) {
        out.push(format!("work.{name}.speed must be still, slow, normal or fast."));
    }
    if shape_unknown {
        out.push(format!("work.{name}.shape must be {shapes}."));
    }
}

/// Every reason a theme's working marks can't be used; empty when they may (or when it gives none).
pub fn check_work(t: &Theme) -> Vec<String> {
    let Some(w) = &t.work else { return Vec::new() };
    let mut out = Vec::new();
    if let Some(l) = &w.line {
        part(&mut out, "line", &l.colour, l.thickness, l.speed, l.shape == Some(ThemeWorkLineShape::Unknown), "round or square");
    }
    if let Some(g) = &w.glow {
        part(&mut out, "glow", &g.colour, g.thickness, g.speed, g.shape == Some(ThemeWorkGlowShape::Unknown), "comet or ring");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{base_theme, check};

    fn with(w: serde_json::Value) -> Theme {
        let mut v = serde_json::to_value(base_theme()).expect("serializes");
        v["id"] = "worky".into();
        v["name"] = "Worky".into();
        v["by"] = "agent".into();
        v["work"] = w;
        serde_json::from_value(v).expect("reads")
    }

    #[test]
    fn a_theme_without_work_is_as_before() {
        assert!(base_theme().work.is_none());
        assert!(check_work(base_theme()).is_empty());
        let v = serde_json::to_value(base_theme()).unwrap();
        assert!(v.get("work").is_none(), "left out when absent");
    }

    #[test]
    fn every_part_may_be_set() {
        let t = with(serde_json::json!({
            "line": {"colour": "acc", "thickness": 4, "speed": "slow", "shape": "square"},
            "glow": {"colour": "agent", "thickness": 1, "speed": "still", "shape": "ring"}
        }));
        assert_eq!(check_work(&t), Vec::<String>::new());
        assert!(check(&t).is_empty(), "{:?}", check(&t));
        let w = t.work.unwrap();
        assert_eq!(w.line.unwrap().shape, Some(ThemeWorkLineShape::Square));
        assert_eq!(w.glow.unwrap().speed, Some(ThemeWorkSpeed::Still));
        assert!(check_work(&with(serde_json::json!({"line": {}}))).is_empty(), "an empty part is Next's");
    }

    #[test]
    fn what_it_refuses_says_why() {
        let t = with(serde_json::json!({
            "line": {"colour": "teal", "thickness": 9, "speed": "warp", "shape": "wavy"},
            "glow": {"thickness": 2.5, "shape": "square"}
        }));
        let p = check_work(&t);
        assert_eq!(p.len(), 6, "{p:?}");
        assert!(p.iter().any(|m| m.contains("work.line.colour \"teal\"")));
        assert!(p.iter().any(|m| m.contains("work.line.thickness") && m.contains("not 9")));
        assert!(p.iter().any(|m| m.contains("work.line.speed")));
        assert!(p.iter().any(|m| m.contains("work.line.shape must be round or square")));
        assert!(p.iter().any(|m| m.contains("work.glow.thickness") && m.contains("2.5")));
        assert!(p.iter().any(|m| m.contains("work.glow.shape must be comet or ring")));
        assert!(check(&t).iter().any(|m| m.starts_with("work.")), "the theme check says them too");
    }
}
