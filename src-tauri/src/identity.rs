//! OS-managed storage only. Never substitute a fresh identity when a stored key fails to open.
use anyhow::{Result, ensure};
use std::path::Path;
use zeroize::Zeroizing;

#[cfg(windows)]
fn protect(data: &[u8], encrypt: bool) -> Result<Zeroizing<Vec<u8>>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
    };
    use zeroize::Zeroize;
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len().try_into()?,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    // SAFETY: DPAPI reads input during the call and returns an independent LocalAlloc buffer.
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let bytes = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let copy = Zeroizing::new(bytes.to_vec());
        bytes.zeroize();
        LocalFree(out.pbData.cast());
        Ok(copy)
    }
}
#[cfg(windows)]
pub fn load(dir: &Path) -> Result<Zeroizing<[u8; 32]>> {
    use std::{fs, io::Write};
    let path = dir.join("identity.dpapi");
    if path.try_exists()? {
        let raw = protect(&fs::read(path)?, false)?;
        return Ok(Zeroizing::new(raw.as_slice().try_into()?));
    }
    ensure!(!dir.join("devices.json").exists(), "missing key");
    let key = Zeroizing::new(relayleaf_core::new_secret());
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(&protect(&key[..], true)?)?;
    file.as_file().sync_all()?;
    file.persist_noclobber(&path)?;
    Ok(key)
}
#[cfg(target_os = "macos")]
pub fn load(dir: &Path) -> Result<Zeroizing<[u8; 32]>> {
    use security_framework::passwords::*;
    const SVC: &str = "app.relayleaf.desktop";
    match get_generic_password(SVC, "identity") {
        Ok(bytes) => Ok(Zeroizing::new(Zeroizing::new(bytes).as_slice().try_into()?)),
        Err(e) if e.code() == -25300 => {
            ensure!(!dir.join("devices.json").exists(), "missing key");
            let key = Zeroizing::new(relayleaf_core::new_secret());
            set_generic_password(SVC, "identity", &key[..])?;
            Ok(key)
        }
        Err(e) => Err(e.into()),
    }
}
#[cfg(all(unix, not(target_os = "macos")))]
pub fn load(dir: &Path) -> Result<Zeroizing<[u8; 32]>> {
    use std::{fs, io::Write, os::unix::fs::OpenOptionsExt};
    let path = dir.join("identity.key");
    if path.try_exists()? {
        return Ok(Zeroizing::new(
            Zeroizing::new(fs::read(path)?).as_slice().try_into()?,
        ));
    }
    ensure!(!dir.join("devices.json").exists(), "missing key");
    let key = Zeroizing::new(relayleaf_core::new_secret());
    fs::OpenOptions::new()
        .mode(0o600)
        .write(true)
        .create_new(true)
        .open(path)?
        .write_all(&key[..])?;
    Ok(key)
}
#[cfg(all(test, windows))]
#[test]
fn identity_roundtrip() {
    let tmp = tempfile::TempDir::new().unwrap();
    let a = load(tmp.path()).unwrap();
    assert_eq!(a, load(tmp.path()).unwrap());
    let file = tmp.path().join("identity.dpapi");
    let raw = std::fs::read(&file).unwrap();
    assert!(!raw.windows(32).any(|p| p == a.as_slice()));
    std::fs::write(file, "broken").unwrap();
    assert!(load(tmp.path()).is_err());
}
