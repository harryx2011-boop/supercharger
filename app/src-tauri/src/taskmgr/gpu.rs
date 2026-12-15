//! GPU % and VRAM per process from the same PDH counters Windows Task Manager reads:
//! `\GPU Engine(*)\Utilization Percentage` and `\GPU Process Memory(*)\Dedicated Usage`, whose
//! instance names start `pid_<N>_`. The query is opened once and kept (opening it costs more
//! than reading it); wildcard instances are re-listed by PDH on every collect.

use std::collections::HashMap;
use std::ffi::c_void;
use windows_sys::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W,
    PDH_FMT_DOUBLE, PDH_FMT_LARGE,
};

const ENGINE: &str = r"\GPU Engine(*)\Utilization Percentage";
const MEMORY: &str = r"\GPU Process Memory(*)\Dedicated Usage";
const PDH_MORE_DATA: u32 = 0x8000_07D2;

/// `pid_1234_luid_...` -> 1234.
pub fn pid_of(instance: &str) -> Option<u32> {
    instance.strip_prefix("pid_")?.split('_').next()?.parse().ok()
}

/// Windows Task Manager's GPU column: the busiest engine of the process. Contexts on the same
/// engine (same instance name) add up first.
pub fn engine_by_pid(items: Vec<(String, f64)>) -> HashMap<u32, f32> {
    let mut per_engine: HashMap<String, f64> = HashMap::new();
    for (name, v) in items {
        *per_engine.entry(name).or_default() += v;
    }
    let mut by_pid: HashMap<u32, f32> = HashMap::new();
    for (name, v) in per_engine {
        if let Some(pid) = pid_of(&name) {
            let e = by_pid.entry(pid).or_default();
            *e = e.max(v.clamp(0.0, 100.0) as f32);
        }
    }
    by_pid
}

/// Dedicated VRAM per process, summed over adapters.
pub fn vram_by_pid(items: Vec<(String, i64)>) -> HashMap<u32, u64> {
    let mut by_pid: HashMap<u32, u64> = HashMap::new();
    for (name, v) in items {
        if let Some(pid) = pid_of(&name) {
            *by_pid.entry(pid).or_default() += v.max(0) as u64;
        }
    }
    by_pid
}

pub struct Counters {
    query: *mut c_void,
    engine: *mut c_void,
    memory: *mut c_void,
}

// PDH handles are process-wide; the counters live behind the Task Manager's Mutex.
unsafe impl Send for Counters {}

impl Drop for Counters {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

/// Every instance of one counter as (name, value); `get` reads the value out of the union.
unsafe fn array<T>(counter: *mut c_void, format: u32, get: impl Fn(&PDH_FMT_COUNTERVALUE_ITEM_W) -> T) -> Option<Vec<(String, T)>> {
    for _ in 0..3 {
        let (mut size, mut count) = (0u32, 0u32);
        let first = unsafe { PdhGetFormattedCounterArrayW(counter, format, &mut size, &mut count, std::ptr::null_mut()) };
        if first != PDH_MORE_DATA {
            return (first == 0).then(Vec::new);
        }
        let mut buf = vec![0u64; size as usize / 8 + 1];
        let items = buf.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        match unsafe { PdhGetFormattedCounterArrayW(counter, format, &mut size, &mut count, items) } {
            0 => {
                let items = unsafe { std::slice::from_raw_parts(items, count as usize) };
                return Some(
                    items
                        .iter()
                        // PDH_CSTATUS_VALID_DATA or PDH_CSTATUS_NEW_DATA; a new instance has no rate yet.
                        .filter(|i| i.FmtValue.CStatus <= 1 && !i.szName.is_null())
                        .map(|i| {
                            let len = (0..).take_while(|&k| unsafe { *i.szName.add(k) } != 0).count();
                            (String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(i.szName, len) }), get(i))
                        })
                        .collect(),
                );
            }
            PDH_MORE_DATA => continue, // instances appeared between the two calls
            _ => return None,
        }
    }
    None
}

impl Counters {
    /// `None` when this PC has no GPU counters (no WDDM 2 GPU, or counters disabled).
    pub fn open() -> Option<Self> {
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
            let (Some(engine), Some(memory)) = (add(ENGINE), add(MEMORY)) else {
                PdhCloseQuery(query);
                return None;
            };
            PdhCollectQueryData(query); // utilization is a rate: the first sample only sets the base
            Some(Self { query, engine, memory })
        }
    }

    /// (GPU % by pid, dedicated VRAM bytes by pid) since the previous read.
    pub fn read(&self) -> Option<(HashMap<u32, f32>, HashMap<u32, u64>)> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let util = array(self.engine, PDH_FMT_DOUBLE, |i| i.FmtValue.Anonymous.doubleValue)?;
            let vram = array(self.memory, PDH_FMT_LARGE, |i| i.FmtValue.Anonymous.largeValue)?;
            Some((engine_by_pid(util), vram_by_pid(vram)))
        }
    }
}

#[cfg(test)]
#[path = "tests/gpu.rs"]
mod tests;
