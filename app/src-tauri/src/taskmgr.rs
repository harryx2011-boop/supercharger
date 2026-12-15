//! Task Manager tab (plan 2026-11-07-lively Q76-Q81, contract "Task Manager"). Reads run here,
//! unelevated; a change that comes back `needsAdmin` is retried with `elevated: true`, which runs
//! `supercharge-cli proc` / `startup-toggle` through UAC. Network per process and boot times come
//! from the service (`NetByProcess`, `BootTimes`); without it those columns are null.

mod gpu;
pub(crate) mod list;
pub(crate) mod tasks;

use std::collections::HashMap;
use std::sync::Mutex;

use serde_json::Value;
use supercharge_cli::tools::procs::action::{self, Action, Outcome};
use supercharge_cli::tools::procs::startup;
use supercharge_cli::{call, Server};
use supercharge_core::protocol::{Boot, Request, Response};

/// A UAC-elevated action takes a second or two; past this the CLI is treated as hung.
const CLI_TIMEOUT_MS: u32 = 60_000;

/// Kept between calls: sysinfo needs the previous sample for CPU and disk rates, PDH for GPU.
static LISTER: Mutex<Option<list::Lister>> = Mutex::new(None);

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

/// pid -> (rx, tx) bytes/s, or `None` when the service is missing or too old to answer.
fn net() -> Option<HashMap<u32, (u64, u64)>> {
    match call(Server::Service, &Request::NetByProcess) {
        Ok(Response::NetByProcess { rows }) => Some(rows.into_iter().map(|r| (r.pid, (r.rx_bps, r.tx_bps))).collect()),
        _ => None,
    }
}

#[tauri::command]
pub async fn procs_list() -> Result<Vec<list::Group>, String> {
    blocking(|| {
        let net = net();
        let mut lister = LISTER.lock().unwrap_or_else(|p| p.into_inner());
        lister.get_or_insert_with(list::Lister::new).list(net.as_ref())
    })
    .await
}

/// The elevated CLI's `{ok, message?, needsAdmin?}`, or a failure the UI can show ("cancelled" when UAC is declined).
fn elevated(args: Vec<String>) -> Value {
    crate::apply::run_cli_elevated(args, CLI_TIMEOUT_MS).unwrap_or_else(|e| Outcome::failed(e).to_json())
}

#[tauri::command]
pub async fn proc_action(pid: u32, action: String, priority: Option<String>, affinity: Option<u64>, elevated: Option<bool>, exe: Option<String>) -> Result<Value, String> {
    let act = match Action::parse(&action, priority.as_deref(), affinity) {
        Ok(a) => a,
        Err(e) => return Ok(Outcome::failed(e).to_json()),
    };
    blocking(move || match act.cli_args(pid) {
        _ if !action::same_program(action::image(pid).as_deref(), exe.as_deref().unwrap_or("")) => {
            Outcome::failed("that process has ended or is now a different program; refresh the list").to_json()
        }
        // The elevated CLI checks the same program again after the UAC wait (a pid can be reused meanwhile).
        Some(mut args) if elevated == Some(true) => {
            args.extend(exe.filter(|e| !e.is_empty()).into_iter().flat_map(|e| ["--exe".to_string(), e]));
            self::elevated(args)
        }
        _ => action::apply(pid, act).to_json(),
    })
    .await
}

#[tauri::command]
pub async fn startup_list() -> Result<Vec<Value>, String> {
    blocking(|| startup::list().iter().map(startup::Entry::to_json).collect()).await
}

#[tauri::command]
pub async fn startup_toggle(id: String, enabled: bool, elevated: Option<bool>) -> Result<Value, String> {
    if !startup::valid_id(&id) {
        return Ok(Outcome::failed("not a startup id").to_json());
    }
    blocking(move || {
        let tried = startup::toggle(&id, enabled, false);
        if tried.needs_admin && elevated == Some(true) {
            return self::elevated(vec!["startup-toggle".into(), "--id".into(), id, "--enabled".into(), enabled.to_string()]);
        }
        tried.to_json()
    })
    .await
}

#[tauri::command]
pub async fn boot_times() -> Result<Vec<Boot>, String> {
    blocking(|| match call(Server::Service, &Request::BootTimes) {
        Ok(Response::BootTimes { boots }) => Ok(boots),
        Ok(Response::Error { detail: Some(d), .. }) => Err(d),
        Ok(_) => Err("the service is older than this app; reinstall to see boot times".into()),
        Err(e) => Err(e),
    })
    .await?
}
