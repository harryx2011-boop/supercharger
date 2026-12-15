//! Shell calls for the Storage tab: Recycle Bin size and emptying, sending files to the Recycle
//! Bin, moving a folder's contents, and reading or setting a known folder's path.
//! Deleting user files only ever uses FOF_ALLOWUNDO (Recycle Bin), with FOF_WANTNUKEWARNING so
//! Windows asks before anything would be destroyed instead of recycled (Q90).

use std::path::{Path, PathBuf};
use windows_sys::core::GUID;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{
    SHEmptyRecycleBinW, SHFileOperationW, SHGetKnownFolderPath, SHQueryRecycleBinW, SHSetKnownFolderPath, FOF_ALLOWUNDO, FOF_NOCONFIRMATION,
    FOF_NOCONFIRMMKDIR, FOF_SILENT, FOF_WANTNUKEWARNING, FO_DELETE, FO_MOVE, KF_FLAG_DEFAULT, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI,
    SHERB_NOSOUND, SHFILEOPSTRUCTW, SHQUERYRBINFO,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// A double-NUL-terminated list, as SHFileOperationW wants.
fn wide_list(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0, 0]).collect()
}

/// Bytes in the Recycle Bin across all drives.
pub fn recycle_bin_bytes() -> u64 {
    let mut info = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    let hr = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
    if hr == 0 { info.i64Size.max(0) as u64 } else { 0 }
}

/// Empties the Recycle Bin on every drive, without the shell's own prompt (the UI confirms).
pub fn empty_recycle_bin() -> Result<(), String> {
    let hr = unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) };
    // S_OK, or E_UNEXPECTED (0x8000FFFF) when the bin is already empty.
    if hr == 0 || hr as u32 == 0x8000_FFFF { Ok(()) } else { Err(format!("could not empty the Recycle Bin (0x{:08X})", hr as u32)) }
}

fn file_op(func: u32, from: &str, to: Option<&Path>, flags: u32) -> Result<(), String> {
    let from = wide_list(from);
    let to = to.map(|t| wide_list(&t.display().to_string()));
    let mut op = SHFILEOPSTRUCTW {
        wFunc: func,
        pFrom: from.as_ptr(),
        pTo: to.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
        fFlags: flags as u16,
        ..Default::default()
    };
    let code = unsafe { SHFileOperationW(&mut op) };
    if op.fAnyOperationsAborted != 0 {
        return Err("cancelled".into());
    }
    if code == 0 { Ok(()) } else { Err(format!("the shell refused (code 0x{code:X})")) }
}

/// Sends one file or folder to the Recycle Bin (never a permanent delete without Windows asking).
pub fn recycle(path: &Path) -> Result<(), String> {
    file_op(FO_DELETE, &path.display().to_string(), None, FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_SILENT)
}

/// Moves everything inside `from` into `to` (created when missing), across drives too. Name
/// clashes are left to the shell's own prompt rather than overwritten.
pub fn move_contents(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("cannot create {}: {e}", to.display()))?;
    if std::fs::read_dir(from).map_or(true, |mut d| d.next().is_none()) {
        return Ok(()); // nothing to move (the shell errors on a wildcard that matches nothing)
    }
    file_op(FO_MOVE, &from.join("*").display().to_string(), Some(to), FOF_NOCONFIRMMKDIR | FOF_ALLOWUNDO)
}

pub fn known_folder(id: &GUID) -> Option<PathBuf> {
    let mut p = std::ptr::null_mut();
    unsafe {
        let hr = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT as u32, std::ptr::null_mut(), &mut p);
        let out = (hr == 0 && !p.is_null()).then(|| {
            let len = (0..).take_while(|&i| *p.add(i) != 0).count();
            PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(p, len)))
        });
        CoTaskMemFree(p as _);
        out
    }
}

pub fn set_known_folder(id: &GUID, path: &Path) -> Result<(), String> {
    let w = wide(&path.display().to_string());
    let hr = unsafe { SHSetKnownFolderPath(id, 0, std::ptr::null_mut(), w.as_ptr()) };
    if hr == 0 { Ok(()) } else { Err(format!("Windows would not move the folder (0x{:08X})", hr as u32)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::walk::tests::scratch;
    use std::fs;
    use windows_sys::Win32::UI::Shell::FOLDERID_Downloads;

    #[test]
    fn move_contents_moves_files_and_folders_between_temp_dirs() {
        let (a, b) = (scratch("move-a"), scratch("move-b").join("inner"));
        fs::create_dir_all(a.join("sub")).unwrap();
        fs::write(a.join("one.txt"), b"1").unwrap();
        fs::write(a.join(r"sub\two.txt"), b"2").unwrap();
        move_contents(&a, &b).unwrap();
        assert_eq!(fs::read(b.join(r"sub\two.txt")).unwrap(), b"2");
        assert_eq!(fs::read_dir(&a).unwrap().count(), 0);
        move_contents(&a, &b).unwrap(); // empty source: nothing to do
        let _ = fs::remove_dir_all(&a);
        let _ = fs::remove_dir_all(b.parent().unwrap());
    }

    #[test]
    fn recycle_sends_a_temp_file_to_the_bin_and_reads_back() {
        let d = scratch("recycle");
        let f = d.join("supercharge-test-recycle.txt");
        fs::write(&f, b"x").unwrap();
        recycle(&f).unwrap();
        assert!(!f.exists());
        let _ = fs::remove_dir_all(&d);
        assert!(known_folder(&FOLDERID_Downloads).is_some_and(|p| p.is_dir()));
        println!("recycle bin {} MB", recycle_bin_bytes() >> 20);
    }
}
