//! Background storage jobs (plan 2026-11-07-lively Q89): a job returns its id at once, streams a
//! `storage-progress` event every 250 ms while it runs plus one with `done: true`, and keeps its
//! result until a `*_result` call takes it. Cancel sets a flag the walk checks between folders.

use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Progress {
    files: AtomicU64,
    bytes: AtomicU64,
    path: Mutex<String>,
    cancel: AtomicBool,
    total: AtomicU64,
}

impl Progress {
    pub fn add(&self, files: u64, bytes: u64) {
        self.files.fetch_add(files, Relaxed);
        self.bytes.fetch_add(bytes, Relaxed);
    }

    /// The folder or file being worked on; skipped when another thread holds the lock.
    pub fn at(&self, p: &Path) {
        if let Ok(mut s) = self.path.try_lock() {
            *s = p.display().to_string();
        }
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Relaxed)
    }

    /// The bytes the job will go through, once known (moves).
    pub fn total(&self, bytes: u64) {
        self.total.store(bytes, Relaxed);
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub job_id: String,
    pub kind: &'static str,
    pub files: u64,
    pub bytes: u64,
    pub path: String,
    pub done: bool,
    /// On the last event only: why the job failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// On the last event of a job with a small result (compress): the result itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_bytes: Option<u64>,
    /// Move jobs, last event only: whether the move worked and, if not, why.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ok: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

struct Job {
    progress: Arc<Progress>,
    result: Option<Result<Value, String>>,
}

static JOBS: LazyLock<Mutex<HashMap<String, Job>>> = LazyLock::new(Default::default);
static SEQ: AtomicU64 = AtomicU64::new(0);
const TICK: Duration = Duration::from_millis(250);

fn event(id: &str, kind: &'static str, p: &Progress, done: bool) -> Event {
    Event {
        job_id: id.to_string(),
        kind,
        files: p.files.load(Relaxed),
        bytes: p.bytes.load(Relaxed),
        path: p.path.lock().map(|s| s.clone()).unwrap_or_default(),
        done,
        error: None,
        result: None,
        total_bytes: Some(p.total.load(Relaxed)).filter(|t| *t > 0),
        ok: None,
        message: None,
    }
}

/// Starts `work` on its own thread and returns the job id. `inline_result` copies the result
/// into the last event (for small results).
pub fn start<W, E>(kind: &'static str, inline_result: bool, emit: E, work: W) -> String
where
    W: FnOnce(&Progress) -> Result<Value, String> + Send + 'static,
    E: Fn(Event) + Send + 'static,
{
    let id = format!("{kind}-{}", SEQ.fetch_add(1, Relaxed) + 1);
    let progress = Arc::new(Progress::default());
    JOBS.lock().expect("jobs").insert(id.clone(), Job { progress: progress.clone(), result: None });
    let job_id = id.clone();
    std::thread::spawn(move || {
        let result = std::thread::scope(|s| {
            let worker = s.spawn(|| work(&progress));
            let mut last = Instant::now();
            while !worker.is_finished() {
                std::thread::sleep(Duration::from_millis(25));
                if last.elapsed() >= TICK {
                    emit(event(&job_id, kind, &progress, false));
                    last = Instant::now();
                }
            }
            worker.join().unwrap_or_else(|_| Err("the job crashed".into()))
        });
        let mut last = event(&job_id, kind, &progress, true);
        match &result {
            Ok(v) if inline_result => last.result = Some(v.clone()),
            Err(e) => last.error = Some(e.clone()),
            Ok(_) => {}
        }
        if kind == "move" {
            last.ok = Some(result.is_ok());
            last.message = result.as_ref().err().cloned();
        }
        // Store first, so a `*_result` call made on the done event finds it.
        if let Some(job) = JOBS.lock().expect("jobs").get_mut(&job_id) {
            job.result = Some(result);
        }
        emit(last);
    });
    id
}

/// Takes a finished job's result (once); "still running" before it ends.
pub fn take(id: &str) -> Result<Value, String> {
    let mut jobs = JOBS.lock().expect("jobs");
    match jobs.get(id) {
        None => Err(format!("no job {id}")),
        Some(Job { result: None, .. }) => Err("still running".into()),
        Some(_) => jobs.remove(id).and_then(|j| j.result).expect("checked above"),
    }
}

/// Asks a running job to stop; false when there is no such job.
pub fn cancel(id: &str) -> bool {
    JOBS.lock().expect("jobs").get(id).inspect(|j| j.progress.cancel.store(true, Relaxed)).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::mpsc;

    #[test]
    fn job_streams_progress_then_keeps_its_result_for_one_take() {
        let (tx, rx) = mpsc::channel();
        let id = start("test", true, move |e| tx.send(e).unwrap(), |p| {
            p.add(3, 300);
            std::thread::sleep(Duration::from_millis(600));
            Ok(json!({ "n": 1 }))
        });
        assert_eq!(take(&id).unwrap_err(), "still running");
        let mut events: Vec<Event> = Vec::new();
        for e in rx.iter() {
            let done = e.done;
            events.push(e);
            if done {
                break;
            }
        }
        assert!(events.len() >= 2, "at least one tick while running, then done");
        assert!(events.iter().all(|e| e.job_id == id && e.kind == "test"));
        let last = events.last().unwrap();
        assert_eq!((last.files, last.bytes), (3, 300));
        assert_eq!(last.result, Some(json!({ "n": 1 })));
        assert_eq!(take(&id).unwrap(), json!({ "n": 1 }));
        assert!(take(&id).unwrap_err().starts_with("no job"));
    }

    #[test]
    fn c5_move_jobs_report_total_bytes_and_end_with_ok_or_a_message() {
        let (tx, rx) = mpsc::channel();
        start("move", true, move |e| tx.send(e).unwrap(), |p| {
            p.total(500);
            p.add(1, 200);
            Err("Close Steam first, then try again".into())
        });
        let last = rx.iter().find(|e| e.done).unwrap();
        assert_eq!((last.total_bytes, last.ok, last.message.as_deref()), (Some(500), Some(false), Some("Close Steam first, then try again")));
        let v = serde_json::to_value(&last).unwrap();
        assert_eq!((v["kind"].as_str(), v["totalBytes"].as_u64()), (Some("move"), Some(500)));
        let (tx, rx) = mpsc::channel();
        start("scan", false, move |e| tx.send(e).unwrap(), |_| Ok(json!({})));
        let v = serde_json::to_value(rx.iter().find(|e| e.done).unwrap()).unwrap();
        assert!(v.get("ok").is_none() && v.get("totalBytes").is_none(), "other jobs keep their shape: {v}");
    }

    #[test]
    fn cancel_stops_a_job_and_the_last_event_says_why() {
        let (tx, rx) = mpsc::channel();
        let id = start("test", false, move |e| tx.send(e).unwrap(), |p| {
            while !p.cancelled() {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err("cancelled".into())
        });
        assert!(cancel(&id) && !cancel("nope"));
        let last = rx.iter().find(|e| e.done).unwrap();
        assert_eq!(last.error.as_deref(), Some("cancelled"));
        assert_eq!(take(&id).unwrap_err(), "cancelled");
    }
}
