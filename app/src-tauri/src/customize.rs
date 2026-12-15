//! The Customize tab (plan 2026-11-16-v0.4-optimizerduck, Track C): live two-way Windows
//! settings from the compiled settings catalog. HKCU values are read and written here, with no
//! UAC; an HKLM setting runs `supercharge-cli setting-set` through one UAC prompt. Every change
//! is read back, so a value Windows refuses to keep (protected taskbar values on 24H2) comes
//! back as an error and the row keeps its old state.

use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;
use supercharge_cli::tools::settings as cli_setting;
use supercharge_tweaks::settings::{self as catalog, Kind, Setting};

const TIMEOUT_MS: u32 = 60_000;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, PartialEq)]
enum Route {
    /// The app writes the registry itself.
    Direct,
    /// The elevated CLI's flags.
    Elevated(Vec<String>),
}

fn route(s: &Setting, state: &str) -> Route {
    if s.needs_admin() {
        Route::Elevated(["setting-set", "--id", &s.id, "--state", state].map(String::from).to_vec())
    } else {
        Route::Direct
    }
}

fn row(s: &Setting) -> Value {
    let (state, error) = match catalog::read_state(s) {
        Ok(state) => (state, None),
        Err(e) => (None, Some(e)),
    };
    json!({
        "id": s.id, "label": s.label, "hint": s.hint, "group": s.group,
        "kind": if s.kind == Kind::Toggle { "toggle" } else { "select" },
        "options": s.options.iter().map(|o| json!({ "id": o.id, "label": o.label })).collect::<Vec<_>>(),
        "state": state, "error": error, "needsAdmin": s.needs_admin(), "restartExplorer": s.restart_explorer,
    })
}

fn list() -> Value {
    json!({ "groups": catalog::GROUPS, "settings": catalog::load().iter().map(row).collect::<Vec<_>>() })
}

fn failed(message: impl Into<String>) -> Value {
    json!({ "ok": false, "message": message.into() })
}

/// Reads the setting back: Windows may accept a write and keep the old value.
fn confirm(s: &Setting, state: &str) -> Result<(), String> {
    match catalog::read_state(s)? {
        Some(now) if now == state => Ok(()),
        _ => Err(format!("Windows did not keep the change to {}. It may protect this value; the old setting stays.", s.label)),
    }
}

/// The CLI's own parser checks first, so a refused change never shows a UAC prompt.
fn elevated(args: Vec<String>) -> Result<(), String> {
    cli_setting::parse(&args[1..])?;
    let reply = crate::apply::run_cli_elevated(args, TIMEOUT_MS)?;
    match reply["ok"].as_bool() {
        Some(true) => Ok(()),
        _ => Err(reply["message"].as_str().unwrap_or("Windows refused the change.").to_string()),
    }
}

fn set(id: &str, state: &str) -> Value {
    let Some(s) = catalog::find(id) else { return failed(format!("{id:?} is not a setting")) };
    let done = match route(s, state) {
        Route::Direct => catalog::apply(s, state),
        Route::Elevated(args) => elevated(args),
    };
    match done.and_then(|()| confirm(s, state)) {
        Ok(()) => json!({ "ok": true, "state": state }),
        Err(e) => failed(e),
    }
}

/// Whether `tasklist` output lists a running `explorer.exe`.
fn shell_running(tasklist: &str) -> bool {
    tasklist.lines().any(|l| l.trim_start().to_ascii_lowercase().starts_with("explorer.exe"))
}

fn tasklist() -> String {
    Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq explorer.exe", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// Ends Explorer and lets Windows start the shell again; starts it by hand if it does not return.
fn restart_explorer() -> Value {
    let killed = Command::new("taskkill").args(["/F", "/IM", "explorer.exe"]).creation_flags(CREATE_NO_WINDOW).output();
    if !killed.is_ok_and(|o| o.status.success()) {
        return failed("Could not close Explorer.");
    }
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(250));
        if shell_running(&tasklist()) {
            return json!({ "ok": true });
        }
    }
    match Command::new("explorer.exe").spawn() {
        Ok(_) => json!({ "ok": true }),
        Err(e) => failed(format!("Explorer did not come back: {e}")),
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn settings_list() -> Result<Value, String> {
    blocking(list).await
}

#[tauri::command]
pub async fn setting_set(id: String, state: String) -> Result<Value, String> {
    blocking(move || set(&id, &state)).await
}

#[tauri::command]
pub async fn explorer_restart() -> Result<Value, String> {
    blocking(restart_explorer).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use supercharge_tweaks::reg::{self, Data};

    fn test_setting(sub: &str, hive: &str) -> Setting {
        let body = json!([{
            "id": "t", "label": "Test", "hint": "h", "group": "Desktop", "kind": "toggle", "default": "off",
            "writes": [{ "key": format!(r"{hive}\Software\SuperchargerTest\{sub}"), "value": "Flag", "type": "dword", "states": { "on": 1, "off": 0 } }]
        }]);
        catalog::parse(&body.to_string()).unwrap().remove(0)
    }

    #[test]
    fn s18_hkcu_settings_are_written_by_the_app_and_hklm_ones_go_through_setting_set() {
        let user = test_setting("appcustomize", "HKCU");
        assert_eq!(route(&user, "on"), Route::Direct);
        let machine = test_setting("appcustomize", "HKLM");
        assert_eq!(route(&machine, "on"), Route::Elevated(["setting-set", "--id", "t", "--state", "on"].map(String::from).to_vec()));
        let real = catalog::find("developer-mode").unwrap();
        assert!(matches!(route(real, "off"), Route::Elevated(a) if a[0] == "setting-set"));
        assert_eq!(route(catalog::find("clipboard-history").unwrap(), "on"), Route::Direct);
    }

    #[test]
    fn s18_a_direct_write_lands_in_hkcu_and_reads_back_without_uac() {
        let s = test_setting("appcustomize2", "HKCU");
        reg::delete_test_key("appcustomize2").unwrap();
        assert_eq!(route(&s, "on"), Route::Direct);
        catalog::apply(&s, "on").unwrap();
        assert!(confirm(&s, "on").is_ok());
        assert_eq!(reg::read(&s.writes[0].key, "Flag").unwrap(), Data::Dword(1));
        reg::delete_test_key("appcustomize2").unwrap();
    }

    #[test]
    fn a_value_windows_does_not_keep_is_an_error_not_success() {
        let s = test_setting("appcustomize3", "HKCU");
        reg::delete_test_key("appcustomize3").unwrap();
        reg::write(&s.writes[0].key, "Flag", &Data::Dword(0)).unwrap();
        let err = confirm(&s, "on").unwrap_err();
        assert!(err.contains("did not keep") && err.contains("Test"), "{err}");
        reg::delete_test_key("appcustomize3").unwrap();
    }

    #[test]
    fn the_list_carries_each_row_with_state_options_and_flags() {
        let v = list();
        assert_eq!(v["groups"].as_array().unwrap().len(), catalog::GROUPS.len());
        let rows = v["settings"].as_array().unwrap();
        assert_eq!(rows.len(), catalog::load().len());
        let combine = rows.iter().find(|r| r["id"] == "taskbar-combine").unwrap();
        assert_eq!((combine["kind"].as_str(), combine["options"].as_array().map(Vec::len)), (Some("select"), Some(3)));
        assert_eq!((combine["needsAdmin"].as_bool(), combine["restartExplorer"].as_bool()), (Some(false), Some(true)));
        assert!(rows.iter().find(|r| r["id"] == "developer-mode").unwrap()["needsAdmin"].as_bool().unwrap());
        assert!(rows.iter().all(|r| r["state"].is_string() || r["state"].is_null()));
    }

    #[test]
    fn an_unknown_id_is_refused_before_anything_runs() {
        let v = set("no-such-setting", "on");
        assert_eq!(v["ok"], false);
    }

    #[test]
    fn the_shell_counts_as_back_when_tasklist_lists_explorer() {
        assert!(shell_running("explorer.exe                  5560 Console   1   92,000 K\r\n"));
        assert!(!shell_running("INFO: No tasks are running which match the specified criteria.\r\n"));
        assert!(!shell_running(""));
    }
}
