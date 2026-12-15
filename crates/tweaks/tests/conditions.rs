//! S1-S3: a tweak's `when` decides whether this PC lists and applies it. Machines are built by
//! hand; the only registry reads are of a missing `HKCU\Software\SuperchargerTest` value.

use serde_json::json;
use supercharge_tweaks::adapter::{Adapter, Vendor};
use supercharge_tweaks::catalog::{self, Catalog};
use supercharge_tweaks::engine::{self, RestorePoint};
use supercharge_tweaks::machine::Machine;
use supercharge_tweaks::undo::Store;

fn tweak(id: &str, when: Option<serde_json::Value>) -> serde_json::Value {
    let mut t = json!({
        "id": id, "name": id, "category": "Windows", "what": "test", "evidence": "proven", "source": "https://example.com", "costs": [],
        "actions": [{"kind": "reg", "key": r"HKCU\Software\SuperchargerTest\conditions", "value": "V", "type": "dword", "on": 1, "off": null}]
    });
    if let Some(w) = when {
        t["when"] = w;
    }
    t
}

fn parse(tweaks: Vec<serde_json::Value>) -> Catalog {
    catalog::parse(&[&json!(tweaks).to_string()]).unwrap()
}

fn machine(build: u32, gpus: &[Vendor]) -> Machine {
    let adapters = gpus.iter().enumerate().map(|(i, v)| Adapter { index: format!("{i:04}"), vendor: Some(*v) }).collect();
    Machine { build, adapters, ..Machine::default() }
}

fn listed(cat: &Catalog, m: &Machine) -> Vec<String> {
    engine::list_in(&cat.for_machine(m)).into_iter().map(|v| v.id).collect()
}

#[test]
fn s1_hides_tweak_for_other_gpu_vendor() {
    let cat = parse(vec![tweak("green", Some(json!({"gpu": "nvidia"})))]);
    assert!(listed(&cat, &machine(26100, &[Vendor::Amd])).is_empty());
    assert!(listed(&cat, &machine(26100, &[])).is_empty(), "no adapter at all");
    assert_eq!(listed(&cat, &machine(26100, &[Vendor::Intel, Vendor::Nvidia])), ["green"], "any adapter of the vendor is enough");
}

#[test]
fn s2_hides_tweak_below_min_build_and_above_max_build() {
    let cat = parse(vec![tweak("eleven", Some(json!({"minBuild": 22000}))), tweak("ten", Some(json!({"maxBuild": 21999})))]);
    assert_eq!(listed(&cat, &machine(19045, &[])), ["ten"]);
    assert_eq!(listed(&cat, &machine(22000, &[])), ["eleven"]);
    assert_eq!(listed(&cat, &machine(26100, &[])), ["eleven"]);
}

#[test]
fn s3_a_tweak_without_when_shows_on_any_machine() {
    let cat = parse(vec![tweak("plain", None)]);
    for m in [machine(19045, &[]), machine(26100, &[Vendor::Amd]), Machine::default()] {
        assert_eq!(listed(&cat, &m), ["plain"]);
    }
    let full = catalog::all();
    let shown = full.for_machine(&Machine { ram_kb: 32 * 1024 * 1024, ..Machine::default() });
    let plain = full.tweaks.iter().filter(|t| t.when.is_none()).count();
    assert_eq!(shown.tweaks.iter().filter(|t| t.when.is_none()).count(), plain, "every existing tweak survives an empty machine");
}

#[test]
fn a_hidden_tweak_is_refused_by_apply() {
    struct NoRestore;
    impl RestorePoint for NoRestore {
        fn begin(&mut self, _: &[i64]) -> (String, Option<i64>) {
            ("skipped: test".into(), None)
        }
        fn end(&mut self) {}
    }
    let cat = parse(vec![tweak("green", Some(json!({"gpu": "nvidia"})))]).for_machine(&machine(26100, &[Vendor::Amd]));
    let store = Store::at(std::env::temp_dir().join(format!("supercharger-cond-test-{}", std::process::id())));
    let out = engine::apply(&cat, &store, &["green".to_string()], &[], &mut NoRestore);
    assert!(!out.ok && out.applied.is_empty() && out.message.as_deref().is_some_and(|m| m.contains("green")), "{out:?}");
}

#[test]
fn an_unknown_when_field_is_refused() {
    let t = tweak("x", Some(json!({"gpu": "nvidia", "moon": "full"})));
    assert!(catalog::parse(&[&json!([t]).to_string()]).is_err());
}

fn with_services(names: &[&str]) -> Machine {
    Machine { build: 26100, services: names.iter().map(|s| s.to_string()).collect(), ..Machine::default() }
}

#[test]
fn any_service_needs_one_of_the_named_services_installed() {
    let cat = parse(vec![tweak("svc", Some(json!({"anyService": ["DcpSvc", "DiagHub"]})))]);
    assert_eq!(listed(&cat, &with_services(&["diaghub", "other"])), ["svc"], "one is enough, and names ignore case");
    assert!(listed(&cat, &with_services(&["other"])).is_empty());
    assert!(listed(&cat, &Machine::default()).is_empty(), "no service list at all");
}

#[test]
fn the_data_services_tweak_is_hidden_on_a_pc_with_neither_service() {
    let id = "svc-telemetry-extra-off";
    let shown = |m: &Machine| catalog::all().for_machine(m).tweaks.iter().any(|t| t.id == id);
    assert!(!shown(&with_services(&["diagtrack"])));
    assert!(shown(&with_services(&["dcpsvc"])));
    assert!(shown(&with_services(&["diagnosticshub.standardcollector.service"])));
}

#[test]
fn copilot_off_is_listed_on_windows_10_21h2_and_later() {
    let shown = |build: u32| catalog::all().for_machine(&machine(build, &[])).tweaks.iter().any(|t| t.id == "copilot-off");
    assert!(shown(19044) && shown(19045) && shown(26100));
    assert!(!shown(19043), "21H1 and older never had Windows Copilot");
}
