//! Safety source: GPU settings that differ from stock now (power limit, clock offsets, fan curve,
//! V/F curve). Nothing logs when they were set, so the entry is dated now. Undo is the GPU tab's
//! Reset, through the elevated CLI.

use super::{Entry, Source};
use serde_json::{json, Value};

pub const SOURCE: Source = Source { id: "gpu", list, undo };

/// What is not stock in a `gpu_applied` reply.
pub fn changed(v: &Value) -> Vec<String> {
    let mut out = vec![];
    if let (Some(now), Some(stock)) = (v["powerLimitW"].as_u64(), v["stockLimitW"].as_u64())
        && now != stock
    {
        out.push(format!("power limit {now} W (stock {stock} W)"));
    }
    for (key, name) in [("coreOffsetMhz", "core"), ("memOffsetMhz", "memory")] {
        if let Some(mhz) = v[key].as_i64().filter(|m| *m != 0) {
            out.push(format!("{name} clock {mhz:+} MHz"));
        }
    }
    if v["fanAuto"] == false {
        out.push("custom fan curve".into());
    }
    if v["curveDeltas"].as_u64().is_some_and(|n| n > 0) {
        out.push("custom voltage curve".into());
    }
    out
}

fn list() -> Vec<Entry> {
    let Ok(v) = tauri::async_runtime::block_on(crate::gpu_tools::gpu_applied()) else { return vec![] };
    let what = changed(&v);
    if what.is_empty() {
        return vec![];
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    vec![Entry::new("gpu", "applied", now, "GPU settings changed".into(), what.join(", ")).undo(true, false)]
}

fn undo(key: &str) -> Value {
    if key != "applied" {
        return json!({ "ok": false, "message": "not a GPU change" });
    }
    let o = crate::apply::apply(crate::apply::Action::Reset);
    json!({ "ok": o.ok, "message": o.message, "needsAdmin": true })
}
