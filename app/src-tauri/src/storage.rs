//! Storage tab (plan 2026-11-07-lively Q71, Q89, Q90): quick totals on open, a deep folder map
//! and duplicate finder as background jobs, junk cleanup, Recycle Bin sends, known-folder moves
//! and NTFS compression. Nothing here deletes a user file for good: duplicates and other picks go
//! to the Recycle Bin; only the fixed junk catalog is deleted, and only when Harry asks.
//!
//! Jobs: `storage_scan`, `storage_dupes` and `storage_compress` return `{jobId}` and stream
//! `storage-progress`. `storage_scan_result({jobId})` / `storage_dupes_result({jobId})` take the
//! result; pass `cancel: true` to stop a running job instead. `storage_compress` with the path
//! `"compactos"` runs CompactOS through the elevated CLI (UAC) instead of a folder.

pub mod big;
mod compress;
mod dupes;
mod jobs;
mod junk_cache;
pub(crate) mod known;
mod shell;
mod walk;

use rayon::prelude::*;
use serde_json::{json, Value};
use std::path::{Component, PathBuf};
use supercharge_cli::tools::storage::junk;
use tauri::{AppHandle, Emitter};

const CLEAN_TIMEOUT_MS: u32 = 10 * 60 * 1000;
const COMPACTOS_TIMEOUT_MS: u32 = 60 * 60 * 1000;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

fn emitter(app: AppHandle) -> impl Fn(jobs::Event) + Send + 'static {
    move |e| {
        let _ = app.emit("storage-progress", e);
    }
}

/// Folders a pick from the UI may never touch: Windows, the Program Files folders, ProgramData.
fn system_dirs() -> Vec<PathBuf> {
    let env = ["ProgramFiles", "ProgramFiles(x86)", "ProgramData"].into_iter().filter_map(std::env::var_os).map(PathBuf::from);
    junk::windows_dir().into_iter().chain(env).collect()
}

/// A path from the UI: absolute on a drive letter, existing; for changes also not a drive root
/// and not inside a system folder.
fn user_path(s: &str, change: bool, system: &[PathBuf]) -> Result<PathBuf, String> {
    let p = PathBuf::from(s);
    let mut parts = p.components();
    let local = matches!(parts.next(), Some(Component::Prefix(x)) if matches!(x.kind(), std::path::Prefix::Disk(_))) && matches!(parts.next(), Some(Component::RootDir));
    if !local {
        return Err(format!("{s} is not a local drive path"));
    }
    if change && parts.next().is_none() {
        return Err(format!("{s} is a whole drive"));
    }
    if change && system.iter().any(|d| known::inside(&p, d)) {
        return Err(format!("{s} is in a system folder"));
    }
    if !p.exists() {
        return Err(format!("{s} does not exist"));
    }
    if change {
        // The checks above read the raw text; `..`, forward slashes, a trailing dot and 8.3 names
        // reach the same folder under another spelling. Ask Windows where the path really lands.
        let real = p.canonicalize().map_err(|e| format!("{s} cannot be resolved: {e}"))?;
        if real.components().count() <= 2 {
            return Err(format!("{s} is a whole drive"));
        }
        if system.iter().any(|d| known::inside(&real, &d.canonicalize().unwrap_or_else(|_| d.clone()))) {
            return Err(format!("{s} is in a system folder"));
        }
    }
    Ok(p)
}

fn drives() -> Vec<Value> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .map(|d| json!({ "mount": d.mount_point().display().to_string(), "label": d.name().to_string_lossy(), "fs": d.file_system().to_string_lossy(), "totalBytes": d.total_space(), "freeBytes": d.available_space().min(d.total_space()) }))
        .collect()
}

fn junk_list(recycle: u64) -> Vec<Value> {
    junk::CATALOG
        .par_iter()
        .map(|j| {
            let bytes: u64 = if j.id == "recycle_bin" { recycle } else { junk::roots(j).par_iter().map(|r| junk::root_bytes(r, j.only, &walk::size)).sum() };
            json!({ "id": j.id, "name": j.name, "bytes": bytes, "needsAdmin": j.needs_admin, "detail": j.detail })
        })
        .collect()
}

fn overview() -> Value {
    let recycle = shell::recycle_bin_bytes();
    json!({ "drives": drives(), "junk": junk_list(recycle), "recycleBinBytes": recycle })
}

fn junk_total() -> u64 {
    junk_list(shell::recycle_bin_bytes()).iter().filter_map(|j| j["bytes"].as_u64()).sum()
}

/// The drives and junk total for the dashboard health summary; the junk total comes from
/// `junk_cache` so the 10 s poll does not walk the disk each time.
pub(crate) fn health_inputs() -> (Value, u64) {
    let junk = junk_cache::JUNK.lock().unwrap_or_else(|e| e.into_inner()).get(std::time::Instant::now(), junk_total);
    (Value::Array(drives()), junk)
}

fn clean(mut ids: Vec<String>) -> Value {
    let (mut freed, mut failed, mut admin) = (0u64, Vec::<Value>::new(), Vec::<&str>::new());
    ids.sort();
    ids.dedup();
    for id in &ids {
        match junk::find(id) {
            None => failed.push(json!({ "id": id, "message": "unknown junk id" })),
            Some(j) if j.needs_admin => admin.push(j.id),
            Some(j) if j.id == "recycle_bin" => {
                let bytes = shell::recycle_bin_bytes();
                match shell::empty_recycle_bin() {
                    Ok(()) => freed += bytes,
                    Err(m) => failed.push(json!({ "id": id, "message": m })),
                }
            }
            Some(j) => freed += junk::clean(j),
        }
    }
    if !admin.is_empty() {
        let args = vec!["clean-junk".to_string(), "--ids".into(), admin.join(",")];
        match crate::apply::run_cli_elevated(args, CLEAN_TIMEOUT_MS) {
            Ok(v) if v["ok"] == true => freed += v["freedBytes"].as_u64().unwrap_or(0),
            Ok(v) => failed.extend(admin.iter().map(|id| json!({ "id": id, "message": v["message"].as_str().unwrap_or("the elevated clean failed") }))),
            Err(m) => failed.extend(admin.iter().map(|id| json!({ "id": id, "message": m }))),
        }
    }
    junk_cache::JUNK.lock().unwrap_or_else(|e| e.into_inner()).clear();
    json!({ "ok": failed.is_empty(), "freedBytes": freed, "failed": failed })
}

fn recycle(paths: Vec<String>) -> Value {
    let system = system_dirs();
    let (mut recycled, mut failed) = (0u32, Vec::<Value>::new());
    for s in &paths {
        match user_path(s, true, &system).and_then(|p| shell::recycle(&p)) {
            Ok(()) => recycled += 1,
            Err(m) => failed.push(json!({ "path": s, "message": m })),
        }
    }
    junk_cache::JUNK.lock().unwrap_or_else(|e| e.into_inner()).clear();
    json!({ "ok": failed.is_empty(), "recycled": recycled, "failed": failed })
}

fn job_result(job_id: &str, cancel: Option<bool>) -> Result<Value, String> {
    if cancel == Some(true) {
        return if jobs::cancel(job_id) { Ok(json!({ "ok": true })) } else { Err(format!("no job {job_id}")) };
    }
    jobs::take(job_id)
}

fn ok_or_message(r: Result<(), String>) -> Value {
    match r {
        Ok(()) => json!({ "ok": true }),
        Err(m) => json!({ "ok": false, "message": m }),
    }
}

#[tauri::command]
pub async fn storage_overview() -> Result<Value, String> {
    blocking(overview).await
}

#[tauri::command]
pub async fn storage_scan(app: AppHandle, root: String) -> Result<Value, String> {
    let root = user_path(&root, false, &[])?;
    Ok(json!({ "jobId": jobs::start("scan", false, emitter(app), move |p| walk::scan(&root, p)) }))
}

#[tauri::command]
pub async fn storage_scan_result(job_id: String, cancel: Option<bool>) -> Result<Value, String> {
    job_result(&job_id, cancel)
}

#[tauri::command]
pub async fn storage_dupes(app: AppHandle, root: String, min_bytes: Option<u64>) -> Result<Value, String> {
    let root = user_path(&root, false, &[])?;
    let min = min_bytes.unwrap_or(1 << 20);
    Ok(json!({ "jobId": jobs::start("dupes", false, emitter(app), move |p| dupes::dupes(&root, min, p)) }))
}

#[tauri::command]
pub async fn storage_dupes_result(job_id: String, cancel: Option<bool>) -> Result<Value, String> {
    job_result(&job_id, cancel)
}

#[tauri::command]
pub async fn storage_recycle(paths: Vec<String>) -> Result<Value, String> {
    blocking(move || recycle(paths)).await
}

#[tauri::command]
pub async fn storage_clean(ids: Vec<String>) -> Result<Value, String> {
    blocking(move || clean(ids)).await
}

#[tauri::command]
pub async fn storage_known_folders() -> Result<Value, String> {
    blocking(|| Value::from(known::list())).await
}

#[tauri::command]
pub async fn storage_move_folder(id: String, target: String) -> Result<Value, String> {
    blocking(move || ok_or_message(known::move_folder(&id, &PathBuf::from(target)))).await
}

#[tauri::command]
pub async fn storage_move_back(id: String) -> Result<Value, String> {
    blocking(move || ok_or_message(known::move_back(&id))).await
}

#[tauri::command]
pub async fn storage_compress(app: AppHandle, path: String, on: bool) -> Result<Value, String> {
    if path.eq_ignore_ascii_case("compactos") {
        let flag = if on { "--on" } else { "--off" };
        let work = move |_: &jobs::Progress| crate::apply::run_cli_elevated(vec!["compactos".into(), flag.into()], COMPACTOS_TIMEOUT_MS);
        return Ok(json!({ "jobId": jobs::start("compactos", true, emitter(app), work) }));
    }
    let p = user_path(&path, true, &system_dirs())?;
    Ok(json!({ "jobId": jobs::start("compress", true, emitter(app), move |pr| compress::compress_tree(&p, on, pr)) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_paths_must_be_local_and_changes_stay_out_of_system_folders() {
        let system = [PathBuf::from(r"C:\Windows"), PathBuf::from(r"C:\Program Files")];
        let tmp = std::env::temp_dir().display().to_string();
        assert!(user_path(&tmp, true, &system).is_ok());
        assert!(user_path(r"C:\", false, &system).is_ok(), "a whole drive can be scanned");
        assert!(user_path(r"C:\", true, &system).unwrap_err().contains("whole drive"));
        assert!(user_path(r"C:\Windows\System32", true, &system).unwrap_err().contains("system"));
        assert!(user_path(r"c:\program files\x", true, &system).unwrap_err().contains("system"));
        assert!(user_path(r"\\server\share", false, &system).unwrap_err().contains("local"));
        assert!(user_path(r"relative\x", false, &system).unwrap_err().contains("local"));
        assert!(user_path(r"C:\no\such\folder-sc", false, &system).unwrap_err().contains("exist"));
    }

    #[test]
    fn a_system_folder_reached_by_a_non_canonical_path_is_still_refused() {
        // audit supercharge-security-7: the guard compared the raw string, so `..`, forward
        // slashes and a trailing dot on a folder name slipped past it.
        let base = walk::tests::scratch("user-path-guard");
        let sys = base.join("sys");
        std::fs::create_dir_all(sys.join("inner")).unwrap();
        std::fs::create_dir_all(base.join("other")).unwrap();
        let system = [sys.clone()];
        let b = base.display().to_string();
        for p in [
            format!(r"{b}\other\..\sys\inner"),
            format!(r"{b}\other\..\sys"),
            format!(r"{}\sys\inner", b.replace('\\', "/")),
            format!(r"{b}\sys.\inner"),
            format!(r"{b}\SYS\Inner"),
        ] {
            let e = user_path(&p, true, &system).expect_err(&format!("{p} reached a system folder"));
            assert!(e.contains("system"), "{p}: {e}");
        }
        assert!(user_path(&format!(r"{b}\other"), true, &system).is_ok(), "a folder beside it is fine");
        assert!(user_path(r"C:\Users\..", true, &system).unwrap_err().contains("whole drive"), "`..` back to the root is a whole drive");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn clean_refuses_unknown_ids_without_touching_anything() {
        let v = clean(vec!["../../Windows".into()]);
        assert_eq!(v["ok"], false);
        assert_eq!(v["freedBytes"], 0);
        assert_eq!(v["failed"][0]["message"], "unknown junk id");
    }

    #[test]
    fn live_storage_overview_prints() {
        let t = std::time::Instant::now();
        let v = overview();
        assert!(v["drives"].as_array().unwrap().iter().any(|d| d["mount"] == r"C:\"));
        println!("overview in {:?}: {v:#}", t.elapsed());
    }

    #[test]
    fn live_small_scan_and_dupes_run_as_jobs() {
        let d = walk::tests::scratch("live-jobs");
        std::fs::write(d.join("a.bin"), vec![3u8; 200_000]).unwrap();
        std::fs::write(d.join("b.bin"), vec![3u8; 200_000]).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let root = d.clone();
        let id = jobs::start("scan", false, move |e| tx.send(e).unwrap(), move |p| walk::scan(&root, p));
        let last = rx.iter().find(|e| e.done).unwrap();
        let scan = job_result(&id, None).unwrap();
        println!("scan done event {last:?}\nscan {scan}");
        let (tx, rx) = std::sync::mpsc::channel();
        let root = d.clone();
        let id = jobs::start("dupes", false, move |e| tx.send(e).unwrap(), move |p| dupes::dupes(&root, 1, p));
        rx.iter().find(|e| e.done).unwrap();
        let dupes = job_result(&id, None).unwrap();
        println!("dupes {dupes}");
        assert_eq!(dupes["groups"][0]["files"].as_array().unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }
}
