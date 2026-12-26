//! Where the sign-ins of connected accounts are kept. They open the user's
//! accounts, so they are never logged, never handed to the page and, on
//! Windows, encrypted so that only this Windows user can read them. Elsewhere
//! the file is readable by its owner alone.

use std::io;
use std::path::PathBuf;

use serde::Serialize;
use serde::de::DeserializeOwned;

pub struct Vault {
    directory: PathBuf,
}

impl Vault {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.directory.join(format!("{name}.secret"))
    }

    /// `None` when nothing was saved, or it cannot be read on this account.
    pub fn load<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        let sealed = std::fs::read(self.file(name)).ok()?;
        serde_json::from_slice(&open(&sealed).ok()?).ok()
    }

    pub fn save(&self, name: &str, value: &impl Serialize) -> io::Result<()> {
        std::fs::create_dir_all(&self.directory)?;
        let sealed = seal(&serde_json::to_vec(value)?)?;
        let temporary = self.file(name).with_extension("secret.new");
        write_private(&temporary, &sealed)?;
        std::fs::rename(temporary, self.file(name))
    }

    pub fn remove(&self, name: &str) -> io::Result<()> {
        match std::fs::remove_file(self.file(name)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

#[cfg(unix)]
fn write_private(file: &std::path::Path, data: &[u8]) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true).mode(0o600);
    options.open(file)?.write_all(data)
}

#[cfg(not(unix))]
fn write_private(file: &std::path::Path, data: &[u8]) -> io::Result<()> {
    std::fs::write(file, data)
}

#[cfg(not(windows))]
fn seal(data: &[u8]) -> io::Result<Vec<u8>> {
    Ok(data.to_vec())
}

#[cfg(not(windows))]
fn open(data: &[u8]) -> io::Result<Vec<u8>> {
    Ok(data.to_vec())
}

#[cfg(windows)]
fn seal(data: &[u8]) -> io::Result<Vec<u8>> {
    protect(data, true)
}

#[cfg(windows)]
fn open(data: &[u8]) -> io::Result<Vec<u8>> {
    protect(data, false)
}

/// Windows' own encryption for the signed in user (DPAPI).
#[cfg(windows)]
fn protect(data: &[u8], encrypt: bool) -> io::Result<Vec<u8>> {
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(data.len()).map_err(io::Error::other)?,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    let flags = CRYPTPROTECT_UI_FORBIDDEN;
    // SAFETY: `input` points at `data`, which outlives the call and is only
    // read; the other pointers may be null; `output` is filled on success.
    let done = unsafe {
        if encrypt {
            CryptProtectData(&input, null(), null(), null(), null(), flags, &mut output)
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                flags,
                &mut output,
            )
        }
    };
    if done == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: on success Windows hands over `cbData` bytes at `pbData`, to be
    // released with `LocalFree`.
    unsafe {
        let copy = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Ok(copy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_secret_and_forgets_it() {
        let directory = std::env::temp_dir().join(format!("kaiser-vault-{}", std::process::id()));
        let vault = Vault::new(directory.clone());
        assert_eq!(vault.load::<String>("test"), None);
        vault.save("test", &"refresh-token-value").unwrap();
        assert_eq!(
            vault.load::<String>("test").as_deref(),
            Some("refresh-token-value")
        );
        #[cfg(windows)]
        {
            let stored = std::fs::read(directory.join("test.secret")).unwrap();
            assert!(!stored.windows(7).any(|w| w == b"refresh"));
        }
        vault.remove("test").unwrap();
        vault.remove("test").unwrap();
        assert_eq!(vault.load::<String>("test"), None);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
