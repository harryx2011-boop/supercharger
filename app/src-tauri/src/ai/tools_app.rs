//! Handlers for the `Host::App` tools (plan 2026-11-09-v0.3): thin calls into the app's own
//! Tauri commands, so the built-in AI does exactly what the tabs do, with the same path checks.
//! One match line per tool.

use serde_json::{json, Value};
use std::cmp::Reverse;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager};

pub const NAMES: &[&str] = &["culprits", "health", "storage_overview", "storage_scan", "storage_recycle", "storage_clean", "startup_list", "startup_toggle", "proc_action"];

// ponytail: a whole-drive map can run to megabytes, so the model gets the two levels below the
// root and the biggest files. Raise these if its answers lack detail.
pub const TREE_KIDS: usize = 12;
pub const BIG_FILES: usize = 40;

fn text(args: &Value, k: &str) -> Result<String, String> {
    args[k].as_str().map(String::from).ok_or_else(|| format!("{k} is required"))
}

fn texts(args: &Value, k: &str) -> Result<Vec<String>, String> {
    serde_json::from_value(args[k].clone()).map_err(|_| format!("{k} must be a list of text"))
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

pub async fn run(app: &AppHandle, name: &str, args: Value) -> Result<Value, String> {
    match name {
        "culprits" => blocking(move || crate::diag::culprits_json(&args)).await?,
        "health" => crate::health::health(app.state::<Mutex<crate::snapshot::Reader>>()).await,
        "storage_overview" => crate::storage::storage_overview().await,
        "storage_scan" => scan(app, text(&args, "root")?).await,
        "storage_recycle" => crate::storage::storage_recycle(texts(&args, "paths")?).await,
        "storage_clean" => clean(texts(&args, "ids")?).await,
        "startup_list" => crate::taskmgr::startup_list().await.map(Value::from),
        "startup_toggle" => crate::taskmgr::startup_toggle(text(&args, "id")?, args["enabled"].as_bool().ok_or("enabled is required")?, args["elevated"].as_bool()).await,
        "proc_action" => {
            let pid = args["pid"].as_u64().ok_or("pid is required")? as u32;
            let opt = |k: &str| args[k].as_str().map(String::from);
            crate::taskmgr::proc_action(pid, text(&args, "action")?, opt("priority"), args["affinity"].as_u64(), args["elevated"].as_bool(), opt("exe")).await
        }
        _ => Err(format!("No app handler for {name}; the app handles {}", NAMES.join(", "))),
    }
}

/// Emptying the Recycle Bin is a permanent delete, and AI deletes go to the Recycle Bin (Q44).
async fn clean(ids: Vec<String>) -> Result<Value, String> {
    if ids.iter().any(|i| i == "recycle_bin") {
        return Err("Emptying the Recycle Bin cannot be undone, so the AI leaves it to Harry in the Storage tab.".into());
    }
    crate::storage::storage_clean(ids).await
}

/// Cancels the scan job when the chat turn is stopped mid-scan.
struct ScanJob(Option<String>);

impl Drop for ScanJob {
    fn drop(&mut self) {
        if let Some(id) = self.0.take() {
            tauri::async_runtime::spawn(crate::storage::storage_scan_result(id, Some(true)));
        }
    }
}

async fn scan(app: &AppHandle, root: String) -> Result<Value, String> {
    let started = crate::storage::storage_scan(app.clone(), root).await?;
    let id = started["jobId"].as_str().ok_or("the scan did not start")?.to_string();
    let mut job = ScanJob(Some(id.clone()));
    loop {
        tokio::time::sleep(Duration::from_millis(500)).await;
        match crate::storage::storage_scan_result(id.clone(), None).await {
            Err(e) if e == "still running" => continue,
            r => {
                job.0 = None;
                return r.map(trim_scan);
            }
        }
    }
}

fn trim_tree(n: &Value, depth: usize) -> Value {
    let mut out = json!({ "name": n["name"], "path": n["path"], "bytes": n["bytes"] });
    if let (true, Some(c)) = (depth > 0, n["children"].as_array()) {
        let mut kids: Vec<&Value> = c.iter().collect();
        kids.sort_by_key(|k| Reverse(k["bytes"].as_u64().unwrap_or(0)));
        out["children"] = kids.into_iter().take(TREE_KIDS).map(|k| trim_tree(k, depth - 1)).collect();
    }
    out
}

pub fn trim_scan(v: Value) -> Value {
    let mut big = v["bigFiles"].as_array().cloned().unwrap_or_default();
    big.sort_by_key(|f| Reverse(f["bytes"].as_u64().unwrap_or(0)));
    big.truncate(BIG_FILES);
    json!({ "tree": trim_tree(&v["tree"], 2), "bigFiles": big })
}

#[cfg(test)]
#[path = "tests/tools_app.rs"]
mod tests;
