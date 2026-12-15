//! Credential vault (AI plan "Tokens"): one JSON blob per provider, encrypted with DPAPI for this
//! Windows user (CryptProtectData, user scope) in `%APPDATA%\Supercharger\vault\`. An unreadable
//! blob reads as "signed out", so a broken vault never blocks the API-key path.

use serde::{de::DeserializeOwned, Serialize};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

pub fn dir() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Supercharger").join("vault")
}

fn crypt(data: &[u8], protect: bool) -> Result<Vec<u8>, String> {
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr().cast_mut() };
    let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    let ok = unsafe {
        if protect {
            CryptProtectData(&input, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&input, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        }
    };
    if ok == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let bytes = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
    unsafe { LocalFree(out.pbData.cast()) };
    Ok(bytes)
}

fn file(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.bin"))
}

pub fn load<T: DeserializeOwned>(dir: &Path, name: &str) -> Option<T> {
    let sealed = std::fs::read(file(dir, name)).ok()?;
    serde_json::from_slice(&crypt(&sealed, false).ok()?).ok()
}

/// Writes through a temp file and a rename, so a crash mid-write never leaves half a blob.
pub fn save<T: Serialize>(dir: &Path, name: &str, value: &T) -> Result<(), String> {
    let sealed = crypt(&serde_json::to_vec(value).map_err(|e| e.to_string())?, true)?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{name}.bin.tmp"));
    std::fs::write(&tmp, sealed).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, file(dir, name)).map_err(|e| e.to_string())
}

pub fn remove(dir: &Path, name: &str) {
    let _ = std::fs::remove_file(file(dir, name));
}

#[cfg(test)]
#[path = "tests/vault.rs"]
mod tests;
