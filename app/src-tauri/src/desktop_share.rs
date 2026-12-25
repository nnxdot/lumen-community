//! Desktop Open With. Keep names only until the person chooses Review files.
//! URLs carry words only. The webview cannot supply a path to the reader.
use std::{
    fs::{self, File},
    io::Read,
    path::{Component, Path, PathBuf},
    sync::{Mutex, atomic::{AtomicU32, Ordering}},
};

use serde_json::{Value, json};
use tauri::{Url, ipc::Response};

use crate::share::{TEXT_MOST, clean};

const MAX_BYTES: usize = 20 * 1024 * 1024;
const EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "heic", "heif", "avif", "pdf", "txt", "url"];

#[derive(Default)]
struct Offer {
    text: String,
    paths: Vec<PathBuf>,
}

static NEXT: AtomicU32 = AtomicU32::new(1);
static PENDING: Mutex<Option<Offer>> = Mutex::new(None);
static REVIEW: Mutex<Option<(u32, Vec<PathBuf>)>> = Mutex::new(None);

fn words(value: &str, link: bool) -> Option<Offer> {
    if value.len() > TEXT_MOST * 4 || value.chars().count() > TEXT_MOST {
        return None;
    }
    let text = clean(value, TEXT_MOST);
    if text.is_empty() || text.contains(['\u{202e}', '\u{fffd}']) {
        return None;
    }
    if link {
        let url = Url::parse(&text).ok()?;
        if !matches!(url.scheme(), "http" | "https") || !url.has_host() || text.contains(char::is_whitespace) {
            return None;
        }
    }
    Some(Offer { text, ..Offer::default() })
}

fn share_link(s: &str) -> Option<Offer> {
    if s.len() > crate::links::MOST || !s.starts_with("lumen-community://share?") || s.contains('#')
        || !s.bytes().all(|b| (0x21..=0x7e).contains(&b))
    {
        return None;
    }
    let url = Url::parse(s).ok()?;
    let mut fields = url.query_pairs();
    let (key, value) = fields.next()?;
    if fields.next().is_some() || !matches!(key.as_ref(), "text" | "url") {
        return None;
    }
    words(&value, key == "url")
}

fn supported(path: &Path) -> bool {
    let Some(s) = path.to_str() else { return false };
    if !path.is_absolute() || s.len() > 4096 || s.starts_with("//")
        || s.chars().any(|c| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{fffd}'))
        || path.components().any(|c| matches!(c, Component::ParentDir))
    {
        return false;
    }
    #[cfg(windows)]
    if !matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_)))
        || s[2..].contains(':')
    {
        return false;
    }
    #[cfg(unix)]
    if s.contains('\\') || path.starts_with("/dev") || path.starts_with("/proc") || path.starts_with("/sys") {
        return false;
    }
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTENSIONS.iter().any(|t| e.eq_ignore_ascii_case(t)))
}

fn files(paths: Vec<PathBuf>) -> Option<Offer> {
    if !(1..=10).contains(&paths.len()) || !paths.iter().all(|p| supported(p)) {
        return None;
    }
    Some(Offer { paths, ..Offer::default() })
}

fn parse(args: &[String]) -> Option<Offer> {
    match args {
        [flag, s] if flag == "--share-text" => words(s, false),
        [flag, s] if flag == "--share-url" => words(s, true),
        [s] if s.starts_with("lumen-community://") => share_link(s),
        [s] if s.starts_with("https://") || s.starts_with("http://") => words(s, true),
        paths if paths.len() <= 10 => files(paths.iter().map(PathBuf::from).collect()),
        _ => None,
    }
}

fn arrive(offer: Option<Offer>) -> bool {
    let Some(offer) = offer else { return false };
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(offer);
    crate::notices::open_for_link();
    true
}

pub fn launch(argv: &[String]) -> bool {
    let args = argv.get(1..).unwrap_or_default();
    // Never import an official pairing secret as a shared URL.
    if matches!(args, [s] if s.starts_with("https://lumen.nnx.fyi/next/pair")) {
        return false;
    }
    arrive(parse(args))
}

#[cfg(target_os = "macos")]
pub fn opened(urls: &[Url]) -> bool {
    if let [url] = urls {
        if url.scheme() != "file" {
            return arrive(share_link(url.as_str()));
        }
    }
    if urls.len() > 10 {
        return false;
    }
    // Only Launch Services document events, never URL arguments or nested query values.
    let paths = urls.iter().map(|u| {
        if u.scheme() != "file" || u.host_str().is_some() || u.query().is_some() || u.fragment().is_some() {
            return None;
        }
        u.to_file_path().ok()
    }).collect::<Option<Vec<_>>>();
    arrive(paths.and_then(files))
}

pub fn waiting() -> bool {
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

pub fn take() -> Option<Value> {
    let offer = PENDING.lock().unwrap_or_else(|e| e.into_inner()).take()?;
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let details = json!({"id": id, "paths": offer.paths, "text": offer.text});
    *REVIEW.lock().unwrap_or_else(|e| e.into_inner()) = (!offer.paths.is_empty()).then_some((id, offer.paths));
    Some(details)
}

fn read_files(paths: Vec<PathBuf>) -> Result<Vec<u8>, ()> {
    let mut out = Vec::new();
    let mut remaining = MAX_BYTES;
    for path in paths {
        // Reject symlinks, special files and Windows reparse points before opening.
        for part in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
            let m = fs::symlink_metadata(part).map_err(|_| ())?;
            #[cfg(windows)]
            if std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x400 != 0 {
                return Err(());
            }
            if m.is_symlink() || (part == path.as_path() && (!m.is_file() || m.len() > remaining as u64)) {
                return Err(());
            }
        }
        let file = File::open(&path).map_err(|_| ())?;
        if !file.metadata().map_err(|_| ())?.is_file() {
            return Err(());
        }
        let start = out.len();
        out.extend_from_slice(&[0; 4]);
        let size = file.take(remaining as u64 + 1).read_to_end(&mut out).map_err(|_| ())?;
        if size == 0 || size > remaining {
            return Err(());
        }
        remaining -= size;
        out[start..start + 4].copy_from_slice(&(size as u32).to_le_bytes());
    }
    Ok(out)
}

#[tauri::command]
pub async fn desktop_share_files(window: tauri::WebviewWindow, id: u32, discard: bool) -> Result<Response, ()> {
    if window.label() != crate::window::MAIN {
        return Err(());
    }
    let paths = REVIEW.lock().map_err(|_| ())?.take_if(|(key, _)| *key == id).ok_or(())?.1;
    if discard {
        return Ok(Response::new(Vec::<u8>::new()));
    }
    let data = tauri::async_runtime::spawn_blocking(move || read_files(paths)).await.map_err(|_| ())??;
    Ok(Response::new(data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_only_carry_words() {
        for link in [
            "file:///tmp/private.txt",
            "lumen-community://share?path=%2Ftmp%2Fprivate.txt",
            "lumen-community://share?url=file:///tmp/a.pdf",
            "lumen-community://share?text=ok&file=a.pdf",
            "lumen-community://share?url=javascript:alert(1)",
            "lumen-community://thread/abc",
        ] {
            assert!(parse(&[link.into()]).is_none());
        }
        let plain = parse(&["lumen-community://share?text=%2Ftmp%2Fprivate.txt".into()]).unwrap();
        assert!(plain.paths.is_empty());
        assert_eq!(plain.text, "/tmp/private.txt");
        let web = parse(&["lumen-community://share?url=https%3A%2F%2Fexample.invalid".into()]).unwrap();
        assert!(web.paths.is_empty());
        assert_eq!(web.text, "https://example.invalid");
        assert!(parse(&["--share-text".into(), "a".repeat(TEXT_MOST + 1)]).is_none());
    }

    #[test]
    fn only_absolute_document_arguments_in_bounded_batches() {
        let root = if cfg!(windows) { "C:/standin/" } else { "/standin/" };
        let image = format!("{root}a b.PNG");
        assert_eq!(parse(&[image.clone(), format!("{root}b.pdf")]).unwrap().paths.len(), 2);
        assert!(parse(&vec![image.clone(); 11]).is_none());
        for bad in ["relative.txt", "//server/path.txt", r"\\server\share\a.pdf", "file:///a.pdf", "--at-login"] {
            assert!(parse(&[image.clone(), bad.into()]).is_none());
        }
        for bad in ["../a.txt", "a.exe", "a.svg", "a.pdf\n.txt"] {
            assert!(parse(&[format!("{root}{bad}")]).is_none());
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn rejects_remote_and_mixed_document_events() {
        let remote = Url::parse("file://server/a.pdf").unwrap();
        let local = Url::parse("file:///standin/b.pdf").unwrap();
        assert!(!opened(&[remote.clone()]));
        assert!(!opened(&[local, remote]));
    }
}
