//! r16-answer: Lumen's tool calls a thread's agent has given up on. An agent's MCP client that stops waiting for a
//! call (its own time limit, its turn ended) says so with `notifications/cancelled`, or closes its connection: the
//! call is dropped then, so whatever it waited on (a question for the person) knows nobody listens any more, and her
//! answer goes to the agent as her next message instead of to a call nobody reads (`run.rs` `pending_answer_now`).

use std::{
    collections::HashMap,
    future::Future,
    sync::{Mutex, OnceLock},
};

use tokio::sync::oneshot;

/// The calls at work: (the run's token, the request's id as written) and what cancels each.
fn calls() -> &'static Mutex<HashMap<(String, String), oneshot::Sender<()>>> {
    static CALLS: OnceLock<Mutex<HashMap<(String, String), oneshot::Sender<()>>>> = OnceLock::new();
    CALLS.get_or_init(Default::default)
}

/// `fut`, unless the caller cancels request `id` first (`None` then).
pub(crate) async fn abortable<T>(token: &str, id: &serde_json::Value, fut: impl Future<Output = T>) -> Option<T> {
    let key = (token.to_string(), id.to_string());
    let (tx, rx) = oneshot::channel();
    calls().lock().unwrap_or_else(|p| p.into_inner()).insert(key.clone(), tx);
    let out = tokio::select! {
        out = fut => Some(out),
        _ = rx => None,
    };
    calls().lock().unwrap_or_else(|p| p.into_inner()).remove(&key);
    out
}

/// `notifications/cancelled` for request `id` of the run whose token it is.
pub(crate) fn cancel(token: &str, id: &serde_json::Value) {
    if let Some(tx) = calls().lock().unwrap_or_else(|p| p.into_inner()).remove(&(token.to_string(), id.to_string())) {
        let _ = tx.send(());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_cancelled_call_is_dropped() {
        let id = serde_json::json!(7);
        let (tx, rx) = oneshot::channel::<u8>();
        let call = tokio::spawn(async move { abortable("tok", &serde_json::json!(7), rx).await });
        tokio::task::yield_now().await;
        for _ in 0..50 {
            if calls().lock().unwrap().contains_key(&("tok".to_string(), id.to_string())) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        cancel("tok", &id);
        assert_eq!(call.await.unwrap(), None);
        // What it waited on knows nobody listens.
        assert!(tx.is_closed());
        // Another run's request of the same number is not touched.
        cancel("other", &id);
    }
}
