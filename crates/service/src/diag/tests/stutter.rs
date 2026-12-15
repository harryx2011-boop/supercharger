use super::*;
use crate::diag::ring::Sample;

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sc-stutters-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    v.sort();
    v
}

#[test]
fn d7_stutter_marks_cool_down_for_30_s() {
    let mut c = Cooldown::default();
    assert_eq!(c.take(1_000_000), Ok(()));
    assert_eq!(c.take(1_010_000), Err(20));
    assert_eq!(c.take(1_029_500), Err(1), "rounds up");
    assert_eq!(c.take(1_030_000), Ok(()));
}

#[test]
fn d2_a_hang_mark_writes_one_file_and_nothing_else_writes() {
    let dir = temp_dir("d2");
    let mut r = Recorder::default();
    for t in 1..=400 {
        r.tick(Sample { t, cpu_pct: 10.0, ..Sample::default() });
    }
    assert!(files(&dir).is_empty(), "five minutes of samples wrote nothing");
    let now_ms = 400_000;
    let f = r.mark(StutterKind::Hang, "chrome".into(), now_ms, Some(&dir)).unwrap();
    assert_eq!((f.id, f.t, f.window_s, f.series.t.len()), (now_ms, 400, 300, 300));
    assert_eq!(files(&dir), vec![format!("{now_ms}.json")]);
    let read: StutterFile = serde_json::from_slice(&std::fs::read(dir.join(format!("{now_ms}.json"))).unwrap()).unwrap();
    assert_eq!(read, f);
    assert_eq!(r.mark(StutterKind::Hang, "chrome".into(), now_ms + 10_000, Some(&dir)).unwrap_err(), 20);
    assert_eq!(files(&dir).len(), 1, "a mark inside the cooldown writes nothing");
    r.mark(StutterKind::Hang, "chrome".into(), now_ms + 30_000, Some(&dir)).unwrap();
    assert_eq!(files(&dir).len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn old_and_surplus_stutter_files_are_pruned() {
    let dir = temp_dir("prune");
    let now_ms = 100 * 86_400_000;
    let old = now_ms - (KEEP_DAYS + 1) * 86_400_000;
    std::fs::write(dir.join(format!("{old}.json")), "{}").unwrap();
    for i in 0..KEEP_FILES as u64 + 5 {
        std::fs::write(dir.join(format!("{}.json", now_ms - i * 1_000)), "{}").unwrap();
    }
    std::fs::write(dir.join("notes.txt"), "kept").unwrap();
    std::fs::write(dir.join("123.tmp"), "half a file from a crash").unwrap();
    prune(&dir, now_ms);
    let left = files(&dir);
    assert_eq!(left.len(), KEEP_FILES + 1, "{left:?}");
    assert!(left.contains(&"notes.txt".to_string()), "only stutter files are touched");
    assert!(!left.contains(&format!("{old}.json")));
    assert!(!left.contains(&"123.tmp".to_string()), "a half-written file from a crash goes");
    assert!(!left.contains(&format!("{}.json", now_ms - (KEEP_FILES as u64 + 4) * 1_000)), "the oldest surplus goes");
    let _ = std::fs::remove_dir_all(&dir);
}
