use super::*;

fn at(t: u64) -> Sample {
    Sample { t, ..Sample::default() }
}

fn proc(pid: u32, cpu_pct: f32, private_bytes: u64) -> ProcPoint {
    ProcPoint { pid, name: format!("p{pid}.exe").into(), cpu_pct, private_bytes, ..ProcPoint::default() }
}

#[test]
fn d1_the_ring_holds_exactly_the_last_300_s() {
    let mut ring = Ring::default();
    for t in 1..=400 {
        ring.push(at(t));
    }
    let w = ring.window();
    assert_eq!(w.len(), 300);
    assert_eq!((w[0].t, w[299].t), (101, 400));
    ring.push(at(1_000));
    assert_eq!(ring.window().iter().map(|s| s.t).collect::<Vec<_>>(), vec![1_000], "a gap drops everything older than 300 s");
}

#[test]
fn only_the_busiest_and_biggest_processes_are_kept_each_second() {
    let mut procs: Vec<ProcPoint> = (1..=100).map(|pid| proc(pid, pid as f32 / 10.0, 1 << 20)).collect();
    procs.push(proc(500, 0.0, 8 << 30));
    let kept = keep_busiest(procs);
    assert_eq!(kept.len(), BUSIEST + BIGGEST);
    assert!(kept.iter().any(|p| p.pid == 500), "the biggest by memory stays even when idle");
    assert!(kept.iter().any(|p| p.pid == 100), "the busiest stays");
    assert!(!kept.iter().any(|p| p.pid == 1), "an idle small process goes");
}
