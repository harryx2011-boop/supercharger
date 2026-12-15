//! Safety source: the dial level last applied (`level.json`). Undo sets Balanced, the level that
//! matches Windows' own power plan and the GPU's stock power. It counts as undone once Balanced is
//! applied or the plan was changed elsewhere.

use super::{Entry, Source};
use serde_json::{json, Value};
use tauri::async_runtime::block_on;

pub const SOURCE: Source = Source { id: "level", list, undo };

/// `stored` is `level.json`; `current` is `level_current` now.
pub fn entries(stored: &Value, current: &Value) -> Vec<Entry> {
    let (Some(level), Some(at)) = (stored["level"].as_str(), stored["appliedAt"].as_u64()) else { return vec![] };
    if level == "balanced" {
        return vec![];
    }
    let undone = current["level"].as_str() != Some(level);
    let plan = stored["powerPlan"].as_str().unwrap_or("a new power plan");
    vec![Entry::new("level", &at.to_string(), at, format!("Dial set to {level}"), format!("Power plan {plan} and the GPU power that goes with it")).undo(true, undone)]
}

fn list() -> Vec<Entry> {
    let stored: Value = crate::bench::data_file("level.json").map(|f| crate::bench::load_json(&f)).unwrap_or_default();
    block_on(crate::gpu_tools::level_current()).map(|c| entries(&stored, &c)).unwrap_or_default()
}

fn undo(_: &str) -> Value {
    let mut v = block_on(crate::gpu_tools::level_apply("balanced".into())).unwrap_or_else(|m| json!({ "ok": false, "message": m }));
    json!({ "ok": v["ok"] == true, "message": v["message"].take(), "needsAdmin": true })
}
