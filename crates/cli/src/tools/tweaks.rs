//! `apply-tweaks --on a,b --off c [--undo-all] --out <file>` (plan 2026-11-07-lively, contract
//! "Tweaks"). Takes tweak ids only; every key, service, task and value comes from the compiled
//! catalog in `supercharge-tweaks`. Writes the contract's apply JSON to `--out`.

use std::io::Write;

use supercharge_tweaks::engine::{self, Outcome};
use supercharge_tweaks::restore::SystemRestore;
use supercharge_tweaks::undo::Store;
use supercharge_tweaks::{catalog, sys};

use crate::args::{create_out, flag};

#[derive(Debug, PartialEq)]
pub struct Plan {
    pub on: Vec<String>,
    pub off: Vec<String>,
    pub undo_all: bool,
}

fn ids(args: &[String], name: &str) -> Vec<String> {
    flag(args, name).map(|s| s.split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()).unwrap_or_default()
}

/// Known flags only, ids from the catalog only, and something to do.
pub fn parse(args: &[String]) -> Result<Plan, String> {
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--on" | "--off" | "--out" => i += 2,
            "--undo-all" => i += 1,
            other => return Err(format!("apply-tweaks: unknown argument {other:?}")),
        }
    }
    let plan = Plan { on: ids(args, "--on"), off: ids(args, "--off"), undo_all: args.iter().any(|a| a == "--undo-all") };
    if plan.undo_all && !(plan.on.is_empty() && plan.off.is_empty()) {
        return Err("--undo-all takes no --on or --off".into());
    }
    if !plan.undo_all && plan.on.is_empty() && plan.off.is_empty() {
        return Err("usage: apply-tweaks --on a,b --off c | --undo-all, then --out <file>".into());
    }
    let cat = catalog::load();
    if let Some(bad) = plan.on.iter().chain(&plan.off).find(|id| cat.find(id).is_none()) {
        return Err(format!("unknown tweak id: {bad}"));
    }
    Ok(plan)
}

fn execute(plan: &Plan) -> Outcome {
    if !sys::is_elevated() {
        return Outcome::refused("tweaks need administrator rights (the UAC prompt)");
    }
    let store = match Store::open() {
        Ok(s) => s,
        Err(e) => return Outcome::refused(format!("{e}; nothing was changed")),
    };
    let (cat, mut rp) = (catalog::load(), SystemRestore::default());
    if plan.undo_all {
        engine::undo_all(cat, &store, &mut rp)
    } else {
        engine::apply(cat, &store, &plan.on, &plan.off, &mut rp)
    }
}

pub fn run(args: &[String]) -> i32 {
    let Some(out) = flag(args, "--out") else {
        eprintln!("apply-tweaks: --out <file> is required");
        return 2;
    };
    // Created before anything changes, so a batch never runs without a place for its result.
    let mut file = match create_out(std::path::Path::new(out)) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("apply-tweaks: {e}");
            return 1;
        }
    };
    let outcome = parse(args).map_or_else(Outcome::refused, |p| execute(&p));
    let body = serde_json::to_string(&outcome).unwrap_or_else(|_| r#"{"ok":false,"message":"unwritable result"}"#.into());
    println!("{body}");
    if file.write_all(body.as_bytes()).is_err() {
        return 1;
    }
    if outcome.ok {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }

    #[test]
    fn ids_come_from_the_catalog_and_flags_are_fixed() {
        let p = parse(&argv("--on mouse-accel-off,dark-mode --off game-mode-on --out o")).unwrap();
        assert_eq!(p, Plan { on: vec!["mouse-accel-off".into(), "dark-mode".into()], off: vec!["game-mode-on".into()], undo_all: false });
        assert!(parse(&argv("--undo-all --out o")).unwrap().undo_all);
        assert!(parse(&argv("--on mouse-accel-off,rm-rf --out o")).unwrap_err().contains("rm-rf"));
        assert!(parse(&argv(r"--on HKLM\SOFTWARE\Evil --out o")).is_err(), "a key is not an id");
        assert!(parse(&argv("--on dark-mode --undo-all --out o")).is_err());
        assert!(parse(&argv("--out o")).is_err(), "nothing to do");
        assert!(parse(&argv("--on dark-mode --run cmd.exe --out o")).is_err(), "unknown flag");
    }

    #[test]
    fn an_unknown_id_writes_a_refusal_and_changes_nothing() {
        let out = std::env::temp_dir().join(format!("supercharge-tweaks-cli-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&out);
        let code = run(&["--on".into(), "rm-rf".into(), "--out".into(), out.display().to_string()]);
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        std::fs::remove_file(&out).unwrap();
        assert_eq!(code, 1);
        assert_eq!(v["ok"], false);
        assert!(v["message"].as_str().unwrap().contains("rm-rf"), "{v}");
        assert_eq!(v["applied"], serde_json::json!([]));
    }

    #[test]
    fn unelevated_runs_are_refused_before_touching_anything() {
        let out = std::env::temp_dir().join(format!("supercharge-tweaks-cli-unelevated-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&out);
        let code = run(&["--on".into(), "dark-mode".into(), "--out".into(), out.display().to_string()]);
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        std::fs::remove_file(&out).unwrap();
        assert_eq!(code, 1);
        assert!(v["message"].as_str().unwrap().contains("administrator"), "{v}");
    }
}
