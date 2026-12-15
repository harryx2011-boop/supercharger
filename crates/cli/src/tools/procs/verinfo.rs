//! Strings from a program's version resource: the app name the Task Manager groups by, and the
//! publisher of a startup entry. Reads the file's resource only; nothing is loaded or run.

use std::ffi::c_void;
use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// `FileDescription`, e.g. "Windows Explorer".
pub fn description(path: &str) -> Option<String> {
    string(path, "FileDescription")
}

/// `CompanyName`, e.g. "Microsoft Corporation".
pub fn company(path: &str) -> Option<String> {
    string(path, "CompanyName")
}

fn string(path: &str, key: &str) -> Option<String> {
    unsafe {
        let wpath = wide(path);
        let size = GetFileVersionInfoSizeW(wpath.as_ptr(), std::ptr::null_mut());
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        if GetFileVersionInfoW(wpath.as_ptr(), 0, size, block.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let query = |sub: &str| {
            let (mut ptr, mut len): (*mut c_void, u32) = (std::ptr::null_mut(), 0);
            (VerQueryValueW(block.as_ptr().cast(), wide(sub).as_ptr(), &mut ptr, &mut len) != 0 && !ptr.is_null() && len > 0).then_some((ptr, len))
        };
        // The file's own language first, then US English in Unicode and Windows-1252.
        let mut langs = vec![(0x0409u16, 0x04b0u16), (0x0409, 0x04e4)];
        if let Some((ptr, len)) = query(r"\VarFileInfo\Translation") {
            let pairs = std::slice::from_raw_parts(ptr as *const u16, len as usize / 2);
            langs.splice(0..0, pairs.as_chunks::<2>().0.iter().map(|&[lang, cp]| (lang, cp)));
        }
        langs.into_iter().find_map(|(lang, cp)| {
            let (ptr, len) = query(&format!(r"\StringFileInfo\{lang:04x}{cp:04x}\{key}"))?;
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(ptr as *const u16, len as usize));
            let s = s.trim_end_matches('\0').trim().to_string();
            (!s.is_empty()).then_some(s)
        })
    }
}

#[cfg(test)]
#[path = "tests/verinfo.rs"]
mod tests;
