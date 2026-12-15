//! The stutter recorder's memory (goal 2): one sample per second for the last five minutes, in
//! memory only. Per process it keeps the busiest few each second, which is all a suspect needs.

use std::collections::VecDeque;
use std::sync::Arc;

use supercharge_core::diag::ThrottleReason;

pub const WINDOW_S: u64 = 300;
/// Processes kept per second by activity (CPU, GPU, I/O, hard faults) ...
pub const BUSIEST: usize = 16;
/// ... and by private bytes, so a process that balloons while idle is still seen.
pub const BIGGEST: usize = 4;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProcPoint {
    pub pid: u32,
    pub name: Arc<str>,
    /// Percent of the whole machine over the last second.
    pub cpu_pct: f32,
    pub private_bytes: u64,
    /// Read plus write bytes over the last second.
    pub io_bps: u64,
    pub hard_faults: u32,
    pub gpu_pct: f32,
}

impl ProcPoint {
    fn activity(&self) -> f32 {
        self.cpu_pct + self.gpu_pct + self.io_bps as f32 / 1_048_576.0 + self.hard_faults as f32 / 50.0
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sample {
    pub t: u64,
    pub cpu_pct: f32,
    /// DPC plus interrupt time, percent of the machine.
    pub dpc_pct: f32,
    /// Hard faults over the last second, every process.
    pub hard_faults: u32,
    pub gpu_clock_mhz: Option<u32>,
    pub gpu_temp_c: Option<u32>,
    pub gpu_slow: Option<ThrottleReason>,
    pub procs: Vec<ProcPoint>,
}

#[derive(Default)]
pub struct Ring {
    samples: VecDeque<Sample>,
}

impl Ring {
    pub fn push(&mut self, s: Sample) {
        let now = s.t;
        self.samples.push_back(s);
        while self.samples.front().is_some_and(|f| f.t + WINDOW_S <= now) {
            self.samples.pop_front();
        }
    }

    pub fn window(&self) -> Vec<Sample> {
        self.samples.iter().cloned().collect()
    }
}

/// The `BUSIEST` by activity plus the `BIGGEST` of the rest by private bytes.
pub fn keep_busiest(mut procs: Vec<ProcPoint>) -> Vec<ProcPoint> {
    procs.sort_by(|a, b| b.activity().total_cmp(&a.activity()));
    let mut rest = procs.split_off(BUSIEST.min(procs.len()));
    rest.sort_by_key(|p| std::cmp::Reverse(p.private_bytes));
    rest.truncate(BIGGEST);
    procs.extend(rest);
    procs
}

#[cfg(test)]
#[path = "tests/ring.rs"]
mod tests;
