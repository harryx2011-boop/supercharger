//! Tweaks tab commands (plan 2026-11-07-lively, contract "Tweaks"). Detection and history are
//! unelevated reads; apply and undo-all run `supercharge-cli apply-tweaks` through one UAC prompt.
//! Ids are checked against the compiled catalog here too, so a bad id never reaches UAC.

use serde_json::{json, Value};
use supercharge_tweaks::{catalog, engine, undo};

use crate::apply::run_cli_elevated;

/// A whole batch (restore point, many service and registry writes) gets five minutes.
const TIMEOUT_MS: u32 = 300_000;

fn failure(message: &str) -> Value {
    json!({ "ok": false, "applied": [], "failed": [], "restorePoint": null, "batchId": null, "message": message })
}

/// CLI arguments for a batch, or why it is refused.
fn apply_args(on: &[String], off: &[String]) -> Result<Vec<String>, String> {
    let cat = catalog::load();
    if let Some(bad) = on.iter().chain(off).find(|id| cat.find(id).is_none()) {
        return Err(format!("unknown tweak id: {bad}"));
    }
    if on.is_empty() && off.is_empty() {
        return Err("no tweaks queued".into());
    }
    Ok(vec!["apply-tweaks".into(), "--on".into(), on.join(","), "--off".into(), off.join(",")])
}

async fn elevated(args: Vec<String>) -> Value {
    tauri::async_runtime::spawn_blocking(move || run_cli_elevated(args, TIMEOUT_MS))
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r)
        .unwrap_or_else(|e| failure(&e))
}

#[tauri::command]
pub async fn tweaks_list() -> Result<Vec<engine::View>, String> {
    tauri::async_runtime::spawn_blocking(engine::list).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn tweaks_apply(on: Vec<String>, off: Vec<String>) -> Result<Value, String> {
    Ok(match apply_args(&on, &off) {
        Ok(args) => elevated(args).await,
        Err(e) => failure(&e),
    })
}

#[tauri::command]
pub async fn tweaks_history() -> Result<Vec<undo::Summary>, String> {
    tauri::async_runtime::spawn_blocking(|| undo::Store::reader().map(|s| undo::history(catalog::load(), &s)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn tweaks_undo_all() -> Result<Value, String> {
    Ok(elevated(vec!["apply-tweaks".into(), "--undo-all".into()]).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn a_batch_becomes_fixed_cli_arguments() {
        assert_eq!(
            apply_args(&s(&["dark-mode", "mouse-accel-off"]), &s(&["game-mode-on"])).unwrap(),
            s(&["apply-tweaks", "--on", "dark-mode,mouse-accel-off", "--off", "game-mode-on"])
        );
        assert_eq!(apply_args(&[], &s(&["dark-mode"])).unwrap()[2], "");
    }

    #[test]
    fn unknown_ids_and_empty_batches_never_reach_uac() {
        assert!(apply_args(&s(&["dark-mode", "x,y"]), &[]).unwrap_err().contains("x,y"));
        assert!(apply_args(&[], &[]).is_err());
        let f = failure("cancelled");
        assert_eq!((f["ok"].as_bool(), f["message"].as_str()), (Some(false), Some("cancelled")));
    }
}
