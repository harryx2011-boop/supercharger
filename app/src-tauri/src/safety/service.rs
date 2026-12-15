//! Safety source: Windows service changes, one undo batch per file in
//! `%ProgramData%\Supercharger\undo\services` (written by the service manager). Undo goes through
//! the services module's own `service_undo`, which asks for admin.

use super::{Entry, Source};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const SOURCE: Source = Source { id: "service", list, undo };

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Change {
    name: String,
    start_before: Option<String>,
    start_after: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Batch {
    batch_id: String,
    t: u64,
    changes: Vec<Change>,
    #[serde(default)]
    undone: bool,
}

fn dir() -> Option<PathBuf> {
    supercharge_tweaks::program_data().ok().map(|p| p.join(r"Supercharger\undo\services"))
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn entries(dir: &Path) -> Vec<Entry> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    rd.flatten()
        .filter_map(|e| serde_json::from_str::<Batch>(&std::fs::read_to_string(e.path()).ok()?).ok())
        .filter(|b| valid_id(&b.batch_id))
        .map(|b| {
            let what: Vec<String> = b
                .changes
                .iter()
                .map(|c| format!("{}: {} to {}", c.name, c.start_before.as_deref().unwrap_or("?"), c.start_after.as_deref().unwrap_or("?")))
                .collect();
            let title = match b.changes.len() {
                1 => format!("Service changed: {}", b.changes[0].name),
                n => format!("{n} services changed"),
            };
            Entry::new("service", &b.batch_id, b.t, title, what.join("; ")).undo(true, b.undone)
        })
        .collect()
}

fn list() -> Vec<Entry> {
    dir().map(|d| entries(&d)).unwrap_or_default()
}

fn undo(id: &str) -> Value {
    if !valid_id(id) {
        return json!({ "ok": false, "message": "not a service change id" });
    }
    crate::services::service_undo_json(&json!({ "batchId": id })).unwrap_or_else(|m| json!({ "ok": false, "message": m }))
}
