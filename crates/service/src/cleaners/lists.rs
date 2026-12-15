//! Memory list commands through NtSetSystemInformation(SystemMemoryListInformation). They need
//! SeProfileSingleProcessPrivilege, which SYSTEM holds but must enable first; an unelevated
//! `console` run is refused, which is expected.

use std::ffi::c_void;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_NOT_ALL_ASSIGNED, HANDLE, LUID};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES,
    TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

const SYSTEM_MEMORY_LIST_INFORMATION: u32 = 80;
/// SYSTEM_MEMORY_LIST_COMMAND values.
const FLUSH_MODIFIED: u32 = 3;
const PURGE_STANDBY: u32 = 4;
const PURGE_LOW_PRIORITY_STANDBY: u32 = 5;
const STATUS_PRIVILEGE_NOT_HELD: u32 = 0xC000_0061;

#[link(name = "ntdll")]
extern "system" {
    fn NtSetSystemInformation(class: u32, info: *mut c_void, len: u32) -> i32;
}

pub fn purge_standby() -> Result<String, String> {
    command(PURGE_STANDBY)
}

pub fn purge_low_priority_standby() -> Result<String, String> {
    command(PURGE_LOW_PRIORITY_STANDBY)
}

pub fn flush_modified() -> Result<String, String> {
    command(FLUSH_MODIFIED)
}

fn command(mut cmd: u32) -> Result<String, String> {
    enable_privilege("SeProfileSingleProcessPrivilege")?;
    let status = unsafe { NtSetSystemInformation(SYSTEM_MEMORY_LIST_INFORMATION, (&mut cmd as *mut u32).cast(), 4) };
    match status as u32 {
        0 => Ok("done".into()),
        STATUS_PRIVILEGE_NOT_HELD => Err("privilege not held (only the service can do this)".into()),
        other => Err(format!("NTSTATUS 0x{other:08X}")),
    }
}

fn enable_privilege(name: &str) -> Result<(), String> {
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let mut token: HANDLE = null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token) } == 0 {
        return Err(format!("open token: {}", std::io::Error::last_os_error()));
    }
    let mut luid = LUID { LowPart: 0, HighPart: 0 };
    let result = if unsafe { LookupPrivilegeValueW(null_mut(), wide.as_ptr(), &mut luid) } == 0 {
        Err(format!("lookup {name}: {}", std::io::Error::last_os_error()))
    } else {
        let tp = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }] };
        let ok = unsafe { AdjustTokenPrivileges(token, 0, &tp, 0, null_mut(), null_mut()) } != 0;
        match (ok, unsafe { GetLastError() }) {
            (true, ERROR_NOT_ALL_ASSIGNED) => Err(format!("{name} not held (only the service can do this)")),
            (true, _) => Ok(()),
            (false, _) => Err(format!("enable {name}: {}", std::io::Error::last_os_error())),
        }
    };
    unsafe { CloseHandle(token) };
    result
}

#[cfg(test)]
mod tests {
    #[test]
    fn memory_list_commands_match_the_windows_enum() {
        assert_eq!((super::FLUSH_MODIFIED, super::PURGE_STANDBY, super::PURGE_LOW_PRIORITY_STANDBY), (3, 4, 5));
        assert_eq!(super::SYSTEM_MEMORY_LIST_INFORMATION, 0x50);
    }
}
