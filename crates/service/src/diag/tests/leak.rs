use super::*;

const MB: u64 = 1_048_576;
const T0: u64 = 1_762_603_200;

/// One point every 5 minutes from T0, `f(i)` MB.
fn series(n: u64, f: impl Fn(u64) -> u64) -> Vec<(u64, u64)> {
    (0..n).map(|i| (T0 + i * EVERY_S, f(i) * MB)).collect()
}

#[test]
fn d6_a_steady_two_hour_rise_is_a_leak() {
    let steady = series(25, |i| 1_000 + 25 * i);
    let (since, growth) = rise(&steady).expect("600 MB over 2 h");
    assert_eq!((since, growth), (T0, 600 * MB));
    let with_dips = series(25, |i| 1_000 + 25 * i - if i % 3 == 2 { 20 } else { 0 });
    assert!(rise(&with_dips).is_some(), "small dips from the garbage collector are still a rise");
}

#[test]
fn d6_a_rise_that_falls_back_or_is_too_short_or_one_jump_is_not() {
    let mut falls_back = series(25, |i| 1_000 + 25 * i);
    falls_back.push((T0 + 25 * EVERY_S, 1_050 * MB));
    assert_eq!(rise(&falls_back), None, "fell back to where it started");
    assert_eq!(rise(&series(12, |i| 1_000 + 60 * i)), None, "one hour is not long enough");
    assert_eq!(rise(&series(25, |i| if i == 0 { 1_000 } else { 2_000 })), None, "one jump, then flat, is not steady");
    assert_eq!(rise(&series(25, |i| 1_000 + 5 * i)), None, "120 MB in 2 h is too little to matter");
}

#[test]
fn the_watch_follows_each_process_and_forgets_ended_ones() {
    let mut w = LeakWatch::default();
    let mut leaks = vec![];
    for i in 0..25 {
        let t = T0 + i * EVERY_S;
        leaks = w.update(t, &[(7, 111, "Discord.exe", (1_000 + 25 * i) * MB), (8, 222, "steady.exe", 500 * MB)]);
    }
    assert_eq!(leaks.len(), 1);
    let l = &leaks[0];
    assert_eq!((l.pid, l.name.as_str(), l.growth_bytes, l.private_bytes, l.since_t), (7, "Discord.exe", 600 * MB, 1_600 * MB, T0));
    assert!((l.mb_per_h - 300.0).abs() < 0.5, "{}", l.mb_per_h);
    assert_eq!(w.leaks(), leaks);
    assert!(w.update(T0 + 26 * EVERY_S, &[(7, 999, "other.exe", 100 * MB)]).is_empty(), "pid 7 reused by a new process starts over");
    assert_eq!(w.tracked(), 1);
}

#[test]
fn a_leak_alert_says_how_much_since_when_and_the_fix() {
    let l = Leak { pid: 7, name: "Discord.exe".into(), private_bytes: 4 << 30, growth_bytes: 3_435_973_837, since_t: T0, mb_per_h: 400.0 };
    let a = alert(&l, "14:00", T0 + 7_200);
    assert_eq!(a.t, T0 + 7_200, "dated now, so the once-a-day rule counts today");
    assert_eq!((a.cause.as_str(), a.focus.as_deref(), a.critical, a.popup), ("leak:Discord.exe", Some("leak:Discord.exe"), false, true));
    assert_eq!(a.body, "Discord has grown 3.2 GB since 14:00. Restart it to get the memory back.");
}
