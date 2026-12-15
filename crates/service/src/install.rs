//! Install and uninstall (threat model R2, R3). Run from an elevated shell. Copies the service and CLI
//! into Program Files, records the allowed user's SID in an admin-only HKLM key, registers the service.

use std::ffi::OsString;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use windows_service::service::{ServiceAccess, ServiceErrorControl, ServiceInfo, ServiceStartType, ServiceState, ServiceType};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegGetValueW, RegSetValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_SET_VALUE,
    REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
};

use crate::service::NAME;

const KEY: &str = r"SOFTWARE\Supercharger";
/// The key used before 1.0.0; read as a fallback (audit supercharge-security-8).
const OLD_KEY: &str = r"SOFTWARE\Supercharge";
const SID_VALUE: &str = "AllowedUserSid";
/// The product folder under Program Files; the installer's `productName` (renamed from Supercharge 2026-11-07).
const INSTALL_DIR: &str = "Supercharger";
const SERVICE_EXE: &str = "supercharge-service.exe";
const CLI_EXE: &str = "supercharge-cli.exe";
/// `SECURITY_MANDATORY_HIGH_RID`: an elevated process.
pub const HIGH_RID: u32 = 0x3000;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// The Program Files folder from HKLM, which only admins can write. Never the `ProgramFiles`
/// environment variable: a user variable of that name would override it in an elevated shell.
fn program_files() -> Result<PathBuf, String> {
    let key = r"SOFTWARE\Microsoft\Windows\CurrentVersion";
    let mut buf = [0u16; 260];
    let mut len = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, wide(key).as_ptr(), wide("ProgramFilesDir").as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut len)
    };
    if status != 0 {
        return Err(format!(r"cannot read HKLM\{key}\ProgramFilesDir (error {status})"));
    }
    Ok(PathBuf::from(String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)])))
}

/// A junction or symlink could point the SYSTEM binary at a user-writable folder.
fn is_reparse_point(path: &Path) -> bool {
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
}

/// R2: the only binary the service may be registered with. Never a user-writable build folder.
pub fn is_install_path(exe: &Path, program_files: &Path) -> bool {
    let want = program_files.join(INSTALL_DIR).join(SERVICE_EXE);
    exe.as_os_str().to_string_lossy().eq_ignore_ascii_case(&want.to_string_lossy())
}

fn read_sid(key: &str) -> Option<String> {
    let mut buf = [0u16; 256];
    let mut len = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, wide(key).as_ptr(), wide(SID_VALUE).as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut len)
    };
    (status == 0).then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
}

/// The SID recorded at install. Only admins can write the key.
pub fn allowed_sid() -> Result<String, String> {
    read_sid(KEY).or_else(|| read_sid(OLD_KEY)).ok_or_else(|| format!(r"HKLM\{KEY}\{SID_VALUE} missing; reinstall"))
}

/// The user signed in at the console, so a standard user who approves UAC with another admin's
/// credentials still gets a pipe that their own app can reach (audit supercharge-security-8).
fn interactive_sid() -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows_sys::Win32::System::Threading::{GetCurrentProcessId, OpenProcessToken};
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    unsafe {
        let mut mine = 0u32;
        ProcessIdToSessionId(GetCurrentProcessId(), &mut mine);
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            return None;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = None;
        let mut more = Process32FirstW(snap, &mut entry) != 0;
        while more {
            let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            let is_explorer = String::from_utf16_lossy(&entry.szExeFile[..end]).eq_ignore_ascii_case("explorer.exe");
            if is_explorer {
                let mut session = 0u32;
                if ProcessIdToSessionId(entry.th32ProcessID, &mut session) != 0 && session == mine {
                    let proc = windows_sys::Win32::System::Threading::OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.th32ProcessID);
                    if !proc.is_null() {
                        let mut token = null_mut();
                        if OpenProcessToken(proc, windows_sys::Win32::Security::TOKEN_QUERY, &mut token) != 0 {
                            found = crate::token::identity(token).map(|i| i.sid);
                            CloseHandle(token);
                        }
                        CloseHandle(proc);
                    }
                    if found.is_some() {
                        break;
                    }
                }
            }
            more = Process32NextW(snap, &mut entry) != 0;
        }
        CloseHandle(snap);
        found
    }
}

fn set_allowed_sid(sid: &str) -> Result<(), String> {
    let mut key: HKEY = null_mut();
    let status = unsafe {
        RegCreateKeyExW(HKEY_LOCAL_MACHINE, wide(KEY).as_ptr(), 0, null_mut(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, null_mut(), &mut key, null_mut())
    };
    if status != 0 {
        return Err(format!(r"cannot create HKLM\{KEY} (error {status})"));
    }
    let data = wide(sid);
    let status = unsafe { RegSetValueExW(key, wide(SID_VALUE).as_ptr(), 0, REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32) };
    unsafe { RegCloseKey(key) };
    if status != 0 {
        return Err(format!("cannot write {SID_VALUE} (error {status})"));
    }
    Ok(())
}

pub fn install() -> Result<(), String> {
    let me = crate::token::own().ok_or("cannot read this process's token")?;
    if me.integrity < HIGH_RID {
        return Err("install needs an elevated (Run as administrator) shell".into());
    }
    let here = std::env::current_exe().map_err(|e| e.to_string())?;
    let from = here.parent().ok_or("no folder for this exe")?;
    let root = program_files()?;
    let dir = root.join(INSTALL_DIR);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    if is_reparse_point(&root) || is_reparse_point(&dir) {
        return Err(format!("refusing to install: {} is a link", dir.display()));
    }
    for exe in [SERVICE_EXE, CLI_EXE] {
        std::fs::copy(from.join(exe), dir.join(exe)).map_err(|e| format!("copy {exe}: {e}"))?;
    }
    let exe = dir.join(SERVICE_EXE);
    if !is_install_path(&exe, &root) {
        return Err(format!("refusing to register {}", exe.display()));
    }
    // ProgramData moved from Supercharge to Supercharger in 1.0.0: keep the old data.
    let base = crate::store::program_data()?;
    let (old_data, new_data) = (base.join("Supercharge"), base.join("Supercharger"));
    if old_data.is_dir() && !new_data.exists() {
        std::fs::rename(&old_data, &new_data).map_err(|e| format!("cannot move {} to {}: {e}", old_data.display(), new_data.display()))?;
    }
    let sid = interactive_sid().unwrap_or_else(|| me.sid.clone());
    set_allowed_sid(&sid)?;

    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CREATE_SERVICE).map_err(|e| e.to_string())?;
    let info = ServiceInfo {
        name: OsString::from(NAME),
        display_name: OsString::from("Supercharger"),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: exe,
        launch_arguments: vec![OsString::from("run")],
        dependencies: vec![],
        account_name: None,
        account_password: None,
    };
    let service = manager.create_service(&info, ServiceAccess::START | ServiceAccess::QUERY_STATUS).map_err(|e| format!("create service: {e}"))?;
    service.start::<&str>(&[]).map_err(|e| format!("start service: {e}"))?;
    println!("installed and started {NAME} for {sid}");
    Ok(())
}

pub fn uninstall() -> Result<(), String> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).map_err(|e| e.to_string())?;
    let access = ServiceAccess::STOP | ServiceAccess::DELETE | ServiceAccess::QUERY_STATUS;
    let service = manager.open_service(NAME, access).map_err(|e| format!("open service: {e}"))?;
    if service.query_status().map_err(|e| e.to_string())?.current_state != ServiceState::Stopped {
        let _ = service.stop();
        for _ in 0..50 {
            if service.query_status().is_ok_and(|s| s.current_state == ServiceState::Stopped) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    service.delete().map_err(|e| format!("delete service: {e}"))?;
    unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, wide(KEY).as_ptr()) };
    let dir = program_files()?.join(INSTALL_DIR);
    for exe in [SERVICE_EXE, CLI_EXE] {
        let _ = std::fs::remove_file(dir.join(exe));
    }
    let _ = std::fs::remove_dir(&dir);
    println!("uninstalled {NAME}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{is_install_path, is_reparse_point, program_files};
    use std::path::Path;

    #[test]
    fn program_files_comes_from_the_machine_registry_not_the_environment() {
        std::env::set_var("ProgramFiles", r"D:\planted");
        let pf = program_files().expect("ProgramFilesDir in HKLM");
        assert!(pf.is_absolute() && pf.ends_with("Program Files"), "{}", pf.display());
        assert!(!pf.starts_with(r"D:\planted"));
        assert!(!is_reparse_point(&pf));
    }

    #[test]
    fn only_the_program_files_copy_may_be_registered() {
        let pf = Path::new(r"C:\Program Files");
        // The product is Supercharger (renamed 2026-11-07); the old folder no longer counts.
        assert!(is_install_path(Path::new(r"C:\Program Files\Supercharger\supercharge-service.exe"), pf));
        assert!(is_install_path(Path::new(r"c:\program files\supercharger\SUPERCHARGE-SERVICE.EXE"), pf));
        for bad in [
            r"C:\Program Files\Supercharge\supercharge-service.exe",
            r"C:\devprojects\Supercharge\target\debug\supercharge-service.exe",
            r"C:\Users\harry\AppData\Local\Supercharger\supercharge-service.exe",
            r"C:\Program Files\Supercharger\other.exe",
            r"C:\Program Files\Supercharger2\supercharge-service.exe",
        ] {
            assert!(!is_install_path(Path::new(bad), pf), "{bad}");
        }
    }
}
