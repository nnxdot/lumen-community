//! Only a user attachment already supplied to this run's own thread. Never accept a path.
use super::{Caller, Fail, arg, bad, judge, tool};
use crate::engine::Engine;
use lumen_proto::{AttachmentKind, Entry};
use serde_json::{Value, json};

impl Engine {
    pub(super) async fn thread_image(&self, token: &str, c: &Caller, args: &Value) -> Result<Value, Fail> {
        let check = || {
            let st = self.lock();
            let current = self
                .thread_caller(&st, token)
                .filter(|live| live.run == c.run && live.run_tid == c.run_tid)
                .ok_or_else(|| Fail::Failed("The requesting run ended.".into()))?;
            judge(&current, tool("read_thread").expect("registered"))?;
            let t = super::local_thread(&st, &current.run_tid)?;
            if t.rec.shell.side_of.is_some()
                || !matches!(arg(args,"threadId").as_deref(),Some(id) if id=="self" || id==c.run_tid)
            {
                return Err(bad("own thread only"));
            }
            Ok(())
        };
        check()?;
        let eid = arg(args, "entryId").ok_or_else(|| bad("entryId"))?;
        let id = arg(args, "imageId").ok_or_else(|| bad("imageId"))?;
        let unavailable = || Fail::Failed("This image is unavailable. Ask the person to attach it again.".into());
        let Some(Entry::User(u)) = self.store.entry(&c.run_tid, &eid).await.map_err(|_| unavailable())? else {
            return Err(unavailable());
        };
        let image = u
            .attachments
            .into_iter()
            .flatten()
            .find(|a| a.kind == AttachmentKind::Image && a.id == id)
            .ok_or_else(unavailable)?;
        let record = self
            .store
            .attachment(&id)
            .await
            .map_err(|_| unavailable())?
            .filter(|r| r.attachment == image)
            .ok_or_else(unavailable)?;
        let base = self.home.join("attachments");
        let bytes = tokio::task::spawn_blocking(move || {
            use std::io::Read;
            let dir = base.join(&record.attachment.id);
            let path = dir.join(&record.file);
            if !base.symlink_metadata().ok()?.is_dir()
                || !dir.symlink_metadata().ok()?.is_dir()
                || !path.symlink_metadata().ok()?.is_file()
                || path.canonicalize().ok()?.parent()? != dir.canonicalize().ok()?
                || dir.canonicalize().ok()?.parent()? != base.canonicalize().ok()?
            {
                return None;
            }
            let mut data = Vec::new();
            std::fs::File::open(path).ok()?.take(lumen_proto::ATTACHMENT_BYTES + 1).read_to_end(&mut data).ok()?;
            (data.len() as u64 == record.attachment.size && record.attachment.size <= lumen_proto::ATTACHMENT_BYTES)
                .then_some(data)
        })
        .await
        .ok()
        .flatten()
        .ok_or_else(unavailable)?;
        check()?;
        Ok(
            json!({"content":[{"type":"image","mimeType":image.mime,"data":crate::util::b64_encode(&bytes)}],"isError":false}),
        )
    }
}
