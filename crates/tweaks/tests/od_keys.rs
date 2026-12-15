//! Spec v0.5-library-sync, A2: the `odKey` field joins catalog entries to optimizerDuck's History records.

use std::collections::HashSet;
use supercharge_tweaks::catalog;
use supercharge_tweaks::engine::{view, State};
use supercharge_tweaks::od_keys::RELEASE_KEYS;

/// Release keys with no entry yet; A3 ports them and empties this list.
const PENDING_A3: &[&str] = &[];

fn entry(extra: &str) -> String {
    format!(
        r#"[{{"id":"x","name":"X","category":"Windows","what":"w","evidence":"proven","source":"https://e","costs":[]{extra},"actions":[{{"kind":"reg","key":"HKCU\\Software\\A","value":"V","type":"dword","on":1,"off":null}}]}}]"#
    )
}

#[test]
fn the_release_key_list_has_42_unique_keys() {
    assert_eq!(RELEASE_KEYS.len(), 42);
    assert_eq!(RELEASE_KEYS.iter().collect::<HashSet<_>>().len(), 42);
    for base in ["DebugOptimization", "GpuRegistryOptimization"] {
        assert!(!RELEASE_KEYS.contains(&base), "{base} is an abstract base, never a record key");
    }
}

#[test]
fn s1_an_od_key_loads_and_an_entry_without_one_has_none() {
    let with = catalog::parse(&[&entry(r#","odKey":"DisableBackgroundApps""#)]).unwrap();
    assert_eq!(with.tweaks[0].od_key.as_deref(), Some("DisableBackgroundApps"));
    let without = catalog::parse(&[&entry("")]).unwrap();
    assert_eq!(without.tweaks[0].od_key, None);
}

#[test]
fn s2_an_od_key_outside_the_release_keys_is_refused_by_name() {
    let err = catalog::parse(&[&entry(r#","odKey":"DebugOptimization""#)]).unwrap_err();
    assert!(err.contains("tweak x") && err.contains("DebugOptimization"), "{err}");
}

#[test]
fn s3_an_od_key_is_one_non_empty_string() {
    for bad in [r#","odKey":["DisableCopilot","DisableCortana"]"#, r#","odKey":7"#, r#","odKey":"""#] {
        assert!(catalog::parse(&[&entry(bad)]).is_err(), "accepted {bad}");
    }
}

#[test]
fn s4_every_release_key_has_an_entry_except_the_pending_ones() {
    let have: HashSet<&str> = catalog::all().tweaks.iter().filter_map(|t| t.od_key.as_deref()).collect();
    let missing: Vec<&str> = RELEASE_KEYS.iter().copied().filter(|k| !have.contains(k) && !PENDING_A3.contains(k)).collect();
    assert!(missing.is_empty(), "release keys with no entry: {missing:?}");
    for k in PENDING_A3 {
        assert!(!have.contains(k), "{k} has an entry now: remove it from PENDING_A3");
    }
}

#[test]
fn s5_every_optimizerduck_credited_entry_has_an_od_key() {
    let bare: Vec<&str> = catalog::all()
        .tweaks
        .iter()
        .filter(|t| t.credit.as_deref().is_some_and(|c| c.starts_with("optimizerDuck")) && t.od_key.is_none())
        .map(|t| t.id.as_str())
        .collect();
    assert!(bare.is_empty(), "credited entries without odKey: {bare:?}");
}

#[test]
fn s6_the_list_row_carries_od_key_in_camel_case() {
    let cat = catalog::parse(&[&entry(r#","odKey":"DisableCopilot""#)]).unwrap();
    let row = serde_json::to_value(view(&cat.tweaks[0], State::Off)).unwrap();
    assert_eq!(row["odKey"], "DisableCopilot");
    let plain = catalog::parse(&[&entry("")]).unwrap();
    assert_eq!(serde_json::to_value(view(&plain.tweaks[0], State::Off)).unwrap()["odKey"], serde_json::Value::Null);
}
