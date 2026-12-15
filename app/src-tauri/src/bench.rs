//! Before/after benchmarks (plan 2026-11-07-lively Q87). `latency` is scheduling latency: how
//! late a 1 ms sleep wakes and how long a parked thread takes to wake after a signal, for 3 s;
//! the score is the 99th-percentile wake delay in microseconds (lower is better). `cpu` runs a
//! fixed integer workload on every logical core; the score is million operations per second
//! (higher is better). Results the UI keeps go to `%LOCALAPPDATA%\Supercharge\bench.json`.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const LATENCY_RUN: Duration = Duration::from_secs(3);
const CPU_CHUNKS: u64 = 2048;
const CHUNK_OPS: u64 = 1 << 22;
const HISTORY_CAP: usize = 1000;

/// `%LOCALAPPDATA%\Supercharger\<name>`, creating the folder.
pub(crate) fn data_file(name: &str) -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|p| p.is_absolute()).ok_or("LOCALAPPDATA is not set")?;
    let dir = base.join("Supercharger");
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    Ok(dir.join(name))
}

/// Moves `%LOCALAPPDATA%\Supercharge` and `%APPDATA%\Supercharge` to the Supercharger names once,
/// so data from versions before 1.0.0 is kept (bench, level, agent configs, vault).
pub(crate) fn migrate_legacy_dirs() {
    for var in ["LOCALAPPDATA", "APPDATA"] {
        let Some(base) = std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()) else { continue };
        let (old, new) = (base.join("Supercharge"), base.join("Supercharger"));
        if old.is_dir() && !new.exists() {
            let _ = std::fs::rename(&old, &new);
        }
    }
}

/// A JSON file's value, or the default when it is missing or unreadable.
pub(crate) fn load_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Writes through a temp file and a rename, so a crash never leaves half a file.
pub(crate) fn save_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    let body = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, body).and_then(|_| std::fs::rename(&tmp, path)).map_err(|e| format!("cannot save {}: {e}", path.display()))
}

#[derive(Serialize, Debug)]
pub struct Run {
    pub kind: &'static str,
    pub score: f64,
    pub unit: &'static str,
    pub detail: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Record {
    /// Unix milliseconds.
    pub t: i64,
    pub kind: String,
    pub score: f64,
    pub unit: String,
    pub label: String,
}

/// The `p`th percentile (0..=100) of samples, nearest-rank; 0 for none.
pub fn percentile(samples: &mut [f64], p: f64) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    samples.sort_by(f64::total_cmp);
    let rank = ((p / 100.0) * samples.len() as f64).ceil().max(1.0) as usize;
    samples[rank.min(samples.len()) - 1]
}

/// Million operations per second.
pub fn cpu_score(ops: u64, secs: f64) -> f64 {
    if secs <= 0.0 { 0.0 } else { ops as f64 / secs / 1e6 }
}

/// Kind and unit are short ids, the label is short text, the score a real number.
pub fn check_record(kind: &str, score: f64, unit: &str, label: &str) -> Result<(), String> {
    let short = |s: &str, max: usize| !s.is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control);
    if !(short(kind, 32) && kind.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')) {
        return Err("kind must be a short id like cpu or ai-webgpu".into());
    }
    if !short(unit, 16) || !short(label, 80) {
        return Err("unit (16) and label (80 characters) must be short text".into());
    }
    if !score.is_finite() {
        return Err("score must be a number".into());
    }
    Ok(())
}

pub fn latency(run: Duration) -> Run {
    let (ping_tx, ping_rx) = mpsc::channel::<Instant>();
    let (pong_tx, pong_rx) = mpsc::channel::<f64>();
    let waker = std::thread::spawn(move || {
        for sent in ping_rx {
            let _ = pong_tx.send(sent.elapsed().as_secs_f64() * 1e6);
        }
    });
    let (mut sleep_late, mut wake) = (Vec::new(), Vec::new());
    let start = Instant::now();
    while start.elapsed() < run {
        let t = Instant::now();
        std::thread::sleep(Duration::from_millis(1));
        sleep_late.push((t.elapsed().as_secs_f64() * 1e6 - 1000.0).max(0.0));
        let _ = ping_tx.send(Instant::now());
        if let Ok(us) = pong_rx.recv() {
            wake.push(us);
        }
    }
    drop(ping_tx);
    let _ = waker.join();
    let n = wake.len();
    let (w50, w99) = (percentile(&mut wake, 50.0), percentile(&mut wake, 99.0));
    let (s50, s99) = (percentile(&mut sleep_late, 50.0), percentile(&mut sleep_late, 99.0));
    Run {
        kind: "latency",
        score: (w99 * 10.0).round() / 10.0,
        unit: "µs",
        detail: format!("thread wake p50 {w50:.1} µs, p99 {w99:.1} µs; 1 ms sleep wakes late by p50 {s50:.0} µs, p99 {s99:.0} µs; {n} samples"),
    }
}

/// One chunk of the fixed workload (xorshift and multiply), kept from being optimised away.
fn chunk(seed: u64) -> u64 {
    let mut x = seed | 1;
    for _ in 0..CHUNK_OPS {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
    }
    black_box(x)
}

pub fn cpu(chunks: u64) -> Run {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let next = AtomicU64::new(0);
    let start = Instant::now();
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while next.fetch_add(1, Relaxed) < chunks {
                    chunk(start.elapsed().as_nanos() as u64);
                }
            });
        }
    });
    let secs = start.elapsed().as_secs_f64();
    let score = cpu_score(chunks * CHUNK_OPS, secs);
    Run { kind: "cpu", score: score.round(), unit: "Mop/s", detail: format!("{threads} threads, {} M operations in {secs:.2} s", chunks * CHUNK_OPS / 1_000_000) }
}

fn history_at(path: &Path) -> Vec<Record> {
    load_json(path)
}

fn record_at(path: &Path, r: Record) -> Result<(), String> {
    check_record(&r.kind, r.score, &r.unit, &r.label)?;
    let mut all = history_at(path);
    all.push(r);
    let over = all.len().saturating_sub(HISTORY_CAP);
    all.drain(..over);
    save_json(path, &all)
}

#[tauri::command]
pub async fn bench_run(kind: String) -> Result<Run, String> {
    let run: fn() -> Run = match kind.as_str() {
        "latency" => || latency(LATENCY_RUN),
        "cpu" => || cpu(CPU_CHUNKS),
        _ => return Err(format!("unknown benchmark {kind:?}; use latency or cpu")),
    };
    tauri::async_runtime::spawn_blocking(run).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn bench_record(kind: String, score: f64, unit: String, label: String) -> Result<serde_json::Value, String> {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    record_at(&data_file("bench.json")?, Record { t, kind, score, unit, label })?;
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
pub async fn bench_history() -> Result<Vec<Record>, String> {
    Ok(history_at(&data_file("bench.json")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentile_is_nearest_rank() {
        let mut v: Vec<f64> = (1..=100).rev().map(f64::from).collect();
        assert_eq!(percentile(&mut v, 50.0), 50.0);
        assert_eq!(percentile(&mut v, 99.0), 99.0);
        assert_eq!(percentile(&mut v, 100.0), 100.0);
        assert_eq!(percentile(&mut [7.0], 99.0), 7.0);
        assert_eq!(percentile(&mut [], 50.0), 0.0);
        assert_eq!(cpu_score(3_000_000, 1.5), 2.0);
        assert_eq!(cpu_score(1, 0.0), 0.0);
    }

    #[test]
    fn records_are_checked_capped_and_kept_in_order() {
        assert!(check_record("cpu", 1.0, "Mop/s", "before").is_ok());
        assert!(check_record("ai-webgpu", 12.5, "tok/s", "after tweaks").is_ok());
        assert!(check_record("", 1.0, "x", "l").is_err());
        assert!(check_record("cpu", f64::NAN, "x", "l").is_err());
        assert!(check_record("c p u", 1.0, "x", "l").is_err());
        assert!(check_record("cpu", 1.0, "x", &"l".repeat(200)).is_err());
        let path = std::env::temp_dir().join(format!("sc-bench-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        for i in 0..3 {
            record_at(&path, Record { t: i, kind: "cpu".into(), score: i as f64, unit: "Mop/s".into(), label: format!("run {i}") }).unwrap();
        }
        assert!(record_at(&path, Record { t: 9, kind: "".into(), score: 0.0, unit: "".into(), label: "".into() }).is_err());
        let h = history_at(&path);
        assert_eq!(h.iter().map(|r| r.t).collect::<Vec<_>>(), [0, 1, 2]);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn live_latency_bench_for_three_seconds() {
        let r = latency(Duration::from_secs(3));
        assert!(r.score > 0.0 && r.score < 1_000_000.0);
        println!("{r:?}");
    }

    #[test]
    fn live_cpu_bench_small() {
        let r = cpu(16);
        assert!(r.score > 0.0);
        println!("{r:?}");
    }
}
