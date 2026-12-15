//! `procs_list`: every process with CPU, memory, disk (sysinfo), GPU % and VRAM (PDH), network
//! (the service's ETW meter, passed in), priority, cores and elevation, grouped by app the way
//! Windows Task Manager does: by the program's description, else its file name.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;
use supercharge_cli::tools::procs::{action, verinfo};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System, UpdateKind};

use super::gpu::Counters;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proc {
    pub pid: u32,
    pub name: String,
    /// Full path of the program; empty for System, Registry and other image-less processes.
    pub exe: String,
    /// Percent of the whole machine (all logical cores).
    pub cpu: f32,
    pub mem_bytes: u64,
    /// `None` when the GPU counters cannot be read.
    pub gpu_pct: Option<f32>,
    pub vram_bytes: Option<u64>,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
    /// `None` when the service is not running (or older): unknown, not zero.
    pub net_rx_bps: Option<u64>,
    pub net_tx_bps: Option<u64>,
    pub priority: Option<&'static str>,
    pub affinity_mask: Option<u64>,
    pub elevated: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub app: String,
    pub pids: Vec<Proc>,
    pub cpu: f32,
    pub mem_bytes: u64,
    pub gpu_pct: Option<f32>,
    pub vram_bytes: Option<u64>,
    pub disk_bps: f64,
    pub net_rx_bps: Option<u64>,
    pub net_tx_bps: Option<u64>,
}

/// Sum where any part is known; `None` only when every part is unknown.
fn add<T: std::ops::Add<Output = T> + Default>(a: Option<T>, b: Option<T>) -> Option<T> {
    match (a, b) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or_default() + b.unwrap_or_default()),
    }
}

pub fn rate(bytes: u64, secs: f64) -> f64 {
    if secs > 0.0 { bytes as f64 / secs } else { 0.0 }
}

/// sysinfo's per-process CPU is percent of one core; the column is percent of the machine.
pub fn machine_cpu(per_core: f32, cores: usize) -> f32 {
    (per_core / cores.max(1) as f32).clamp(0.0, 100.0)
}

pub fn app_name(description: Option<&str>, name: &str) -> String {
    match description.map(str::trim) {
        Some(d) if !d.is_empty() => d.to_string(),
        _ => name.strip_suffix(".exe").unwrap_or(name).to_string(),
    }
}

/// (app, process) rows to groups, biggest memory first, processes inside by memory too.
pub fn group(rows: Vec<(String, Proc)>) -> Vec<Group> {
    let mut by_app: HashMap<String, Group> = HashMap::new();
    for (app, p) in rows {
        let g = by_app.entry(app.clone()).or_insert_with(|| Group {
            app,
            pids: vec![],
            cpu: 0.0,
            mem_bytes: 0,
            gpu_pct: None,
            vram_bytes: None,
            disk_bps: 0.0,
            net_rx_bps: None,
            net_tx_bps: None,
        });
        g.cpu = (g.cpu + p.cpu).min(100.0);
        g.mem_bytes += p.mem_bytes;
        g.gpu_pct = add(g.gpu_pct, p.gpu_pct).map(|v| v.min(100.0));
        g.vram_bytes = add(g.vram_bytes, p.vram_bytes);
        g.disk_bps += p.disk_read_bps + p.disk_write_bps;
        g.net_rx_bps = add(g.net_rx_bps, p.net_rx_bps);
        g.net_tx_bps = add(g.net_tx_bps, p.net_tx_bps);
        g.pids.push(p);
    }
    let mut groups: Vec<Group> = by_app.into_values().collect();
    for g in &mut groups {
        g.pids.sort_by_key(|p| std::cmp::Reverse(p.mem_bytes));
    }
    groups.sort_by(|a, b| b.mem_bytes.cmp(&a.mem_bytes).then_with(|| a.app.cmp(&b.app)));
    groups
}

pub struct Lister {
    sys: System,
    gpu: Option<Counters>,
    /// exe path -> FileDescription, read once per program.
    descriptions: HashMap<PathBuf, Option<String>>,
    last: Option<Instant>,
}

impl Lister {
    pub fn new() -> Self {
        Self { sys: System::new_with_specifics(RefreshKind::nothing()), gpu: Counters::open(), descriptions: HashMap::new(), last: None }
    }

    /// `net`: pid -> (rx, tx) bytes/s from the service, or `None` when it cannot answer.
    pub fn list(&mut self, net: Option<&HashMap<u32, (u64, u64)>>) -> Vec<Group> {
        let what = ProcessRefreshKind::nothing().with_cpu().with_memory().with_disk_usage().with_exe(UpdateKind::OnlyIfNotSet);
        self.sys.refresh_processes_specifics(ProcessesToUpdate::All, true, what);
        let secs = self.last.map_or(0.0, |t| t.elapsed().as_secs_f64());
        self.last = Some(Instant::now());
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let gpu = self.gpu.as_ref().and_then(Counters::read);
        let mut rows = Vec::with_capacity(self.sys.processes().len());
        for (pid, p) in self.sys.processes() {
            let pid = pid.as_u32();
            if pid == 0 {
                continue; // System Idle Process: not a program
            }
            let name = p.name().to_string_lossy().into_owned();
            let exe = p.exe().map(|e| e.to_path_buf());
            let description = exe.as_ref().and_then(|e| {
                self.descriptions.entry(e.clone()).or_insert_with(|| verinfo::description(&e.display().to_string())).clone()
            });
            let info = action::info(pid);
            let disk = p.disk_usage();
            let (gpu_pct, vram_bytes) = gpu.as_ref().map_or((None, None), |(u, v)| (Some(u.get(&pid).copied().unwrap_or(0.0)), Some(v.get(&pid).copied().unwrap_or(0))));
            let (rx, tx) = net.map_or((None, None), |n| n.get(&pid).map_or((Some(0), Some(0)), |&(r, t)| (Some(r), Some(t))));
            let proc = Proc {
                pid,
                exe: exe.map(|e| e.display().to_string()).unwrap_or_default(),
                cpu: machine_cpu(p.cpu_usage(), cores),
                mem_bytes: p.memory(),
                gpu_pct,
                vram_bytes,
                disk_read_bps: rate(disk.read_bytes, secs),
                disk_write_bps: rate(disk.written_bytes, secs),
                net_rx_bps: rx,
                net_tx_bps: tx,
                priority: info.priority,
                affinity_mask: info.affinity,
                elevated: info.elevated,
                name: name.clone(),
            };
            rows.push((app_name(description.as_deref(), &name), proc));
        }
        group(rows)
    }
}

#[cfg(test)]
#[path = "tests/list.rs"]
mod tests;
