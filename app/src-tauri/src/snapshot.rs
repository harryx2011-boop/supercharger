//! Live PC snapshot for the UI (specs S10, F8): RAM split from Windows memory counters
//! (free list vs standby cache), disk throughput from PDH, CPU, top apps, drives and network
//! from sysinfo, GPU from NVML.

use crate::gpu::{Gpu, Nvml};
use crate::io::{Disk, Io};
use serde::Serialize;
use std::collections::HashMap;
use std::ffi::c_void;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System};
use windows_sys::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCollectQueryData, PdhGetFormattedCounterValue, PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_LARGE,
};

const FREE: &str = r"\Memory\Free & Zero Page List Bytes";
const STANDBY: [&str; 3] = [
    r"\Memory\Standby Cache Core Bytes",
    r"\Memory\Standby Cache Normal Priority Bytes",
    r"\Memory\Standby Cache Reserve Bytes",
];
const DISK_READ: &str = r"\PhysicalDisk(_Total)\Disk Read Bytes/sec";
const DISK_WRITE: &str = r"\PhysicalDisk(_Total)\Disk Write Bytes/sec";
/// Top apps by memory.
const TOP_PROCS: usize = 12;

#[derive(Serialize)]
pub struct Proc {
    pub name: String,
    pub bytes: u64,
    /// Percent of the whole machine (all logical cores), summed over same-name processes.
    pub cpu: f32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub cache_bytes: u64,
    pub cpu: f32,
    pub gpu: Option<Gpu>,
    pub procs: Vec<Proc>,
    /// Percent per logical core.
    pub cpu_cores: Vec<f32>,
    /// Average current frequency across cores.
    pub cpu_mhz: u64,
    pub uptime_s: u64,
    pub proc_count: usize,
    pub disks: Vec<Disk>,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
    pub net_rx_bps: f64,
    pub net_tx_bps: f64,
}

/// Windows memory-list and disk throughput counters through PDH (no admin needed).
struct Counters {
    query: *mut c_void,
    free: *mut c_void,
    standby: Vec<*mut c_void>,
    disk: Option<(*mut c_void, *mut c_void)>,
}

/// One PDH collect: free list, standby total, disk read and write bytes/sec.
/// Disk rates are 0 on the first collect (PDH needs two samples for a rate).
struct Reading {
    free: u64,
    standby: u64,
    read_bps: f64,
    write_bps: f64,
}

impl Counters {
    fn open() -> Option<Self> {
        unsafe {
            let mut query = std::ptr::null_mut();
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                return None;
            }
            let add = |path: &str| {
                let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
                let mut c = std::ptr::null_mut();
                (PdhAddEnglishCounterW(query, wide.as_ptr(), 0, &mut c) == 0).then_some(c)
            };
            let free = add(FREE)?;
            let standby = STANDBY.iter().filter_map(|p| add(p)).collect();
            let disk = add(DISK_READ).zip(add(DISK_WRITE));
            Some(Self { query, free, standby, disk })
        }
    }

    fn read(&self) -> Option<Reading> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let get = |c: *mut c_void| {
                let mut v: PDH_FMT_COUNTERVALUE = std::mem::zeroed();
                (PdhGetFormattedCounterValue(c, PDH_FMT_LARGE, std::ptr::null_mut(), &mut v) == 0).then(|| v.Anonymous.largeValue.max(0) as u64)
            };
            let (read, write) = self.disk.map_or((None, None), |(r, w)| (get(r), get(w)));
            Some(Reading {
                free: get(self.free)?,
                standby: self.standby.iter().filter_map(|&c| get(c)).sum(),
                read_bps: read.unwrap_or(0) as f64,
                write_bps: write.unwrap_or(0) as f64,
            })
        }
    }
}

pub struct Reader {
    sys: System,
    counters: Option<Counters>,
    nvml: Option<Nvml>,
    io: Io,
}

// PDH and NVML handles are process-wide opaque pointers; the reader lives behind a Mutex in Tauri state.
unsafe impl Send for Reader {}

impl Reader {
    pub fn new() -> Self {
        Self {
            sys: System::new_with_specifics(RefreshKind::nothing()),
            counters: Counters::open(),
            nvml: Nvml::open(),
            io: Io::new(),
        }
    }

    pub fn snapshot(&mut self) -> Snapshot {
        self.sys.refresh_memory();
        self.sys.refresh_cpu_usage();
        self.sys.refresh_cpu_frequency();
        self.sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_memory().with_cpu());
        let total = self.sys.total_memory();
        let pdh = self.counters.as_ref().and_then(Counters::read);
        let (free, cache) = pdh.as_ref().map_or((self.sys.available_memory(), 0), |r| (r.free, r.standby));

        let cpus = self.sys.cpus();
        let cores = cpus.len().max(1) as f32;
        let mut by_name: HashMap<String, (u64, f32)> = HashMap::new();
        for p in self.sys.processes().values() {
            let name = p.name().to_string_lossy().trim_end_matches(".exe").to_string();
            let e = by_name.entry(name).or_default();
            e.0 += p.memory();
            e.1 += p.cpu_usage() / cores;
        }
        let mut procs: Vec<Proc> = by_name.into_iter().map(|(name, (bytes, cpu))| Proc { name, bytes, cpu: cpu.clamp(0.0, 100.0) }).collect();
        procs.sort_by_key(|p| std::cmp::Reverse(p.bytes));
        procs.truncate(TOP_PROCS);
        let (net_rx_bps, net_tx_bps) = self.io.net_rates();

        Snapshot {
            total_bytes: total,
            free_bytes: free.min(total),
            cache_bytes: cache.min(total - free.min(total)),
            cpu: self.sys.global_cpu_usage(),
            gpu: self.nvml.as_ref().and_then(Nvml::read),
            procs,
            cpu_cores: cpus.iter().map(|c| c.cpu_usage().clamp(0.0, 100.0)).collect(),
            cpu_mhz: cpus.iter().map(|c| c.frequency()).sum::<u64>() / cpus.len().max(1) as u64,
            uptime_s: System::uptime(),
            proc_count: self.sys.processes().len(),
            disks: self.io.disks(),
            disk_read_bps: pdh.as_ref().map_or(0.0, |r| r.read_bps),
            disk_write_bps: pdh.as_ref().map_or(0.0, |r| r.write_bps),
            net_rx_bps,
            net_tx_bps,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s10_live_snapshot_is_sane() {
        let mut r = Reader::new();
        r.snapshot();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let s = r.snapshot();
        assert!(s.total_bytes > 0);
        assert!(s.free_bytes + s.cache_bytes <= s.total_bytes);
        assert!((0.0..=100.0).contains(&s.cpu));
        assert!(!s.procs.is_empty());
        println!(
            "total {} MB, free {} MB, cache {} MB, cpu {:.1}%, gpu {:?}",
            s.total_bytes >> 20,
            s.free_bytes >> 20,
            s.cache_bytes >> 20,
            s.cpu,
            s.gpu.as_ref().map(|g| (&g.name, g.util, g.temp_c, g.watts))
        );
    }

    #[test]
    fn f8_rich_snapshot_is_sane() {
        let mut r = Reader::new();
        r.snapshot();
        std::thread::sleep(std::time::Duration::from_millis(500));
        let s = r.snapshot();
        let logical = std::thread::available_parallelism().unwrap().get();
        assert_eq!(s.cpu_cores.len(), logical);
        assert!(s.cpu_cores.iter().all(|c| (0.0..=100.0).contains(c)));
        assert!(s.disks.iter().any(|d| d.mount == r"C:\" && d.total_bytes > 0 && d.free_bytes <= d.total_bytes));
        for rate in [s.disk_read_bps, s.disk_write_bps, s.net_rx_bps, s.net_tx_bps] {
            assert!(rate.is_finite() && rate >= 0.0);
        }
        assert!(s.uptime_s > 0 && s.proc_count > 0 && s.cpu_mhz > 0);
        assert!(s.procs.len() <= 12 && s.procs.windows(2).all(|w| w[0].bytes >= w[1].bytes));
        assert!(s.procs.iter().all(|p| (0.0..=100.0).contains(&p.cpu)));
        println!(
            "cores {} @ {} MHz, up {} s, {} procs, disks {:?}, disk r/w {:.0}/{:.0} B/s, net rx/tx {:.0}/{:.0} B/s, top {:?}, gpu clocks {:?}",
            s.cpu_cores.len(),
            s.cpu_mhz,
            s.uptime_s,
            s.proc_count,
            s.disks.iter().map(|d| (&d.mount, &d.label, d.free_bytes >> 30, d.total_bytes >> 30)).collect::<Vec<_>>(),
            s.disk_read_bps,
            s.disk_write_bps,
            s.net_rx_bps,
            s.net_tx_bps,
            s.procs.first().map(|p| (&p.name, p.bytes >> 20, p.cpu)),
            s.gpu.as_ref().map(|g| (g.core_mhz, g.mem_mhz, g.fan_pct))
        );
    }

    #[test]
    fn f8_gpu_reports_current_limit_and_fan_policy() {
        let Some(g) = Reader::new().snapshot().gpu else { return }; // no NVIDIA GPU: nothing to read
        if g.limit_max_w > g.limit_min_w {
            let w = g.limit_w.expect("current power limit");
            assert!((g.limit_min_w..=g.limit_max_w).contains(&w), "limit {w} outside {}..{}", g.limit_min_w, g.limit_max_w);
        }
        if g.fans > 0 {
            assert!(g.fan_auto.is_some(), "fan policy unread");
            assert!(g.fan_pct.is_none_or(|p| p <= 100));
        }
        assert!(g.core_mhz.is_some_and(|m| m > 0), "core clock unread");
        println!("limit {:?} W, fan auto {:?}, clocks {:?}/{:?} MHz, fan {:?}%", g.limit_w, g.fan_auto, g.core_mhz, g.mem_mhz, g.fan_pct);
    }
}
