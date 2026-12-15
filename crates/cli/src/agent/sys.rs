//! System reads the agent handlers share: the process table from one NtQuerySystemInformation
//! call (what Task Manager reads, so it needs no admin and no handle per process), memory and CPU load.

use windows_sys::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetSystemTimes;

const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004_u32 as i32;
/// 1601-01-01 to 1970-01-01 in 100 ns ticks.
const EPOCH_TICKS: i64 = 116_444_736_000_000_000;

#[derive(Debug, Clone)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    pub name: String,
    /// Start time, Unix ms (0 for the Idle process).
    pub start_ms: u64,
    /// User plus kernel CPU time, ms.
    pub cpu_ms: u64,
    /// 4 Idle, 6 BelowNormal, 8 Normal, 10 AboveNormal, 13 High, 24 RealTime.
    pub base_priority: i32,
    pub ws_bytes: u64,
}

/// SYSTEM_PROCESS_INFORMATION up to WorkingSetSize, x64 layout (windows-sys only has the
/// reserved-field form).
#[repr(C)]
struct Entry {
    next: u32,
    threads: u32,
    ws_private: i64,
    hard_faults: u32,
    threads_peak: u32,
    cycle_time: u64,
    create_time: i64,
    user_time: i64,
    kernel_time: i64,
    name_len: u16,
    name_max: u16,
    name_buf: *const u16,
    base_priority: i32,
    pid: usize,
    ppid: usize,
    handles: u32,
    session: u32,
    key: usize,
    peak_virtual: usize,
    virtual_size: usize,
    page_faults: u32,
    peak_ws: usize,
    ws: usize,
}

pub fn unix_ms(filetime_ticks: i64) -> u64 {
    (filetime_ticks.saturating_sub(EPOCH_TICKS) / 10_000).max(0) as u64
}

fn walk(buf: &[u64]) -> Vec<Proc> {
    let (base, len) = (buf.as_ptr().cast::<u8>(), buf.len() * 8);
    let mut out = Vec::new();
    let mut off = 0usize;
    while off + size_of::<Entry>() <= len {
        let e = unsafe { &*base.add(off).cast::<Entry>() };
        let name = if e.name_buf.is_null() || e.name_len == 0 {
            if e.pid == 0 { "System Idle Process".to_string() } else { String::new() }
        } else {
            String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(e.name_buf, e.name_len as usize / 2) })
        };
        out.push(Proc {
            pid: e.pid as u32,
            ppid: e.ppid as u32,
            name,
            start_ms: if e.create_time == 0 { 0 } else { unix_ms(e.create_time) },
            cpu_ms: ((e.user_time + e.kernel_time) / 10_000) as u64,
            base_priority: e.base_priority,
            ws_bytes: e.ws as u64,
        });
        if e.next == 0 {
            break;
        }
        off += e.next as usize;
    }
    out
}

/// Every process now; empty if Windows refuses the read.
pub fn processes() -> Vec<Proc> {
    let mut buf: Vec<u64> = vec![0; 1 << 17];
    for _ in 0..5 {
        let mut needed = 0u32;
        let status = unsafe { NtQuerySystemInformation(SystemProcessInformation, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut needed) };
        match status {
            0 => return walk(&buf),
            STATUS_INFO_LENGTH_MISMATCH => buf = vec![0; needed as usize / 8 + 8192],
            _ => return Vec::new(),
        }
    }
    Vec::new()
}

/// (total MB, available MB).
pub fn memory() -> Option<(u64, u64)> {
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0 && m.ullTotalPhys > 0).then_some((m.ullTotalPhys >> 20, m.ullAvailPhys >> 20))
}

fn ticks(f: FILETIME) -> u64 {
    (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)
}

fn system_times() -> Option<(u64, u64)> {
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut idle, mut kernel, mut user) = (zero, zero, zero);
    (unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0).then(|| (ticks(idle), ticks(kernel) + ticks(user)))
}

/// Whole-PC CPU % over `ms` (kernel time includes idle).
pub fn cpu_pct(ms: u64) -> Option<f64> {
    let (idle0, all0) = system_times()?;
    std::thread::sleep(std::time::Duration::from_millis(ms));
    let (idle1, all1) = system_times()?;
    let all = all1.saturating_sub(all0);
    (all > 0).then(|| ((all - idle1.saturating_sub(idle0).min(all)) as f64 * 100.0 / all as f64).round())
}

/// Logical cores, for per-process CPU shares.
pub fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}
