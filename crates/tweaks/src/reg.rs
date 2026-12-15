//! Registry values under HKLM or HKCU (64-bit view). Keys are written as `HKLM\SOFTWARE\...`.

use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteKeyW, RegDeleteTreeW, RegDeleteValueW, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_ENUMERATE_SUB_KEYS, KEY_QUERY_VALUE, KEY_SET_VALUE, KEY_WOW64_64KEY, REG_DWORD,
    REG_OPTION_NON_VOLATILE, REG_QWORD, REG_SZ,
};

/// One registry value as read, or what to write. `Other` is a value of a type the catalog never
/// writes (binary, multi-string, ...): detected as "not the tweak" and never overwritten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Data {
    Absent,
    Dword(u32),
    Qword(u64),
    Sz(String),
    Other(u32),
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn split(key: &str) -> Result<(HKEY, &str), String> {
    match key.split_once('\\') {
        Some(("HKLM", rest)) => Ok((HKEY_LOCAL_MACHINE, rest)),
        Some(("HKCU", rest)) => Ok((HKEY_CURRENT_USER, rest)),
        _ => Err(format!("{key}: not an HKLM or HKCU key")),
    }
}

fn os(what: &str, code: u32) -> String {
    format!("{what}: {}", std::io::Error::from_raw_os_error(code as i32))
}

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}

fn open(key: &str, access: u32) -> Result<Option<Key>, String> {
    let (root, sub) = split(key)?;
    let mut h: HKEY = null_mut();
    let rc = unsafe { RegOpenKeyExW(root, wide(sub).as_ptr(), 0, access | KEY_WOW64_64KEY, &mut h) };
    match rc {
        ERROR_SUCCESS => Ok(Some(Key(h))),
        ERROR_FILE_NOT_FOUND => Ok(None),
        _ => Err(os(key, rc)),
    }
}

/// A missing key or value reads as `Absent`; any other failure (access denied) is an error.
pub fn read(key: &str, name: &str) -> Result<Data, String> {
    let Some(k) = open(key, KEY_QUERY_VALUE)? else { return Ok(Data::Absent) };
    let wname = wide(name);
    let (mut ty, mut size) = (0u32, 0u32);
    let rc = unsafe { RegQueryValueExW(k.0, wname.as_ptr(), null_mut(), &mut ty, null_mut(), &mut size) };
    match rc {
        ERROR_SUCCESS => {}
        ERROR_FILE_NOT_FOUND => return Ok(Data::Absent),
        _ => return Err(os(&format!(r"{key}\{name}"), rc)),
    }
    let mut buf = vec![0u8; size as usize + 2];
    let rc = unsafe { RegQueryValueExW(k.0, wname.as_ptr(), null_mut(), &mut ty, buf.as_mut_ptr(), &mut size) };
    if rc != ERROR_SUCCESS {
        return Err(os(&format!(r"{key}\{name}"), rc));
    }
    buf.truncate(size as usize);
    Ok(match ty {
        REG_DWORD if buf.len() == 4 => Data::Dword(u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]])),
        REG_QWORD if buf.len() == 8 => Data::Qword(u64::from_le_bytes(buf[..8].try_into().unwrap_or_default())),
        REG_SZ => {
            let units: Vec<u16> = buf.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
            let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
            Data::Sz(String::from_utf16_lossy(&units[..end]))
        }
        other => Data::Other(other),
    })
}

/// The names of the subkeys of `key`; a missing key has none.
pub fn subkeys(key: &str) -> Result<Vec<String>, String> {
    let Some(k) = open(key, KEY_ENUMERATE_SUB_KEYS)? else { return Ok(vec![]) };
    let mut names = vec![];
    for i in 0.. {
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        let rc = unsafe { RegEnumKeyExW(k.0, i, buf.as_mut_ptr(), &mut len, null_mut(), null_mut(), null_mut(), null_mut()) };
        match rc {
            ERROR_SUCCESS => names.push(String::from_utf16_lossy(&buf[..len as usize])),
            ERROR_NO_MORE_ITEMS => break,
            _ => return Err(os(key, rc)),
        }
    }
    Ok(names)
}

/// Sets the value (creating the key), or deletes it for `Absent` (already gone is fine).
pub fn write(key: &str, name: &str, data: &Data) -> Result<(), String> {
    let shown = format!(r"{key}\{name}");
    let wname = wide(name);
    if *data == Data::Absent {
        let Some(k) = open(key, KEY_SET_VALUE)? else { return Ok(()) };
        let rc = unsafe { RegDeleteValueW(k.0, wname.as_ptr()) };
        return if rc == ERROR_SUCCESS || rc == ERROR_FILE_NOT_FOUND { Ok(()) } else { Err(os(&shown, rc)) };
    }
    let (ty, bytes): (u32, Vec<u8>) = match data {
        Data::Dword(n) => (REG_DWORD, n.to_le_bytes().to_vec()),
        Data::Qword(n) => (REG_QWORD, n.to_le_bytes().to_vec()),
        Data::Sz(s) => (REG_SZ, wide(s).iter().flat_map(|u| u.to_le_bytes()).collect()),
        Data::Absent | Data::Other(_) => return Err(format!("{shown}: cannot write this value type")),
    };
    let (root, sub) = split(key)?;
    let mut h: HKEY = null_mut();
    let rc = unsafe {
        RegCreateKeyExW(root, wide(sub).as_ptr(), 0, null_mut(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE | KEY_WOW64_64KEY, null_mut(), &mut h, null_mut())
    };
    if rc != ERROR_SUCCESS {
        return Err(os(key, rc));
    }
    let k = Key(h);
    let rc = unsafe { RegSetValueExW(k.0, wname.as_ptr(), 0, ty, bytes.as_ptr(), bytes.len() as u32) };
    if rc == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(os(&shown, rc))
    }
}

/// Test helper: deletes `HKCU\Software\SuperchargerTest\<sub>` and everything under it. It can
/// reach nothing outside that one test key.
#[doc(hidden)]
pub fn delete_test_key(sub: &str) -> Result<(), String> {
    if sub.is_empty() || !sub.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("test key names are letters and digits".into());
    }
    let path = wide(&format!(r"Software\SuperchargerTest\{sub}"));
    let rc = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, path.as_ptr()) };
    if rc != ERROR_SUCCESS && rc != ERROR_FILE_NOT_FOUND {
        return Err(os("SuperchargerTest", rc));
    }
    // The parent goes once the last test's key is gone; still in use by another test is fine.
    let _ = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, wide(r"Software\SuperchargerTest").as_ptr()) };
    Ok(())
}
