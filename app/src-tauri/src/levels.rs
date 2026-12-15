//! Agent levels, approvals and agent MCP setup (plan 2026-11-09-v0.3, goal 10). Levels and
//! approvals live in the service; a level raise and an Expert allow run the elevated CLI through
//! UAC (threat model R12). `setup` polls the pending approvals and emits `approval-request`.

mod agents;

use std::collections::HashSet;
use std::path::PathBuf;

use serde::Serialize;
use serde_json::{json, Value};
use supercharge_cli::{call, Server};
use supercharge_core::protocol::{ErrorCode, Request, Response};
use supercharge_core::tools::{self, Approval, Area, AreaLevel, Level};
use tauri::Emitter;

use crate::apply::run_cli_elevated;
use agents::{Client, CLIENTS};

const AREAS: [Area; 8] = [Area::Memory, Area::Storage, Area::Cpu, Area::Gpu, Area::Tweaks, Area::Services, Area::Diagnose, Area::Queue];
const CLI_TIMEOUT_MS: u32 = 30_000;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

/// A snake_case enum as the pipe spells it (`cpu`, `tune`).
pub fn enum_name<T: Serialize>(v: T) -> String {
    serde_json::to_value(v).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

fn ok_message(ok: bool, message: Option<String>) -> Value {
    let mut v = json!({ "ok": ok });
    if let Some(m) = message {
        v["message"] = json!(m);
    }
    v
}

/// The elevated CLI's `{ok, message?}`; "cancelled" when the UAC prompt is declined.
fn elevated(args: Vec<String>) -> Value {
    match run_cli_elevated(args, CLI_TIMEOUT_MS) {
        Ok(v) => ok_message(v["ok"] == true, v["message"].as_str().map(String::from)),
        Err(e) => ok_message(false, Some(e)),
    }
}

pub fn approval_json(a: &Approval) -> Value {
    let description = tools::find(&a.tool).map_or("", |t| t.description);
    let target = serde_json::from_str(&a.args_json).ok().and_then(|v: Value| crate::ai::agent::target(&v));
    json!({ "id": a.id, "tool": a.tool, "description": description, "argsJson": a.args_json, "agent": a.agent, "expert": a.expert, "expiresT": a.expires_t, "target": target })
}

#[tauri::command]
pub async fn levels_get() -> Result<Value, String> {
    blocking(|| match call(Server::Service, &Request::LevelsGet) {
        Ok(Response::Levels { levels }) => json!({ "levels": levels, "service": true }),
        _ => json!({ "levels": AREAS.map(|area| AreaLevel { area, level: Level::Watch }), "service": false }),
    })
    .await
}

#[tauri::command]
pub async fn levels_set(area: Area, level: Level) -> Result<Value, String> {
    let args = vec!["levels-set".into(), "--area".into(), enum_name(area), "--level".into(), enum_name(level)];
    blocking(move || elevated(args)).await
}

#[tauri::command]
pub async fn approvals_pending() -> Result<Vec<Value>, String> {
    blocking(|| match call(Server::Service, &Request::ApprovalsPending)? {
        Response::Approvals { items } => Ok(items.iter().map(approval_json).collect()),
        _ => Ok(vec![]),
    })
    .await?
}

#[tauri::command]
pub async fn approval_answer(id: String, allow: bool) -> Result<Value, String> {
    blocking(move || match call(Server::Service, &Request::ApprovalAnswer { id: id.clone(), allow }) {
        Ok(Response::Answered) => ok_message(true, None),
        Ok(Response::Error { code: ErrorCode::NeedsElevation, .. }) => elevated(vec!["approve".into(), "--id".into(), id, if allow { "--allow" } else { "--deny" }.into()]),
        Ok(Response::Error { detail, .. }) => ok_message(false, Some(detail.unwrap_or_else(|| "the service refused the answer; it may be older than this app".into()))),
        Ok(other) => ok_message(false, Some(format!("unexpected reply: {other:?}"))),
        Err(e) => ok_message(false, Some(e)),
    })
    .await
}

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default()
}

/// The installed `bin\supercharge-mcp.exe` beside the app exe; in dev, the release build.
fn mcp_exe() -> PathBuf {
    let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_default();
    [dir.join("bin").join("supercharge-mcp.exe"), dir.join("supercharge-mcp.exe"), dir.join(r"..\release\supercharge-mcp.exe")]
        .into_iter()
        .find(|p| p.exists())
        .unwrap_or_else(|| dir.join("bin").join("supercharge-mcp.exe"))
}

fn status_of(client: Client, home: &std::path::Path) -> Value {
    let (config, folder) = client.paths(home);
    let found = config.exists() || folder.exists();
    let configured = std::fs::read_to_string(&config).is_ok_and(|t| agents::configured(client, &t));
    let mut v = json!({ "client": client.id(), "found": found, "configured": configured, "configPath": config.display().to_string() });
    if !found {
        v["message"] = json!(format!("{} is not installed on this PC", client.label()));
    }
    v
}

#[tauri::command]
pub async fn agents_setup_status() -> Result<Vec<Value>, String> {
    blocking(|| CLIENTS.iter().map(|&c| status_of(c, &home())).collect()).await
}

#[tauri::command]
pub async fn agents_setup_write(client: String) -> Result<Value, String> {
    let c = Client::parse(&client).ok_or_else(|| format!("unknown agent {client}"))?;
    blocking(move || {
        let (path, _) = c.paths(&home());
        let exe = mcp_exe();
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let (mut v, backup) = match agents::write(c, &path, &exe.display().to_string(), t) {
            Ok(w) => {
                let logged = agents::log_to(&agents::log_path(), c.id(), &path, w.backup.as_deref(), t);
                (ok_message(true, logged.err().map(|e| format!("{} is set up, but the Safety page log was not written: {e}", c.label()))), w.backup)
            }
            Err(e) => (ok_message(false, Some(e)), None),
        };
        v["configPath"] = json!(path.display().to_string());
        v["backupPath"] = json!(backup.map(|b| b.display().to_string()));
        if !exe.exists() && v["ok"] == true && v["message"].is_null() {
            v["message"] = json!(format!("{} was set up, but {} is missing; reinstall Supercharger", c.label(), exe.display()));
        }
        v
    })
    .await
}

fn fresh<'a>(seen: &HashSet<String>, items: &'a [Approval]) -> Vec<&'a Approval> {
    items.iter().filter(|a| !seen.contains(&a.id)).collect()
}

/// Polls `ApprovalsPending` every 2 s and emits `approval-request` once per new id. A new request
/// brings the window up from the tray, so it is read before it expires.
pub fn setup(app: &tauri::AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut seen: HashSet<String> = HashSet::new();
        loop {
            if let Ok(Response::Approvals { items }) = call(Server::Service, &Request::ApprovalsPending) {
                let new = fresh(&seen, &items);
                if !new.is_empty() {
                    crate::notify::show(&app);
                }
                for a in new {
                    let _ = app.emit("approval-request", approval_json(a));
                }
                seen = items.into_iter().map(|a| a.id).collect();
            }
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    });
}

#[cfg(test)]
#[path = "levels/tests.rs"]
mod tests;
