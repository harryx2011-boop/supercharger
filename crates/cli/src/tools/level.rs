//! `apply-level --level quiet|balanced|max|surge --out <file>` (plan Q82): one UAC sets the power
//! plan and the GPU power limit together. Quiet = Balanced plan + 80 % of stock; Balanced =
//! Balanced plan + stock; Max = Ultimate Performance + stock; Surge = Ultimate + the card's max
//! limit + a memory Optimize. powercfg only ever gets the fixed GUIDs below (R14).

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};
use supercharge_core::protocol::{Request, Response};

use super::gpu_tools::{finish, nvml, open_out, set_gpu};
use crate::args::flag;
use crate::{call, Server};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Quiet,
    Balanced,
    Max,
    Surge,
}

pub const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
/// Windows' hidden Ultimate Performance scheme.
pub const ULTIMATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
/// Our fixed copy of Ultimate, for editions that only offer it through `-duplicatescheme`.
pub const ULTIMATE_COPY: &str = "5c0e3a7d-2b9f-4e61-a8d4-7f3c1e9b5a20";

pub fn parse_level(s: &str) -> Option<Level> {
    [Level::Quiet, Level::Balanced, Level::Max, Level::Surge].into_iter().find(|l| name(*l) == s)
}

pub fn name(level: Level) -> &'static str {
    match level {
        Level::Quiet => "quiet",
        Level::Balanced => "balanced",
        Level::Max => "max",
        Level::Surge => "surge",
    }
}

/// True for the Ultimate Performance plan, false for Balanced.
pub fn wants_ultimate(level: Level) -> bool {
    matches!(level, Level::Max | Level::Surge)
}

/// The GPU power limit the level asks for; the service still clamps it (F5).
pub fn gpu_watts(level: Level, stock_w: u32, max_w: u32) -> u32 {
    match level {
        Level::Quiet => stock_w * 80 / 100,
        Level::Balanced | Level::Max => stock_w,
        Level::Surge => max_w,
    }
}

/// Makes the level's plan active through `powercfg` (given as `run`), returning the GUID in force.
/// Ultimate is hidden on some editions (Win 11 Home): then an Ultimate copy already on the PC
/// (`existing`, from `powercfg /list`) is used, else our fixed copy, made with `-duplicatescheme`
/// the first time.
pub fn set_plan(ultimate: bool, existing: Option<&str>, run: &mut impl FnMut(&[&str]) -> Result<(), String>) -> Result<String, String> {
    if !ultimate {
        return run(&["/setactive", BALANCED]).map(|_| BALANCED.into());
    }
    for guid in [Some(ULTIMATE), existing, Some(ULTIMATE_COPY)].into_iter().flatten() {
        if run(&["/setactive", guid]).is_ok() {
            return Ok(guid.into());
        }
    }
    run(&["/duplicatescheme", ULTIMATE, ULTIMATE_COPY])?;
    run(&["/setactive", ULTIMATE_COPY]).map(|_| ULTIMATE_COPY.into())
}

fn is_guid(s: &str) -> bool {
    s.len() == 36 && s.char_indices().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == '-' } else { c.is_ascii_hexdigit() })
}

/// The GUID of a scheme named "Ultimate Performance" in `powercfg /list` output.
// ponytail: English name only; another language falls through to our fixed copy.
pub fn ultimate_in_list(stdout: &str) -> Option<String> {
    stdout.lines().filter_map(|l| parse_active(l.trim_end().trim_end_matches('*'))).find(|(_, n)| n == "Ultimate Performance").map(|(g, _)| g)
}

/// `Power Scheme GUID: <guid>  (<name>)` from `powercfg /getactivescheme`.
pub fn parse_active(stdout: &str) -> Option<(String, String)> {
    let (_, rest) = stdout.split_once(':')?;
    let (guid, name) = rest.trim().split_once(' ')?;
    let name = name.trim().strip_prefix('(')?.strip_suffix(')')?;
    is_guid(guid).then(|| (guid.to_string(), name.to_string()))
}

pub fn plan_name(guid: &str) -> &'static str {
    if guid == BALANCED { "Balanced" } else { "Ultimate Performance" }
}

/// System32 from the OS, not from an environment variable the caller could set.
fn powercfg_exe() -> PathBuf {
    let mut buf = [0u16; 260];
    let n = unsafe { windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buf[..n.min(buf.len())])).join("powercfg.exe")
}

fn powercfg(args: &[&str]) -> Result<String, String> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = Command::new(powercfg_exe()).args(args).creation_flags(CREATE_NO_WINDOW).output().map_err(|e| format!("cannot run powercfg: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() { Ok(text) } else { Err(format!("powercfg {} said: {text}", args[0])) }
}

/// The active plan's (GUID, name); needs no rights, so the app reads it too.
pub fn active_plan() -> Option<(String, String)> {
    powercfg(&["/getactivescheme"]).ok().as_deref().and_then(parse_active)
}

fn apply(level: Level) -> Value {
    let base = |ok: bool, guid: Option<&str>, watts: Option<u32>, message: Option<String>| {
        let mut v = json!({ "ok": ok, "level": name(level), "powerPlan": guid.map(plan_name), "powerPlanGuid": guid, "gpuLimitW": watts });
        if let Some(m) = message {
            v["message"] = m.into();
        }
        v
    };
    let existing = powercfg(&["/list"]).ok().as_deref().and_then(ultimate_in_list);
    let guid = match set_plan(wants_ultimate(level), existing.as_deref(), &mut |a| powercfg(a).map(drop)) {
        Ok(guid) => guid,
        Err(e) => return base(false, None, None, Some(format!("could not switch the power plan, nothing changed: {e}"))),
    };
    let mut notes = vec![];
    let watts = match nvml::Nvml::open().and_then(|n| n.limits()) {
        None => {
            notes.push("no NVIDIA GPU found, so only the power plan changed".to_string());
            None
        }
        Some(l) => match set_gpu(Some(gpu_watts(level, l.stock_w, l.max_w)), None) {
            Ok(g) => Some(g.power_limit_w),
            Err(e) => return base(false, Some(&guid), None, Some(format!("the power plan is now {}, but the GPU limit did not change: {e}", plan_name(&guid)))),
        },
    };
    if level == Level::Surge {
        notes.push(match call(Server::Service, &Request::Optimize) {
            Ok(Response::Optimized { report }) => format!("memory Optimize freed {} MB", report.freed_mb),
            Ok(Response::Cooldown { retry_after_s }) => format!("memory Optimize ran less than a minute ago, so it was skipped (again in {retry_after_s} s)"),
            Ok(other) => format!("memory Optimize gave an unexpected reply: {other:?}"),
            Err(e) => format!("memory Optimize failed: {e}"),
        });
    }
    base(true, Some(&guid), watts, (!notes.is_empty()).then(|| notes.join("; ")))
}

pub fn run(args: &[String]) -> i32 {
    let out = match open_out(args) {
        Ok(f) => f,
        Err(code) => return code,
    };
    match flag(args, "--level").and_then(parse_level) {
        Some(level) => finish(out, &apply(level)),
        None => finish(out, &json!({ "ok": false, "message": "--level must be quiet, balanced, max or surge" })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_parse_from_fixed_names_only() {
        for (s, l) in [("quiet", Level::Quiet), ("balanced", Level::Balanced), ("max", Level::Max), ("surge", Level::Surge)] {
            assert_eq!(parse_level(s), Some(l));
            assert_eq!(name(l), s);
        }
        assert_eq!(parse_level("Max"), None);
        assert_eq!(parse_level("max; calc"), None);
    }

    #[test]
    fn q82_each_level_maps_to_its_plan_and_watts() {
        // Harry's RTX 2070 SUPER: stock 215 W, max 240 W.
        assert_eq!((wants_ultimate(Level::Quiet), gpu_watts(Level::Quiet, 215, 240)), (false, 172));
        assert_eq!((wants_ultimate(Level::Balanced), gpu_watts(Level::Balanced, 215, 240)), (false, 215));
        assert_eq!((wants_ultimate(Level::Max), gpu_watts(Level::Max, 215, 240)), (true, 215));
        assert_eq!((wants_ultimate(Level::Surge), gpu_watts(Level::Surge, 215, 240)), (true, 240));
        assert_eq!(gpu_watts(Level::Quiet, 0, 0), 0);
    }

    fn plan_calls(ultimate: bool, fails: &[&str]) -> (Result<String, String>, Vec<String>) {
        plan_calls_with(ultimate, None, fails)
    }

    fn plan_calls_with(ultimate: bool, existing: Option<&str>, fails: &[&str]) -> (Result<String, String>, Vec<String>) {
        let mut calls = vec![];
        let r = set_plan(ultimate, existing, &mut |a: &[&str]| {
            let line = a.join(" ");
            calls.push(line.clone());
            if fails.contains(&line.as_str()) { Err(format!("{line} failed")) } else { Ok(()) }
        });
        (r, calls)
    }

    #[test]
    fn balanced_is_one_fixed_setactive() {
        assert_eq!(plan_calls(false, &[]), (Ok(BALANCED.into()), vec![format!("/setactive {BALANCED}")]));
    }

    #[test]
    fn ultimate_falls_back_to_our_fixed_copy_and_creates_it_once() {
        let (r, calls) = plan_calls(true, &[]);
        assert_eq!((r, calls.len()), (Ok(ULTIMATE.into()), 1));
        let hidden = format!("/setactive {ULTIMATE}");
        let no_copy = format!("/setactive {ULTIMATE_COPY}");
        let (r, calls) = plan_calls(true, &[&hidden]);
        assert_eq!((r, calls), (Ok(ULTIMATE_COPY.into()), vec![hidden.clone(), no_copy.clone()]));
        let mut fails = vec![hidden.clone(), no_copy.clone()];
        let (r, calls) = plan_calls(true, &fails.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(r, Err(format!("{no_copy} failed")), "the copy still cannot be activated");
        assert_eq!(calls[2], format!("/duplicatescheme {ULTIMATE} {ULTIMATE_COPY}"));
        fails.push(calls[2].clone());
        let (r, _) = plan_calls(true, &fails.iter().map(String::as_str).collect::<Vec<_>>());
        assert!(r.is_err());
    }

    #[test]
    fn an_ultimate_copy_already_on_the_pc_is_reused_before_making_ours() {
        let hidden = format!("/setactive {ULTIMATE}");
        let theirs = "3b8db7e0-d493-4c76-9884-4f965f550055";
        let (r, calls) = plan_calls_with(true, Some(theirs), &[&hidden]);
        assert_eq!((r, calls), (Ok(theirs.to_string()), vec![hidden, format!("/setactive {theirs}")]));
        let list = "Existing Power Schemes (* Active)
-----------------------------------
            Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)
            Power Scheme GUID: 3b8db7e0-d493-4c76-9884-4f965f550055  (Ultimate Performance) *
";
        assert_eq!(ultimate_in_list(list).as_deref(), Some(theirs));
        assert_eq!(ultimate_in_list("Power Scheme GUID: x; calc  (Ultimate Performance)"), None, "only a real GUID");
    }

    #[test]
    fn reads_the_active_scheme_line() {
        let out = "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)\r\n";
        assert_eq!(parse_active(out), Some((BALANCED.into(), "Balanced".into())));
        assert_eq!(parse_active("garbage"), None);
    }

    #[test]
    fn reads_this_pcs_active_plan_without_changing_it() {
        let (guid, name) = active_plan().expect("powercfg /getactivescheme");
        assert_eq!(guid.len(), 36);
        println!("active plan {guid} ({name}), shown as {}", plan_name(&guid));
    }
}
