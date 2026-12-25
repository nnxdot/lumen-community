//! A host's key pair (Ed25519): made once, kept in a file only its owner can read.

use std::{io, path::Path};

use ring::signature::{Ed25519KeyPair, KeyPair};

use crate::wire;

/// A host's key pair and the host id it gives.
pub struct HostKey {
    pair: Ed25519KeyPair,
    host_id: String,
}

impl std::fmt::Debug for HostKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HostKey({})", self.host_id)
    }
}

impl HostKey {
    /// A new key, kept only in memory.
    pub fn generate() -> io::Result<HostKey> {
        let pkcs8 = Self::new_pkcs8()?;
        Self::from_pkcs8(&pkcs8)
    }

    /// Reads the key from `path` (PKCS #8), or makes it there the first time, readable by this user only (0600 on
    /// Unix; on Windows an access list with this user alone, nothing inherited from the folder).
    pub fn load_or_make(path: &Path) -> io::Result<HostKey> {
        match std::fs::read(path) {
            Ok(bytes) if !bytes.is_empty() => {
                #[cfg(unix)]
                tighten(path)?;
                Self::from_pkcs8(&bytes)
            }
            Ok(_) => Err(io::Error::new(io::ErrorKind::InvalidData, "the relay key file is empty")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let pkcs8 = Self::new_pkcs8()?;
                write_private(path, &pkcs8)?;
                Self::from_pkcs8(&pkcs8)
            }
            Err(e) => Err(e),
        }
    }

    fn new_pkcs8() -> io::Result<Vec<u8>> {
        let rng = ring::rand::SystemRandom::new();
        Ok(Ed25519KeyPair::generate_pkcs8(&rng)
            .map_err(|_| io::Error::other("could not make a key"))?
            .as_ref()
            .to_vec())
    }

    fn from_pkcs8(bytes: &[u8]) -> io::Result<HostKey> {
        let pair = Ed25519KeyPair::from_pkcs8_maybe_unchecked(bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("not an Ed25519 key: {e}")))?;
        let host_id = wire::host_id_of(pair.public_key().as_ref());
        Ok(HostKey { pair, host_id })
    }

    /// The host id: the first 20 bytes of the SHA-256 of the public key, in base32 (32 characters).
    pub fn host_id(&self) -> &str {
        &self.host_id
    }

    /// The public key's 32 bytes.
    pub fn public_key(&self) -> &[u8] {
        self.pair.public_key().as_ref()
    }

    /// The answer to a relay's challenge, bound to the relay's name (its host as dialled, see
    /// [`wire::relay_name`]), so a relay cannot replay it to another.
    pub fn prove(&self, challenge: &[u8], relay_name: &str) -> wire::Proof {
        let msg = wire::proof_message(challenge, relay_name);
        wire::Proof { key: wire::b64(self.public_key()), sig: wire::b64(self.pair.sign(&msg).as_ref()), ticket: None }
    }
}

/// A key file someone made readable by others is made owner-only again.
#[cfg(unix)]
fn tighten(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(path)?.permissions().mode();
    if mode & 0o077 != 0 {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

/// Writes a new file readable by this user only, then moves it into place.
fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    {
        let mut f = create_private(&tmp)?;
        io::Write::write_all(&mut f, bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

/// A new file that only this user can read or change: mode 0600 on Unix; on Windows an access list of one entry,
/// this user with full control, protected so nothing comes from the folder. The same as the engine's
/// `util::create_private`.
fn create_private(path: &Path) -> io::Result<std::fs::File> {
    #[cfg(windows)]
    {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_made_once_and_kept_owner_only() {
        let dir = std::env::temp_dir().join(format!("lumen-relay-key-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("relay-key.der");
        let _ = std::fs::remove_file(&path);
        let a = HostKey::load_or_make(&path).unwrap();
        let b = HostKey::load_or_make(&path).unwrap();
        assert_eq!(a.host_id(), b.host_id());
        assert!(wire::is_base32(a.host_id(), wire::HOST_ID_LEN));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            HostKey::load_or_make(&path).unwrap();
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_proof_checks_out_and_a_changed_one_does_not() {
        let key = HostKey::generate().unwrap();
        let challenge = [7u8; wire::CHALLENGE_LEN];
        let proof = key.prove(&challenge, "relay.example");
        assert_eq!(wire::verify_proof(&challenge, &proof, &["relay.example"]).as_deref(), Some(key.host_id()));
        // The name is read as a host: case, a port and a trailing dot do not matter.
        assert!(wire::verify_proof(&challenge, &proof, &["other.example", "Relay.Example:443"]).is_some());
        assert!(wire::verify_proof(&[8u8; wire::CHALLENGE_LEN], &proof, &["relay.example"]).is_none());
        // Bound to the relay it was given to: another relay cannot use it.
        assert!(wire::verify_proof(&challenge, &proof, &["other.example"]).is_none());
        assert!(wire::verify_proof(&challenge, &proof, &[]).is_none());
        let other = HostKey::generate().unwrap();
        let forged = wire::Proof { key: wire::b64(other.public_key()), sig: proof.sig.clone(), ticket: None };
        assert!(wire::verify_proof(&challenge, &forged, &["relay.example"]).is_none());
    }
}
