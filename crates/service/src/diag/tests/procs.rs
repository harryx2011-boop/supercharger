use super::*;

fn raw(cpu_100ns: u64, io_bytes: u64, hard_faults: u32) -> Raw {
    Raw { pid: 9, create: 1, name: "x.exe".into(), cpu_100ns, private_bytes: 0, io_bytes, hard_faults }
}

#[test]
fn rates_come_from_deltas_over_the_machine() {
    // Half a second of CPU time over one second on 4 cores: 12.5 % of the machine.
    let (cpu, io, faults) = rate(&raw(10_000_000, 1_000, 5), &raw(15_000_000, 3_001_000, 25), 1.0, 4);
    assert_eq!((cpu, io, faults), (12.5, 3_000_000, 20));
    assert_eq!(rate(&raw(15, 9, 9), &raw(10, 1, 1), 1.0, 4), (0.0, 0, 0), "counters that went backwards read as zero");
    assert_eq!(rate(&raw(0, 0, 0), &raw(10, 10, 1), 0.0, 4), (0.0, 0, 1), "no time passed: no rate");
}

#[test]
fn the_layout_matches_windows() {
    assert_eq!(size_of::<Spi>(), 256);
}

#[test]
fn a_live_snapshot_sees_this_process() {
    let mut buf = Vec::new();
    let all = snapshot(&mut buf);
    let me = all.iter().find(|r| r.pid == std::process::id()).expect("this process");
    assert!(me.name.to_ascii_lowercase().starts_with("supercharge_service"), "{}", me.name);
    assert!(me.private_bytes > 0 && me.cpu_100ns > 0 && me.create > 0, "{me:?}");
    assert!(all.iter().any(|r| r.pid == 4 && &*r.name == "System"));
    assert!(all.iter().all(|r| r.pid != 0), "the idle process is not a program");
    let mut p = Procs::default();
    p.read(&HashMap::new());
    std::thread::sleep(std::time::Duration::from_millis(300));
    let round = p.read(&HashMap::new());
    assert!(round.points.iter().all(|p| (0.0..=100.0).contains(&p.cpu_pct)));
    println!("{} processes, {} hard faults in 0.3 s", round.raw.len(), round.hard_faults);
}
