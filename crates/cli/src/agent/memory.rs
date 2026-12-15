//! Memory tools (ResourceManager `memory/tools.js`): status from the process table, cleans and
//! history through Supercharger's service. Both cleans are the service's Optimize (trim + standby,
//! 60 s cooldown, threat model R13).

use serde_json::{json, Value};
use supercharge_core::games::GAMES;
use supercharge_core::memory::{running_game, summarize_history, top_processes, Proc, LOW_PCT};
use supercharge_core::protocol::{HistoryRange, Request, Response};

use super::{sys, time, Handler};
use crate::{call, Server};

pub const HANDLERS: &[(&str, Handler)] = &[("memory_status", status), ("memory_optimize", optimize), ("memory_clear_standby", optimize), ("memory_history", history)];

fn status(_: &Value) -> Result<Value, String> {
    let (total, free) = sys::memory().ok_or("Windows did not report memory")?;
    let procs = sys::processes();
    let rows: Vec<Proc> = procs.iter().map(|p| Proc { name: p.name.clone(), pid: p.pid, mb: p.ws_bytes >> 20 }).collect();
    let names: Vec<&str> = procs.iter().map(|p| p.name.as_str()).collect();
    let free_pct = (free as f64 * 100.0 / total as f64).round();
    let top: Vec<Value> = top_processes(&rows, 10).into_iter().map(|g| json!({ "name": g.name, "count": g.count, "mb": g.mb })).collect();
    Ok(json!({ "totalMB": total, "freeMB": free, "freePct": free_pct, "low": free_pct < LOW_PCT, "top": top, "game": running_game(&names, GAMES) }))
}

fn optimize(_: &Value) -> Result<Value, String> {
    match call(Server::Service, &Request::Optimize)? {
        Response::Optimized { report } => Ok(json!({
            "ok": true,
            "freedMB": report.freed_mb,
            "availBeforeMB": report.avail_before_mb,
            "availAfterMB": report.avail_after_mb,
            "steps": report.steps.iter().map(|s| json!({ "id": s.id, "ok": s.ok, "detail": s.detail })).collect::<Vec<_>>(),
        })),
        Response::Cooldown { retry_after_s } => Err(format!("Supercharger cleaned memory less than a minute ago; try again in {retry_after_s} s")),
        other => Err(format!("unexpected reply from the service: {other:?}")),
    }
}

/// Free % per sampler bucket, as `history.jsonl` lines for the shared summary.
pub fn history_lines(buckets: &[supercharge_core::protocol::Bucket]) -> Vec<String> {
    buckets.iter().filter_map(|b| Some(json!({ "t": b.t * 1000, "freePct": (100.0 - b.ram_used_pct? as f64).round() }).to_string())).collect()
}

fn history(args: &Value) -> Result<Value, String> {
    let hours = args.get("hours").and_then(Value::as_f64).map_or(24, |h| (h as i64).clamp(1, 168) as u64);
    let range = if hours <= 24 { HistoryRange::Day } else { HistoryRange::Week };
    let Response::History { buckets } = call(Server::Service, &Request::History { range })? else {
        return Err("unexpected reply from the service".into());
    };
    let lines = history_lines(&buckets);
    let s = summarize_history(&lines.iter().map(String::as_str).collect::<Vec<_>>(), hours, time::now_ms());
    let points: Vec<Value> = s.points.iter().map(|p| json!({ "t": time::iso(p.t), "freePct": p.free_pct })).collect();
    Ok(json!({ "hours": s.hours, "samples": s.samples, "now": s.now, "min": s.min, "avg": s.avg, "points": points }))
}
