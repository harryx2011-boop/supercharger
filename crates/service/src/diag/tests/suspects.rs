use super::*;
use crate::diag::ring::ProcPoint;

const MB: u64 = 1_048_576;

fn p(pid: u32, name: &str, cpu_pct: f32, gpu_pct: f32, io_bps: u64, private_bytes: u64) -> ProcPoint {
    ProcPoint { pid, name: name.into(), cpu_pct, gpu_pct, io_bps, private_bytes, hard_faults: 0 }
}

/// Five minutes of a game running steadily; in the last 10 s an updater wakes up and hammers the
/// disk while DPC time jumps.
fn fixture() -> Vec<Sample> {
    (1..=300u64)
        .map(|t| {
            let late = t > 290;
            let mut procs = vec![p(10, "Game.exe", 30.0, 90.0, MB, 2_000 * MB), p(20, "Discord.exe", 0.5, 0.0, 0, 400 * MB)];
            procs.push(if late { p(30, "Updater.exe", 40.0, 0.0, 150 * MB, 300 * MB) } else { p(30, "Updater.exe", 1.0, 0.0, 0, 300 * MB) });
            Sample { t, cpu_pct: 45.0, dpc_pct: if late { 12.0 } else { 0.8 }, gpu_clock_mhz: Some(1_900), procs, ..Sample::default() }
        })
        .collect()
}

#[test]
fn d3_suspects_rank_from_a_fixture_window() {
    let s = suspects(&fixture());
    let names: Vec<&str> = s.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names[0], "Updater.exe", "{s:#?}");
    assert!(s[0].evidence.iter().any(|e| e.starts_with("Disk 150 MB/s")), "{:?}", s[0].evidence);
    assert!(s[0].evidence.iter().any(|e| e.contains("CPU 40%") && e.contains("usually 1%")), "{:?}", s[0].evidence);
    assert!(names.contains(&"Drivers"), "DPC time jumped: {names:?}");
    assert!(!names.contains(&"Discord.exe"), "idle all along: {names:?}");
    assert!(s.windows(2).all(|w| w[0].score >= w[1].score), "worst first");
    assert!(s.iter().all(|s| s.score <= 100 && !s.evidence.is_empty()));
    assert_eq!(s.iter().find(|s| s.name == "Updater.exe").map(|s| s.pid), Some(30));
}

#[test]
fn a_gpu_that_slows_itself_down_is_a_suspect() {
    let mut w = fixture();
    for s in w.iter_mut().rev().take(6) {
        s.gpu_slow = Some(ThrottleReason::Thermal);
        s.gpu_clock_mhz = Some(900);
    }
    let gpu = suspects(&w).into_iter().find(|s| s.name == "Graphics card").expect("gpu suspect");
    assert_eq!(gpu.pid, 0);
    assert!(gpu.evidence.iter().any(|e| e.contains("heat") && e.contains("6 of the last 10 s")), "{:?}", gpu.evidence);
    assert!(gpu.evidence.iter().any(|e| e.contains("900 MHz") && e.contains("usually 1900")), "{:?}", gpu.evidence);
}

#[test]
fn a_quiet_window_has_no_suspects() {
    let w: Vec<Sample> = (1..=300).map(|t| Sample { t, procs: vec![p(1, "idle.exe", 0.2, 0.0, 0, 50 * MB)], ..Sample::default() }).collect();
    assert!(suspects(&w).is_empty());
    assert!(suspects(&[]).is_empty());
}
