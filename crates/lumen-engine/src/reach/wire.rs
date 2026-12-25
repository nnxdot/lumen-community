//! The one way this module calls another computer's engine: a request over the set's signed link (`set::link::call`),
//! end to end between the two engines' keys, whatever carries it (the same network, Tailscale, the relay). Another lane
//! that needs to call a method on another computer can use [`call_computer`] alone; nothing here is about reaching.

use std::sync::Arc;

use lumen_proto::*;
use serde_json::{Value, json};

use super::{Target, unreachable};
use crate::{engine::{ApiResult, Engine}, tools::Fail};

/// A method on another computer of the set (`member`: its member id), and its answer. A computer that can't be reached
/// now answers at once in words (`unavailable`); nothing is kept to send later.
pub(crate) async fn call_computer(engine: &Arc<Engine>, member: &str, method: &str, params: Value) -> ApiResult<Value> {
    crate::set::link::call(engine, member, method, params).await
}

/// `reach.call` on the target computer, its answer read.
pub(crate) async fn reach_call(
    engine: &Arc<Engine>,
    t: &Target,
    op: ReachOp,
    from: ReachFrom,
    args: Value,
) -> Result<ReachCallReply, Fail> {
    let p = ReachCallParams { op, from, args };
    let v = call_computer(engine, &t.member, REACH_CALL, json!(p)).await.map_err(|e| match e.code {
        ErrorCode::Unavailable | ErrorCode::NotFound => unreachable(&e.message),
        _ => Fail::Failed(format!("{} answered: {}", t.name, e.message)),
    })?;
    serde_json::from_value(v).map_err(|_| Fail::Failed(format!("{} answered in a way this Lumen can't read; it may need an update.", t.name)))
}
