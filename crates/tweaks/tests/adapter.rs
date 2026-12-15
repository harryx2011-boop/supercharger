//! S4-S5: which vendor an adapter is, and how `{display-adapter}` becomes the concrete class key.

use serde_json::json;
use supercharge_tweaks::adapter::{self, Adapter, Vendor};
use supercharge_tweaks::catalog::{self, Catalog};
use supercharge_tweaks::machine::Machine;

#[test]
fn s4_vendor_comes_from_the_pci_vendor_id() {
    assert_eq!(adapter::vendor_of(r"pci\ven_10de&dev_2684"), Some(Vendor::Nvidia));
    assert_eq!(adapter::vendor_of(r"PCI\VEN_1002&DEV_73BF&SUBSYS_0E3A1002"), Some(Vendor::Amd));
    assert_eq!(adapter::vendor_of(r"PCI\VEN_8086&DEV_46A6"), Some(Vendor::Intel));
    for other in [r"pci\ven_1414&dev_008c", r"root\basicdisplay", r"pci\ven_10d", "", "ven_"] {
        assert_eq!(adapter::vendor_of(other), None, "{other}");
    }
}

fn nvidia_tweak(key: &str, when: serde_json::Value) -> Catalog {
    let t = json!([{
        "id": "pstate", "name": "p", "category": "Gaming", "what": "w", "evidence": "unproven", "source": "https://example.com", "costs": [], "expert": true,
        "when": when,
        "actions": [{"kind": "reg", "key": key, "value": "DisableDynamicPstate", "type": "dword", "on": 1, "off": null}]
    }]);
    catalog::parse(&[&t.to_string()]).unwrap()
}

fn adapters(list: &[(&str, Option<Vendor>)]) -> Machine {
    Machine { adapters: list.iter().map(|(i, v)| Adapter { index: i.to_string(), vendor: *v }).collect(), ..Machine::default() }
}

const CLASS: &str = r"HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

#[test]
fn s5_the_placeholder_expands_to_the_adapter_of_the_tweaks_vendor() {
    let cat = nvidia_tweak("{display-adapter}", json!({"gpu": "nvidia"}));
    let m = adapters(&[("0000", Some(Vendor::Intel)), ("0001", Some(Vendor::Nvidia))]);
    let view = cat.for_machine(&m);
    let keys: Vec<String> = view.tweaks[0].actions.iter().map(|a| a.key()).collect();
    assert_eq!(keys, [format!(r"{CLASS}\0001\DisableDynamicPstate")]);
}

#[test]
fn every_adapter_of_the_vendor_gets_its_own_action() {
    let cat = nvidia_tweak("{display-adapter}", json!({"gpu": "nvidia"}));
    let m = adapters(&[("0000", Some(Vendor::Nvidia)), ("0001", None), ("0002", Some(Vendor::Nvidia))]);
    let keys: Vec<String> = cat.for_machine(&m).tweaks[0].actions.iter().map(|a| a.key()).collect();
    assert_eq!(keys, [format!(r"{CLASS}\0000\DisableDynamicPstate"), format!(r"{CLASS}\0002\DisableDynamicPstate")]);
}

#[test]
fn the_placeholder_needs_a_gpu_condition() {
    let t = |when: serde_json::Value| catalog::parse(&[&json!([{
        "id": "p", "name": "p", "category": "Gaming", "what": "w", "evidence": "unproven", "source": "https://example.com", "costs": [], "when": when,
        "actions": [{"kind": "reg", "key": "{display-adapter}", "value": "V", "type": "dword", "on": 1, "off": null}]
    }])
    .to_string()]);
    assert!(t(json!({"minBuild": 1})).is_err());
    assert!(t(json!({"gpu": "amd"})).is_ok());
}

#[test]
fn the_installed_adapters_read_without_touching_anything() {
    let found = adapter::installed();
    println!("adapters: {found:?}");
    assert!(found.iter().all(|a| a.index.len() == 4 && a.index.chars().all(|c| c.is_ascii_digit())));
}
