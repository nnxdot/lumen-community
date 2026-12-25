//! Round 15, lane github (docs/GITHUB.md, "Signing in"): Lumen signs in to GitHub itself, with Lumen's own registered
//! OAuth app and GitHub's device flow (the requests are `lumen_relay_link::account::device`, shared with the relay's
//! account sign-in). No client secret exists here or is needed.
//!
//! - **The token** is kept in the system's keystore under `Lumen Community GitHub` (`tools::keystore`: a Mac's Keychain,
//!   Windows' Credential Manager, the Secret Service on Linux). On a computer with no keystore (a server nobody is at)
//!   it is kept in the engine's own folder, in a file readable by this user only (`github-token.json`), as the agents'
//!   own secrets are (`agent_env.rs`). Never in a log, a reply, an event, the database or a project's folder.
//! - **What a device sees**: the code and GitHub's own page while it waits, then the account's login (kept beside it
//!   in `github.json`, which holds no secret) and that the sign-in is Lumen's own (`GhStatus.via`).
//! - **gh** gets the token through `GH_TOKEN` in the environment of each gh process Lumen's own features start, and
//!   nowhere else; gh's own sign-in (`hosts.yml`, its keyring) is never written.
//! - **git push** from Lumen's own actions (a thread's Push, a pull request's branch, a bot's push to `origin`) gets
//!   it as one `http.<github>/.extraheader` given through `GIT_CONFIG_*` in that one process's environment, with that
//!   host's credential helpers set aside for it: no global git setting, no credential written. An agent's own git and
//!   gh are not changed.
//! - **Signing out** deletes it here. GitHub's API takes a token back only with the app's client secret, which Lumen
//!   doesn't have, so the token is not revoked on GitHub: GitHub's settings page for applications does that.
//!
//! Tests point the flow at a local stand-in (`Config::github_standin`, `LUMEN_GITHUB_STANDIN`, plain http on loopback
//! only); nothing here reaches GitHub in a test.

use std::{
    ffi::OsString,
    path::Path,
    sync::Mutex,
    time::Duration,
};

use lumen_relay_link::account::{Endpoint, device};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::tools::keystore;

/// The current Lumen's GitHub OAuth app, with Enable Device Flow ticked (`deploy/relay/DEPLOY.md`, section 0). A
/// client id is public.
pub const CLIENT_ID: &str = "Ov23liOmsFlp121BaPjK";
/// What Lumen's GitHub features need, and nothing more (docs/GITHUB.md, "Scopes"):
/// - `repo`: pull requests, issues, comments, reviews, merging, checks, and pushing, on private repositories too;
/// - `read:org`: gh's reads of a repository that belongs to an organisation (its members and teams in a pull request's
///   reviewers), which gh asks of every sign-in;
/// - `gist`: a thread shared as a gist (THREAD-31);
/// - `workflow`: pushing a branch whose commits change `.github/workflows/`, which GitHub refuses without it.
pub const SCOPES: &str = "repo read:org gist workflow";
/// GitHub's device page, the one a device is ever sent to.
pub const DEVICE_PAGE: &str = "https://github.com/login/device";
/// The keystore's service name and account for the token.
pub const KEYSTORE: &str = "Lumen Community GitHub";
const ACCOUNT: &str = "github.com";

/// The keystore's account: `github.com`; under a test's keystore stand-in (held in memory and shared by every engine
/// of the test's process) one of each engine's own folder.
fn account(home: &Path) -> String {
    if std::env::var("LUMEN_KEYSTORE_STANDIN").is_ok_and(|v| v == "memory") {
        format!("{ACCOUNT}\n{}", home.display())
    } else {
        ACCOUNT.to_string()
    }
}
/// Where the token is kept on a computer with no keystore: the engine's own folder, this user only.
pub const TOKEN_FILE: &str = "github-token.json";
/// The account's login and scopes: no secret.
pub const INFO_FILE: &str = "github.json";
/// Polls that got no usable answer in a row before the sign-in stops as "GitHub couldn't be reached".
pub const NET_TRIES: u32 = 3;
const API_TIME: Duration = Duration::from_secs(15);

/// Where GitHub is: its own addresses, or a test's stand-in on loopback for all three (web, API, git).
#[derive(Clone)]
pub(crate) struct At {
    pub web: Endpoint,
    pub api: Endpoint,
    /// The address git's settings name it by, ending in `/`.
    pub git: String,
}

impl At {
    fn github() -> At {
        At {
            web: Endpoint::parse("https://github.com").expect("an address"),
            api: Endpoint::parse("https://api.github.com").expect("an address"),
            git: "https://github.com/".into(),
        }
    }

    /// A stand-in: `http://127.0.0.1:<port>` (or `localhost`, `[::1]`) only.
    pub(crate) fn standin(url: &str) -> Result<At, String> {
        let e = Endpoint::parse(url)?;
        let local = matches!(e.host(), "127.0.0.1" | "localhost" | "::1");
        if !e.is_plain() || !local {
            return Err(format!("{url}: GitHub's stand-in is taken only at http:// on this computer"));
        }
        Ok(At { web: e.clone(), api: e.clone(), git: format!("{}/", e.base()) })
    }
}

/// What the engine keeps of its own sign-in while it runs (read from the store once).
#[derive(Default)]
pub(crate) struct OwnRt {
    standin: Option<At>,
    /// `None`: not read yet.
    kept: Mutex<Option<Option<Own>>>,
}

/// Lumen's own sign-in here.
#[derive(Clone)]
pub(crate) struct Own {
    pub token: String,
    pub login: Option<String>,
}

impl std::fmt::Debug for Own {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Own {{ login: {:?} }}", self.login)
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Info {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    login: Option<String>,
    #[serde(default)]
    scope: String,
    #[serde(default)]
    at: i64,
}

impl OwnRt {
    pub(crate) fn new(standin: Option<String>) -> OwnRt {
        let standin = standin.and_then(|s| match At::standin(&s) {
            Ok(a) => Some(a),
            Err(e) => {
                eprintln!("lumen-engine: LUMEN_GITHUB_STANDIN is not used: {e}");
                None
            }
        });
        OwnRt { standin, kept: Mutex::new(None) }
    }

    pub(crate) fn is_standin(&self) -> bool {
        self.standin.is_some()
    }

    pub(crate) fn at(&self) -> At {
        self.standin.clone().unwrap_or_else(At::github)
    }

    /// Lumen's own sign-in, read from the store the first time (blocking work off the runtime's threads).
    pub(crate) async fn get(&self, home: &Path) -> Option<Own> {
        if let Some(k) = self.kept.lock().unwrap().clone() {
            return k;
        }
        let h = home.to_path_buf();
        let read = tokio::task::spawn_blocking(move || read(&h)).await.ok().flatten();
        let mut g = self.kept.lock().unwrap();
        g.get_or_insert(read).clone()
    }

    /// Keeps a new token, and the account's login beside it.
    pub(crate) async fn keep(&self, home: &Path, token: String, login: Option<String>, scope: String) -> Result<(), String> {
        let h = home.to_path_buf();
        let t = token.clone();
        let info = Info { login: login.clone(), scope, at: crate::util::now_ms() };
        tokio::task::spawn_blocking(move || write(&h, &t, &info)).await.map_err(|e| e.to_string())??;
        *self.kept.lock().unwrap() = Some(Some(Own { token, login }));
        Ok(())
    }

    /// Deletes it: the keystore's item, the engine's own file, the login.
    pub(crate) async fn forget(&self, home: &Path) {
        let h = home.to_path_buf();
        let _ = tokio::task::spawn_blocking(move || erase(&h)).await;
        *self.kept.lock().unwrap() = Some(None);
    }
}

fn private_write(home: &Path, name: &str, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::create_dir_all(home)?;
    let tmp = home.join(format!("{name}.new"));
    crate::util::create_private(&tmp)?.write_all(text.as_bytes())?;
    std::fs::rename(&tmp, home.join(name)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

#[derive(Serialize, Deserialize)]
struct TokenFile {
    token: String,
}

fn read(home: &Path) -> Option<Own> {
    let token = if keystore::available()
        && let Some(t) = keystore::get_in(KEYSTORE, &account(home))
    {
        Some(t)
    } else {
        std::fs::read_to_string(home.join(TOKEN_FILE))
            .ok()
            .and_then(|t| serde_json::from_str::<TokenFile>(&t).ok())
            .map(|f| f.token)
    }?;
    if token.is_empty() {
        return None;
    }
    let info: Info =
        std::fs::read_to_string(home.join(INFO_FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    Some(Own { token, login: info.login })
}

fn write(home: &Path, token: &str, info: &Info) -> Result<(), String> {
    if keystore::available() {
        keystore::put_in(KEYSTORE, &account(home), token)?;
        let _ = std::fs::remove_file(home.join(TOKEN_FILE));
    } else {
        let f = TokenFile { token: token.to_string() };
        private_write(home, TOKEN_FILE, &serde_json::to_string(&f).expect("serializes"))
            .map_err(|e| format!("the engine's own store refused it: {e}"))?;
    }
    private_write(home, INFO_FILE, &serde_json::to_string(info).expect("serializes")).map_err(|e| e.to_string())
}

fn erase(home: &Path) {
    if keystore::available() {
        keystore::delete_in(KEYSTORE, &account(home));
    }
    for f in [TOKEN_FILE, INFO_FILE] {
        let _ = std::fs::remove_file(home.join(f));
    }
}

/// The account's login, from `GET /user` with the new token.
pub(crate) async fn login_of(at: &At, token: &str) -> Option<String> {
    let auth = format!("Bearer {token}");
    let headers = [("Authorization", auth.as_str()), ("X-GitHub-Api-Version", "2022-11-28")];
    let a = at.api.request("GET", "/user", &headers, None, API_TIME).await.ok()?;
    if a.status != 200 {
        return None;
    }
    let v: Value = serde_json::from_slice(&a.body).ok()?;
    v["login"]
        .as_str()
        .filter(|l| !l.is_empty() && l.len() <= 39 && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .map(str::to_string)
}

pub(crate) use device::{Fail, Poll, poll, slower, start};

/// The environment a gh process of Lumen's own gets: the token, where Lumen holds one.
pub(crate) fn gh_env(own: Option<&Own>) -> Vec<(&'static str, String)> {
    let mut env = vec![("GH_NO_UPDATE_NOTIFIER", "1".to_string())];
    if let Some(o) = own {
        env.push(("GH_TOKEN", o.token.clone()));
    }
    env
}

/// The environment a `git push` of Lumen's own gets: the token as one header for GitHub's address, and that address's
/// credential helpers set aside, through `GIT_CONFIG_*` (git 2.31 and later), so nothing is written anywhere and
/// nothing shows in the process's arguments. Any settings already given that way are kept ahead of these.
pub(crate) fn git_env(at: &At, own: Option<&Own>) -> Vec<(String, OsString)> {
    let Some(o) = own else { return vec![] };
    let n: usize = std::env::var("GIT_CONFIG_COUNT").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let basic = crate::util::b64_encode(format!("x-access-token:{}", o.token).as_bytes());
    let pairs = [
        (format!("credential.{}.helper", at.git.trim_end_matches('/')), String::new()),
        (format!("http.{}.extraheader", at.git), format!("Authorization: Basic {basic}")),
    ];
    let mut env = vec![("GIT_CONFIG_COUNT".to_string(), OsString::from((n + pairs.len()).to_string()))];
    for (i, (k, v)) in pairs.into_iter().enumerate() {
        env.push((format!("GIT_CONFIG_KEY_{}", n + i), k.into()));
        env.push((format!("GIT_CONFIG_VALUE_{}", n + i), v.into()));
    }
    env
}

/// Whether gh's words say GitHub no longer takes the token it was given.
pub(crate) fn token_refused(said: &str) -> bool {
    let s = said.to_ascii_lowercase();
    s.contains("bad credentials") || s.contains("http 401") || s.contains("401 unauthorized")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_standin_only_on_this_computer() {
        assert!(At::standin("http://127.0.0.1:4100").is_ok());
        assert!(At::standin("https://127.0.0.1:4100").is_err());
        assert!(At::standin("http://github.example:80").is_err());
        assert_eq!(At::standin("http://127.0.0.1:4100").unwrap().git, "http://127.0.0.1:4100/");
    }

    #[test]
    fn git_gets_the_token_as_one_header_for_github_alone() {
        let at = At::github();
        assert!(git_env(&at, None).is_empty());
        let own = Own { token: "gho_abc".into(), login: None };
        let env: std::collections::HashMap<String, String> =
            git_env(&at, Some(&own)).into_iter().map(|(k, v)| (k, v.into_string().unwrap())).collect();
        let base = std::env::var("GIT_CONFIG_COUNT").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
        assert_eq!(env["GIT_CONFIG_COUNT"], (base + 2).to_string());
        assert_eq!(env[&format!("GIT_CONFIG_KEY_{base}")], "credential.https://github.com.helper");
        assert_eq!(env[&format!("GIT_CONFIG_VALUE_{base}")], "");
        assert_eq!(env[&format!("GIT_CONFIG_KEY_{}", base + 1)], "http.https://github.com/.extraheader");
        let b = crate::util::b64_encode(b"x-access-token:gho_abc");
        assert_eq!(env[&format!("GIT_CONFIG_VALUE_{}", base + 1)], format!("Authorization: Basic {b}"));
        assert!(!format!("{own:?}").contains("gho_"));
    }

    #[test]
    fn gh_gets_the_token_only_where_lumen_holds_one() {
        assert!(gh_env(None).iter().all(|(k, _)| *k != "GH_TOKEN"));
        let own = Own { token: "gho_abc".into(), login: Some("sam".into()) };
        assert!(gh_env(Some(&own)).contains(&("GH_TOKEN", "gho_abc".to_string())));
        assert!(token_refused("HTTP 401: Bad credentials (https://api.github.com/graphql)"));
        assert!(!token_refused("HTTP 404: Not Found"));
    }
}
