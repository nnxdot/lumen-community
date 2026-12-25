//! A file a reply points to (PROTOCOL-2.md, "A file a reply points to"): a picture, a 3D model or a page for an HTML
//! card an agent names in its reply (`![shot](out/shot.png)`), read in pieces for showing it in the conversation.
//!
//! Normally from inside the thread's own folders: its project, its worktree, its folder of its own (a thread with no
//! project, a bot's). The path is followed through every link and `..` first ([`std::fs::canonicalize`]) and must then
//! lie under one of those folders, also followed through their links. For owners only, the thread can also name
//! a specific outside file. Only supported types, told by their first bytes as well as their name, so a note renamed
//! `x.png` is never read. At most 20 MB. Every piece is checked again from the start: nothing is kept between calls.

use std::path::{Path, PathBuf};

use lumen_proto::*;

use crate::{
    engine::{ApiError, ApiResult, Engine},
    util::b64_encode,
};

/// What a file is, from its first bytes and its name together; `None`: not a picture or a model Lumen shows.
pub fn sniff(head: &[u8], name: &str) -> Option<&'static str> {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    let raster = || {
        if head.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some("image/png")
        } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some("image/jpeg")
        } else if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
            Some("image/gif")
        } else if head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP" {
            Some("image/webp")
        } else {
            None
        }
    };
    let text = || !head.contains(&0) && std::str::from_utf8(cut_utf8(head)).is_ok();
    let trimmed = || {
        let h = head.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(head);
        let n = h.iter().take_while(|b| b.is_ascii_whitespace()).count();
        &h[n..]
    };
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" => raster(),
        "svg" => {
            let t = trimmed();
            (text() && t.starts_with(b"<") && contains(head, b"<svg")).then_some("image/svg+xml")
        }
        "glb" => head.starts_with(b"glTF").then_some("model/gltf-binary"),
        "gltf" => (text() && trimmed().starts_with(b"{")).then_some("model/gltf+json"),
        "stl" => Some("model/stl"),
        "obj" => text().then_some("model/obj"),
        "ply" => head.starts_with(b"ply").then_some("model/ply"),
        // Round 15, lane visuals (part 7): an OBJ's materials, and a glTF's buffer beside it.
        "mtl" => text().then_some("model/mtl"),
        "bin" => Some("model/gltf-buffer"),
        // A page the agent made, for an HTML card: drawn by the app with its scripts and the network off.
        "html" | "htm" => (text() && trimmed().starts_with(b"<")).then_some("text/html"),
        _ => None,
    }
}

fn contains(h: &[u8], what: &[u8]) -> bool {
    h.windows(what.len()).any(|w| w == what)
}

/// The bytes up to the last whole UTF-8 character (a head cut in the middle of one is still text).
fn cut_utf8(b: &[u8]) -> &[u8] {
    match std::str::from_utf8(b) {
        Ok(_) => b,
        Err(e) if e.error_len().is_none() => &b[..e.valid_up_to()],
        Err(_) => b,
    }
}

/// The path as the reply wrote it, made a path: `file://` taken off (with its %20s), relative to `base`. `None` for
/// what is not a path on this computer (a web address, `~`, an empty one).
pub fn written_path(written: &str, base: &Path) -> Option<PathBuf> {
    written_path_from(written, base, home_dir().as_deref())
}

/// The home folder of the person the engine runs as.
fn home_dir() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).filter(|p| p.is_absolute())
}

/// [`written_path`] with the home folder given. Round 17, lane visuals (Sam's picture 29): a path from the home folder,
/// `~/…` (and `~\…` on Windows), is read from `home`, and so is `C:~/…`, which an agent on a PC wrote for a model and
/// a picture; `~other/…` stays nothing. What it names is still judged as before (inside the thread's folders, or
/// named by the thread itself).
pub fn written_path_from(written: &str, base: &Path, home: Option<&Path>) -> Option<PathBuf> {
    let w = written.trim();
    let b = w.as_bytes();
    let w = if b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'~' { &w[2..] } else { w };
    if let Some(rest) = w.strip_prefix("~/").or_else(|| if cfg!(windows) { w.strip_prefix("~\\") } else { None }) {
        if rest.is_empty() || rest.contains('\0') || rest.contains("://") || rest.len() > 4096 {
            return None;
        }
        return home.map(|h| h.join(rest));
    }
    if w.is_empty() || w.len() > 4096 || w.contains('\0') {
        return None;
    }
    let w = match w.strip_prefix("file://") {
        Some(rest) => {
            let rest = rest.strip_prefix("localhost").unwrap_or(rest);
            let decoded = percent_decode(rest)?;
            // file:///C:/x on Windows.
            if decoded.len() > 3 && decoded.as_bytes()[0] == b'/' && decoded.as_bytes()[2] == b':' {
                decoded[1..].to_string()
            } else {
                decoded
            }
        }
        None => w.to_string(),
    };
    if w.starts_with('~') || w.contains("://") || w.starts_with("data:") {
        return None;
    }
    let p = PathBuf::from(&w);
    Some(if p.is_absolute() { p } else { base.join(p) })
}

fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    let s = String::from_utf8(out).ok()?;
    (!s.contains('\0')).then_some(s)
}

/// The file `written` names, if it lies under one of `roots` once every link is followed: its real path.
pub fn inside(written: &str, base: &Path, roots: &[PathBuf]) -> Result<PathBuf, ApiError> {
    inside_or(written, base, roots, OUTSIDE)
}

/// The judge itself, for every caller (a reply's pictures here, the Files panel in `files.rs`): `written` followed
/// through every link and `..` must lie under one of `roots`, each also followed through its links; `outside` is what
/// is said when it does not. The thing named must be there.
pub fn inside_or(written: &str, base: &Path, roots: &[PathBuf], outside: &str) -> Result<PathBuf, ApiError> {
    let p = written_path(written, base).ok_or_else(|| ApiError::bad(outside))?;
    let real = crate::proc::real_path(&p).map_err(|_| ApiError::not_found("There is no such file."))?;
    let under = roots.iter().filter_map(|r| crate::proc::real_path(r).ok()).any(|r| real.starts_with(&r));
    if !under {
        return Err(ApiError::bad(outside));
    }
    Ok(real)
}

/// The Files panel's first gate, before the judge above: a path relative to the thread's folder as the panel names
/// it, `/` between names, and nothing else. Refused: an absolute path, a drive (`C:`), a `\`, an empty name, `.`,
/// `..`, a NUL, a `file://` or any address, `~`. `""` is the folder itself.
pub fn plain(rel: &str, outside: &str) -> Result<PathBuf, ApiError> {
    let bad = || ApiError::bad(outside);
    if rel.is_empty() {
        return Ok(PathBuf::new());
    }
    if rel.len() > 4096 || rel.contains('\0') || rel.contains('\\') || rel.contains(':') || rel.starts_with('~') {
        return Err(bad());
    }
    let mut out = PathBuf::new();
    for part in rel.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err(bad());
        }
        out.push(part);
    }
    if out.is_absolute() || out.has_root() {
        return Err(bad());
    }
    Ok(out)
}

/// For a file that may not be there yet (one about to be made): its folder must be there and pass the judge, and its
/// name must be a plain name. The real path it would have.
pub fn inside_new(rel: &Path, base: &Path, roots: &[PathBuf], outside: &str) -> Result<PathBuf, ApiError> {
    let name = rel.file_name().filter(|n| !n.is_empty()).ok_or_else(|| ApiError::bad(outside))?;
    let folder = base.join(rel.parent().unwrap_or(Path::new("")));
    let real = crate::proc::real_path(&folder).map_err(|_| ApiError::not_found("There is no such folder."))?;
    let under = roots.iter().filter_map(|r| crate::proc::real_path(r).ok()).any(|r| real.starts_with(&r));
    if !under || !real.is_dir() {
        return Err(ApiError::bad(outside));
    }
    Ok(real.join(name))
}

const OUTSIDE: &str = "Lumen shows a reply's pictures only from inside the thread's project and its own folders, or a file the thread itself named.";

impl Engine {
    /// The folders a thread's reply may show files from.
    fn reply_roots(&self, tid: &str) -> ApiResult<(PathBuf, Vec<PathBuf>)> {
        let st = self.lock();
        let t = st.threads.get(tid).ok_or_else(|| ApiError::not_found("no such thread"))?;
        let base = self.thread_folder(&st, tid);
        let mut roots = vec![base.clone()];
        if let Some(w) = &t.rec.shell.worktree {
            roots.push(PathBuf::from(&w.path));
        }
        if let Some(p) = t.rec.shell.project_id.as_ref().and_then(|p| st.projects.get(p)) {
            roots.push(PathBuf::from(&p.path));
        }
        Ok((base, roots))
    }

    pub(crate) async fn thread_file(&self, conn: u64, p: ThreadFileParams) -> ApiResult<ThreadFileReply> {
        if p.limit == 0 || p.limit > ATTACHMENT_CHUNK as u64 {
            return Err(ApiError::bad("limit is 1 to 256 KB"));
        }
        if self.lock().conn_is_guest(conn) {
            return Err(ApiError::new(ErrorCode::Unauthorized, "Guests cannot read files on this computer"));
        }
        let (base, roots) = self.reply_roots(&p.thread_id)?;
        // An owner's device can also read a picture explicitly named in this conversation.
        let outside_ok = self.thread_named(&p.thread_id, &p.path).await;
        let written = p.path.clone();
        tokio::task::spawn_blocking(move || read_piece(&written, &base, &roots, outside_ok, p.from, p.limit))
            .await
            .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?
    }

    /// Round 15: whether the thread's own entries (its newest 400: replies, steps, what was attached) hold `written`
    /// exactly. A yes is kept for ten minutes, so the pieces of one file don't each read the thread again.
    pub(crate) async fn thread_named(&self, tid: &str, written: &str) -> bool {
        let w = written.trim();
        if w.is_empty() || w.len() > 4096 {
            return false;
        }
        let key = format!("{tid}\n{w}");
        if named_seen(&key) {
            return true;
        }
        let reference = ReplyPath::new(w);
        // The reply being written now, whose words may not be kept yet.
        let live = {
            let st = self.lock();
            st.threads
                .get(tid)
                .and_then(|t| t.run.as_ref())
                .is_some_and(|r| serde_json::to_string(&r.entry).is_ok_and(|j| reference.in_entry(&j)))
        };
        // The store already holds the serialized entry. Check newest first and stop on the
        // first match instead of decoding and re-encoding hundreds of full replies per picture.
        let found = live || {
            let tid = tid.to_owned();
            self.store
                .read(move |db| {
                    let mut stmt =
                        db.prepare_cached("SELECT json FROM entries WHERE thread_id=?1 ORDER BY ord DESC LIMIT ?2")?;
                    let mut rows = stmt.query(rusqlite::params![tid, NAMED_ENTRIES])?;
                    while let Some(row) = rows.next()? {
                        if reference.in_entry(row.get_ref(0)?.as_str()?) {
                            return Ok(true);
                        }
                    }
                    Ok(false)
                })
                .await
                .unwrap_or(false)
        };
        if found {
            named_keep(key);
        }
        found
    }
}

/// A path written in Markdown is escaped once by the entry serializer. A visual
/// card's path is already a JSON string inside that text. Match the complete inner
/// string, including its quotes, without unescaping the rest of the conversation.
struct ReplyPath {
    plain: String,
    nested: Option<String>,
}

impl ReplyPath {
    fn new(path: &str) -> Self {
        let quoted = serde_json::to_string(path).expect("path serializes");
        let plain = quoted[1..quoted.len() - 1].to_owned();
        let nested = (plain != path).then(|| {
            let encoded = serde_json::to_string(&quoted).expect("quoted path serializes");
            encoded[1..encoded.len() - 1].to_owned()
        });
        Self { plain, nested }
    }

    fn in_entry(&self, json: &str) -> bool {
        json.contains(&self.plain) || self.nested.as_ref().is_some_and(|path| json.contains(path))
    }
}

/// How many of a thread's newest entries are read for a path it named.
const NAMED_ENTRIES: u32 = 400;
/// Paths a thread named, as `thread\npath`, and when that was found: the last 256, for ten minutes.
static NAMED: std::sync::Mutex<Vec<(String, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());
fn named_seen(key: &str) -> bool {
    let mut v = NAMED.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|(_, t)| t.elapsed() < std::time::Duration::from_secs(600));
    v.iter().any(|(k, _)| k == key)
}
fn named_keep(key: String) {
    let mut v = NAMED.lock().unwrap_or_else(|e| e.into_inner());
    if v.len() >= 256 {
        v.remove(0);
    }
    v.push((key, std::time::Instant::now()));
}

/// The file `written` names, outside the thread's folders: its real path, followed through every link. It must be a
/// file that is there; what it is is still told by its bytes ([`sniff`]).
fn named_file(written: &str, base: &Path) -> Result<PathBuf, ApiError> {
    let p = written_path(written, base).ok_or_else(|| ApiError::bad(OUTSIDE))?;
    crate::proc::real_path(&p).map_err(|_| ApiError::not_found("There is no such file."))
}

fn read_piece(
    written: &str,
    base: &Path,
    roots: &[PathBuf],
    outside_ok: bool,
    from: u64,
    limit: u64,
) -> ApiResult<ThreadFileReply> {
    use std::io::{Read, Seek, SeekFrom};
    let real = match inside(written, base, roots) {
        Ok(r) => r,
        Err(e) if outside_ok && e.code != ErrorCode::NotFound => named_file(written, base)?,
        Err(e) => return Err(e),
    };
    let mut f = std::fs::File::open(&real).map_err(|_| ApiError::not_found("There is no such file."))?;
    let meta = f.metadata().map_err(|_| ApiError::not_found("There is no such file."))?;
    if !meta.is_file() {
        return Err(ApiError::bad("That is a folder, not a picture."));
    }
    let total = meta.len();
    if total > THREAD_FILE_BYTES {
        return Err(ApiError::bad("Lumen shows a picture of at most 20 MB."));
    }
    let name = real.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut head = Vec::new();
    (&mut f).take(4096).read_to_end(&mut head).map_err(|_| ApiError::not_found("There is no such file."))?;
    let mime =
        sniff(&head, &name).ok_or_else(|| ApiError::bad("That file is not a picture or a model Lumen shows."))?;
    f.seek(SeekFrom::Start(from.min(total))).map_err(|_| ApiError::not_found("There is no such file."))?;
    let mut buf = Vec::new();
    f.take(limit).read_to_end(&mut buf).map_err(|_| ApiError::not_found("There is no such file."))?;
    Ok(ThreadFileReply {
        data: b64_encode(&buf),
        total,
        mime: mime.to_string(),
        name,
        path: real.to_string_lossy().into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_visual_paths_match_their_entry_and_only_the_named_file() {
        let path = r"C:\Users\dev\Build output\preview.png";
        let card = serde_json::json!({ "type": "image", "path": path });
        let reply = serde_json::json!({ "text": format!("```lumen-visual\n{card}\n```") }).to_string();
        assert!(ReplyPath::new(path).in_entry(&reply));
        assert!(!ReplyPath::new(r"C:\Users\dev\Build output\other.png").in_entry(&reply));
        assert!(ReplyPath::new(path).in_entry(&serde_json::json!({ "text": path }).to_string()));
    }

    #[test]
    fn pictures_are_told_by_their_bytes_and_their_name() {
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n....", "a.png"), Some("image/png"));
        assert_eq!(sniff(b"\xFF\xD8\xFF\xE0", "a.JPG"), Some("image/jpeg"));
        assert_eq!(sniff(b"GIF89a", "a.gif"), Some("image/gif"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 ", "a.webp"), Some("image/webp"));
        assert_eq!(sniff(b"\xEF\xBB\xBF <?xml version=\"1.0\"?><svg xmlns=\"x\"/>", "a.svg"), Some("image/svg+xml"));
        assert_eq!(sniff(b"ply\nformat ascii 1.0\n", "m.ply"), Some("model/ply"));
        assert_eq!(sniff(b"glTF\x02\0\0\0", "m.glb"), Some("model/gltf-binary"));
        // A note or a key renamed as a picture is not one.
        assert_eq!(sniff(b"OPENAI_API_KEY=sk-...", "secret.png"), None);
        assert_eq!(sniff(b"-----BEGIN OPENSSH PRIVATE KEY-----", "id.svg"), None);
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n", "a.txt"), None);
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n", "noname"), None);
        assert_eq!(sniff(b"v 0 0 0\0", "m.obj"), None);
        assert_eq!(sniff(b"<!doctype html><p>hi", "card.html"), Some("text/html"));
        assert_eq!(sniff(b"plain words", "card.html"), None);
    }

    #[cfg(unix)]
    #[test]
    fn written_paths() {
        let base = Path::new("/p/proj");
        assert_eq!(written_path("out/a.png", base), Some(PathBuf::from("/p/proj/out/a.png")));
        assert_eq!(written_path("file:///tmp/a%20b.png", base), Some(PathBuf::from("/tmp/a b.png")));
        assert_eq!(written_path("https://x.test/a.png", base), None);
        assert_eq!(written_path_from("~/a.png", base, None), None);
        // Round 17: from the home folder, also as an agent on a PC wrote it.
        let home = Some(Path::new("/home/dev"));
        assert_eq!(written_path_from("~/a.png", base, home), Some(PathBuf::from("/home/dev/a.png")));
        assert_eq!(
            written_path_from("C:~/Documents/Certael/lumen-demo/planet.obj", base, home),
            Some(PathBuf::from("/home/dev/Documents/Certael/lumen-demo/planet.obj"))
        );
        for nothing in ["~", "~/", "~other/a.png", "~/https://x.test/a.png"] {
            assert_eq!(written_path_from(nothing, base, home), None, "{nothing}");
        }
        assert_eq!(written_path("data:image/png;base64,AA", base), None);
        assert_eq!(written_path("", base), None);
        assert_eq!(written_path("file:///a%00.png", base), None);
    }
}
