//! `boot_explain` (goal 3): the boot total and its trend from `BootTimes`, and what cost the most
//! seconds from `BootDetail` (events 101-110), each app matched to its startup entry and each
//! service to its name, so the app can offer a one-click disable.

use serde_json::{json, Value};
use supercharge_core::diag::{BootDelay, BootDelayKind};
use supercharge_core::protocol::{Boot, Request, Response};

use super::{service, unexpected};
use crate::tools::procs::startup;

/// The newer half of the boots this much slower or faster than the older half is a trend.
const TREND: f64 = 0.10;

fn trend(boots: &[Boot]) -> Value {
    if boots.len() < 4 {
        return Value::Null;
    }
    let mean = |b: &[Boot]| b.iter().map(|b| b.ms as f64).sum::<f64>() / b.len() as f64;
    let (older, newer) = boots.split_at(boots.len() / 2);
    let change = mean(newer) / mean(older) - 1.0;
    json!(if change > TREND {
        "slower"
    } else if change < -TREND {
        "faster"
    } else {
        "same"
    })
}

fn exe_name(command: &str) -> Option<String> {
    Some(startup::exe_of(command)?.file_name()?.to_string_lossy().into_owned())
}

/// `startup`: (id, command) of the enabled startup entries. `display`: a service's display name.
pub fn explain(boots: &[Boot], delays: &[BootDelay], startup: &[(String, String)], display: &dyn Fn(&str) -> Option<String>) -> Value {
    let since = boots.first().map_or(0, |b| b.t.saturating_sub(3_600));
    // (kind, name, ms per boot): each boot logs one event per item it slowed.
    let mut groups: Vec<(BootDelayKind, &str, Vec<u32>)> = Vec::new();
    for d in delays.iter().filter(|d| d.t >= since) {
        match groups.iter_mut().find(|(k, n, _)| *k == d.kind && n.eq_ignore_ascii_case(&d.name)) {
            Some(g) => g.2.push(d.ms),
            None => groups.push((d.kind, &d.name, vec![d.ms])),
        }
    }
    groups.sort_by_key(|(_, _, ms)| std::cmp::Reverse(ms.iter().map(|&m| u64::from(m)).sum::<u64>()));
    let items: Vec<Value> = groups
        .iter()
        .map(|(kind, name, ms)| {
            let avg = ms.iter().map(|&m| u64::from(m)).sum::<u64>() / ms.len() as u64;
            let shown = match kind {
                BootDelayKind::App => name.strip_suffix(".exe").or_else(|| name.strip_suffix(".EXE")).unwrap_or(name).to_string(),
                BootDelayKind::Service => display(name).unwrap_or_else(|| name.to_string()),
                _ => name.to_string(),
            };
            let mut v = json!({"name": shown, "kind": kind, "ms": avg, "boots": ms.len()});
            let fix = match kind {
                BootDelayKind::App => startup.iter().find(|(_, cmd)| exe_name(cmd).is_some_and(|e| e.eq_ignore_ascii_case(name))).map(|(id, _)| json!({"kind": "startup", "id": id})),
                BootDelayKind::Service => Some(json!({"kind": "service", "id": name})),
                _ => None,
            };
            if let Some(fix) = fix {
                v["fix"] = fix;
            }
            v
        })
        .collect();
    json!({"boots": boots, "trend": trend(boots), "items": items})
}

fn service_display_name(name: &str) -> Option<String> {
    use windows_sys::Win32::System::Services::{CloseServiceHandle, GetServiceDisplayNameW, OpenSCManagerW, SC_MANAGER_CONNECT};
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return None;
        }
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        let ok = GetServiceDisplayNameW(scm, wide.as_ptr(), buf.as_mut_ptr(), &mut len) != 0;
        CloseServiceHandle(scm);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

pub fn boot_explain(_args: &Value) -> Result<Value, String> {
    let boots = match service(&Request::BootTimes)? {
        Response::BootTimes { boots } => boots,
        r => return Err(unexpected(r)),
    };
    let delays = match service(&Request::BootDetail)? {
        Response::BootDetail { items } => items,
        r => return Err(unexpected(r)),
    };
    let startup: Vec<(String, String)> = startup::list().into_iter().filter(|e| e.enabled).map(|e| (e.id, e.command)).collect();
    Ok(explain(&boots, &delays, &startup, &service_display_name))
}

#[cfg(test)]
#[path = "tests/boot.rs"]
mod tests;
