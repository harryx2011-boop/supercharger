//! `%ProgramData%\Supercharger\undo`: SYSTEM and Administrators write, Users read. Same rule as
//! the service's history folder (`crates/service/src/store.rs`): a folder that already exists must
//! be a real folder (not a junction or link) owned by SYSTEM or Administrators, checked and
//! re-secured through one handle, or nothing is written.

use std::io;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, LocalFree, ERROR_ALREADY_EXISTS, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo, SetSecurityInfo, SDDL_REVISION_1, SE_FILE_OBJECT,
};
use windows_sys::Win32::Security::{
    GetSecurityDescriptorDacl, IsWellKnownSid, WinBuiltinAdministratorsSid, WinLocalSystemSid, DACL_SECURITY_INFORMATION,
    OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateDirectoryW, CreateFileW, GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, READ_CONTROL, WRITE_DAC,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramData, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

/// The service's own root DACL, so writing it again changes nothing for the service.
const ROOT_SDDL: &str = "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";
/// Plus Users read, so the unelevated app can show the history.
const UNDO_SDDL: &str = "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FR;;;BU)";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// From the shell's known-folder table, not the `ProgramData` environment variable.
pub fn program_data() -> Result<PathBuf, String> {
    unsafe {
        let mut p = null_mut();
        let hr = SHGetKnownFolderPath(&FOLDERID_ProgramData, KF_FLAG_DEFAULT as u32, null_mut(), &mut p);
        if hr != 0 || p.is_null() {
            CoTaskMemFree(p.cast());
            return Err(format!("cannot find ProgramData (0x{hr:08x})"));
        }
        let len = (0..).take_while(|&i| *p.add(i) != 0).count();
        let path = PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(p, len)));
        CoTaskMemFree(p.cast());
        Ok(path)
    }
}

/// `undo` path without touching anything (for unelevated reads).
pub fn data_root() -> Result<PathBuf, String> {
    Ok(program_data()?.join("Supercharger"))
}

/// `undo` path without touching anything (for unelevated reads).
pub fn undo_path() -> Result<PathBuf, String> {
    Ok(data_root()?.join("undo"))
}

/// Creates or adopts the root and the undo folder; returns the undo folder.
pub fn undo_dir() -> Result<PathBuf, String> {
    let root = data_root()?;
    secure_dir(&root, ROOT_SDDL)?;
    let dir = root.join("undo");
    secure_dir(&dir, UNDO_SDDL)?;
    Ok(dir)
}

/// The rule for a folder that already exists, on what one handle to the folder itself reports.
pub fn may_adopt(attributes: u32, owner_is_system_or_admins: bool) -> Result<(), &'static str> {
    if attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err("is a junction or link");
    }
    if attributes & FILE_ATTRIBUTE_DIRECTORY == 0 {
        return Err("is not a folder");
    }
    if !owner_is_system_or_admins {
        return Err("is not owned by SYSTEM or Administrators");
    }
    Ok(())
}

fn secure_dir(path: &Path, sddl: &str) -> Result<(), String> {
    let shown = path.display();
    let wpath = wide(&path.to_string_lossy());
    unsafe {
        let mut sd: PSECURITY_DESCRIPTOR = null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(wide(sddl).as_ptr(), SDDL_REVISION_1, &mut sd, null_mut()) == 0 {
            return Err(format!("bad folder DACL: {}", io::Error::last_os_error()));
        }
        let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
        let result = if CreateDirectoryW(wpath.as_ptr(), &sa) != 0 {
            Ok(())
        } else if GetLastError() == ERROR_ALREADY_EXISTS {
            adopt(&wpath, sd).map_err(|why| format!("{shown} {why}; not writing the undo log"))
        } else {
            Err(format!("create {shown}: {}", io::Error::last_os_error()))
        };
        LocalFree(sd);
        result
    }
}

/// Opens the folder itself, never what a link points to, then checks and re-secures it through
/// that one handle, so it cannot be swapped between the check and the DACL write.
unsafe fn adopt(wpath: &[u16], sd: PSECURITY_DESCRIPTOR) -> Result<(), String> {
    let h: HANDLE = CreateFileW(
        wpath.as_ptr(),
        READ_CONTROL | WRITE_DAC | FILE_READ_ATTRIBUTES,
        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        null_mut(),
        OPEN_EXISTING,
        FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
        null_mut(),
    );
    if h == INVALID_HANDLE_VALUE {
        return Err(format!("cannot be opened: {}", io::Error::last_os_error()));
    }
    let result = check_and_secure(h, sd);
    CloseHandle(h);
    result
}

unsafe fn check_and_secure(h: HANDLE, sd: PSECURITY_DESCRIPTOR) -> Result<(), String> {
    let mut info: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
    if GetFileInformationByHandle(h, &mut info) == 0 {
        return Err(format!("cannot be read: {}", io::Error::last_os_error()));
    }
    let (mut owner, mut owner_sd): (PSID, PSECURITY_DESCRIPTOR) = (null_mut(), null_mut());
    if GetSecurityInfo(h, SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION, &mut owner, null_mut(), null_mut(), null_mut(), &mut owner_sd) != 0 {
        return Err("has an unreadable owner".into());
    }
    let trusted = IsWellKnownSid(owner, WinLocalSystemSid) != 0 || IsWellKnownSid(owner, WinBuiltinAdministratorsSid) != 0;
    LocalFree(owner_sd);
    may_adopt(info.dwFileAttributes, trusted)?;
    let (mut present, mut dacl, mut defaulted) = (0, null_mut(), 0);
    if GetSecurityDescriptorDacl(sd, &mut present, &mut dacl, &mut defaulted) == 0
        || SetSecurityInfo(h, SE_FILE_OBJECT, DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION, null_mut(), null_mut(), dacl, null_mut()) != 0
    {
        return Err(format!("cannot be re-secured: {}", io::Error::last_os_error()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_planted_undo_folder_is_refused() {
        assert_eq!(may_adopt(FILE_ATTRIBUTE_DIRECTORY, true), Ok(()));
        assert!(may_adopt(FILE_ATTRIBUTE_DIRECTORY, false).is_err(), "harry-owned");
        assert!(may_adopt(FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT, true).is_err(), "junction");
        assert!(may_adopt(0, true).is_err(), "a file");
    }

    #[test]
    fn the_undo_folder_is_under_the_real_program_data() {
        let p = undo_path().unwrap();
        assert!(p.is_absolute() && p.ends_with(r"Supercharger\undo"), "{}", p.display());
    }
}
