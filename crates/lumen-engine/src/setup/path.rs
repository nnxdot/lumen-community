//! The `lumen` command on PATH (`docs/HEALTH.md`, CONNECT-56): put there only when she presses the key in Settings,
//! Health (or runs `lumen path`), and said first which file it writes; taken out exactly by `lumen path --remove` or
//! the same key.
//!
//! - **A Mac and Linux.** A link `~/.local/bin/lumen` to the engine's own program (run by that name it is the
//!   command). If the shell's own start-up files do not already put `~/.local/bin` on PATH, one marked block that adds
//!   it after what is there goes into the file that shell reads (zsh `.zshrc`; bash on a Mac its login file, on Linux
//!   `.bashrc`; sh `.profile`; fish a file of its own); never through a link to another file, into a file that is not
//!   plain text of this user's under 1 MB, or one that holds half of an earlier block. Any other shell: the line is said,
//!   not written.
//! - **Windows.** `lumen.cmd` in the data folder's `cli`, and that folder at the end of the user's own PATH in
//!   `HKCU\Environment`, keeping each entry, its order and the value's type, then the system is told the environment
//!   changed. Nothing is written if the PATH would pass 32,767 characters.
//! - What was added is kept in `path.json`; removing takes out only that, and only while it is still as written.

use std::path::{Path, PathBuf};

use lumen_proto::*;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "path.json";
const START: &str = "# Lumen Next: the lumen command (Settings, Health). `lumen path --remove` takes these lines out.";
const END: &str = "# End of Lumen Next's lines";

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Added {
    /// The link or the shim Lumen made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    link: Option<String>,
    /// The start-up file it wrote its block into, and the block as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    block: Option<String>,
    /// Windows: the PATH entry it added.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    entry: Option<String>,
}

/// Who the command is put on PATH for: her home, her shell, the program it runs. From the system, or a test's own.
#[derive(Clone, Debug)]
pub struct Person {
    pub home: PathBuf,
    /// The shell's name (`zsh`, `bash`, `fish`…).
    pub shell: String,
    pub exe: PathBuf,
    pub mac: bool,
    /// Lumen's data folder (where `path.json` and, on Windows, the shim live).
    pub data: PathBuf,
}

impl Person {
    pub fn here(data: &Path) -> Option<Person> {
        let home = PathBuf::from(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?);
        Some(Person { home, shell: login_shell(), exe: std::env::current_exe().ok()?, mac: cfg!(target_os = "macos"), data: data.to_path_buf() })
    }

    fn tilde(&self, p: &Path) -> String {
        let s = crate::proc::display_path(p);
        let h = crate::proc::display_path(&self.home);
        match s.strip_prefix(&h) {
            Some(rest) if rest.is_empty() || rest.starts_with('/') || rest.starts_with('\\') => format!("~{rest}"),
            _ => s,
        }
    }
}

/// The account's login shell from the user database (never `$SHELL`, which a program may have changed), by name.
fn login_shell() -> String {
    #[cfg(unix)]
    {
        // SAFETY: getpwuid's answer is read at once, before any other call could reuse it.
        unsafe {
            let pw = libc::getpwuid(libc::geteuid());
            if !pw.is_null() && !(*pw).pw_shell.is_null() {
                let s = std::ffi::CStr::from_ptr((*pw).pw_shell).to_string_lossy().into_owned();
                if let Some(n) = s.rsplit('/').next().filter(|n| !n.is_empty()) {
                    return n.to_string();
                }
            }
        }
    }
    std::env::var("SHELL").ok().and_then(|s| s.rsplit('/').next().map(str::to_string)).unwrap_or_default()
}

fn read_added(data: &Path) -> Added {
    std::fs::read_to_string(data.join(FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write_added(data: &Path, a: &Added) -> Result<(), String> {
    if a.link.is_none() && a.file.is_none() && a.entry.is_none() {
        let _ = std::fs::remove_file(data.join(FILE));
        return Ok(());
    }
    super::health::write_atomic(&data.join(FILE), serde_json::to_string_pretty(a).expect("added").as_bytes())
        .map_err(|e| e.to_string())
}

/// The command's state on this computer.
pub fn state(data: &Path) -> CliState {
    match Person::here(data) {
        Some(p) => state_for(&p),
        None => CliState { on_path: false, added: false, command: None, file: None, lines: None, note: Some("This computer's home folder could not be found.".into()) },
    }
}

/// Puts the command on PATH (`on`) or takes out what Lumen put there.
pub fn set(data: &Path, on: bool) -> Result<CliState, String> {
    let p = Person::here(data).ok_or("This computer's home folder could not be found.")?;
    set_for(&p, on)
}

// ---------------------------------------------------------------------------------------------
// A Mac and Linux

fn bin_dir(p: &Person) -> PathBuf {
    p.home.join(".local").join("bin")
}

fn link_path(p: &Person) -> PathBuf {
    if cfg!(windows) { p.data.join("cli").join("lumen.cmd") } else { bin_dir(p).join("lumen") }
}

/// The start-up files a new terminal of this shell reads.
fn startup_files(p: &Person) -> Vec<PathBuf> {
    let h = &p.home;
    let zdot = std::env::var_os("ZDOTDIR").map(PathBuf::from).unwrap_or_else(|| h.clone());
    match p.shell.as_str() {
        "zsh" => [".zshenv", ".zprofile", ".zshrc", ".zlogin"].iter().map(|f| zdot.join(f)).collect(),
        "bash" => [".bashrc", ".bash_profile", ".bash_login", ".profile"].iter().map(|f| h.join(f)).collect(),
        "fish" => {
            let c = h.join(".config").join("fish");
            let mut v = vec![c.join("config.fish")];
            if let Ok(rd) = std::fs::read_dir(c.join("conf.d")) {
                v.extend(rd.flatten().map(|e| e.path()).filter(|x| x.extension().is_some_and(|e| e == "fish")));
            }
            v
        }
        _ => vec![h.join(".profile")],
    }
}

/// The file Lumen would write its block into, for this shell; `None` for a shell it does not write for.
fn target_file(p: &Person) -> Option<PathBuf> {
    let h = &p.home;
    match p.shell.as_str() {
        "zsh" => Some(std::env::var_os("ZDOTDIR").map(PathBuf::from).unwrap_or_else(|| h.clone()).join(".zshrc")),
        "bash" if p.mac => {
            for f in [".bash_profile", ".bash_login", ".profile"] {
                if h.join(f).exists() {
                    return Some(h.join(f));
                }
            }
            Some(h.join(".bash_profile"))
        }
        "bash" => Some(h.join(".bashrc")),
        "sh" | "dash" | "ksh" | "mksh" => Some(h.join(".profile")),
        "fish" => Some(h.join(".config").join("fish").join("conf.d").join("lumen-next.fish")),
        _ => None,
    }
}

fn block_for(p: &Person) -> String {
    if p.shell == "fish" {
        format!("{START}\nfish_add_path -a $HOME/.local/bin\n{END}\n")
    } else {
        format!("{START}\nexport PATH=\"$PATH:$HOME/.local/bin\"\n{END}\n")
    }
}

/// An uncommented line of a start-up file that puts `~/.local/bin` on PATH.
fn puts_on_path(line: &str) -> bool {
    let l = line.trim();
    if l.starts_with('#') || !l.contains(".local/bin") {
        return false;
    }
    l.contains("PATH") || l.contains("path=") || l.contains("path+=") || l.contains("fish_add_path") || l.contains("set -")
}

/// What the shell's own files say: a new terminal has `~/.local/bin` on its PATH. A Mac's `/etc/paths` counts too.
fn files_put_bin_on_path(p: &Person) -> bool {
    let bin = crate::proc::display_path(&bin_dir(p));
    let read = |f: &Path| std::fs::read_to_string(f).unwrap_or_default();
    if startup_files(p).iter().any(|f| read(f).lines().any(puts_on_path)) {
        return true;
    }
    if p.mac {
        let mut etc = vec![PathBuf::from("/etc/paths")];
        if let Ok(rd) = std::fs::read_dir("/etc/paths.d") {
            etc.extend(rd.flatten().map(|e| e.path()));
        }
        if etc.iter().any(|f| read(f).lines().any(|l| l.trim() == bin)) {
            return true;
        }
    }
    false
}

/// The link is Lumen's: a link to this program.
fn link_is_ours(p: &Person, link: &Path) -> bool {
    if cfg!(windows) {
        return std::fs::read_to_string(link).is_ok_and(|t| t.contains(&crate::proc::display_path(&p.exe)));
    }
    std::fs::read_link(link).is_ok_and(|t| t == p.exe || std::fs::canonicalize(&t).ok() == std::fs::canonicalize(&p.exe).ok())
}

pub fn state_for(p: &Person) -> CliState {
    let added = read_added(&p.data);
    let link = link_path(p);
    let ours = link_is_ours(p, &link);
    let other = !ours && std::fs::symlink_metadata(&link).is_ok();
    let reach = if cfg!(windows) { windows::entry_on_path(&link_dir(p)) } else { files_put_bin_on_path(p) };
    let file = if cfg!(windows) || reach { added.file.clone().map(PathBuf::from) } else { target_file(p) };
    let mut s = CliState {
        on_path: ours && reach,
        added: added.link.is_some() || added.file.is_some() || added.entry.is_some(),
        command: Some(p.tilde(&link)),
        file: file.as_deref().map(|f| p.tilde(f)),
        lines: (!cfg!(windows) && !reach).then(|| block_for(p).trim_end().to_string()),
        note: None,
    };
    if cfg!(windows) && !reach {
        s.file = None;
        s.lines = None;
        s.note = Some(format!("Adds {} to your PATH.", p.tilde(&link_dir(p))));
    }
    if other {
        s.note = Some(format!("Another program named lumen is at {}: Lumen leaves it as it is.", p.tilde(&link)));
    } else if !cfg!(windows) && !reach && target_file(p).is_none() {
        s.note = Some(format!(
            "Lumen doesn't write {}'s files. Add this line to them yourself: export PATH=\"$PATH:$HOME/.local/bin\"",
            if p.shell.is_empty() { "this shell" } else { p.shell.as_str() }
        ));
    }
    s
}

fn link_dir(p: &Person) -> PathBuf {
    link_path(p).parent().map(Path::to_path_buf).unwrap_or_default()
}

pub fn set_for(p: &Person, on: bool) -> Result<CliState, String> {
    if on { add(p)? } else { remove(p)? }
    Ok(state_for(p))
}

fn add(p: &Person) -> Result<(), String> {
    let mut a = read_added(&p.data);
    let link = link_path(p);
    if std::fs::symlink_metadata(&link).is_ok() && !link_is_ours(p, &link) {
        return Err(format!("Another program named lumen is at {}: Lumen leaves it as it is.", p.tilde(&link)));
    }
    std::fs::create_dir_all(link_dir(p)).map_err(|e| e.to_string())?;
    if !link_is_ours(p, &link) {
        make_link(p, &link)?;
        a.link = Some(crate::proc::display_path(&link));
        write_added(&p.data, &a)?;
    }
    if cfg!(windows) {
        let dir = crate::proc::display_path(&link_dir(p));
        if !windows::entry_on_path(&link_dir(p)) {
            windows::add_entry(&dir)?;
            a.entry = Some(dir);
        }
        return write_added(&p.data, &a);
    }
    if files_put_bin_on_path(p) {
        return write_added(&p.data, &a);
    }
    let Some(file) = target_file(p) else {
        return Err(format!(
            "Lumen doesn't write {}'s files. Add this line to them yourself: export PATH=\"$PATH:$HOME/.local/bin\"",
            if p.shell.is_empty() { "this shell" } else { p.shell.as_str() }
        ));
    };
    let block = block_for(p);
    append_block(p, &file, &block)?;
    a.file = Some(crate::proc::display_path(&file));
    a.block = Some(block);
    write_added(&p.data, &a)
}

fn make_link(p: &Person, link: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&p.exe, link).map_err(|e| e.to_string())
    }
    #[cfg(not(unix))]
    {
        let text = format!("@echo off\r\n\"{}\" cli %*\r\n", crate::proc::display_path(&p.exe));
        std::fs::write(link, text).map_err(|e| e.to_string())
    }
}

/// Appends the block to a start-up file, if it is safe to: a plain file of this user's (never a link to another file
/// or a file with a second name), plain UTF-8 under 1 MB, with no half of an earlier block in it.
fn append_block(p: &Person, file: &Path, block: &str) -> Result<(), String> {
    let shown = p.tilde(file);
    let by_hand = |why: &str| format!("{why}: add this line to {shown} yourself: {}", block.lines().nth(1).unwrap_or(""));
    let mut text = String::new();
    match std::fs::symlink_metadata(file) {
        Ok(m) => {
            if m.file_type().is_symlink() {
                return Err(by_hand(&format!("{shown} is a link to another file")));
            }
            if !m.is_file() || m.len() > 1 << 20 {
                return Err(by_hand(&format!("{shown} is not a plain file Lumen writes into")));
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                // SAFETY: geteuid has no preconditions.
                if m.uid() != unsafe { libc::geteuid() } || m.nlink() > 1 {
                    return Err(by_hand(&format!("{shown} is not this user's alone")));
                }
            }
            text = String::from_utf8(std::fs::read(file).map_err(|e| e.to_string())?)
                .map_err(|_| by_hand(&format!("{shown} is not plain text")))?;
            if text.contains(START) || text.contains(END) {
                return Err(by_hand(&format!("{shown} holds part of Lumen's lines already")));
            }
        }
        Err(_) => {
            if let Some(d) = file.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
        }
    }
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file).map_err(|e| e.to_string())?;
    let lead = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
    f.write_all(format!("{lead}{block}").as_bytes()).map_err(|e| e.to_string())
}

fn remove(p: &Person) -> Result<(), String> {
    let mut a = read_added(&p.data);
    let mut left: Vec<String> = Vec::new();
    if let (Some(file), Some(block)) = (a.file.clone(), a.block.clone()) {
        let f = PathBuf::from(&file);
        match std::fs::read_to_string(&f) {
            Ok(text) if text.contains(&block) => {
                let out = text.replacen(&block, "", 1);
                if p.shell == "fish" && out.trim().is_empty() && f.ends_with("lumen-next.fish") {
                    let _ = std::fs::remove_file(&f);
                } else {
                    super::health::write_atomic(&f, out.as_bytes()).map_err(|e| e.to_string())?;
                    keep_mode(&f);
                }
                a.file = None;
                a.block = None;
            }
            Ok(text) if text.contains(START) => left.push(format!("Lumen's lines in {} were changed, so they were left", p.tilde(&f))),
            _ => {
                a.file = None;
                a.block = None;
            }
        }
    }
    if let Some(l) = a.link.clone() {
        let link = PathBuf::from(&l);
        if link_is_ours(p, &link) {
            std::fs::remove_file(&link).map_err(|e| e.to_string())?;
        }
        a.link = None;
    }
    if let Some(e) = a.entry.clone() {
        windows::remove_entry(&e)?;
        a.entry = None;
    }
    write_added(&p.data, &a)?;
    if left.is_empty() { Ok(()) } else { Err(format!("{}.", left.join("; "))) }
}

/// A start-up file rewritten keeps being this user's alone to write.
fn keep_mode(f: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o644));
    }
    let _ = f;
}

// ---------------------------------------------------------------------------------------------
// Windows: the user's own PATH in HKCU\Environment

#[cfg(windows)]
pub(crate) mod windows {
    use std::path::Path;

    use windows_sys::Win32::{
        Foundation::ERROR_SUCCESS,
        System::Registry::{
            HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_EXPAND_SZ, REG_SZ, RegCloseKey,
            RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
        },
        UI::WindowsAndMessaging::{HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE},
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// A value of a key, with its type.
    fn read(root: HKEY, key: &str, name: &str) -> Option<(String, u32)> {
        let mut h: HKEY = std::ptr::null_mut();
        let k = wide(key);
        // SAFETY: NUL-ended wide strings and out values; the key is closed below.
        unsafe {
            if RegOpenKeyExW(root, k.as_ptr(), 0, KEY_READ, &mut h) != ERROR_SUCCESS {
                return None;
            }
            let n = wide(name);
            let mut kind = 0u32;
            let mut len = 0u32;
            let r = RegQueryValueExW(h, n.as_ptr(), std::ptr::null(), &mut kind, std::ptr::null_mut(), &mut len);
            if r != ERROR_SUCCESS {
                RegCloseKey(h);
                return None;
            }
            let mut buf = vec![0u16; (len as usize).div_ceil(2) + 1];
            let r = RegQueryValueExW(h, n.as_ptr(), std::ptr::null(), &mut kind, buf.as_mut_ptr().cast(), &mut len);
            RegCloseKey(h);
            if r != ERROR_SUCCESS {
                return None;
            }
            let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
            Some((String::from_utf16_lossy(&buf[..end]), kind))
        }
    }

    fn write(value: &str, kind: u32) -> Result<(), String> {
        let mut h: HKEY = std::ptr::null_mut();
        let k = wide("Environment");
        let n = wide("Path");
        let v = wide(value);
        // SAFETY: as in `read`; the data is the NUL-ended wide string, its length in bytes.
        unsafe {
            if RegOpenKeyExW(HKEY_CURRENT_USER, k.as_ptr(), 0, KEY_READ | KEY_WRITE, &mut h) != ERROR_SUCCESS {
                return Err("the user's PATH could not be opened".into());
            }
            let r = RegSetValueExW(h, n.as_ptr(), 0, kind, v.as_ptr().cast(), (v.len() * 2) as u32);
            RegCloseKey(h);
            if r != ERROR_SUCCESS {
                return Err("the user's PATH could not be written".into());
            }
            // Explorer, and what it starts next, reads the new PATH.
            let env = wide("Environment");
            let mut out = 0usize;
            SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, env.as_ptr() as isize, SMTO_ABORTIFHUNG, 5000, &mut out);
        }
        Ok(())
    }

    fn user_path() -> (String, u32) {
        read(HKEY_CURRENT_USER, "Environment", "Path").unwrap_or((String::new(), REG_EXPAND_SZ))
    }

    fn same(a: &str, b: &str) -> bool {
        a.trim().trim_end_matches('\\').eq_ignore_ascii_case(b.trim().trim_end_matches('\\'))
    }

    /// The machine's and the user's search path as the registry holds them now, `%VAR%` not yet expanded: what a
    /// program started from Explorer after an installer ran would get, which a running app's own PATH does not show.
    pub fn saved_paths() -> (Option<String>, Option<String>) {
        let sys = read(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment", "Path");
        let user = read(HKEY_CURRENT_USER, "Environment", "Path");
        (sys.map(|x| x.0), user.map(|x| x.0))
    }

    pub fn entry_on_path(dir: &Path) -> bool {
        let d = crate::proc::display_path(dir);
        let sys = read(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment", "Path")
            .map(|x| x.0)
            .unwrap_or_default();
        let user = user_path().0;
        sys.split(';').chain(user.split(';')).any(|e| same(e, &d))
    }

    pub fn add_entry(dir: &str) -> Result<(), String> {
        let (now, kind) = user_path();
        if now.split(';').any(|e| same(e, dir)) {
            return Ok(());
        }
        let sys = read(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment", "Path")
            .map(|x| x.0)
            .unwrap_or_default();
        let new = if now.trim().is_empty() { dir.to_string() } else { format!("{};{dir}", now.trim_end_matches(';')) };
        if sys.len() + new.len() + 1 > 32_767 {
            return Err("Your PATH is as long as Windows allows: take a folder out of it in Settings, System, About, Advanced system settings, Environment Variables, then try again.".into());
        }
        write(&new, if kind == REG_SZ { REG_SZ } else { REG_EXPAND_SZ })
    }

    pub fn remove_entry(dir: &str) -> Result<(), String> {
        let (now, kind) = user_path();
        if !now.split(';').any(|e| same(e, dir)) {
            return Ok(());
        }
        let kept: Vec<&str> = now.split(';').filter(|e| !same(e, dir)).collect();
        write(&kept.join(";"), kind)
    }
}

#[cfg(not(windows))]
pub(crate) mod windows {
    use std::path::Path;
    pub fn saved_paths() -> (Option<String>, Option<String>) {
        (None, None)
    }
    pub fn entry_on_path(_: &Path) -> bool {
        false
    }
    pub fn add_entry(_: &str) -> Result<(), String> {
        Err("not on this system".into())
    }
    pub fn remove_entry(_: &str) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn person(tag: &str, shell: &str) -> Person {
        let root = std::env::temp_dir().join(format!("lumen-path-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("home");
        let data = root.join("data");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        let exe = root.join("lumen-engine");
        std::fs::write(&exe, b"#!/bin/sh\n").unwrap();
        Person { home, shell: shell.into(), exe, mac: false, data }
    }

    #[test]
    fn it_says_the_file_first_then_adds_exactly_its_lines_and_takes_them_out() {
        let p = person("zsh", "zsh");
        std::fs::write(p.home.join(".zshrc"), "alias ll='ls -l'").unwrap();
        let s = state_for(&p);
        assert!(!s.on_path && !s.added);
        assert_eq!(s.file.as_deref(), Some("~/.zshrc"));
        assert!(s.lines.as_deref().unwrap().contains("$HOME/.local/bin"));
        // Nothing is written by looking.
        assert_eq!(std::fs::read_to_string(p.home.join(".zshrc")).unwrap(), "alias ll='ls -l'");
        let s = set_for(&p, true).unwrap();
        assert!(s.on_path && s.added, "{s:?}");
        let rc = std::fs::read_to_string(p.home.join(".zshrc")).unwrap();
        assert!(rc.starts_with("alias ll='ls -l'\n# Lumen Next") && rc.ends_with("# End of Lumen Next's lines\n"), "{rc}");
        assert_eq!(std::fs::read_link(p.home.join(".local/bin/lumen")).unwrap(), p.exe);
        // Twice is once.
        set_for(&p, true).unwrap();
        assert_eq!(std::fs::read_to_string(p.home.join(".zshrc")).unwrap(), rc);
        let s = set_for(&p, false).unwrap();
        assert!(!s.on_path && !s.added);
        assert_eq!(std::fs::read_to_string(p.home.join(".zshrc")).unwrap(), "alias ll='ls -l'\n");
        assert!(std::fs::symlink_metadata(p.home.join(".local/bin/lumen")).is_err());
    }

    #[test]
    fn a_file_that_already_puts_local_bin_on_path_is_left_alone() {
        let p = person("bash", "bash");
        let rc = "if [ -d \"$HOME/.local/bin\" ] ; then\n    PATH=\"$HOME/.local/bin:$PATH\"\nfi\n";
        std::fs::write(p.home.join(".profile"), rc).unwrap();
        let s = set_for(&p, true).unwrap();
        assert!(s.on_path && s.file.is_none(), "{s:?}");
        assert_eq!(std::fs::read_to_string(p.home.join(".profile")).unwrap(), rc);
        assert!(!std::fs::read_to_string(p.home.join(".bashrc")).unwrap_or_default().contains("Lumen"));
    }

    #[test]
    fn never_through_a_link_and_never_over_another_lumen() {
        let p = person("link", "zsh");
        let real = p.home.join("dotfiles-zshrc");
        std::fs::write(&real, "x\n").unwrap();
        std::os::unix::fs::symlink(&real, p.home.join(".zshrc")).unwrap();
        let e = set_for(&p, true).unwrap_err();
        assert!(e.contains("link to another file") && e.contains("export PATH"), "{e}");
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "x\n");
        let q = person("other", "zsh");
        std::fs::create_dir_all(q.home.join(".local/bin")).unwrap();
        std::fs::write(q.home.join(".local/bin/lumen"), b"someone else's").unwrap();
        assert!(set_for(&q, true).unwrap_err().contains("Another program named lumen"));
        assert_eq!(std::fs::read(q.home.join(".local/bin/lumen")).unwrap(), b"someone else's");
    }

    #[test]
    fn lines_she_changed_are_left_when_removing() {
        let p = person("changed", "bash");
        set_for(&p, true).unwrap();
        let f = p.home.join(".bashrc");
        let t = std::fs::read_to_string(&f).unwrap().replace("$PATH:$HOME", "$PATH:/opt/x:$HOME");
        std::fs::write(&f, &t).unwrap();
        assert!(set_for(&p, false).unwrap_err().contains("were changed"));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), t);
    }
}
