//! Dashboard health summary (plan 2026-11-07-lively): fixed rules over the live snapshot, the
//! storage overview and two registry reads (pending reboot, Run-key startup entries). Each item
//! has a level and, when Supercharger can help, a fix the UI turns into a button.

use crate::snapshot::Reader;
use serde::Serialize;
use serde_json::Value;
use std::sync::Mutex;
use windows_sys::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, RegQueryInfoKeyW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};

const GIB: u64 = 1 << 30;

#[derive(Debug, Default, Clone)]
pub struct Inputs {
    pub ram_total: u64,
    /// Free list plus standby cache: what apps can have without paging.
    pub ram_available: u64,
    pub gpu_temp_c: Option<u32>,
    pub c_free: u64,
    pub c_total: u64,
    pub junk_bytes: u64,
    pub startup_count: Option<u32>,
    pub pending_reboot: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Fix {
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<&'static str>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Item {
    pub id: &'static str,
    pub level: &'static str,
    pub title: String,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<Fix>,
}

/// The rules. Thresholds: RAM 80/90 % used, GPU 80/87 C, C: free 15 % / 5 % (or 10 GiB),
/// junk 1 GiB, startup entries 10.
pub fn rules(i: &Inputs) -> Vec<Item> {
    let gb = |b: u64| format!("{:.1} GB", b as f64 / GIB as f64);
    let item = |id, level: &'static str, title: String, detail: String, fix: Fix| Item { id, level, title, detail, fix: (level != "good").then_some(fix) };
    let tab = |t| Fix { kind: "tab", target: Some(t) };
    let mut out = Vec::new();
    if i.ram_total > 0 {
        let used = 100.0 * (1.0 - i.ram_available.min(i.ram_total) as f64 / i.ram_total as f64);
        let level = if used >= 90.0 { "bad" } else if used >= 80.0 { "warn" } else { "good" };
        out.push(item("ram", level, format!("Memory {used:.0}% in use"), format!("{} of {} free for apps", gb(i.ram_available), gb(i.ram_total)), Fix { kind: "optimize", target: None }));
    }
    if let Some(t) = i.gpu_temp_c {
        let level = if t >= 87 { "bad" } else if t >= 80 { "warn" } else { "good" };
        out.push(item("gpu_temp", level, format!("GPU at {t} °C"), "Above 80 °C the card starts to slow itself down.".into(), tab("gpu")));
    }
    if i.c_total > 0 {
        let pct = 100.0 * i.c_free as f64 / i.c_total as f64;
        let level = if pct < 5.0 || i.c_free < 10 * GIB { "bad" } else if pct < 15.0 { "warn" } else { "good" };
        out.push(item("c_free", level, format!("C: has {} free", gb(i.c_free)), format!("{pct:.0}% of {} is free", gb(i.c_total)), tab("storage")));
    }
    let level = if i.junk_bytes >= GIB { "warn" } else { "good" };
    out.push(item("junk", level, format!("{} of junk", gb(i.junk_bytes)), "Temp files, update leftovers, shader and browser caches, Recycle Bin.".into(), Fix { kind: "clean", target: None }));
    if let Some(n) = i.startup_count {
        let level = if n > 10 { "warn" } else { "good" };
        out.push(item("startup", level, format!("{n} apps start with Windows"), "From the Run keys; the Task Manager tab lists them all.".into(), tab("taskmgr")));
    }
    if i.pending_reboot {
        out.push(Item { id: "reboot", level: "warn", title: "Windows is waiting for a restart".into(), detail: "An update finishes installing when you restart.".into(), fix: None });
    }
    out
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Opens a key for reading; None when it does not exist.
fn open(root: HKEY, path: &str) -> Option<HKEY> {
    let mut k: HKEY = std::ptr::null_mut();
    (unsafe { RegOpenKeyExW(root, wide(path).as_ptr(), 0, KEY_READ, &mut k) } == 0).then_some(k)
}

fn value_count(root: HKEY, path: &str) -> Option<u32> {
    let k = open(root, path)?;
    let mut n = 0u32;
    use std::ptr::{null, null_mut};
    let r = unsafe { RegQueryInfoKeyW(k, null_mut(), null_mut(), null(), null_mut(), null_mut(), null_mut(), &mut n, null_mut(), null_mut(), null_mut(), null_mut()) };
    unsafe { RegCloseKey(k) };
    (r == 0).then_some(n)
}

/// Windows Update or servicing is waiting for a restart.
fn pending_reboot() -> bool {
    [r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending", r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired"]
        .iter()
        .any(|p| open(HKEY_LOCAL_MACHINE, p).inspect(|k| unsafe { RegCloseKey(*k); }).is_some())
}

/// Entries in the per-user and machine Run keys (the Task Manager tab has the full list).
fn startup_count() -> Option<u32> {
    const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
    let counts = [value_count(HKEY_CURRENT_USER, RUN), value_count(HKEY_LOCAL_MACHINE, RUN), value_count(HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run")];
    counts.iter().any(Option::is_some).then(|| counts.iter().flatten().sum())
}

fn inputs(snap: &crate::snapshot::Snapshot) -> Inputs {
    let (drives, junk_bytes) = crate::storage::health_inputs();
    let c = drives.as_array().and_then(|d| d.iter().find(|d| d["mount"] == r"C:\").cloned()).unwrap_or(Value::Null);
    Inputs {
        ram_total: snap.total_bytes,
        ram_available: snap.free_bytes + snap.cache_bytes,
        gpu_temp_c: snap.gpu.as_ref().map(|g| g.temp_c),
        c_free: c["freeBytes"].as_u64().unwrap_or(0),
        c_total: c["totalBytes"].as_u64().unwrap_or(0),
        junk_bytes,
        startup_count: startup_count(),
        pending_reboot: pending_reboot(),
    }
}

#[tauri::command]
pub async fn health(reader: tauri::State<'_, Mutex<Reader>>) -> Result<Value, String> {
    let snap = reader.lock().map_err(|e| e.to_string())?.snapshot();
    let items = tauri::async_runtime::spawn_blocking(move || rules(&inputs(&snap))).await.map_err(|e| e.to_string())?;
    Ok(serde_json::json!({ "items": items }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calm() -> Inputs {
        Inputs { ram_total: 32 * GIB, ram_available: 20 * GIB, gpu_temp_c: Some(55), c_free: 400 * GIB, c_total: 930 * GIB, junk_bytes: GIB / 10, startup_count: Some(6), pending_reboot: false }
    }

    fn level(items: &[Item], id: &str) -> &'static str {
        items.iter().find(|i| i.id == id).map_or("missing", |i| i.level)
    }

    #[test]
    fn a_calm_pc_is_all_good() {
        let items = rules(&calm());
        assert!(items.iter().all(|i| i.level == "good"), "{items:?}");
        assert_eq!(level(&items, "reboot"), "missing", "no reboot item unless one is pending");
    }

    #[test]
    fn each_rule_warns_then_goes_bad_with_its_fix() {
        let i = Inputs { ram_available: 5 * GIB, ..calm() }; // 84 % used
        let items = rules(&i);
        assert_eq!(level(&items, "ram"), "warn");
        assert_eq!(items.iter().find(|x| x.id == "ram").unwrap().fix, Some(Fix { kind: "optimize", target: None }));
        assert_eq!(level(&rules(&Inputs { ram_available: 2 * GIB, ..calm() }), "ram"), "bad");
        assert_eq!(level(&rules(&Inputs { gpu_temp_c: Some(82), ..calm() }), "gpu_temp"), "warn");
        assert_eq!(level(&rules(&Inputs { gpu_temp_c: Some(90), ..calm() }), "gpu_temp"), "bad");
        assert_eq!(level(&rules(&Inputs { gpu_temp_c: None, ..calm() }), "gpu_temp"), "missing");
        assert_eq!(level(&rules(&Inputs { c_free: 100 * GIB, ..calm() }), "c_free"), "warn");
        let low = rules(&Inputs { c_free: 8 * GIB, ..calm() });
        assert_eq!(level(&low, "c_free"), "bad");
        assert_eq!(low.iter().find(|x| x.id == "c_free").unwrap().fix, Some(Fix { kind: "tab", target: Some("storage") }));
        let junk = rules(&Inputs { junk_bytes: 16 * GIB, ..calm() });
        assert_eq!(level(&junk, "junk"), "warn");
        assert_eq!(junk.iter().find(|x| x.id == "junk").unwrap().fix, Some(Fix { kind: "clean", target: None }));
        assert_eq!(level(&rules(&Inputs { startup_count: Some(14), ..calm() }), "startup"), "warn");
        assert_eq!(level(&rules(&Inputs { pending_reboot: true, ..calm() }), "reboot"), "warn");
    }

    #[test]
    fn live_health_prints() {
        let mut r = Reader::new();
        let items = rules(&inputs(&r.snapshot()));
        println!("health: {}", serde_json::to_string_pretty(&items).unwrap());
        assert!(items.iter().any(|i| i.id == "ram"));
    }
}
