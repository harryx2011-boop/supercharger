//! CPU tools (ResourceManager `cpu/tools.mjs`): the busiest processes, and lowering or restoring
//! one process's priority or EcoQoS throttling. Never kills, never uses Idle; every change is
//! recorded so cpu_restore undoes exactly it.

mod act;
mod lowered;
mod protect;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{str_arg, sys, time, top_n, u64_arg, Handler};
use protect::World;

pub const HANDLERS: &[(&str, Handler)] = &[("cpu_top", cpu_top), ("cpu_lower", cpu_lower), ("cpu_restore", cpu_restore)];

const MODES: [&str; 2] = ["belownormal", "eco"];
const START_TOLERANCE_MS: u64 = 1000;
const PENDING_MS: u64 = 60_000;

pub fn priority_name(base: i32) -> &'static str {
    match base {
        4 => "Idle",
        6 => "BelowNormal",
        8 => "Normal",
        10 => "AboveNormal",
        13 => "High",
        24 => "RealTime",
        _ => "Unknown",
    }
}

fn world(procs: &[sys::Proc]) -> World {
    let cmds: HashMap<u32, String> = procs.iter().filter(|p| p.pid > 4).map(|p| (p.pid, act::cmdline(p.pid))).collect();
    World::build(procs, &cmds, &act::listeners(), act::foreground(), std::process::id())
}

fn cpu_top(args: &Value) -> Result<Value, String> {
    let n = top_n(args);
    let a = sys::processes();
    let t1 = Instant::now();
    std::thread::sleep(Duration::from_secs(1));
    let b = sys::processes();
    let wall = t1.elapsed().as_millis().max(1) as f64;
    let before: HashMap<u32, &sys::Proc> = a.iter().map(|p| (p.pid, p)).collect();
    let cores = sys::cores() as f64;
    let mut rows: Vec<(&sys::Proc, f64)> = b
        .iter()
        .filter_map(|p| before.get(&p.pid).filter(|q| p.pid != 0 && q.start_ms == p.start_ms).map(|q| (p, p.cpu_ms.saturating_sub(q.cpu_ms) as f64 / wall / cores * 100.0)))
        .collect();
    rows.sort_by(|x, y| y.1.total_cmp(&x.1));
    rows.truncate(n);
    let w = world(&b);
    let top: Vec<Value> = rows
        .into_iter()
        .map(|(p, pct)| json!({ "pid": p.pid, "name": p.name, "startTime": p.start_ms, "cpuPct": (pct * 10.0).round() / 10.0, "priority": priority_name(p.base_priority), "protected": w.reason(p) }))
        .collect();
    Ok(json!({ "at": time::iso(time::now_ms()), "intervalMs": wall as u64, "cores": cores as u64, "top": top }))
}

fn whole(args: &Value, name: &str) -> Result<u64, String> {
    u64_arg(args, name).filter(|v| *v > 0).ok_or_else(|| format!("{name} must be a whole number above 0"))
}

fn cpu_lower(args: &Value) -> Result<Value, String> {
    let pid = u32::try_from(whole(args, "pid")?).map_err(|_| "pid is too large".to_string())?;
    let start_ms = whole(args, "startTime")?;
    let mode = str_arg(args, "mode").filter(|m| MODES.contains(m)).ok_or_else(|| format!("mode must be one of {}", MODES.join("|")))?;
    let procs = sys::processes();
    let Some(proc) = procs.iter().find(|p| p.pid == pid) else { return Ok(json!({ "ok": false, "pid": pid, "refused": "That pid is not running." })) };
    if proc.start_ms.abs_diff(start_ms) > START_TOLERANCE_MS {
        return Ok(json!({ "ok": false, "pid": pid, "refused": "Start time does not match: that pid is now a different process. Read cpu_top again." }));
    }
    if let Some(why) = world(&procs).reason(proc) {
        return Ok(json!({ "ok": false, "pid": pid, "name": proc.name, "refused": format!("Protected: {why}") }));
    }
    let (dir, key, token) = (lowered::dir(), pid.to_string(), format!("{}-{}", std::process::id(), time::now_ms()));
    let entry = |priority: &str, pending: Option<String>| lowered::Entry { name: proc.name.clone(), start_ms: proc.start_ms, mode: mode.into(), priority: priority.into(), at: time::now_ms(), pending };
    let mut prior = None;
    lowered::update_at(&dir, |l| match l.get(&key).filter(|e| e.start_ms.abs_diff(proc.start_ms) <= START_TOLERANCE_MS) {
        Some(e) => prior = Some(e.mode.clone()),
        None => {
            l.insert(key.clone(), entry("Normal", Some(token.clone())));
        }
    })?;
    if let Some(mode) = prior {
        return Ok(json!({ "ok": false, "pid": pid, "name": proc.name, "refused": format!("Already lowered ({mode}). Run cpu_restore for this pid first.") }));
    }
    let mine = |l: &lowered::Lowered| l.get(&key).is_some_and(|e| e.pending.as_deref() == Some(token.as_str()));
    let r = act::change(true, pid, start_ms, mode, "Normal");
    if !r.ok {
        let _ = lowered::update_at(&dir, |l| {
            if mine(l) {
                l.remove(&key);
            }
        });
        return Ok(json!({ "ok": false, "pid": pid, "name": proc.name, "refused": r.note }));
    }
    let to = if act::RESTORE_TO.contains(&r.priority.as_str()) { r.priority.as_str() } else { "Normal" };
    if let Err(e) = lowered::update_at(&dir, |l| {
        if mine(l) {
            l.insert(key.clone(), entry(to, None));
        }
    }) {
        act::change(false, pid, start_ms, mode, to);
        return Err(format!("Could not record the change, so it was undone: {e}"));
    }
    Ok(json!({ "ok": true, "pid": pid, "name": proc.name, "mode": mode, "before": r.before, "after": r.after }))
}

fn cpu_restore(args: &Value) -> Result<Value, String> {
    let dir = lowered::dir();
    let all = lowered::read_at(&dir)?;
    let now = time::now_ms();
    let keys: Vec<String> = match args.get("pid").filter(|v| !v.is_null()) {
        None => all.keys().cloned().collect(),
        Some(_) => vec![whole(args, "pid")?.to_string()],
    };
    let keys: Vec<String> = keys.into_iter().filter(|k| all.get(k).is_some_and(|e| !(e.pending.is_some() && now.saturating_sub(e.at) < PENDING_MS))).collect();
    if keys.is_empty() {
        let note = if args.get("pid").is_some_and(|v| !v.is_null()) { "That pid is not recorded as lowered." } else { "Nothing is lowered." };
        return Ok(json!({ "restored": [], "note": note }));
    }
    let mut restored = vec![];
    let mut done = vec![];
    for k in keys {
        let e = &all[&k];
        let r = act::change(false, k.parse().unwrap_or(0), e.start_ms, &e.mode, &e.priority);
        restored.push(json!({ "pid": k.parse::<u64>().unwrap_or(0), "name": e.name, "mode": e.mode, "ok": r.ok, "note": r.note }));
        if r.note == "ok" || r.note == "gone" || r.note == "changed" || r.note.starts_with("skip") {
            done.push((k, e.clone()));
        }
    }
    lowered::update_at(&dir, |l| {
        for (k, e) in &done {
            if l.get(k).is_some_and(|c| c.at == e.at && c.mode == e.mode && c.start_ms == e.start_ms) {
                l.remove(k);
            }
        }
    })?;
    Ok(json!({ "restored": restored }))
}

#[cfg(test)]
#[path = "cpu/tests.rs"]
mod tests;
