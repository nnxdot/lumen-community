//! A stand-in for GitHub on loopback (round 15, lane github): the device code and token endpoints, answered in the
//! order a test gives, `/user`, and whatever else is asked (git's requests among them), every request kept. Never a
//! real token; nothing reaches GitHub.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Instant,
};

use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// A token the stand-in hands out; never a real one.
pub const TOKEN: &str = "gho_StandInTokenNotReal0123456789abcdef";
pub const CLIENT_ID: &str = "Ov23liOmsFlp121BaPjK";

pub fn keystore_in_memory() {
    // SAFETY: set once, before any engine of this process reads it; every test here sets the same value.
    unsafe { std::env::set_var("LUMEN_KEYSTORE_STANDIN", "memory") };
}

// ---------------------------------------------------------------------------------------------------------------
// A stand-in for GitHub

#[derive(Clone, Copy, Debug)]
pub enum Ans {
    Pending,
    SlowDown(Option<u64>),
    Denied,
    Expired,
    Disabled,
    Odd(&'static str),
    Token,
    /// The connection is closed with no answer: a network that broke.
    Close,
}

#[derive(Clone, Debug)]
pub struct Req {
    pub at: Instant,
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Req {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
    pub fn form(&self) -> Vec<(String, String)> {
        lumen_relay_link::account::http::unform(&self.body)
    }
}

#[derive(Clone)]
pub struct GitHub {
    pub url: String,
    /// The device code endpoint's answer: `None` a code, else this.
    start: Arc<Mutex<Option<Ans>>>,
    plan: Arc<Mutex<VecDeque<Ans>>>,
    seen: Arc<Mutex<Vec<Req>>>,
}

impl GitHub {
    pub async fn new() -> GitHub {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        let g = GitHub { url, start: Default::default(), plan: Default::default(), seen: Default::default() };
        let me = g.clone();
        tokio::spawn(async move {
            while let Ok((s, _)) = l.accept().await {
                let me = me.clone();
                tokio::spawn(async move { me.serve(s).await });
            }
        });
        g
    }

    pub fn play(&self, start: Option<Ans>, plan: &[Ans]) {
        *self.start.lock().unwrap() = start;
        *self.plan.lock().unwrap() = plan.iter().cloned().collect();
        self.seen.lock().unwrap().clear();
    }

    pub fn seen(&self) -> Vec<Req> {
        self.seen.lock().unwrap().clone()
    }

    pub fn polls(&self) -> Vec<Req> {
        self.seen().into_iter().filter(|r| r.path == "/login/oauth/access_token").collect()
    }

    async fn serve(&self, mut s: tokio::net::TcpStream) {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        let (head_end, len) = loop {
            let Ok(n) = s.read(&mut chunk).await else { return };
            if n == 0 {
                return;
            }
            buf.extend_from_slice(&chunk[..n]);
            if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&buf[..i]).to_string();
                let len = head
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                    })
                    .unwrap_or(0);
                break (i + 4, len);
            }
        };
        while buf.len() < head_end + len {
            let Ok(n) = s.read(&mut chunk).await else { return };
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
        let mut lines = head.lines();
        let first: Vec<&str> = lines.next().unwrap_or("").split(' ').collect();
        let headers = lines
            .filter_map(|l| l.split_once(':').map(|(k, v)| (k.trim().to_string(), v.trim().to_string())))
            .collect();
        let req = Req {
            at: Instant::now(),
            method: first.first().unwrap_or(&"").to_string(),
            path: first.get(1).unwrap_or(&"").split('?').next().unwrap_or("").to_string(),
            headers,
            body: String::from_utf8_lossy(&buf[head_end..]).to_string(),
        };
        self.seen.lock().unwrap().push(req.clone());
        let (status, body) = match (req.method.as_str(), req.path.as_str()) {
            ("POST", "/login/device/code") => match self.start.lock().unwrap().clone() {
                None => (
                    200,
                    serde_json::json!({"device_code": "dc-standin", "user_code": "AB12-CD34",
                    "verification_uri": "https://github.com/login/device", "expires_in": 900, "interval": 1}),
                ),
                Some(Ans::Close) => return,
                Some(Ans::Disabled) => (400, serde_json::json!({"error": "device_flow_disabled"})),
                Some(a) => panic!("not a start: {a:?}"),
            },
            ("POST", "/login/oauth/access_token") => {
                let a = self.plan.lock().unwrap().pop_front().unwrap_or(Ans::Pending);
                let e = |code: &str| serde_json::json!({"error": code, "error_description": code});
                match a {
                    Ans::Close => return,
                    Ans::Pending => (200, e("authorization_pending")),
                    Ans::SlowDown(i) => {
                        let mut v = e("slow_down");
                        if let Some(i) = i {
                            v["interval"] = i.into();
                        }
                        (200, v)
                    }
                    Ans::Denied => (200, e("access_denied")),
                    Ans::Expired => (200, e("expired_token")),
                    Ans::Disabled => (200, e("device_flow_disabled")),
                    Ans::Odd(c) => (200, e(c)),
                    Ans::Token => (
                        200,
                        serde_json::json!({"access_token": TOKEN, "token_type": "bearer",
                        "scope": "gist,read:org,repo,workflow"}),
                    ),
                }
            }
            ("GET", "/user") if req.header("authorization") == Some(&format!("Bearer {TOKEN}")) => {
                (200, serde_json::json!({"id": 1, "login": "sam"}))
            }
            ("GET", "/user") => (401, serde_json::json!({"message": "Bad credentials"})),
            _ => (404, serde_json::json!({"message": "Not Found"})),
        };
        let b = body.to_string();
        let a = format!(
            "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}",
            b.len()
        );
        let _ = s.write_all(a.as_bytes()).await;
        let _ = s.shutdown().await;
    }
}
