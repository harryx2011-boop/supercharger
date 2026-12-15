//! Diagnose types shared by the service and its clients (plan 2026-11-09-v0.3, goals 2-5).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StutterKind {
    Frame,
    Hang,
    Input,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BootDelayKind {
    App,
    Service,
    Driver,
    Other,
}

/// One Diagnostics-Performance degradation event (ids 101-110).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootDelay {
    pub t: u64,
    pub event_id: u16,
    pub name: String,
    pub kind: BootDelayKind,
    pub ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThrottleReason {
    Thermal,
    Power,
    Other,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HeatState {
    pub cpu_pct_of_max: Option<f32>,
    pub cpu_temp_c: Option<f32>,
    /// Seconds the CPU has been running below its rated speed, 0 when not slowed.
    pub cpu_slow_s: u32,
    pub gpu_temp_c: Option<f32>,
    pub gpu_reasons: Vec<ThrottleReason>,
    pub gpu_slow_s: u32,
    /// Why the chip that has been slowed longest is slowed; None when neither is.
    #[serde(default)]
    pub cause: Option<HeatCause>,
}

/// What makes a chip slow itself down: heat, a power cap, or Supercharger's own fan curve
/// running too gently for the heat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeatCause {
    Thermal,
    Power,
    Fan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chip {
    Cpu,
    Gpu,
}

/// The fix for a slowed chip, in plain words (alert body and `heat_status` advice).
pub fn advice(cause: HeatCause, chip: Chip) -> &'static str {
    match (cause, chip) {
        (HeatCause::Fan, _) => "Your fan curve is too gentle for this load. Raise it on the GPU tab.",
        (HeatCause::Thermal, Chip::Gpu) => "Raise the fan curve on the GPU tab, and clean the dust filters and fans.",
        (HeatCause::Thermal, Chip::Cpu) => "Clean the dust filters and fans, and check that the cooler sits firmly on the processor.",
        (HeatCause::Power, Chip::Gpu) => "The card hit a hard power limit. Lower the power limit a little on the GPU tab, and check its power cables.",
        (HeatCause::Power, Chip::Cpu) => "Windows or the BIOS is holding the processor back. Pick the Balanced or High performance power plan.",
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Leak {
    pub pid: u32,
    pub name: String,
    pub private_bytes: u64,
    pub growth_bytes: u64,
    pub since_t: u64,
    pub mb_per_h: f32,
}

/// "900 MB" or "3.2 GB", as the reasons and alerts write sizes.
pub fn bytes_text(bytes: u64) -> String {
    const GB: f64 = 1_073_741_824.0;
    if bytes as f64 >= GB {
        format!("{:.1} GB", bytes as f64 / GB)
    } else {
        format!("{:.0} MB", bytes as f64 / 1_048_576.0)
    }
}

/// One suspect behind a stutter, with the numbers that point at it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Suspect {
    pub name: String,
    /// 0 for the system itself (drivers, the GPU slowing down).
    pub pid: u32,
    /// 0-100.
    pub score: u32,
    pub evidence: Vec<String>,
}

/// One value per recorded second, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Series {
    pub t: Vec<u64>,
    pub cpu: Vec<f32>,
    /// DPC plus interrupt time, percent of the machine.
    pub dpc_pct: Vec<f32>,
    pub hard_faults: Vec<u32>,
    pub gpu_clock_mhz: Vec<Option<u32>>,
    pub gpu_temp_c: Vec<Option<u32>>,
    /// Why the GPU was slowed that second, the worst reason first.
    pub throttle: Vec<Option<ThrottleReason>>,
}

/// `%ProgramData%\Supercharge\stutters\<id>.json`, written by the service, read by the app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StutterFile {
    /// Unix milliseconds of the mark.
    pub id: u64,
    pub t: u64,
    pub kind: StutterKind,
    pub app: String,
    pub window_s: u32,
    pub suspects: Vec<Suspect>,
    pub series: Series,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stutter_file_uses_the_contract_names() {
        let f = StutterFile {
            id: 1_762_603_200_000,
            t: 1_762_603_200,
            kind: StutterKind::Hang,
            app: "chrome".into(),
            window_s: 300,
            suspects: vec![Suspect { name: "Updater.exe".into(), pid: 9, score: 80, evidence: vec!["Disk 120 MB/s".into()] }],
            series: Series { t: vec![1], cpu: vec![5.0], dpc_pct: vec![0.5], hard_faults: vec![3], gpu_clock_mhz: vec![Some(1_800)], gpu_temp_c: vec![None], throttle: vec![Some(ThrottleReason::Thermal)] },
        };
        let v = serde_json::to_value(&f).unwrap();
        for key in ["id", "t", "kind", "app", "windowS", "suspects", "series"] {
            assert!(v.get(key).is_some(), "{key} in {v}");
        }
        for key in ["t", "cpu", "dpcPct", "hardFaults", "gpuClockMhz", "gpuTempC", "throttle"] {
            assert!(v["series"].get(key).is_some(), "series.{key} in {v}");
        }
        assert_eq!(v["kind"], "hang");
        assert_eq!(v["series"]["throttle"][0], "thermal");
        assert_eq!(serde_json::from_value::<StutterFile>(v).unwrap(), f);
    }

    #[test]
    fn sizes_read_in_mb_then_gb() {
        assert_eq!(bytes_text(900 * 1_048_576), "900 MB");
        assert_eq!(bytes_text(3_435_973_837), "3.2 GB");
        assert_eq!(bytes_text(0), "0 MB");
    }

    #[test]
    fn heat_names_its_cause_and_the_fix() {
        let h: HeatState = serde_json::from_str(r#"{"cpu_pct_of_max":null,"cpu_temp_c":null,"cpu_slow_s":0,"gpu_temp_c":null,"gpu_reasons":[],"gpu_slow_s":0}"#).unwrap();
        assert_eq!(h.cause, None, "a reply without a cause still reads");
        assert!(advice(HeatCause::Fan, Chip::Gpu).contains("fan curve"));
        assert!(advice(HeatCause::Thermal, Chip::Gpu).contains("filters"));
        assert!(advice(HeatCause::Power, Chip::Gpu).contains("power limit"));
        assert!(advice(HeatCause::Thermal, Chip::Cpu).contains("filters"));
        assert!(advice(HeatCause::Power, Chip::Cpu).contains("power plan"));
    }
}
