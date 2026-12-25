//! Review: the files a thread's folder has changed against HEAD, their diffs in pages, Viewed
//! marks that clear when a file changes, and comments sent to the agent as one message.

use std::{fmt::Write as _, sync::Arc};

use lumen_proto::*;

use crate::{
    engine::{ApiError, ApiResult, Engine},
    git,
};

impl Engine {
    fn review_folder(&self, tid: &str) -> ApiResult<std::path::PathBuf> {
        let st = self.lock();
        if !st.threads.contains_key(tid) {
            return Err(ApiError::not_found("no such thread"));
        }
        Ok(self.thread_folder(&st, tid))
    }

    pub(crate) async fn review_get(&self, p: ReviewGetParams) -> ApiResult<Review> {
        let cwd = self.review_folder(&p.thread_id)?;
        let Some((base, mut files, truncated)) = git::review_files(&cwd).await else {
            return Ok(Review {
                thread_id: p.thread_id,
                base: String::new(),
                files: vec![],
                truncated: false,
                worked_ms: None,
            });
        };
        let marks = self.store.viewed(&p.thread_id).await.unwrap_or_default();
        for (path, mark) in marks {
            let Some(f) = files.iter_mut().find(|f| f.path == path) else {
                // No longer changed: the mark goes.
                self.store.set_viewed(&p.thread_id, &path, None);
                continue;
            };
            if git::fingerprint(&cwd, &path).await == mark {
                f.viewed = true;
            } else {
                self.store.set_viewed(&p.thread_id, &path, None);
            }
        }
        crate::review_git::staged_marks(&cwd, &mut files).await;
        let worked_ms = self.worked_ms(&p.thread_id).await;
        Ok(Review { thread_id: p.thread_id, base, files, truncated, worked_ms })
    }

    /// How long the thread's agents worked, summed over its replies (polish 27): one query on the thread's own
    /// entries when a review is opened, with no count kept up to date on each event.
    async fn worked_ms(&self, tid: &str) -> Option<i64> {
        let tid = tid.to_string();
        self.store
            .read(move |db| {
                db.prepare_cached("SELECT SUM(json_extract(json, '$.workedMs')) FROM entries WHERE thread_id=?1")?
                    .query_row([tid], |r| r.get::<_, Option<i64>>(0))
            })
            .await
            .ok()
            .flatten()
    }

    pub(crate) async fn review_lines(&self, p: ReviewLinesParams) -> ApiResult<ReviewLinesReply> {
        if p.limit > REVIEW_LINES_LIMIT {
            return Err(ApiError::bad("limit is at most 2,000"));
        }
        let cwd = self.review_folder(&p.thread_id)?;
        let (lines, total) = git::file_lines(&cwd, &p.path, p.from, p.limit)
            .await
            .ok_or_else(|| ApiError::not_found("the file has no changes"))?;
        let staged = crate::review_git::hunk_marks(&cwd, &p.path, &lines).await;
        Ok(ReviewLinesReply { lines, total, staged })
    }

    pub(crate) async fn review_viewed(&self, p: ReviewViewedParams) -> ApiResult<serde_json::Value> {
        let cwd = self.review_folder(&p.thread_id)?;
        let mark = if p.viewed { Some(git::fingerprint(&cwd, &p.path).await) } else { None };
        self.store.set_viewed(&p.thread_id, &p.path, mark);
        Ok(serde_json::json!({}))
    }

    pub(crate) fn review_send(self: &Arc<Self>, p: ReviewSendParams) -> ApiResult<serde_json::Value> {
        if p.comments.is_empty() && p.note.as_deref().is_none_or(|n| n.trim().is_empty()) {
            return Err(ApiError::bad("nothing to send"));
        }
        let text = review_message(&p.comments, p.note.as_deref());
        self.send_text(&p.thread_id, text)?;
        Ok(serde_json::json!({}))
    }
}

/// The message the agent gets for review comments: each comment with its file, line and side.
pub fn review_message(comments: &[ReviewComment], note: Option<&str>) -> String {
    let mut s = String::from("Review comments on your changes:\n");
    for c in comments {
        let side = if c.side == Side::Old { "old" } else { "new" };
        let _ = write!(s, "\n{}:{} ({side} side)\n", c.path, c.line);
        for l in c.text.lines() {
            let _ = writeln!(s, "> {l}");
        }
    }
    if let Some(n) = note.map(str::trim).filter(|n| !n.is_empty()) {
        let _ = write!(s, "\n{n}\n");
    }
    s.trim_end().to_string()
}
