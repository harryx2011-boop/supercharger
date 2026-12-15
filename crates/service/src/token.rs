//! Reads a user SID and integrity level from a token (threat model R6): the pipe client's,
//! through a brief impersonation, or this process's own.

use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE};
use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows_sys::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, RevertToSelf,
    TokenIntegrityLevel, TokenUser, PSID, TOKEN_INFORMATION_CLASS, TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TOKEN_USER,
};
use windows_sys::Win32::System::Pipes::ImpersonateNamedPipeClient;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread, OpenProcessToken, OpenThreadToken};

pub struct Identity {
    pub sid: String,
    pub integrity: u32,
}

/// The pipe client's identity. Impersonates only to open the thread token, then reverts.
/// Windows allows this only after the server has read from the pipe.
pub fn client(pipe: HANDLE) -> Option<Identity> {
    unsafe {
        if ImpersonateNamedPipeClient(pipe) == 0 {
            return None;
        }
        let mut token: HANDLE = null_mut();
        let opened = OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &mut token) != 0;
        if RevertToSelf() == 0 {
            // Still running as the client: stop rather than serve anything with its rights.
            std::process::abort();
        }
        if !opened {
            return None;
        }
        let id = identity(token);
        CloseHandle(token);
        id
    }
}

pub fn own() -> Option<Identity> {
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let id = identity(token);
        CloseHandle(token);
        id
    }
}

pub(crate) unsafe fn identity(token: HANDLE) -> Option<Identity> {
    let user = info(token, TokenUser)?;
    let sid = sid_string((*(user.as_ptr() as *const TOKEN_USER)).User.Sid)?;
    let label = info(token, TokenIntegrityLevel)?;
    let label_sid = (*(label.as_ptr() as *const TOKEN_MANDATORY_LABEL)).Label.Sid;
    let count = *GetSidSubAuthorityCount(label_sid);
    if count == 0 {
        return None;
    }
    let integrity = *GetSidSubAuthority(label_sid, u32::from(count) - 1);
    Some(Identity { sid, integrity })
}

/// Token information in a u64 buffer, so the structs inside are pointer-aligned.
unsafe fn info(token: HANDLE, class: TOKEN_INFORMATION_CLASS) -> Option<Vec<u64>> {
    let mut len = 0u32;
    GetTokenInformation(token, class, null_mut(), 0, &mut len);
    if len == 0 {
        return None;
    }
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    (GetTokenInformation(token, class, buf.as_mut_ptr().cast(), len, &mut len) != 0).then_some(buf)
}

unsafe fn sid_string(sid: PSID) -> Option<String> {
    let mut s: *mut u16 = null_mut();
    if ConvertSidToStringSidW(sid, &mut s) == 0 {
        return None;
    }
    let len = (0..).take_while(|&i| *s.add(i) != 0).count();
    let out = String::from_utf16_lossy(std::slice::from_raw_parts(s, len));
    LocalFree(s.cast());
    Some(out)
}
