//! Attachments (PROTOCOL-2.md): pictures and files a person sends with a message, uploaded in chunks or read from a
//! path on this computer, kept under the data folder's `attachments/`, one folder each.
//!
//! Caps: 20 MB each, 10 a message, 256 KB a chunk, and 2 GB in all ([`TOTAL_BYTES`]). When a new one would pass
//! the total, the oldest finished ones (except images in chat or queued) go first. A missing attachment is refused,
//! and reading one answers `not-found`. An upload that never ends is deleted an hour after it began (looked at when
//! the next one begins, and at start: no timer).

use std::{
    collections::HashMap,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use lumen_proto::*;
use serde::{Deserialize, Serialize};

use crate::{
    engine::{ApiError, ApiResult, Engine},
    util::{b64_decode, b64_encode, cap_chars, new_id, now_ms},
};

/// The most bytes all attachments may take on disk.
pub const TOTAL_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// An upload not ended within this is let go.
const UPLOAD_LIFE: Duration = Duration::from_secs(3600);
/// Uploads at once.
const UPLOADS_AT_ONCE: usize = 32;

/// An attachment as kept.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentRec {
    pub attachment: Attachment,
    /// The file's name on disk, in the attachment's own folder.
    pub file: String,
    pub at: i64,
}

pub(crate) struct Upload {
    rec: AttachmentRec,
    received: u64,
    next_seq: u32,
    file: std::fs::File,
    began: Instant,
}

#[derive(Default)]
pub(crate) struct Uploads {
    open: HashMap<Id, Upload>,
}

/// A name that is only a file's name: no folder, no character a file system refuses, at most 120 characters.
pub fn plain_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or("");
    let clean: String = last
        .chars()
        .map(|c| if c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
        .collect();
    let clean = clean.trim().trim_matches('.').to_string();
    let clean = cap_chars(&clean, 120);
    if clean.is_empty() { "attachment".to_string() } else { clean }
}

/// What a file is from its name, for one read from a path.
pub fn mime_for(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "json" => "application/json",
        "md" | "markdown" => "text/markdown",
        "txt" | "log" | "rs" | "ts" | "js" | "py" | "toml" | "yaml" | "yml" | "csv" | "html" | "css" | "sh" => {
            "text/plain"
        }
        _ => "application/octet-stream",
    }
}

/// A picture the agents can be shown as one; anything else is a file.
pub fn kind_for(mime: &str) -> AttachmentKind {
    match mime {
        "image/png" | "image/jpeg" | "image/gif" | "image/webp" => AttachmentKind::Image,
        _ => AttachmentKind::File,
    }
}

impl Engine {
    fn attachments_dir(&self) -> PathBuf {
        self.home.join("attachments")
    }

    /// Where an attachment's file is.
    pub(crate) fn attachment_path(&self, a: &Attachment) -> PathBuf {
        let dir = self.attachments_dir().join(&a.id);
        // The one file in its folder.
        std::fs::read_dir(&dir)
            .ok()
            .and_then(|mut rd| rd.find_map(|e| e.ok().map(|e| e.path())))
            .unwrap_or_else(|| dir.join(plain_name(&a.name)))
    }

    /// Lets go of uploads that never ended, and of folders the database does not know (left by a crash).
    pub(crate) async fn sweep_attachments(&self) {
        let known: std::collections::HashSet<String> =
            self.store.attachments().await.unwrap_or_default().into_iter().map(|r| r.attachment.id).collect();
        let open: std::collections::HashSet<String> = self.uploads.lock().unwrap().open.keys().cloned().collect();
        let Ok(rd) = std::fs::read_dir(self.attachments_dir()) else { return };
        for e in rd.flatten() {
            let id = e.file_name().to_string_lossy().into_owned();
            if !known.contains(&id) && !open.contains(&id) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }

    /// Makes room for `size` more bytes: the oldest finished attachments go until everything fits in the total.
    async fn make_room(&self, size: u64) -> ApiResult<()> {
        let mut all = self.store.attachments().await.map_err(internal)?;
        let open: u64 = self.uploads.lock().unwrap().open.values().map(|u| u.rec.attachment.size).sum();
        let mut used: u64 = all.iter().map(|r| r.attachment.size).sum::<u64>() + open;
        if used + size <= TOTAL_BYTES { return Ok(()); }
        let protected = self.store.referenced_images().await.map_err(internal)?;
        all.retain(|r| !protected.contains(&r.attachment.id));
        if used + size > TOTAL_BYTES + all.iter().map(|r| r.attachment.size).sum::<u64>() {
            return Err(ApiError::conflict("Attachment storage is full. Images in your chats have been kept."));
        }
        all.sort_by_key(|r| r.at);
        for r in all {
            if used + size <= TOTAL_BYTES {
                break;
            }
            used = used.saturating_sub(r.attachment.size);
            self.store.delete_attachment(&r.attachment.id);
            let _ = std::fs::remove_dir_all(self.attachments_dir().join(&r.attachment.id));
        }
        Ok(())
    }

    pub(crate) async fn attachment_begin(&self, p: AttachmentBeginParams) -> ApiResult<AttachmentIdReply> {
        if p.size > ATTACHMENT_BYTES {
            return Err(ApiError::bad("an attachment is at most 20 MB"));
        }
        let mime = p.mime.trim().to_ascii_lowercase();
        if mime.is_empty() || mime.len() > 100 || !mime.contains('/') {
            return Err(ApiError::bad("a type such as image/png"));
        }
        {
            let mut u = self.uploads.lock().unwrap();
            let old: Vec<Id> =
                u.open.iter().filter(|(_, x)| x.began.elapsed() > UPLOAD_LIFE).map(|(k, _)| k.clone()).collect();
            for id in old {
                u.open.remove(&id);
                let _ = std::fs::remove_dir_all(self.attachments_dir().join(&id));
            }
            if u.open.len() >= UPLOADS_AT_ONCE {
                return Err(ApiError::conflict("too many uploads at once"));
            }
        }
        self.make_room(p.size).await?;
        let id = new_id("a");
        let name = plain_name(&p.name);
        let dir = self.attachments_dir().join(&id);
        std::fs::create_dir_all(&dir).map_err(internal)?;
        let file = std::fs::File::create(dir.join(&name)).map_err(internal)?;
        let rec = AttachmentRec {
            attachment: Attachment { id: id.clone(), name: name.clone(), kind: kind_for(&mime), mime, size: p.size },
            file: name,
            at: now_ms(),
        };
        self.uploads
            .lock()
            .unwrap()
            .open
            .insert(id.clone(), Upload { rec, received: 0, next_seq: 0, file, began: Instant::now() });
        Ok(AttachmentIdReply { id })
    }

    pub(crate) fn attachment_chunk(&self, p: AttachmentChunkParams) -> ApiResult<()> {
        let data = b64_decode(&p.data).ok_or_else(|| ApiError::bad("data is not base64"))?;
        if data.len() > ATTACHMENT_CHUNK {
            return Err(ApiError::bad("a chunk is at most 256 KB"));
        }
        let mut u = self.uploads.lock().unwrap();
        let up = u.open.get_mut(&p.id).ok_or_else(|| ApiError::not_found("no such upload"))?;
        if p.seq != up.next_seq {
            return Err(ApiError::conflict(format!("chunk {} is next", up.next_seq)));
        }
        if up.received + data.len() as u64 > up.rec.attachment.size {
            return Err(ApiError::bad("more than the size given"));
        }
        up.file.write_all(&data).map_err(internal)?;
        up.received += data.len() as u64;
        up.next_seq += 1;
        Ok(())
    }

    pub(crate) fn attachment_end(&self, p: AttachmentEndParams) -> ApiResult<AttachmentReply> {
        let mut u = self.uploads.lock().unwrap();
        let up = u.open.get(&p.id).ok_or_else(|| ApiError::not_found("no such upload"))?;
        if up.received != up.rec.attachment.size {
            return Err(ApiError::bad(format!("{} of {} bytes came", up.received, up.rec.attachment.size)));
        }
        let up = u.open.remove(&p.id).expect("upload");
        up.file.sync_all().map_err(internal)?;
        self.store.put_attachment(&up.rec);
        Ok(AttachmentReply { attachment: up.rec.attachment })
    }

    pub(crate) async fn attachment_from_path(&self, p: AttachmentFromPathParams) -> ApiResult<AttachmentReply> {
        let src = PathBuf::from(&p.path);
        if !src.is_absolute() {
            return Err(ApiError::bad("the path must be absolute"));
        }
        let meta = std::fs::metadata(&src).map_err(|e| ApiError::not_found(format!("{}: {e}", p.path)))?;
        if !meta.is_file() {
            return Err(ApiError::bad("not a file"));
        }
        if meta.len() > ATTACHMENT_BYTES {
            return Err(ApiError::bad("an attachment is at most 20 MB"));
        }
        self.make_room(meta.len()).await?;
        let name = plain_name(&src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        let mime = mime_for(&name).to_string();
        let id = new_id("a");
        let dir = self.attachments_dir().join(&id);
        let copy = {
            let (dir, name, src) = (dir.clone(), name.clone(), src.clone());
            tokio::task::spawn_blocking(move || -> std::io::Result<u64> {
                std::fs::create_dir_all(&dir)?;
                std::fs::copy(&src, dir.join(&name))
            })
            .await
            .map_err(internal)?
        };
        let size = match copy {
            Ok(n) if n <= ATTACHMENT_BYTES => n,
            Ok(_) => {
                let _ = std::fs::remove_dir_all(&dir);
                return Err(ApiError::bad("an attachment is at most 20 MB"));
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(&dir);
                return Err(ApiError::not_found(format!("{}: {e}", p.path)));
            }
        };
        let rec = AttachmentRec {
            attachment: Attachment { id, name: name.clone(), kind: kind_for(&mime), mime, size },
            file: name,
            at: now_ms(),
        };
        self.store.put_attachment(&rec);
        Ok(AttachmentReply { attachment: rec.attachment })
    }

    pub(crate) async fn attachment_read(&self, p: AttachmentReadParams) -> ApiResult<AttachmentReadReply> {
        if p.limit == 0 || p.limit > ATTACHMENT_CHUNK as u64 {
            return Err(ApiError::bad("limit is 1 to 256 KB"));
        }
        let rec = self
            .store
            .attachment(&p.id)
            .await
            .map_err(internal)?
            .ok_or_else(|| ApiError::not_found("no such attachment"))?;
        let path = self.attachments_dir().join(&rec.attachment.id).join(&rec.file);
        let (data, total) = tokio::task::spawn_blocking(move || -> std::io::Result<(Vec<u8>, u64)> {
            use std::io::{Read, Seek, SeekFrom};
            let mut f = std::fs::File::open(&path)?;
            let total = f.metadata()?.len();
            f.seek(SeekFrom::Start(p.from.min(total)))?;
            let mut buf = Vec::new();
            f.take(p.limit).read_to_end(&mut buf)?;
            Ok((buf, total))
        })
        .await
        .map_err(internal)?
        .map_err(|e| ApiError::not_found(e.to_string()))?;
        Ok(AttachmentReadReply { data: b64_encode(&data), total })
    }

    /// The attachments a message names, finished and kept, at most ten.
    pub(crate) async fn resolve_attachments(&self, ids: Option<&Vec<Id>>) -> ApiResult<Vec<Attachment>> {
        let Some(ids) = ids.filter(|v| !v.is_empty()) else { return Ok(vec![]) };
        if ids.len() > ATTACHMENTS_PER_MESSAGE {
            return Err(ApiError::bad("at most ten attachments a message"));
        }
        let mut out = Vec::new();
        for id in ids {
            let rec = self
                .store
                .attachment(id)
                .await
                .map_err(internal)?
                .ok_or_else(|| ApiError::not_found(format!("no attachment {id}")))?;
            if !out.iter().any(|a: &Attachment| a.id == rec.attachment.id) {
                out.push(rec.attachment);
            }
        }
        Ok(out)
    }
}

/// The folders attachments are in, for an agent that must be let read them.
pub fn folders(list: &[(Attachment, PathBuf)]) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = list.iter().filter_map(|(_, p)| p.parent().map(Path::to_path_buf)).collect();
    v.dedup();
    v
}

fn internal(e: impl std::fmt::Display) -> ApiError {
    ApiError::new(ErrorCode::Internal, e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_kinds() {
        assert_eq!(plain_name("../../etc/passwd"), "passwd");
        assert_eq!(plain_name("C:\\Users\\dev\\a?b.png"), "a_b.png");
        assert_eq!(plain_name(".."), "attachment");
        assert_eq!(kind_for("image/png"), AttachmentKind::Image);
        assert_eq!(kind_for("image/svg+xml"), AttachmentKind::File);
        assert_eq!(mime_for("Shot.JPG"), "image/jpeg");
    }
}
