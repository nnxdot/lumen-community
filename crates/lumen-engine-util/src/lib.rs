//! Small things: ids, the clock, text caps.

use std::time::{SystemTime, UNIX_EPOCH};

const ALPHABET: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// `n` random characters of `[0-9A-Za-z]` from the system's random source.
pub fn random_chars(n: usize) -> String {
    let mut out = String::with_capacity(n);
    let mut buf = [0u8; 64];
    while out.len() < n {
        getrandom::fill(&mut buf).expect("the system's random source");
        for b in buf {
            // Rejection sampling keeps every character equally likely.
            if b < 248 && out.len() < n {
                out.push(ALPHABET[(b % 62) as usize] as char);
            }
        }
    }
    out
}

/// An id with a kind prefix, e.g. `t-Zp4mQ1xY9k2a`.
pub fn new_id(prefix: &str) -> String {
    format!("{prefix}-{}", random_chars(12))
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// The wall clock the engine reads for pairing codes, devices, snoozes and Send Later, so a test can move it on
/// instead of waiting: by a function of its own, or by [`Clock::advance`] (the engine's `test.clock`, only with
/// `--test-clock`).
#[derive(Clone)]
pub struct Clock(std::sync::Arc<dyn Fn() -> i64 + Send + Sync>, std::sync::Arc<std::sync::atomic::AtomicI64>);

impl Clock {
    pub fn system() -> Clock {
        Clock::new(now_ms)
    }
    pub fn new(f: impl Fn() -> i64 + Send + Sync + 'static) -> Clock {
        Clock(std::sync::Arc::new(f), Default::default())
    }
    pub fn now(&self) -> i64 {
        (self.0)() + self.1.load(std::sync::atomic::Ordering::SeqCst)
    }
    /// Moves the clock on by `ms` (every copy of it).
    pub fn advance(&self, ms: i64) {
        self.1.fetch_add(ms, std::sync::atomic::Ordering::SeqCst);
    }
}

impl Default for Clock {
    fn default() -> Self {
        Clock::system()
    }
}

impl std::fmt::Debug for Clock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Clock")
    }
}

/// Equal, in a time that does not depend on where the two first differ.
pub fn same_secret(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Makes a new file for writing that only this user can read or change: mode 0600 on Unix. On Windows its own
/// access list has one entry, this user with full control, and is protected, so nothing comes from the folder (a
/// data folder may let other accounts read: `%APPDATA%` can grant sandbox groups, a folder on another drive all
/// users). A file left at `path` is removed first, because Windows keeps an existing file's access list.
pub fn create_private(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    #[cfg(windows)]
    {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        win_private::create(path)
    }
    #[cfg(not(windows))]
    {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        opts.open(path)
    }
}

#[cfg(windows)]
mod win_private {
    use std::os::windows::{ffi::OsStrExt, io::FromRawHandle};
    use std::{io, path::Path, ptr};

    use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE, LocalFree};
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::{
        GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
    };
    use windows_sys::Win32::Storage::FileSystem::{CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    /// This process's user as a SID string ("S-1-5-21-…").
    fn user_sid() -> io::Result<String> {
        // SAFETY: plain Win32 calls; the buffer outlives every pointer into it, and what Windows allocates is freed.
        unsafe {
            let mut token: HANDLE = ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return Err(io::Error::last_os_error());
            }
            let mut len = 0u32;
            GetTokenInformation(token, TokenUser, ptr::null_mut(), 0, &mut len);
            // u64s, so the TOKEN_USER at its start is aligned.
            let mut buf = vec![0u64; (len as usize).div_ceil(8).max(1)];
            let ok = GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), len, &mut len);
            let err = io::Error::last_os_error();
            CloseHandle(token);
            if ok == 0 {
                return Err(err);
            }
            let user = &*(buf.as_ptr() as *const TOKEN_USER);
            let mut text: *mut u16 = ptr::null_mut();
            if ConvertSidToStringSidW(user.User.Sid, &mut text) == 0 {
                return Err(io::Error::last_os_error());
            }
            let n = (0..).take_while(|&i| *text.add(i) != 0).count();
            let sid = String::from_utf16_lossy(std::slice::from_raw_parts(text, n));
            LocalFree(text.cast());
            Ok(sid)
        }
    }

    /// A new file (it must not exist) whose access list is set as it is made, so it is never readable by others.
    pub fn create(path: &Path) -> io::Result<std::fs::File> {
        // D: the access list; P: protected (nothing inherited); A;;FA: allow full access, to this user only.
        let sddl: Vec<u16> = format!("D:P(A;;FA;;;{})", user_sid()?).encode_utf16().chain([0]).collect();
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: the strings are NUL-terminated and live across the calls; the descriptor is freed after use, and
        // a valid handle is owned by the File from here on.
        unsafe {
            let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut sd,
                ptr::null_mut(),
            ) == 0
            {
                return Err(io::Error::last_os_error());
            }
            let sa = SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: sd,
                bInheritHandle: 0,
            };
            let h =
                CreateFileW(wide.as_ptr(), GENERIC_WRITE, 0, &sa, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, ptr::null_mut());
            let err = io::Error::last_os_error();
            LocalFree(sd);
            if h == INVALID_HANDLE_VALUE {
                return Err(err);
            }
            Ok(std::fs::File::from_raw_handle(h))
        }
    }
}

/// Cuts `s` to at most `max` characters, on a character boundary.
pub fn cap_chars(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((i, _)) => s[..i].to_string(),
        None => s.to_string(),
    }
}

/// Cuts in place to at most `max` bytes, on a character boundary.
pub fn cap_bytes(s: &mut String, max: usize) {
    if s.len() > max {
        let mut i = max;
        while !s.is_char_boundary(i) {
            i -= 1;
        }
        s.truncate(i);
    }
}

/// The first sentence of an answer, for the Inbox: markdown marks dropped, at most 200
/// characters.
pub fn first_sentence(text: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim().trim_start_matches(['#', '>', '-', '*', ' ']).trim();
        if line.is_empty() || line.starts_with("```") {
            continue;
        }
        let clean: String = line.chars().filter(|c| !matches!(c, '*' | '`' | '_')).collect();
        let mut end = clean.len();
        for (i, c) in clean.char_indices() {
            if matches!(c, '.' | '!' | '?') {
                let next = clean[i + c.len_utf8()..].chars().next();
                if next.is_none_or(|n| n.is_whitespace()) {
                    end = i + c.len_utf8();
                    break;
                }
            }
        }
        let s = cap_chars(clean[..end].trim(), 200);
        if !s.is_empty() {
            return Some(s);
        }
    }
    None
}

/// The first sentence of the agent's closing message: the text after `from` (where it stood when the agent's last step
/// began), its headings passed over. With nothing after it, the last paragraph that has a sentence; then the first.
pub fn closing_sentence(text: &str, from: usize) -> Option<String> {
    let skip_heads = |t: &str| -> Option<String> {
        let body: String = t.lines().filter(|l| !l.trim_start().starts_with('#')).collect::<Vec<_>>().join("\n");
        first_sentence(&body)
    };
    let mut at = from.min(text.len());
    while !text.is_char_boundary(at) {
        at += 1;
    }
    if let Some(s) = skip_heads(&text[at..]) {
        return Some(s);
    }
    text.rsplit("\n\n").find_map(skip_heads).or_else(|| first_sentence(text))
}

/// A title from a person's first message: its first line, at most 60 characters, cut at a word.
pub fn title_from(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    if line.chars().count() <= 60 {
        return line.to_string();
    }
    let cut = cap_chars(line, 60);
    match cut.rfind(' ') {
        Some(i) if i > 20 => cut[..i].trim_end_matches([',', '.', ';', ':']).to_string(),
        _ => cut,
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64, with padding.
pub fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { B64[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Standard base64 (padding optional, the URL-safe letters taken too); `None` when it is not base64.
pub fn b64_decode(text: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32)
    };
    let bytes: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let bytes = match bytes.iter().position(|b| *b == b'=') {
        Some(i) if bytes[i..].iter().all(|b| *b == b'=') && bytes[i..].len() <= 2 => &bytes[..i],
        Some(_) => return None,
        None => &bytes[..],
    };
    if bytes.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= val(*c)? << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Some(out)
}

/// FNV-1a, 64 bits: a stable fingerprint (kept on disk, so it must not change between builds).
pub struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Fnv(0xcbf29ce484222325)
    }
}

impl Fnv {
    pub fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= *b as u64;
            self.0 = self.0.wrapping_mul(0x100000001b3);
        }
    }
    pub fn hex(&self) -> String {
        format!("{:016x}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_sentences() {
        let t = "No other session is running, so I'll extend the file myself.";
        let all = format!("{t}\n\n## Summary\n\nIt is feasible: three of the five can be generated.");
        let mark = t.len();
        assert_eq!(closing_sentence(&all, mark).unwrap(), "It is feasible: three of the five can be generated.");
        // nothing after the last step: the last paragraph, not the first narration
        let ends_on_tool = format!("{t}\n\nThe tests pass now. Two files changed.");
        assert_eq!(closing_sentence(&ends_on_tool, ends_on_tool.len()).unwrap(), "The tests pass now.");
        // a mark past the end or inside a character holds
        assert_eq!(closing_sentence("Done — all good.", 6).unwrap(), "all good.");
        assert_eq!(closing_sentence("Only this.", 99).unwrap(), "Only this.");
        assert_eq!(closing_sentence("", 0), None);
    }

    #[test]
    fn first_sentences() {
        assert_eq!(first_sentence("The test races the **timer**. I fixed it.").unwrap(), "The test races the timer.");
        assert_eq!(first_sentence("# Done\n\nAll good").unwrap(), "Done");
        assert_eq!(first_sentence("v1.2 is out! yes").unwrap(), "v1.2 is out!");
        assert_eq!(first_sentence("\n\n"), None);
    }

    #[test]
    fn titles() {
        assert_eq!(title_from("  \nFix the flaky test\nmore"), "Fix the flaky test");
        let long = "The upload test fails one run in five and nobody knows why, find out please";
        let t = title_from(long);
        assert!(t.chars().count() <= 60 && long.starts_with(&t), "{t}");
    }

    #[test]
    fn base64_both_ways() {
        for data in [&b""[..], b"f", b"fo", b"foo", b"foob", b"fooba", b"foobar", &[0, 255, 128, 7]] {
            let e = b64_encode(data);
            assert_eq!(b64_decode(&e).unwrap(), data, "{e}");
        }
        assert_eq!(b64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(b64_encode(b"fo"), "Zm8=");
        assert_eq!(b64_decode("Zm8").unwrap(), b"fo");
        assert!(b64_decode("Zm=8").is_none());
        assert!(b64_decode("Z").is_none());
        assert!(b64_decode("Zm9v!").is_none());
    }

    #[test]
    fn ids() {
        let id = new_id("t");
        assert_eq!(id.len(), 14);
        assert!(id[2..].chars().all(|c| c.is_ascii_alphanumeric()));
        assert_ne!(new_id("t"), new_id("t"));
    }
}
