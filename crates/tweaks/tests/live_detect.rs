//! Read-only: detects every catalog tweak on this PC, unelevated, and prints counts by state.
//! Run with `cargo test -p supercharge-tweaks --test live_detect -- --nocapture`.

use std::collections::BTreeMap;
use supercharge_tweaks::{catalog, engine};

#[test]
fn live_detect_over_the_whole_catalog() {
    let started = std::time::Instant::now();
    let list = engine::list();
    assert_eq!(list.len(), catalog::load().tweaks.len());
    let mut by_state: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_cat: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for v in &list {
        let s = serde_json::to_value(v.state).unwrap().as_str().unwrap().to_string();
        *by_state.entry(s.clone()).or_default() += 1;
        *by_cat.entry(v.category.clone()).or_default().entry(s).or_default() += 1;
    }
    println!("live detect: {} tweaks in {} ms: {by_state:?}", list.len(), started.elapsed().as_millis());
    for (c, m) in by_cat {
        println!("  {c}: {m:?}");
    }
    let unknown: Vec<_> = list.iter().filter(|v| v.state == engine::State::Unknown).map(|v| v.id.as_str()).collect();
    println!("  unknown: {unknown:?}");

    // The 12 scheduled-task tweaks must read on a normal account (audit supercharger-quality-1):
    // the task list comes from `schtasks`, not from a registry key that needs admin.
    let task_states: Vec<_> = list.iter().filter(|v| v.id.starts_with("task-")).map(|v| (v.id.as_str(), v.state)).collect();
    println!("  task tweaks: {task_states:?}");
    let tasks_unknown: Vec<_> = unknown.iter().filter(|id| id.starts_with("task-")).collect();
    assert!(tasks_unknown.is_empty(), "task tweaks that cannot be read: {tasks_unknown:?}");
}
