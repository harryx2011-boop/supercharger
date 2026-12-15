//! Every process's CPU time, private bytes, I/O and hard faults from one
//! `NtQuerySystemInformation(SystemProcessInformation)` call: far cheaper than opening each
//! process, which matters at one call a second.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Arc;
use std::time::Instant;

use windows_sys::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};

use super::ring::ProcPoint;

const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004_u32 as i32;

/// SYSTEM_PROCESS_INFORMATION as Windows lays it out (x64), thread records left out.
#[repr(C)]
struct Spi {
    next_entry_offset: u32,
    number_of_threads: u32,
    working_set_private_size: i64,
    hard_fault_count: u32,
    number_of_threads_high_watermark: u32,
    cycle_time: u64,
    create_time: i64,
    user_time: i64,
    kernel_time: i64,
    image_len: u16,
    image_max: u16,
    image_buf: *const u16,
    base_priority: i32,
    unique_process_id: usize,
    inherited_from_unique_process_id: usize,
    handle_count: u32,
    session_id: u32,
    unique_process_key: usize,
    peak_virtual_size: usize,
    virtual_size: usize,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    /// Commit charge: "Private Bytes".
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
    private_page_count: usize,
    read_operation_count: i64,
    write_operation_count: i64,
    other_operation_count: i64,
    read_transfer_count: i64,
    write_transfer_count: i64,
    other_transfer_count: i64,
}

#[derive(Debug, Clone)]
pub struct Raw {
    pub pid: u32,
    /// FILETIME the process started; with the pid, it names one process for its whole life.
    pub create: u64,
    pub name: Arc<str>,
    pub cpu_100ns: u64,
    pub private_bytes: u64,
    pub io_bytes: u64,
    pub hard_faults: u32,
}

/// Every process but the idle one. `buf` is kept between calls; u64 storage keeps records aligned.
pub fn snapshot(buf: &mut Vec<u64>) -> Vec<Raw> {
    if buf.is_empty() {
        buf.resize(1 << 17, 0);
    }
    loop {
        let mut needed = 0u32;
        let bytes = (buf.len() * 8) as u32;
        let status = unsafe { NtQuerySystemInformation(SystemProcessInformation, buf.as_mut_ptr().cast::<c_void>(), bytes, &mut needed) };
        if status == STATUS_INFO_LENGTH_MISMATCH {
            buf.resize((needed as usize + 65_536).div_ceil(8), 0);
            continue;
        }
        if status < 0 {
            return vec![];
        }
        return unsafe { parse(buf.as_ptr().cast::<u8>(), bytes as usize) };
    }
}

/// # Safety
/// `base` holds `len` bytes that NtQuerySystemInformation filled.
unsafe fn parse(base: *const u8, len: usize) -> Vec<Raw> {
    let mut out = Vec::with_capacity(512);
    let mut at = 0usize;
    while at + size_of::<Spi>() <= len {
        let p = &*base.add(at).cast::<Spi>();
        if p.unique_process_id != 0 {
            let name = if p.image_buf.is_null() { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(p.image_buf, p.image_len as usize / 2)) };
            out.push(Raw {
                pid: p.unique_process_id as u32,
                create: p.create_time as u64,
                name: if name.is_empty() { "System".into() } else { name.into() },
                cpu_100ns: (p.user_time + p.kernel_time) as u64,
                private_bytes: p.pagefile_usage as u64,
                io_bytes: (p.read_transfer_count + p.write_transfer_count) as u64,
                hard_faults: p.hard_fault_count,
            });
        }
        if p.next_entry_offset == 0 {
            break;
        }
        at += p.next_entry_offset as usize;
    }
    out
}

/// (CPU % of the machine, I/O bytes/s, hard faults) between two readings of one process.
pub fn rate(prev: &Raw, now: &Raw, secs: f64, cores: usize) -> (f32, u64, u32) {
    let faults = now.hard_faults.saturating_sub(prev.hard_faults);
    if secs <= 0.0 {
        return (0.0, 0, faults);
    }
    let cpu = now.cpu_100ns.saturating_sub(prev.cpu_100ns) as f64 / (secs * 1e7 * cores.max(1) as f64) * 100.0;
    (cpu.clamp(0.0, 100.0) as f32, (now.io_bytes.saturating_sub(prev.io_bytes) as f64 / secs) as u64, faults)
}

pub struct Round {
    /// Every process with its rates (none on the first read).
    pub points: Vec<ProcPoint>,
    pub hard_faults: u32,
    pub raw: Vec<Raw>,
}

#[derive(Default)]
pub struct Procs {
    buf: Vec<u64>,
    prev: HashMap<(u32, u64), Raw>,
    last: Option<Instant>,
}

impl Procs {
    /// `gpu`: pid -> GPU % from NVML.
    pub fn read(&mut self, gpu: &HashMap<u32, u32>) -> Round {
        let mut now = snapshot(&mut self.buf);
        let secs = self.last.map_or(0.0, |t| t.elapsed().as_secs_f64());
        self.last = Some(Instant::now());
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let mut points = Vec::with_capacity(now.len());
        let mut hard_faults = 0u32;
        for r in &mut now {
            let Some(prev) = self.prev.get(&(r.pid, r.create)) else { continue };
            // One name allocation per process for its whole life, shared by every recorded second.
            r.name = prev.name.clone();
            let (cpu_pct, io_bps, faults) = rate(prev, r, secs, cores);
            hard_faults = hard_faults.saturating_add(faults);
            let gpu_pct = gpu.get(&r.pid).copied().unwrap_or(0) as f32;
            points.push(ProcPoint { pid: r.pid, name: r.name.clone(), cpu_pct, private_bytes: r.private_bytes, io_bps, hard_faults: faults, gpu_pct });
        }
        self.prev = now.iter().map(|r| ((r.pid, r.create), r.clone())).collect();
        Round { points, hard_faults, raw: now }
    }
}

#[cfg(test)]
#[path = "tests/procs.rs"]
mod tests;
