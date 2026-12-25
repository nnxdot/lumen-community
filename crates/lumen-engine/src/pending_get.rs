//! NOTIFY.md, "Answering from a notice": `pending.get {id}` gives a request or a question that waits, exactly as
//! `thread.open` gives it (so an Allow can carry it as `seen`, REMOTE.md "Once only"), without opening its thread:
//! no subscription, nothing marked read. A notice's keys use it: a question's choices before the notice is shown, and
//! the request an Allow answers, read again just before it is sent. A set's other computer passes it on to the
//! computer the thread is on, by the pending's id, as it does `pending.answer`.

use lumen_proto::*;
use serde_json::{Value, json};

use crate::engine::{ApiError, ApiResult, Engine};

impl Engine {
    pub(crate) fn pending_get(&self, p: IdParams) -> ApiResult<Value> {
        let st = self.lock();
        let gone = || ApiError::not_found("that request or question no longer waits");
        let tid = st.pending_index.get(&p.id).ok_or_else(gone)?;
        let pending = st
            .threads
            .get(tid)
            .and_then(|t| crate::needs::waiting(t).into_iter().find(|x| x.id() == Some(p.id.as_str())))
            .or_else(|| crate::addons::logic::command::asks_in(&st, tid).into_iter().find(|x| x.id() == Some(p.id.as_str())))
            .ok_or_else(gone)?;
        // A secret's request is answered in the app only.
        if !matches!(pending, Pending::Request(_) | Pending::Question(_)) {
            return Err(gone());
        }
        Ok(json!({ "pending": pending }))
    }
}
