//! The Services section of the Task Manager tab (plan 2026-11-09-v0.3, goal 13, Q20). The list
//! is read here, unelevated; every change runs `supercharge-cli service-set` or `service-undo`
//! through one UAC prompt, which writes the undo record before it changes anything.

use serde::Deserialize;
use serde_json::{json, Value};
use supercharge_cli::tools::services::scm::{self, Row};
use supercharge_cli::tools::services::{batch, catalog};

/// A batch of stops can take a while; past this the CLI is treated as hung.
const TIMEOUT_MS: u32 = 120_000;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StartChange {
    pub name: String,
    pub start_type: String,
}

fn row_json(r: &Row) -> Value {
    let mut v = json!({ "name": r.name, "display": r.display, "state": r.state.name(), "startType": r.start.map(|s| s.name()), "critical": catalog::is_critical(&r.name) });
    if let Some(e) = catalog::find(&r.name) {
        v["tag"] = json!(e.tag);
        v["why"] = e.why.clone().into();
        v["source"] = e.source.clone().into();
    }
    v
}

/// Checked with the CLI's own parser, so a refused change never shows a UAC prompt.
fn checked(args: Vec<String>) -> Result<Vec<String>, String> {
    batch::parse(&args[1..])?;
    Ok(args)
}

fn set_args(name: &str, start_type: Option<&str>, state: Option<&str>) -> Result<Vec<String>, String> {
    let mut a = vec!["service-set".to_string()];
    if let Some(t) = start_type {
        a.extend(["--set".into(), format!("{name}={t}")]);
    }
    if let Some(s) = state {
        a.extend(["--state".into(), format!("{name}={s}")]);
    }
    checked(a)
}

fn apply_args(changes: &[StartChange]) -> Result<Vec<String>, String> {
    let joined = changes.iter().map(|c| format!("{}={}", c.name, c.start_type)).collect::<Vec<_>>().join(",");
    checked(vec!["service-set".into(), "--set".into(), joined])
}

fn list() -> Result<Vec<Value>, String> {
    let mut rows = scm::list()?;
    rows.sort_by_key(|r| r.display.to_lowercase());
    Ok(rows.iter().map(row_json).collect())
}

/// The curated bloat entries installed on this PC, with their start type now.
fn bloat() -> Result<Vec<Value>, String> {
    let rows = scm::list()?;
    Ok(catalog::load()
        .iter()
        .filter(|e| e.bloat)
        .filter_map(|e| {
            let r = rows.iter().find(|r| r.name.eq_ignore_ascii_case(&e.name))?;
            let start = r.start.map(|s| s.name());
            Some(json!({ "name": r.name, "display": r.display, "startType": start, "recommended": e.recommended.map(|s| s.name()), "tag": e.tag, "why": e.why, "source": e.source }))
        })
        .collect())
}

/// The CLI's `{ok, message?, batchId?, ...}`, or a failure the UI can show ("cancelled" when UAC is declined).
fn elevated(args: Result<Vec<String>, String>) -> Value {
    args.and_then(|a| crate::apply::run_cli_elevated(a, TIMEOUT_MS)).unwrap_or_else(|e| json!({ "ok": false, "message": e }))
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn services_list() -> Result<Value, String> {
    blocking(list).await?.map(Value::from)
}

#[tauri::command]
pub async fn service_set(name: String, start_type: Option<String>, state: Option<String>) -> Result<Value, String> {
    blocking(move || elevated(set_args(&name, start_type.as_deref(), state.as_deref()))).await
}

#[tauri::command]
pub async fn services_bloat() -> Result<Value, String> {
    blocking(bloat).await?.map(Value::from)
}

#[tauri::command]
pub async fn services_apply(changes: Vec<StartChange>) -> Result<Value, String> {
    blocking(move || elevated(apply_args(&changes))).await
}

/// `{batchId}` -> `{ok, message?}`; also called by the Safety page (CARE).
pub fn service_undo_json(args: &Value) -> Result<Value, String> {
    let id = args["batchId"].as_str().ok_or("batchId is required")?;
    if !supercharge_tweaks::undo::valid_id(id) {
        return Ok(json!({ "ok": false, "message": format!("{id:?} is not a batch id") }));
    }
    Ok(elevated(Ok(vec!["service-undo".into(), "--batch".into(), id.into()])))
}

#[tauri::command]
pub async fn service_undo(batch_id: String) -> Result<Value, String> {
    let args = json!({ "batchId": batch_id });
    tauri::async_runtime::spawn_blocking(move || service_undo_json(&args)).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use supercharge_cli::tools::services::scm::{RunState, StartType};

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn u6_rows_carry_the_catalog_tag_reason_and_source() {
        let row = |name: &str| Row { name: name.into(), display: format!("{name} display"), state: RunState::Running, start: Some(StartType::Delayed) };
        let v = row_json(&row("SysMain"));
        assert_eq!((v["state"].as_str(), v["startType"].as_str(), v["tag"].as_str(), v["critical"].as_bool()), (Some("running"), Some("delayed"), Some("caution"), Some(false)));
        assert!(v["why"].as_str().is_some_and(|w| !w.is_empty()) && v["source"].as_str().is_some_and(|s| s.starts_with("https://")));
        let rpc = row_json(&row("RpcSs"));
        assert_eq!((rpc["tag"].as_str(), rpc["critical"].as_bool()), (Some("leave_on"), Some(true)));
        let other = row_json(&row("SomeVendorUpdater"));
        assert!(other.get("tag").is_none() && other.get("why").is_none(), "untagged services carry no tag");
    }

    #[test]
    fn p5_changes_become_fixed_cli_flags_and_critical_ones_never_reach_uac() {
        assert_eq!(set_args("SysMain", Some("manual"), Some("stopped")).unwrap(), s(&["service-set", "--set", "SysMain=manual", "--state", "SysMain=stopped"]));
        assert_eq!(set_args("Spooler", None, Some("running")).unwrap(), s(&["service-set", "--state", "Spooler=running"]));
        let batch = [StartChange { name: "DiagTrack".into(), start_type: "disabled".into() }, StartChange { name: "MapsBroker".into(), start_type: "manual".into() }];
        assert_eq!(apply_args(&batch).unwrap(), s(&["service-set", "--set", "DiagTrack=disabled,MapsBroker=manual"]));
        assert!(set_args("RpcSs", Some("disabled"), None).unwrap_err().contains("never changes it"));
        assert!(set_args("SysMain", None, None).is_err(), "nothing to do");
        assert!(set_args("a,b", Some("manual"), None).is_err());
        assert!(apply_args(&[]).is_err());
        assert!(service_undo_json(&json!({ "batchId": "../b1" })).unwrap()["message"].as_str().unwrap().contains("not a batch id"));
        assert!(service_undo_json(&json!({})).is_err());
    }

    /// Live, read-only: `cargo test -p supercharge-app services_list_reads -- --nocapture`.
    #[test]
    fn services_list_reads_this_pc() {
        let rows = list().expect("service list");
        let tagged = rows.iter().filter(|r| r.get("tag").is_some()).count();
        println!("{} services, {tagged} tagged; samples:", rows.len());
        for r in rows.iter().filter(|r| r.get("tag").is_some()).take(3) {
            println!("  {r}");
        }
        assert!(rows.len() > 50 && tagged > 30, "{} rows, {tagged} tagged", rows.len());
    }
}
