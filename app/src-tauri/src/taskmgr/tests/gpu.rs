use super::*;

#[test]
fn pids_come_out_of_pdh_instance_names() {
    assert_eq!(pid_of("pid_1234_luid_0x00000000_0x0000D1B6_phys_0_eng_0_engtype_3D"), Some(1234));
    assert_eq!(pid_of("pid_8_luid_0x00000000_0x0000D1B6_phys_0"), Some(8));
    assert_eq!(pid_of("_Total"), None);
    assert_eq!(pid_of("pid_x_luid"), None);
}

#[test]
fn gpu_percent_is_the_busiest_engine_and_vram_sums() {
    let e = |n: &str, v: f64| (n.to_string(), v);
    let engines = vec![
        e("pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 30.0),
        e("pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 15.0), // a second context on the same engine
        e("pid_1_luid_0x0_0x1_phys_0_eng_3_engtype_VideoDecode", 40.0),
        e("pid_2_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 250.0),
    ];
    let by = engine_by_pid(engines);
    assert_eq!(by[&1], 45.0);
    assert_eq!(by[&2], 100.0, "clamped");
    let mem = vram_by_pid(vec![("pid_1_luid_0x0_0x1_phys_0".into(), 100), ("pid_1_luid_0x0_0x2_phys_0".into(), 50), ("pid_3_luid_0x0_0x1_phys_0".into(), 7)]);
    assert_eq!((mem[&1], mem[&3]), (150, 7));
}

#[test]
fn live_counters_open_and_read() {
    let Some(c) = Counters::open() else { return }; // no GPU counters on this machine
    std::thread::sleep(std::time::Duration::from_millis(300));
    let (util, vram) = c.read().expect("read");
    assert!(util.values().all(|p| (0.0..=100.0).contains(p)));
    println!("gpu: {} pids with engine time, {} with VRAM, top {:?}", util.len(), vram.len(), vram.iter().max_by_key(|(_, b)| **b).map(|(p, b)| (p, b >> 20)));
}
