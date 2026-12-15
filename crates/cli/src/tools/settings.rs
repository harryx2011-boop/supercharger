//! `setting-set --id <id> --state <state> --out <file>` (plan 2026-11-16-v0.4-optimizerduck,
//! Track C). Elevated only, and only for settings whose registry values are in HKLM: an HKCU
//! setting is the app's own to write, and an elevated process may belong to another user.
//! The id and state must come from the compiled settings catalog, never a key or a value.

use serde_json::{json, Value};
use supercharge_tweaks::settings::{self, Setting};
use supercharge_tweaks::sys::is_elevated;

use super::gpu_tools::{finish, open_out};
use super::services::batch::failed;
use crate::args::flag;

const NEEDS_ADMIN: &str = "changing this setting needs administrator rights (the UAC prompt)";

/// The catalog entry for the flags, or why they are refused.
pub fn parse(args: &[String]) -> Result<(&'static Setting, &str), String> {
    let id = flag(args, "--id").ok_or("--id <id> is required")?;
    let state = flag(args, "--state").ok_or("--state <state> is required")?;
    let setting = settings::find(id).ok_or_else(|| format!("{id:?} is not a setting"))?;
    if !setting.needs_admin() {
        return Err(format!("{id} is written by the app itself, not by the elevated tool"));
    }
    if !setting.options.iter().any(|o| o.id == state) {
        return Err(format!("{id} has no state {state:?}"));
    }
    Ok((setting, state))
}

fn execute(args: &[String], elevated: bool, write: impl FnOnce(&Setting, &str) -> Result<(), String>) -> Value {
    let (setting, state) = match parse(args) {
        Ok(p) => p,
        Err(e) => return failed(e),
    };
    if !elevated {
        return failed(NEEDS_ADMIN);
    }
    match write(setting, state) {
        Ok(()) => json!({ "ok": true, "id": setting.id, "state": state }),
        Err(e) => failed(e),
    }
}

pub fn set(args: &[String]) -> i32 {
    let out = match open_out(args) {
        Ok(f) => f,
        Err(code) => return code,
    };
    finish(out, &execute(args, is_elevated(), settings::apply))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn argv(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }

    #[test]
    fn s18_an_hklm_setting_goes_through_the_tool_with_its_id_and_state() {
        let seen = RefCell::new(vec![]);
        let v = execute(&argv("--id developer-mode --state on"), true, |s, st| {
            seen.borrow_mut().push((s.id.clone(), st.to_string()));
            Ok(())
        });
        assert_eq!(v, json!({ "ok": true, "id": "developer-mode", "state": "on" }));
        assert_eq!(*seen.borrow(), [("developer-mode".to_string(), "on".to_string())]);
    }

    #[test]
    fn s18_the_tool_refuses_what_the_catalog_does_not_name_before_it_writes_anything() {
        for args in [
            "--id nope --state on",
            "--id developer-mode --state sideways",
            "--id clipboard-history --state on",
            "--state on",
            "--id developer-mode",
        ] {
            let v = execute(&argv(args), true, |_, _| panic!("wrote for {args}"));
            assert_eq!(v["ok"], false, "{args}");
        }
    }

    #[test]
    fn s18_an_unelevated_run_is_refused_without_writing() {
        let v = execute(&argv("--id developer-mode --state on"), false, |_, _| panic!("wrote while not elevated"));
        assert_eq!(v, failed(NEEDS_ADMIN));
    }

    #[test]
    fn a_failed_write_is_reported_not_hidden() {
        let v = execute(&argv("--id developer-mode --state off"), true, |_, _| Err("access denied".into()));
        assert_eq!(v, failed("access denied"));
    }
}
