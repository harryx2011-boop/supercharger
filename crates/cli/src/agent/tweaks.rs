//! Tweak tools: the catalog with live state (unelevated), and apply through the elevated
//! `apply-tweaks` (one UAC prompt, which is also the confirm for Expert tweaks). Ids are checked
//! against the compiled catalog first, so a bad id never reaches UAC.

use serde_json::Value;
use supercharge_tweaks::{catalog, engine};

use super::{elevated, Handler};

pub const HANDLERS: &[(&str, Handler)] = &[("tweaks_list", list), ("tweaks_apply", apply)];

/// A whole batch (restore point, many writes) gets five minutes.
const TIMEOUT_MS: u32 = 300_000;

fn list(_: &Value) -> Result<Value, String> {
    serde_json::to_value(engine::list()).map(without_steps).map_err(|e| e.to_string())
}

/// Agents get the library without each row's `steps` (the app card's change line): with them
/// the reply is about 60 KB, most of it the 144 services-lean steps.
fn without_steps(mut rows: Value) -> Value {
    for r in rows.as_array_mut().into_iter().flatten() {
        if let Some(o) = r.as_object_mut() {
            o.remove("steps");
        }
    }
    rows
}

fn ids(args: &Value, key: &str) -> Result<Vec<String>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(vec![]),
        Some(Value::Array(a)) => a.iter().map(|v| v.as_str().map(String::from).ok_or_else(|| format!("{key} must be a list of tweak ids"))).collect(),
        Some(_) => Err(format!("{key} must be a list of tweak ids")),
    }
}

/// The CLI arguments for a batch, or why it is refused.
pub fn apply_args(args: &Value) -> Result<Vec<String>, String> {
    let (on, off) = (ids(args, "on")?, ids(args, "off")?);
    let cat = catalog::load();
    if let Some(bad) = on.iter().chain(&off).find(|id| cat.find(id).is_none()) {
        return Err(format!("unknown tweak id: {bad}"));
    }
    if on.is_empty() && off.is_empty() {
        return Err("give tweak ids in on or off".into());
    }
    Ok(vec!["apply-tweaks".into(), "--on".into(), on.join(","), "--off".into(), off.join(",")])
}

fn apply(args: &Value) -> Result<Value, String> {
    elevated::run_cli(apply_args(args)?, TIMEOUT_MS)
}

#[cfg(test)]
mod steps_tests {
    use super::*;

    #[test]
    fn agent_list_rows_carry_no_steps() {
        let rows = serde_json::json!([{ "id": "a", "steps": [{ "kind": "registry" }] }, { "id": "b" }]);
        assert_eq!(without_steps(rows), serde_json::json!([{ "id": "a" }, { "id": "b" }]));
    }
}
