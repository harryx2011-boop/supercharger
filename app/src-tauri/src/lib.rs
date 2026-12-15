//! Supercharger desktop app: unelevated reads for the UI, elevated work through the service pipe.

mod ai;
mod apply;
mod apps;
mod bench;
mod care;
mod cuda;
mod customize;
mod diag;
mod gpu_tools;
mod health;
mod levels;
mod notify;
mod od_sync;
mod profiles;
mod services;
mod storage;
mod taskmgr;
mod tweaks;
mod curve;
mod gpu;
mod history;
mod io;
mod snapshot;

use std::sync::Mutex;
use supercharge_cli::{call, Server};
use supercharge_core::protocol::{Request, Response};

/// `async` so the process walk runs on Tauri's worker pool, not the window thread.
#[tauri::command(async)]
fn snapshot(reader: tauri::State<Mutex<snapshot::Reader>>) -> snapshot::Snapshot {
    reader.lock().expect("snapshot reader").snapshot()
}

/// Read-only V/F curve for the GPU tab editor (spec S11).
#[tauri::command]
async fn gpu_curve() -> Result<Vec<curve::Point>, String> {
    tauri::async_runtime::spawn_blocking(curve::read_curve).await.map_err(|e| e.to_string())?
}

/// Optimize runs in the elevated service (plan Q14); the app only relays the reply.
#[tauri::command]
async fn optimize() -> Result<Response, String> {
    tauri::async_runtime::spawn_blocking(|| call(Server::Service, &Request::Optimize))
        .await
        .map_err(|e| e.to_string())?
}

/// Day or week buckets for the Analytics charts (spec F10); errors are UI-ready strings.
#[tauri::command]
async fn history(range: supercharge_core::protocol::HistoryRange) -> Result<Vec<supercharge_core::protocol::Bucket>, String> {
    tauri::async_runtime::spawn_blocking(move || history::fetch(range)).await.map_err(|e| e.to_string())?
}

/// GPU write through the UAC-elevated CLI (spec F9); blocks a worker until the CLI exits.
#[tauri::command]
async fn apply_gpu(action: apply::Action) -> apply::Outcome {
    tauri::async_runtime::spawn_blocking(move || apply::apply(action))
        .await
        .unwrap_or_else(|e| apply::Outcome { ok: false, gpu: None, message: Some(e.to_string()) })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // First, so a second launch (tray at login, toast click) only wakes this one.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| notify::on_second_instance(app, args)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .manage(Mutex::new(snapshot::Reader::new()))
        // Plan 2026-11-09-v0.3: background parts of each agent's module start here.
        .setup(|app| {
            bench::migrate_legacy_dirs();
            let handle = app.handle();
            notify::setup(handle);
            diag::setup(handle);
            levels::setup(handle);
            od_sync::setup(handle);
            Ok(())
        })
        .on_window_event(notify::on_window_event)
        .invoke_handler(tauri::generate_handler![
            snapshot, gpu_curve, optimize, history, apply_gpu,
            // Plan 2026-11-07-lively: one module per agent; bodies replace the stubs, names stay.
            tweaks::tweaks_list,
            od_sync::od_sync_state,
            tweaks::tweaks_apply,
            tweaks::tweaks_history,
            tweaks::tweaks_undo_all,
            gpu_tools::gpu_applied,
            gpu_tools::gpu_stress,
            gpu_tools::gpu_stress_stop,
            gpu_tools::gpu_autotune,
            gpu_tools::level_apply,
            gpu_tools::level_current,
            taskmgr::procs_list,
            taskmgr::proc_action,
            taskmgr::startup_list,
            taskmgr::startup_toggle,
            taskmgr::boot_times,
            taskmgr::tasks::tasks_list,
            taskmgr::tasks::task_set,
            storage::storage_overview,
            storage::storage_scan,
            storage::storage_scan_result,
            storage::storage_dupes,
            storage::storage_dupes_result,
            storage::storage_recycle,
            storage::storage_clean,
            storage::storage_known_folders,
            storage::storage_move_folder,
            storage::storage_move_back,
            storage::storage_compress,
            cuda::cuda_info,
            cuda::cuda_vram_apps,
            cuda::cuda_presets,
            cuda::cuda_preset_set,
            health::health,
            bench::bench_run,
            bench::bench_record,
            bench::bench_history,
            // Plan 2026-11-09-v0.3: same rule, one module per agent.
            levels::levels_get,
            levels::levels_set,
            levels::approvals_pending,
            levels::approval_answer,
            levels::agents_setup_status,
            levels::agents_setup_write,
            ai::ai_status,
            ai::ai_sign_in,
            ai::ai_sign_in_cancel,
            ai::ai_sign_out,
            ai::ai_set_key,
            ai::ai_models,
            ai::ai_send,
            ai::ai_stop,
            ai::ai_tool_answer,
            diag::culprits,
            diag::stutters_list,
            diag::stutter_get,
            diag::boot_explain,
            diag::heat_status,
            diag::leaks_list,
            care::checkup_run,
            care::checkup_list,
            care::checkup_get,
            care::driver_check,
            care::driver_skip,
            care::safety_list,
            care::safety_undo,
            care::autostart_get,
            care::autostart_set,
            storage::big::storage_big_folders,
            storage::big::storage_big_move,
            storage::big::storage_big_move_back,
            profiles::profiles_get,
            profiles::profiles_set,
            profiles::profile_undo,
            services::services_list,
            services::service_set,
            services::services_bloat,
            services::services_apply,
            services::service_undo,
            apps::apps_list,
            apps::apps_remove,
            apps::apps_removed,
            apps::apps_restore,
            customize::settings_list,
            customize::setting_set,
            customize::explorer_restart,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
