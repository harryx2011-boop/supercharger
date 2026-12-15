//! What cpu_lower and cpu_restore read and change on one process (ResourceManager `cpu/act.mjs`),
//! through one handle whose start time is checked first, so a reused pid is never touched.
//! Only BelowNormal priority and EcoQoS throttling are set; restore puts back what was recorded.

use windows_sys::Wdk::System::Threading::{NtQueryInformationProcess, ProcessCommandLineInformation};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows_sys::Win32::NetworkManagement::IpHelper::{GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER};
use windows_sys::Win32::System::Threading::{
    GetPriorityClass, GetProcessInformation, GetProcessTimes, OpenProcess, ProcessPowerThrottling, SetPriorityClass, SetProcessInformation,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::agent::sys::unix_ms;

const CLASSES: &[(&str, u32)] = &[("Idle", 0x40), ("BelowNormal", 0x4000), ("Normal", 0x20), ("AboveNormal", 0x8000), ("High", 0x80), ("RealTime", 0x100)];
/// Classes cpu_lower lowers from and cpu_restore puts back.
pub const RESTORE_TO: &[&str] = &["Normal", "AboveNormal", "High"];

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

fn open(pid: u32, rights: u32) -> Option<Handle> {
    let h = unsafe { OpenProcess(rights, 0, pid) };
    (!h.is_null()).then_some(Handle(h))
}

/// The command line, at most 1000 characters; empty when unreadable.
pub fn cmdline(pid: u32) -> String {
    let Some(h) = open(pid, PROCESS_QUERY_LIMITED_INFORMATION) else { return String::new() };
    let mut buf = vec![0u64; 512];
    let mut len = 0u32;
    for _ in 0..2 {
        let status = unsafe { NtQueryInformationProcess(h.0, ProcessCommandLineInformation, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut len) };
        if status == 0 {
            let (chars, ptr) = ((buf[0] & 0xFFFF) as usize / 2, buf[1] as *const u16);
            return if ptr.is_null() { String::new() } else { String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr, chars.min(1000)) }) };
        }
        buf = vec![0u64; len as usize / 8 + 2];
    }
    String::new()
}

/// A MIB table: `dwNumEntries`, then the rows from byte 4.
fn rows<R: Copy>(af: u32) -> Vec<R> {
    let mut size = 0u32;
    unsafe { GetExtendedTcpTable(std::ptr::null_mut(), &mut size, 0, af, TCP_TABLE_OWNER_PID_LISTENER, 0) };
    let mut buf = vec![0u64; size as usize / 8 + 64];
    let mut size = (buf.len() * 8) as u32;
    if unsafe { GetExtendedTcpTable(buf.as_mut_ptr().cast(), &mut size, 0, af, TCP_TABLE_OWNER_PID_LISTENER, 0) } != 0 {
        return vec![];
    }
    let n = (buf[0] as u32 as usize).min((buf.len() * 8 - 4) / size_of::<R>());
    unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u8>().add(4).cast::<R>(), n) }.to_vec()
}

/// (pid, port) of every listening TCP socket, IPv4 and IPv6.
pub fn listeners() -> Vec<(u32, u16)> {
    let port = |p: u32| u16::from_be(p as u16);
    let v4 = rows::<MIB_TCPROW_OWNER_PID>(2).into_iter().map(|r| (r.dwOwningPid, port(r.dwLocalPort)));
    v4.chain(rows::<MIB_TCP6ROW_OWNER_PID>(23).into_iter().map(|r| (r.dwOwningPid, port(r.dwLocalPort)))).collect()
}

pub fn foreground() -> Option<u32> {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
    (pid > 4).then_some(pid)
}

/// What one change did, in ResourceManager's words (`note`: ok, gone, changed, failed, skip ...).
#[derive(Debug, Clone, Default)]
pub struct Act {
    pub ok: bool,
    pub note: String,
    /// The priority class before the change.
    pub priority: String,
    pub before: String,
    pub after: String,
}

fn class_name(class: u32) -> String {
    CLASSES.iter().find(|(_, c)| *c == class).map_or("Unknown", |(n, _)| n).to_string()
}

fn eco(h: &Handle) -> String {
    let mut s = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: 0, StateMask: 0 };
    let ok = unsafe { GetProcessInformation(h.0, ProcessPowerThrottling, (&mut s as *mut PROCESS_POWER_THROTTLING_STATE).cast(), size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32) } != 0;
    match (ok, s.ControlMask & s.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0) {
        (false, _) => "unknown".into(),
        (true, on) => if on { "on" } else { "off" }.into(),
    }
}

fn set_eco(h: &Handle, on: bool) -> bool {
    let bit = if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 };
    let s = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED, StateMask: bit };
    unsafe { SetProcessInformation(h.0, ProcessPowerThrottling, (&s as *const PROCESS_POWER_THROTTLING_STATE).cast(), size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32) != 0 }
}

/// `lower`: to BelowNormal or EcoQoS on. `restore`: back to `to` or EcoQoS off.
pub fn change(lower: bool, pid: u32, start_ms: u64, mode: &str, to: &str) -> Act {
    let Some(h) = open(pid, PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION) else {
        let gone = open(pid, PROCESS_QUERY_LIMITED_INFORMATION).is_none();
        return Act { note: if gone { "gone" } else { "failed: needs admin" }.into(), ..Act::default() };
    };
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut created, mut exit, mut kernel, mut user) = (zero, zero, zero, zero);
    unsafe { GetProcessTimes(h.0, &mut created, &mut exit, &mut kernel, &mut user) };
    let started = unix_ms(((u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime)) as i64);
    let class = class_name(unsafe { GetPriorityClass(h.0) });
    if started.abs_diff(start_ms) > 1000 {
        return Act { note: "changed".into(), priority: class, ..Act::default() };
    }
    let state = |h: &Handle| if mode == "eco" { eco(h) } else { class_name(unsafe { GetPriorityClass(h.0) }) };
    let before = state(&h);
    let skip = |note: String| Act { note, priority: class.clone(), before: before.clone(), after: before.clone(), ok: false };
    let done = match (lower, mode) {
        (true, _) if !RESTORE_TO.contains(&class.as_str()) => return skip("skip priority not Normal/AboveNormal/High".into()),
        (true, "eco") if before != "off" => return skip(format!("skip eco state is {before}")),
        (true, "eco") => set_eco(&h, true),
        (true, _) => unsafe { SetPriorityClass(h.0, 0x4000) != 0 },
        (false, "eco") if before != "on" => return skip("skip no longer throttled".into()),
        (false, "eco") => set_eco(&h, false),
        (false, _) if before != "BelowNormal" => return skip("skip no longer BelowNormal".into()),
        (false, _) => match CLASSES.iter().find(|(n, _)| *n == to && RESTORE_TO.contains(n)) {
            Some(&(_, c)) => unsafe { SetPriorityClass(h.0, c) != 0 },
            None => false,
        },
    };
    let after = state(&h);
    let ok = done && after != before;
    Act { ok, note: if ok { "ok" } else { "failed" }.into(), priority: class.clone(), before, after }
}
