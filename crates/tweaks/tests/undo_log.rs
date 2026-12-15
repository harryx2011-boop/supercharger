//! The undo log keeps a batch when only some of its records went stale after a catalog change, and
//! writes a batch file in one step. A plain folder in the temp dir; no registry, service or task.

use serde_json::json;
use supercharge_tweaks::catalog::{self, Catalog};
use supercharge_tweaks::undo::{self, Batch, Store};

fn catalog_with(ids: &[&str]) -> Catalog {
    let t = |id: &str| {
        json!({"id": id, "name": id, "category": "Windows", "what": "w", "evidence": "proven", "source": "https://example.com", "costs": [],
            "actions": [{"kind": "reg", "key": format!(r"HKCU\Software\SuperchargerTest\log\{id}"), "value": "V", "type": "dword", "on": 1, "off": null}]})
    };
    catalog::parse(&[&json!(ids.iter().map(|i| t(i)).collect::<Vec<_>>()).to_string()]).unwrap()
}

fn store(name: &str) -> Store {
    let dir = std::env::temp_dir().join(format!("supercharger-undolog-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Store::at(dir)
}

fn record(id: &str, key_of: &str) -> serde_json::Value {
    json!({"id": id, "action": 0, "key": format!(r"HKCU\Software\SuperchargerTest\log\{key_of}\V"), "old": null})
}

fn batch(on: &[&str], records: Vec<serde_json::Value>) -> Batch {
    serde_json::from_value(json!({"batchId": "b1", "t": 1, "on": on, "off": [], "restorePoint": "created", "records": records})).unwrap()
}

#[test]
fn s1_one_stale_record_drops_that_record_and_keeps_the_batch() {
    let (cat, store) = (catalog_with(&["a", "b"]), store("s1"));
    // "a" was renamed in the catalog: its record key no longer matches. "b" is intact.
    store.save(&batch(&["a", "b"], vec![record("a", "old-name"), record("b", "b")])).unwrap();
    let kept = undo::valid_batches(&cat, &store);
    assert_eq!(kept.len(), 1, "the batch stays in History and Undo all");
    assert_eq!(kept[0].records.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["b"], "only the stale record is dropped");
    assert_eq!(undo::history(&cat, &store).len(), 1);
}

#[test]
fn s2_a_tweak_removed_from_the_catalog_is_dropped_from_the_batch_not_the_whole_batch() {
    let (cat, store) = (catalog_with(&["b"]), store("s2"));
    store.save(&batch(&["gone", "b"], vec![record("gone", "gone"), record("b", "b")])).unwrap();
    let kept = undo::valid_batches(&cat, &store);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].on, ["b"]);
    assert_eq!(kept[0].records.len(), 1);
}

#[test]
fn s3_saving_a_batch_leaves_one_finished_file_and_no_temp_file() {
    let store = store("s3");
    store.save(&batch(&["b"], vec![])).unwrap();
    store.save(&batch(&["b"], vec![])).unwrap();
    let names = |d: &std::path::Path| std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect::<Vec<_>>();
    let dir = std::env::temp_dir().join(format!("supercharger-undolog-s3-{}", std::process::id()));
    assert_eq!(names(&dir), ["b1.json"]);
    assert_eq!(store.batches().len(), 1);
}
