use super::*;
use supercharge_core::diag::{StutterKind, Suspect};
use supercharge_core::protocol::ErrorCode;

#[test]
fn d7_stutter_mark_answers_marked_then_cooldown_and_saves_nothing_from_a_test() {
    assert!(!STATE.lock().unwrap().persist, "only spawn() may write stutter files");
    let Response::Marked { id } = handle(Request::StutterMark { kind: StutterKind::Hang, pid: Some(std::process::id()) }) else { panic!("not marked") };
    assert!(id > 1_700_000_000_000, "unix ms: {id}");
    match handle(Request::StutterMark { kind: StutterKind::Hang, pid: None }) {
        Response::Cooldown { retry_after_s } => assert!((29..=30).contains(&retry_after_s), "{retry_after_s}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_read_verbs_answer_their_replies() {
    assert!(matches!(handle(Request::HeatStatus), Response::Heat { .. }));
    assert!(matches!(handle(Request::Leaks), Response::Leaks { .. }));
    match handle(Request::BootDetail) {
        Response::BootDetail { .. } => {}
        Response::Error { code: ErrorCode::BadRequest, detail: Some(d) } => assert!(d.contains("Diagnostics-Performance"), "{d}"),
        other => panic!("{other:?}"),
    }
    assert!(matches!(handle(Request::Ping), Response::Error { .. }), "not a diag verb");
}

#[test]
fn a_stutter_alert_names_the_app_the_time_and_the_top_suspect() {
    let file = StutterFile {
        id: 1_762_603_200_000,
        t: 1_762_603_200,
        kind: StutterKind::Hang,
        app: "chrome".into(),
        window_s: 300,
        suspects: vec![Suspect { name: "Updater.exe".into(), pid: 9, score: 90, evidence: vec!["Disk 150 MB/s in the last 10 s".into()] }],
        series: Default::default(),
    };
    let a = stutter_alert(&file, "21:14");
    assert_eq!((a.cause.as_str(), a.critical, a.popup, a.tab.as_str()), ("stutter", false, true, "diagnose"));
    assert_eq!(a.focus.as_deref(), Some("stutter:1762603200000"));
    assert_eq!(a.title, "chrome stopped responding at 21:14");
    assert_eq!(a.body, "Most likely Updater.exe: Disk 150 MB/s in the last 10 s.");
    assert!(local_hhmm(1_762_603_200).len() == 5 && local_hhmm(1_762_603_200).contains(':'));
}

fn own_cpu_100ns() -> u64 {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let ft = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    let (mut c, mut e, mut k, mut u): (FILETIME, FILETIME, FILETIME, FILETIME) = unsafe { std::mem::zeroed() };
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) };
    ft(k) + ft(u)
}

/// Live: 60 one-second recorder steps on this PC, as the service runs them.
#[test]
#[ignore]
fn d8_the_recorder_stays_under_1_pct_cpu() {
    let (mut probe, mut procs, mut leaks) = (probe::Probe::open(), procs::Procs::default(), leak::LeakWatch::default());
    let mut buf = Vec::new();
    let private = |buf: &mut Vec<u64>| procs::snapshot(buf).into_iter().find(|r| r.pid == std::process::id()).map_or(0, |r| r.private_bytes);
    step(0, now_s(), &mut probe, &mut procs, &mut leaks);
    let (before_mem, cpu0, wall) = (private(&mut buf), own_cpu_100ns(), Instant::now());
    for tick in 1..=60u64 {
        std::thread::sleep(Duration::from_secs(1));
        step(tick, now_s(), &mut probe, &mut procs, &mut leaks);
    }
    let busy_s = (own_cpu_100ns() - cpu0) as f64 / 1e7;
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
    let one_core_pct = 100.0 * busy_s / wall.elapsed().as_secs_f64();
    let machine_pct = one_core_pct / cores;
    let after_mem = private(&mut buf);
    println!(
        "D8: {busy_s:.3} s CPU in {:.1} s: {one_core_pct:.2}% of one core, {machine_pct:.3}% of the machine ({cores} threads); private {} -> {} MB; ring {} samples",
        wall.elapsed().as_secs_f64(),
        before_mem >> 20,
        after_mem >> 20,
        state().recorder.len()
    );
    assert!(machine_pct < 1.0, "{machine_pct}%");
}
