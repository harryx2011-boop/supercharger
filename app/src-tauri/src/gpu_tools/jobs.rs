//! Long GPU jobs (plan Q92/Q49): each returns a job id at once and streams events. The stress
//! runs here, unelevated (CUDA load from `supercharge_cli::tools::gpu_tools::stress`, NVML sample
//! each second). Auto-tune runs in the elevated CLI; this side polls its progress file and asks
//! it to stop by creating `<progress>.stop`.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use supercharge_cli::tools::gpu_tools::stress;

pub enum Stop {
    Flag(Arc<AtomicBool>),
    File(PathBuf),
}

static JOBS: Mutex<Option<HashMap<u32, Stop>>> = Mutex::new(None);
static NEXT: AtomicU32 = AtomicU32::new(1);

/// One GPU job at a time: a stress during an auto-tune would skew its stable/unstable verdict.
pub fn register(stop: Stop) -> Result<u32, String> {
    let mut jobs = JOBS.lock().unwrap_or_else(|e| e.into_inner());
    let jobs = jobs.get_or_insert_with(HashMap::new);
    if !jobs.is_empty() {
        return Err("a stress test or auto-tune is already running; stop it first".into());
    }
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    jobs.insert(id, stop);
    Ok(id)
}

pub fn forget(id: u32) {
    if let Some(jobs) = JOBS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        jobs.remove(&id);
    }
}

/// Asks a running job to stop; false when there is no such job.
pub fn stop(id: u32) -> bool {
    let jobs = JOBS.lock().unwrap_or_else(|e| e.into_inner());
    match jobs.as_ref().and_then(|j| j.get(&id)) {
        Some(Stop::Flag(f)) => {
            f.store(true, Ordering::SeqCst);
            true
        }
        Some(Stop::File(p)) => std::fs::write(p, b"stop").is_ok(),
        None => false,
    }
}

/// One `gpu-stress` event.
fn sample(job_id: u32, elapsed_s: u32, errors: u64, gpu: Option<&crate::gpu::Gpu>, done: bool, stable: bool) -> Value {
    json!({
        "jobId": job_id, "elapsedS": elapsed_s, "errors": errors, "done": done, "stable": stable,
        "util": gpu.map(|g| g.util), "tempC": gpu.map(|g| g.temp_c), "clockMhz": gpu.and_then(|g| g.core_mhz), "watts": gpu.map(|g| g.watts),
    })
}

/// Runs the stress for `seconds`, emitting a sample each second and a final `done` event.
pub fn stress_job(job_id: u32, seconds: u32, stop: &AtomicBool, mut emit: impl FnMut(Value)) {
    let nvml = crate::gpu::Nvml::open();
    let read = || nvml.as_ref().and_then(|n| n.read());
    let mut last = 0;
    let end = stress::run(seconds, |t| {
        last = t.elapsed_s;
        emit(sample(job_id, t.elapsed_s, t.errors, read().as_ref(), false, t.errors == 0));
        !stop.load(Ordering::SeqCst)
    });
    let mut v = match &end {
        Ok(e) => sample(job_id, last, e.errors, read().as_ref(), true, e.stable),
        Err(_) => sample(job_id, 0, 0, None, true, false),
    };
    v["message"] = match end {
        Ok(e) => e.message.map_or(Value::Null, Value::from),
        Err(e) => format!("the stress test could not start: {e}").into(),
    };
    emit(v);
}

/// Complete lines of the progress file past the `seen` first ones, each tagged with the job id.
pub fn new_events(body: &str, seen: &mut usize, job_id: u32) -> Vec<Value> {
    let complete = body.rfind('\n').map_or("", |i| &body[..i]);
    let out: Vec<Value> = complete
        .lines()
        .skip(*seen)
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .map(|mut v| {
            v["jobId"] = job_id.into();
            v
        })
        .collect();
    *seen = complete.lines().count();
    out
}

/// How long the app waits for the elevated auto-tune before giving up.
pub fn autotune_timeout_ms(step_mhz: i32, max_mhz: i32, seconds_per_step: u32) -> u32 {
    // The climb can start as low as -1000 MHz; each step is a stress plus a write.
    let steps = (max_mhz.saturating_add(1000) / step_mhz.max(1)).max(1) as u64 + 1;
    (steps * (u64::from(seconds_per_step) + 15) * 1000 + 120_000).min(u64::from(u32::MAX)) as u32
}

/// Runs `autotune` through UAC (blocking) while a poller relays its progress lines.
pub fn autotune_job(job_id: u32, args: Vec<String>, progress: PathBuf, timeout_ms: u32, emit: impl Fn(Value) + Send + Sync + 'static) {
    let emit = Arc::new(emit);
    let finished = Arc::new(AtomicBool::new(false));
    let saw_done = Arc::new(AtomicBool::new(false));
    let poller = {
        let (emit, finished, saw_done, progress) = (emit.clone(), finished.clone(), saw_done.clone(), progress.clone());
        std::thread::spawn(move || {
            let mut seen = 0;
            loop {
                let last_round = finished.load(Ordering::SeqCst);
                for v in new_events(&std::fs::read_to_string(&progress).unwrap_or_default(), &mut seen, job_id) {
                    saw_done.fetch_or(v["done"] == true, Ordering::SeqCst);
                    emit(v);
                }
                if last_round {
                    break;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        })
    };
    let result = crate::apply::run_cli_elevated(args, timeout_ms);
    finished.store(true, Ordering::SeqCst);
    let _ = poller.join();
    if !saw_done.load(Ordering::SeqCst) {
        let (best, message) = match result {
            Ok(v) => (v["bestOffsetMhz"].clone(), v["message"].as_str().unwrap_or("auto-tune ended without a result").to_string()),
            Err(e) => (Value::Null, e),
        };
        emit(json!({ "jobId": job_id, "done": true, "stable": false, "bestOffsetMhz": best, "message": message }));
    }
    let _ = std::fs::remove_file(&progress);
    let _ = std::fs::remove_file(format!("{}.stop", progress.display()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_lines_are_relayed_once_and_only_when_complete() {
        let step1 = r#"{"step":1,"offsetMhz":15,"stable":true,"done":false}"#;
        let mut seen = 0;
        let first = new_events(&format!("{step1}\n{{\"step\":2"), &mut seen, 7);
        assert_eq!(first, [json!({"step": 1, "offsetMhz": 15, "stable": true, "done": false, "jobId": 7})]);
        let second = new_events(&format!("{step1}\n{{\"step\":2,\"offsetMhz\":30}}\n"), &mut seen, 7);
        assert_eq!(second, [json!({"step": 2, "offsetMhz": 30, "jobId": 7})]);
        assert!(new_events("", &mut 0, 7).is_empty());
    }

    #[test]
    fn the_autotune_wait_covers_every_step() {
        // 15 MHz steps from -1000 to +300 at 60 s each: 87 steps x 75 s + 2 min.
        assert_eq!(autotune_timeout_ms(15, 300, 60), 87 * 75_000 + 120_000);
        assert!(autotune_timeout_ms(0, 1000, 600) > 0);
    }

    #[test]
    fn one_gpu_job_at_a_time_and_stop_reaches_only_it() {
        let flag = Arc::new(AtomicBool::new(false));
        let id = register(Stop::Flag(flag.clone())).unwrap();
        assert!(register(Stop::Flag(Arc::default())).is_err(), "a stress during an auto-tune would skew its verdict");
        assert!(stop(id) && flag.load(Ordering::SeqCst));
        forget(id);
        assert!(!stop(id));
        let next = register(Stop::Flag(Arc::default())).unwrap();
        forget(next);
    }

    /// The 10-second smoke run on this PC's card (unelevated, writes nothing): prints each sample.
    #[test]
    #[ignore = "loads the GPU for 10 s; run with --ignored"]
    fn smoke_stress_10s() {
        let mut events = vec![];
        stress_job(1, 10, &AtomicBool::new(false), |v| {
            println!("{v}");
            events.push(v);
        });
        let last = events.last().unwrap();
        assert!(last["done"] == true && last["stable"] == true && last["errors"] == 0, "{last}");
        assert!(events.len() >= 10);
    }
}
