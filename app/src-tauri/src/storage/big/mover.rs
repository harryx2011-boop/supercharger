//! Moving a big folder to another drive and back (plan 2026-11-09-v0.3, goal 8): copy, verify
//! every file and byte arrived, record the move, then switch. A tool with its own folder setting
//! (Ollama, Hugging Face, LM Studio) is pointed at the new place; anything else (a game) keeps
//! its old path as a junction to the new one, made on the emptied folder itself so no write to
//! the parent folder (Program Files) is needed. Only after the switch is the old copy removed.
//! A copy goes only into a missing or empty folder, and a failed move removes only what it made.

use super::super::jobs::Progress;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_WRITE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::{FSCTL_DELETE_REPARSE_POINT, FSCTL_SET_REPARSE_POINT};

const REPARSE: u32 = 0x400;
/// IO_REPARSE_TAG_MOUNT_POINT: a directory junction.
const MOUNT_POINT: u32 = 0xA000_0003;

/// Points a tool's own setting at a folder; `None` means the old path becomes a junction.
pub type Switch<'a> = Option<&'a dyn Fn(&Path) -> Result<(), String>>;

/// `(files, bytes)` under `dir`; a link inside makes the folder unsafe to copy.
pub fn stats(dir: &Path) -> Result<(u64, u64), String> {
    let (mut files, mut bytes, mut stack) = (0, 0, vec![dir.to_path_buf()]);
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).map_err(|e| format!("cannot read {}: {e}", d.display()))? {
            let e = e.map_err(|e| e.to_string())?;
            // The entry's own metadata from the listing: a link inside is seen, not followed.
            let m = e.metadata().map_err(|e| e.to_string())?;
            if m.file_attributes() & REPARSE != 0 {
                return Err(format!("{} holds a link ({}), so Supercharger leaves it where it is", dir.display(), e.path().display()));
            }
            if m.is_dir() {
                stack.push(e.path());
            } else {
                files += 1;
                bytes += m.len();
            }
        }
    }
    Ok((files, bytes))
}

/// Copies `from` into `to`, noting in `made` every folder and file it creates.
fn copy_tree(from: &Path, to: &Path, p: &Progress, made: &mut Vec<PathBuf>) -> Result<(), String> {
    if !to.is_dir() {
        fs::create_dir(to).map_err(|e| format!("cannot create {}: {e}", to.display()))?;
        made.push(to.to_path_buf());
    }
    for e in fs::read_dir(from).map_err(|e| format!("cannot read {}: {e}", from.display()))? {
        if p.cancelled() {
            return Err("cancelled".into());
        }
        let e = e.map_err(|e| e.to_string())?;
        let (src, dest) = (e.path(), to.join(e.file_name()));
        if e.file_type().map_err(|e| e.to_string())?.is_dir() {
            copy_tree(&src, &dest, p, made)?;
        } else {
            p.at(&src);
            made.push(dest.clone());
            let n = fs::copy(&src, &dest).map_err(|e| format!("cannot copy {}: {e}", src.display()))?;
            p.add(1, n);
        }
    }
    Ok(())
}

fn copy_checked(from: &Path, to: &Path, want: (u64, u64), p: &Progress, made: &mut Vec<PathBuf>) -> Result<(), String> {
    if let Some(up) = to.parent() {
        fs::create_dir_all(up).map_err(|e| format!("cannot create {}: {e}", up.display()))?;
    }
    copy_tree(from, to, p, made)?;
    let got = stats(to)?;
    if got == want { Ok(()) } else { Err(format!("the copy has {} of {} files; nothing was switched", got.0, want.0)) }
}

/// `dir` is missing or an empty folder, so a copy into it holds only what the move made.
fn vacant(dir: &Path) -> bool {
    fs::read_dir(dir).map_or_else(|e| e.kind() == std::io::ErrorKind::NotFound, |mut d| d.next().is_none())
}

/// The folder being left still holds what was copied: a tool that wrote there meanwhile keeps it.
// ponytail: a file written between this recount and the removal is still lost; a game or tool
// that is running is refused before the move, so that window is milliseconds of an idle folder.
fn unchanged(dir: &Path, want: (u64, u64)) -> Result<(), String> {
    if stats(dir)? == want { Ok(()) } else { Err(format!("files in {} changed during the copy, so nothing was switched; close what writes there and try again", dir.display())) }
}

/// Empties `dir` but keeps the folder itself.
fn clear(dir: &Path) -> Result<(), String> {
    for e in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let path = e.map_err(|e| e.to_string())?.path();
        let r = if fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()) { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
        r.map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

/// Removes what a copy made, newest first; a folder that holds anything else stays.
fn remove_made(made: &[PathBuf]) {
    for p in made.iter().rev() {
        let _ = if fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()) { fs::remove_dir(p) } else { fs::remove_file(p) };
    }
}

fn is_link(dir: &Path) -> bool {
    fs::symlink_metadata(dir).is_ok_and(|m| m.file_attributes() & REPARSE != 0)
}

fn reparse(dir: &Path, code: u32, buf: &[u8]) -> Result<(), String> {
    let w: Vec<u16> = dir.display().to_string().encode_utf16().chain([0]).collect();
    unsafe {
        let h = CreateFileW(w.as_ptr(), GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, std::ptr::null_mut());
        if h == INVALID_HANDLE_VALUE {
            return Err(format!("cannot open {}: {}", dir.display(), std::io::Error::last_os_error()));
        }
        let mut ret = 0u32;
        let ok = DeviceIoControl(h, code, buf.as_ptr().cast(), buf.len() as u32, std::ptr::null_mut(), 0, &mut ret, std::ptr::null_mut());
        let err = std::io::Error::last_os_error();
        CloseHandle(h);
        if ok == 0 { Err(format!("{}: {err}", dir.display())) } else { Ok(()) }
    }
}

/// Turns the empty folder `dir` into a junction to `target` (REPARSE_DATA_BUFFER, mount point).
fn make_junction(dir: &Path, target: &Path) -> Result<(), String> {
    let sub: Vec<u16> = format!(r"\??\{}", target.display()).encode_utf16().collect();
    let print: Vec<u16> = target.display().to_string().encode_utf16().collect();
    let names = (sub.len() + print.len() + 2) * 2;
    let mut b = Vec::with_capacity(16 + names);
    b.extend(MOUNT_POINT.to_le_bytes());
    for n in [8 + names, 0, 0, sub.len() * 2, (sub.len() + 1) * 2, print.len() * 2] {
        b.extend((n as u16).to_le_bytes());
    }
    for c in sub.iter().chain(&[0]).chain(&print).chain(&[0]) {
        b.extend(c.to_le_bytes());
    }
    reparse(dir, FSCTL_SET_REPARSE_POINT, &b)
}

fn remove_junction(dir: &Path) -> Result<(), String> {
    let mut b = MOUNT_POINT.to_le_bytes().to_vec();
    b.extend([0u8; 4]);
    reparse(dir, FSCTL_DELETE_REPARSE_POINT, &b)
}

/// What the junction step failing says: the data is already at `to`, and the way back.
fn link_failed(from: &Path, to: &Path, e: &str) -> String {
    format!("moved to {}, but the link back at {} could not be made: {e}. Use Move back to restore the folder", to.display(), from.display())
}

pub fn move_to(from: &Path, to: &Path, switch: Switch, record: &dyn Fn() -> Result<(), String>, p: &Progress) -> Result<(), String> {
    if !vacant(to) {
        return Err(format!("{} must be a new or empty folder", to.display()));
    }
    let want = stats(from)?;
    p.total(want.1);
    let mut made = vec![];
    let copied = copy_checked(from, to, want, p, &mut made);
    let undo_copy = |e: String| {
        remove_made(&made);
        e
    };
    copied.map_err(undo_copy)?;
    let left = |e: String| format!("moved to {}, but the old copy in {} could not all be removed: {e}", to.display(), from.display());
    match switch {
        Some(set) => {
            set(to).map_err(undo_copy)?;
            if let Err(e) = unchanged(from, want).and_then(|()| record()) {
                let _ = set(from);
                return Err(undo_copy(e));
            }
            fs::remove_dir_all(from).map_err(|e| left(e.to_string()))
        }
        None => {
            unchanged(from, want).and_then(|()| record()).map_err(undo_copy)?;
            clear(from).map_err(left)?;
            make_junction(from, to).map_err(|e| link_failed(from, to, &e))
        }
    }
}

/// Undoes `move_to(from, to)`; `forget` drops the record once everything is back. Files that
/// reached `from` since the move are never copied over or deleted: the move back is refused.
pub fn move_back(from: &Path, to: &Path, switch: Switch, forget: &dyn Fn() -> Result<(), String>, p: &Progress) -> Result<(), String> {
    let want = stats(to)?;
    p.total(want.1);
    let unlinked = switch.is_none() && is_link(from);
    if unlinked {
        remove_junction(from)?;
    }
    if !vacant(from) {
        return Err(format!("{} has files in it again, so both copies were left as they are; move those files out, then try again", from.display()));
    }
    let mut made = vec![];
    let copied = copy_checked(to, from, want, p, &mut made);
    let undo_copy = |e: String| {
        remove_made(&made);
        if unlinked {
            let _ = make_junction(from, to);
        }
        e
    };
    copied.map_err(undo_copy)?;
    if let Some(set) = switch {
        set(from).map_err(undo_copy)?;
    }
    if let Err(e) = unchanged(to, want).and_then(|()| forget()) {
        if let Some(set) = switch {
            let _ = set(to);
        }
        return Err(undo_copy(e));
    }
    fs::remove_dir_all(to).map_err(|e| format!("back in {}, but the copy in {} could not all be removed: {e}", from.display(), to.display()))
}

#[cfg(test)]
#[path = "tests/mover.rs"]
mod tests;
