//! A project's icon (docs/ICONS.md): found in a short, fixed list of usual places in its folder, or picked by the
//! person, and kept by the engine as a small normalised copy in `icons/` of its data folder. Clients learn that it
//! exists and its version from the project; they read its bytes with `project.icon`, so a paired phone gets it too.
//!
//! What the engine takes is a picture and nothing else: only a regular file, never a link (no part of its path may
//! be a link, so nothing out of the folder is followed), a PNG, ICO, JPEG or WebP (told by its bytes, not its name)
//! of at most 1 MB that decodes as one, made again here as a PNG of at most 96 by 96; or an SVG of at most 64 KB whose
//! root is `<svg>` and that holds no script, no event handler, no foreign object, no document type or entity and no
//! link out of itself. An SVG is only ever shown as an image (an `<img>`, where nothing in it runs or loads). The
//! engine never runs, renders or follows anything in the file.

use std::{
    io::Read,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use lumen_proto::*;

use crate::{
    engine::{ApiError, ApiResult, Engine},
    util::b64_encode,
};

/// The usual places, in order: the first that holds an icon the engine takes wins. From what real repositories hold:
/// a project's own icon or logo at its root, a web app's favicon (`public/`, `static/`, `app/`, `src/app/`), a
/// documentation or GitHub logo, a Tauri app's icon. Paths use `/` on every system.
pub const PLACES: &[&str] = &[
    "icon.svg",
    "icon.png",
    "logo.svg",
    "logo.png",
    "favicon.svg",
    "favicon.png",
    "favicon.ico",
    "public/favicon.svg",
    "public/icon.svg",
    "public/logo.svg",
    "public/favicon.png",
    "public/icon.png",
    "public/logo.png",
    "public/apple-touch-icon.png",
    "public/favicon.ico",
    "static/favicon.svg",
    "static/favicon.png",
    "static/favicon.ico",
    "app/icon.svg",
    "app/icon.png",
    "app/favicon.ico",
    "src/app/icon.svg",
    "src/app/icon.png",
    "src/app/favicon.ico",
    "assets/icon.svg",
    "assets/icon.png",
    "assets/logo.svg",
    "assets/logo.png",
    "docs/logo.svg",
    "docs/logo.png",
    ".github/logo.svg",
    ".github/logo.png",
    "src-tauri/icons/icon.png",
    "src-tauri/icons/128x128.png",
];

/// The most a raster file may be, read from disk.
pub const RASTER_MAX: u64 = 1024 * 1024;
/// The most an SVG may be.
pub const SVG_MAX: u64 = 64 * 1024;
/// The side of the normalised PNG: a 36 px head at twice the pixels, with room.
pub const SIDE: u32 = 96;
/// The extensions a picked file may have.
const EXTS: &[&str] = &["png", "ico", "svg", "jpg", "jpeg", "webp"];

/// An icon made ready to keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Normalised {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    pub v: String,
}

impl Normalised {
    pub fn ext(&self) -> &'static str {
        if self.mime == "image/svg+xml" { "svg" } else { "png" }
    }
}

/// A file at `rel` inside `folder` that is a regular file reached through no link at all, or None. `rel` may not
/// climb out (`..`), be absolute or carry a prefix.
pub fn inside(folder: &Path, rel: &Path) -> Option<PathBuf> {
    let mut at = folder.to_path_buf();
    // The folder itself may be reached through a link (a project added by a linked path): its contents may not.
    let mut parts = rel.components().peekable();
    parts.peek()?;
    while let Some(c) = parts.next() {
        let Component::Normal(name) = c else { return None };
        at.push(name);
        let meta = std::fs::symlink_metadata(&at).ok()?;
        if meta.file_type().is_symlink() {
            return None;
        }
        if parts.peek().is_some() {
            if !meta.is_dir() {
                return None;
            }
        } else if !meta.is_file() {
            return None;
        }
    }
    // And, belt and braces: where it really is lies under where the folder really is.
    let real = crate::proc::real_path(&at).ok()?;
    let base = crate::proc::real_path(folder).ok()?;
    real.starts_with(&base).then_some(at)
}

/// An absolute path's place inside `folder`, also when one of them is reached through a link above the folder (on a
/// Mac `/var` is `/private/var`): the parent's real path is compared with the folder's. `inside` then refuses any link
/// below the folder.
fn relative_to(folder: &Path, given: &Path) -> Option<PathBuf> {
    if let Ok(r) = given.strip_prefix(folder) {
        return Some(r.to_path_buf());
    }
    let base = crate::proc::real_path(folder).ok()?;
    let parent = crate::proc::real_path(given.parent()?).ok()?;
    let real = parent.join(given.file_name()?);
    real.strip_prefix(&base).ok().map(Path::to_path_buf)
}

/// A typed path without the quotes it was copied in: `"B:\Pictures\logo one.png"` (Explorer's Copy as path) or `'…'` (a
/// shell's). Only a pair around the whole of it; quotes inside a name stay.
pub fn unquote(s: &str) -> &str {
    let b = s.as_bytes();
    if b.len() >= 2 && (b[0] == b'"' || b[0] == b'\'') && b[b.len() - 1] == b[0] { s[1..s.len() - 1].trim() } else { s }
}

/// Reads at most `cap` bytes of a regular file that is not a link, or says why not.
fn read_capped(path: &Path, cap: u64) -> Result<Vec<u8>, String> {
    let meta = std::fs::symlink_metadata(path).map_err(|e| format!("it can't be read: {e}"))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err("only a plain file can be an icon, not a link or a folder".into());
    }
    if meta.len() > cap {
        return Err(format!("an icon is at most {} KB", cap / 1024));
    }
    let f = std::fs::File::open(path).map_err(|e| format!("it can't be read: {e}"))?;
    if !f.metadata().map(|m| m.is_file()).unwrap_or(false) {
        return Err("only a plain file can be an icon".into());
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    f.take(cap + 1).read_to_end(&mut bytes).map_err(|e| format!("it can't be read: {e}"))?;
    if bytes.len() as u64 > cap {
        return Err(format!("an icon is at most {} KB", cap / 1024));
    }
    Ok(bytes)
}

fn version(bytes: &[u8]) -> String {
    let d = ring::digest::digest(&ring::digest::SHA256, bytes);
    d.as_ref()[..6].iter().map(|b| format!("{b:02x}")).collect()
}

/// What a raster file is, by its first bytes.
fn raster_format(b: &[u8]) -> Option<image::ImageFormat> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(image::ImageFormat::Png)
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(image::ImageFormat::Jpeg)
    } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some(image::ImageFormat::WebP)
    } else if b.starts_with(&[0, 0, 1, 0]) {
        Some(image::ImageFormat::Ico)
    } else {
        None
    }
}

/// Decodes a raster picture within limits and makes it again as a PNG of at most SIDE by SIDE.
fn raster(bytes: &[u8], fmt: image::ImageFormat) -> Result<Normalised, String> {
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), fmt);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().map_err(|_| "it is not a picture Lumen can read".to_string())?;
    if img.width() == 0 || img.height() == 0 {
        return Err("the picture is empty".into());
    }
    let img = if img.width() > SIDE || img.height() > SIDE {
        img.resize(SIDE, SIDE, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let mut out = Vec::new();
    img.to_rgba8()
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .map_err(|e| format!("the picture could not be made again: {e}"))?;
    Ok(Normalised { v: version(&out), bytes: out, mime: "image/png" })
}

/// Checks an SVG strictly (see the module's head) and keeps it as it is.
pub fn svg(bytes: &[u8]) -> Result<Normalised, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "an SVG must be UTF-8 text".to_string())?;
    let text = text.trim_start_matches('\u{feff}');
    let lower = text.to_ascii_lowercase();
    // The root: past an XML declaration and comments, the first element is <svg.
    let mut rest = lower.trim_start();
    loop {
        if let Some(r) = rest.strip_prefix("<?xml") {
            rest = r.split_once("?>").map(|x| x.1).ok_or("not an SVG")?.trim_start();
        } else if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.split_once("-->").map(|x| x.1).ok_or("not an SVG")?.trim_start();
        } else {
            break;
        }
    }
    let root_ok = rest.strip_prefix("<svg").is_some_and(|r| r.starts_with(|c: char| c.is_whitespace() || c == '>'));
    if !root_ok {
        return Err("it is not an SVG picture".into());
    }
    const REFUSED: &[&str] = &[
        "<script",
        "<!doctype",
        "<!entity",
        "<foreignobject",
        "<iframe",
        "<embed",
        "<object",
        "<html",
        "<body",
        "<link",
        "<base",
        "<animate", // can set an href or an event at a later time
        "<set",
        "javascript:",
        "data:text",
        "@import",
        "url(http",
        "url(//",
    ];
    if let Some(bad) = REFUSED.iter().find(|b| lower.contains(*b)) {
        return Err(format!("an SVG icon may not hold {bad}"));
    }
    // An event handler: on…= as an attribute.
    let bytes_l = lower.as_bytes();
    for (i, w) in bytes_l.windows(3).enumerate() {
        if (w[0].is_ascii_whitespace() || w[0] == b'/' || w[0] == b'"' || w[0] == b'\'') && &w[1..] == b"on" {
            let name_end = bytes_l[i + 3..].iter().position(|c| !c.is_ascii_alphabetic()).map(|p| i + 3 + p);
            if let Some(e) = name_end
                && e > i + 3
                && bytes_l[e..].iter().find(|c| !c.is_ascii_whitespace()) == Some(&b'=')
            {
                return Err("an SVG icon may not hold an event handler".into());
            }
        }
    }
    // Links only to its own parts (href="#…").
    for key in ["href=\"", "href='", "href ="] {
        for (i, _) in lower.match_indices(key) {
            let after = lower[i + key.len()..].trim_start_matches(['"', '\'', ' ']);
            if !after.starts_with('#') {
                return Err("an SVG icon may only link to its own parts".into());
            }
        }
    }
    let bytes = text.as_bytes().to_vec();
    Ok(Normalised { v: version(&bytes), bytes, mime: "image/svg+xml" })
}

/// Reads a file the person or the folder offers and makes it an icon, or says why it can't be one.
pub fn normalise_file(path: &Path) -> Result<Normalised, String> {
    let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
    if !EXTS.contains(&ext.as_str()) {
        return Err("an icon is a PNG, ICO, SVG, JPEG or WebP file".into());
    }
    if ext == "svg" {
        return svg(&read_capped(path, SVG_MAX)?);
    }
    let bytes = read_capped(path, RASTER_MAX)?;
    let fmt = raster_format(&bytes).ok_or("it is not a PNG, ICO, JPEG or WebP picture")?;
    raster(&bytes, fmt)
}

/// Round 16, lane mcp: bytes an MCP server gave as its icon (`mime` as it named them), made an icon by the same
/// rules as a file: an SVG of at most 64 KB checked strictly, or a PNG, JPEG or WebP (told by its bytes, which must be
/// what `mime` says) made again as a PNG of at most 96 px. ICO is not an MCP icon type.
pub fn normalise_bytes(bytes: &[u8], mime: &str) -> Result<Normalised, String> {
    let mime = mime.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    if mime == "image/svg+xml" {
        if bytes.len() as u64 > SVG_MAX {
            return Err(format!("an icon is at most {} KB", SVG_MAX / 1024));
        }
        return svg(bytes);
    }
    let fmt = raster_format(bytes).ok_or("it is not a PNG, JPEG or WebP picture")?;
    let named = match fmt {
        image::ImageFormat::Png => "image/png",
        image::ImageFormat::Jpeg => "image/jpeg",
        image::ImageFormat::WebP => "image/webp",
        _ => return Err("it is not a PNG, JPEG or WebP picture".into()),
    };
    if !mime.is_empty() && mime != named && !(mime == "image/jpg" && named == "image/jpeg") {
        return Err(format!("it says it is {mime} and is {named}"));
    }
    raster(bytes, fmt)
}

/// The first usual place in `folder` that holds an icon the engine takes: its path there (with `/`) and the icon.
pub fn find(folder: &Path) -> Option<(String, Normalised)> {
    for rel in PLACES {
        let Some(path) = inside(folder, Path::new(rel)) else { continue };
        if let Ok(n) = normalise_file(&path) {
            return Some((rel.to_string(), n));
        }
    }
    None
}

/// r23-small: how often a working project's icon places are looked at.
pub const WATCH_EVERY: std::time::Duration = std::time::Duration::from_secs(3);

/// What is watched for a project's icon.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Watch {
    /// She chose the letter, or picked a file from outside the folder.
    Nothing,
    /// The usual places (a found icon, or none yet).
    Places,
    /// The file she picked inside the folder, by its path there.
    Picked(String),
}

fn watch_of(p: &Project) -> Watch {
    match &p.icon {
        _ if p.icon_letter => Watch::Nothing,
        Some(i) if i.from == IconFrom::Picked => {
            if i.in_folder { Watch::Picked(i.name.clone()) } else { Watch::Nothing }
        }
        _ => Watch::Places,
    }
}

/// Each watched path's size and time, or nothing where there is no file.
type Stamp = Vec<Option<(u64, std::time::SystemTime)>>;

fn stamp(folder: &Path, w: &Watch) -> Stamp {
    let one = |rel: &str| {
        std::fs::symlink_metadata(folder.join(rel))
            .ok()
            .map(|m| (m.len(), m.modified().unwrap_or(std::time::UNIX_EPOCH)))
    };
    match w {
        Watch::Nothing => vec![],
        Watch::Places => PLACES.iter().map(|r| one(r)).collect(),
        Watch::Picked(name) => vec![one(name)],
    }
}

impl Engine {
    fn icons_dir(&self) -> PathBuf {
        self.home.join("icons")
    }

    fn icon_file(&self, pid: &str, ext: &str) -> PathBuf {
        self.icons_dir().join(format!("{pid}.{ext}"))
    }

    fn drop_icon_files(&self, pid: &str) {
        for ext in ["png", "svg"] {
            let _ = std::fs::remove_file(self.icon_file(pid, ext));
        }
    }

    /// Keeps a normalised icon for a project and tells every client; nothing happens when it is the same one. The
    /// `bool` is [`ProjectIcon::in_folder`].
    fn keep_icon(&self, pid: &str, n: Option<(String, IconFrom, Normalised, bool)>, letter: bool) -> ApiResult<Project> {
        let same = {
            let st = self.lock();
            let p = st.projects.get(pid).ok_or_else(|| ApiError::not_found("no such project"))?;
            p.icon_letter == letter
                && match (&p.icon, &n) {
                    (Some(a), Some((name, from, x, inf))) => {
                        a.v == x.v && &a.name == name && a.from == *from && a.in_folder == *inf
                    }
                    (None, None) => true,
                    _ => false,
                }
        };
        if same {
            return self.lock().projects.get(pid).cloned().ok_or_else(|| ApiError::not_found("no such project"));
        }
        if let Some((_, _, x, _)) = &n {
            std::fs::create_dir_all(self.icons_dir())
                .and_then(|_| {
                    let tmp = self.icons_dir().join(format!("{pid}.new"));
                    std::fs::write(&tmp, &x.bytes)?;
                    self.drop_icon_files(pid);
                    std::fs::rename(&tmp, self.icon_file(pid, x.ext()))
                })
                .map_err(|e| ApiError::new(ErrorCode::Internal, format!("the icon could not be kept: {e}")))?;
        } else {
            self.drop_icon_files(pid);
        }
        let mut st = self.lock();
        let p = st.projects.get_mut(pid).ok_or_else(|| ApiError::not_found("no such project"))?;
        p.icon = n.map(|(name, from, x, in_folder)| ProjectIcon { v: x.v, from, name, in_folder });
        p.icon_letter = letter;
        let project = p.clone();
        self.store.put_project(&project);
        st.emit(Event::Project(ProjectEvent { project: project.clone() }));
        Ok(project)
    }

    /// Looks in a project's folder for its icon, unless the person picked one or chose the letter. Off the engine's
    /// lock and its threads: a few dozen look-ups of a file's kind, and one decode.
    pub(crate) async fn find_icon(self: &Arc<Self>, pid: &str) {
        let folder = {
            let st = self.lock();
            match st.projects.get(pid) {
                Some(p) if !p.icon_letter && p.icon.as_ref().is_none_or(|i| i.from == IconFrom::Found) => {
                    PathBuf::from(&p.path)
                }
                _ => return,
            }
        };
        let found = tokio::task::spawn_blocking(move || find(&folder)).await.ok().flatten();
        // The person may have picked one meanwhile.
        let still = {
            let st = self.lock();
            st.projects
                .get(pid)
                .is_some_and(|p| !p.icon_letter && p.icon.as_ref().is_none_or(|i| i.from == IconFrom::Found))
        };
        if still {
            let _ = self.keep_icon(pid, found.map(|(rel, n)| (rel, IconFrom::Found, n, false)), false);
        }
    }

    /// At start: every project's icon looked for again (a file found before may have changed or gone).
    pub async fn find_icons(self: &Arc<Self>) {
        let ids: Vec<Id> = self.lock().projects.keys().cloned().collect();
        for id in ids {
            self.find_icon(&id).await;
        }
    }

    /// Forgets a removed project's icon.
    pub(crate) fn forget_icon(&self, pid: &str) {
        self.drop_icon_files(pid);
    }

    pub(crate) fn project_icon(&self, p: IdParams) -> ApiResult<ProjectIconReply> {
        let icon = {
            let st = self.lock();
            st.projects.get(&p.id).ok_or_else(|| ApiError::not_found("no such project"))?.icon.clone()
        };
        let icon = icon.ok_or_else(|| ApiError::not_found("the project has no icon"))?;
        for (ext, mime) in [("png", "image/png"), ("svg", "image/svg+xml")] {
            if let Ok(bytes) = std::fs::read(self.icon_file(&p.id, ext)) {
                return Ok(ProjectIconReply { mime: mime.into(), data: b64_encode(&bytes), v: icon.v });
            }
        }
        Err(ApiError::not_found("the project's icon is gone; look for it again"))
    }

    /// `project.iconSet`: a picked file, the letter, or a look in the folder again. A paired device may pick only a
    /// file inside the project's folder (it can't name files elsewhere on this computer).
    pub(crate) async fn project_icon_set(
        self: &Arc<Self>,
        device: bool,
        p: ProjectIconSetParams,
    ) -> ApiResult<ProjectAddReply> {
        let folder = {
            let st = self.lock();
            PathBuf::from(&st.projects.get(&p.id).ok_or_else(|| ApiError::not_found("no such project"))?.path)
        };
        if let Some(raw) = p.path.filter(|s| !s.trim().is_empty()) {
            if raw.contains('\0') || raw.len() > 4096 {
                return Err(ApiError::bad("not a path"));
            }
            // Round 16 (R16-PROJICON.md): a path copied on Windows ("Copy as path" in Explorer) comes in double quotes.
            let given = PathBuf::from(unquote(raw.trim()));
            let rel = if given.is_absolute() { relative_to(&folder, &given) } else { Some(given.clone()) };
            let (path, name, in_folder) = match rel.as_deref().and_then(|r| inside(&folder, r).map(|p| (p, r.to_path_buf()))) {
                Some((path, r)) => (
                    path,
                    r.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"),
                    true,
                ),
                None if device => {
                    return Err(ApiError::bad("from a phone, an icon is a file inside the project's folder"));
                }
                None if !given.is_absolute() => return Err(ApiError::bad("no such file in the project's folder")),
                None => {
                    let name = given.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    (given, name, false)
                }
            };
            let n = tokio::task::spawn_blocking(move || normalise_file(&path))
                .await
                .map_err(|_| ApiError::new(ErrorCode::Internal, "the icon could not be read"))?
                .map_err(ApiError::bad)?;
            let project = self.keep_icon(&p.id, Some((name, IconFrom::Picked, n, in_folder)), false)?;
            return Ok(ProjectAddReply { project });
        }
        if p.letter == Some(true) {
            let project = self.keep_icon(&p.id, None, true)?;
            return Ok(ProjectAddReply { project });
        }
        // Neither: the letter or a picked file let go, and the folder looked in again.
        {
            let mut st = self.lock();
            if let Some(pr) = st.projects.get_mut(&p.id) {
                pr.icon_letter = false;
                if pr.icon.as_ref().is_some_and(|i| i.from == IconFrom::Picked) {
                    pr.icon = None;
                }
            }
        }
        self.drop_icon_files_if_picked(&p.id);
        self.find_icon(&p.id).await;
        let project = {
            let mut st = self.lock();
            let pr = st.projects.get(&p.id).cloned().ok_or_else(|| ApiError::not_found("no such project"))?;
            // When nothing changed the icon (none found, none before) the letter's end still has to reach clients.
            self.store.put_project(&pr);
            st.emit(Event::Project(ProjectEvent { project: pr.clone() }));
            pr
        };
        Ok(ProjectAddReply { project })
    }

    /// r23-small (ICONS.md "Seen by itself"): while a thread of a project works, and once when its turn ends, the
    /// project's usual places (or the picked file inside its folder) are looked at every [`WATCH_EVERY`]: a size and
    /// a time each, a few dozen look-ups. When one appeared, changed or went, the icon is looked for again (or the
    /// picked file read again) and every device hears the `project` event. Never for a project whose letter she chose
    /// or whose picked file is outside its folder. One task for the engine, holding no reference to it while it waits.
    pub fn icons_watch(self: &Arc<Self>) {
        let weak = Arc::downgrade(self);
        tokio::spawn(async move {
            let mut seen: std::collections::HashMap<Id, Stamp> = Default::default();
            loop {
                tokio::time::sleep(WATCH_EVERY).await;
                let Some(e) = weak.upgrade() else { return };
                if e.closing.load(std::sync::atomic::Ordering::SeqCst) {
                    return;
                }
                let targets: Vec<(Id, PathBuf, Watch, bool)> = {
                    let st = e.lock();
                    st.projects
                        .values()
                        .filter(|p| p.working > 0 || seen.contains_key(&p.id))
                        .map(|p| (p.id.clone(), PathBuf::from(&p.path), watch_of(p), p.working > 0))
                        .collect()
                };
                seen.retain(|id, _| targets.iter().any(|t| &t.0 == id));
                for (pid, folder, w, working) in targets {
                    if matches!(w, Watch::Nothing) {
                        seen.remove(&pid);
                        continue;
                    }
                    let (f, w2) = (folder.clone(), w.clone());
                    let Ok(now) = tokio::task::spawn_blocking(move || stamp(&f, &w2)).await else { continue };
                    if seen.get(&pid) != Some(&now) {
                        e.icon_again(&pid, &folder, &w).await;
                    }
                    if working {
                        seen.insert(pid, now);
                    } else {
                        seen.remove(&pid);
                    }
                }
            }
        });
    }

    /// The icon looked for again, or the picked file inside the folder read again (left as it is when it is gone or
    /// no longer a picture the rules take).
    async fn icon_again(self: &Arc<Self>, pid: &str, folder: &Path, w: &Watch) {
        match w {
            Watch::Nothing => {}
            Watch::Places => self.find_icon(pid).await,
            Watch::Picked(name) => {
                let (f, n) = (folder.to_path_buf(), name.clone());
                let read = tokio::task::spawn_blocking(move || {
                    inside(&f, Path::new(&n)).ok_or_else(|| "gone".to_string()).and_then(|p| normalise_file(&p))
                })
                .await;
                let still = self.lock().projects.get(pid).is_some_and(|p| watch_of(p) == *w);
                if let (Ok(Ok(n)), true) = (read, still) {
                    let _ = self.keep_icon(pid, Some((name.clone(), IconFrom::Picked, n, true)), false);
                }
            }
        }
    }

    fn drop_icon_files_if_picked(&self, pid: &str) {
        let none = self.lock().projects.get(pid).is_none_or(|p| p.icon.is_none());
        if none {
            self.drop_icon_files(pid);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_rules() {
        assert!(
            svg(br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"><rect width="1" height="1"/></svg>"#)
                .is_ok()
        );
        assert!(svg(b"<?xml version=\"1.0\"?>\n<!-- a -->\n<svg viewBox='0 0 1 1'><use href='#a'/></svg>").is_ok());
        for bad in [
            &b"<!doctype html><html><body><script>alert(1)</script></body></html>"[..],
            b"<html><svg></svg></html>",
            b"<svg><script>alert(1)</script></svg>",
            b"<svg onload=\"alert(1)\"></svg>",
            b"<svg><rect onclick = 'x'/></svg>",
            b"<svg><foreignObject><div/></foreignObject></svg>",
            b"<svg><image href=\"https://example.invalid/x.png\"/></svg>",
            b"<svg><a xlink:href=\"javascript:alert(1)\"/></svg>",
            b"<!DOCTYPE svg [<!ENTITY x \"y\">]><svg></svg>",
            b"<svgx></svgx>",
            b"\xff\xfe<svg></svg>",
        ] {
            assert!(svg(bad).is_err(), "{}", String::from_utf8_lossy(bad));
        }
        // "on" inside a word or a value is not a handler.
        assert!(
            svg(b"<svg><path d=\"M0 0\" stroke-width=\"2\" data-x=\"option\"/><text>on = off</text></svg>").is_ok()
        );
    }

    #[test]
    fn raster_is_made_again_small() {
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(400, 200, image::Rgba([10, 20, 30, 255]))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let n = raster(&png, image::ImageFormat::Png).unwrap();
        assert_eq!(n.mime, "image/png");
        let back = image::load_from_memory(&n.bytes).unwrap();
        assert_eq!((back.width(), back.height()), (96, 48));
        assert!(raster(b"\x89PNG\r\n\x1a\nnot really", image::ImageFormat::Png).is_err());
        assert_eq!(raster_format(b"<html>"), None);
    }
}
