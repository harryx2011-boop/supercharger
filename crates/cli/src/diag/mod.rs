//! Diagnose reads shared by the app's commands and the agent handlers (plan 2026-11-09-v0.3,
//! goals 2-5): the stutter files the service wrote, and the service's heat, leaks and boot
//! detail. Each public read has the agent handler shape `fn(&Value) -> Result<Value, String>`.

mod boot;

use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use serde_json::{json, Value};
use supercharge_core::diag::{advice, Chip, HeatState, Leak, StutterFile, StutterKind};
use supercharge_core::protocol::{Request, Response};
use supercharge_tweaks::program_data;

pub use boot::boot_explain;

/// `%ProgramData%\Supercharger\stutters`: the service writes it, Users may only read (R22).
pub fn stutters_dir() -> Result<PathBuf, String> {
    Ok(program_data()?.join("Supercharger").join("stutters"))
}

/// "HH:MM" in local time (daylight saving included), for reasons such as "since 14:00".
pub fn local_hhmm(t: u64) -> String {
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let ft = (t + 11_644_473_600) * 10_000_000;
    let ft = FILETIME { dwLowDateTime: ft as u32, dwHighDateTime: (ft >> 32) as u32 };
    let (mut utc, mut local): (SYSTEMTIME, SYSTEMTIME) = unsafe { std::mem::zeroed() };
    let ok = unsafe { FileTimeToSystemTime(&ft, &mut utc) != 0 && SystemTimeToTzSpecificLocalTime(null_mut(), &utc, &mut local) != 0 };
    if ok { format!("{:02}:{:02}", local.wHour, local.wMinute) } else { format!("{:02}:{:02}", t / 3_600 % 24, t / 60 % 60) }
}

/// A service reply, or why there is none in plain words.
fn service(request: &Request) -> Result<Response, String> {
    match crate::call(crate::Server::Service, request)? {
        Response::Error { detail: Some(d), .. } => Err(d),
        Response::Error { detail: None, .. } => Err("the Supercharger service is older than this app; reinstall to see this".into()),
        r => Ok(r),
    }
}

fn unexpected(r: Response) -> String {
    format!("unexpected reply from the service: {r:?}")
}

/// Every readable `<unix ms>.json`; a missing folder means no stutters yet.
pub fn read_all(dir: &Path) -> Vec<StutterFile> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    rd.filter_map(|e| {
        let id = id_of(e.ok()?.file_name().to_str()?)?;
        read_one(dir, id).ok()
    })
    .collect()
}

fn id_of(name: &str) -> Option<u64> {
    name.strip_suffix(".json").filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))?.parse().ok()
}

pub fn read_one(dir: &Path, id: u64) -> Result<StutterFile, String> {
    let bytes = std::fs::read(dir.join(format!("{id}.json"))).map_err(|e| format!("no stutter {id}: {e}"))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("stutter {id} is unreadable: {e}"))
}

/// `{id}` as a number or a string of digits: it only ever names a file, never a path.
pub fn stutter_id(args: &Value) -> Result<u64, String> {
    match &args["id"] {
        Value::Number(n) => n.as_u64(),
        Value::String(s) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => s.parse().ok(),
        _ => None,
    }
    .ok_or_else(|| "stutter_get needs {id}, the number stutters_list gave".into())
}

fn summary(f: &StutterFile) -> String {
    let what = match f.kind {
        StutterKind::Hang => "stopped responding",
        StutterKind::Frame => "stuttered",
        StutterKind::Input => "lagged",
    };
    format!("{} {what}", f.app)
}

pub fn list_json(mut files: Vec<StutterFile>) -> Value {
    files.sort_by_key(|f| std::cmp::Reverse(f.id));
    Value::Array(
        files
            .iter()
            .map(|f| {
                let mut v = json!({"id": f.id, "t": f.t, "kind": f.kind, "app": f.app, "summary": summary(f)});
                if let Some(top) = f.suspects.first() {
                    v["topSuspect"] = json!(top.name);
                }
                v
            })
            .collect(),
    )
}

pub fn stutters_list(_args: &Value) -> Result<Value, String> {
    Ok(list_json(read_all(&stutters_dir()?)))
}

pub fn stutter_get(args: &Value) -> Result<Value, String> {
    let file = read_one(&stutters_dir()?, stutter_id(args)?)?;
    serde_json::to_value(file).map_err(|e| e.to_string())
}

/// Sets `key` only when `v` is known, so an unknown reading is absent rather than null.
fn put<T: serde::Serialize>(obj: &mut Value, key: &str, v: Option<T>) {
    if let Some(v) = v {
        obj[key] = json!(v);
    }
}

pub fn heat_json(h: &HeatState) -> Value {
    let mut cpu = json!({"slowS": h.cpu_slow_s});
    put(&mut cpu, "pctOfMax", h.cpu_pct_of_max);
    put(&mut cpu, "tempC", h.cpu_temp_c);
    let mut gpu = json!({"reasons": h.gpu_reasons, "slowS": h.gpu_slow_s});
    put(&mut gpu, "tempC", h.gpu_temp_c);
    let mut v = json!({"cpu": cpu, "gpu": gpu});
    let chip = if h.gpu_slow_s >= h.cpu_slow_s { Chip::Gpu } else { Chip::Cpu };
    put(&mut v, "cause", h.cause);
    put(&mut v, "advice", h.cause.map(|c| advice(c, chip)));
    v
}

pub fn heat_status(_args: &Value) -> Result<Value, String> {
    match service(&Request::HeatStatus)? {
        Response::Heat { heat } => Ok(heat_json(&heat)),
        r => Err(unexpected(r)),
    }
}

pub fn leaks_json(items: &[Leak]) -> Value {
    Value::Array(
        items
            .iter()
            .map(|l| json!({"pid": l.pid, "name": l.name, "privateBytes": l.private_bytes, "growthBytes": l.growth_bytes, "sinceT": l.since_t, "mbPerH": l.mb_per_h}))
            .collect(),
    )
}

pub fn leaks_list(_args: &Value) -> Result<Value, String> {
    match service(&Request::Leaks)? {
        Response::Leaks { items } => Ok(leaks_json(&items)),
        r => Err(unexpected(r)),
    }
}

#[cfg(test)]
#[path = "tests/reads.rs"]
mod tests;
