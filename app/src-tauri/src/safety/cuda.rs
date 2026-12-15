//! Safety source: CUDA presets that are on (user environment variables). Undo turns the preset
//! off, which puts back each value it replaced (`cuda-presets.json`). The presets file keeps no
//! times, so an entry shows when that file last changed.

use super::{Entry, Source};
use serde_json::{json, Value};
use tauri::async_runtime::block_on;

pub const SOURCE: Source = Source { id: "cuda", list, undo };

pub fn entries(presets: &Value, t: u64) -> Vec<Entry> {
    presets
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["on"] == true)
        .filter_map(|p| {
            let id = p["id"].as_str()?;
            let env: Vec<String> = p["env"].as_array()?.iter().filter_map(|e| Some(format!("{}={}", e["key"].as_str()?, e["value"].as_str()?))).collect();
            Some(Entry::new("cuda", id, t, format!("CUDA preset on: {}", p["name"].as_str().unwrap_or(id)), env.join(", ")).undo(false, false))
        })
        .collect()
}

fn list() -> Vec<Entry> {
    let t = crate::bench::data_file("cuda-presets.json").ok().and_then(|f| f.metadata().ok()?.modified().ok()).and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    block_on(crate::cuda::cuda_presets()).map(|v| entries(&v, t)).unwrap_or_default()
}

fn undo(id: &str) -> Value {
    block_on(crate::cuda::cuda_preset_set(id.to_string(), false)).unwrap_or_else(|m| json!({ "ok": false, "message": m }))
}
