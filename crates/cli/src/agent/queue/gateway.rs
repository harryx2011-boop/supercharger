//! The resource gateway (ResourceManager `queue/gateway.mjs`, `admit.mjs`, `decide.mjs`): jobs
//! wait their turn by load and priority, Harry's hold and a running game stop admission.
//! ponytail: no Proton call; ResourceManager asks Proton only when the rule is unsure and falls
//! back to the same heuristic when Proton is down, which is what this port always does.

use serde_json::{json, Value};
use supercharge_core::games::GAMES;

use super::store::{Job, Store};
use crate::agent::{gpu, sys, time};

const GPU_BUSY: f64 = 50.0;
const CPU_BUSY: f64 = 85.0;
const LIMIT: f64 = 92.0;
const PROMOTE_MS: u64 = 8000;

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub names: Vec<String>,
    pub cpu_pct: Option<f64>,
    pub gpu_pct: Option<f64>,
    pub ram_pct: f64,
    pub gpu: Option<gpu::Now>,
}

/// What the gateway reads from the PC; tests pass fakes.
pub struct Deps {
    pub store: Store,
    pub snapshot: fn() -> Option<Snapshot>,
    pub hold: fn() -> bool,
    pub alive: fn(u64) -> bool,
}

impl Deps {
    pub fn live() -> Self {
        Deps { store: Store::live(), snapshot, hold: hold_on, alive: pid_alive }
    }
}

pub fn snapshot() -> Option<Snapshot> {
    let names = sys::processes().into_iter().map(|p| p.name).collect();
    let (total, free) = sys::memory()?;
    let gpu = gpu::now();
    let ram_pct = ((1.0 - free as f64 / total as f64) * 100.0).round();
    Some(Snapshot { names, cpu_pct: sys::cpu_pct(500), gpu_pct: Some(gpu.as_ref().map_or(0.0, |g| g.pct)), ram_pct, gpu })
}

/// Harry's global hold: the `HOLD` file in the gate's state folder (`PC_GATE_STATE`).
pub fn hold_on() -> bool {
    let dir = std::env::var_os("PC_GATE_STATE").map(std::path::PathBuf::from).unwrap_or_else(|| crate::agent::home().join(r".claude\state\pc-gate"));
    dir.join("HOLD").exists()
}

pub fn pid_alive(pid: u64) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    let Ok(pid) = u32::try_from(pid) else { return false };
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return GetLastError() == ERROR_ACCESS_DENIED;
        }
        let mut code = 0;
        let ok = GetExitCodeProcess(h, &mut code) != 0 && code == STILL_ACTIVE as u32;
        CloseHandle(h);
        ok
    }
}

pub fn find_game(names: &[String]) -> Option<&'static str> {
    GAMES.iter().find(|g| names.iter().any(|n| n.eq_ignore_ascii_case(g.exe))).map(|g| g.name)
}

/// `pc_check`'s rule: (verdict, reason, game).
pub fn decide(names: &[String], cpu: Option<f64>, gpu: Option<f64>, hold: bool) -> (&'static str, String, Option<&'static str>) {
    if hold {
        return ("wait", "Harry's hold is on".into(), None);
    }
    if let Some(game) = find_game(names) {
        return ("wait", format!("{game} is running"), Some(game));
    }
    match (cpu, gpu) {
        (Some(c), Some(g)) if g >= GPU_BUSY || c >= CPU_BUSY => ("wait", format!("no known game, but GPU {g}% / CPU {c}%"), None),
        (Some(c), Some(g)) => ("run", format!("quiet: GPU {g}% / CPU {c}%"), None),
        _ => ("wait", "CPU or GPU load unknown (read timed out)".into(), None),
    }
}

/// (cpu, ram, gpu) a job of `kind` adds.
fn cost(kind: &str) -> (f64, f64, f64) {
    match kind {
        "test" => (30.0, 10.0, 0.0),
        "render" => (40.0, 15.0, 35.0),
        "install" => (15.0, 5.0, 0.0),
        _ => (35.0, 15.0, 0.0),
    }
}

/// Would one more job fit? (fits, why).
pub fn admit(kind: &str, load: (Option<f64>, f64, Option<f64>), running: usize, hold: bool, game: Option<&str>) -> (bool, String) {
    if hold {
        return (false, "Harry's hold is on".into());
    }
    if let Some(g) = game {
        return (false, format!("{g} is running"));
    }
    let (Some(cpu), ram, Some(gpu)) = load else {
        return if running == 0 && load.1 < 90.0 { (true, "heuristic: nothing running (load unknown)".into()) } else { (false, "load unknown (read timed out)".into()) };
    };
    if running == 0 && cpu < 85.0 && ram < 90.0 {
        return (true, "heuristic: nothing running".into());
    }
    let c = cost(kind);
    let fits = cpu + c.0 <= LIMIT && ram + c.1 <= LIMIT && gpu + c.2 <= 100.0;
    (fits, format!("heuristic: cpu {cpu}+{}, ram {ram}+{}, gpu {gpu}+{}", c.0, c.1, c.2))
}

/// Expires stale jobs, then admits waiting jobs while they fit; returns the last reason.
pub fn promote(d: &Deps) -> Result<String, String> {
    let started_at = time::now_ms();
    d.store.update(|q| q.expire(time::now_ms(), d.alive))?;
    if d.store.read().waiting().is_empty() {
        return Ok(String::new());
    }
    let Some(snap) = (d.snapshot)() else { return Ok("snapshot failed".into()) };
    let measured = json!({ "cpu": snap.cpu_pct, "ram": snap.ram_pct, "gpu": snap.gpu_pct });
    let (mut cpu, mut ram, mut gpu) = (snap.cpu_pct, snap.ram_pct, snap.gpu_pct);
    let (game, hold) = (find_game(&snap.names), (d.hold)());
    let mut reason = String::new();
    for _ in 0..4 {
        if time::now_ms() > started_at + PROMOTE_MS {
            break;
        }
        let q = d.store.read();
        let Some(top) = q.waiting().first().map(|j| (*j).clone()) else { break };
        let (fits, via) = admit(&top.kind, (cpu, ram, gpu), q.running().len(), hold, game);
        reason = via;
        if !fits {
            break;
        }
        let Some(job) = d.store.update(|x| x.start(&top.id, time::now_ms()))? else { break };
        let c = cost(&job.kind);
        (cpu, ram, gpu) = (cpu.map(|v| v + c.0), ram + c.1, gpu.map(|v| v + c.2));
    }
    d.store.update(|x| x.load = measured)?;
    Ok(reason)
}

pub fn ask(d: &Deps, kind: &str, label: &str, priority: f64, by: &str, pid: Option<u64>) -> Value {
    let run = || -> Result<Value, String> {
        let job = d.store.update(|q| q.enqueue(kind, label, by, priority, pid, time::now_ms()))?;
        let reason = promote(d)?;
        let state = d.store.read().jobs.iter().find(|j| j.id == job.id).map(|j| j.state.clone()).unwrap_or_default();
        if state == "waiting" {
            d.store.update(|q| q.note(&job.id, "wait", Some(reason.clone()), time::now_ms()))?;
        }
        Ok(json!({ "id": job.id, "verdict": if state == "running" { "admit" } else { "wait" }, "state": state, "reason": reason }))
    };
    run().unwrap_or_else(|_| json!({ "id": null, "verdict": "admit", "state": "unknown", "reason": "gateway error" }))
}

pub fn poll(d: &Deps, id: &str) -> Value {
    let run = || -> Result<Value, String> {
        d.store.update(|q| q.touch(id, time::now_ms()))?;
        promote(d)?;
        Ok(match d.store.read().jobs.iter().find(|j| j.id == id) {
            None => json!({ "id": id, "verdict": "unknown" }),
            Some(j) => {
                let verdict = match j.state.as_str() {
                    "running" => "admit",
                    "waiting" | "held" => "wait",
                    other => other,
                };
                json!({ "id": id, "verdict": verdict, "state": j.state })
            }
        })
    };
    run().unwrap_or_else(|_| json!({ "id": id, "verdict": "admit", "state": "unknown", "reason": "gateway error" }))
}

pub fn done(d: &Deps, id: &str, ok: bool) -> Result<Option<Job>, String> {
    let job = d.store.update(|q| q.finish(id, ok, time::now_ms()))?;
    if job.is_some() {
        promote(d)?;
    }
    Ok(job)
}

pub fn bump(d: &Deps, id: Option<&str>, matched: Option<&str>) -> Result<Option<Job>, String> {
    let job = d.store.update(|q| {
        let target = match id {
            Some(id) => q.jobs.iter().find(|j| j.id == id).map(|j| j.id.clone()),
            None => q.match_job(matched.unwrap_or_default()),
        };
        target.and_then(|t| q.bump(&t, time::now_ms()))
    })?;
    if job.is_some() {
        promote(d)?;
    }
    Ok(job)
}

pub fn hold_job(d: &Deps, id: &str) -> Result<Option<Job>, String> {
    d.store.update(|q| q.hold(id, time::now_ms()))
}

pub fn release_job(d: &Deps, id: &str) -> Result<Option<Job>, String> {
    let job = d.store.update(|q| q.release(id, time::now_ms()))?;
    if job.is_some() {
        promote(d)?;
    }
    Ok(job)
}
