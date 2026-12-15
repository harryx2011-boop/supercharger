//! The 24/7 sampler (plan Q64): every 5 s, RAM used % and standby cache (PDH memory lists, as the
//! app's snapshot reads them), CPU % (GetSystemTimes deltas), GPU util/temp/W (NVML), disk and
//! network MB/s (PDH). Samples go to the ring, and to disk when this process may write the
//! SYSTEM-only history folder (the service, or an elevated console).

use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use supercharge_core::protocol::Bucket;
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhGetFormattedCounterValue, PdhOpenQueryW,
    PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_MORE_DATA,
};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetSystemTimes;

use crate::history::{compact, RING};
use crate::store::Store;

const EVERY: Duration = Duration::from_secs(5);
const MB: f64 = 1_048_576.0;
const STANDBY: [&str; 3] = [
    r"\Memory\Standby Cache Core Bytes",
    r"\Memory\Standby Cache Normal Priority Bytes",
    r"\Memory\Standby Cache Reserve Bytes",
];
/// Disk Bytes/sec is read + write bytes.
const DISK: &str = r"\PhysicalDisk(_Total)\Disk Bytes/sec";
// ponytail: summed over every interface, so traffic through a virtual switch counts twice;
// filter by instance name if that shows up.
const NET: &str = r"\Network Interface(*)\Bytes Total/sec";

pub fn now_s() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Busy share of the time between two `(idle, kernel, user)` readings; kernel time includes idle.
pub fn cpu_pct(prev: (u64, u64, u64), now: (u64, u64, u64)) -> Option<f32> {
    let idle = now.0.checked_sub(prev.0)?;
    let total = now.1.checked_sub(prev.1)? + now.2.checked_sub(prev.2)?;
    (total > 0).then(|| (100.0 * total.saturating_sub(idle) as f64 / total as f64) as f32)
}

pub fn system_times() -> Option<(u64, u64, u64)> {
    let ft = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    let (mut i, mut k, mut u) = unsafe { std::mem::zeroed::<(FILETIME, FILETIME, FILETIME)>() };
    (unsafe { GetSystemTimes(&mut i, &mut k, &mut u) } != 0).then(|| (ft(i), ft(k), ft(u)))
}

/// One PDH query and the counters added to it (also read by the stutter recorder, diag/probe.rs).
pub struct Query(*mut c_void);

pub type Counter = *mut c_void;

impl Query {
    pub fn open() -> Option<Self> {
        let mut query = null_mut();
        (unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) } == 0).then_some(Self(query))
    }

    /// An English counter path; None when this PC lacks the counter.
    pub fn add(&self, path: &str) -> Option<Counter> {
        let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut c = null_mut();
        (unsafe { PdhAddEnglishCounterW(self.0, wide.as_ptr(), 0, &mut c) } == 0).then_some(c)
    }

    /// Rates need two collections; the first only sets the baseline.
    pub fn collect(&self) -> bool {
        unsafe { PdhCollectQueryData(self.0) == 0 }
    }

    pub fn value(c: Counter) -> Option<f64> {
        let mut v: PDH_FMT_COUNTERVALUE = unsafe { std::mem::zeroed() };
        (unsafe { PdhGetFormattedCounterValue(c, PDH_FMT_DOUBLE, null_mut(), &mut v) } == 0).then_some(unsafe { v.Anonymous.doubleValue })
    }

    /// Every instance of a wildcard counter that has a valid value.
    pub fn items(c: Counter) -> Option<Vec<f64>> {
        unsafe {
            let (mut size, mut count) = (0u32, 0u32);
            if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut count, null_mut()) != PDH_MORE_DATA {
                return None;
            }
            // u64 storage keeps the items pointer-aligned.
            let mut buf = vec![0u64; (size as usize).div_ceil(8)];
            let items = buf.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut count, items) != 0 {
                return None;
            }
            let items = std::slice::from_raw_parts(items, count as usize);
            Some(items.iter().filter(|i| i.FmtValue.CStatus == 0).map(|i| i.FmtValue.Anonymous.doubleValue).collect())
        }
    }
}

struct Pdh {
    query: Query,
    standby: Vec<Counter>,
    disk: Option<Counter>,
    net: Option<Counter>,
}

impl Pdh {
    fn open() -> Option<Self> {
        let query = Query::open()?;
        let standby = STANDBY.iter().filter_map(|p| query.add(p)).collect();
        let (disk, net) = (query.add(DISK), query.add(NET));
        Some(Self { query, standby, disk, net })
    }

    /// (cache MB, disk MB/s, net MB/s). Rates are None until the second collection.
    fn read(&self) -> (Option<f32>, Option<f32>, Option<f32>) {
        if !self.query.collect() {
            return (None, None, None);
        }
        let mb = |v: f64| (v.max(0.0) / MB) as f32;
        let cache = (!self.standby.is_empty()).then(|| self.standby.iter().filter_map(|&c| Query::value(c)).sum::<f64>());
        let net = self.net.and_then(Query::items).map(|v| v.iter().sum::<f64>());
        (cache.map(mb), self.disk.and_then(Query::value).map(mb), net.map(mb))
    }
}

fn ram_used_pct() -> Option<f32> {
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    let ok = unsafe { GlobalMemoryStatusEx(&mut m) } != 0 && m.ullTotalPhys > 0;
    ok.then(|| (100.0 * m.ullTotalPhys.saturating_sub(m.ullAvailPhys) as f64 / m.ullTotalPhys as f64) as f32)
}

struct Probe {
    pdh: Option<Pdh>,
    cpu: Option<(u64, u64, u64)>,
}

impl Probe {
    fn sample(&mut self, t: u64) -> Bucket {
        let (cache_mb, disk_mbps, net_mbps) = self.pdh.as_ref().map_or((None, None, None), Pdh::read);
        let times = system_times();
        let cpu_pct = self.cpu.zip(times).and_then(|(a, b)| cpu_pct(a, b));
        self.cpu = times;
        let gpu = crate::gpu::nvml::get();
        Bucket {
            t,
            ram_used_pct: ram_used_pct(),
            cache_mb,
            cpu_pct,
            gpu_pct: gpu.and_then(|g| g.util_pct()).map(|v| v as f32),
            gpu_temp_c: gpu.and_then(|g| g.temp_c()).map(|v| v as f32),
            gpu_w: gpu.and_then(|g| g.power_mw()).map(|mw| mw as f32 / 1000.0),
            disk_mbps,
            net_mbps,
        }
    }
}

/// Starts the sampler thread. `persist` is false for an unelevated console run: it could not
/// create the folder with a trusted owner, and must not leave one harry owns for the service.
pub fn spawn(stop: &'static AtomicBool, persist: bool) {
    std::thread::spawn(move || run(stop, persist));
}

fn run(stop: &AtomicBool, persist: bool) {
    let store = if persist {
        Store::open().map_err(|e| eprintln!("history in memory only: {e}")).ok()
    } else {
        eprintln!("history in memory only: not elevated");
        None
    };
    if let Some(s) = &store {
        let loaded = s.load(now_s());
        eprintln!("history: loaded {} samples", loaded.len());
        RING.lock().unwrap_or_else(|p| p.into_inner()).extend(loaded);
        s.prune(now_s());
    }
    let mut probe = Probe { pdh: Pdh::open(), cpu: system_times() };
    let mut next = Instant::now();
    let mut pruned_day = now_s() / 86_400;
    while !stop.load(Ordering::SeqCst) {
        next += EVERY;
        while Instant::now() < next {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            std::thread::sleep(Duration::from_millis(250).min(next.saturating_duration_since(Instant::now())));
        }
        let now = now_s();
        let sample = probe.sample(now);
        if let Some(s) = &store {
            if let Err(e) = s.append(&sample) {
                eprintln!("history write failed: {e}");
            }
            if now / 86_400 != pruned_day {
                pruned_day = now / 86_400;
                s.prune(now);
            }
        }
        let mut ring = RING.lock().unwrap_or_else(|p| p.into_inner());
        ring.push_back(sample);
        compact(&mut ring, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_share_comes_from_time_deltas() {
        // 100 ticks passed (kernel 60 incl. 50 idle, user 40): 50 busy.
        assert_eq!(cpu_pct((1000, 2000, 3000), (1050, 2060, 3040)), Some(50.0));
        assert_eq!(cpu_pct((0, 0, 0), (0, 0, 0)), None);
        assert_eq!(cpu_pct((10, 10, 10), (5, 20, 20)), None, "a counter that went backwards");
    }

    #[test]
    fn a_live_sample_is_sane() {
        let mut p = Probe { pdh: Pdh::open(), cpu: system_times() };
        p.sample(now_s());
        std::thread::sleep(Duration::from_millis(500));
        let s = p.sample(now_s());
        assert!(s.ram_used_pct.is_some_and(|v| (1.0..=100.0).contains(&v)), "{s:?}");
        assert!(s.cpu_pct.is_some_and(|v| (0.0..=100.0).contains(&v)), "{s:?}");
        assert!(s.cache_mb.is_some() && s.disk_mbps.is_some_and(|v| v >= 0.0), "{s:?}");
        println!("{s:?}");
    }

    #[test]
    fn a_counter_query_reads_one_value_and_every_instance() {
        let q = Query::open().unwrap();
        let total = q.add(r"\Processor(_Total)\% Processor Time").unwrap();
        let each = q.add(r"\Processor(*)\% Processor Time").unwrap();
        assert!(q.add(r"\No Such Object\Nothing").is_none());
        q.collect();
        std::thread::sleep(Duration::from_millis(200));
        assert!(q.collect());
        assert!(Query::value(total).is_some_and(|v| (0.0..=100.0).contains(&v)));
        let cores = Query::items(each).unwrap();
        assert!(cores.len() >= 2, "every core plus _Total: {cores:?}");
    }
}
