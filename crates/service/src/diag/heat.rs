//! Overheat alert (goal 4): every 5 s, is the CPU or GPU slowing itself down, and why? 30 s in
//! a row raises an alert naming the cause and the fix; alerts.rs keeps one per cause a day.

use supercharge_core::alerts::{Alert, AlertKind};
use supercharge_core::diag::{advice, Chip, HeatCause, HeatState, ThrottleReason};

/// Slowed this long in a row before the alert.
pub const ALERT_AFTER_S: u32 = 30;
/// `nvmlClocksEventReason*` bits.
pub const HW_SLOWDOWN: u64 = 0x8;
pub const SW_THERMAL: u64 = 0x20;
pub const HW_THERMAL: u64 = 0x40;
pub const POWER_BRAKE: u64 = 0x80;

/// One check's raw readings; None where this PC does not report it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Reading {
    /// PDH `% of Maximum Frequency`.
    pub cpu_pct_of_max: Option<f32>,
    /// PDH `% Performance Limit`: below 100 when firmware holds the processor back.
    pub cpu_perf_limit: Option<f32>,
    /// Lowest thermal zone `% Passive Limit`: below 100 when a zone cools the processor.
    pub cpu_passive_limit: Option<f32>,
    pub cpu_busy_pct: Option<f32>,
    pub cpu_temp_c: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub gpu_bits: Option<u64>,
    /// Supercharger's own fan curve is driving the GPU fans.
    pub fan_curve: bool,
}

/// The slowdowns that matter. Boosting up to the power cap (bit 0x4) is normal under load
/// and an idle GPU clocks down on purpose, so neither counts.
pub fn gpu_reasons(bits: u64) -> Vec<ThrottleReason> {
    let mut out = Vec::new();
    if bits & (SW_THERMAL | HW_THERMAL) != 0 {
        out.push(ThrottleReason::Thermal);
    }
    if bits & POWER_BRAKE != 0 {
        out.push(ThrottleReason::Power);
    }
    if bits & HW_SLOWDOWN != 0 {
        out.push(ThrottleReason::Other);
    }
    out
}

fn gpu_cause(reasons: &[ThrottleReason], fan_curve: bool) -> Option<HeatCause> {
    let heat = if fan_curve { HeatCause::Fan } else { HeatCause::Thermal };
    match reasons {
        [] => None,
        r if r.contains(&ThrottleReason::Thermal) => Some(heat),
        r if r.contains(&ThrottleReason::Power) => Some(HeatCause::Power),
        _ => Some(heat),
    }
}

/// An idle processor clocking down is not slowed; a limit from a thermal zone or the firmware is.
fn cpu_cause(r: &Reading) -> Option<HeatCause> {
    if r.cpu_passive_limit.is_some_and(|p| p < 100.0) || r.cpu_temp_c.is_some_and(|t| t >= 95.0) {
        return Some(HeatCause::Thermal);
    }
    let busy_and_slow = r.cpu_busy_pct.is_some_and(|b| b >= 50.0) && r.cpu_pct_of_max.is_some_and(|f| f < 70.0);
    (r.cpu_perf_limit.is_some_and(|l| l < 90.0) || busy_and_slow).then_some(HeatCause::Power)
}

#[derive(Default)]
pub struct Heat {
    state: HeatState,
    cpu: Option<HeatCause>,
    gpu: Option<HeatCause>,
}

impl Heat {
    pub fn state(&self) -> HeatState {
        self.state.clone()
    }

    /// One check `dt_s` after the last, at unix time `t`.
    pub fn update(&mut self, r: &Reading, dt_s: u32, t: u64) -> Vec<Alert> {
        let reasons = r.gpu_bits.map(gpu_reasons).unwrap_or_default();
        self.gpu = gpu_cause(&reasons, r.fan_curve);
        self.cpu = cpu_cause(r);
        let s = &mut self.state;
        s.cpu_pct_of_max = r.cpu_pct_of_max;
        s.cpu_temp_c = r.cpu_temp_c;
        s.gpu_temp_c = r.gpu_temp_c;
        s.gpu_reasons = reasons;
        s.cpu_slow_s = if self.cpu.is_some() { s.cpu_slow_s + dt_s } else { 0 };
        s.gpu_slow_s = if self.gpu.is_some() { s.gpu_slow_s + dt_s } else { 0 };
        s.cause = if s.gpu_slow_s >= s.cpu_slow_s { self.gpu.or(self.cpu) } else { self.cpu.or(self.gpu) };
        let mut out = Vec::new();
        if let Some(cause) = self.gpu.filter(|_| s.gpu_slow_s >= ALERT_AFTER_S) {
            out.push(alert(Chip::Gpu, cause, s.gpu_slow_s, s.gpu_temp_c, t));
        }
        if let Some(cause) = self.cpu.filter(|_| s.cpu_slow_s >= ALERT_AFTER_S) {
            out.push(alert(Chip::Cpu, cause, s.cpu_slow_s, s.cpu_temp_c, t));
        }
        out
    }
}

fn alert(chip: Chip, cause: HeatCause, slow_s: u32, temp_c: Option<f32>, t: u64) -> Alert {
    let (key, what) = match chip {
        Chip::Gpu => ("overheat:gpu", "graphics card"),
        Chip::Cpu => ("overheat:cpu", "processor"),
    };
    let title = match cause {
        HeatCause::Power => format!("Your {what} is held back by a power limit"),
        HeatCause::Thermal | HeatCause::Fan => format!("Your {what} is slowing down to stay cool"),
    };
    let temp = temp_c.map(|c| format!(" at {c:.0} °C")).unwrap_or_default();
    Alert {
        cause: key.into(),
        t,
        kind: AlertKind::Overheat,
        title,
        body: format!("It has run below full speed for {slow_s} s{temp}. {}", advice(cause, chip)),
        tab: "diagnose".into(),
        focus: Some("heat".into()),
        critical: true,
        popup: true,
        action: None,
    }
}

#[cfg(test)]
#[path = "tests/heat.rs"]
mod tests;
