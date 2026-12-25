//! Themes (`docs/THEMES.md`): a theme file (`lumen-theme/1`), its checks, and the methods and events that keep themes
//! in the engine. A theme is settings, never code: colours for light and dark, fonts from the ones the app ships,
//! corners, spacing, rules, the icon set, the material, the motion, a suggested background, and an optional stylesheet
//! layer held to an allow-list. [`check`] is the one judge, the same in the app (`lib/theme/format.ts`, checked
//! against the same cases in `fixtures/themes/cases.json`); a refused theme says why in words an agent can act on.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

use serde::{Deserialize, Serialize};

use crate::*;

include!(concat!(env!("OUT_DIR"), "/builtin_themes.rs"));

/// The feature an engine that keeps themes names.
pub const FEATURE_THEMES: &str = "themes";
/// The format line every theme file carries.
pub const THEME_FORMAT: &str = "lumen-theme/1";
/// The theme everything starts with, and goes back to: Next (its file is `lumen.json`).
pub const THEME_DEFAULT: &str = "lumen";
/// Versions kept for each theme.
pub const THEME_VERSIONS_KEPT: usize = 50;
/// The most themes a computer keeps (built-in ones not counted).
pub const THEMES_MOST: usize = 200;
/// The most bytes a theme's stylesheet layer has, and the most rules.
pub const THEME_CSS_BYTES: usize = 16_000;
pub const THEME_CSS_RULES: usize = 200;
/// The most characters a theme's id and name have.
pub const THEME_ID_CHARS: usize = 40;
pub const THEME_NAME_CHARS: usize = 60;
/// The lowest contrast text may have against its ground (UI-RULES.md rule 12).
pub const THEME_CONTRAST: f64 = 4.5;
/// The fonts the app ships, the only ones a theme may name.
pub const SHIPPED_FONTS: &[&str] = &["Figtree", "JetBrains Mono", "Silkscreen"];

/// Round 17: a font a theme may name besides the shipped ones: a Google Fonts family, by its name (letters, digits and
/// single spaces, 1 to 40 characters, starting with a letter: "Nunito", "IBM Plex Sans"). The engine fetches it once
/// from Google's own font service and keeps it (`theme.font`); the app never loads it from the internet.
pub fn web_font_name(f: &str) -> bool {
    let b = f.as_bytes();
    !b.is_empty()
        && b.len() <= 40
        && b[0].is_ascii_alphabetic()
        && !f.ends_with(' ')
        && !f.contains("  ")
        && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b' ')
}

/// Whether a theme may name this font: one Lumen ships, or a Google Fonts family name.
pub fn font_allowed(f: &str) -> bool {
    SHIPPED_FONTS.contains(&f) || web_font_name(f)
}

/// `theme.icons`: the glyphs of a theme's icon set, cleaned, for every icon name Lumen uses (fetched once on first ask).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeIconsParams {
    pub icon_set: ThemeIconSet,
}

/// One glyph: its SVG body (cleaned: shapes only) and its box.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeGlyph {
    pub body: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeIconsReply {
    pub set: String,
    /// The set's name, its author and its licence, for the credit.
    pub credit: String,
    pub icons: BTreeMap<String, ThemeGlyph>,
}

/// `theme.font`: a Google Fonts family the engine keeps, as its faces (fetched once on first ask).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeFontParams {
    pub family: String,
    /// r18-agyuse: only a preview, for the font menu's row: the family's name in its regular face (Google's `text=`,
    /// a few KB), kept apart from the real fonts in a small capped cache. Choosing the family still fetches it whole.
    /// An engine from before takes it as a whole family's ask.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub preview: bool,
}

/// One face of a kept family: its weight, style, the characters it covers and its woff2 bytes, base64url.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeFontFace {
    pub weight: String,
    pub style: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unicode_range: String,
    pub data: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeFontReply {
    pub family: String,
    pub faces: Vec<ThemeFontFace>,
}
/// The hooks a theme's stylesheet layer may select (THEMES.md, "The stylesheet layer"): each a class the app keeps.
pub const CSS_HOOKS: &[&str] = &[
    "lst", "det", "dh", "comp", "conv", "msg", "bub", "md", "ir", "k", "ib", "pop", "card", "hd", "srow", "chip",
    "sdlg", "toast",
    // Round 23 (lane themes): an agent's row in Settings → Agents, and a reach request's rows in a thread.
    "avl", "rqb",
    // Round 26 (lane look): a working row's line and the glow round its picture (`theme_work.rs`).
    "wkl", "wkg", "endc",
];
/// What a hook may be qualified by: its state.
pub const CSS_STATES: &[&str] = &["on", "sel"];

string_enum!(
    /// Who made a theme: Lumen (built in), an agent with Lumen's `theme` tool, or the person.
    ThemeBy { Lumen = "lumen", Agent = "agent", Person = "person" }
);
string_enum!(ThemeTitleCase { None = "none", Upper = "upper" });
string_enum!(ThemeDensity { Compact = "compact", Normal = "normal", Roomy = "roomy" });
string_enum!(
    /// `hairline`: 1-px rules between panes, rows and boxes, as Phosphor.
    ThemeRules { None = "none", Hairline = "hairline" }
);
string_enum!(
    /// `set` (round 17): an approved open-licence icon set the engine fetches from Iconify (`Theme::icon_set`).
    ThemeIcons { Solar = "solar", Pixel = "pixel", Set = "set" }
);

/// Round 17: the icon set a theme with `icons: "set"` uses: one of [`ICON_SETS`], and a map from Lumen's icon names to
/// the set's own where the names differ. The set must then have a glyph for every name Lumen uses ([`app_icon_names`]),
/// or the theme is refused with the names still missing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeIconSet {
    pub set: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub map: BTreeMap<String, String>,
}

/// The icon sets a theme may use: Iconify prefixes whose licence lets Lumen draw them (and the licence, as Iconify's
/// collection info gives it). The engine reads the licence again from Iconify's own collection info when it fetches a
/// set and refuses one whose licence is not in [`ICON_LICENCES`].
pub const ICON_SETS: &[(&str, &str, &str)] = &[
    ("tabler", "Tabler Icons", "MIT"),
    ("lucide", "Lucide", "ISC"),
    ("mdi", "Material Design Icons", "Apache-2.0"),
    ("material-symbols", "Material Symbols", "Apache-2.0"),
    ("ph", "Phosphor Icons", "MIT"),
    ("heroicons", "Heroicons", "MIT"),
    ("carbon", "Carbon", "Apache-2.0"),
    ("iconoir", "Iconoir", "MIT"),
    ("bi", "Bootstrap Icons", "MIT"),
    ("fluent", "Fluent UI System Icons", "MIT"),
    ("mingcute", "MingCute Icon", "Apache-2.0"),
    ("pixelarticons", "Pixelarticons", "MIT"),
];
/// Licences (SPDX) under which a set may be used; CC-BY with its credit kept (About → Licences).
pub const ICON_LICENCES: &[&str] = &["MIT", "Apache-2.0", "ISC", "CC0-1.0", "CC-BY-4.0", "CC-BY-3.0"];

/// Every icon name the app draws (the same list `r16phosphor` holds every pixel glyph to): the app's own table.
pub fn app_icon_names() -> &'static [String] {
    static N: OnceLock<Vec<String>> = OnceLock::new();
    N.get_or_init(|| {
        let v: serde_json::Value = serde_json::from_str(include_str!("../../../app/tools/pixel-icons.json")).expect("the app's icon table reads");
        v["map"].as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default()
    })
}

/// An icon's name in a set, as Iconify writes them: lower case letters, digits and single dashes.
pub fn icon_name_ok(n: &str) -> bool {
    !n.is_empty() && n.len() <= 64 && !n.starts_with('-') && !n.ends_with('-') && !n.contains("--") && n.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
string_enum!(
    /// `oil`: Phosphor's dither material.
    ThemeMaterial { None = "none", Oil = "oil" }
);
string_enum!(
    /// `dissolve`: the Bayer dissolve as the only entrance motion.
    ThemeMotion { Normal = "normal", Dissolve = "dissolve" }
);
string_enum!(
    /// Round 28 (items 106, 107): the motion inside the effort capsule's fill. Left out of a theme: `pixels` with the
    /// `oil` material, else `sheen` (Next's).
    ThemeFillMotion { None = "none", Sheen = "sheen", Drift = "drift", Grain = "grain", Sparkle = "sparkle", Pixels = "pixels" }
);
string_enum!(ThemeScene { None = "none", Dunes = "dunes", Glow = "glow", Tide = "tide" });
string_enum!(ThemeStrength { Quiet = "quiet", Clear = "clear" });

/// The colours of each mode: token name (today's `--color-*` without the prefix) to a CSS colour. A token left out
/// keeps Next's value for that mode.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeModes {
    #[serde(default)]
    pub light: BTreeMap<String, String>,
    #[serde(default)]
    pub dark: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeFonts {
    pub body: String,
    pub mono: String,
    pub title: String,
    pub title_case: ThemeTitleCase,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeShape {
    /// 1 is today's roundness, 0 square corners everywhere.
    pub radius: f64,
}

/// The background a theme suggests (the person's own choice on each device wins).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeBackground {
    pub scene: ThemeScene,
    pub strength: ThemeStrength,
    /// A token name.
    pub ink: String,
}

/// A theme file, `lumen-theme/1`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Theme {
    pub format: String,
    pub id: String,
    pub name: String,
    pub by: ThemeBy,
    pub modes: ThemeModes,
    pub fonts: ThemeFonts,
    pub shape: ThemeShape,
    pub density: ThemeDensity,
    pub rules: ThemeRules,
    pub icons: ThemeIcons,
    pub material: ThemeMaterial,
    pub motion: ThemeMotion,
    /// Round 28: the motion inside the effort capsule's fill (left out: the material decides).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill_motion: Option<ThemeFillMotion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<ThemeBackground>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css: Option<String>,
    /// Round 17: with `icons: "set"`, which set and how Lumen's names map to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_set: Option<ThemeIconSet>,
    /// Round 18: who made it, what it is, its version and licence, and its credits (`themeshare.rs`).
    #[serde(flatten)]
    pub share: ThemeShare,
    /// Round 18 (lane marks): its own agent marks, one for every agent Lumen knows (`marks.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marks: Option<crate::marks::ThemeMarks>,
    /// Round 26 (lane look): how it draws a working thread's glow and line (`theme_work.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work: Option<crate::theme_work::ThemeWork>,
    /// Round 28 (lane folders): a folder's icon and picture where it has none, and a new folder's name (`thread_folders.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folders: Option<crate::thread_folders::ThemeFolders>,
}

/// A theme as the engine keeps it: the file, its version (1 up, one per save), when and by whom it was saved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeKept {
    pub theme: Theme,
    pub version: u32,
    pub saved_at: Time,
    pub saved_by: ThemeBy,
    /// What the save was ("Restored version 3", "Made by Claude Code in “Tidy the docs”").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Built into the app: never changed, renamed or deleted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub builtin: bool,
}

/// One kept version, for History.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeVersion {
    pub version: u32,
    pub saved_at: Time,
    pub saved_by: ThemeBy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// `theme.list`'s reply: every theme, built-in first, then by name; and the computer's default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeListReply {
    pub themes: Vec<ThemeKept>,
    pub default_theme: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeGetParams {
    pub id: String,
    /// A kept version; absent: the newest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeGetReply {
    pub theme: ThemeKept,
    /// Every kept version, newest first.
    pub history: Vec<ThemeVersion>,
}

/// `theme.save`: a new theme, or a new version of one. Refused, with every reason, when [`check`] finds any.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeSaveParams {
    pub theme: Theme,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeReply {
    pub theme: ThemeKept,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeRestoreParams {
    pub id: String,
    pub version: u32,
}

/// `theme.use`: the computer's default theme; every device that follows the default repaints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeUseParams {
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeUseReply {
    pub default_theme: String,
}

/// `theme.report`: a device put a theme on its page and checked it there (THEMES.md, "The live check"): `problems`
/// empty, it passed; otherwise it went back to the look before and says why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeReportParams {
    pub id: String,
    pub version: u32,
    #[serde(default)]
    pub problems: Vec<String>,
}

/// `theme`: a theme was saved or restored (on this computer or, through a link, another of the set).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeEvent {
    pub theme: ThemeKept,
}

// ---------------------------------------------------------------------------------------------------------------
// The built-in themes

/// Every built-in theme, read from its file once. A file that does not read is left out (and fails the tests).
pub fn builtin_themes() -> &'static [Theme] {
    static ALL: OnceLock<Vec<Theme>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut v: Vec<Theme> = BUILTIN_THEMES.iter().filter_map(|(_, text)| serde_json::from_str(text).ok()).map(crate::marks::with_builtin_marks).collect();
        // Next first, then by name.
        v.sort_by(|a, b| (a.id != THEME_DEFAULT).cmp(&(b.id != THEME_DEFAULT)).then(a.name.cmp(&b.name)));
        v
    })
}

/// A built-in theme by id.
pub fn builtin_theme(id: &str) -> Option<&'static Theme> {
    builtin_themes().iter().find(|t| t.id == id)
}

/// Next's own look: the base every theme's left-out tokens fall back to.
pub fn base_theme() -> &'static Theme {
    static EMPTY: OnceLock<Theme> = OnceLock::new();
    builtin_theme(THEME_DEFAULT).unwrap_or_else(|| {
        EMPTY.get_or_init(|| Theme {
            format: THEME_FORMAT.into(),
            id: THEME_DEFAULT.into(),
            name: "Next".into(),
            by: ThemeBy::Lumen,
            modes: ThemeModes::default(),
            fonts: ThemeFonts {
                body: "Figtree".into(),
                mono: "JetBrains Mono".into(),
                title: "Figtree".into(),
                title_case: ThemeTitleCase::None,
            },
            shape: ThemeShape { radius: 1.0 },
            density: ThemeDensity::Normal,
            rules: ThemeRules::None,
            icons: ThemeIcons::Solar,
            material: ThemeMaterial::None,
            motion: ThemeMotion::Normal,
            fill_motion: None,
            background: None,
            css: None,
            icon_set: None,
            share: ThemeShare::default(),
            marks: None,
            work: None,
            folders: None,
        })
    })
}

/// Every token name a theme may set: Next's, in either mode.
pub fn theme_tokens() -> &'static BTreeSet<String> {
    static T: OnceLock<BTreeSet<String>> = OnceLock::new();
    T.get_or_init(|| {
        let b = base_theme();
        b.modes.light.keys().chain(b.modes.dark.keys()).cloned().collect()
    })
}

// ---------------------------------------------------------------------------------------------------------------
// The checks

/// The pairs of text and its ground that must read at [`THEME_CONTRAST`] or better in both modes: (text, ground). A
/// text starting with `#` is a fixed colour the app draws (the white of a tooltip on the key colour).
pub const CONTRAST_PAIRS: &[(&str, &str)] = &[
    ("tx", "g"),
    ("tx", "side"),
    ("tx", "ground-side"),
    ("tx", "ground-list"),
    ("tx", "ground-detail"),
    ("tx", "s1"),
    ("tx", "s2"),
    ("tx", "hov"),
    ("tx", "sel"),
    ("tx", "pop"),
    ("tx", "raise"),
    ("tx", "chosen"),
    ("tx", "head"),
    ("tx", "side-hov"),
    ("tx", "side-sel"),
    ("tx", "key-soft"),
    ("tx", "acc-pale"),
    ("tx", "dadd"),
    ("tx", "ddel"),
    ("m1", "g"),
    ("m1", "side"),
    ("m1", "ground-side"),
    ("m1", "ground-list"),
    ("m1", "ground-detail"),
    ("m1", "s1"),
    ("m1", "s2"),
    ("m1", "hov"),
    ("m1", "sel"),
    ("m1", "pop"),
    ("m1", "raise"),
    ("m1", "chosen"),
    ("m1", "head"),
    ("m1", "side-hov"),
    ("m1", "side-sel"),
    ("m2", "g"),
    ("m2", "side"),
    ("m2", "ground-side"),
    ("m2", "ground-list"),
    ("m2", "ground-detail"),
    ("m2", "s1"),
    ("m2", "hov"),
    ("m2", "sel"),
    ("m2", "pop"),
    ("m2", "raise"),
    ("m2", "head"),
    ("acc-on", "acc"),
    ("acc-on", "acc-hov"),
    ("send-tx", "send"),
    ("send-tx", "send-hov"),
    ("ink-key-tx", "ink-key"),
    ("ink-key-tx", "ink-key-hov"),
    ("mine-tx", "mine"),
    ("pill-tx", "pill"),
    // Round 23 (lane themes): the words drawn on a deep fill, the key's tooltip and a toast are the on-fill token (white
    // in Next's own look), where they were white written into the stylesheets.
    ("on-fill", "key"),
    ("on-fill", "fill-green"),
    ("on-fill", "fill-red"),
    ("on-fill", "fill-amber"),
    ("on-fill", "fill-grey"),
    ("acc-tx", "g"),
    ("acc-tx", "ground-detail"),
    ("acc-tx", "ground-list"),
    ("acc-tx", "pop"),
    ("acc-tx", "raise"),
    ("acc-tx", "s1"),
    ("acc-tx", "acc-pale"),
    ("amber", "amberbg"),
    ("amberlab", "amberbg"),
    ("red", "redbg"),
    ("green", "greenbg"),
    ("ask", "askbg"),
    ("needtx", "needbg"),
    ("chgtx", "chgbg"),
    ("lv-plan", "askbg"),
    ("lv-edit", "amberbg"),
    ("lv-auto", "greenbg"),
    ("lv-full", "redbg"),
    ("saystx", "saysbg"),
    ("bot", "botbg"),
    ("dhunktx", "dhunk"),
    ("revtx", "greenbg"),
    ("code", "s1"),
    ("red", "g"),
    ("red", "pop"),
    ("green", "g"),
    ("amber", "g"),
    ("ask", "g"),
    // Round 28: the level's name on the effort capsule's fill, at its start, middle and end.
    ("effort-word", "effort-1"),
    ("effort-word", "effort-2"),
    ("effort-word", "effort-3"),
];

/// A colour as red, green, blue (0 to 255) and alpha (0 to 1).
pub type Rgba = [f64; 4];

/// Reads a CSS colour a theme may give: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb()`/`rgba()` (commas or spaces,
/// an alpha after `/` or as the fourth number), `transparent`. `var(--color-x)` is a reference, read by
/// [`Effective`]; anything else is not a colour here.
pub fn parse_colour(v: &str) -> Option<Rgba> {
    let v = v.trim();
    if v.eq_ignore_ascii_case("transparent") {
        return Some([0.0, 0.0, 0.0, 0.0]);
    }
    if let Some(h) = v.strip_prefix('#') {
        if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let full: String = match h.len() {
            3 | 4 => h.chars().flat_map(|c| [c, c]).collect(),
            6 | 8 => h.to_string(),
            _ => return None,
        };
        let n = |i: usize| u8::from_str_radix(&full[i..i + 2], 16).ok().map(f64::from);
        let a = if full.len() == 8 { n(6)? / 255.0 } else { 1.0 };
        return Some([n(0)?, n(2)?, n(4)?, a]);
    }
    let lower = v.to_ascii_lowercase();
    if let Some(mix) = lower.strip_prefix("color-mix(").and_then(|m| m.strip_suffix(')')) {
        return parse_mix(mix);
    }
    let inner = lower.strip_prefix("rgba(").or_else(|| lower.strip_prefix("rgb("))?.strip_suffix(')')?;
    let parts: Vec<&str> =
        inner.split(|c: char| c == ',' || c == '/' || c.is_whitespace()).filter(|s| !s.is_empty()).collect();
    if parts.len() != 3 && parts.len() != 4 {
        return None;
    }
    let mut out = [0.0, 0.0, 0.0, 1.0];
    for (i, p) in parts.iter().enumerate() {
        let (num, pct) = match p.strip_suffix('%') {
            Some(n) => (n.parse::<f64>().ok()?, true),
            None => (p.parse::<f64>().ok()?, false),
        };
        if !num.is_finite() {
            return None;
        }
        out[i] = if i < 3 {
            if pct { num * 2.55 } else { num }
        } else if pct {
            num / 100.0
        } else {
            num
        };
    }
    let ok = out[..3].iter().all(|c| (0.0..=255.0).contains(c)) && (0.0..=1.0).contains(&out[3]);
    ok.then_some(out)
}

/// `color-mix(in srgb, a p%, b q%)`'s inside (each colour a plain one, percentages optional), mixed as CSS does: with
/// premultiplied alpha.
fn parse_mix(m: &str) -> Option<Rgba> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for c in m.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(std::mem::take(&mut cur));
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    parts.push(cur);
    if parts.len() != 3 || parts[0].trim() != "in srgb" {
        return None;
    }
    let side = |s: &str| -> Option<(Rgba, Option<f64>)> {
        let s = s.trim();
        match s.rsplit_once(' ') {
            Some((c, p)) if p.ends_with('%') => {
                let n: f64 = p.trim_end_matches('%').parse().ok()?;
                (0.0..=100.0).contains(&n).then_some(())?;
                Some((parse_colour(c)?, Some(n / 100.0)))
            }
            _ => Some((parse_colour(s)?, None)),
        }
    };
    let (a, pa) = side(&parts[1])?;
    let (b, pb) = side(&parts[2])?;
    let (pa, pb) = match (pa, pb) {
        (Some(x), Some(y)) if x + y > 0.0 => (x / (x + y), y / (x + y)),
        (Some(x), None) => (x, 1.0 - x),
        (None, Some(y)) => (1.0 - y, y),
        (None, None) => (0.5, 0.5),
        _ => return None,
    };
    let alpha = a[3] * pa + b[3] * pb;
    if alpha <= 0.0 {
        return Some([0.0, 0.0, 0.0, 0.0]);
    }
    let ch = |i: usize| (a[i] * a[3] * pa + b[i] * b[3] * pb) / alpha;
    Some([ch(0), ch(1), ch(2), alpha])
}

/// `var(--color-x)` → `x`.
pub fn colour_ref(v: &str) -> Option<&str> {
    let r = v.trim().strip_prefix("var(")?.strip_suffix(')')?.trim().strip_prefix("--color-")?;
    (!r.is_empty() && r.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')).then_some(r)
}

fn lum(c: &Rgba) -> f64 {
    let f = |x: f64| {
        let x = x / 255.0;
        if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

/// `top` drawn over the opaque `under`.
pub fn over(top: &Rgba, under: &Rgba) -> Rgba {
    let a = top[3];
    [top[0] * a + under[0] * (1.0 - a), top[1] * a + under[1] * (1.0 - a), top[2] * a + under[2] * (1.0 - a), 1.0]
}

/// Round 17: the colour nearest `f` (toward black or white, whichever reads better on `b`) that reads 4.5:1 on `b`,
/// as #rrggbb.
pub fn readable_near(f: &Rgba, b: &Rgba) -> String {
    let to: Rgba = if contrast(&[0.0, 0.0, 0.0, 1.0], b) >= contrast(&[255.0, 255.0, 255.0, 1.0], b) { [0.0, 0.0, 0.0, 1.0] } else { [255.0, 255.0, 255.0, 1.0] };
    let mut c = to;
    for i in 0..=40 {
        let t = i as f64 / 40.0;
        c = [f[0] + (to[0] - f[0]) * t, f[1] + (to[1] - f[1]) * t, f[2] + (to[2] - f[2]) * t, 1.0];
        let hex = |x: f64| x.round().clamp(0.0, 255.0) as u8;
        let r = [hex(c[0]) as f64, hex(c[1]) as f64, hex(c[2]) as f64, 1.0];
        if contrast(&r, b) >= THEME_CONTRAST + 0.05 {
            c = r;
            break;
        }
    }
    format!("#{:02x}{:02x}{:02x}", c[0].round() as u8, c[1].round() as u8, c[2].round() as u8)
}

/// The contrast of two opaque colours, 1 to 21.
pub fn contrast(a: &Rgba, b: &Rgba) -> f64 {
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// A mode's colours as a theme gives them, over Next's: each token's own value or Next's, references followed.
pub struct Effective<'a> {
    pub own: &'a BTreeMap<String, String>,
    pub base: &'a BTreeMap<String, String>,
}

impl Effective<'_> {
    /// A token's colour, its references followed (at most eight deep); `None` when it has none or does not read.
    pub fn colour(&self, token: &str) -> Option<Rgba> {
        let mut t = token.to_string();
        for _ in 0..8 {
            let v = self.own.get(&t).or_else(|| self.base.get(&t))?;
            match colour_ref(v) {
                Some(r) => t = r.to_string(),
                None => return parse_colour(v),
            }
        }
        None
    }
}

fn mode_words(dark: bool) -> &'static str {
    if dark { "dark" } else { "light" }
}

fn fmt_ratio(r: f64) -> String {
    format!("{:.2}", (r * 100.0).floor() / 100.0)
}

/// Every reason a theme can't be used, in words an agent can act on; empty when it may be.
pub fn check(t: &Theme) -> Vec<String> {
    let mut out = Vec::new();
    if t.format != THEME_FORMAT {
        out.push(format!("format must be \"{THEME_FORMAT}\", not \"{}\".", t.format));
    }
    let id_ok = !t.id.is_empty()
        && t.id.chars().count() <= THEME_ID_CHARS
        && t.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !t.id.starts_with('-');
    if !id_ok {
        out.push(format!(
            "id \"{}\" must be 1 to {THEME_ID_CHARS} lowercase letters, digits and dashes, not starting with a dash.",
            t.id
        ));
    }
    let name = t.name.trim();
    if name.is_empty() || name.chars().count() > THEME_NAME_CHARS || name.chars().any(char::is_control) {
        out.push(format!("name must be 1 to {THEME_NAME_CHARS} characters of plain text."));
    }
    for (field, unknown) in [
        ("by", t.by == ThemeBy::Unknown),
        ("fonts.titleCase", t.fonts.title_case == ThemeTitleCase::Unknown),
        ("density", t.density == ThemeDensity::Unknown),
        ("rules", t.rules == ThemeRules::Unknown),
        ("icons", t.icons == ThemeIcons::Unknown),
        ("material", t.material == ThemeMaterial::Unknown),
        ("motion", t.motion == ThemeMotion::Unknown),
        ("fillMotion", t.fill_motion == Some(ThemeFillMotion::Unknown)),
    ] {
        if unknown {
            out.push(format!("{field} has a value this Lumen does not know; see THEMES.md for the choices."));
        }
    }
    out.extend(check_share(&t.share));
    out.extend(crate::marks::check_marks(t));
    out.extend(crate::theme_work::check_work(t));
    out.extend(crate::thread_folders::check_theme_folders(t.folders.as_ref()));
    // Round 17: an icon set is one of the approved ones, its map from Lumen's names to the set's.
    match (&t.icons, &t.icon_set) {
        (ThemeIcons::Set, None) => out.push("icons \"set\" needs iconSet: {set, map}.".into()),
        (ThemeIcons::Set, Some(s)) => {
            if !ICON_SETS.iter().any(|(p, _, _)| *p == s.set) {
                out.push(format!(
                    "iconSet.set \"{}\" is not an approved icon set; use one of {}.",
                    s.set,
                    ICON_SETS.iter().map(|(p, _, _)| *p).collect::<Vec<_>>().join(", ")
                ));
            }
            let names = app_icon_names();
            if s.map.len() > names.len() {
                out.push("iconSet.map has more names than Lumen has icons.".into());
            }
            let bad: Vec<&str> = s.map.keys().filter(|k| !names.contains(k)).map(String::as_str).take(10).collect();
            if !bad.is_empty() {
                out.push(format!("iconSet.map names icons Lumen does not have: {}.", bad.join(", ")));
            }
            let bad: Vec<&str> = s.map.values().filter(|v| !icon_name_ok(v)).map(String::as_str).take(10).collect();
            if !bad.is_empty() {
                out.push(format!("iconSet.map gives names no icon set has (lower case, digits and dashes): {}.", bad.join(", ")));
            }
        }
        (_, Some(_)) => out.push("iconSet is only for icons \"set\".".into()),
        _ => {}
    }
    for (field, f) in [("fonts.body", &t.fonts.body), ("fonts.mono", &t.fonts.mono), ("fonts.title", &t.fonts.title)] {
        if !font_allowed(f) {
            out.push(format!(
                "{field} \"{f}\" is not a font Lumen ships; use one of {}, or a Google Fonts family by its name (letters, digits and spaces), which Lumen fetches once and keeps.",
                SHIPPED_FONTS.join(", ")
            ));
        }
    }
    if !(t.shape.radius.is_finite() && (0.0..=1.0).contains(&t.shape.radius)) {
        out.push("shape.radius must be from 0 (square corners) to 1 (Next's roundness).".into());
    }
    let tokens = theme_tokens();
    if let Some(bg) = &t.background {
        if bg.scene == ThemeScene::Unknown || bg.strength == ThemeStrength::Unknown {
            out.push("background has a scene or strength this Lumen does not know (scenes: none, dunes, glow, tide; strength: quiet, clear).".into());
        }
        if !tokens.contains(&bg.ink) {
            out.push(format!("background.ink \"{}\" is not a token name.", bg.ink));
        }
    }
    let base = base_theme();
    for (dark, own, base_mode) in [(false, &t.modes.light, &base.modes.light), (true, &t.modes.dark, &base.modes.dark)]
    {
        let m = mode_words(dark);
        let mut bad_tokens = false;
        for (k, v) in own {
            if !tokens.contains(k) {
                out.push(format!("modes.{m}.{k} is not a token Lumen has (names are today's --color-* without the prefix; theme get lumen lists them)."));
                bad_tokens = true;
            } else if v.len() > 64 || (parse_colour(v).is_none() && colour_ref(v).is_none_or(|r| !tokens.contains(r))) {
                out.push(format!(
                    "modes.{m}.{k} \"{v}\" is not a colour (use #rrggbb, rgb(), rgba() or var(--color-<token>))."
                ));
                bad_tokens = true;
            }
        }
        if bad_tokens {
            continue;
        }
        let e = Effective { own, base: base_mode };
        let page = e.colour("g").map(|c| over(&c, &[255.0, 255.0, 255.0, 1.0])).unwrap_or([255.0, 255.0, 255.0, 1.0]);
        for (fg, bg) in CONTRAST_PAIRS {
            let Some(b) = e.colour(bg) else { continue };
            let f = if fg.starts_with('#') { parse_colour(fg) } else { e.colour(fg) };
            let Some(f) = f else { continue };
            let b = if b[3] < 1.0 { over(&b, &page) } else { b };
            let f = if f[3] < 1.0 { over(&f, &b) } else { f };
            let r = contrast(&f, &b);
            if r < THEME_CONTRAST {
                let who = if fg.starts_with('#') {
                    format!("the white text Lumen draws on {bg}")
                } else {
                    format!("{fg} on {bg}")
                };
                // Round 17: an example that would read, so an agent fixes it on its next try.
                let hint = if fg.starts_with('#') {
                    String::new()
                } else {
                    let s = readable_near(&f, &b);
                    format!(" For example modes.{m}.{fg} \"{s}\" reads {}:1 on this {bg}.", fmt_ratio(contrast(&parse_colour(&s).unwrap_or(f), &b)))
                };
                out.push(format!(
                    "In {m}, {who} is {}:1; text needs {THEME_CONTRAST}:1 or more. Change {} or {bg}.{hint}",
                    fmt_ratio(r),
                    if fg.starts_with('#') { bg } else { fg }
                ));
            }
        }
    }
    if let Some(css) = &t.css {
        out.extend(check_css(css));
    }
    out
}

// ---------------------------------------------------------------------------------------------------------------
// The stylesheet layer

/// A property the layer may set, and what its value may be.
#[derive(Clone, Copy, PartialEq)]
enum Val {
    /// Colours only.
    Colour,
    /// A border: widths 0 to 4 px, a style, colours.
    Border,
    /// Widths 0 to 4 px.
    BorderWidth,
    /// solid, dashed, dotted, none.
    BorderStyle,
    /// 0 to 24 px, or up to 50%.
    Radius,
    /// `none` only.
    ShadowOff,
    /// Shipped fonts.
    Family,
    /// 300 to 800, normal, bold.
    Weight,
    /// normal, italic.
    Style,
    /// -1 to 3 px, or -0.05 to 0.2 em.
    Spacing,
    /// none, uppercase, lowercase, capitalize.
    Case,
    /// 11 to 24 px.
    Size,
    /// 1 to 2, or 12 to 32 px.
    Leading,
    /// 0 to 24 px (or 1.5 em) each.
    Pad,
}

fn property(p: &str) -> Option<Val> {
    use Val::*;
    Some(match p {
        "color"
        | "background-color"
        | "background"
        | "border-color"
        | "outline-color"
        | "text-decoration-color"
        | "caret-color"
        | "accent-color"
        | "border-top-color"
        | "border-right-color"
        | "border-bottom-color"
        | "border-left-color" => Colour,
        "border" | "border-top" | "border-right" | "border-bottom" | "border-left" => Border,
        "border-width" | "border-top-width" | "border-right-width" | "border-bottom-width" | "border-left-width" => {
            BorderWidth
        }
        "border-style" | "border-top-style" | "border-right-style" | "border-bottom-style" | "border-left-style" => {
            BorderStyle
        }
        "border-radius"
        | "border-top-left-radius"
        | "border-top-right-radius"
        | "border-bottom-left-radius"
        | "border-bottom-right-radius" => Radius,
        "box-shadow" => ShadowOff,
        "font-family" => Family,
        "font-weight" => Weight,
        "font-style" => Style,
        "letter-spacing" => Spacing,
        "text-transform" => Case,
        "font-size" => Size,
        "line-height" => Leading,
        "padding" | "padding-top" | "padding-right" | "padding-bottom" | "padding-left" | "gap" | "row-gap"
        | "column-gap" => Pad,
        _ => return None,
    })
}

/// Why a property that is not allowed isn't, in words.
fn not_allowed_why(p: &str) -> &'static str {
    match p {
        "position" | "top" | "left" | "right" | "bottom" | "inset" | "margin" | "float" | "z-index" | "transform"
        | "translate" | "rotate" | "scale" => "a theme changes how things look, never where they are",
        "display" | "visibility" | "opacity" | "content" | "clip" | "clip-path" | "overflow" | "filter" => {
            "a theme never hides or replaces anything"
        }
        "pointer-events" | "cursor" | "user-select" => "a theme never changes what can be pressed",
        "animation" | "transition" => "motion is the theme's `motion` setting, not its stylesheet",
        "background-image" | "list-style-image" | "border-image" | "mask" => {
            "nothing is loaded or drawn from a picture"
        }
        _ if p.contains("width") || p.contains("height") || p.starts_with("margin") => {
            "a theme never changes sizes or where things are"
        }
        _ => "it is not on the list of look properties in THEMES.md",
    }
}

fn number_unit(v: &str) -> Option<(f64, &str)> {
    let i = v.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+')).unwrap_or(v.len());
    let n: f64 = v[..i].parse().ok()?;
    n.is_finite().then_some((n, &v[i..]))
}

fn length_in(v: &str, px: (f64, f64), em: (f64, f64), pct: Option<f64>) -> bool {
    if v == "0" {
        return px.0 <= 0.0 && px.1 >= 0.0;
    }
    match number_unit(v) {
        Some((n, "px")) => n >= px.0 && n <= px.1,
        Some((n, "em" | "rem")) => n >= em.0 && n <= em.1,
        Some((n, "%")) => pct.is_some_and(|m| (0.0..=m).contains(&n)),
        _ => false,
    }
}

fn colour_word(v: &str) -> bool {
    let tokens = theme_tokens();
    parse_colour(v).is_some()
        || colour_ref(v).is_some_and(|r| tokens.contains(r))
        || matches!(v.to_ascii_lowercase().as_str(), "currentcolor" | "inherit")
}

/// Splits a value into words, keeping a function's brackets together (`rgb(1, 2, 3)` is one word).
fn words(v: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    for c in v.chars() {
        match c {
            '(' => {
                depth += 1;
                cur.push(c);
            }
            ')' => {
                depth -= 1;
                cur.push(c);
            }
            c if c.is_whitespace() && depth == 0 => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn value_ok(kind: Val, v: &str) -> bool {
    use Val::*;
    let w = words(v);
    let border_style = |s: &str| matches!(s, "solid" | "dashed" | "dotted" | "none");
    let width = |s: &str| length_in(s, (0.0, 4.0), (0.0, 0.25), None);
    match kind {
        Colour => w.len() == 1 && colour_word(&w[0]),
        Border => !w.is_empty() && w.len() <= 3 && w.iter().all(|x| width(x) || border_style(x) || colour_word(x)),
        BorderWidth => !w.is_empty() && w.len() <= 4 && w.iter().all(|x| width(x)),
        BorderStyle => !w.is_empty() && w.len() <= 4 && w.iter().all(|x| border_style(x)),
        Radius => !w.is_empty() && w.len() <= 4 && w.iter().all(|x| length_in(x, (0.0, 24.0), (0.0, 1.5), Some(50.0))),
        ShadowOff => v == "none",
        Family => v.split(',').all(|f| {
            let f = f.trim().trim_matches(|c| c == '\'' || c == '"');
            SHIPPED_FONTS.contains(&f)
                || matches!(f, "sans-serif" | "monospace" | "system-ui" | "ui-monospace" | "serif")
                || matches!(f, "var(--font-body)" | "var(--font-mono)" | "var(--font-title)")
        }),
        Weight => {
            matches!(v, "normal" | "bold")
                || v.parse::<f64>().is_ok_and(|n| (300.0..=800.0).contains(&n) && n % 100.0 == 0.0)
        }
        Style => matches!(v, "normal" | "italic"),
        Spacing => v == "normal" || length_in(v, (-1.0, 3.0), (-0.05, 0.2), None),
        Case => matches!(v, "none" | "uppercase" | "lowercase" | "capitalize"),
        Size => length_in(v, (11.0, 24.0), (0.85, 1.6), None),
        Leading => {
            v == "normal"
                || v.parse::<f64>().is_ok_and(|n| (1.0..=2.0).contains(&n))
                || length_in(v, (12.0, 32.0), (1.0, 2.0), None)
        }
        Pad => !w.is_empty() && w.len() <= 4 && w.iter().all(|x| length_in(x, (0.0, 24.0), (0.0, 1.5), None)),
    }
}

/// Whether one selector (no commas) is built of the documented hooks.
fn selector_ok(sel: &str) -> bool {
    let spaced = sel.replace('>', " > ");
    let parts: Vec<&str> = spaced.split_whitespace().collect();
    if parts.is_empty() || parts.first() == Some(&">") || parts.last() == Some(&">") {
        return false;
    }
    let mut last_combinator = true;
    for (i, p) in parts.iter().enumerate() {
        if *p == ">" {
            if last_combinator {
                return false;
            }
            last_combinator = true;
            continue;
        }
        last_combinator = false;
        if i == 0
            && (*p == ":root"
                || *p == ":root[data-mode=\"light\"]"
                || *p == ":root[data-mode=\"dark\"]"
                || *p == ":root[data-mode=light]"
                || *p == ":root[data-mode=dark]")
        {
            continue;
        }
        let (body, pseudo) = match p.find(':') {
            Some(at) => (&p[..at], Some(&p[at..])),
            None => (*p, None),
        };
        if pseudo.is_some_and(|x| !matches!(x, ":hover" | ":focus-visible" | ":active")) {
            return false;
        }
        let Some(classes) = body.strip_prefix('.') else { return false };
        let mut cs = classes.split('.');
        let Some(hook) = cs.next() else { return false };
        if !CSS_HOOKS.contains(&hook) || !cs.all(|q| CSS_STATES.contains(&q)) {
            return false;
        }
    }
    true
}

/// Every reason a stylesheet layer can't be used; empty when it may be.
pub fn check_css(css: &str) -> Vec<String> {
    let mut out = Vec::new();
    if css.len() > THEME_CSS_BYTES {
        out.push(format!("css is {} bytes; at most {THEME_CSS_BYTES}.", css.len()));
        return out;
    }
    let lower = css.to_ascii_lowercase();
    for (bad, why) in [
        ("url(", "url( loads a file; nothing is loaded"),
        ("@", "@-rules (@import, @font-face, @media...) are not allowed; a theme layer is plain rules"),
        ("\\", "backslash escapes are not allowed"),
        ("<", "< is not allowed"),
        ("expression(", "expression( is not allowed"),
        ("image-set(", "pictures are not allowed"),
        ("gradient(", "gradients are pictures; use a colour"),
    ] {
        if lower.contains(bad) {
            out.push(format!("css: {why}."));
        }
    }
    if !out.is_empty() {
        return out;
    }
    // Comments out.
    let mut text = String::new();
    let mut rest = css;
    while let Some(a) = rest.find("/*") {
        text.push_str(&rest[..a]);
        match rest[a + 2..].find("*/") {
            Some(b) => rest = &rest[a + 2 + b + 2..],
            None => {
                out.push("css: a comment is not closed.".into());
                return out;
            }
        }
    }
    text.push_str(rest);
    let mut rules = 0usize;
    let mut rest = text.as_str();
    loop {
        let r = rest.trim_start();
        if r.is_empty() {
            break;
        }
        let Some(open) = r.find('{') else {
            out.push(format!(
                "css: text after the last rule (`{}`) is not a rule.",
                r.chars().take(40).collect::<String>()
            ));
            break;
        };
        let Some(close) = r[open..].find('}').map(|c| open + c) else {
            out.push("css: a rule's { is not closed.".into());
            break;
        };
        rules += 1;
        let sel = r[..open].trim();
        let body = &r[open + 1..close];
        if body.contains('{') {
            out.push(format!("css rule {rules}: rules can't be nested."));
        }
        let shown: String = sel.chars().take(60).collect();
        for s in sel.split(',') {
            if !selector_ok(s.trim()) {
                out.push(format!(
                    "css rule {rules} (`{shown}`): `{}` is not a theme hook; select only {} (with .on or .sel, :hover, :focus-visible, :active), after :root or :root[data-mode=\"dark\"].",
                    s.trim(),
                    CSS_HOOKS.iter().map(|h| format!(".{h}")).collect::<Vec<_>>().join(" ")
                ));
            }
        }
        for decl in body.split(';') {
            let decl = decl.trim();
            if decl.is_empty() {
                continue;
            }
            let Some((p, v)) = decl.split_once(':') else {
                out.push(format!("css rule {rules} (`{shown}`): `{decl}` is not property: value."));
                continue;
            };
            let p = p.trim().to_ascii_lowercase();
            let v = v.trim();
            let v = v.strip_suffix("!important").map(str::trim).unwrap_or(v);
            match property(&p) {
                None => out.push(format!("css rule {rules} (`{shown}`): `{p}` is not allowed ({}).", not_allowed_why(&p))),
                Some(kind) if !value_ok(kind, v) => out.push(format!(
                    "css rule {rules} (`{shown}`): `{p}: {v}` is outside what a theme may set (see THEMES.md, \"The stylesheet layer\")."
                )),
                Some(_) => {}
            }
        }
        rest = &r[close + 1..];
        if rules > THEME_CSS_RULES {
            out.push(format!("css has more than {THEME_CSS_RULES} rules."));
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_and_every_built_in_theme_pass_their_own_checks() {
        assert!(!builtin_themes().is_empty(), "lumen.json is built in");
        assert_eq!(builtin_themes()[0].id, THEME_DEFAULT);
        assert_eq!(BUILTIN_THEMES.len(), builtin_themes().len(), "every built-in file reads as a theme");
        for t in builtin_themes() {
            assert_eq!(check(t), Vec::<String>::new(), "{}", t.id);
            assert_eq!(t.by, ThemeBy::Lumen);
        }
        assert!(theme_tokens().len() > 100);
    }

    #[test]
    fn colours_read() {
        assert_eq!(parse_colour("#fff"), Some([255.0, 255.0, 255.0, 1.0]));
        assert_eq!(parse_colour("#00000080").map(|c| (c[3] * 100.0).round()), Some(50.0));
        assert_eq!(parse_colour("rgba(38, 30, 20, 0.1)").map(|c| c[3]), Some(0.1));
        assert_eq!(parse_colour("rgb(1 2 3 / 50%)").map(|c| c[3]), Some(0.5));
        assert!(parse_colour("red").is_none());
        let m = parse_colour("color-mix(in srgb, #ffffff 50%, #000000)").unwrap();
        assert_eq!((m[0].round(), m[3]), (128.0, 1.0));
        assert_eq!(
            parse_colour("color-mix(in srgb, #edeae5 68%, transparent)")
                .map(|c| (c[0].round(), (c[3] * 100.0).round())),
            Some((237.0, 68.0))
        );
        assert!(parse_colour("#ggg").is_none());
        assert!(parse_colour("rgb(300, 0, 0)").is_none());
        assert_eq!(colour_ref("var(--color-acc)"), Some("acc"));
        assert!(colour_ref("var(--shadow-pop)").is_none());
    }

    #[test]
    fn the_stylesheet_layer_keeps_to_its_list() {
        assert!(check_css(".k { border-radius: 0; box-shadow: none; border: 1px solid var(--color-rule) }").is_empty());
        assert!(
            check_css(
                ":root[data-mode=\"dark\"] .dh .k.on:hover, .msg > .bub { color: #fff; letter-spacing: 0.05em; }"
            )
            .is_empty()
        );
        for bad in [
            ".k { position: absolute }",
            ".k { display: none }",
            ".k { opacity: 0.5 }",
            ".k { background: url(x.png) }",
            "@import 'x.css';",
            ".k { width: 0 }",
            "div { color: #fff }",
            ".k { box-shadow: 0 0 2px #000 }",
            ".k { font-family: Comic Sans }",
            ".k { transform: scale(0) }",
            ".k { content: 'x' }",
            ".k { pointer-events: none }",
            ".k { font-size: 0 }",
            ".nothere { color: #fff }",
        ] {
            assert!(!check_css(bad).is_empty(), "{bad}");
        }
    }
}
