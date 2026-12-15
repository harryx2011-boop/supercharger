use super::*;
use crate::alerts::Queue;

const NOON: u64 = 1_762_603_200;
const GPU_IDLE: u64 = 0x1;
const SW_POWER_CAP: u64 = 0x4;

fn gpu(bits: u64, fan_curve: bool) -> Reading {
    Reading { gpu_bits: Some(bits), gpu_temp_c: Some(87.0), fan_curve, ..Reading::default() }
}

/// Six checks 5 s apart: 30 s slowed.
fn run(h: &mut Heat, r: &Reading, from: u64) -> Vec<Alert> {
    (0..6).flat_map(|i| h.update(r, 5, from + i * 5)).collect()
}

#[test]
fn d5_slowed_for_30_s_gives_one_overheat_alert_naming_the_cause() {
    let (mut h, mut q) = (Heat::default(), Queue::new());
    let hot = gpu(HW_THERMAL, false);
    assert!((0..5).flat_map(|i| h.update(&hot, 5, NOON + i * 5)).next().is_none(), "25 s is not yet");
    let alerts = h.update(&hot, 5, NOON + 25);
    assert_eq!(alerts.len(), 1);
    let a = &alerts[0];
    assert_eq!((a.cause.as_str(), a.kind, a.critical, a.popup, a.tab.as_str(), a.focus.as_deref()), ("overheat:gpu", AlertKind::Overheat, true, true, "diagnose", Some("heat")));
    assert!(a.body.contains("87") && a.body.contains("dust filters"), "{}", a.body);
    assert!(q.push(a.clone(), 0));
    assert_eq!(h.state().cause, Some(HeatCause::Thermal));
    assert_eq!(h.state().gpu_slow_s, 30);
    assert_eq!(h.state().gpu_reasons, vec![ThrottleReason::Thermal]);

    h.update(&Reading::default(), 5, NOON + 60);
    assert_eq!((h.state().gpu_slow_s, h.state().cause), (0, None), "cooled down");
    let again = run(&mut h, &hot, NOON + 3_600);
    assert!(!again.is_empty() && again.into_iter().all(|a| !q.push(a, 0)), "a second slowdown that day gives none");
}

#[test]
fn a_gentle_fan_curve_power_limits_and_the_cpu_name_their_own_cause() {
    let fan = run(&mut Heat::default(), &gpu(SW_THERMAL, true), NOON);
    assert!(fan[0].body.contains("fan curve is too gentle"), "{}", fan[0].body);
    let power = run(&mut Heat::default(), &gpu(POWER_BRAKE, false), NOON);
    assert!(power[0].body.contains("power limit"), "{}", power[0].body);
    let cpu = Reading { cpu_perf_limit: Some(60.0), cpu_pct_of_max: Some(60.0), cpu_busy_pct: Some(80.0), ..Reading::default() };
    let a = run(&mut Heat::default(), &cpu, NOON);
    assert_eq!(a[0].cause, "overheat:cpu");
    assert!(a[0].body.contains("power plan"), "{}", a[0].body);
    let hot_cpu = Reading { cpu_passive_limit: Some(70.0), ..cpu };
    assert!(run(&mut Heat::default(), &hot_cpu, NOON)[0].body.contains("dust filters"));
}

#[test]
fn a_power_capped_or_idle_chip_is_not_slowed() {
    let mut h = Heat::default();
    assert!(run(&mut h, &gpu(SW_POWER_CAP | GPU_IDLE, false), NOON).is_empty(), "boosting to the power cap is normal");
    let idle_cpu = Reading { cpu_pct_of_max: Some(40.0), cpu_busy_pct: Some(5.0), cpu_perf_limit: Some(100.0), ..Reading::default() };
    assert!(run(&mut h, &idle_cpu, NOON).is_empty(), "an idle processor clocks down on purpose");
    assert_eq!(h.state().cpu_pct_of_max, Some(40.0));
}
