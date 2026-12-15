//! Detect / apply / revert / undo-all against real registry values, but only under
//! HKCU\Software\SuperchargerTest (created and deleted here), with a fake restore point and an
//! undo folder in the temp dir. Nothing else on the machine is touched.

use serde_json::json;
use supercharge_tweaks::catalog::{self, Catalog};
use supercharge_tweaks::engine::{self, RestorePoint, State};
use supercharge_tweaks::reg::{self, Data};
use supercharge_tweaks::undo::{self, Store};

struct FakeRestore(Vec<&'static str>);
impl RestorePoint for FakeRestore {
    fn begin(&mut self, _prior: &[i64]) -> (String, Option<i64>) {
        self.0.push("begin");
        ("skipped: test".into(), None)
    }
    fn end(&mut self) {
        self.0.push("end");
    }
}

fn test_catalog(sub: &str) -> Catalog {
    let k = format!(r"HKCU\Software\SuperchargerTest\{sub}");
    let t = |id: &str, actions: serde_json::Value| {
        json!({"id": id, "name": id, "category": "Windows", "what": "test", "evidence": "proven", "source": "https://example.com", "costs": [], "actions": actions})
    };
    let body = json!([
        t("two", json!([
            {"kind": "reg", "key": k, "value": "Num", "type": "dword", "on": 1, "off": null},
            {"kind": "reg", "key": k, "value": "Text", "type": "sz", "on": "fast", "off": null}
        ])),
        t("custom", json!([{"kind": "reg", "key": k, "value": "Custom", "type": "dword", "on": 0, "off": 5}])),
        t("typed", json!([{"kind": "reg", "key": format!(r"{k}\Deep"), "value": "Q", "type": "qword", "on": 9, "off": null}])),
    ]);
    catalog::parse(&[&body.to_string()]).unwrap()
}

fn store(sub: &str) -> Store {
    let dir = std::env::temp_dir().join(format!("supercharger-undo-test-{sub}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Store::at(dir)
}

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn val(sub: &str, name: &str) -> Data {
    reg::read(&format!(r"HKCU\Software\SuperchargerTest\{sub}"), name).unwrap()
}

#[test]
fn detect_apply_revert_and_undo_all_round_trip() {
    let sub = "roundtrip";
    reg::delete_test_key(sub).unwrap();
    let (cat, store) = (test_catalog(sub), store(sub));
    let key = format!(r"HKCU\Software\SuperchargerTest\{sub}");
    reg::write(&key, "Custom", &Data::Dword(7)).unwrap();
    let state = |id: &str| engine::detect(cat.find(id).unwrap());
    assert_eq!((state("two"), state("custom"), state("typed")), (State::Off, State::Off, State::Off));

    let mut rp = FakeRestore(vec![]);
    let out = engine::apply(&cat, &store, &ids(&["two", "custom", "typed"]), &[], &mut rp);
    assert!(out.ok, "{out:?}");
    assert_eq!(out.applied, ["two", "custom", "typed"]);
    assert_eq!(rp.0, ["begin", "end"]);
    assert_eq!(out.restore_point.as_deref(), Some("skipped: test"));
    assert_eq!((state("two"), state("custom"), state("typed")), (State::On, State::On, State::On));
    assert_eq!(val(sub, "Text"), Data::Sz("fast".into()));

    // Half-applied by hand reads as partial.
    reg::write(&key, "Text", &Data::Absent).unwrap();
    assert_eq!(state("two"), State::Partial);
    reg::write(&key, "Text", &Data::Sz("fast".into())).unwrap();

    // Off writes back what was there before: absent for "two", Harry's own 7 for "custom".
    let out = engine::apply(&cat, &store, &[], &ids(&["two", "custom"]), &mut rp);
    assert!(out.ok, "{out:?}");
    assert_eq!(val(sub, "Num"), Data::Absent);
    assert_eq!(val(sub, "Custom"), Data::Dword(7));
    assert_eq!((state("two"), state("custom"), state("typed")), (State::Off, State::Off, State::On));

    // Undo all puts back the first recorded value of everything ever touched.
    engine::apply(&cat, &store, &ids(&["custom"]), &[], &mut rp);
    let out = engine::undo_all(&cat, &store, &mut rp);
    assert!(out.ok, "{out:?}");
    assert_eq!(val(sub, "Custom"), Data::Dword(7));
    assert_eq!(reg::read(&format!(r"{key}\Deep"), "Q").unwrap(), Data::Absent);

    let history = undo::history(&cat, &store);
    assert_eq!(history.len(), 4, "{history:?}");
    assert!(history[0].t >= history[3].t, "newest first");
    assert_eq!(history[3].on, ["two", "custom", "typed"]);
    reg::delete_test_key(sub).unwrap();
}

#[test]
fn a_value_of_the_wrong_type_is_left_alone_and_the_tweak_fails() {
    let sub = "wrongtype";
    reg::delete_test_key(sub).unwrap();
    let (cat, store) = (test_catalog(sub), store(sub));
    let key = format!(r"HKCU\Software\SuperchargerTest\{sub}");
    reg::write(&key, "Text", &Data::Dword(3)).unwrap();
    let out = engine::apply(&cat, &store, &ids(&["two", "custom"]), &[], &mut FakeRestore(vec![]));
    assert!(!out.ok);
    assert_eq!(out.applied, ["custom"]);
    assert_eq!(out.failed.len(), 1);
    assert_eq!(out.failed[0].id, "two");
    assert_eq!(val(sub, "Num"), Data::Absent, "nothing of the failed tweak was written");
    assert_eq!(val(sub, "Text"), Data::Dword(3));
    reg::delete_test_key(sub).unwrap();
}

#[test]
fn unknown_ids_apply_nothing() {
    let sub = "unknown";
    let (cat, store) = (test_catalog(sub), store(sub));
    let mut rp = FakeRestore(vec![]);
    let out = engine::apply(&cat, &store, &ids(&["two", "rm-rf"]), &[], &mut rp);
    assert!(!out.ok && out.applied.is_empty() && out.message.as_deref().is_some_and(|m| m.contains("rm-rf")), "{out:?}");
    assert!(rp.0.is_empty(), "no restore point for a refused batch");
    let out = engine::apply(&cat, &store, &ids(&["two"]), &ids(&["two"]), &mut rp);
    assert!(!out.ok, "on and off at once");
}

#[test]
fn the_undo_log_rejects_records_for_keys_outside_the_tweak() {
    let cat = test_catalog("validate");
    let key = r"HKCU\Software\SuperchargerTest\validate\Num";
    let batch = |id: &str, action: usize, key: &str, old: serde_json::Value| {
        serde_json::from_value::<undo::Batch>(json!({
            "batchId": "b1", "t": 1, "on": [id], "off": [], "restorePoint": null,
            "records": [{"id": id, "action": action, "key": key, "old": old}]
        }))
        .unwrap()
    };
    assert_eq!(undo::validate(&cat, &batch("two", 0, key, json!(3))), Ok(()));
    assert_eq!(undo::validate(&cat, &batch("two", 0, key, json!(null))), Ok(()));
    for (b, why) in [
        (batch("two", 0, r"HKLM\SYSTEM\CurrentControlSet\Services\Evil\ImagePath", json!(3)), "foreign key"),
        (batch("evil", 0, key, json!(3)), "unknown tweak"),
        (batch("two", 9, key, json!(3)), "action out of range"),
        (batch("two", 0, key, json!("cmd.exe")), "string into a dword"),
        (batch("two", 0, key, json!(1u64 << 40)), "too big for a dword"),
    ] {
        assert!(undo::validate(&cat, &b).is_err(), "{why}");
    }
}
