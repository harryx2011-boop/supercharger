//! Queue and gate tools (ResourceManager `queue/tools.mjs`), one entry each. They share the gate
//! CLI's state files, so jobs queued here and by `gate.mjs` wait in one line.

pub mod gateway;
pub mod store;

use serde_json::{json, Value};

use super::{str_arg, Handler};
use gateway::Deps;
use store::{Job, Queue, KINDS};

pub const HANDLERS: &[(&str, Handler)] = &[
    ("queue_ask", ask),
    ("queue_poll", poll),
    ("queue_done", done),
    ("queue_status", status),
    ("queue_hold", hold),
    ("queue_release", release),
    ("queue_bump", bump),
    ("pc_check", pc_check),
];

const RECENT: usize = 5;

/// A priority as JavaScript writes it: `1`, not `1.0`.
fn num(p: f64) -> Value {
    if p.fract() == 0.0 { json!(p as i64) } else { json!(p) }
}

fn brief(j: &Job) -> Value {
    let mut v = json!({ "id": j.id, "kind": j.kind, "label": j.label, "by": j.requested_by, "priority": num(j.priority), "state": j.state, "queuedAt": j.queued_at });
    if let Some(s) = &j.started_at {
        v["startedAt"] = json!(s);
    }
    v
}

pub fn summarize(q: &Queue, hold: bool) -> Value {
    let of = |state: &str| q.jobs.iter().filter(|j| j.state == state).collect::<Vec<_>>();
    let mut finished: Vec<&Job> = q.jobs.iter().filter(|j| j.state == "done" || j.state == "failed").collect();
    finished.sort_by_key(|j| std::cmp::Reverse(super::time::parse(j.ended_at.as_deref().unwrap_or(&j.queued_at)).unwrap_or(0)));
    let recent: Vec<Value> = finished.iter().take(RECENT).map(|j| {
        let mut v = brief(j);
        v["endedAt"] = json!(j.ended_at);
        v
    }).collect();
    json!({
        "updatedAt": q.updated_at,
        "load": q.load,
        "hold": hold,
        "running": of("running").into_iter().map(brief).collect::<Vec<_>>(),
        "waiting": q.waiting().into_iter().map(brief).collect::<Vec<_>>(),
        "held": of("held").into_iter().map(brief).collect::<Vec<_>>(),
        "recent": recent,
    })
}

fn need<'a>(args: &'a Value, key: &str, tool: &str) -> Result<&'a str, String> {
    str_arg(args, key).filter(|s| !s.is_empty()).ok_or_else(|| format!("{tool} needs {key}. Get it from queue_ask or queue_status."))
}

fn ask(args: &Value) -> Result<Value, String> {
    let kind = str_arg(args, "kind").filter(|k| KINDS.contains(k)).ok_or_else(|| format!("kind must be one of {}", KINDS.join("|")))?;
    let priority = args.get("priority").and_then(Value::as_f64).unwrap_or(0.0);
    let mut r = gateway::ask(&Deps::live(), kind, str_arg(args, "label").unwrap_or(""), priority, str_arg(args, "by").unwrap_or("mcp-agent"), None);
    let hint = if r["id"].is_null() {
        "Gateway error: run the job now. No queue_done needed, there is no id."
    } else if r["verdict"] == "admit" {
        "Run the job now, then call queue_done with this id."
    } else {
        "Wait. Call queue_poll with this id every 30 s; do the job only on admit."
    };
    r["hint"] = json!(hint);
    Ok(r)
}

fn poll(args: &Value) -> Result<Value, String> {
    Ok(gateway::poll(&Deps::live(), need(args, "id", "queue_poll")?))
}

fn done(args: &Value) -> Result<Value, String> {
    let id = need(args, "id", "queue_done")?;
    let failed = args.get("failed").and_then(Value::as_bool).unwrap_or(false);
    Ok(match gateway::done(&Deps::live(), id, !failed)? {
        Some(job) => json!({ "ok": true, "id": id, "state": job.state }),
        None => json!({ "ok": false, "id": id, "error": "No running, waiting or held job with that id." }),
    })
}

fn status(_: &Value) -> Result<Value, String> {
    let d = Deps::live();
    Ok(summarize(&d.store.read(), (d.hold)()))
}

fn bump(args: &Value) -> Result<Value, String> {
    let (id, matched) = (str_arg(args, "id").filter(|s| !s.is_empty()), str_arg(args, "match").filter(|s| !s.is_empty()));
    if id.is_none() && matched.is_none() {
        return Err("queue_bump needs id or match (words from the job label).".into());
    }
    Ok(match gateway::bump(&Deps::live(), id, matched)? {
        Some(job) => json!({ "ok": true, "id": job.id, "priority": num(job.priority) }),
        None => json!({ "ok": false, "error": "No waiting job matches." }),
    })
}

fn hold(args: &Value) -> Result<Value, String> {
    let id = need(args, "id", "queue_hold")?;
    Ok(match gateway::hold_job(&Deps::live(), id)? {
        Some(job) => json!({ "ok": true, "id": id, "state": job.state }),
        None => json!({ "ok": false, "id": id, "error": "Only a waiting job can be held." }),
    })
}

fn release(args: &Value) -> Result<Value, String> {
    let id = need(args, "id", "queue_release")?;
    Ok(match gateway::release_job(&Deps::live(), id)? {
        Some(job) => json!({ "ok": true, "id": id, "state": job.state }),
        None => json!({ "ok": false, "id": id, "error": "No held job with that id." }),
    })
}

fn pc_check(_: &Value) -> Result<Value, String> {
    let hold = gateway::hold_on();
    let Some(snap) = gateway::snapshot() else {
        return Ok(json!({ "ok": false, "verdict": "wait", "reason": "snapshot failed", "via": "rule", "hold": hold, "cpuPct": null, "gpuPct": null }));
    };
    let (verdict, reason, game) = gateway::decide(&snap.names, snap.cpu_pct, snap.gpu_pct, hold);
    Ok(json!({ "ok": verdict == "run", "verdict": verdict, "reason": reason, "via": "rule", "game": game, "hold": hold, "cpuPct": snap.cpu_pct, "gpuPct": snap.gpu_pct }))
}

#[cfg(test)]
#[path = "queue/tests.rs"]
mod tests;
