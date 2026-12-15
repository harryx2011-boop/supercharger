//! Diagnose tools: one PC snapshot (ResourceManager `resources.mjs`), the agent levels, and the
//! stutter, boot, heat and leak reads the DIAG agent writes in `crate::diag`.

use serde_json::{json, Value};
use supercharge_core::protocol::{Request, Response};

use super::queue::{gateway, store::Store};
use super::{sys, time, Handler};
use crate::{call, diag, Server};

pub const HANDLERS: &[(&str, Handler)] = &[
    ("resources_now", resources_now),
    ("levels_get", levels_get),
    ("stutters_list", diag::stutters_list),
    ("stutter_get", diag::stutter_get),
    ("boot_explain", diag::boot_explain),
    ("heat_status", diag::heat_status),
    ("leaks_list", diag::leaks_list),
];

fn resources_now(_: &Value) -> Result<Value, String> {
    let snap = gateway::snapshot().ok_or("Windows did not report memory")?;
    let (total, free) = sys::memory().unwrap_or_default();
    let q = Store::live().read();
    let waiting = q.waiting();
    let head = waiting.first().map(|j| json!({ "id": j.id, "kind": j.kind, "label": j.label, "by": j.requested_by }));
    Ok(json!({
        "at": time::iso(time::now_ms()),
        "cpu": { "pct": snap.cpu_pct },
        "ram": { "totalMB": total, "freeMB": free, "freePct": (free as f64 * 100.0 / total.max(1) as f64).round(), "usedPct": snap.ram_pct },
        "gpu": snap.gpu.map(|g| json!({ "pct": g.pct, "vramUsedMB": g.vram_used_mb, "vramTotalMB": g.vram_total_mb })),
        "game": gateway::find_game(&snap.names),
        "hold": gateway::hold_on(),
        "queue": { "running": q.running().len(), "waiting": waiting.len(), "head": head },
    }))
}

/// The service's levels, or why there are none (an older service has no levels: Watch everywhere).
pub fn levels() -> Result<Vec<supercharge_core::tools::AreaLevel>, String> {
    match call(Server::Service, &Request::LevelsGet) {
        Ok(Response::Levels { levels }) => Ok(levels),
        Ok(_) => Err("Supercharger's service is older than this tool and has no agent levels yet".into()),
        Err(e) => Err(format!("Supercharger's service did not answer ({e})")),
    }
}

fn levels_get(_: &Value) -> Result<Value, String> {
    let levels = levels().map_err(|e| format!("{e}, so every area is Watch (read only)."))?;
    Ok(json!({ "levels": levels }))
}
