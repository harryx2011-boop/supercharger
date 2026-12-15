//! Who to blame for a stutter (goal 2): each process's last 10 s against its own usual in the
//! rest of the recorded window, plus the system itself (drivers' DPC time, a GPU slowing down).

use std::collections::HashMap;

use supercharge_core::diag::{bytes_text, Suspect, ThrottleReason};

use super::ring::Sample;

/// The seconds before the mark that are compared with the rest of the window.
pub const RECENT_S: u64 = 10;
/// Suspects shown, worst first.
const SHOWN: usize = 5;
const MB: f32 = 1_048_576.0;

#[derive(Default)]
struct Totals {
    name: String,
    cpu: f32,
    gpu: f32,
    io: f32,
    faults: f32,
    base_cpu: f32,
    first_private: Option<u64>,
    last_private: u64,
}

fn mean(sum: f32, n: usize) -> f32 {
    if n == 0 { 0.0 } else { sum / n as f32 }
}

pub fn suspects(window: &[Sample]) -> Vec<Suspect> {
    let Some(end) = window.last().map(|s| s.t) else { return vec![] };
    let (base, recent): (Vec<&Sample>, Vec<&Sample>) = window.iter().partition(|s| s.t + RECENT_S <= end);
    let mut by_pid: HashMap<u32, Totals> = HashMap::new();
    for s in window {
        let late = s.t + RECENT_S > end;
        for p in &s.procs {
            let t = by_pid.entry(p.pid).or_default();
            t.name = p.name.to_string();
            t.first_private.get_or_insert(p.private_bytes);
            t.last_private = p.private_bytes;
            if late {
                t.cpu += p.cpu_pct;
                t.gpu += p.gpu_pct;
                t.io += p.io_bps as f32;
                t.faults += p.hard_faults as f32;
            } else {
                t.base_cpu += p.cpu_pct;
            }
        }
    }
    let window_min = (window.len() as f32 / 60.0).round().max(1.0);
    let mut out: Vec<Suspect> = by_pid.into_iter().filter_map(|(pid, t)| process(pid, t, recent.len(), base.len(), window_min)).collect();
    out.extend(drivers(&recent, &base));
    out.extend(gpu(&recent, &base));
    out.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.name.cmp(&b.name)));
    out.truncate(SHOWN);
    out
}

fn suspect(name: String, pid: u32, points: f32, evidence: Vec<String>) -> Option<Suspect> {
    let score = points.clamp(0.0, 100.0).round() as u32;
    (score >= 10 && !evidence.is_empty()).then_some(Suspect { name, pid, score, evidence })
}

fn process(pid: u32, t: Totals, recent: usize, base: usize, window_min: f32) -> Option<Suspect> {
    let (cpu, base_cpu) = (mean(t.cpu, recent), mean(t.base_cpu, base));
    let (gpu, io_mb, faults) = (mean(t.gpu, recent), mean(t.io, recent) / MB, mean(t.faults, recent));
    let grew = t.last_private.saturating_sub(t.first_private.unwrap_or(t.last_private));
    let grew_mb = grew as f32 / MB;
    let points = cpu + (cpu - base_cpu).max(0.0) + io_mb + faults / 10.0 + gpu / 2.0 + grew_mb / 10.0;
    let mut evidence = Vec::new();
    if cpu >= 5.0 {
        evidence.push(format!("CPU {cpu:.0}% in the last {RECENT_S} s (usually {base_cpu:.0}%)"));
    }
    if io_mb >= 5.0 {
        evidence.push(format!("Disk {io_mb:.0} MB/s in the last {RECENT_S} s"));
    }
    if faults >= 50.0 {
        evidence.push(format!("{faults:.0} hard faults a second: memory read back from disk"));
    }
    if gpu >= 20.0 {
        evidence.push(format!("GPU {gpu:.0}%"));
    }
    if grew_mb >= 200.0 {
        evidence.push(format!("Grew {} in the last {window_min:.0} minutes", bytes_text(grew)));
    }
    suspect(t.name, pid, points, evidence)
}

fn drivers(recent: &[&Sample], base: &[&Sample]) -> Option<Suspect> {
    let now = mean(recent.iter().map(|s| s.dpc_pct).sum(), recent.len());
    let usual = mean(base.iter().map(|s| s.dpc_pct).sum(), base.len());
    if now < 3.0 {
        return None;
    }
    let evidence = vec![format!("DPC and interrupt time {now:.1}% (usually {usual:.1}%): a driver is holding the processor")];
    suspect("Drivers".into(), 0, now * 8.0, evidence)
}

fn gpu(recent: &[&Sample], base: &[&Sample]) -> Option<Suspect> {
    let slowed: Vec<ThrottleReason> = recent.iter().filter_map(|s| s.gpu_slow).collect();
    if slowed.is_empty() {
        return None;
    }
    let why = if slowed.contains(&ThrottleReason::Thermal) {
        "heat"
    } else if slowed.contains(&ThrottleReason::Power) {
        "a power limit"
    } else {
        "a hardware slowdown"
    };
    let mut evidence = vec![format!("Slowed itself down for {why} for {} of the last {RECENT_S} s", slowed.len())];
    let low = recent.iter().filter(|s| s.gpu_slow.is_some()).filter_map(|s| s.gpu_clock_mhz).min();
    let clocks: Vec<u32> = base.iter().filter_map(|s| s.gpu_clock_mhz).collect();
    if let (Some(low), false) = (low, clocks.is_empty()) {
        let usual = clocks.iter().sum::<u32>() / clocks.len() as u32;
        evidence.push(format!("Clock {low} MHz (usually {usual} MHz)"));
    }
    suspect("Graphics card".into(), 0, slowed.len() as f32 * 10.0, evidence)
}

#[cfg(test)]
#[path = "tests/suspects.rs"]
mod tests;
