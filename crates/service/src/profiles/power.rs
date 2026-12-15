//! Applies a profile's dial level as SYSTEM (Q82, no UAC per game): the power plan through the
//! Power API with the fixed GUIDs and rules of `supercharge_core::profiles` (R14: no process is
//! started), the GPU power limit through `gpu::set_gpu`, which clamps it to the card and reads back.

use std::ptr::null_mut;

use supercharge_core::profiles::{gpu_watts, level_of, set_plan, wants_ultimate, DialLevel, BALANCED, ULTIMATE, ULTIMATE_COPY};
use supercharge_core::protocol::{ErrorCode, Response};
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{LocalFree, ERROR_SUCCESS};
use windows_sys::Win32::System::Power::{PowerDuplicateScheme, PowerEnumerate, PowerGetActiveScheme, PowerReadFriendlyName, PowerSetActiveScheme, ACCESS_SCHEME};

/// What was in force before the first switch, put back on exit or Undo.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    pub plan: Option<String>,
    pub power_w: Option<u32>,
}

/// The seam the runtime drives; tests use a fake, so they never touch the real plan or GPU.
pub trait Power {
    /// The settings now, and the dial level they amount to (None: neither plan, or a hand-set limit).
    fn snapshot(&mut self) -> (Snapshot, Option<DialLevel>);
    fn apply(&mut self, level: DialLevel) -> Result<(), String>;
    fn restore(&mut self, s: &Snapshot) -> Result<(), String>;
}

pub fn guid(s: &str) -> Option<GUID> {
    let hex: String = s.chars().filter(|c| *c != '-').collect();
    (s.len() == 36 && hex.len() == 32).then_some(())?;
    u128::from_str_radix(&hex, 16).ok().map(GUID::from_u128)
}

pub fn guid_string(g: &GUID) -> String {
    let d = g.data4;
    format!("{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}", g.data1, g.data2, g.data3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7])
}

fn os(what: &str, code: u32) -> String {
    format!("{what}: {}", std::io::Error::from_raw_os_error(code as i32))
}

fn active_plan() -> Option<String> {
    let mut p: *mut GUID = null_mut();
    if unsafe { PowerGetActiveScheme(null_mut(), &mut p) } != ERROR_SUCCESS || p.is_null() {
        return None;
    }
    let s = guid_string(unsafe { &*p });
    unsafe { LocalFree(p.cast()) };
    Some(s)
}

fn friendly_name(g: &GUID) -> Option<String> {
    let mut buf = [0u16; 128];
    let mut size = size_of_val(&buf) as u32;
    let rc = unsafe { PowerReadFriendlyName(null_mut(), g, null_mut(), null_mut(), buf.as_mut_ptr().cast(), &mut size) };
    (rc == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&buf[..(size as usize / 2).min(buf.len())]).trim_end_matches('\0').to_string())
}

/// An "Ultimate Performance" plan already on the PC, as `level.rs` finds it in `powercfg /list`.
// ponytail: English name only, as in level.rs; another language falls through to our fixed copy.
fn ultimate_on_pc() -> Option<String> {
    (0..64u32)
        .map_while(|i| {
            let mut g = GUID::from_u128(0);
            let mut size = size_of::<GUID>() as u32;
            let rc = unsafe { PowerEnumerate(null_mut(), null_mut(), null_mut(), ACCESS_SCHEME, i, (&mut g as *mut GUID).cast(), &mut size) };
            (rc == ERROR_SUCCESS).then_some(g)
        })
        .find(|g| friendly_name(g).as_deref() == Some("Ultimate Performance"))
        .map(|g| guid_string(&g))
}

/// The powercfg-style steps of `set_plan`, done through the Power API.
fn run(args: &[&str]) -> Result<(), String> {
    match args {
        ["/setactive", g] => {
            let g2 = guid(g).ok_or("bad plan GUID")?;
            match unsafe { PowerSetActiveScheme(null_mut(), &g2) } {
                ERROR_SUCCESS => Ok(()),
                e => Err(os(&format!("power plan {g}"), e)),
            }
        }
        ["/duplicatescheme", from, to] => {
            let (from, mut to) = (guid(from).ok_or("bad plan GUID")?, guid(to).ok_or("bad plan GUID")?);
            let mut dest: *mut GUID = &mut to;
            match unsafe { PowerDuplicateScheme(null_mut(), &from, &mut dest) } {
                ERROR_SUCCESS => Ok(()),
                e => Err(os("copying the Ultimate plan", e)),
            }
        }
        _ => Err("unknown power step".into()),
    }
}

/// `(now, stock, max)` GPU watts, when exactly one NVIDIA GPU can be written.
fn gpu_limits() -> Option<(u32, u32, u32)> {
    let n = crate::gpu::writable()?;
    Some((n.power_limit_mw()? / 1000, n.power_default_mw()? / 1000, n.power_range_mw()?.1 / 1000))
}

fn set_power(watts: u32) -> Result<(), String> {
    match crate::gpu::set_gpu(Some(watts), None, None) {
        Response::Applied { .. } | Response::Error { code: ErrorCode::NoGpu, .. } => Ok(()),
        Response::Error { detail, .. } => Err(format!("the GPU limit did not change: {}", detail.unwrap_or_default())),
        other => Err(format!("unexpected GPU reply: {other:?}")),
    }
}

pub struct Windows;

impl Power for Windows {
    fn snapshot(&mut self) -> (Snapshot, Option<DialLevel>) {
        let plan = active_plan();
        let limits = gpu_limits();
        let ultimate = plan.as_deref().and_then(|p| match p {
            BALANCED => Some(false),
            ULTIMATE | ULTIMATE_COPY => Some(true),
            other => (ultimate_on_pc().as_deref() == Some(other)).then_some(true),
        });
        let (stock, max) = limits.map_or((0, 0), |(_, s, m)| (s, m));
        (Snapshot { plan, power_w: limits.map(|l| l.0) }, level_of(ultimate, limits.map(|l| l.0), stock, max))
    }

    fn apply(&mut self, level: DialLevel) -> Result<(), String> {
        let existing = ultimate_on_pc();
        set_plan(wants_ultimate(level), existing.as_deref(), &mut run).map_err(|e| format!("the power plan did not change: {e}"))?;
        if let Some((_, stock, max)) = gpu_limits() {
            set_power(gpu_watts(level, stock, max))?;
        }
        Ok(())
    }

    fn restore(&mut self, s: &Snapshot) -> Result<(), String> {
        if let Some(plan) = &s.plan {
            run(&["/setactive", plan])?;
        }
        s.power_w.map_or(Ok(()), set_power)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_guids_round_trip_and_junk_is_refused() {
        for g in [BALANCED, ULTIMATE, ULTIMATE_COPY, "3b8db7e0-d493-4c76-9884-4f965f550055"] {
            assert_eq!(guid(g).map(|g| guid_string(&g)).as_deref(), Some(g));
        }
        for bad in ["", "x", "381b4222f69441f09685ff5bb260df2e", "381b4222-f694-41f0-9685-ff5bb260df2g", "381b4222-f694-41f0-9685-ff5bb260df2e; calc"] {
            assert!(guid(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn only_set_plan_steps_run() {
        assert!(run(&["/delete", BALANCED]).is_err());
        assert!(run(&["/setactive", "not-a-guid"]).is_err());
    }

    #[test]
    fn reads_this_pcs_plan_without_changing_it() {
        let (s, level) = Windows.snapshot();
        assert!(s.plan.as_deref().is_some_and(|p| guid(p).is_some()), "{s:?}");
        println!("now {s:?}, amounts to {level:?}; Ultimate on this PC: {:?}", ultimate_on_pc());
    }
}
