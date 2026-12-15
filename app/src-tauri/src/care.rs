//! Upkeep that runs itself (plan 2026-11-09-v0.3, goals 6, 7 and 9): the weekly checkup, the
//! NVIDIA driver check, the Safety page and "Start with Windows". `tick` runs from the alert
//! pump every 10 s and starts the checkup (Sunday 10:00 or the next start after it, never during a
//! game) and the daily driver check; each tells Harry through `notify::post`.

mod checkup;
mod driver;
mod schedule;
#[path = "safety/mod.rs"]
mod safety;

use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering::Relaxed};
use std::time::Duration;
use supercharge_cli::{call, Server};
use supercharge_core::alerts::{Alert, AlertKind};
use supercharge_core::protocol::{HistoryRange, Request, Response};
use tauri::AppHandle;

use crate::notify::autostart;

const STUTTER_WEEK_S: u64 = 7 * 86_400;

static CHECKUP_BUSY: AtomicBool = AtomicBool::new(false);
static DRIVER_BUSY: AtomicBool = AtomicBool::new(false);
/// The last checkup's time; -1 until read from disk.
static LAST_CHECKUP: AtomicI64 = AtomicI64::new(-1);
/// When the next driver check is due; 0 until read from disk.
static NEXT_DRIVER: AtomicU64 = AtomicU64::new(0);
/// No checkup before this time; set after a failed run.
static CHECKUP_RETRY: AtomicU64 = AtomicU64::new(0);
const RETRY_S: u64 = 3_600;

/// The next try: `due` after a good save, an hour from now after a failed one (a full disk must not rerun every tick).
fn retry_at(saved: Result<(), String>, due: u64, now: u64) -> u64 {
    if saved.is_ok() { due } else { now + RETRY_S }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

fn now_s() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn checkups_dir() -> Result<PathBuf, String> {
    crate::bench::data_file("checkups")
}

fn stutters_this_week() -> Option<u32> {
    let dir = supercharge_tweaks::program_data().ok()?.join(r"Supercharger\stutters");
    let since = std::time::SystemTime::now() - Duration::from_secs(STUTTER_WEEK_S);
    let rd = std::fs::read_dir(dir).ok()?;
    Some(rd.flatten().filter(|e| e.metadata().ok().and_then(|m| m.modified().ok()).is_some_and(|m| m >= since)).count() as u32)
}

fn gather() -> checkup::Inputs {
    let boot_ms = match call(Server::Service, &Request::BootTimes) {
        Ok(Response::BootTimes { boots }) => boots.iter().max_by_key(|b| b.t).map(|b| b.ms),
        _ => None,
    };
    let (drives, junk) = crate::storage::health_inputs();
    let free = drives.as_array().and_then(|a| a.iter().find(|d| d["mount"].as_str().is_some_and(|m| m.eq_ignore_ascii_case(r"C:\")))?["freeBytes"].as_u64());
    let temp = crate::history::fetch(HistoryRange::Week).ok().and_then(|b| b.iter().filter_map(|x| x.gpu_temp_c).reduce(f32::max));
    let startup = supercharge_cli::tools::procs::startup::list().into_iter().filter(|e| e.enabled && e.name != autostart::NAME).map(|e| e.name).collect();
    checkup::Inputs { boot_ms, junk_bytes: Some(junk), free_bytes: free, gpu_temp_c: temp, stutters: stutters_this_week(), startup: Some(startup) }
}

fn run_checkup() -> Result<checkup::Report, String> {
    let dir = checkups_dir()?;
    let prev = checkup::all(&dir).into_iter().next();
    let r = checkup::build(&gather(), prev.as_ref(), now_s());
    checkup::save(&dir, &r)?;
    LAST_CHECKUP.store(r.t as i64, Relaxed);
    Ok(r)
}

fn checkup_alert(r: &checkup::Report) -> Alert {
    let body = match checkup::worse(r) {
        0 => "Nothing got worse since last week.".to_string(),
        1 => "One thing got worse since last week, with a fix ready.".to_string(),
        n => format!("{n} things got worse since last week, each with a fix ready."),
    };
    Alert { cause: format!("checkup:{}", r.id), t: r.t, kind: AlertKind::Checkup, title: "Your weekly checkup is ready".into(), body, tab: "checkup".into(), focus: Some(format!("report:{}", r.id)), critical: false, popup: true, action: None }
}

async fn installed_driver() -> Option<String> {
    crate::cuda::cuda_info(Some(false)).await.ok()?["driver"].as_str().map(String::from)
}

async fn fetch_lookup() -> Option<String> {
    let client = reqwest::Client::builder().https_only(true).redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(20)).build().ok()?;
    let body = client.get(driver::LOOKUP).send().await.ok()?.error_for_status().ok()?.text().await.ok()?;
    (body.len() < 1 << 20).then_some(body)
}

async fn driver_now(force: bool) -> Result<Value, String> {
    let file = crate::bench::data_file("driver.json")?;
    let mut s: driver::Stored = crate::bench::load_json(&file);
    let now = now_s();
    let mut saved = Ok(());
    if force || now >= s.checked_t + driver::DAY_S {
        s.latest = fetch_lookup().await.and_then(|b| driver::parse(&b));
        s.checked_t = now;
        saved = crate::bench::save_json(&file, &s);
    }
    NEXT_DRIVER.store(retry_at(saved.clone(), s.checked_t + driver::DAY_S, now), Relaxed);
    saved?;
    Ok(driver::view(installed_driver().await.as_deref(), &s))
}

fn driver_alert(v: &Value) -> Option<Alert> {
    let latest = v["latest"].as_str()?;
    let body = format!("Version {latest} is out{}. You have {}.", v["latestDate"].as_str().map(|d| format!(" ({d})")).unwrap_or_default(), v["installed"].as_str()?);
    Some(Alert { cause: format!("driver:{latest}"), t: now_s(), kind: AlertKind::Driver, title: "A new NVIDIA driver is ready".into(), body, tab: "checkup".into(), focus: Some("driver".into()), critical: false, popup: true, action: None })
}

/// Called by the alert pump every 10 s.
pub fn tick(app: &AppHandle, gaming: bool) {
    let now = now_s();
    if LAST_CHECKUP.load(Relaxed) == -1 {
        let last = checkups_dir().ok().and_then(|d| checkup::all(&d).first().map(|r| r.t as i64));
        LAST_CHECKUP.store(last.unwrap_or(0), Relaxed);
    }
    let last = Some(LAST_CHECKUP.load(Relaxed)).filter(|t| *t > 0);
    if !gaming && now >= CHECKUP_RETRY.load(Relaxed) && schedule::checkup_due(last, now as i64, crate::notify::local_offset_s()) && !CHECKUP_BUSY.swap(true, Relaxed) {
        let app = app.clone();
        std::thread::spawn(move || {
            match run_checkup() {
                Ok(r) => crate::notify::post(&app, checkup_alert(&r)),
                Err(e) => {
                    eprintln!("checkup: {e}");
                    CHECKUP_RETRY.store(retry_at(Err(e), 0, now_s()), Relaxed);
                }
            }
            CHECKUP_BUSY.store(false, Relaxed);
        });
    }
    if now >= NEXT_DRIVER.load(Relaxed) && !DRIVER_BUSY.swap(true, Relaxed) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Ok(v) = driver_now(false).await
                && v["status"] == "update"
                && let Some(a) = driver_alert(&v)
            {
                crate::notify::post(&app, a);
            }
            DRIVER_BUSY.store(false, Relaxed);
        });
    }
}

#[tauri::command]
pub async fn checkup_run() -> Result<Value, String> {
    let r = blocking(run_checkup).await??;
    serde_json::to_value(r).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn checkup_list() -> Result<Value, String> {
    let dir = checkups_dir()?;
    blocking(move || checkup::all(&dir).iter().map(|r| json!({ "id": r.id, "t": r.t, "worse": checkup::worse(r) })).collect::<Vec<_>>().into()).await
}

#[tauri::command]
pub async fn checkup_get(id: String) -> Result<Value, String> {
    let r = checkup::get(&checkups_dir()?, &id)?;
    serde_json::to_value(r).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn driver_check(force: Option<bool>) -> Result<Value, String> {
    driver_now(force == Some(true)).await
}

#[tauri::command]
pub async fn driver_skip(version: String) -> Result<Value, String> {
    if !driver::valid_version(&version) {
        return Err("not a driver version".into());
    }
    let file = crate::bench::data_file("driver.json")?;
    let mut s: driver::Stored = crate::bench::load_json(&file);
    s.skipped = Some(version);
    crate::bench::save_json(&file, &s)?;
    Ok(json!({ "ok": true }))
}

#[tauri::command]
pub async fn safety_list() -> Result<Value, String> {
    blocking(|| serde_json::to_value(safety::list()).map_err(|e| e.to_string())).await?
}

#[tauri::command]
pub async fn safety_undo(id: String) -> Result<Value, String> {
    blocking(move || safety::undo(&id)).await
}

#[tauri::command]
pub async fn autostart_get() -> Result<Value, String> {
    Ok(json!({ "on": autostart::get() }))
}

#[tauri::command]
pub async fn autostart_set(on: bool) -> Result<Value, String> {
    blocking(move || safety::ok_or_message(autostart::set(on))).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_save_waits_an_hour_instead_of_rerunning_every_tick() {
        assert_eq!(retry_at(Ok(()), 5_000, 1_000), 5_000);
        assert_eq!(retry_at(Err("disk full".into()), 5_000, 1_000), 1_000 + RETRY_S);
    }

    #[test]
    #[ignore = "one HTTPS request to NVIDIA's driver lookup"]
    fn live_driver_check() {
        let v = tauri::async_runtime::block_on(driver_now(true)).unwrap();
        println!("driver_check: {v}");
        assert!(["current", "update", "skipped", "unknown"].contains(&v["status"].as_str().unwrap()));
    }
}
