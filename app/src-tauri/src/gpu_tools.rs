//! Dial + GPU tools (plan 2026-11-07-lively, Q82/Q83/Q92/Q49). The level and auto-tune write
//! through the elevated CLI (one UAC each, R12); the applied-state read and the stress test run
//! here, unelevated. JSON shapes follow the plan's "Dial + GPU tools" contract.

mod jobs;
mod level_store;

use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};

use supercharge_cli::tools::gpu_tools::nvml::{Nvml, CLOCK_GRAPHICS, CLOCK_MEM};
use supercharge_cli::tools::level;

/// A level change waits for the UAC prompt and powercfg; past this the CLI is treated as hung.
const LEVEL_TIMEOUT_MS: u32 = 120_000;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| format!("background task failed: {e}"))
}

fn apply_level(l: level::Level) -> Value {
    let args = vec!["apply-level".to_string(), "--level".into(), level::name(l).into()];
    let mut v = crate::apply::run_cli_elevated(args, LEVEL_TIMEOUT_MS)
        .unwrap_or_else(|e| json!({ "ok": false, "message": e, "level": level::name(l), "powerPlan": null, "gpuLimitW": null }));
    let at = level_store::now_ms();
    v["appliedAt"] = Value::Null;
    if let Some(stored) = level_store::from_result(&v, at) {
        v["appliedAt"] = at.into();
        if let Err(e) = level_store::save(&stored) {
            let before = v["message"].as_str().map(|m| format!("{m}; ")).unwrap_or_default();
            v["message"] = format!("{before}applied, but {e}").into();
        }
    }
    v
}

#[tauri::command]
pub async fn level_apply(level: String) -> Result<Value, String> {
    let l = level::parse_level(&level).ok_or("level must be quiet, balanced, max or surge")?;
    blocking(move || apply_level(l)).await
}

#[tauri::command]
pub async fn level_current() -> Result<Value, String> {
    blocking(|| level_store::current(level_store::load(), level::active_plan())).await
}

fn applied() -> Result<Value, String> {
    let n = Nvml::open().ok_or("no NVIDIA GPU found")?;
    let l = n.limits();
    let curve = crate::curve::read_curve().ok().map(|pts| pts.iter().filter(|p| p.delta_khz != 0).count());
    Ok(json!({
        "powerLimitW": l.map(|l| l.now_w),
        "stockLimitW": l.map(|l| l.stock_w),
        "coreOffsetMhz": n.offset_mhz(CLOCK_GRAPHICS),
        "memOffsetMhz": n.offset_mhz(CLOCK_MEM),
        "fanAuto": n.fan_auto(),
        "curveDeltas": curve,
    }))
}

#[tauri::command]
pub async fn gpu_applied() -> Result<Value, String> {
    blocking(applied).await?
}

#[tauri::command]
pub async fn gpu_stress(app: AppHandle, minutes: u32) -> Result<Value, String> {
    let seconds = minutes.clamp(1, 60) * 60;
    let flag = Arc::new(AtomicBool::new(false));
    let id = jobs::register(jobs::Stop::Flag(flag.clone()))?;
    std::thread::spawn(move || {
        jobs::stress_job(id, seconds, &flag, |v| {
            let _ = app.emit("gpu-stress", v);
        });
        jobs::forget(id);
    });
    Ok(json!({ "jobId": id }))
}

/// Stops a stress test or an auto-tune (which then puts its starting offset back).
#[tauri::command]
pub async fn gpu_stress_stop(job_id: u32) -> Result<Value, String> {
    Ok(if jobs::stop(job_id) { json!({ "ok": true }) } else { json!({ "ok": false, "message": "that job is not running" }) })
}

#[tauri::command]
pub async fn gpu_autotune(app: AppHandle, step_mhz: i32, max_mhz: i32, seconds_per_step: u32) -> Result<Value, String> {
    if !(5..=100).contains(&step_mhz) || !(0..=1000).contains(&max_mhz) || !(10..=600).contains(&seconds_per_step) {
        return Err("step 5-100 MHz, max 0-1000 MHz, 10-600 s per step".into());
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let progress = std::env::temp_dir().join(format!("supercharge-autotune-{}-{nanos}.jsonl", std::process::id()));
    let id = jobs::register(jobs::Stop::File(format!("{}.stop", progress.display()).into()))?;
    let args: Vec<String> = vec![
        "autotune".into(),
        "--step".into(),
        step_mhz.to_string(),
        "--max".into(),
        max_mhz.to_string(),
        "--seconds".into(),
        seconds_per_step.to_string(),
        "--progress".into(),
        progress.display().to_string(),
    ];
    let timeout = jobs::autotune_timeout_ms(step_mhz, max_mhz, seconds_per_step);
    std::thread::spawn(move || {
        jobs::autotune_job(id, args, progress, timeout, move |v| {
            let _ = app.emit("gpu-autotune", v);
        });
        jobs::forget(id);
    });
    Ok(json!({ "jobId": id }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_applied_reads_this_pcs_card_without_writing() {
        match applied() {
            Ok(v) => {
                for key in ["powerLimitW", "stockLimitW", "coreOffsetMhz", "memOffsetMhz", "fanAuto", "curveDeltas"] {
                    assert!(v.get(key).is_some(), "{key} missing: {v}");
                }
                println!("applied: {v}");
            }
            Err(e) => println!("no NVIDIA GPU on this PC: {e}"),
        }
    }
}
