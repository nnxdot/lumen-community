//! Links into Lumen Next (docs/LINKS.md, PLATFORM-05): `lumen-next://thread/<id>`, `lumen-next://inbox`,
//! `lumen-next://new`, `lumen-next://pair?…`, and a pairing code read by the system's camera as
//! `https://lumen.nnx.fyi/next/pair?…`. The same places are read under `lumen://`.
//!
//! - **A link never does anything by itself.** It opens a place and waits for the person: a thread, the Inbox, New
//!   thread, or the pairing screen with the link filled in and a key to press. The old Lumen's action links
//!   (`approve-latest`, `deny-latest`, `stop-all`, `ask`, `status`) open the Inbox and nothing more.
//! - **Every part of a link is untrusted.** Anything that is not exactly one of the shapes below is dropped, with a
//!   line in the log that names no part of it: at most 2,048 characters of printable ASCII, a known place, ids of
//!   1 to 64 characters of `A–Z a–z 0–9 _ -`, and a pairing link that `PairLink::parse` reads (written out again in its
//!   own form, so the page never sees the link as it came).
//! - **Where they come from.** Android: the activity's intent (`MainActivity.kt`, `nativeLink`). A Mac: the system's
//!   open-URL event (`RunEvent::Opened`; the scheme is in `Info.plist`). Windows: the program's arguments, at start or
//!   from a second launch (single-instance); the scheme is written under the user's own classes at each start
//!   (`register`). Linux has no app.

use std::sync::Mutex;

use lumen_proto::link::PairLink;
use serde_json::{Value, json};

use crate::log::log;

/// The scheme this app registers. `lumen://` is the current Lumen's on the same computer (its sign-ins come back
/// through it), so Lumen Next reads it but does not take it.
#[cfg_attr(not(windows), allow(dead_code))]
pub const SCHEME: &str = "lumen-next";
/// The schemes read.
const SCHEMES: [&str; 2] = ["lumen-next", "lumen"];
/// The web address a pairing code read by the system's camera opens (an App Link once the site vouches for it).
pub const WEB_PAIR: &str = "https://lumen.nnx.fyi/next/pair";
/// The longest link read.
pub const MOST: usize = 2048;

/// Where a link opens. Nothing more: what happens there is the person's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Thread(String),
    Bot(String),
    Inbox,
    /// New thread, in a project when one is named.
    New(Option<String>),
    /// The pairing screen, with this link (in its own form) filled in.
    Pair(String),
    /// Opaque base64url draft. The composer validates its schema before opening it.
    Prompt(String),
}

impl Place {
    /// The place for the UI (`shell_take_open`), as `{"place": …}` and its part.
    pub fn to_json(&self) -> Value {
        match self {
            Place::Bot(id) => json!({ "place": "bot", "bot": id }),
            Place::Thread(id) => json!({ "place": "thread", "thread": id }),
            Place::Inbox => json!({ "place": "inbox" }),
            Place::New(p) => match p {
                Some(p) => json!({ "place": "new", "project": p }),
                None => json!({ "place": "new" }),
            },
            Place::Prompt(link) => json!({ "place": "prompt", "link": link }),
            Place::Pair(link) => json!({ "place": "pair", "link": link }),
        }
    }

    /// A word for the log: never a part of the link.
    pub fn word(&self) -> &'static str {
        match self {
            Place::Bot(_) => "a bot chat",
            Place::Thread(_) => "a thread",
            Place::Inbox => "the Inbox",
            Place::New(_) => "New thread",
            Place::Prompt(_) => "a prompt draft",
            Place::Pair(_) => "pairing",
        }
    }
}

/// An id as the engine makes them: 1 to 64 characters of `A–Z a–z 0–9 _ -`.
pub fn id_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Reads a link. `None` for anything that is not exactly a place of Lumen Next's.
pub fn read(text: &str) -> Option<Place> {
    let t = text.trim();
    if t.is_empty() || t.len() > MOST || !t.bytes().all(|b| (0x21..=0x7e).contains(&b)) {
        return None;
    }
    // The system's camera: the site's pairing address, https only, the exact host and path.
    if let Some(rest) = t.strip_prefix(WEB_PAIR) {
        let q = rest.strip_prefix('?').or_else(|| rest.strip_prefix("/?"))?;
        return pair(q);
    }
    let (scheme, rest) = t.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if !SCHEMES.contains(&scheme.as_str()) {
        return None;
    }
    // No fragment, no user, no port: a place, an optional path part and an optional query.
    if rest.contains('#') || rest.contains('@') || rest.contains('\\') {
        return None;
    }
    let (path, query) = match rest.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (rest, None),
    };
    let path = path.strip_suffix('/').unwrap_or(path);
    let mut parts = path.split('/');
    let place = parts.next()?.to_ascii_lowercase();
    let second = parts.next();
    if parts.next().is_some() {
        return None;
    }
    match (place.as_str(), second) {
        ("bot", Some(id)) if id_ok(id) && query.is_none() => Some(Place::Bot(id.to_string())),
        ("thread", Some(id)) if id_ok(id) && query.is_none() => Some(Place::Thread(id.to_string())),
        ("inbox", None) if query.is_none() => Some(Place::Inbox),
        // The old Lumen's links that acted by themselves: here they open the Inbox and wait for the person.
        ("approve-latest" | "deny-latest" | "stop-all" | "status" | "ask", None) if query.is_none() => Some(Place::Inbox),
        ("new", None) => {
            let project = match query {
                None => None,
                Some(q) => {
                    let mut project = None;
                    for part in q.split('&').filter(|p| !p.is_empty()) {
                        let (k, v) = part.split_once('=')?;
                        // Only `project`, once, with an id; anything else and the link is not read.
                        if k != "project" || project.is_some() || !id_ok(v) {
                            return None;
                        }
                        project = Some(v.to_string());
                    }
                    project
                }
            };
            Some(Place::New(project))
        }
        ("prompt", None) if scheme == SCHEME => {
            let data = query?.strip_prefix("d=")?;
            if data.is_empty() || !data.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')) {
                return None;
            }
            Some(Place::Prompt(format!("lumen-next://prompt?d={data}")))
        }
        ("pair", None) => pair(query?),
        _ => None,
    }
}

/// A pairing link's query, read by the pairing link's own reader and written out again in its form.
fn pair(query: &str) -> Option<Place> {
    let link = PairLink::parse(&format!("lumen-next://pair?{query}")).ok()?;
    Some(Place::Pair(link.to_link()))
}

/// The place a link asked for, until the UI takes it.
static WAITING: Mutex<Option<Place>> = Mutex::new(None);

/// A link arrived from the system: kept for the UI, which is told (`lumen://open`); the window comes to the front.
pub fn arrive(text: &str) {
    let Some(place) = read(text) else {
        log("a link that is not one of Lumen Next's places was dropped");
        return;
    };
    log(&format!("a link opens {}", place.word()));
    *WAITING.lock().unwrap_or_else(|p| p.into_inner()) = Some(place);
    crate::notices::open_for_link();
}

/// The place a link asked for, once.
pub fn take() -> Option<Place> {
    WAITING.lock().unwrap_or_else(|p| p.into_inner()).take()
}

#[cfg_attr(mobile, allow(dead_code))]
/// The links among a program's arguments (Windows passes the link as an argument, at start and to a second launch).
pub fn in_args(args: &[String]) -> Vec<String> {
    args.iter()
        .filter(|a| {
            let l = a.to_ascii_lowercase();
            SCHEMES.iter().any(|s| l.starts_with(&format!("{s}://"))) || a.starts_with(WEB_PAIR)
        })
        .take(1)
        .cloned()
        .collect()
}

/// Windows: the scheme under the user's own classes, pointing at this program, so a portable copy works too. Written
/// again at each start only when it names another program.
#[cfg(windows)]
pub fn register() {
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.display().to_string();
    let command = format!("\"{exe}\" \"%1\"");
    let r = (|| -> windows_registry::Result<bool> {
        let key = windows_registry::CURRENT_USER.create(format!("Software\\Classes\\{SCHEME}"))?;
        let open = key.create("shell\\open\\command")?;
        if open.get_string("").ok().as_deref() == Some(command.as_str()) {
            return Ok(false);
        }
        key.set_string("", "URL:Lumen Next")?;
        key.set_string("URL Protocol", "")?;
        open.set_string("", &command)?;
        Ok(true)
    })();
    match r {
        Ok(true) => log("the lumen-next:// links now open this copy of Lumen Next"),
        Ok(false) => {}
        Err(e) => log(&format!("the lumen-next:// links could not be set up: {e}")),
    }
}

#[cfg(target_os = "android")]
mod android {
    //! Called by `MainActivity.kt` with the link its intent carried.
    use jni::{
        JNIEnv,
        objects::{JObject, JString},
    };

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_MainActivity_nativeLink(
        mut env: JNIEnv,
        _this: JObject,
        link: JString,
    ) {
        let Ok(s) = env.get_string(&link) else { return };
        let s: String = s.into();
        // At most what a link may be, before anything else reads it.
        if s.len() > super::MOST * 3 {
            return;
        }
        std::thread::spawn(move || super::arrive(&s));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FP: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    const CODE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";

    #[test]
    fn the_places_read() {
        assert_eq!(read("lumen-next://bot/b-1"), Some(Place::Bot("b-1".into())));
        assert!(read("lumen-next://bot/b-1?approve=true").is_none());
        assert_eq!(read("lumen-next://thread/t-12_ab"), Some(Place::Thread("t-12_ab".into())));
        assert_eq!(read("lumen-next://thread/t-1/"), Some(Place::Thread("t-1".into())));
        assert_eq!(read("LUMEN-NEXT://inbox"), Some(Place::Inbox));
        assert_eq!(read("lumen://inbox"), Some(Place::Inbox));
        let draft = "lumen-next://prompt?d=eyJ0ZXh0IjoiaGkifQ";
        assert_eq!(read(draft), Some(Place::Prompt(draft.to_string())));
        assert_eq!(read(&format!("{draft}&send=true")), None);
        assert_eq!(read("lumen-next://prompt?d="), None);
        assert_eq!(read("lumen://prompt?d=x"), None);
        assert_eq!(read("lumen-next://new"), Some(Place::New(None)));
        assert_eq!(read("lumen-next://new?project=p-1"), Some(Place::New(Some("p-1".into()))));
        assert_eq!(read("  lumen-next://inbox\n"), Some(Place::Inbox));
    }

    #[test]
    fn the_old_action_links_open_the_inbox_and_nothing_more() {
        for l in ["lumen://approve-latest", "lumen://deny-latest", "lumen://stop-all", "lumen-next://stop-all", "lumen://status", "lumen://ask"] {
            assert_eq!(read(l), Some(Place::Inbox), "{l}");
        }
        // With anything after them they are not read at all.
        assert_eq!(read("lumen://approve-latest/t-1"), None);
        assert_eq!(read("lumen://approve-latest?thread=t-1"), None);
    }

    #[test]
    fn a_pairing_link_is_read_by_its_own_reader_and_written_in_its_own_form() {
        let want = format!("lumen-next://pair?v=1&a=192.168.1.20:47611&f={FP}&c={CODE}");
        assert_eq!(read(&want), Some(Place::Pair(want.clone())));
        // Percent-encoded, lower-case code, the old scheme, the camera's web address: the same link comes out.
        let enc = format!("lumen://pair?v=1&a=192.168.1.20%3A47611&f={FP}&c={}", CODE.to_lowercase());
        assert_eq!(read(&enc), Some(Place::Pair(want.clone())));
        let web = format!("https://lumen.nnx.fyi/next/pair?v=1&a=192.168.1.20:47611&f={FP}&c={CODE}");
        assert_eq!(read(&web), Some(Place::Pair(want.clone())));
        // Only https, only that host and path.
        assert_eq!(read(&web.replace("https://", "http://")), None);
        assert_eq!(read(&web.replace("lumen.nnx.fyi", "lumen.nnx.fyi.evil.example")), None);
        assert_eq!(read(&web.replace("/next/pair", "/pair")), None);
        // A broken one is not read at all.
        assert_eq!(read(&format!("lumen-next://pair?v=1&a=x&f={FP}&c={CODE}")), None);
        assert_eq!(read(&format!("lumen-next://pair?v=2&a=192.168.1.20:47611&f={FP}&c={CODE}")), None);
        assert_eq!(read("lumen-next://pair"), None);
    }

    #[test]
    fn hostile_links_are_dropped() {
        let long = format!("lumen-next://thread/{}", "a".repeat(65));
        let huge = format!("lumen-next://new?project={}", "a".repeat(MOST));
        for l in [
            "",
            "lumen-next://",
            "lumen-next://thread",
            "lumen-next://thread/",
            long.as_str(),
            huge.as_str(),
            "lumen-next://thread/t-1?allow=1",
            "lumen-next://thread/../../etc/passwd",
            "lumen-next://thread/t%2d1",
            "lumen-next://thread/t-1/allow",
            "lumen-next://thread/<script>",
            "lumen-next://thread/t 1",
            "lumen-next://thread/t-1#x",
            "lumen-next://user@inbox",
            "lumen-next://inbox:8080",
            "lumen-next://inbox?then=stop-all",
            "lumen-next://new?project=p-1&project=p-2",
            "lumen-next://new?project=../x",
            "lumen-next://new?text=rm%20-rf",
            "lumen-next://new?project",
            "lumen-next://settings",
            "lumen-next://approve?id=q-1",
            "lumen-next://answer/q-1/allow",
            "javascript://inbox",
            "file://inbox",
            "https://evil.example/next/pair?v=1",
            "lumen-next:inbox",
            "lumen-next:///inbox",
            "lumen-next://inbox\\..",
            "lumen-next://thread/t\u{0}1",
            "lumen-next://thread/té",
            "lumen-next://thread/t\u{202e}1",
        ] {
            assert_eq!(read(l), None, "{l:?}");
        }
    }

    #[test]
    fn a_link_is_found_among_a_programs_arguments() {
        let args: Vec<String> =
            ["C:\\Lumen\\lumen-next.exe", "--at-login", "lumen-next://inbox", "lumen-next://thread/x"].map(String::from).into();
        assert_eq!(in_args(&args), vec!["lumen-next://inbox".to_string()]);
        assert!(in_args(&["lumen-next.exe".to_string()]).is_empty());
    }

    #[test]
    fn the_ui_is_given_the_place_and_never_the_link_as_it_came() {
        assert_eq!(Place::Thread("t-1".into()).to_json(), json!({"place": "thread", "thread": "t-1"}));
        assert_eq!(Place::New(None).to_json(), json!({"place": "new"}));
        assert_eq!(Place::Inbox.word(), "the Inbox");
    }
}
