//! Diagnose commands (plan 2026-11-09-v0.3, goals 1-5): culprits, stutters, slow boot, heat and
//! leaks. Each command wraps a blocking `<name>_json` so the built-in AI's handlers call the same
//! code. Culprits read here (Task Manager's lister); the rest come from the service through
//! `supercharge_cli::diag`. `setup` starts the hang watcher.

mod culprits;
mod hang;

use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;
use supercharge_cli::diag as reads;
use supercharge_cli::{call, Server};
use supercharge_core::protocol::{Request, Response};
use sysinfo::{MemoryRefreshKind, RefreshKind, System};

use crate::taskmgr::list::Lister;

/// Kept between calls: CPU and disk rates need the previous sample.
static LISTER: Mutex<Option<Lister>> = Mutex::new(None);

async fn run(f: fn(&Value) -> Result<Value, String>, args: Option<Value>) -> Result<Value, String> {
    let args = args.unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || f(&args)).await.map_err(|e| e.to_string())?
}

/// Leaks the service has found; none when it is not running (no "growing" then).
fn leaks() -> Vec<supercharge_core::diag::Leak> {
    match call(Server::Service, &Request::Leaks) {
        Ok(Response::Leaks { items }) => items,
        _ => vec![],
    }
}

pub fn culprits_json(_args: &Value) -> Result<Value, String> {
    let groups = {
        let mut guard = LISTER.lock().unwrap_or_else(|p| p.into_inner());
        let fresh = guard.is_none();
        let lister = guard.get_or_insert_with(Lister::new);
        if fresh {
            // The first reading has no rates yet; a short second one gives them.
            lister.list(None);
            std::thread::sleep(Duration::from_millis(500));
        }
        lister.list(None)
    };
    let ram = System::new_with_specifics(RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram())).total_memory();
    serde_json::to_value(culprits::culprits(&groups, &leaks(), ram, &reads::local_hhmm)).map_err(|e| e.to_string())
}

pub fn stutters_list_json(args: &Value) -> Result<Value, String> {
    reads::stutters_list(args)
}

pub fn stutter_get_json(args: &Value) -> Result<Value, String> {
    reads::stutter_get(args)
}

pub fn boot_explain_json(args: &Value) -> Result<Value, String> {
    reads::boot_explain(args)
}

pub fn heat_status_json(args: &Value) -> Result<Value, String> {
    reads::heat_status(args)
}

pub fn leaks_list_json(args: &Value) -> Result<Value, String> {
    reads::leaks_list(args)
}

#[tauri::command]
pub async fn culprits(args: Option<Value>) -> Result<Value, String> {
    run(culprits_json, args).await
}

#[tauri::command]
pub async fn stutters_list(args: Option<Value>) -> Result<Value, String> {
    run(stutters_list_json, args).await
}

#[tauri::command]
pub async fn stutter_get(args: Option<Value>) -> Result<Value, String> {
    run(stutter_get_json, args).await
}

#[tauri::command]
pub async fn boot_explain(args: Option<Value>) -> Result<Value, String> {
    run(boot_explain_json, args).await
}

#[tauri::command]
pub async fn heat_status(args: Option<Value>) -> Result<Value, String> {
    run(heat_status_json, args).await
}

#[tauri::command]
pub async fn leaks_list(args: Option<Value>) -> Result<Value, String> {
    run(leaks_list_json, args).await
}

/// Starts the hang watcher (a foreground window not responding for 2 s marks a stutter).
pub fn setup(_app: &tauri::AppHandle) {
    hang::spawn();
}
