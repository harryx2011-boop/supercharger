//! A batch of service changes and its undo file, `undo\services\<batchId>.json`:
//! `{batchId, t, changes:[{name, startBefore, startAfter, stateBefore, stateAfter}], undone}`,
//! written before anything changes. `*After` is null for what the batch left alone.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use supercharge_tweaks::undo::valid_id;

use super::catalog::is_critical;
use super::scm::{RunState, Scm, StartType};

#[derive(Debug, Clone, PartialEq)]
pub struct Want {
    pub name: String,
    pub start: Option<StartType>,
    pub state: Option<RunState>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    pub name: String,
    pub start_before: StartType,
    pub start_after: Option<StartType>,
    pub state_before: RunState,
    pub state_after: Option<RunState>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Batch {
    pub batch_id: String,
    pub t: u64,
    pub changes: Vec<Change>,
    pub undone: bool,
}

pub fn failed(message: impl Into<String>) -> Value {
    json!({ "ok": false, "message": message.into() })
}

/// A plain service name: no path, list or flag characters.
pub fn valid_name(name: &str) -> bool {
    (1..=256).contains(&name.len()) && name.chars().all(|c| c.is_ascii_graphic() && !"\\/,=\"".contains(c) || c == ' ') && name.trim() == name
}

/// `--set a=auto,b=manual --state a=running` into one want per service. Refuses critical services.
pub fn parse(args: &[String]) -> Result<Vec<Want>, String> {
    let mut wants: Vec<Want> = vec![];
    let mut i = 0;
    while i < args.len() {
        let (flag, value) = (args[i].as_str(), args.get(i + 1).ok_or(format!("{} needs a value", args[i]))?);
        i += 2;
        if flag == "--out" {
            continue;
        }
        if flag != "--set" && flag != "--state" {
            return Err(format!("unknown argument {flag:?}"));
        }
        for pair in value.split(',').filter(|p| !p.is_empty()) {
            let (name, v) = pair.split_once('=').ok_or(format!("{pair:?} is not name=value"))?;
            if !valid_name(name) {
                return Err(format!("{name:?} is not a service name"));
            }
            if is_critical(name) {
                return Err(format!("{name} keeps Windows running, so Supercharger never changes it"));
            }
            let at = match wants.iter().position(|w| w.name.eq_ignore_ascii_case(name)) {
                Some(at) => at,
                None => {
                    wants.push(Want { name: name.into(), start: None, state: None });
                    wants.len() - 1
                }
            };
            if flag == "--set" {
                wants[at].start = Some(StartType::parse(v).ok_or(format!("{name}: start type must be auto, delayed, manual or disabled"))?);
            } else {
                wants[at].state = Some(RunState::parse(v).ok_or(format!("{name}: state must be running or stopped"))?);
            }
        }
    }
    if wants.is_empty() {
        return Err("usage: service-set --set name=auto|delayed|manual|disabled --state name=running|stopped --out <file>".into());
    }
    Ok(wants)
}

fn file(dir: &Path, id: &str) -> std::path::PathBuf {
    dir.join(format!("{id}.json"))
}

fn save(dir: &Path, b: &Batch) -> Result<(), String> {
    let body = serde_json::to_string_pretty(b).map_err(|e| e.to_string())?;
    std::fs::write(file(dir, &b.batch_id), body).map_err(|e| format!("cannot write the undo record: {e}"))
}

fn outcome(batch_id: &str, done: Vec<String>, errors: Vec<(String, String)>) -> Value {
    let message = (!errors.is_empty()).then(|| errors.iter().map(|(n, e)| format!("{n}: {e}")).collect::<Vec<_>>().join("; "));
    let failed: Vec<Value> = errors.into_iter().map(|(name, message)| json!({ "name": name, "message": message })).collect();
    let mut v = json!({ "ok": failed.is_empty(), "batchId": batch_id, "applied": done, "failed": failed });
    if let Some(m) = message {
        v["message"] = m.into();
    }
    v
}

/// Reads every service first, writes the undo record, then changes them. Any unreadable service
/// refuses the whole batch before anything is written or changed.
pub fn apply(scm: &mut dyn Scm, dir: &Path, wants: &[Want], batch_id: &str, t: u64) -> Value {
    let mut changes = vec![];
    for w in wants {
        match scm.query(&w.name) {
            Ok((start, state)) => changes.push(Change { name: w.name.clone(), start_before: start, start_after: w.start, state_before: state, state_after: w.state }),
            Err(e) => return failed(format!("{e}; nothing was changed")),
        }
    }
    let batch = Batch { batch_id: batch_id.into(), t, changes, undone: false };
    if let Err(e) = save(dir, &batch) {
        return failed(format!("{e}; nothing was changed"));
    }
    let (mut done, mut errors) = (vec![], vec![]);
    for c in &batch.changes {
        let r = c.start_after.map_or(Ok(()), |s| scm.set_start(&c.name, s)).and_then(|_| c.state_after.map_or(Ok(()), |s| scm.set_state(&c.name, s)));
        match r {
            Ok(()) => done.push(c.name.clone()),
            Err(e) => errors.push((c.name.clone(), e)),
        }
    }
    outcome(batch_id, done, errors)
}

/// Puts back what batch `id` changed, newest change first, then marks it undone.
pub fn undo(scm: &mut dyn Scm, dir: &Path, id: &str) -> Value {
    if !valid_id(id) {
        return failed(format!("{id:?} is not a batch id"));
    }
    let read = std::fs::read_to_string(file(dir, id)).map_err(|_| format!("no service change {id} was found")).and_then(|b| serde_json::from_str::<Batch>(&b).map_err(|e| format!("change {id} is unreadable: {e}")));
    let mut batch = match read {
        Ok(b) if b.batch_id == id => b,
        Ok(_) => return failed(format!("change {id} is unreadable")),
        Err(e) => return failed(e),
    };
    if batch.undone {
        return json!({ "ok": true, "batchId": id, "message": "this change was already undone" });
    }
    let (mut done, mut errors) = (vec![], vec![]);
    for c in batch.changes.iter().rev() {
        if !valid_name(&c.name) || is_critical(&c.name) {
            errors.push((c.name.clone(), "not a service Supercharger changes".to_string()));
            continue;
        }
        let state = c.state_after.and(Some(c.state_before)).filter(|s| *s != RunState::Other);
        let r = c.start_after.map_or(Ok(()), |_| scm.set_start(&c.name, c.start_before)).and_then(|_| state.map_or(Ok(()), |s| scm.set_state(&c.name, s)));
        match r {
            Ok(()) => done.push(c.name.clone()),
            Err(e) => errors.push((c.name.clone(), e)),
        }
    }
    batch.undone = errors.is_empty();
    if let Err(e) = save(dir, &batch) {
        errors.push(("undo record".into(), e));
    }
    outcome(id, done, errors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::path::PathBuf;

    struct Fake {
        dir: PathBuf,
        services: HashMap<String, (StartType, RunState)>,
        calls: Vec<String>,
    }

    impl Fake {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("supercharge-services-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let services = [("SysMain", (StartType::Auto, RunState::Running)), ("Spooler", (StartType::Auto, RunState::Running)), ("MapsBroker", (StartType::Delayed, RunState::Stopped))];
            Fake { dir, services: services.into_iter().map(|(n, s)| (n.to_string(), s)).collect(), calls: vec![] }
        }

        fn written(&self) -> usize {
            std::fs::read_dir(&self.dir).unwrap().count()
        }
    }

    impl Scm for Fake {
        fn query(&self, name: &str) -> Result<(StartType, RunState), String> {
            self.services.get(name).copied().ok_or(format!("service {name} is not installed"))
        }
        fn set_start(&mut self, name: &str, start: StartType) -> Result<(), String> {
            assert_eq!(self.written(), 1, "the undo record exists before any change");
            self.calls.push(format!("{name}={}", start.name()));
            self.services.get_mut(name).unwrap().0 = start;
            Ok(())
        }
        fn set_state(&mut self, name: &str, state: RunState) -> Result<(), String> {
            assert_eq!(self.written(), 1, "the undo record exists before any change");
            self.calls.push(format!("{name}:{}", state.name()));
            self.services.get_mut(name).unwrap().1 = state;
            Ok(())
        }
    }

    fn argv(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }

    #[test]
    fn p6_service_set_writes_the_undo_batch_before_it_changes_anything_and_undo_restores_it() {
        let mut f = Fake::new("p6");
        let dir = f.dir.clone();
        let wants = parse(&argv("--set SysMain=disabled,MapsBroker=manual --state SysMain=stopped --out o")).unwrap();
        let v = apply(&mut f, &dir, &wants, "b42", 1_700_000_000);
        assert_eq!((v["ok"].as_bool(), v["batchId"].as_str()), (Some(true), Some("b42")), "{v}");
        assert_eq!(f.calls, ["SysMain=disabled", "SysMain:stopped", "MapsBroker=manual"]);
        let raw: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("b42.json")).unwrap()).unwrap();
        assert_eq!(
            raw["changes"][0],
            json!({ "name": "SysMain", "startBefore": "auto", "startAfter": "disabled", "stateBefore": "running", "stateAfter": "stopped" })
        );
        assert_eq!((raw["t"].as_u64(), raw["undone"].as_bool(), raw["changes"][1]["stateAfter"].clone()), (Some(1_700_000_000), Some(false), Value::Null));
        f.calls.clear();
        let v = undo(&mut f, &dir, "b42");
        assert_eq!(v["ok"], true, "{v}");
        assert_eq!(f.calls, ["MapsBroker=delayed", "SysMain=auto", "SysMain:running"]);
        assert_eq!((f.services["SysMain"], f.services["MapsBroker"]), ((StartType::Auto, RunState::Running), (StartType::Delayed, RunState::Stopped)));
        f.calls.clear();
        assert!(undo(&mut f, &dir, "b42")["message"].as_str().unwrap().contains("already"));
        assert!(f.calls.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn p5_service_set_refuses_critical_services_and_unknown_ones_before_writing() {
        for bad in ["--set RpcSs=disabled --out o", "--set SysMain=manual,winmgmt=disabled --out o", "--state supercharge=stopped --out o"] {
            assert!(parse(&argv(bad)).unwrap_err().contains("never changes it"), "{bad}");
        }
        let mut f = Fake::new("unknown");
        let dir = f.dir.clone();
        let v = apply(&mut f, &dir, &parse(&argv("--set SysMain=manual,NotHere=disabled --out o")).unwrap(), "b7", 1);
        assert!(v["message"].as_str().unwrap().contains("nothing was changed"), "{v}");
        assert_eq!((f.written(), f.calls.len()), (0, 0));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn flags_names_values_and_batch_ids_are_checked() {
        for bad in ["--set SysMain=boot --out o", "--state SysMain=paused --out o", "--set C:\\x=manual --out o", "--set a/b=manual --out o", "--run x --out o", "--out o", "--set SysMain"] {
            assert!(parse(&argv(bad)).is_err(), "{bad}");
        }
        assert_eq!(parse(&argv("--set SysMain=manual --state sysmain=stopped --out o")).unwrap().len(), 1, "one want per service");
        assert!(valid_name("Steam Client Service") && !valid_name(" x") && !valid_name(""));
        let mut f = Fake::new("ids");
        let dir = f.dir.clone();
        for id in ["../b1", "b1;x", "x", "b"] {
            assert!(undo(&mut f, &dir, id)["message"].as_str().unwrap().contains("not a batch id"), "{id}");
        }
        assert!(undo(&mut f, &dir, "b9")["message"].as_str().unwrap().contains("no service change"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
