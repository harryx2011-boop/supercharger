//! The resource gateway's `queue.json`, in ResourceManager's format (`src/queue/queue.mjs`), so
//! the gate CLI and this port share one queue: same fields, ISO times, `queue.lock`, tmp-then-rename
//! writes, at most 100 log lines, finished jobs kept 1 h (50 at most). Unknown fields are kept.

use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize, Serializer};
use serde_json::{json, Map, Value};

use crate::agent::{lockdir, time};

pub const KINDS: [&str; 4] = ["build", "test", "render", "install"];
const LOG_CAP: usize = 100;
const DONE_KEEP_MS: u64 = 3_600_000;
const DONE_KEEP_MAX: usize = 50;
const SEEN_MS: u64 = 10 * 60_000;
const RUN_TTL_MS: u64 = 3 * 3_600_000;

/// JavaScript numbers: whole values are written without a fraction.
fn js_number<S: Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
    if v.fract() == 0.0 && v.abs() < 9e15 { s.serialize_i64(*v as i64) } else { s.serialize_f64(*v) }
}

fn unknown() -> String {
    "unknown".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub label: String,
    #[serde(default = "unknown")]
    pub requested_by: String,
    #[serde(default, serialize_with = "js_number")]
    pub priority: f64,
    pub state: String,
    pub queued_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn at(s: &Option<String>, or: &str) -> u64 {
    time::parse(s.as_deref().unwrap_or(or)).unwrap_or(0)
}

impl Job {
    fn ended(&self) -> u64 {
        at(&self.ended_at, &self.queued_at)
    }
    fn finished(&self) -> bool {
        self.state == "done" || self.state == "failed"
    }
}

fn zero_load() -> Value {
    json!({ "cpu": 0, "ram": 0, "gpu": 0 })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Queue {
    #[serde(default)]
    pub updated_at: String,
    #[serde(default = "zero_load")]
    pub load: Value,
    #[serde(default)]
    pub jobs: Vec<Job>,
    #[serde(default)]
    pub log: Vec<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn base36(mut n: u64) -> String {
    let mut s = Vec::new();
    while n > 0 || s.is_empty() {
        s.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
        n /= 36;
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

/// `j` + base-36 time + 3 random base-36 characters, as queue.mjs makes them.
fn new_id(now: u64) -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(now);
    format!("j{}{}", base36(now), &base36(h.finish() % 46_656 + 46_656)[1..])
}

fn by_order(a: &Job, b: &Job) -> std::cmp::Ordering {
    b.priority.total_cmp(&a.priority).then(at(&None, &a.queued_at).cmp(&at(&None, &b.queued_at))).then(a.id.cmp(&b.id))
}

impl Queue {
    pub fn empty(now: u64) -> Self {
        Queue { updated_at: time::iso(now), load: zero_load(), jobs: vec![], log: vec![], extra: Map::new() }
    }

    pub fn note(&mut self, job_id: &str, event: &str, text: Option<String>, now: u64) {
        let mut v = json!({ "at": time::iso(now), "jobId": job_id, "event": event });
        if let Some(t) = text.filter(|t| !t.is_empty()) {
            v["note"] = json!(t);
        }
        self.log.push(v);
    }

    pub fn waiting(&self) -> Vec<&Job> {
        let mut w: Vec<&Job> = self.jobs.iter().filter(|j| j.state == "waiting").collect();
        w.sort_by(|a, b| by_order(a, b));
        w
    }

    pub fn running(&self) -> Vec<&Job> {
        self.jobs.iter().filter(|j| j.state == "running").collect()
    }

    /// Moves job `id` from one of `from` to `to`, logs `event`, returns the job after.
    fn change(&mut self, id: &str, from: &[&str], now: u64, event: &str, f: impl FnOnce(&mut Job)) -> Option<Job> {
        let job = self.jobs.iter_mut().find(|j| j.id == id && from.contains(&j.state.as_str()))?;
        f(job);
        let job = job.clone();
        self.note(id, event, None, now);
        Some(job)
    }

    pub fn enqueue(&mut self, kind: &str, label: &str, by: &str, priority: f64, pid: Option<u64>, now: u64) -> Job {
        let job = Job {
            id: new_id(now),
            kind: kind.into(),
            label: label.into(),
            requested_by: by.into(),
            priority: if priority.is_finite() { priority } else { 0.0 },
            state: "waiting".into(),
            queued_at: time::iso(now),
            last_seen: Some(time::iso(now)),
            pid,
            started_at: None,
            ended_at: None,
            extra: Map::new(),
        };
        self.jobs.push(job.clone());
        self.note(&job.id, "queued", Some(format!("{kind}: {label}")), now);
        job
    }

    pub fn start(&mut self, id: &str, now: u64) -> Option<Job> {
        self.change(id, &["waiting"], now, "admit", |j| {
            j.state = "running".into();
            j.started_at = Some(time::iso(now));
        })
    }

    pub fn finish(&mut self, id: &str, ok: bool, now: u64) -> Option<Job> {
        let state = if ok { "done" } else { "failed" };
        self.change(id, &["running", "waiting", "held"], now, state, |j| {
            j.state = state.into();
            j.ended_at = Some(time::iso(now));
        })
    }

    pub fn bump(&mut self, id: &str, now: u64) -> Option<Job> {
        let top = self.jobs.iter().filter(|j| j.state == "waiting" && j.id != id).map(|j| j.priority).fold(0.0, f64::max);
        let job = self.change(id, &["waiting", "held"], now, "bump", |j| j.priority = j.priority.max(top + 1.0))?;
        if let Some(last) = self.log.last_mut() {
            last["note"] = json!(format!("priority {}", job.priority));
        }
        Some(job)
    }

    /// The waiting or held job whose label shares the most words with `text`.
    pub fn match_job(&self, text: &str) -> Option<String> {
        let words = |s: &str| s.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect::<Vec<_>>();
        let want = words(text);
        let mut jobs: Vec<&Job> = self.jobs.iter().filter(|j| j.state == "waiting" || j.state == "held").collect();
        jobs.sort_by(|a, b| by_order(a, b));
        let mut best = (None, 0);
        for job in jobs {
            let mut have = words(&job.label);
            have.push(job.kind.clone());
            let score = want.iter().filter(|w| have.contains(w)).count();
            if score > best.1 {
                best = (Some(job.id.clone()), score);
            }
        }
        best.0
    }

    pub fn hold(&mut self, id: &str, now: u64) -> Option<Job> {
        self.change(id, &["waiting"], now, "hold", |j| j.state = "held".into())
    }

    pub fn release(&mut self, id: &str, now: u64) -> Option<Job> {
        self.change(id, &["held"], now, "release", |j| j.state = "waiting".into())
    }

    pub fn touch(&mut self, id: &str, now: u64) {
        if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id) {
            j.last_seen = Some(time::iso(now));
        }
    }

    /// Fails jobs whose owner pid is gone, waiting jobs not polled for 10 min and running jobs past 3 h.
    pub fn expire(&mut self, now: u64, alive: fn(u64) -> bool) {
        let mut notes = vec![];
        for j in self.jobs.iter_mut() {
            let live = j.state == "waiting" || j.state == "running";
            let why = if j.pid.is_some_and(|p| live && !alive(p)) {
                "owner pid gone"
            } else if j.state == "waiting" && now.saturating_sub(at(&j.last_seen, &j.queued_at)) > SEEN_MS {
                "not seen for 10 min"
            } else if j.state == "running" && now.saturating_sub(at(&j.started_at, &j.queued_at)) > RUN_TTL_MS {
                "past run TTL"
            } else {
                continue;
            };
            j.state = "failed".into();
            j.ended_at = Some(time::iso(now));
            notes.push((j.id.clone(), why));
        }
        for (id, why) in notes {
            self.note(&id, "expired", Some(why.into()), now);
        }
    }

    pub fn prune(&mut self, now: u64) {
        let mut keep: Vec<&Job> = self.jobs.iter().filter(|j| j.finished() && now.saturating_sub(j.ended()) <= DONE_KEEP_MS).collect();
        keep.sort_by_key(|j| std::cmp::Reverse(j.ended()));
        let ids: Vec<String> = keep.iter().take(DONE_KEEP_MAX).map(|j| j.id.clone()).collect();
        self.jobs.retain(|j| !j.finished() || ids.contains(&j.id));
    }
}

pub struct Store {
    pub dir: PathBuf,
}

impl Store {
    /// `RG_STATE`, else `%USERPROFILE%\.claude\state\resource-gateway` (as queue.mjs).
    pub fn live() -> Self {
        let dir = std::env::var_os("RG_STATE").map(PathBuf::from).unwrap_or_else(|| crate::agent::home().join(r".claude\state\resource-gateway"));
        Store { dir }
    }

    fn file(&self) -> PathBuf {
        self.dir.join("queue.json")
    }

    pub fn read(&self) -> Queue {
        let now = time::now_ms();
        let Ok(text) = std::fs::read_to_string(self.file()) else { return Queue::empty(now) };
        serde_json::from_str(&text).unwrap_or_else(|_| {
            let aside = format!("queue.corrupt-{now}.json");
            let _ = std::fs::rename(self.file(), self.dir.join(&aside));
            let mut q = Queue::empty(now);
            q.note("-", "corrupt", Some(format!("moved to {aside}")), now);
            q
        })
    }

    fn write(&self, q: &mut Queue, now: u64) -> Result<(), String> {
        q.updated_at = time::iso(now);
        let cut = q.log.len().saturating_sub(LOG_CAP);
        q.log.drain(..cut);
        let tmp = self.dir.join("queue.json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(q).unwrap_or_default()).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
        let mut tries = 0;
        loop {
            match std::fs::rename(&tmp, self.file()) {
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && tries < 9 => tries += 1,
                other => return other.map_err(|e| format!("cannot replace queue.json: {e}")),
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Locked read, change, prune, write; the change's result comes back.
    pub fn update<T>(&self, f: impl FnOnce(&mut Queue) -> T) -> Result<T, String> {
        let wait = std::env::var("RG_LOCK_WAIT_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(8000);
        lockdir::with_lock(&self.dir, "queue.lock", Duration::from_millis(wait), || {
            let now = time::now_ms();
            let mut q = self.read();
            let out = f(&mut q);
            q.prune(now);
            self.write(&mut q, now)?;
            Ok(out)
        })
    }
}
