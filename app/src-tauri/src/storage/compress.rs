//! NTFS compression per folder (plan Q71): FSCTL_SET_COMPRESSION on every file and folder under
//! a root (folders too, so new files inherit it), unelevated, on files the user can write.
//! The result is the change in bytes on disk (`GetCompressedFileSizeW`), before minus after.

use super::jobs::Progress;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetCompressedFileSizeW, COMPRESSION_FORMAT_DEFAULT, COMPRESSION_FORMAT_NONE, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE, INVALID_FILE_SIZE, OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::FSCTL_SET_COMPRESSION;

const REPARSE: u32 = 0x400;

fn wide(p: &Path) -> Vec<u16> {
    p.display().to_string().encode_utf16().chain([0]).collect()
}

/// Bytes the file takes on disk now (compressed size when compressed).
pub fn on_disk(p: &Path) -> u64 {
    let mut high = 0u32;
    let low = unsafe { GetCompressedFileSizeW(wide(p).as_ptr(), &mut high) };
    if low == INVALID_FILE_SIZE && std::io::Error::last_os_error().raw_os_error() != Some(0) {
        return 0;
    }
    (u64::from(high) << 32) | u64::from(low)
}

pub fn set_compression(p: &Path, on: bool) -> Result<(), String> {
    unsafe {
        let h = CreateFileW(
            wide(p).as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            std::ptr::null_mut(),
        );
        if h == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let format: u16 = if on { COMPRESSION_FORMAT_DEFAULT } else { COMPRESSION_FORMAT_NONE };
        let mut ret = 0u32;
        let ok = DeviceIoControl(h, FSCTL_SET_COMPRESSION, (&format as *const u16).cast(), 2, std::ptr::null_mut(), 0, &mut ret, std::ptr::null_mut());
        let err = std::io::Error::last_os_error();
        CloseHandle(h);
        if ok == 0 { Err(err.to_string()) } else { Ok(()) }
    }
}

/// Compresses (or decompresses) everything under `root`, skipping links. Returns
/// `{ok, savedBytes, failed}`; savedBytes is negative when turning compression off grows files.
pub fn compress_tree(root: &Path, on: bool, p: &Progress) -> Result<serde_json::Value, String> {
    let (mut saved, mut failed) = (0i64, 0u64);
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if p.cancelled() {
            return Err("cancelled".into());
        }
        if set_compression(&dir, on).is_err() {
            failed += 1;
        }
        p.at(&dir);
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.file_attributes() & REPARSE != 0 {
                continue;
            }
            let path = e.path();
            if m.is_dir() {
                stack.push(path);
                continue;
            }
            let before = on_disk(&path);
            if set_compression(&path, on).is_err() {
                failed += 1;
                continue;
            }
            saved += before as i64 - on_disk(&path) as i64;
            p.add(1, m.len());
        }
    }
    Ok(serde_json::json!({ "ok": failed == 0, "savedBytes": saved, "failed": failed }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::walk::tests::scratch;

    #[test]
    fn compressing_a_temp_folder_saves_bytes_and_off_gives_them_back() {
        let d = scratch("compress");
        fs::create_dir_all(d.join("sub")).unwrap();
        fs::write(d.join("zeros.bin"), vec![0u8; 1 << 20]).unwrap();
        fs::write(d.join(r"sub\text.txt"), "supercharger ".repeat(40_000)).unwrap();
        let v = compress_tree(&d, true, &Progress::default()).unwrap();
        assert_eq!(v["ok"], true, "{v}");
        let saved = v["savedBytes"].as_i64().unwrap();
        assert!(saved > 512 * 1024, "saved {saved}");
        assert!(on_disk(&d.join("zeros.bin")) < 1 << 20);
        let back = compress_tree(&d, false, &Progress::default()).unwrap();
        assert!(back["savedBytes"].as_i64().unwrap() < 0, "{back}");
        assert_eq!(on_disk(&d.join("zeros.bin")), 1 << 20);
        let _ = fs::remove_dir_all(&d);
    }
}
