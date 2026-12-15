use super::*;

#[test]
fn thermal_zones_count_only_when_plausible() {
    assert_eq!(zone_c(&[290.0, 290.0]), None, "16.9 °C on a running PC is a placeholder zone");
    assert_eq!(zone_c(&[330.15, 300.0]), Some(57.0));
    assert_eq!(zone_c(&[]), None);
}

#[test]
fn a_live_reading_is_sane() {
    let mut p = Probe::open();
    p.read();
    std::thread::sleep(std::time::Duration::from_millis(300));
    let r = p.read();
    assert!((0.0..=100.0).contains(&r.cpu_pct) && (0.0..=100.0).contains(&r.dpc_pct), "{r:?}");
    assert!(r.heat.cpu_pct_of_max.is_some_and(|v| v > 0.0), "every Windows 10+ PC has % of Maximum Frequency: {r:?}");
    assert!(r.heat.cpu_busy_pct.is_some());
    if crate::gpu::nvml::get().is_some() {
        assert!(r.gpu_clock_mhz.is_some() && r.heat.gpu_bits.is_some(), "{r:?}");
    }
    println!("{r:?}");
}
