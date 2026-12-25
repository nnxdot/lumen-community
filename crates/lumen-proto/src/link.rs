//! The pairing link (REMOTE.md) and the two encodings it uses: base64url without padding for the certificate's
//! fingerprint and the device token, base32 for the one-time code.
//!
//! `lumen-community://pair?v=1&a=192.168.1.20:47611,workpc.local:47611&f=<fingerprint>&c=<code>`, and with a relay
//! (RELAY.md) `&r=<relay>&h=<host id>` after it.

/// At most this many addresses in a link.
pub const MAX_ADDRESSES: usize = 6;
/// A code's length: 26 characters of base32, 130 random bits.
pub const CODE_LEN: usize = 26;
/// The base32 alphabet (RFC 4648).
pub const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// A pairing link, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairLink {
    /// `host:port`, most likely first.
    pub addresses: Vec<String>,
    /// SHA-256 of the certificate's DER bytes.
    pub fingerprint: [u8; 32],
    /// The one-time code, as written (upper case).
    pub code: String,
    /// The relay and this computer's host id there, when it has one: tried after the addresses.
    pub relay: Option<LinkRelay>,
    /// R20-PQ-IDS (`p=`): SHA-256 of the engine's ML-DSA-65 public key, which its `pair` reply must prove. Absent in
    /// a link from before round 20; an app before round 20 ignores it.
    pub pq: Option<[u8; 32]>,
}

/// A link's relay: `r=` and `h=`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkRelay {
    /// As `r=` writes it: `relay.example`, `relay.example:8443`, or a full `ws://` or `wss://` address.
    pub address: String,
    /// 32 characters of lower-case base32.
    pub host_id: String,
}

/// A host id's length (RELAY.md): 20 bytes in base32.
pub const HOST_ID_LEN: usize = 32;

/// Whether `s` reads as a relay address for `r=`: `[ws[s]://]host[:port]` with nothing else in it.
pub fn is_relay_address(s: &str) -> bool {
    let rest = s.strip_prefix("wss://").or_else(|| s.strip_prefix("ws://")).unwrap_or(s);
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    !rest.is_empty()
        && rest.len() <= 260
        && rest.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':' | b'[' | b']'))
}

/// Why a link could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadLink(pub &'static str);

impl std::fmt::Display for BadLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "not a pairing link: {}", self.0)
    }
}

impl std::error::Error for BadLink {}

impl PairLink {
    /// Writes the link exactly as REMOTE.md has it.
    pub fn to_link(&self) -> String {
        let mut link = format!(
            "lumen-community://pair?v=1&a={}&f={}&c={}",
            self.addresses.join(","),
            b64url_encode(&self.fingerprint),
            self.code
        );
        if let Some(r) = &self.relay {
            link.push_str(&format!("&r={}&h={}", r.address, r.host_id));
        }
        if let Some(p) = &self.pq {
            link.push_str(&format!("&p={}", b64url_encode(p)));
        }
        link
    }

    /// Reads a link. Spaces around it are ignored, and the query's parts may be percent-encoded (a QR reader or
    /// a chat app can do that).
    pub fn parse(text: &str) -> Result<PairLink, BadLink> {
        let text = text.trim();
        let rest = text
            .strip_prefix("lumen-community://pair?")
            .or_else(|| text.strip_prefix("lumen-community://pair/?"))
            .ok_or(BadLink("it does not start with lumen-community://pair?"))?;
        let (mut v, mut a, mut f, mut c, mut r, mut h, mut p) = (None, None, None, None, None, None, None);
        for part in rest.split('&') {
            let (k, val) = part.split_once('=').unwrap_or((part, ""));
            let val = percent_decode(val).ok_or(BadLink("a part is badly encoded"))?;
            match k {
                "v" => v = Some(val),
                "a" => a = Some(val),
                "f" => f = Some(val),
                "c" => c = Some(val),
                "r" => r = Some(val),
                "h" => h = Some(val),
                "p" => p = Some(val),
                _ => {}
            }
        }
        if v.as_deref() != Some("1") {
            return Err(BadLink("unknown version"));
        }
        let addresses: Vec<String> = a
            .ok_or(BadLink("no addresses"))?
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        if addresses.is_empty() || addresses.len() > MAX_ADDRESSES {
            return Err(BadLink("no addresses, or too many"));
        }
        for addr in &addresses {
            let ok = addr.rsplit_once(':').is_some_and(|(host, port)| {
                !host.is_empty()
                    && host.len() <= 253
                    && host.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
                    && port.parse::<u16>().is_ok_and(|p| p > 0)
            });
            if !ok {
                return Err(BadLink("an address is not host:port"));
            }
        }
        let fp =
            b64url_decode(&f.ok_or(BadLink("no fingerprint"))?).ok_or(BadLink("the fingerprint is not base64url"))?;
        let fingerprint: [u8; 32] = fp.try_into().map_err(|_| BadLink("the fingerprint is not 32 bytes"))?;
        let code = c.ok_or(BadLink("no code"))?.to_ascii_uppercase();
        if code.len() != CODE_LEN || !code.bytes().all(|b| BASE32.contains(&b)) {
            return Err(BadLink("the code is not 26 characters of base32"));
        }
        // A relay is optional, and needs both parts; a link from before relays has neither.
        let relay = match (r, h) {
            (None, None) => None,
            (Some(r), Some(h)) => {
                let host_id = h.to_ascii_lowercase();
                if !is_relay_address(&r) {
                    return Err(BadLink("the relay is not an address"));
                }
                if host_id.len() != HOST_ID_LEN || !host_id.bytes().all(|b| matches!(b, b'a'..=b'z' | b'2'..=b'7')) {
                    return Err(BadLink("the host id is not 32 characters of base32"));
                }
                Some(LinkRelay { address: r, host_id })
            }
            _ => return Err(BadLink("a relay needs both r and h")),
        };
        let pq = match p {
            None => None,
            Some(p) => {
                let b = b64url_decode(&p).ok_or(BadLink("the post-quantum fingerprint is not base64url"))?;
                Some(b.try_into().map_err(|_| BadLink("the post-quantum fingerprint is not 32 bytes"))?)
            }
        };
        Ok(PairLink { addresses, fingerprint, code, relay, pq })
    }
}

fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

const B64URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64url without padding.
pub fn b64url_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n =
            (chunk[0] as u32) << 16 | (*chunk.get(1).unwrap_or(&0) as u32) << 8 | *chunk.get(2).unwrap_or(&0) as u32;
        for i in 0..=chunk.len() {
            out.push(B64URL[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

/// Base64url without padding; `None` for anything else (padding, other characters, a dangling character).
pub fn b64url_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut acc = 0u32;
    let mut bits = 0;
    for c in s.bytes() {
        let v = B64URL.iter().position(|&x| x == c)? as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    // A lone character (6 bits) can't be; leftover bits must be zero.
    if bits >= 6 || acc != 0 {
        return None;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64url_round_trips() {
        for n in 0..70 {
            let bytes: Vec<u8> = (0..n).map(|i| (i * 37 + 11) as u8).collect();
            let s = b64url_encode(&bytes);
            assert!(!s.contains('='));
            assert_eq!(b64url_decode(&s).unwrap(), bytes, "{n}");
        }
        assert_eq!(b64url_encode(&[0xfb, 0xff]), "-_8");
        assert_eq!(b64url_encode(&[0u8; 32]).len(), 43);
        assert!(b64url_decode("ab=").is_none());
        assert!(b64url_decode("a").is_none());
        assert!(b64url_decode("a+b/").is_none());
    }

    #[test]
    fn links_read_and_write() {
        let l = PairLink {
            addresses: vec!["192.168.1.20:47611".into(), "workpc.local:47611".into()],
            fingerprint: [7; 32],
            code: "K7Q2MZ4XWA3PB6RJ5TN2LC7YDE".into(),
            relay: None,
            pq: None,
        };
        let text = l.to_link();
        assert!(text.starts_with("lumen-community://pair?v=1&a=192.168.1.20:47611,workpc.local:47611&f="));
        assert_eq!(PairLink::parse(&text).unwrap(), l);
        // Percent-encoded and lower-case code, with spaces around.
        let enc = text.replace(':', "%3A").replacen("lumen-community%3A//", "lumen-community://", 1).replace("K7Q2", "k7q2");
        assert_eq!(PairLink::parse(&format!("  {enc}\n")).unwrap(), l);
        for bad in [
            "https://example.com",
            "lumen-community://pair?v=2&a=h:1&f=AAAA&c=K7Q2MZ4XWA3PB6RJ5TN2LC7YDE",
            &text.replace("c=K7Q2", "c=K7Q"),
            &text.replace("c=K7Q2", "c=K1Q2"),
            &text.replace(":47611,", ":0,"),
            &text.replace("&f=", "&f=AA"),
            &text.replace("a=192.168.1.20:47611,", "a=1:1,2:2,3:3,4:4,5:5,6:6,"),
            &text.replace("192.168.1.20", "a b"),
        ] {
            assert!(PairLink::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_link_with_a_relay() {
        let l = PairLink {
            addresses: vec!["192.168.1.20:47611".into()],
            fingerprint: [9; 32],
            code: "K7Q2MZ4XWA3PB6RJ5TN2LC7YDE".into(),
            relay: Some(LinkRelay { address: "relay.example".into(), host_id: "a".repeat(32) }),
            pq: None,
        };
        let text = l.to_link();
        assert!(text.ends_with(&format!("&r=relay.example&h={}", "a".repeat(32))), "{text}");
        assert_eq!(PairLink::parse(&text).unwrap(), l);
        // A full address, percent-encoded by a QR reader, and an upper-case host id.
        let ws =
            text.replace("r=relay.example", "r=ws%3A%2F%2F10.0.2.2%3A47999").replace(&"a".repeat(32), &"A".repeat(32));
        let read = PairLink::parse(&ws).unwrap();
        assert_eq!(read.relay.as_ref().unwrap().address, "ws://10.0.2.2:47999");
        assert_eq!(read.relay.unwrap().host_id, "a".repeat(32));
        for bad in [
            text.replace(&format!("&h={}", "a".repeat(32)), ""),
            text.replace("&r=relay.example", ""),
            text.replace("h=aaaa", "h=1aaa"),
            text.replace("r=relay.example", "r=relay.example/v1?x"),
        ] {
            assert!(PairLink::parse(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_link_with_a_post_quantum_fingerprint() {
        let mut l = PairLink {
            addresses: vec!["192.168.1.20:47611".into()],
            fingerprint: [9; 32],
            code: "K7Q2MZ4XWA3PB6RJ5TN2LC7YDE".into(),
            relay: Some(LinkRelay { address: "relay.example".into(), host_id: "a".repeat(32) }),
            pq: Some([5; 32]),
        };
        let text = l.to_link();
        assert!(text.ends_with(&format!("&p={}", b64url_encode(&[5; 32]))), "{text}");
        assert_eq!(PairLink::parse(&text).unwrap(), l);
        // What a reader before round 20 does: it skips `p` (an unknown part) and reads the rest the same.
        let old = text.replace(&format!("&p={}", b64url_encode(&[5; 32])), "&zz=1");
        l.pq = None;
        assert_eq!(PairLink::parse(&old).unwrap(), l);
        for bad in [text.replace("&p=BQU", "&p=+QU"), text.replace("&p=BQUF", "&p=BQ")] {
            assert!(PairLink::parse(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_fixtures_link_reads() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/protocol/remote-state.json");
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let link = PairLink::parse(v["pairing"]["link"].as_str().unwrap()).unwrap();
        assert_eq!(link.addresses.len(), 2);
    }
}
