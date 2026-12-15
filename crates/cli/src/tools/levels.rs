//! `levels-set --area <area> --level watch|clean|tune --out <file>` and
//! `approve --id <id> --allow|--deny --out <file>` (plan 2026-11-09-v0.3). The app starts both
//! through UAC, so the pipe verb comes from a High-integrity process: raising a level, and allowing
//! an Expert approval, need it (threat model R12). Each writes `{ok, levels?, message?}` to `--out`.

use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use supercharge_core::protocol::{ErrorCode, Request, Response, MAX_ID};
use supercharge_core::tools::{Area, Level};

use super::gpu_tools::{finish, open_out};
use crate::args::flag;
use crate::{call, Server};

/// A snake_case enum name, as the pipe spells it.
fn name<T: DeserializeOwned>(s: &str) -> Option<T> {
    serde_json::from_value(Value::String(s.into())).ok()
}

pub fn levels_request(args: &[String]) -> Result<Request, String> {
    let area = flag(args, "--area").and_then(name::<Area>).ok_or("--area must be memory, storage, cpu, gpu, tweaks, services, diagnose or queue")?;
    let level = flag(args, "--level").and_then(name::<Level>).ok_or("--level must be watch, clean or tune")?;
    Ok(Request::LevelsSet { area, level })
}

pub fn approve_request(args: &[String]) -> Result<Request, String> {
    let id = flag(args, "--id").filter(|id| !id.is_empty() && id.len() <= MAX_ID && id.bytes().all(|b| b.is_ascii_hexdigit())).ok_or("--id must be a request id")?;
    let has = |f: &str| args.iter().any(|a| a == f);
    let allow = match (has("--allow"), has("--deny")) {
        (true, false) => true,
        (false, true) => false,
        _ => return Err("give one of --allow or --deny".into()),
    };
    Ok(Request::ApprovalAnswer { id: id.into(), allow })
}

pub fn outcome(reply: Result<Response, String>) -> Value {
    match reply {
        Ok(Response::Levels { levels }) => json!({ "ok": true, "levels": levels }),
        Ok(Response::Answered) => json!({ "ok": true }),
        Ok(Response::Error { code: ErrorCode::NeedsElevation, .. }) => json!({ "ok": false, "message": "this needs administrator rights (the UAC prompt)" }),
        Ok(Response::Error { detail: Some(d), .. }) => json!({ "ok": false, "message": d }),
        Ok(Response::Error { .. }) => json!({ "ok": false, "message": "the service refused the request; it may be older than this app" }),
        Ok(other) => json!({ "ok": false, "message": format!("unexpected reply: {other:?}") }),
        Err(e) => json!({ "ok": false, "message": e }),
    }
}

fn run(args: &[String], request: fn(&[String]) -> Result<Request, String>) -> i32 {
    let out = match open_out(args) {
        Ok(f) => f,
        Err(code) => return code,
    };
    let v = match request(args) {
        Ok(r) => outcome(call(Server::Service, &r)),
        Err(e) => json!({ "ok": false, "message": e }),
    };
    finish(out, &v)
}

pub fn levels_set(args: &[String]) -> i32 {
    run(args, levels_request)
}

pub fn approve(args: &[String]) -> i32 {
    run(args, approve_request)
}

#[cfg(test)]
#[path = "levels/tests.rs"]
mod tests;
