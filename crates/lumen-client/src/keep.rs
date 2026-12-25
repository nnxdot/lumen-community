//! What a device keeps of a computer while it is away (docs/REMOTE.md, round 9): the offline copy and the outbox, two
//! files in a folder of the app's own.
//!
//! - **Written whole.** Each write goes to a new file that then takes the old one's place, so a copy or an outbox is
//!   never half written, even if the app stops in the middle.
//! - **This user's only.** The folder and its files are made readable by this user alone (on Unix; on Windows the
//!   app's own data folder already is).
//! - **Bounded.** The copy at most 6 MB, the outbox at most 2 MB: a bigger write is refused and the old file stays.
//! - **Removed with the computer.** [`Keep::clear`] takes the folder away: when the computer is forgotten, or removed
//!   the device.

use std::{
    io::Write,
    path::{Path, PathBuf},
};

/// The files kept, with the most each may hold.
pub const FILES: &[(&str, usize)] = &[("copy", 6 * 1024 * 1024), ("outbox", 2 * 1024 * 1024)];

/// Why a write was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum KeepError {
    /// Not one of [`FILES`].
    Unknown,
    /// Over the file's bound.
    TooBig,
    /// The disk refused it.
    Io(String),
}

impl std::fmt::Display for KeepError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeepError::Unknown => write!(f, "not a file this keeps"),
            KeepError::TooBig => write!(f, "bigger than this file may be"),
            KeepError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for KeepError {}

/// A folder of what a device keeps.
#[derive(Debug, Clone)]
pub struct Keep {
    dir: PathBuf,
}

fn bound(name: &str) -> Option<usize> {
    FILES.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

impl Keep {
    pub fn new(dir: impl Into<PathBuf>) -> Keep {
        Keep { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.json"))
    }

    /// What is kept under `name`, or `None` (none kept, not one of the files, or it could not be read).
    pub fn read(&self, name: &str) -> Option<String> {
        let most = bound(name)?;
        let text = std::fs::read_to_string(self.file(name)).ok()?;
        (text.len() <= most).then_some(text)
    }

    /// Keeps `text` under `name`, whole.
    pub fn write(&self, name: &str, text: &str) -> Result<(), KeepError> {
        let most = bound(name).ok_or(KeepError::Unknown)?;
        if text.len() > most {
            return Err(KeepError::TooBig);
        }
        let io = |e: std::io::Error| KeepError::Io(e.to_string());
        make_private_dir(&self.dir).map_err(io)?;
        let tmp = self.dir.join(format!("{name}.json.new"));
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp).map_err(io)?;
        f.write_all(text.as_bytes()).map_err(io)?;
        f.sync_all().map_err(io)?;
        drop(f);
        std::fs::rename(&tmp, self.file(name)).map_err(io)
    }

    /// Takes everything kept away.
    pub fn clear(&self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn make_private_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("lumen-keep-{tag}-{}-{}", std::process::id(), rand_tag()))
    }
    fn rand_tag() -> u64 {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() as u64
    }

    #[test]
    fn kept_whole_read_back_and_cleared() {
        let dir = tmp("whole").join("offline");
        let k = Keep::new(&dir);
        assert_eq!(k.read("copy"), None);
        k.write("copy", "{\"v\":1}").unwrap();
        k.write("outbox", "{\"v\":1,\"entries\":[]}").unwrap();
        assert_eq!(k.read("copy").as_deref(), Some("{\"v\":1}"));
        // A new write takes the old one's place whole; no new file is left beside it.
        k.write("copy", "{\"v\":1,\"at\":2}").unwrap();
        assert_eq!(k.read("copy").as_deref(), Some("{\"v\":1,\"at\":2}"));
        assert!(!dir.join("copy.json.new").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dir.join("copy.json")).unwrap().permissions().mode() & 0o777, 0o600);
            assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        }
        k.clear();
        assert!(!dir.exists());
        assert_eq!(k.read("outbox"), None);
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn only_its_own_files_and_never_over_their_bounds() {
        let dir = tmp("bounds");
        let k = Keep::new(&dir);
        assert_eq!(k.write("pairing", "{}"), Err(KeepError::Unknown));
        assert_eq!(k.write("../copy", "{}"), Err(KeepError::Unknown));
        assert_eq!(k.read("pairing"), None);
        k.write("outbox", "small").unwrap();
        let big = "x".repeat(2 * 1024 * 1024 + 1);
        assert_eq!(k.write("outbox", &big), Err(KeepError::TooBig));
        assert_eq!(k.read("outbox").as_deref(), Some("small"), "the old one stays");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
