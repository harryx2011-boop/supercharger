//! The recorder's system readings each second: CPU busy (GetSystemTimes), DPC and interrupt
//! time, processor speed limits and thermal zones (PDH), and the GPU's clock, temperature,
//! slowdown reasons and per-process use (NVML).

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use super::heat;
use crate::gpu::nvml::{self, CLOCK_GRAPHICS};
use crate::sampler::{cpu_pct, system_times, Counter, Query};

const DPC: &str = r"\Processor(_Total)\% DPC Time";
const INTERRUPT: &str = r"\Processor(_Total)\% Interrupt Time";
const PCT_OF_MAX: &str = r"\Processor Information(_Total)\% of Maximum Frequency";
const PERF_LIMIT: &str = r"\Processor Information(_Total)\% Performance Limit";
const PASSIVE: &str = r"\Thermal Zone Information(*)\% Passive Limit";
const ZONE_TEMP: &str = r"\Thermal Zone Information(*)\Temperature";

struct Counters {
    q: Query,
    dpc: Option<Counter>,
    interrupt: Option<Counter>,
    pct_of_max: Option<Counter>,
    perf_limit: Option<Counter>,
    passive: Option<Counter>,
    zone_temp: Option<Counter>,
}

#[derive(Debug, Default)]
pub struct Reading {
    pub cpu_pct: f32,
    /// DPC plus interrupt time.
    pub dpc_pct: f32,
    pub heat: heat::Reading,
    pub gpu_clock_mhz: Option<u32>,
    pub gpu_temp_c: Option<u32>,
    /// pid -> GPU % over the last couple of seconds.
    pub gpu_procs: HashMap<u32, u32>,
}

/// The hottest thermal zone in °C, from Kelvin. Many boards expose a placeholder zone that never
/// changes from a room-cold value, so anything outside 25-110 °C is left out.
pub fn zone_c(kelvin: &[f64]) -> Option<f32> {
    let hottest = kelvin.iter().copied().fold(f64::NAN, f64::max) - 273.15;
    (25.0..=110.0).contains(&hottest).then(|| hottest.round() as f32)
}

pub struct Probe {
    pdh: Option<Counters>,
    cpu: Option<(u64, u64, u64)>,
}

impl Probe {
    pub fn open() -> Self {
        let pdh = Query::open().map(|q| Counters {
            dpc: q.add(DPC),
            interrupt: q.add(INTERRUPT),
            pct_of_max: q.add(PCT_OF_MAX),
            perf_limit: q.add(PERF_LIMIT),
            passive: q.add(PASSIVE),
            zone_temp: q.add(ZONE_TEMP),
            q,
        });
        Self { pdh, cpu: system_times() }
    }

    pub fn read(&mut self) -> Reading {
        let times = system_times();
        let cpu = self.cpu.zip(times).and_then(|(a, b)| cpu_pct(a, b));
        self.cpu = times;
        let mut r = Reading { cpu_pct: cpu.unwrap_or(0.0), ..Reading::default() };
        r.heat.cpu_busy_pct = cpu;
        if let Some(c) = self.pdh.as_ref().filter(|c| c.q.collect()) {
            let v = |c: Option<Counter>| c.and_then(Query::value).map(|v| v as f32);
            r.dpc_pct = (v(c.dpc).unwrap_or(0.0) + v(c.interrupt).unwrap_or(0.0)).clamp(0.0, 100.0);
            r.heat.cpu_pct_of_max = v(c.pct_of_max);
            r.heat.cpu_perf_limit = v(c.perf_limit);
            r.heat.cpu_passive_limit = c.passive.and_then(Query::items).and_then(|v| v.into_iter().reduce(f64::min)).map(|v| v as f32);
            r.heat.cpu_temp_c = c.zone_temp.and_then(Query::items).and_then(|k| zone_c(&k));
        }
        if let Some(n) = nvml::get() {
            r.gpu_clock_mhz = n.clock_mhz(CLOCK_GRAPHICS);
            r.gpu_temp_c = n.temp_c();
            r.heat.gpu_temp_c = r.gpu_temp_c.map(|t| t as f32);
            r.heat.gpu_bits = n.throttle_reasons();
            r.heat.fan_curve = crate::gpu::fan::active();
            let since_us = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64).saturating_sub(2_000_000);
            r.gpu_procs = n.process_util(since_us).into_iter().collect();
        }
        r
    }
}

#[cfg(test)]
#[path = "tests/probe.rs"]
mod tests;
