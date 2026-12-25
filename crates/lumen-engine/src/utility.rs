//! Optional per-agent utility model for thread names and commit drafts.
//! Local requests go to loopback only, never through a proxy or a cloud fallback.
use crate::engine::{ApiError, ApiResult, Engine};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

pub const LOCAL: &str = "@local:";
pub fn valid(model: &str) -> bool {
    !model.is_empty()
        && model.len() <= 160
        && !model.starts_with('-')
        && model.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_:./+".contains(&c))
}
fn unavailable() -> ApiError {
    ApiError::conflict(
        "Local utility model unavailable. Check that Ollama is running and the model is installed locally.",
    )
}
async fn post(path: &str, body: Value) -> Option<Value> {
    let mut conn = TcpStream::connect(("127.0.0.1", 11434)).await.ok()?;
    let bytes = serde_json::to_vec(&body).ok()?;
    let head = format!(
        "POST /api/{path} HTTP/1.0\r\nHost: 127.0.0.1:11434\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        bytes.len()
    );
    conn.write_all(head.as_bytes()).await.ok()?;
    conn.write_all(&bytes).await.ok()?;
    let mut reply = vec![];
    conn.take(2 * 1024 * 1024).read_to_end(&mut reply).await.ok()?;
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut res = httparse::Response::new(&mut headers);
    let httparse::Status::Complete(offset) = res.parse(&reply).ok()? else { return None };
    if res.code != Some(200) {
        return None;
    }
    serde_json::from_slice(&reply[offset..]).ok()
}
fn local(info: &Value) -> bool {
    info["details"]["format"].as_str().is_some_and(|s| !s.is_empty())
        && !info["remote_host"].is_string()
        && !info["remote_model"].is_string()
        && !info["capabilities"].as_array().is_some_and(|c| c.iter().any(|v| v == "cloud"))
}
pub async fn generate(model: &str, prompt: &str) -> ApiResult<String> {
    if !valid(model) || model.to_ascii_lowercase().contains("cloud") {
        return Err(unavailable());
    }
    tokio::time::timeout(Duration::from_secs(75), async {
        let info = post("show", json!({"model":model})).await?;
        if !local(&info) {
            return None;
        }
        let r = post(
            "generate",
            json!({"model":model,"prompt":prompt,"stream":false,"think":false,"options":{"num_predict":256}}),
        )
        .await?;
        let result = r["response"].as_str()?.trim();
        (!result.is_empty()).then(|| result.to_owned())
    })
    .await
    .ok()
    .flatten()
    .ok_or_else(unavailable)
}
pub async fn commit(engine: &Engine, agent: &str, prompt: &str) -> ApiResult<String> {
    let choice = engine.lock().settings.utility_models.get(agent).cloned();
    if let Some(name) = choice.as_deref().and_then(|s| s.strip_prefix(LOCAL)) {
        return generate(name, prompt).await;
    }
    crate::probe::side_answer(engine, agent, prompt, choice.as_deref()).await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_only() {
        assert!(valid("qwen3:0.6b") && !valid("-x") && !valid("abc\n"));
        let mut v = json!({"details":{"format":"gguf"}});
        assert!(local(&v));
        v["remote_host"] = json!("example.org");
        assert!(!local(&v) && !local(&json!({})));
    }
}
