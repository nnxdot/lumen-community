//! Round 15, lane visuals (part 8; Sam: "yea" to HTML cards that run their own scripts): the origin a reply's HTML
//! card runs at, `lumen-card://localhost` (on Windows and Android `http://lumen-card.localhost`). Every address on it
//! is the one page `card-host.html`, with the card's own policy (`card-csp.txt`) as its header: scripts and styles of
//! its own, pictures and fonts as data, and no network at all. The app's page puts it in a frame sandboxed with scripts
//! alone and sends it the card; the card can't reach the app, its storage, Tauri's API, the engine or a file. Nothing
//! here reads a file or the network: the page is in the program.

use std::borrow::Cow;

use tauri::http::{Request, Response};

pub const SCHEME: &str = "lumen-card";
pub const PAGE: &str = include_str!("../../src/lib/markdown/card-host.html");
pub const POLICY: &str = include_str!("../../src/lib/markdown/card-csp.txt");
/// Round 19's join (ADDONS.md §1.1): an add-on's screen, at `/addon` on the same origin: a host page that writes the
/// add-on's page with nothing before it (so it is drawn in standards mode), under §1.1's exact policy.
pub const ADDON_PAGE: &str = include_str!("../../src/lib/addons/screens/addon-host.html");
pub const ADDON_POLICY: &str = include_str!("../../src/lib/addons/screens/addon-csp.txt");

/// An add-on's address: `/addon`, with or without a query.
fn is_addon(req: &Request<Vec<u8>>) -> bool {
    let p = req.uri().path();
    p == "/addon" || p == "/addon/"
}

/// The answer to any request on the card's origin.
pub fn answer(req: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let ok = req.method() == "GET";
    let (page, policy) = if is_addon(req) { (ADDON_PAGE, ADDON_POLICY) } else { (PAGE, POLICY) };
    Response::builder()
        .status(if ok { 200 } else { 405 })
        .header("Content-Type", "text/html; charset=utf-8")
        .header("Content-Security-Policy", policy.trim())
        .header("Cache-Control", "no-store")
        .header("X-Content-Type-Options", "nosniff")
        .header("Referrer-Policy", "no-referrer")
        .header("Cross-Origin-Opener-Policy", "same-origin")
        .body(Cow::Borrowed(if ok { page.as_bytes() } else { &b""[..] }))
        .expect("a fixed answer")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_address_is_the_one_page_under_the_cards_policy() {
        for uri in ["lumen-card://localhost/", "lumen-card://localhost/x/../../etc/passwd", "http://lumen-card.localhost/card?x=1", "lumen-card://localhost/addonx"] {
            let r = answer(&Request::builder().uri(uri).body(vec![]).unwrap());
            assert_eq!(r.status(), 200, "{uri}");
            assert_eq!(r.body().as_ref(), PAGE.as_bytes());
            let csp = r.headers()["content-security-policy"].to_str().unwrap();
            for must in ["default-src 'none'", "connect-src 'none'", "frame-src 'none'", "form-action 'none'", "base-uri 'none'"] {
                assert!(csp.contains(must), "{must} in {csp}");
            }
            assert!(!csp.contains("http") && !csp.contains("'self'"), "nothing reaches out: {csp}");
        }
        let post = answer(&Request::builder().method("POST").uri("lumen-card://localhost/").body(vec![1]).unwrap());
        assert_eq!(post.status(), 405);
        let post = answer(&Request::builder().method("POST").uri("lumen-card://localhost/addon").body(vec![1]).unwrap());
        assert_eq!(post.status(), 405);
        assert!(post.body().is_empty());
    }

    /// ADDONS.md §1.1: an add-on's page at `/addon`, under the contract's exact policy, and its host page writes
    /// nothing (no style, no script of Lumen's) before the add-on's own page.
    #[test]
    fn safety_1_an_addon_page_under_the_contracts_exact_policy_and_nothing_before_it() {
        for uri in ["lumen-card://localhost/addon", "http://lumen-card.localhost/addon?x=1", "lumen-card://localhost/addon/"] {
            let r = answer(&Request::builder().uri(uri).body(vec![]).unwrap());
            assert_eq!(r.status(), 200, "{uri}");
            assert_eq!(r.body().as_ref(), ADDON_PAGE.as_bytes());
            let csp = r.headers()["content-security-policy"].to_str().unwrap();
            assert_eq!(
                csp,
                "default-src 'none'; script-src blob: 'unsafe-inline'; style-src blob: 'unsafe-inline'; img-src blob: data:; font-src blob: data:"
            );
            assert!(!csp.contains("http") && !csp.contains("'self'") && !csp.contains("connect-src"), "nothing reaches out: {csp}");
        }
        assert!(ADDON_PAGE.contains("document.write(d.lumenCard);"), "the add-on's page alone");
        assert!(!ADDON_PAGE.contains("<style"), "no style before the add-on's page");
    }
}
