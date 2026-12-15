//! VRAM per app (plan Q91, spill alert data) from the PDH `GPU Process Memory` counters, which
//! Task Manager uses too: dedicated = on the card, shared = spilled into system RAM. Instances
//! are named `pid_<pid>_luid_<hi>_<lo>_phys_<n>`; one process can have several (one per adapter).

use serde_json::{json, Value};
use std::collections::BTreeMap;
use windows_sys::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W,
    PDH_FMT_LARGE, PDH_MORE_DATA,
};

const DEDICATED: &str = r"\GPU Process Memory(*)\Dedicated Usage";
const SHARED: &str = r"\GPU Process Memory(*)\Shared Usage";
/// Shared use below this is normal for any app that draws a window.
const SHARED_FLOOR: u64 = 16 << 20;

/// The pid in a `GPU Process Memory` instance name.
pub fn parse_pid(instance: &str) -> Option<u32> {
    instance.strip_prefix("pid_")?.split('_').next()?.parse().ok()
}

/// Sums `(instance, bytes)` readings per pid: `pid -> (dedicated, shared)`.
pub fn per_pid(dedicated: &[(String, u64)], shared: &[(String, u64)]) -> BTreeMap<u32, (u64, u64)> {
    let mut m: BTreeMap<u32, (u64, u64)> = BTreeMap::new();
    for (name, b) in dedicated {
        if let Some(pid) = parse_pid(name) {
            m.entry(pid).or_default().0 += b;
        }
    }
    for (name, b) in shared {
        if let Some(pid) = parse_pid(name) {
            m.entry(pid).or_default().1 += b;
        }
    }
    m
}

unsafe fn read_array(counter: *mut core::ffi::c_void) -> Vec<(String, u64)> {
    let (mut size, mut count) = (0u32, 0u32);
    if unsafe { PdhGetFormattedCounterArrayW(counter, PDH_FMT_LARGE, &mut size, &mut count, std::ptr::null_mut()) } != PDH_MORE_DATA {
        return Vec::new();
    }
    let item = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    let mut buf: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = Vec::with_capacity(size as usize / item + 1);
    if unsafe { PdhGetFormattedCounterArrayW(counter, PDH_FMT_LARGE, &mut size, &mut count, buf.as_mut_ptr()) } != 0 {
        return Vec::new();
    }
    unsafe { buf.set_len(count as usize) };
    buf.iter()
        .map(|i| unsafe {
            let len = (0..).take_while(|&k| *i.szName.add(k) != 0).count();
            (String::from_utf16_lossy(std::slice::from_raw_parts(i.szName, len)), i.FmtValue.Anonymous.largeValue.max(0) as u64)
        })
        .collect()
}

/// `(PDH instance name, bytes)` rows for one counter.
type Rows = Vec<(String, u64)>;

/// Dedicated and shared rows.
fn read() -> Result<(Rows, Rows), String> {
    unsafe {
        let mut q = std::ptr::null_mut();
        if PdhOpenQueryW(std::ptr::null(), 0, &mut q) != 0 {
            return Err("cannot open the GPU memory counters".into());
        }
        let add = |path: &str| {
            let w: Vec<u16> = path.encode_utf16().chain([0]).collect();
            let mut c = std::ptr::null_mut();
            (PdhAddEnglishCounterW(q, w.as_ptr(), 0, &mut c) == 0).then_some(c)
        };
        let out = match (add(DEDICATED), add(SHARED)) {
            (Some(d), Some(s)) if PdhCollectQueryData(q) == 0 => Ok((read_array(d), read_array(s))),
            _ => Err("this Windows has no GPU Process Memory counters".into()),
        };
        PdhCloseQuery(q);
        out
    }
}

/// `[{pid, name, dedicatedBytes, sharedBytes}]`, most dedicated VRAM first; apps with no
/// dedicated VRAM and only a little shared memory are left out.
pub fn apps() -> Result<Vec<Value>, String> {
    let (d, s) = read()?;
    let mut sys = sysinfo::System::new();
    sys.refresh_processes_specifics(sysinfo::ProcessesToUpdate::All, true, sysinfo::ProcessRefreshKind::nothing());
    let mut rows: Vec<(u32, u64, u64)> = per_pid(&d, &s).into_iter().filter(|(_, (ded, sh))| *ded > 0 || *sh >= SHARED_FLOOR).map(|(p, (a, b))| (p, a, b)).collect();
    rows.sort_by_key(|r| std::cmp::Reverse((r.1, r.2)));
    Ok(rows
        .into_iter()
        .map(|(pid, ded, sh)| {
            let name = sys.process(sysinfo::Pid::from_u32(pid)).map(|p| p.name().to_string_lossy().trim_end_matches(".exe").to_string()).unwrap_or_default();
            json!({ "pid": pid, "name": name, "dedicatedBytes": ded, "sharedBytes": sh })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instances_sum_per_pid() {
        assert_eq!(parse_pid("pid_1234_luid_0x00000000_0x0000D1B4_phys_0"), Some(1234));
        assert_eq!(parse_pid("_Total"), None);
        assert_eq!(parse_pid("pid_x_luid"), None);
        let d = [("pid_7_luid_0x0_0x1_phys_0".to_string(), 100), ("pid_7_luid_0x0_0x2_phys_0".to_string(), 50), ("pid_9_luid_0x0_0x1_phys_0".to_string(), 5)];
        let s = [("pid_9_luid_0x0_0x1_phys_0".to_string(), 70)];
        let m = per_pid(&d, &s);
        assert_eq!(m[&7], (150, 0));
        assert_eq!(m[&9], (5, 70));
    }
}
