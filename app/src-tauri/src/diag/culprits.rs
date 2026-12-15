//! The culprit list (goal 1): Task Manager's app groups scored by what each costs the PC, worst
//! first, each with its reasons in words and one fix. A leak the service found counts most.

use serde::Serialize;
use supercharge_core::diag::{bytes_text, Leak};

use crate::taskmgr::list::{Group, Proc};

/// Below this score a program is not slowing anything down.
const MIN_SCORE: f32 = 15.0;
/// Rows shown, worst first.
const SHOWN: usize = 8;
/// A part this big earns a reason.
const REASON: f32 = 10.0;
const GB: f64 = 1_073_741_824.0;
const MB: f64 = 1_048_576.0;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fix {
    pub kind: &'static str,
    pub pid: u32,
    pub label: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Culprit {
    pub app: String,
    pub pids: Vec<u32>,
    /// Each pid's program path, aligned with `pids` ("" when unreadable), so a fix can refuse a
    /// pid Windows has since given to another program.
    pub exes: Vec<String>,
    pub cpu: f32,
    pub mem_bytes: u64,
    pub disk_bps: f64,
    pub gpu_pct: f32,
    pub vram_bytes: u64,
    pub score: u32,
    pub reasons: Vec<String>,
    pub growing: bool,
    pub fix: Fix,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Growth,
    Cpu,
    Ram,
    Disk,
    Gpu,
    Vram,
}

fn top_by(g: &Group, key: impl Fn(&Proc) -> f64) -> u32 {
    g.pids.iter().max_by(|a, b| key(a).total_cmp(&key(b))).map_or(0, |p| p.pid)
}

/// `ram_total`: physical memory; `hhmm`: a unix time as local "HH:MM".
pub fn culprits(groups: &[Group], leaks: &[Leak], ram_total: u64, hhmm: &dyn Fn(u64) -> String) -> Vec<Culprit> {
    let mut out: Vec<Culprit> = groups.iter().filter_map(|g| culprit(g, leaks, ram_total.max(1), hhmm)).collect();
    out.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.app.cmp(&b.app)));
    out.truncate(SHOWN);
    out
}

fn culprit(g: &Group, leaks: &[Leak], ram_total: u64, hhmm: &dyn Fn(u64) -> String) -> Option<Culprit> {
    let mine: Vec<&Leak> = leaks.iter().filter(|l| g.pids.iter().any(|p| p.pid == l.pid)).collect();
    let growth: u64 = mine.iter().map(|l| l.growth_bytes).sum();
    let (gpu, vram) = (g.gpu_pct.unwrap_or(0.0), g.vram_bytes.unwrap_or(0));
    let disk_mb = g.disk_bps / MB;
    let mut parts = vec![
        (g.cpu * 2.0, Part::Cpu, format!("{:.0}% CPU", g.cpu)),
        ((g.mem_bytes as f64 / ram_total as f64 * 200.0) as f32, Part::Ram, format!("{} RAM{}", bytes_text(g.mem_bytes), if mine.is_empty() { "" } else { ", growing" })),
        ((disk_mb / 2.0) as f32, Part::Disk, format!("Using the disk at {disk_mb:.0} MB/s")),
        (gpu, Part::Gpu, format!("{gpu:.0}% GPU")),
        ((vram as f64 / GB * 15.0) as f32, Part::Vram, format!("{} VRAM", bytes_text(vram))),
    ];
    if let Some(since) = mine.iter().map(|l| l.since_t).min() {
        parts.push((40.0 + (growth as f64 / GB * 15.0) as f32, Part::Growth, format!("Has grown {} since {}", bytes_text(growth), hhmm(since))));
    }
    parts.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (top, dominant) = (parts[0].0, parts[0].1);
    let score = (top + 0.25 * parts[1..].iter().map(|p| p.0).sum::<f32>()).clamp(0.0, 100.0);
    if score < MIN_SCORE {
        return None;
    }
    let system = g.pids.first().is_none_or(|p| p.exe.is_empty());
    let fix = match dominant {
        _ if system => Fix { kind: "taskmgr", pid: top_by(g, |p| p.mem_bytes as f64), label: "Show in Task Manager" },
        Part::Growth => Fix { kind: "restart", pid: mine.iter().max_by_key(|l| l.growth_bytes).map_or(0, |l| l.pid), label: "Restart it" },
        Part::Ram => Fix { kind: "trim", pid: top_by(g, |p| p.mem_bytes as f64), label: "Trim memory" },
        Part::Cpu => Fix { kind: "priority", pid: top_by(g, |p| p.cpu as f64), label: "Lower priority" },
        Part::Gpu | Part::Vram => Fix { kind: "end", pid: top_by(g, |p| p.vram_bytes.unwrap_or(0) as f64 + p.gpu_pct.unwrap_or(0.0) as f64), label: "End it" },
        Part::Disk => Fix { kind: "taskmgr", pid: top_by(g, |p| p.disk_read_bps + p.disk_write_bps), label: "Show in Task Manager" },
    };
    Some(Culprit {
        app: g.app.clone(),
        pids: g.pids.iter().map(|p| p.pid).collect(),
        exes: g.pids.iter().map(|p| p.exe.clone()).collect(),
        cpu: g.cpu,
        mem_bytes: g.mem_bytes,
        disk_bps: g.disk_bps,
        gpu_pct: gpu,
        vram_bytes: vram,
        score: score.round() as u32,
        reasons: parts.into_iter().filter(|p| p.0 >= REASON).map(|p| p.2).collect(),
        growing: !mine.is_empty(),
        fix,
    })
}

#[cfg(test)]
#[path = "tests/culprits.rs"]
mod tests;
