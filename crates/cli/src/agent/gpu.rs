//! GPU reads (ResourceManager `gpu/top.mjs`): whole-card load and VRAM from NVML (System32 only,
//! threat model R16) and per-process use from the PDH counters Task Manager reads. Read-only:
//! Windows cannot free another process's VRAM, so agents queue GPU work instead.

use std::collections::HashMap;
use std::ffi::{c_uint, c_void};

use libloading::os::windows::{Library, LOAD_LIBRARY_SEARCH_SYSTEM32};
use serde_json::{json, Value};
use windows_sys::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
    PDH_FMT_LARGE,
};

use super::{sys, top_n, Handler};

pub const HANDLERS: &[(&str, Handler)] = &[("gpu_top", gpu_top)];

#[derive(Debug, Clone, Copy)]
pub struct Now {
    pub pct: f64,
    pub vram_used_mb: u64,
    pub vram_total_mb: u64,
}

#[repr(C)]
#[derive(Default)]
struct MemInfo {
    total: u64,
    free: u64,
    used: u64,
}

/// GPU 0's load and VRAM; None without an NVIDIA driver.
pub fn now() -> Option<Now> {
    type Dev = *mut c_void;
    unsafe {
        let lib = Library::load_with_flags("nvml.dll", LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        if (*lib.get::<unsafe extern "C" fn() -> c_uint>(b"nvmlInit_v2\0").ok()?)() != 0 {
            return None;
        }
        let mut dev: Dev = std::ptr::null_mut();
        if (*lib.get::<unsafe extern "C" fn(c_uint, *mut Dev) -> c_uint>(b"nvmlDeviceGetHandleByIndex_v2\0").ok()?)(0, &mut dev) != 0 {
            return None;
        }
        let mut util = [0u32; 2];
        let mut mem = MemInfo::default();
        let util_ok = (*lib.get::<unsafe extern "C" fn(Dev, *mut [u32; 2]) -> c_uint>(b"nvmlDeviceGetUtilizationRates\0").ok()?)(dev, &mut util) == 0;
        let mem_ok = (*lib.get::<unsafe extern "C" fn(Dev, *mut MemInfo) -> c_uint>(b"nvmlDeviceGetMemoryInfo\0").ok()?)(dev, &mut mem) == 0;
        (util_ok && mem_ok).then_some(Now { pct: f64::from(util[0]), vram_used_mb: mem.used >> 20, vram_total_mb: mem.total >> 20 })
    }
}

/// `pid_1234_luid_...` -> 1234.
fn pid_of(instance: &str) -> Option<u32> {
    instance.strip_prefix("pid_")?.split('_').next()?.parse().ok()
}

/// Every instance of one counter as (name, value).
unsafe fn array<T>(counter: *mut c_void, format: u32, get: impl Fn(&PDH_FMT_COUNTERVALUE_ITEM_W) -> T) -> Vec<(String, T)> {
    const MORE: u32 = 0x8000_07D2;
    for _ in 0..3 {
        let (mut size, mut count) = (0u32, 0u32);
        if unsafe { PdhGetFormattedCounterArrayW(counter, format, &mut size, &mut count, std::ptr::null_mut()) } != MORE {
            return vec![];
        }
        let mut buf = vec![0u64; size as usize / 8 + 1];
        let items = buf.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        match unsafe { PdhGetFormattedCounterArrayW(counter, format, &mut size, &mut count, items) } {
            0 => {
                let items = unsafe { std::slice::from_raw_parts(items, count as usize) };
                return items
                    .iter()
                    .filter(|i| i.FmtValue.CStatus <= 1 && !i.szName.is_null())
                    .map(|i| {
                        let len = (0..).take_while(|&k| unsafe { *i.szName.add(k) } != 0).count();
                        (String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(i.szName, len) }), get(i))
                    })
                    .collect();
            }
            MORE => continue,
            _ => return vec![],
        }
    }
    vec![]
}

type Instances<T> = Vec<(String, T)>;

/// (engine instances with %, memory instances with bytes) over one second; None without counters.
fn sample() -> Option<(Instances<f64>, Instances<i64>)> {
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
        let counters = add(r"\GPU Engine(*)\Utilization Percentage").zip(add(r"\GPU Process Memory(*)\Dedicated Usage"));
        let out = counters.map(|(engine, memory)| {
            PdhCollectQueryData(query);
            std::thread::sleep(std::time::Duration::from_secs(1));
            PdhCollectQueryData(query);
            (array(engine, PDH_FMT_DOUBLE, |i| i.FmtValue.Anonymous.doubleValue), array(memory, PDH_FMT_LARGE, |i| i.FmtValue.Anonymous.largeValue))
        });
        PdhCloseQuery(query);
        out
    }
}

/// Rows per pid: the busiest engine type (contexts of one type add up), and dedicated VRAM.
pub fn group(engines: Vec<(String, f64)>, memory: Vec<(String, i64)>, names: &HashMap<u32, String>) -> Vec<Value> {
    let mut types: HashMap<(u32, String), f64> = HashMap::new();
    for (name, v) in engines {
        if let (Some(pid), Some(ty)) = (pid_of(&name), name.split("_engtype_").nth(1)) {
            *types.entry((pid, ty.to_string())).or_default() += v;
        }
    }
    let mut rows: HashMap<u32, (f64, Option<String>, i64)> = HashMap::new();
    for ((pid, ty), v) in types {
        let row = rows.entry(pid).or_insert((0.0, None, 0));
        if v > row.0 {
            *row = (v, Some(ty), row.2);
        }
    }
    for (name, v) in memory {
        if let Some(pid) = pid_of(&name) {
            rows.entry(pid).or_insert((0.0, None, 0)).2 += v.max(0);
        }
    }
    let mut out: Vec<(u32, f64, Option<String>, u64)> = rows.into_iter().map(|(pid, (pct, ty, vram))| (pid, pct.min(100.0).round(), ty, (vram >> 20) as u64)).filter(|r| r.1 > 0.0 || r.3 > 0).collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.3.cmp(&a.3)));
    out.into_iter()
        .map(|(pid, pct, ty, vram)| json!({ "pid": pid, "name": names.get(&pid).cloned().unwrap_or_else(|| format!("(pid {pid})")), "gpuPct": pct, "engine": if pct > 0.0 { ty } else { None }, "vramMB": vram }))
        .collect()
}

fn gpu_top(args: &Value) -> Result<Value, String> {
    let n = top_n(args);
    let Some((engines, memory)) = sample().filter(|(e, m)| !e.is_empty() || !m.is_empty()) else {
        return Ok(json!({ "available": false, "note": "Windows GPU counters returned nothing (no GPU or counters off).", "top": [] }));
    };
    let names: HashMap<u32, String> = sys::processes().into_iter().map(|p| (p.pid, p.name)).collect();
    let mut rows = group(engines, memory, &names);
    rows.truncate(n);
    Ok(json!({ "available": true, "top": rows }))
}
