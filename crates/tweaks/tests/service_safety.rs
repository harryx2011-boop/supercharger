//! S6-S8: a service tweak never raises a start type and skips services this PC lacks. The
//! services live in a fake `System`; no real service, registry value or task is touched.

use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use supercharge_tweaks::catalog::{self, Action, Catalog, StartType};
use supercharge_tweaks::engine::{self, RestorePoint, State};
use supercharge_tweaks::reg::Data;
use supercharge_tweaks::system::System;
use supercharge_tweaks::undo::Store;
use supercharge_tweaks::val::Val;

use StartType::{Auto, Disabled, Manual};

#[derive(Default)]
struct Fake {
    services: RefCell<HashMap<String, StartType>>,
    writes: RefCell<Vec<(String, StartType)>>,
    locked: Vec<String>,
    tasks: RefCell<HashMap<String, bool>>,
    task_writes: RefCell<Vec<(String, bool)>>,
    regs: RefCell<HashMap<String, Data>>,
    reg_writes: RefCell<Vec<String>>,
    denied: Vec<String>,
    /// Writes left before every write fails (`None` = no limit).
    budget: Cell<Option<usize>>,
}

impl Fake {
    fn with(list: &[(&str, StartType)]) -> Self {
        Fake { services: RefCell::new(list.iter().map(|(n, s)| (n.to_string(), *s)).collect()), ..Fake::default() }
    }
    fn start(&self, name: &str) -> Option<StartType> {
        self.services.borrow().get(name).copied()
    }
}

impl System for Fake {
    fn read(&self, a: &Action) -> Result<Val, String> {
        match a {
            Action::Service { name, .. } => self.start(name).map(Val::Start).ok_or_else(|| format!("service {name} is not installed")),
            Action::Task { path, .. } => self.tasks.borrow().get(path).copied().map(Val::Task).ok_or_else(|| format!("task {path}: cannot find the file specified")),
            Action::Reg { key, .. } if self.denied.contains(key) => Err(format!("{key}: Access is denied. (os error 5)")),
            Action::Reg { key, .. } => Ok(Val::Reg(self.regs.borrow().get(key).cloned().unwrap_or(Data::Absent))),
            _ => Err("the fake only holds services, tasks and registry values".into()),
        }
    }
    fn write(&self, a: &Action, v: &Val) -> Result<(), String> {
        if let Some(n) = self.budget.get() {
            if n == 0 {
                return Err("the write budget is spent (os error 5)".into());
            }
            self.budget.set(Some(n - 1));
        }
        if let (Action::Reg { key, .. }, Val::Reg(d)) = (a, v) {
            self.reg_writes.borrow_mut().push(key.clone());
            self.regs.borrow_mut().insert(key.clone(), d.clone());
            return Ok(());
        }
        if let (Action::Task { path, .. }, Val::Task(on)) = (a, v) {
            self.task_writes.borrow_mut().push((path.clone(), *on));
            self.tasks.borrow_mut().insert(path.clone(), *on);
            return Ok(());
        }
        let (Action::Service { name, .. }, Val::Start(s)) = (a, v) else { return Err("the fake only holds services, tasks and registry values".into()) };
        if self.locked.contains(name) {
            return Err(format!("service {name}: Access is denied. (os error 5)"));
        }
        self.writes.borrow_mut().push((name.clone(), *s));
        self.services.borrow_mut().insert(name.clone(), *s);
        Ok(())
    }
    fn service_start(&self, name: &str) -> Result<Option<StartType>, String> {
        Ok(self.start(name))
    }
    fn task_exists(&self, path: &str) -> Result<bool, String> {
        Ok(self.tasks.borrow().contains_key(path))
    }
}

struct NoRestore;
impl RestorePoint for NoRestore {
    fn begin(&mut self, _: &[i64]) -> (String, Option<i64>) {
        ("skipped: test".into(), None)
    }
    fn end(&mut self) {}
}

fn lean(names: &[&str]) -> Catalog {
    lean_with(names, false)
}

fn lean_with(names: &[&str], best_effort: bool) -> Catalog {
    let actions: Vec<_> = names.iter().map(|n| json!({"kind": "service", "name": n, "on": "manual", "off": "manual"})).collect();
    let t = json!([{"id": "lean", "name": "l", "category": "Windows", "what": "w", "evidence": "unproven", "source": "https://example.com", "costs": [], "bestEffort": best_effort, "actions": actions}]);
    catalog::parse(&[&t.to_string()]).unwrap()
}

fn store(name: &str) -> Store {
    let dir = std::env::temp_dir().join(format!("supercharger-svc-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Store::at(dir)
}

fn on(cat: &Catalog, sys: &Fake, store: &Store) -> engine::Outcome {
    engine::apply_with(sys, cat, store, &["lean".to_string()], &[], &mut NoRestore)
}

#[test]
fn s6_a_service_that_is_not_installed_is_skipped_and_the_batch_is_not_failed() {
    let (cat, sys, store) = (lean(&["Here", "Gone"]), Fake::with(&[("Here", Auto)]), store("s6"));
    let out = on(&cat, &sys, &store);
    assert!(out.ok && out.failed.is_empty(), "{out:?}");
    assert_eq!(out.applied, ["lean"]);
    assert_eq!(*sys.writes.borrow(), [("Here".to_string(), Manual)], "only the installed service is written");
}

#[test]
fn s7_a_disabled_service_is_never_raised_to_manual() {
    let (cat, sys, store) = (lean(&["Off"]), Fake::with(&[("Off", Disabled)]), store("s7"));
    let out = on(&cat, &sys, &store);
    assert!(out.ok && out.applied.is_empty() && out.batch_id.is_none(), "{out:?}");
    assert!(sys.writes.borrow().is_empty());
    assert_eq!(sys.start("Off"), Some(Disabled));
}

#[test]
fn s8_an_auto_service_becomes_manual_and_undo_puts_auto_back() {
    let (cat, sys, store) = (lean(&["Busy", "Quiet", "Off"]), Fake::with(&[("Busy", Auto), ("Quiet", Manual), ("Off", Disabled)]), store("s8"));
    let out = on(&cat, &sys, &store);
    assert!(out.ok, "{out:?}");
    assert_eq!((sys.start("Busy"), sys.start("Quiet"), sys.start("Off")), (Some(Manual), Some(Manual), Some(Disabled)));

    let out = engine::undo_all_with(&sys, &cat, &store, &mut NoRestore);
    assert!(out.ok, "{out:?}");
    assert_eq!((sys.start("Busy"), sys.start("Quiet"), sys.start("Off")), (Some(Auto), Some(Manual), Some(Disabled)));
}

#[test]
fn turning_the_tweak_off_restores_what_each_service_was() {
    let (cat, sys, store) = (lean(&["Busy", "Quiet"]), Fake::with(&[("Busy", Auto), ("Quiet", Manual)]), store("off"));
    on(&cat, &sys, &store);
    let out = engine::apply_with(&sys, &cat, &store, &[], &["lean".to_string()], &mut NoRestore);
    assert!(out.ok, "{out:?}");
    assert_eq!((sys.start("Busy"), sys.start("Quiet")), (Some(Auto), Some(Manual)));
}

#[test]
fn a_service_at_or_below_the_target_counts_as_on() {
    let cat = lean(&["Busy", "Quiet", "Off", "Gone"]);
    let t = cat.find("lean").unwrap();
    let sys = Fake::with(&[("Busy", Auto), ("Quiet", Manual), ("Off", Disabled)]);
    assert_eq!(engine::detect_with(&sys, t), State::Partial, "Busy still runs at boot");
    sys.services.borrow_mut().insert("Busy".into(), Manual);
    assert_eq!(engine::detect_with(&sys, t), State::On, "Disabled is below Manual, so it already holds");
}

fn locked(list: &[(&str, StartType)], locked: &[&str]) -> Fake {
    Fake { locked: locked.iter().map(|s| s.to_string()).collect(), ..Fake::with(list) }
}

#[test]
fn s27_best_effort_leaves_a_refused_service_alone_and_changes_the_rest() {
    let (cat, store) = (lean_with(&["A", "Locked", "B"], true), store("s27a"));
    let sys = locked(&[("A", Auto), ("Locked", Auto), ("B", Auto)], &["Locked"]);
    let out = on(&cat, &sys, &store);
    assert!(out.ok && out.failed.is_empty() && out.applied == ["lean"], "{out:?}");
    assert!(out.message.as_deref().is_some_and(|m| m.contains("Locked")), "the refused service is named: {out:?}");
    assert_eq!((sys.start("A"), sys.start("Locked"), sys.start("B")), (Some(Manual), Some(Auto), Some(Manual)));

    sys.writes.borrow_mut().clear();
    let out = engine::undo_all_with(&sys, &cat, &store, &mut NoRestore);
    assert!(out.ok, "{out:?}");
    assert_eq!(*sys.writes.borrow(), [("A".to_string(), Auto), ("B".to_string(), Auto)], "undo never touches the service it left alone");
}

#[test]
fn s27_without_best_effort_one_refusal_puts_the_whole_tweak_back() {
    let (cat, store) = (lean_with(&["A", "Locked"], false), store("s27b"));
    let sys = locked(&[("A", Auto), ("Locked", Auto)], &["Locked"]);
    let out = on(&cat, &sys, &store);
    assert!(!out.ok && out.failed.len() == 1 && out.applied.is_empty(), "{out:?}");
    assert_eq!(sys.start("A"), Some(Auto), "the write before the refusal is put back");
}

#[test]
fn s27_best_effort_fails_when_windows_refuses_every_change() {
    let (cat, store) = (lean_with(&["L1", "L2"], true), store("s27c"));
    let sys = locked(&[("L1", Auto), ("L2", Auto)], &["L1", "L2"]);
    let out = on(&cat, &sys, &store);
    assert!(!out.ok && out.applied.is_empty() && out.failed.len() == 1, "{out:?}");
}

#[test]
fn s27_best_effort_is_only_for_tweaks_made_of_service_actions() {
    let t = json!([{"id": "mixed", "name": "m", "category": "Windows", "what": "w", "evidence": "unproven", "source": "https://example.com", "costs": [], "bestEffort": true,
        "actions": [{"kind": "service", "name": "A", "on": "manual", "off": "auto"}, {"kind": "reg", "key": r"HKCU\Software\SuperchargerTest", "value": "v", "type": "dword", "on": 1, "off": null}]}]);
    assert!(catalog::parse(&[&t.to_string()]).unwrap_err().contains("bestEffort"));
}

fn tasks_tweak(paths: &[&str]) -> Catalog {
    let actions: Vec<_> = paths.iter().map(|p| json!({"kind": "task", "path": p, "on": false})).collect();
    let t = json!([{"id": "tasks", "name": "t", "category": "Windows", "what": "w", "evidence": "unproven", "source": "https://example.com", "costs": [], "actions": actions}]);
    catalog::parse(&[&t.to_string()]).unwrap()
}

fn task_fake(list: &[(&str, bool)]) -> Fake {
    Fake { tasks: RefCell::new(list.iter().map(|(p, on)| (p.to_string(), *on)).collect()), ..Fake::default() }
}

const HERE: &str = r"\Microsoft\Windows\Test\Here";
const GONE: &str = r"\Microsoft\Windows\Test\Gone";

#[test]
fn a_task_that_does_not_exist_is_skipped_and_the_tweak_is_not_failed() {
    let (cat, sys, store) = (tasks_tweak(&[HERE, GONE]), task_fake(&[(HERE, true)]), store("task-on"));
    let out = engine::apply_with(&sys, &cat, &store, &["tasks".to_string()], &[], &mut NoRestore);
    assert!(out.ok && out.failed.is_empty() && out.applied == ["tasks"], "{out:?}");
    assert_eq!(*sys.task_writes.borrow(), [(HERE.to_string(), false)], "only the task this PC has is written");
}

#[test]
fn turning_a_task_tweak_off_skips_a_task_that_is_gone() {
    let (cat, sys, store) = (tasks_tweak(&[HERE, GONE]), task_fake(&[(HERE, true)]), store("task-off"));
    engine::apply_with(&sys, &cat, &store, &["tasks".to_string()], &[], &mut NoRestore);
    let out = engine::apply_with(&sys, &cat, &store, &[], &["tasks".to_string()], &mut NoRestore);
    assert!(out.ok && out.failed.is_empty(), "{out:?}");
    assert_eq!(sys.tasks.borrow().get(HERE), Some(&true));
}

const LOGGERS: &str = r"HKLM\SYSTEM\CurrentControlSet\Control\WMI\Autologger";

fn loggers_tweak(names: &[&str]) -> Catalog {
    let actions: Vec<_> = names.iter().map(|n| json!({"kind": "reg", "key": format!(r"{LOGGERS}\{n}"), "value": "Start", "type": "dword", "on": 0, "off": 1})).collect();
    let t = json!([{"id": "loggers", "name": "l", "category": "Privacy", "what": "w", "evidence": "unproven", "source": "https://example.com", "costs": [], "actions": actions}]);
    catalog::parse(&[&t.to_string()]).unwrap()
}

/// `Here` holds Start 1, `Gone` has no key, `Locked` cannot be read.
fn logger_fake() -> Fake {
    let key = |n: &str| format!(r"{LOGGERS}\{n}");
    Fake { regs: RefCell::new(HashMap::from([(key("Here"), Data::Dword(1))])), denied: vec![key("Locked")], ..Fake::default() }
}

#[test]
fn an_autologger_this_pc_lacks_is_not_created() {
    let (cat, sys, store) = (loggers_tweak(&["Here", "Gone"]), logger_fake(), store("log-on"));
    let out = engine::apply_with(&sys, &cat, &store, &["loggers".to_string()], &[], &mut NoRestore);
    assert!(out.ok && out.applied == ["loggers"], "{out:?}");
    assert_eq!(*sys.reg_writes.borrow(), [format!(r"{LOGGERS}\Here")], "no key is created for the missing logger");
}

#[test]
fn autologgers_that_are_absent_or_unreadable_leave_the_state_unknown() {
    let (cat, sys) = (loggers_tweak(&["Gone", "Locked"]), logger_fake());
    assert_eq!(engine::detect_with(&sys, cat.find("loggers").unwrap()), State::Unknown, "absent is not 'off' and denied is not a state");
    let cat = loggers_tweak(&["Here", "Gone", "Locked"]);
    assert_eq!(engine::detect_with(&sys, cat.find("loggers").unwrap()), State::Off, "only the logger that exists counts");
}

#[test]
fn s28_a_failed_rollback_is_named_and_its_action_keeps_an_undo_record() {
    let (cat, store) = (lean(&["A", "B"]), store("s28"));
    let sys = Fake::with(&[("A", Auto), ("B", Auto)]);
    sys.budget.set(Some(1)); // A's write lands; B's write fails; putting A back fails too
    let out = on(&cat, &sys, &store);
    assert!(!out.ok && out.applied.is_empty() && out.failed.len() == 1, "{out:?}");
    let message = &out.failed[0].message;
    assert!(message.contains("could not be put back") && message.contains("A"), "the half-written action is named: {message}");
    assert_eq!(sys.start("A"), Some(Manual), "A is left half changed");
    let kept: Vec<_> = store.batches().into_iter().flat_map(|b| b.records).map(|r| (r.id, r.action)).collect();
    assert_eq!(kept, [("lean".to_string(), 0)], "only the action whose rollback failed has a record");

    sys.budget.set(None);
    let out = engine::undo_all_with(&sys, &cat, &store, &mut NoRestore);
    assert!(out.ok, "{out:?}");
    assert_eq!(sys.start("A"), Some(Auto), "Undo all puts the half-written action back");
}

/// Reads the undo folder at the moment of each write, as a crash at that moment would leave it.
struct Spy<'a> {
    inner: &'a Fake,
    store: &'a Store,
    seen: RefCell<Vec<(Vec<String>, Vec<String>)>>,
}

impl System for Spy<'_> {
    fn read(&self, a: &Action) -> Result<Val, String> {
        self.inner.read(a)
    }
    fn write(&self, a: &Action, v: &Val) -> Result<(), String> {
        self.seen.borrow_mut().extend(self.store.batches().into_iter().map(|b| (b.on, b.off)));
        self.inner.write(a, v)
    }
    fn service_start(&self, name: &str) -> Result<Option<StartType>, String> {
        self.inner.service_start(name)
    }
    fn task_exists(&self, path: &str) -> Result<bool, String> {
        self.inner.task_exists(path)
    }
}

#[test]
fn s28_the_first_save_already_lists_the_tweaks_so_a_crash_mid_batch_can_still_be_reverted() {
    let (cat, store, inner) = (lean(&["A"]), store("s28b"), Fake::with(&[("A", Auto)]));
    let spy = Spy { inner: &inner, store: &store, seen: RefCell::default() };
    let out = engine::apply_with(&spy, &cat, &store, &["lean".to_string()], &[], &mut NoRestore);
    assert!(out.ok, "{out:?}");
    assert_eq!(*spy.seen.borrow(), [(vec!["lean".to_string()], vec![])], "the batch on disk before the first write names the tweak");
}
