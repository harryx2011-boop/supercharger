//! Trims every process's working set, as Wise Memory Optimizer does. Never ends a program; skips
//! games, Discord and this process. Trimmed pages come back from RAM or disk when used (refaults),
//! which is why the smart trigger, not a timer, decides when to run it.

use supercharge_core::games::GAMES;
use supercharge_core::memory::skip_names;
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Memory::SetProcessWorkingSetSizeEx;
use windows_sys::Win32::System::Threading::{GetCurrentProcessId, OpenProcess, PROCESS_SET_QUOTA};

/// PIDs 0 (Idle) and 4 (System) are never trimmed.
pub fn should_trim(name: &str, pid: u32, own_pid: u32, skip: &[String]) -> bool {
    pid > 4 && pid != own_pid && !skip.iter().any(|s| s.eq_ignore_ascii_case(name))
}

pub fn run() -> Result<String, String> {
    let skip = skip_names(GAMES);
    let own = unsafe { GetCurrentProcessId() };
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE {
        return Err(format!("process list failed: {}", std::io::Error::last_os_error()));
    }
    let (mut trimmed, mut skipped, mut denied) = (0u32, 0u32, 0u32);
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let mut more = unsafe { Process32FirstW(snap, &mut entry) } != 0;
    while more {
        let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
        if !should_trim(&name, entry.th32ProcessID, own, &skip) {
            skipped += 1;
        } else if trim_one(entry.th32ProcessID) {
            trimmed += 1;
        } else {
            denied += 1;
        }
        more = unsafe { Process32NextW(snap, &mut entry) } != 0;
    }
    unsafe { CloseHandle(snap) };
    Ok(format!("{trimmed} trimmed, {skipped} skipped, {denied} not allowed"))
}

/// (SIZE_T)-1 for both sizes removes as many pages as possible from the working set.
fn trim_one(pid: u32) -> bool {
    let h = unsafe { OpenProcess(PROCESS_SET_QUOTA, 0, pid) };
    if h.is_null() {
        return false;
    }
    let ok = unsafe { SetProcessWorkingSetSizeEx(h, usize::MAX, usize::MAX, 0) } != 0;
    unsafe { CloseHandle(h) };
    ok
}

#[cfg(test)]
mod tests {
    use super::should_trim;

    #[test]
    fn games_discord_this_process_and_system_pids_are_never_trimmed() {
        let skip = vec!["robloxplayerbeta.exe".to_string(), "discord.exe".to_string()];
        assert!(should_trim("chrome.exe", 1234, 99, &skip));
        assert!(!should_trim("RobloxPlayerBeta.exe", 1234, 99, &skip));
        assert!(!should_trim("Discord.exe", 1234, 99, &skip));
        assert!(!should_trim("supercharge-service.exe", 99, 99, &skip));
        assert!(!should_trim("System", 4, 99, &skip));
        assert!(!should_trim("[System Process]", 0, 99, &skip));
    }
}
