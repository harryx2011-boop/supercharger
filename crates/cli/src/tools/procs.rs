//! Task Manager tools (plan 2026-11-07-lively Q77/Q79), started elevated through UAC by the app
//! when an unelevated try came back `needsAdmin`. Typed flags only: the caller names a pid or a
//! startup id; the program, its path and the startup entry are read here, never taken from it.

pub mod action;
pub mod startup;
pub mod verinfo;

use crate::args::{create_out, flag};
use action::{Action, Outcome};
use std::io::Write;

/// `proc --pid N --action end|priority|affinity|trim [--priority X] [--affinity MASK] [--exe <path the caller saw>] --out <file>`.
pub fn parse_proc(args: &[String]) -> Result<(u32, Action), String> {
    let pid = flag(args, "--pid").ok_or("--pid is required")?;
    let pid: u32 = pid.parse().map_err(|_| format!("--pid needs a number, got {pid:?}"))?;
    let name = flag(args, "--action").ok_or("--action is required")?;
    if name == "open_location" {
        return Err("open_location runs in the app, not elevated".into());
    }
    let affinity = flag(args, "--affinity").map(|m| m.parse::<u64>().map_err(|_| format!("--affinity needs a core mask, got {m:?}"))).transpose()?;
    Ok((pid, Action::parse(name, flag(args, "--priority"), affinity)?))
}

/// `startup-toggle --id <16 hex> --enabled true|false --out <file>`.
pub fn parse_toggle(args: &[String]) -> Result<(String, bool), String> {
    let id = flag(args, "--id").ok_or("--id is required")?;
    if !startup::valid_id(id) {
        return Err(format!("--id {id:?} is not a startup id"));
    }
    let enabled = match flag(args, "--enabled") {
        Some("true") => true,
        Some("false") => false,
        other => return Err(format!("--enabled needs true or false, got {other:?}")),
    };
    Ok((id.to_string(), enabled))
}

/// Creates `--out` (when given) before `work` runs, so the action never happens without a place for
/// its report, then writes the outcome there and maps it to the exit code.
fn with_out(args: &[String], work: impl FnOnce() -> Outcome) -> i32 {
    let mut out = None;
    if let Some(path) = flag(args, "--out") {
        match create_out(std::path::Path::new(path)) {
            Ok(f) => out = Some(f),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    }
    let outcome = work();
    let body = outcome.to_json().to_string();
    if let Some(mut f) = out {
        if let Err(e) = f.write_all(body.as_bytes()) {
            eprintln!("cannot write the result file: {e}");
            return 1;
        }
    }
    println!("{body}");
    if outcome.ok { 0 } else { 1 }
}

/// True when `--exe` says which program the caller saw behind the pid and the pid runs another one
/// now: the UAC wait can be long enough for Windows to hand the pid to a new process.
fn changed_program(args: &[String], image: Option<&str>) -> bool {
    flag(args, "--exe").is_some_and(|exe| !action::same_program(image, exe))
}

pub fn run(args: &[String]) -> i32 {
    with_out(args, || {
        parse_proc(args).map_or_else(Outcome::failed, |(pid, a)| {
            if changed_program(args, action::image(pid).as_deref()) {
                return Outcome::failed("that process has ended or is now a different program; refresh the list");
            }
            action::apply(pid, a)
        })
    })
}

pub fn startup_toggle(args: &[String]) -> i32 {
    // `elevated: true`: this process was started through UAC; the id is checked against our own read.
    with_out(args, || parse_toggle(args).map_or_else(Outcome::failed, |(id, on)| startup::toggle(&id, on, true)))
}

#[cfg(test)]
#[path = "procs/tests/cli.rs"]
mod tests;
