//! Detect, apply, revert and undo-all. Every batch records the exact old value of each action it
//! is about to write (undo log first, then the writes), and a tweak that fails part-way has its
//! own earlier writes put back.

use serde::Serialize;

use crate::catalog::{self, Action, Catalog, Evidence, Risk, Tweak};
use crate::key_rules;
use crate::reg::Data;
use crate::service_rules;
use crate::system::{Real, System};
use crate::undo::{self, Batch, Record, Store};
use crate::val::{self, Val};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    On,
    Off,
    Partial,
    Unknown,
}

/// The restore point around a batch (`restore::SystemRestore` for real; a fake in tests).
pub trait RestorePoint {
    /// Returns the text for `restorePoint` and the sequence number Windows gave, if any.
    fn begin(&mut self, prior: &[i64]) -> (String, Option<i64>);
    fn end(&mut self);
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Failed {
    pub id: String,
    pub message: String,
}

/// The contract's apply result: `{ok, applied[], failed[{id,message}], restorePoint, batchId, message?}`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub ok: bool,
    pub applied: Vec<String>,
    pub failed: Vec<Failed>,
    pub restore_point: Option<String>,
    pub batch_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl Outcome {
    pub fn refused(message: impl Into<String>) -> Self {
        Outcome { ok: false, applied: vec![], failed: vec![], restore_point: None, batch_id: None, message: Some(message.into()) }
    }
}

/// The `tweaks_list` row.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub id: String,
    pub name: String,
    pub category: String,
    pub what: String,
    pub evidence: Evidence,
    pub risk: Option<Risk>,
    pub source: String,
    pub credit: Option<String>,
    pub od_key: Option<String>,
    pub costs: Vec<String>,
    pub expert: bool,
    pub needs_admin: bool,
    pub needs_reboot: bool,
    pub state: State,
    /// Every action in words, for the card's change line and the registry side panel.
    pub steps: Vec<crate::steps::StepView>,
}

/// On when every readable action holds the tweak's value, off when none does. An action this PC lacks, or Windows will not let the app read, is left out.
pub fn detect(t: &Tweak) -> State {
    detect_with(&Real, t)
}

/// `detect` against any `System`.
pub fn detect_with(sys: &dyn System, t: &Tweak) -> State {
    let known: Vec<bool> = t.actions.iter().filter(|a| lacks(sys, a) == Ok(false)).filter_map(|a| Some(a.holds(&sys.read(a).ok()?))).collect();
    match (known.is_empty(), known.iter().all(|&b| b), known.iter().any(|&b| b)) {
        (true, _, _) => State::Unknown,
        (_, true, _) => State::On,
        (_, _, false) => State::Off,
        _ => State::Partial,
    }
}

/// Every tweak on this PC with its live state, proven first (catalog order otherwise). Read-only, unelevated.
pub fn list() -> Vec<View> {
    list_in(catalog::load())
}

/// `list` for a given catalog.
pub fn list_in(cat: &Catalog) -> Vec<View> {
    crate::sys::forget_tasks(); // one fresh read of every scheduled task for this refresh
    let states: Vec<State> = std::thread::scope(|s| {
        let jobs: Vec<_> = cat.tweaks.chunks(16).map(|c| s.spawn(move || c.iter().map(detect).collect::<Vec<_>>())).collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
    });
    let mut v: Vec<View> = cat.tweaks.iter().zip(states).map(|(t, state)| view(t, state)).collect();
    v.sort_by_key(|x| x.evidence == Evidence::Unproven);
    v
}

/// One `tweaks_list` row for a tweak in a known state.
pub fn view(t: &Tweak, state: State) -> View {
    View {
        id: t.id.clone(),
        name: t.name.clone(),
        category: t.category.clone(),
        what: t.what.clone(),
        evidence: t.evidence,
        risk: t.risk,
        source: t.source.clone(),
        credit: t.credit.clone(),
        od_key: t.od_key.clone(),
        costs: t.costs.clone(),
        expert: t.expert,
        needs_admin: t.needs_admin(),
        needs_reboot: t.reboot(),
        state,
        steps: crate::steps::steps(t),
    }
}

struct Step<'a> {
    tweak: &'a Tweak,
    on: bool,
    writes: Vec<(usize, Val)>,
}

/// Whether the thing an action changes is not on this PC: a task that is not registered, or an
/// edit-only registry value (`key_rules`) that is not there.
fn lacks(sys: &dyn System, a: &Action) -> Result<bool, String> {
    match a {
        Action::Task { path, .. } => Ok(!sys.task_exists(path)?),
        Action::Reg { key, .. } if key_rules::edit_only(key) => Ok(sys.read(a)? == Val::Reg(Data::Absent)),
        _ => Ok(false),
    }
}

/// On: every action's target, except things this PC lacks (services, tasks) or services that sit lower than the target (a tweak never raises a start type).
fn on_writes(sys: &dyn System, t: &Tweak) -> Result<Vec<(usize, Val)>, String> {
    let mut out = vec![];
    for (i, a) in t.actions.iter().enumerate() {
        if lacks(sys, a)? {
            continue;
        }
        let target = a.target(true)?;
        if let (Action::Service { name, .. }, Val::Start(want)) = (a, &target) {
            match sys.service_start(name)? {
                None => continue,
                Some(now) if service_rules::raises(now, *want) => continue,
                Some(_) => {}
            }
        }
        out.push((i, target));
    }
    Ok(out)
}

/// The newest record of an action from a batch that turned the tweak on, or the oldest record at all.
fn record<'b>(history: &'b [Batch], id: &str, idx: usize, newest_on: bool) -> Option<&'b Record> {
    let find = |b: &'b Batch| b.records.iter().find(|r| r.id == id && r.action == idx);
    if newest_on {
        history.iter().rev().filter(|b| b.on.iter().any(|x| x == id)).find_map(find)
    } else {
        history.iter().find_map(find)
    }
}

/// Off: the value recorded before the latest batch that turned it on; else Windows' default, but
/// only where the tweak's own value is in place (a value Harry set himself is left alone).
fn off_writes(sys: &dyn System, t: &Tweak, history: &[Batch]) -> Result<Vec<(usize, Val)>, String> {
    let mut out = vec![];
    for (i, a) in t.actions.iter().enumerate() {
        if lacks(sys, a)? {
            continue;
        }
        let on = a.target(true)?;
        let recorded = record(history, &t.id, i, true).and_then(|r| val::from_json(a, &r.old).ok()).filter(|v| *v != on);
        match recorded {
            Some(v) => out.push((i, v)),
            None if sys.read(a)? == on => out.push((i, a.target(false)?)),
            None => {}
        }
    }
    Ok(out)
}

fn now() -> (u64, u128) {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    (d.as_secs(), d.as_nanos())
}

/// Applies the `on` tweaks and reverts the `off` ones. Ids not in the catalog refuse the batch.
pub fn apply(cat: &Catalog, store: &Store, on: &[String], off: &[String], rp: &mut dyn RestorePoint) -> Outcome {
    apply_with(&Real, cat, store, on, off, rp)
}

/// `apply` against any `System`.
pub fn apply_with(sys: &dyn System, cat: &Catalog, store: &Store, on: &[String], off: &[String], rp: &mut dyn RestorePoint) -> Outcome {
    if let Some(bad) = on.iter().chain(off).find(|id| cat.find(id).is_none()) {
        return Outcome::refused(format!("unknown tweak id: {bad}"));
    }
    if let Some(both) = on.iter().find(|id| off.contains(id)) {
        return Outcome::refused(format!("{both} is both on and off"));
    }
    let history = undo::valid_batches(cat, store);
    let mut steps = vec![];
    let mut failed = vec![];
    for (id, want) in on.iter().map(|i| (i, true)).chain(off.iter().map(|i| (i, false))) {
        let Some(t) = cat.find(id) else { continue };
        let writes = if want { on_writes(sys, t) } else { off_writes(sys, t, &history) };
        match writes {
            Ok(writes) if want && writes.is_empty() => {}
            Ok(writes) => steps.push(Step { tweak: t, on: want, writes }),
            Err(message) => failed.push(Failed { id: id.clone(), message }),
        }
    }
    run(sys, store, &history, steps, failed, false, rp)
}

/// Puts back the first value ever recorded for every action Supercharger has written.
pub fn undo_all(cat: &Catalog, store: &Store, rp: &mut dyn RestorePoint) -> Outcome {
    undo_all_with(&Real, cat, store, rp)
}

/// `undo_all` against any `System`.
pub fn undo_all_with(sys: &dyn System, cat: &Catalog, store: &Store, rp: &mut dyn RestorePoint) -> Outcome {
    let history = undo::valid_batches(cat, store);
    let mut steps = vec![];
    for t in &cat.tweaks {
        let writes: Vec<(usize, Val)> = (0..t.actions.len())
            .filter_map(|i| record(&history, &t.id, i, false).and_then(|r| val::from_json(&t.actions[i], &r.old).ok()).map(|v| (i, v)))
            .collect();
        if !writes.is_empty() {
            steps.push(Step { tweak: t, on: false, writes });
        }
    }
    if steps.is_empty() {
        return Outcome { ok: true, ..Outcome::refused("nothing to undo") };
    }
    run(sys, store, &history, steps, vec![], true, rp)
}

fn records(ready: &[(Step, Vec<Val>)], keep: &dyn Fn(&str) -> bool, left: &[(String, usize)]) -> Vec<Record> {
    ready
        .iter()
        .filter(|(s, _)| keep(&s.tweak.id))
        .flat_map(|(s, olds)| {
            s.writes
                .iter()
                .zip(olds)
                .filter(|((i, _), _)| !left.iter().any(|(id, a)| id == &s.tweak.id && a == i))
                .map(|((i, _), old)| Record { id: s.tweak.id.clone(), action: *i, key: s.tweak.actions[*i].key(), old: old.to_json() })
        })
        .collect()
}

/// A tweak that failed: the first error, and the actions whose put-back also failed (they stay
/// changed, so the batch keeps their undo records).
struct StepFailure {
    message: String,
    stuck: Vec<usize>,
}

/// Writes one tweak; on a failure puts back what it already wrote. A best-effort tweak leaves a
/// refused action alone instead and returns the action indexes and messages it left.
fn write_step(sys: &dyn System, s: &Step, olds: &[Val]) -> Result<Vec<(usize, String)>, StepFailure> {
    let mut left = vec![];
    let mut wrote = 0;
    for (n, ((i, target), old)) in s.writes.iter().zip(olds).enumerate() {
        if target == old {
            continue;
        }
        match sys.write(&s.tweak.actions[*i], &target.in_plan_of(old)) {
            Ok(()) => wrote += 1,
            Err(e) if s.tweak.best_effort => left.push((*i, e)),
            Err(e) => {
                let mut stuck = vec![];
                let mut why = vec![];
                for ((j, _), back) in s.writes.iter().zip(olds).take(n) {
                    if let Err(e) = sys.write(&s.tweak.actions[*j], back) {
                        stuck.push(*j);
                        why.push(format!("{}: {e}", s.tweak.actions[*j].key()));
                    }
                }
                let message = if why.is_empty() { e } else { format!("{e}; and {} could not be put back, so it stays changed (Undo all restores it): {}", why.len(), why.join("; ")) };
                return Err(StepFailure { message, stuck });
            }
        }
    }
    match (wrote, left.first()) {
        (0, Some((_, e))) => Err(StepFailure { message: format!("Windows refused every change: {e}"), stuck: vec![] }),
        _ => Ok(left),
    }
}

/// One line naming what a best-effort tweak left alone.
fn left_note(left: &[(String, usize)], ready: &[(Step, Vec<Val>)]) -> Option<String> {
    let keys: Vec<String> = left.iter().filter_map(|(id, i)| ready.iter().find(|(s, _)| &s.tweak.id == id).map(|(s, _)| s.tweak.actions[*i].key())).collect();
    (!keys.is_empty()).then(|| format!("Windows refused {} change{} and they were left alone: {}", keys.len(), if keys.len() == 1 { "" } else { "s" }, keys.join(", ")))
}

fn run(sys: &dyn System, store: &Store, history: &[Batch], steps: Vec<Step>, mut failed: Vec<Failed>, undo_all: bool, rp: &mut dyn RestorePoint) -> Outcome {
    // Read every old value first; a value of another type is never overwritten.
    let mut ready: Vec<(Step, Vec<Val>)> = vec![];
    for s in steps {
        let olds: Result<Vec<Val>, String> = s
            .writes
            .iter()
            .map(|(i, _)| {
                let a = &s.tweak.actions[*i];
                val::from_json(a, &sys.read(a)?.to_json()).map_err(|_| format!("{} holds a value of another type; left alone", a.key()))
            })
            .collect();
        match olds {
            Ok(olds) => ready.push((s, olds)),
            Err(message) => failed.push(Failed { id: s.tweak.id.clone(), message }),
        }
    }
    if ready.is_empty() {
        return Outcome { ok: failed.is_empty(), failed, ..Outcome::refused("nothing to change") };
    }
    let prior: Vec<i64> = history.iter().filter_map(|b| b.restore_seq).collect();
    let (restore_point, restore_seq) = rp.begin(&prior);
    let (t, mut n) = now();
    while store.exists(&format!("b{n}")) {
        n += 1;
    }
    let mut batch = Batch {
        batch_id: format!("b{n}"),
        t,
        // Listed before any write, so a crash mid-batch still leaves records a single revert can find.
        on: ready.iter().filter(|(s, _)| s.on).map(|(s, _)| s.tweak.id.clone()).collect(),
        off: ready.iter().filter(|(s, _)| !s.on).map(|(s, _)| s.tweak.id.clone()).collect(),
        undo_all,
        restore_point: Some(restore_point.clone()),
        restore_seq,
        records: records(&ready, &|_| true, &[]),
    };
    if let Err(e) = store.save(&batch) {
        rp.end();
        return Outcome { failed, restore_point: Some(restore_point), ..Outcome::refused(format!("{e}; nothing was changed")) };
    }
    let mut applied = vec![];
    let mut left: Vec<(String, usize)> = vec![];
    let mut stuck: Vec<(String, usize)> = vec![];
    for (s, olds) in &ready {
        match write_step(sys, s, olds) {
            Ok(l) => {
                applied.push(s.tweak.id.clone());
                left.extend(l.into_iter().map(|(i, _)| (s.tweak.id.clone(), i)));
            }
            Err(f) => {
                stuck.extend(f.stuck.into_iter().map(|i| (s.tweak.id.clone(), i)));
                failed.push(Failed { id: s.tweak.id.clone(), message: f.message });
            }
        }
    }
    rp.end();
    let done = |id: &str| applied.iter().any(|a| a == id);
    batch.records = records(&ready, &done, &left);
    batch.records.extend(records(&ready, &|id| !done(id), &[]).into_iter().filter(|r| stuck.iter().any(|(id, i)| *id == r.id && *i == r.action)));
    batch.on = ready.iter().filter(|(s, _)| s.on && done(&s.tweak.id)).map(|(s, _)| s.tweak.id.clone()).collect();
    batch.off = ready.iter().filter(|(s, _)| !s.on && done(&s.tweak.id)).map(|(s, _)| s.tweak.id.clone()).collect();
    let saved = if applied.is_empty() && stuck.is_empty() {
        store.remove(&batch.batch_id);
        Ok(())
    } else {
        store.save(&batch)
    };
    let ok = failed.is_empty() && saved.is_ok();
    let message = saved.err().or_else(|| left_note(&left, &ready));
    Outcome { ok, applied, failed, restore_point: Some(restore_point), batch_id: Some(batch.batch_id), message }
}
