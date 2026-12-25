//! Round 17: a Google Fonts family a theme names (`fonts.body` "Nunito"), fetched once by the engine from Google's own
//! font service and kept in the engine's home, then handed to the app by `theme.font` as woff2 bytes. The app never
//! loads a font from the internet; the engine calls only `fonts.googleapis.com` (the family's stylesheet) and
//! `fonts.gstatic.com` (its files), nothing else, and keeps only woff2 files under a size cap.
//!
//! - **What is kept.** `fonts/<slug>/faces.json` (each face's weight, style, characters and file) and the files. Only
//!   the Latin and Latin Extended faces are taken (a family's other scripts fall back to the theme's other fonts).
//! - **Caps.** A file at most [`FILE_MAX`], a family at most [`FAMILY_MAX`] and [`FACES_MAX`] faces; a file that is
//!   not woff2 is refused.
//! - **When.** On a theme's save that names it (an agent's tool call waits for it and is refused in words when Google
//!   has no such family), and on the first `theme.font` for it.

use std::{path::Path, sync::Arc, time::Duration};

use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    bots::channels::http,
    engine::{ApiError, ApiResult, Engine},
};

/// Google's family stylesheets.
pub const CSS_BASE: &str = "https://fonts.googleapis.com";
/// Google's font files.
pub const FILES_BASE: &str = "https://fonts.gstatic.com";
/// A woff2 file at most this big.
pub const FILE_MAX: usize = 512 * 1024;
/// A family's files together at most this big.
pub const FAMILY_MAX: usize = 3 * 1024 * 1024;
pub const FACES_MAX: usize = 16;
const CSS_MAX: usize = 256 * 1024;
/// r18-agyuse: a preview's file at most this big (a family's name's glyphs, one weight: a few KB).
pub const PREVIEW_FILE_MAX: usize = 64 * 1024;
/// r18-agyuse: every preview kept together at most this big; the oldest go first.
pub const PREVIEWS_MAX: u64 = 2 * 1024 * 1024;
const TIME: Duration = Duration::from_secs(20);
/// Google gives woff2 to a browser of today.
const AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36";

/// Where the engine asks: Google's two hosts, or (for tests) one stand-in on this computer for both.
#[derive(Debug, Clone)]
pub struct Bases {
    pub css: String,
    pub files: String,
}
impl Default for Bases {
    fn default() -> Self {
        Bases { css: CSS_BASE.into(), files: FILES_BASE.into() }
    }
}
impl Bases {
    fn standin(&self) -> bool {
        self.css != CSS_BASE
    }
    /// `LUMEN_WEBFONTS_STANDIN=http://127.0.0.1:port` (tests only; plain http is taken only on this computer).
    pub fn from_env() -> Bases {
        match std::env::var("LUMEN_WEBFONTS_STANDIN") {
            Ok(b) if !b.is_empty() => Bases { css: b.trim_end_matches('/').into(), files: b.trim_end_matches('/').into() },
            _ => Bases::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptFace {
    pub weight: String,
    pub style: String,
    #[serde(default)]
    pub unicode_range: String,
    pub file: String,
}

/// A family's folder name.
pub fn slug(family: &str) -> String {
    family.to_ascii_lowercase().replace(' ', "-")
}

/// The faces of a family's stylesheet that are kept: `(subset comment, weight, style, unicode-range, url)`.
pub fn faces_of(css: &str) -> Vec<(String, String, String, String, String)> {
    let mut out = Vec::new();
    let mut subset = String::new();
    let mut rest = css;
    while let Some(i) = rest.find("@font-face") {
        // The comment just before a face names its script (`/* latin */`).
        if let Some(c) = rest[..i].rfind("/*") {
            if let Some(e) = rest[c..i].find("*/") {
                subset = rest[c + 2..c + e].trim().to_string();
            }
        }
        let Some(open) = rest[i..].find('{') else { break };
        let Some(close) = rest[i + open..].find('}') else { break };
        let body = &rest[i + open + 1..i + open + close];
        let get = |k: &str| {
            body.split(';')
                .filter_map(|d| d.split_once(':'))
                .find(|(n, _)| n.trim() == k)
                .map(|(_, v)| v.trim().to_string())
                .unwrap_or_default()
        };
        let src = get("src");
        let url = src
            .find("url(")
            .and_then(|a| src[a + 4..].find(')').map(|b| src[a + 4..a + 4 + b].trim_matches(['\'', '"']).to_string()))
            .unwrap_or_default();
        out.push((subset.clone(), get("font-weight"), get("font-style"), get("unicode-range"), url));
        rest = &rest[i + open + close + 1..];
    }
    out
}

fn keep_subset(subset: &str) -> bool {
    subset.is_empty() || subset == "latin" || subset == "latin-ext"
}

/// Fetches a family into `dir` (its own folder made fresh), or says why not, in words.
pub async fn fetch(bases: &Bases, family: &str, dir: &Path) -> Result<Vec<KeptFace>, String> {
    if !web_font_name(family) {
        return Err(format!("\"{family}\" is not a Google Fonts family name."));
    }
    let q = family.replace(' ', "+");
    let standin = bases.standin();
    let mut css = None;
    for ask in [format!("{q}:ital,wght@0,400;0,600;0,700;1,400"), format!("{q}:wght@400;600;700"), q.clone()] {
        let url = format!("{}/css2?family={ask}&display=swap", bases.css);
        let a = http::request_max(&url, standin, "GET", &[("User-Agent", AGENT), ("Accept", "text/css")], None, TIME, CSS_MAX)
            .await
            .map_err(|e| format!("Google Fonts could not be reached ({e})."))?;
        if a.ok() {
            css = Some(String::from_utf8_lossy(&a.body).into_owned());
            break;
        }
        if a.status != 400 && a.status != 404 {
            return Err(format!("Google Fonts answered {} for {family}.", a.status));
        }
    }
    let Some(css) = css else { return Err(format!("Google Fonts has no family \"{family}\".")) };
    let faces: Vec<_> = faces_of(&css).into_iter().filter(|f| keep_subset(&f.0)).collect();
    if faces.is_empty() {
        return Err(format!("Google Fonts gave no faces for {family}."));
    }
    let tmp = dir.with_extension("part");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| format!("the font could not be kept ({e})."))?;
    let mut kept = Vec::new();
    let mut total = 0usize;
    for (n, (_, weight, style, range, url)) in faces.into_iter().take(FACES_MAX).enumerate() {
        // Only Google's own file host, never an address the stylesheet makes up.
        if !url.starts_with(&format!("{}/", bases.files)) || !url.ends_with(".woff2") {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(format!("Google Fonts named a file Lumen does not fetch: {}", url.chars().take(80).collect::<String>()));
        }
        let a = http::request_max(&url, standin, "GET", &[("User-Agent", AGENT)], None, TIME, FILE_MAX + 1)
            .await
            .map_err(|e| format!("a file of {family} could not be fetched ({e})."))?;
        if !a.ok() || a.body.len() > FILE_MAX || !a.body.starts_with(b"wOF2") {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(format!("a file of {family} was not a woff2 font under {} KB.", FILE_MAX / 1024));
        }
        total += a.body.len();
        if total > FAMILY_MAX {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(format!("{family} is larger than {} MB.", FAMILY_MAX / 1024 / 1024));
        }
        let file = format!("{n}.woff2");
        std::fs::write(tmp.join(&file), &a.body).map_err(|e| format!("the font could not be kept ({e})."))?;
        kept.push(KeptFace { weight, style, unicode_range: range, file });
    }
    std::fs::write(tmp.join("faces.json"), serde_json::to_string_pretty(&kept).expect("json"))
        .map_err(|e| format!("the font could not be kept ({e})."))?;
    let _ = std::fs::remove_dir_all(dir);
    std::fs::rename(&tmp, dir).map_err(|e| format!("the font could not be kept ({e})."))?;
    Ok(kept)
}

/// r18-agyuse: the characters a preview draws: the family's name as it is and in capitals (a title slot may set it
/// in capitals), each once.
pub fn preview_text(family: &str) -> String {
    let mut out = String::new();
    for c in family.chars().chain(family.to_uppercase().chars()) {
        if !out.contains(c) {
            out.push(c);
        }
    }
    out
}

/// r18-agyuse: a family's preview, fetched into `file`: Google's stylesheet asked for the regular face with
/// `&text=` (only the glyphs of the family's name), its one file from Google's file host, a woff2 under
/// [`PREVIEW_FILE_MAX`]. Its words why not, otherwise.
pub async fn fetch_preview(bases: &Bases, family: &str, file: &Path) -> Result<(), String> {
    if !web_font_name(family) {
        return Err(format!("\"{family}\" is not a Google Fonts family name."));
    }
    let standin = bases.standin();
    // Letters, digits and spaces only (`web_font_name`): a space is the one character to escape.
    let text = preview_text(family).replace(' ', "%20");
    let url = format!("{}/css2?family={}&text={text}&display=swap", bases.css, family.replace(' ', "+"));
    let a =
        http::request_max(&url, standin, "GET", &[("User-Agent", AGENT), ("Accept", "text/css")], None, TIME, CSS_MAX)
            .await
            .map_err(|e| format!("Google Fonts could not be reached ({e})."))?;
    if !a.ok() {
        return Err(if a.status == 400 || a.status == 404 {
            format!("Google Fonts has no family \"{family}\".")
        } else {
            format!("Google Fonts answered {} for {family}.", a.status)
        });
    }
    let css = String::from_utf8_lossy(&a.body).into_owned();
    let faces = faces_of(&css);
    let Some((_, _, _, _, url)) = faces.into_iter().find(|f| f.2.is_empty() || f.2 == "normal") else {
        return Err(format!("Google Fonts gave no face for {family}."));
    };
    // Only Google's own file host (a subset's file is `/l/font?kit=…`, with no .woff2 at its end); its bytes must be
    // woff2.
    if !url.starts_with(&format!("{}/", bases.files)) {
        return Err(format!(
            "Google Fonts named a file Lumen does not fetch: {}",
            url.chars().take(80).collect::<String>()
        ));
    }
    let a = http::request_max(&url, standin, "GET", &[("User-Agent", AGENT)], None, TIME, PREVIEW_FILE_MAX + 1)
        .await
        .map_err(|e| format!("the preview of {family} could not be fetched ({e})."))?;
    if !a.ok() || a.body.len() > PREVIEW_FILE_MAX || !a.body.starts_with(b"wOF2") {
        return Err(format!("the preview of {family} was not a woff2 font under {} KB.", PREVIEW_FILE_MAX / 1024));
    }
    let tmp = file.with_extension("part");
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("the preview could not be kept ({e})."))?;
    }
    std::fs::write(&tmp, &a.body).map_err(|e| format!("the preview could not be kept ({e})."))?;
    std::fs::rename(&tmp, file).map_err(|e| format!("the preview could not be kept ({e})."))?;
    Ok(())
}

/// r18-agyuse: the preview cache under its cap: the oldest files go until every preview together is at most
/// `max` bytes. `keep` (the one just fetched) stays.
pub fn trim_previews(dir: &Path, max: u64, keep: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<(std::time::SystemTime, u64, std::path::PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            m.is_file().then(|| (m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len(), e.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort();
    for (_, len, path) in files {
        if total <= max {
            break;
        }
        if path == keep {
            continue;
        }
        if std::fs::remove_file(&path).is_ok() {
            total -= len;
        }
    }
}

/// A family kept already.
pub fn kept(dir: &Path) -> Option<Vec<KeptFace>> {
    std::fs::read_to_string(dir.join("faces.json")).ok().and_then(|t| serde_json::from_str(&t).ok())
}

/// The fonts a theme names that Lumen does not ship.
pub fn web_fonts_of(t: &Theme) -> Vec<String> {
    let mut v: Vec<String> = [&t.fonts.body, &t.fonts.mono, &t.fonts.title]
        .into_iter()
        .filter(|f| !SHIPPED_FONTS.contains(&f.as_str()))
        .cloned()
        .collect();
    v.dedup();
    v
}

static FETCHING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

impl Engine {
    fn fonts_dir(&self, family: &str) -> std::path::PathBuf {
        self.home.join("fonts").join(slug(family))
    }

    /// A family kept, fetched first when it is not (one fetch at a time).
    pub(crate) async fn web_font(&self, family: &str) -> Result<Vec<KeptFace>, String> {
        let dir = self.fonts_dir(family);
        if let Some(k) = kept(&dir) {
            return Ok(k);
        }
        let _one = FETCHING.lock().await;
        if let Some(k) = kept(&dir) {
            return Ok(k);
        }
        let bases = Bases::from_env();
        // Tests and checkers (the fake agent) never reach Google: only a stand-in.
        if !bases.standin() && self.lock().channels.services.standins_only {
            return Err("this engine calls only stand-ins (a test), and none is set for Google Fonts".into());
        }
        fetch(&bases, family, &dir).await
    }

    /// Every web font a theme names, kept; the first that can't be is the refusal, in words.
    pub(crate) async fn theme_web_fonts(&self, t: &Theme) -> Result<(), String> {
        for f in web_fonts_of(t) {
            self.web_font(&f).await.map_err(|why| {
                format!("fonts: \"{f}\" is not a font Lumen ships, and it could not be taken from Google Fonts: {why}")
            })?;
        }
        Ok(())
    }

    /// What a theme takes from outside, kept before it is saved: its Google Fonts families and its icon set (whole).
    pub(crate) async fn theme_assets(&self, t: &Theme) -> Result<(), String> {
        self.theme_web_fonts(t).await?;
        self.theme_icon_set(t).await
    }

    /// `theme.font`, `theme.icons`, and `theme.save` of a theme that names a web font or an icon set (which waits for
    /// them): `None` for the rest.
    pub(crate) async fn webfonts_call(self: &Arc<Self>, method: &str, p: &Value) -> Option<ApiResult<Value>> {
        match method {
            ThemeFont::NAME => Some(self.theme_font(p).await),
            ThemeIconsGet::NAME => Some(self.theme_icons(p).await),
            ThemeSave::NAME => {
                let t: ThemeSaveParams = serde_json::from_value(p.clone()).ok()?;
                if (web_fonts_of(&t.theme).is_empty() && t.theme.icon_set.is_none()) || !check(&t.theme).is_empty() {
                    return None;
                }
                if let Err(why) = self.theme_assets(&t.theme).await {
                    return Some(Err(ApiError::bad(format!("This theme was not saved: {why}"))));
                }
                None
            }
            _ => None,
        }
    }

    /// r18-agyuse: a family's preview: from the family itself where it is kept whole (its regular face, nothing
    /// fetched), else from the preview cache, fetched first when it isn't there.
    async fn font_preview(&self, family: &str) -> Result<Vec<ThemeFontFace>, String> {
        let dir = self.fonts_dir(family);
        if let Some(k) = kept(&dir) {
            // Its regular face: normal, and weight 400 or a range that holds it ("300 900").
            let regular = |f: &KeptFace| {
                let w: Vec<u32> = f.weight.split_whitespace().filter_map(|n| n.parse().ok()).collect();
                (f.style.is_empty() || f.style == "normal")
                    && match w.as_slice() {
                        [] => true,
                        [one] => *one == 400,
                        [lo, hi, ..] => *lo <= 400 && 400 <= *hi,
                    }
            };
            let faces: Vec<ThemeFontFace> = k
                .iter()
                .filter(|f| regular(f))
                .take(2)
                .filter_map(|f| {
                    Some(ThemeFontFace {
                        weight: "400".into(),
                        style: "normal".into(),
                        unicode_range: f.unicode_range.clone(),
                        data: lumen_proto::link::b64url_encode(&std::fs::read(dir.join(&f.file)).ok()?),
                    })
                })
                .collect();
            if !faces.is_empty() {
                return Ok(faces);
            }
        }
        let previews = self.home.join("fonts-preview");
        let file = previews.join(format!("{}.woff2", slug(family)));
        if !file.is_file() {
            let bases = Bases::from_env();
            if !bases.standin() && self.lock().channels.services.standins_only {
                return Err("this engine calls only stand-ins (a test), and none is set for Google Fonts".into());
            }
            fetch_preview(&bases, family, &file).await?;
            trim_previews(&previews, PREVIEWS_MAX, &file);
        }
        let bytes = std::fs::read(&file).map_err(|e| format!("the preview could not be read ({e})."))?;
        Ok(vec![ThemeFontFace {
            weight: "400".into(),
            style: "normal".into(),
            unicode_range: String::new(),
            data: lumen_proto::link::b64url_encode(&bytes),
        }])
    }

    async fn theme_font(&self, p: &Value) -> ApiResult<Value> {
        let p: ThemeFontParams = serde_json::from_value(p.clone()).map_err(|e| ApiError::bad(e.to_string()))?;
        if SHIPPED_FONTS.contains(&p.family.as_str()) {
            return Err(ApiError::bad(format!("{} ships with Lumen; the app has it.", p.family)));
        }
        if p.preview {
            let faces = self.font_preview(&p.family).await.map_err(ApiError::bad)?;
            return Ok(serde_json::to_value(ThemeFontReply { family: p.family, faces }).expect("reply serializes"));
        }
        let faces = self.web_font(&p.family).await.map_err(ApiError::bad)?;
        let dir = self.fonts_dir(&p.family);
        let faces = faces
            .into_iter()
            .filter_map(|f| {
                let bytes = std::fs::read(dir.join(&f.file)).ok()?;
                Some(ThemeFontFace {
                    weight: f.weight,
                    style: f.style,
                    unicode_range: f.unicode_range,
                    data: lumen_proto::link::b64url_encode(&bytes),
                })
            })
            .collect();
        Ok(serde_json::to_value(ThemeFontReply { family: p.family, faces }).expect("reply serializes"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const CSS: &str = "/* cyrillic */\n@font-face {\n  font-family: 'Nunito';\n  font-style: normal;\n  font-weight: 400;\n  src: url(BASE/s/nunito/c.woff2) format('woff2');\n  unicode-range: U+0301, U+0400-045F;\n}\n/* latin-ext */\n@font-face {\n  font-family: 'Nunito';\n  font-style: normal;\n  font-weight: 400;\n  src: url(BASE/s/nunito/le.woff2) format('woff2');\n  unicode-range: U+0100-02BA;\n}\n/* latin */\n@font-face {\n  font-family: 'Nunito';\n  font-style: normal;\n  font-weight: 700;\n  src: url(BASE/s/nunito/l.woff2) format('woff2');\n  unicode-range: U+0000-00FF;\n}\n";

    /// A stand-in for Google's two hosts on this computer: `Nunito` has three faces; `Huge` a file past the cap;
    /// `Elsewhere` a file on another host; any other family is unknown (400, as Google answers).
    async fn standin() -> (String, Arc<std::sync::Mutex<Vec<String>>>) {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let (b, a) = (base.clone(), asked.clone());
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = l.accept().await else { return };
                let (b, a) = (b.clone(), a.clone());
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 8192];
                    let n = s.read(&mut buf).await.unwrap_or(0);
                    let head = String::from_utf8_lossy(&buf[..n]).to_string();
                    let path = head.split_whitespace().nth(1).unwrap_or("").to_string();
                    a.lock().unwrap().push(path.clone());
                    let (status, body): (u16, Vec<u8>) = if path.starts_with("/css2?family=Nunito&text=") {
                        // r18-agyuse: Google's answer to `text=`: one face, its file under `/l/font`.
                        (200, format!("@font-face {{\n  font-family: 'Nunito';\n  font-style: normal;\n  font-weight: 400;\n  src: url({b}/l/font?kit=nunito-sub&skey=1&v=v1) format('woff2');\n}}\n").into_bytes())
                    } else if path.starts_with("/l/font?kit=nunito") {
                        (200, b"wOF2-nunito-preview".to_vec())
                    } else if path.starts_with("/css2?family=Huge&text=") {
                        (
                            200,
                            format!(
                                "@font-face {{ font-weight: 400; font-style: normal; src: url({b}/s/huge.woff2) }}"
                            )
                            .into_bytes(),
                        )
                    } else if path.starts_with("/css2?family=Elsewhere&text=") {
                        (
                            200,
                            b"@font-face { font-weight: 400; font-style: normal; src: url(https://evil.example/x) }"
                                .to_vec(),
                        )
                    } else if path.starts_with("/css2?family=Nunito") {
                        (200, CSS.replace("BASE", &b).into_bytes())
                    } else if path.starts_with("/css2?family=Huge") {
                        (200, format!("/* latin */ @font-face {{ font-weight: 400; font-style: normal; src: url({b}/s/huge.woff2) }}").into_bytes())
                    } else if path.starts_with("/css2?family=Elsewhere") {
                        (200, b"/* latin */ @font-face { font-weight: 400; font-style: normal; src: url(https://evil.example/x.woff2) }".to_vec())
                    } else if path == "/s/huge.woff2" {
                        let mut v = b"wOF2".to_vec();
                        v.resize(FILE_MAX + 10, 0);
                        (200, v)
                    } else if path.starts_with("/s/nunito/") {
                        (200, [b"wOF2".as_slice(), path.as_bytes()].concat())
                    } else {
                        (400, b"bad".to_vec())
                    };
                    let head = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = s.write_all(head.as_bytes()).await;
                    let _ = s.write_all(&body).await;
                });
            }
        });
        (base, asked)
    }

    #[test]
    fn a_family_name_is_letters_digits_and_spaces() {
        for ok in ["Nunito", "IBM Plex Sans", "Noto Sans JP", "M PLUS 1p"] {
            assert!(web_font_name(ok), "{ok}");
        }
        for bad in ["", " Nunito", "Nunito ", "Nu  nito", "Nunito;x", "a/b", "1Nunito", "Comic_Sans", &"x".repeat(41)] {
            assert!(!web_font_name(bad), "{bad}");
        }
    }

    #[tokio::test]
    async fn a_family_is_fetched_once_latin_only_and_kept() {
        let (base, asked) = standin().await;
        let bases = Bases { css: base.clone(), files: base.clone() };
        let home = std::env::temp_dir().join(format!("lumen-webfonts-{}", std::process::id()));
        let dir = home.join("nunito");
        let kept_now = fetch(&bases, "Nunito", &dir).await.unwrap();
        assert_eq!(kept_now.len(), 2, "latin and latin-ext only: {kept_now:?}");
        assert_eq!(kept_now[1].weight, "700");
        assert!(std::fs::read(dir.join(&kept_now[0].file)).unwrap().starts_with(b"wOF2"));
        assert_eq!(kept(&dir).unwrap(), kept_now);
        let paths = asked.lock().unwrap().clone();
        assert!(paths.iter().all(|p| !p.contains("/c.woff2")), "the cyrillic file was not fetched: {paths:?}");
        assert!(paths[0].starts_with("/css2?family=Nunito:ital,wght@"), "{paths:?}");

        let e = fetch(&bases, "Comic Sans MS", &home.join("comic-sans-ms")).await.unwrap_err();
        assert!(e.contains("Google Fonts has no family \"Comic Sans MS\""), "{e}");
        let e = fetch(&bases, "Huge", &home.join("huge")).await.unwrap_err();
        assert!(e.contains("not a woff2 font under 512 KB"), "{e}");
        assert!(!home.join("huge").exists() && !home.join("huge.part").exists());
        let e = fetch(&bases, "Elsewhere", &home.join("elsewhere")).await.unwrap_err();
        assert!(e.contains("does not fetch"), "{e}");
        let e = fetch(&bases, "a;b", &home.join("x")).await.unwrap_err();
        assert!(e.contains("not a Google Fonts family name"), "{e}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[tokio::test]
    async fn a_preview_is_the_names_glyphs_in_one_small_file_and_the_cache_keeps_its_cap() {
        let (base, asked) = standin().await;
        let bases = Bases { css: base.clone(), files: base.clone() };
        let home = std::env::temp_dir().join(format!("lumen-webfonts-preview-{}", std::process::id()));
        let file = home.join("nunito.woff2");
        fetch_preview(&bases, "Nunito", &file).await.unwrap();
        assert!(std::fs::read(&file).unwrap().starts_with(b"wOF2"));
        let paths = asked.lock().unwrap().clone();
        assert_eq!(paths.len(), 2, "one stylesheet, one file: {paths:?}");
        assert!(paths[0].starts_with("/css2?family=Nunito&text=NunitoUITO&"), "{paths:?}");
        assert!(paths[1].starts_with("/l/font?kit=nunito"), "the subset's own file: {paths:?}");
        assert_eq!(preview_text("IBM Plex Sans"), "IBM PlexSansLEXAN");
        // Never a whole family's stylesheet or its files.
        assert!(paths.iter().all(|p| !p.contains("wght@") && !p.starts_with("/s/")), "{paths:?}");
        let e = fetch_preview(&bases, "Comic Sans MS", &home.join("x.woff2")).await.unwrap_err();
        assert!(e.contains("Google Fonts has no family"), "{e}");
        let e = fetch_preview(&bases, "Huge", &home.join("huge.woff2")).await.unwrap_err();
        assert!(e.contains("64 KB") && !home.join("huge.woff2").exists(), "{e}");
        let e = fetch_preview(&bases, "Elsewhere", &home.join("e.woff2")).await.unwrap_err();
        assert!(e.contains("does not fetch"), "{e}");

        // The cap: the oldest go first, the newest stays.
        let cache = home.join("cache");
        std::fs::create_dir_all(&cache).unwrap();
        for (i, n) in ["a", "b", "c", "d"].iter().enumerate() {
            let f = cache.join(format!("{n}.woff2"));
            std::fs::write(&f, vec![0u8; 1000]).unwrap();
            let t = std::time::SystemTime::now() - std::time::Duration::from_secs(100 - i as u64 * 10);
            std::fs::File::options().write(true).open(&f).unwrap().set_modified(t).unwrap();
        }
        trim_previews(&cache, 2500, &cache.join("a.woff2"));
        let mut left: Vec<String> = std::fs::read_dir(&cache)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["a.woff2", "d.woff2"], "the oldest went, the one just fetched stayed");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn only_googles_hosts_unless_a_standin_on_this_computer() {
        let d = Bases::default();
        assert_eq!((d.css.as_str(), d.files.as_str()), ("https://fonts.googleapis.com", "https://fonts.gstatic.com"));
        // A stand-in that is not this computer is refused by the request itself.
        let u = http::parse("http://example.com/css2").unwrap();
        assert!(http::check(&u, true).is_err());
    }
}
