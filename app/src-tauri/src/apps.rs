//! Store app remover (v0.4, from optimizerDuck's Bloatware page): lists removable Store apps,
//! removes them for this user only (no UAC), and records each removal so Undo can register the
//! app again while Windows still holds its files (`%LOCALAPPDATA%\Supercharge\apps-removed.json`).

mod rules;

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::bench::{data_file, load_json, save_json};
use rules::{App, Outcome};
use supercharge_cli::tools::storage::junk::windows_dir;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const RECORD: &str = "apps-removed.json";
const RECORD_CAP: usize = 50;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Removed {
    full_name: String,
    family: String,
    display: String,
    location: String,
    at: u64,
}

fn powershell(script: &str) -> Result<String, String> {
    let home = windows_dir().ok_or("cannot find the Windows folder")?.join(r"System32\WindowsPowerShell\v1.0");
    let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(utf16);
    let out = Command::new(home.join("powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded])
        .env("PSModulePath", home.join("Modules"))
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("cannot run PowerShell: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().chars().take(300).collect());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn install_roots() -> Vec<PathBuf> {
    let apps = std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join("WindowsApps"));
    apps.into_iter().chain(windows_dir().map(|w| w.join("SystemApps"))).collect()
}

fn list() -> Result<Vec<App>, String> {
    rules::parse(&powershell(&rules::list_script())?, rules::known())
}

fn reply(results: &[Outcome], mut failed: Vec<Value>) -> Value {
    let done: Vec<&str> = results.iter().filter(|r| r.ok).map(|r| r.id.as_str()).collect();
    failed.extend(results.iter().filter(|r| !r.ok).map(|r| json!({ "id": r.id, "message": r.message })));
    json!({ "ok": failed.is_empty(), "done": done, "failed": failed })
}

fn remove(ids: Vec<String>) -> Result<Value, String> {
    let apps = list()?;
    let picked: Vec<&App> = apps.iter().filter(|a| ids.contains(&a.full_name)).collect();
    let missing: Vec<Value> = ids.iter().filter(|id| !picked.iter().any(|a| &a.full_name == *id)).map(|id| json!({ "id": id, "message": "This app is no longer installed." })).collect();
    if picked.is_empty() {
        return Ok(reply(&[], missing));
    }
    let names: Vec<&str> = picked.iter().map(|a| a.full_name.as_str()).collect();
    let results = rules::outcomes(&powershell(&rules::remove_script(&names)?)?)?;
    let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let path = data_file(RECORD)?;
    let mut record: Vec<Removed> = load_json(&path);
    for a in picked.iter().filter(|a| results.iter().any(|r| r.ok && r.id == a.full_name)) {
        record.retain(|r| r.full_name != a.full_name);
        record.insert(0, Removed { full_name: a.full_name.clone(), family: a.family.clone(), display: a.display.clone(), location: a.location.clone(), at });
    }
    record.truncate(RECORD_CAP);
    save_json(&path, &record)?;
    Ok(reply(&results, missing))
}

fn restore(ids: Vec<String>) -> Result<Value, String> {
    let path = data_file(RECORD)?;
    let mut record: Vec<Removed> = load_json(&path);
    let (here, gone): (Vec<Removed>, Vec<Removed>) = record.iter().filter(|r| ids.contains(&r.full_name)).cloned().partition(|r| Path::new(&r.location).join("AppxManifest.xml").is_file());
    let failed: Vec<Value> = gone
        .iter()
        .map(|r| json!({ "id": r.full_name, "message": "Windows no longer has this app's files. Reinstall it from the Microsoft Store.", "store": rules::store_link(&r.family) }))
        .collect();
    let mut results = Vec::new();
    if !here.is_empty() {
        let roots = install_roots();
        let roots: Vec<&Path> = roots.iter().map(|p| p.as_path()).collect();
        let locations: Vec<&str> = here.iter().map(|r| r.location.as_str()).collect();
        for o in rules::outcomes(&powershell(&rules::restore_script(&locations, &roots)?)?)? {
            if let Some(r) = here.iter().find(|r| r.location == o.id) {
                results.push(Outcome { id: r.full_name.clone(), ..o });
            }
        }
    }
    record.retain(|r| !results.iter().any(|o| o.ok && o.id == r.full_name));
    save_json(&path, &record)?;
    Ok(reply(&results, failed))
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn apps_list() -> Result<Value, String> {
    blocking(list).await?.map(|v| json!(v))
}

#[tauri::command]
pub async fn apps_remove(full_names: Vec<String>) -> Result<Value, String> {
    blocking(move || remove(full_names)).await?
}

#[tauri::command]
pub async fn apps_removed() -> Result<Value, String> {
    blocking(|| data_file(RECORD).map(|p| json!(load_json::<Vec<Removed>>(&p)))).await?
}

#[tauri::command]
pub async fn apps_restore(full_names: Vec<String>) -> Result<Value, String> {
    blocking(move || restore(full_names)).await?
}

#[cfg(test)]
mod live {
    #[test]
    fn live_list_reads_this_pc() {
        let apps = super::list().expect("the read-only listing runs");
        println!("{} removable Store apps, {} tagged", apps.len(), apps.iter().filter(|a| a.tag.is_some()).count());
        assert!(apps.iter().all(|a| super::rules::valid_id(&a.full_name)));
    }
}
