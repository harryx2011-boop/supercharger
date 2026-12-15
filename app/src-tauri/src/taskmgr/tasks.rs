//! The Scheduled tasks section of the Task Manager tab (plan 2026-11-16-v0.4, Track B). The list
//! is read here, unelevated; every change runs `supercharge-cli task-set` through one UAC prompt.

use serde_json::{json, Value};
use supercharge_cli::tools::tasks::op::parse_args;
use supercharge_cli::tools::tasks::parse::{is_microsoft, Task};
use supercharge_cli::tools::tasks::win;

/// Saving a backup and deleting takes a second or two; past this the CLI is treated as hung.
const TIMEOUT_MS: u32 = 60_000;

fn row_json(t: &Task) -> Value {
    json!({
        "path": t.path, "name": t.name, "folder": t.folder, "microsoft": is_microsoft(&t.path),
        "state": t.state, "enabled": t.enabled, "lastRun": t.last_run, "lastResult": t.last_result,
        "nextRun": t.next_run, "author": t.author,
    })
}

fn list() -> Result<Vec<Value>, String> {
    Ok(win::list()?.iter().map(row_json).collect())
}

/// Off the UI thread: a full listing takes several seconds.
#[tauri::command]
pub async fn tasks_list() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(list).await.map_err(|e| e.to_string())?.map(Value::from)
}

/// Checked with the CLI's own parser, so a refused change never shows a UAC prompt.
fn set_args(op: &str, path: &str, backup: Option<&str>) -> Result<Vec<String>, String> {
    let mut a: Vec<String> = ["task-set", "--op", op, "--path", path].iter().map(|s| s.to_string()).collect();
    if let Some(b) = backup {
        a.extend(["--backup".into(), b.into()]);
    }
    parse_args(&a[1..])?;
    Ok(a)
}

/// The CLI's `{ok, message?, backup?}`, or a failure the UI can show ("cancelled" when UAC is declined).
#[tauri::command]
pub async fn task_set(op: String, path: String, backup: Option<String>) -> Result<Value, String> {
    let run = move || {
        set_args(&op, &path, backup.as_deref()).and_then(|a| crate::apply::run_cli_elevated(a, TIMEOUT_MS)).unwrap_or_else(|e| json!({ "ok": false, "message": e }))
    };
    tauri::async_runtime::spawn_blocking(run).await.map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "tasks_tests.rs"]
mod tests;
