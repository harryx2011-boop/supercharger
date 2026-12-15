//! A System Restore point around each batch: `SRSetRestorePointW` from System32's srclient.dll,
//! loaded at run time as Microsoft asks (never load-time linked, never from the app folder).
//! System Protection off, or Windows' one-per-24-hours rule, is reported and the batch goes on;
//! the undo log is the main safety net (plan Q73).

use std::ptr::null_mut;

use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{LocalFree, FALSE};
use windows_sys::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows_sys::Win32::Security::{
    GetSecurityDescriptorDacl, GetSecurityDescriptorGroup, GetSecurityDescriptorOwner, InitializeSecurityDescriptor, SetSecurityDescriptorDacl,
    SetSecurityDescriptorGroup, SetSecurityDescriptorOwner, PSECURITY_DESCRIPTOR, SECURITY_DESCRIPTOR,
};
use windows_sys::Win32::System::Com::{
    CoInitializeEx, CoInitializeSecurity, COINIT_MULTITHREADED, EOAC_DISABLE_AAA, EOAC_NO_CUSTOM_MARSHAL, RPC_C_AUTHN_LEVEL_PKT_PRIVACY,
    RPC_C_IMP_LEVEL_IDENTIFY,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows_sys::Win32::System::Restore::{BEGIN_SYSTEM_CHANGE, END_SYSTEM_CHANGE, MODIFY_SETTINGS, RESTOREPOINTINFOW, STATEMGRSTATUS};

use crate::engine::RestorePoint;

type SetFn = unsafe extern "system" fn(*const RESTOREPOINTINFOW, *mut STATEMGRSTATUS) -> BOOL;

const ERROR_SERVICE_DISABLED: u32 = 1058;
const RPC_E_TOO_LATE: i32 = 0x8001_0119_u32 as i32;
/// Who may call back into this process: SYSTEM, Administrators, Local and Network Service
/// (COM_RIGHTS_EXECUTE | local | remote), as the System Restore sample requires.
const COM_SDDL: &str = "O:BAG:BAD:(A;;0x7;;;SY)(A;;0x7;;;BA)(A;;0x7;;;LS)(A;;0x7;;;NS)";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// COM security that lets the System Restore service call back, and nobody else.
pub fn init_com_security() -> Result<(), String> {
    unsafe {
        CoInitializeEx(null_mut(), COINIT_MULTITHREADED as u32);
        let mut rel: PSECURITY_DESCRIPTOR = null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(wide(COM_SDDL).as_ptr(), SDDL_REVISION_1, &mut rel, null_mut()) == 0 {
            return Err(format!("COM security: {}", std::io::Error::last_os_error()));
        }
        // CoInitializeSecurity wants an absolute descriptor; its parts point into `rel`, freed after.
        let mut abs: SECURITY_DESCRIPTOR = std::mem::zeroed();
        let pabs: PSECURITY_DESCRIPTOR = (&mut abs as *mut SECURITY_DESCRIPTOR).cast();
        let (mut owner, mut group, mut dacl) = (null_mut(), null_mut(), null_mut());
        let (mut d1, mut d2, mut present) = (FALSE, FALSE, FALSE);
        let built = InitializeSecurityDescriptor(pabs, 1) != 0
            && GetSecurityDescriptorOwner(rel, &mut owner, &mut d1) != 0
            && GetSecurityDescriptorGroup(rel, &mut group, &mut d2) != 0
            && GetSecurityDescriptorDacl(rel, &mut present, &mut dacl, &mut d1) != 0
            && SetSecurityDescriptorOwner(pabs, owner, FALSE) != 0
            && SetSecurityDescriptorGroup(pabs, group, FALSE) != 0
            && SetSecurityDescriptorDacl(pabs, present, dacl, FALSE) != 0;
        let hr = if built {
            CoInitializeSecurity(
                pabs,
                -1,
                null_mut(),
                null_mut(),
                RPC_C_AUTHN_LEVEL_PKT_PRIVACY,
                RPC_C_IMP_LEVEL_IDENTIFY,
                null_mut(),
                (EOAC_DISABLE_AAA | EOAC_NO_CUSTOM_MARSHAL) as u32,
                null_mut(),
            )
        } else {
            -1
        };
        LocalFree(rel);
        match hr {
            0 | RPC_E_TOO_LATE => Ok(()),
            _ => Err(format!("COM security: 0x{:08x}", hr as u32)),
        }
    }
}

fn load() -> Result<SetFn, String> {
    unsafe {
        let h = LoadLibraryExW(wide("srclient.dll").as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if h.is_null() {
            return Err("System Restore is not available".into());
        }
        let f = GetProcAddress(h, c"SRSetRestorePointW".as_ptr().cast()).ok_or("System Restore is not available")?;
        Ok(std::mem::transmute::<unsafe extern "system" fn() -> isize, SetFn>(f))
    }
}

/// The real restore point. `begin` makes it, `end` closes it after the batch.
#[derive(Default)]
pub struct SystemRestore {
    open: Option<(SetFn, i64)>,
}

fn call(f: SetFn, event: u32, seq: i64) -> (bool, STATEMGRSTATUS) {
    let mut info: RESTOREPOINTINFOW = unsafe { std::mem::zeroed() };
    info.dwEventType = event;
    info.dwRestorePtType = MODIFY_SETTINGS;
    info.llSequenceNumber = seq;
    let mut desc = info.szDescription;
    for (i, u) in "Supercharger tweaks".encode_utf16().enumerate() {
        desc[i] = u;
    }
    info.szDescription = desc;
    let mut status = STATEMGRSTATUS::default();
    let ok = unsafe { f(&info, &mut status) } != 0;
    (ok, status)
}

/// What to report for a `BEGIN_SYSTEM_CHANGE` result. Windows answers a call inside its 24-hour
/// window with success and the previous point's number, which a known number gives away.
pub fn describe(ok: bool, status: u32, seq: i64, prior: &[i64]) -> (String, bool) {
    match (ok, status) {
        (true, _) if prior.contains(&seq) => (format!("skipped: Windows already made one in the last 24 hours (#{seq})"), false),
        (true, _) => (format!("created #{seq}"), true),
        (false, ERROR_SERVICE_DISABLED) => ("skipped: System Protection is off".into(), false),
        (false, code) => (format!("skipped: System Restore error {code}"), false),
    }
}

impl RestorePoint for SystemRestore {
    fn begin(&mut self, prior: &[i64]) -> (String, Option<i64>) {
        let f = match init_com_security().and_then(|_| load()) {
            Ok(f) => f,
            Err(e) => return (format!("skipped: {e}"), None),
        };
        let (ok, status) = call(f, BEGIN_SYSTEM_CHANGE, 0);
        let (seq, code) = (status.llSequenceNumber, status.nStatus);
        let (text, opened) = describe(ok, code, seq, prior);
        if opened {
            self.open = Some((f, seq));
        }
        (text, ok.then_some(seq))
    }

    fn end(&mut self) {
        if let Some((f, seq)) = self.open.take() {
            call(f, END_SYSTEM_CHANGE, seq);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_outcomes_read_plainly() {
        assert_eq!(describe(true, 0, 12, &[10, 11]), ("created #12".into(), true));
        assert!(describe(true, 0, 11, &[10, 11]).0.starts_with("skipped: Windows already made one"));
        assert_eq!(describe(false, 1058, 0, &[]).0, "skipped: System Protection is off");
        assert!(describe(false, 5, 0, &[]).0.contains("error 5"));
    }

    #[test]
    fn com_security_descriptor_is_accepted() {
        // Process-wide but harmless in a test binary; never calls SRSetRestorePointW.
        std::thread::spawn(init_com_security).join().unwrap().unwrap();
    }

    #[test]
    fn srclient_resolves_from_system32_without_calling_it() {
        assert!(load().is_ok());
    }
}
