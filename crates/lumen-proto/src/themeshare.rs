//! Round 18 (lane themeshare): what a theme file carries so people can share it, in one place. Top-level `author` (a
//! display name the person types; never her account), `description`, `version` and `licence`, and `credits`: one for
//! each font, icon set and picture the theme uses (`{for, name, author, licence, link}`), filled by Lumen for the fonts
//! and icon sets it knows ([`fill_credits`], from `app/src/lib/themeshare/known.json`, which the app reads too). The
//! same rules are in the app (`lib/themeshare/share.ts`); [`check_share`] is called from [`check`].

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::*;

string_enum!(
    /// What a credit is for.
    ThemeCreditFor { Font = "font", Icons = "icons", Picture = "picture", Marks = "marks" }
);

/// One credit: what it is for, its name, who made it, its licence (SPDX where there is one) and a link.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeCredit {
    #[serde(rename = "for")]
    pub for_: ThemeCreditFor,
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub licence: String,
    #[serde(default)]
    pub link: String,
}

/// The sharing fields of a theme file (flattened into [`Theme`]): all optional, all left out when empty.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeShare {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub licence: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub credits: Vec<ThemeCredit>,
}

pub const THEME_AUTHOR_CHARS: usize = 60;
pub const THEME_DESCRIPTION_CHARS: usize = 280;
pub const THEME_VERSION_CHARS: usize = 20;
pub const THEME_LICENCE_CHARS: usize = 40;
pub const THEME_CREDITS_MOST: usize = 40;
pub const THEME_CREDIT_CHARS: usize = 80;
pub const THEME_LINK_CHARS: usize = 300;
/// The file name a shared theme has.
pub const THEME_FILE_EXT: &str = ".lumen-theme";

/// A font Lumen knows to credit.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct KnownFont {
    pub family: String,
    pub kind: String,
    pub author: String,
    pub licence: String,
    #[serde(default)]
    pub link: String,
}

/// An icon set Lumen knows to credit; `packaged` ones the engine carries whole.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct KnownIconSet {
    pub set: String,
    pub name: String,
    pub author: String,
    pub licence: String,
    pub link: String,
    #[serde(default)]
    pub package: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub packaged: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Known {
    pub shipped: Vec<KnownFont>,
    pub google_fonts: Vec<KnownFont>,
    pub icon_sets: Vec<KnownIconSet>,
}

/// What Lumen knows to credit (the app's `themeshare/known.json`).
pub fn known() -> &'static Known {
    static K: OnceLock<Known> = OnceLock::new();
    K.get_or_init(|| serde_json::from_str(include_str!("../../../app/src/lib/themeshare/known.json")).expect("known.json reads"))
}

/// The kinds of the curated Google Fonts list, in the order they are offered.
pub const FONT_KINDS: &[&str] = &["sans", "serif", "mono", "display", "pixel", "handwriting"];

/// The icon sets the engine carries whole (every icon Lumen draws, mapped).
pub fn packaged_icon_sets() -> impl Iterator<Item = &'static KnownIconSet> {
    known().icon_sets.iter().filter(|s| s.packaged)
}

fn plain(s: &str, most: usize) -> bool {
    s.chars().count() <= most && !s.chars().any(char::is_control)
}

fn link_ok(l: &str) -> bool {
    l.is_empty() || (l.starts_with("https://") && l.len() <= THEME_LINK_CHARS && !l.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | '\'' | '\\')))
}

fn licence_ok(l: &str) -> bool {
    l.chars().count() <= THEME_LICENCE_CHARS && l.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | ' ' | '(' | ')'))
}

/// Every problem with a theme's sharing fields, in words; empty when there is none.
pub fn check_share(s: &ThemeShare) -> Vec<String> {
    let mut out = Vec::new();
    if !plain(&s.author, THEME_AUTHOR_CHARS) {
        out.push(format!("author must be at most {THEME_AUTHOR_CHARS} characters of plain text (a display name)."));
    }
    if !plain(&s.description, THEME_DESCRIPTION_CHARS) {
        out.push(format!("description must be at most {THEME_DESCRIPTION_CHARS} characters of plain text."));
    }
    if s.version.chars().count() > THEME_VERSION_CHARS || !s.version.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+')) {
        out.push(format!("version must be at most {THEME_VERSION_CHARS} letters, digits, dots, dashes and pluses (\"1.0\")."));
    }
    if !licence_ok(&s.licence) {
        out.push(format!("licence must be at most {THEME_LICENCE_CHARS} characters: an SPDX name such as CC-BY-4.0, MIT or CC0-1.0."));
    }
    if s.credits.len() > THEME_CREDITS_MOST {
        out.push(format!("credits has {} entries; at most {THEME_CREDITS_MOST}.", s.credits.len()));
    }
    for (i, c) in s.credits.iter().enumerate().take(THEME_CREDITS_MOST) {
        if c.for_ == ThemeCreditFor::Unknown {
            out.push(format!("credits[{i}].for must be font, icons, picture or marks."));
        }
        if c.name.trim().is_empty() || !plain(&c.name, THEME_CREDIT_CHARS) {
            out.push(format!("credits[{i}].name must be 1 to {THEME_CREDIT_CHARS} characters of plain text."));
        }
        if !plain(&c.author, THEME_CREDIT_CHARS) {
            out.push(format!("credits[{i}].author must be at most {THEME_CREDIT_CHARS} characters of plain text."));
        }
        if !licence_ok(&c.licence) {
            out.push(format!("credits[{i}].licence must be at most {THEME_LICENCE_CHARS} characters: an SPDX name such as OFL-1.1."));
        }
        if !link_ok(&c.link) {
            out.push(format!("credits[{i}].link must be empty or an https:// address of at most {THEME_LINK_CHARS} characters."));
        }
    }
    out
}

fn font_credit(family: &str) -> ThemeCredit {
    let k = known();
    if let Some(f) = k.shipped.iter().chain(&k.google_fonts).find(|f| f.family.eq_ignore_ascii_case(family)) {
        let link = if f.link.is_empty() { google_link(&f.family) } else { f.link.clone() };
        return ThemeCredit { for_: ThemeCreditFor::Font, name: f.family.clone(), author: f.author.clone(), licence: f.licence.clone(), link };
    }
    ThemeCredit { for_: ThemeCreditFor::Font, name: family.to_string(), author: String::new(), licence: String::new(), link: google_link(family) }
}

/// A Google Fonts family's page.
pub fn google_link(family: &str) -> String {
    format!("https://fonts.google.com/specimen/{}", family.replace(' ', "+"))
}

/// The credits a theme carries: one for each font it names and its icon set (Lumen's own words where Lumen knows them,
/// else the theme's own credit for it, else its name), then the theme's own picture credits. Credits for fonts and
/// icon sets it no longer uses are dropped.
pub fn fill_credits(t: &Theme) -> Vec<ThemeCredit> {
    let mine = &t.share.credits;
    let own = |f: ThemeCreditFor, name: &str| mine.iter().find(|c| c.for_ == f && c.name.eq_ignore_ascii_case(name)).cloned();
    let mut out: Vec<ThemeCredit> = Vec::new();
    for fam in [&t.fonts.body, &t.fonts.mono, &t.fonts.title] {
        if out.iter().any(|c| c.name.eq_ignore_ascii_case(fam)) {
            continue;
        }
        let k = font_credit(fam);
        out.push(if k.author.is_empty() { own(ThemeCreditFor::Font, fam).unwrap_or(k) } else { k });
    }
    let set = match t.icons {
        ThemeIcons::Solar => Some("solar".to_string()),
        ThemeIcons::Pixel => Some("pixel".to_string()),
        ThemeIcons::Set => t.icon_set.as_ref().map(|s| s.set.clone()),
        ThemeIcons::Unknown => None,
    };
    if let Some(set) = set {
        if let Some(s) = known().icon_sets.iter().find(|s| s.set == set) {
            if !s.licence.is_empty() {
                out.push(ThemeCredit { for_: ThemeCreditFor::Icons, name: s.name.clone(), author: s.author.clone(), licence: s.licence.clone(), link: s.link.clone() });
            }
        } else if let Some((_, name, lic)) = ICON_SETS.iter().find(|(p, _, _)| *p == set) {
            let c = ThemeCredit { for_: ThemeCreditFor::Icons, name: (*name).into(), author: String::new(), licence: (*lic).into(), link: format!("https://icon-sets.iconify.design/{set}/") };
            out.push(own(ThemeCreditFor::Icons, name).unwrap_or(c));
        }
    }
    out.extend(crate::marks::marks_credit(t));
    out.extend(mine.iter().filter(|c| c.for_ == ThemeCreditFor::Picture).cloned());
    out.truncate(THEME_CREDITS_MOST);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn next() -> Theme {
        builtin_theme(THEME_DEFAULT).expect("Next is built in").clone()
    }

    #[test]
    fn the_known_lists_are_whole() {
        let k = known();
        assert!(k.google_fonts.len() >= 60, "{}", k.google_fonts.len());
        for f in &k.google_fonts {
            assert!(web_font_name(&f.family) && FONT_KINDS.contains(&f.kind.as_str()) && !f.author.is_empty() && licence_ok(&f.licence), "{f:?}");
            assert!(!SHIPPED_FONTS.contains(&f.family.as_str()), "{} ships already", f.family);
        }
        for kind in FONT_KINDS {
            assert!(k.google_fonts.iter().filter(|f| f.kind == *kind).count() >= 6, "{kind}");
        }
        let mut seen = std::collections::BTreeSet::new();
        assert!(k.google_fonts.iter().all(|f| seen.insert(f.family.to_lowercase())), "a family twice");
        assert!(packaged_icon_sets().count() >= 6);
        for s in packaged_icon_sets() {
            assert!(ICON_SETS.iter().any(|(p, _, l)| *p == s.set && *l == s.licence), "{} must be an approved set with the same licence", s.set);
            assert!(ICON_LICENCES.contains(&s.licence.as_str()) && link_ok(&s.link) && !s.version.is_empty());
        }
    }

    #[test]
    fn credits_follow_what_the_theme_uses() {
        let mut t = next();
        t.fonts.body = "Nunito".into();
        t.fonts.mono = "JetBrains Mono".into();
        t.fonts.title = "Some Unknown Family".into();
        t.icons = ThemeIcons::Set;
        t.icon_set = Some(ThemeIconSet { set: "lucide".into(), map: Default::default() });
        t.share.credits = vec![
            ThemeCredit { for_: ThemeCreditFor::Font, name: "Some Unknown Family".into(), author: "A Person".into(), licence: "OFL-1.1".into(), link: String::new() },
            ThemeCredit { for_: ThemeCreditFor::Font, name: "Lora".into(), author: "stale".into(), licence: String::new(), link: String::new() },
            ThemeCredit { for_: ThemeCreditFor::Picture, name: "Dunes at dusk".into(), author: "Me".into(), licence: "CC0-1.0".into(), link: String::new() },
        ];
        let c = fill_credits(&t);
        let names: Vec<&str> = c.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Nunito", "JetBrains Mono", "Some Unknown Family", "Lucide", "Dunes at dusk"]);
        assert_eq!(c[0].licence, "OFL-1.1");
        assert_eq!(c[0].link, "https://fonts.google.com/specimen/Nunito");
        assert_eq!(c[2].author, "A Person", "the theme's own credit for a family Lumen doesn't know is kept");
        assert_eq!((c[3].licence.as_str(), c[3].for_), ("ISC", ThemeCreditFor::Icons));
        t.share.credits = c;
        assert!(check_share(&t.share).is_empty(), "{:?}", check_share(&t.share));
    }

    #[test]
    fn the_sharing_fields_are_held_to_their_rules() {
        let mut s = ThemeShare { author: "Sam".into(), description: "Warm paper.".into(), version: "1.0".into(), licence: "CC-BY-4.0".into(), credits: vec![] };
        assert!(check_share(&s).is_empty());
        s.author = "x".repeat(61);
        s.version = "1.0 beta".into();
        s.licence = "<script>".into();
        s.credits = vec![ThemeCredit { for_: ThemeCreditFor::Unknown, name: "".into(), author: String::new(), licence: String::new(), link: "http://x.example".into() }];
        let p = check_share(&s);
        assert_eq!(p.len(), 6, "{p:?}");
        // A theme file without them reads, and writes none of them back.
        let t = next();
        let text = serde_json::to_string(&t).unwrap();
        assert!(!text.contains("\"credits\"") && !text.contains("\"author\""), "{text}");
        let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
        v["author"] = "Sam".into();
        v["credits"] = serde_json::json!([{ "for": "picture", "name": "Sky", "author": "Sam", "licence": "CC0-1.0", "link": "" }]);
        let back: Theme = serde_json::from_value(v).unwrap();
        assert_eq!(back.share.author, "Sam");
        assert_eq!(back.share.credits[0].for_, ThemeCreditFor::Picture);
        assert!(serde_json::to_string(&back).unwrap().contains("\"for\":\"picture\""));
    }
}
