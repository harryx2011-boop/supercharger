//! Where the history ring is saved: `%ProgramData%\Supercharger\history`, one `<unix day>.bin` of
//! fixed records per day. Both folders get a protected SYSTEM + Administrators DACL. A folder that
//! already exists must be a real folder (not a junction or link) owned by SYSTEM or Administrators,
//! or nothing is saved: a harry process could pre-create it, as with the install root in install.rs.

use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use supercharge_core::protocol::Bucket;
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
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, READ_CONTROL, WRITE_DAC,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramData, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

use crate::history::{day_of, decode, encode, expired_files, KEEP_S, RECORD};

/// SYSTEM and Administrators full control, inherited by the day files; nothing inherited from above.
pub(crate) const DIR_SDDL: &str = "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";

pub struct Store {
    dir: PathBuf,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

impl Store {
    pub fn open() -> Result<Self, String> {
        let root = program_data()?.join("Supercharger");
        secure_dir(&root, DIR_SDDL)?;
        let dir = root.join("history");
        secure_dir(&dir, DIR_SDDL)?;
        Ok(Self { dir })
    }

    fn day_file(&self, day: u64) -> PathBuf {
        self.dir.join(format!("{day}.bin"))
    }

    fn names(&self) -> Vec<String> {
        std::fs::read_dir(&self.dir)
            .map(|rd| rd.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect())
            .unwrap_or_default()
    }

    /// The last 7 days, oldest first. A torn last record is cut off so later appends stay aligned.
    pub fn load(&self, now: u64) -> Vec<Bucket> {
        let cutoff = now.saturating_sub(KEEP_S);
        let mut days: Vec<u64> = self.names().iter().filter_map(|n| day_of(n)).filter(|d| (cutoff / 86_400..=now / 86_400).contains(d)).collect();
        days.sort_unstable();
        let mut out = Vec::new();
        for day in days {
            let path = self.day_file(day);
            let Ok(bytes) = std::fs::read(&path) else { continue };
            if bytes.len() % RECORD != 0 {
                if let Ok(f) = OpenOptions::new().write(true).open(&path) {
                    let _ = f.set_len((bytes.len() / RECORD * RECORD) as u64);
                }
            }
            out.extend(decode(&bytes).into_iter().filter(|s| (cutoff..=now).contains(&s.t)));
        }
        out.sort_by_key(|s| s.t);
        out
    }

    pub fn append(&self, s: &Bucket) -> io::Result<()> {
        OpenOptions::new().create(true).append(true).open(self.day_file(s.t / 86_400))?.write_all(&encode(s))
    }

    pub fn prune(&self, now: u64) {
        for name in expired_files(&self.names(), now) {
            let _ = std::fs::remove_file(self.dir.join(name));
        }
    }
}

/// From the shell's known-folder table, not the `ProgramData` environment variable.
pub(crate) fn program_data() -> Result<PathBuf, String> {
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

/// Creates `path` with `sddl`, or adopts it under the rule above and re-secures it with `sddl`.
pub(crate) fn secure_dir(path: &Path, sddl: &str) -> Result<(), String> {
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
            adopt(&wpath, sd).map_err(|why| format!("{shown} {why}; not saving there"))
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
    fn a_planted_folder_is_refused_and_a_system_one_is_adopted() {
        assert_eq!(may_adopt(FILE_ATTRIBUTE_DIRECTORY, true), Ok(()));
        assert!(may_adopt(FILE_ATTRIBUTE_DIRECTORY, false).is_err(), "harry-owned");
        assert!(may_adopt(FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT, true).is_err(), "junction");
        assert!(may_adopt(0, true).is_err(), "a file, not a folder");
    }

    #[test]
    fn secure_dir_takes_its_dacl_and_refuses_a_folder_harry_owns() {
        assert!(secure_dir(&std::env::temp_dir().join("sc-bad-sddl"), "not a dacl").unwrap_err().contains("bad folder DACL"));
        let dir = std::env::temp_dir().join(format!("sc-secure-dir-{}", std::process::id()));
        let _ = std::fs::remove_dir(&dir);
        // OW keeps the test's own user able to remove the folder afterwards.
        secure_dir(&dir, "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;OW)").unwrap();
        assert!(dir.is_dir());
        let again = secure_dir(&dir, "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;OW)");
        let _ = std::fs::remove_dir(&dir);
        if crate::token::own().is_some_and(|t| t.integrity >= crate::install::HIGH_RID) {
            assert_eq!(again, Ok(()), "an elevated run owns it as Administrators");
        } else {
            assert!(again.unwrap_err().contains("is not owned by SYSTEM or Administrators"));
        }
    }

    #[test]
    fn program_data_comes_from_the_known_folder_table_not_the_environment() {
        std::env::set_var("ProgramData", r"D:\planted");
        let p = program_data().unwrap();
        assert!(p.is_absolute() && p.ends_with("ProgramData") && !p.starts_with(r"D:\planted"), "{}", p.display());
    }
}
