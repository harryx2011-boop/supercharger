//! S9: a value of `"{ramKb}"` is this PC's installed RAM in KB, filled in when the catalog is
//! built for the machine.

use serde_json::json;
use supercharge_tweaks::catalog::{self, Catalog};
use supercharge_tweaks::machine::Machine;
use supercharge_tweaks::reg::Data;
use supercharge_tweaks::val::Val;

fn threshold() -> Catalog {
    let t = json!([{
        "id": "svchost", "name": "s", "category": "Windows", "what": "w", "evidence": "unproven", "source": "https://example.com", "costs": [],
        "actions": [{"kind": "reg", "key": r"HKCU\Software\SuperchargerTest\computed", "value": "Threshold", "type": "dword", "on": "{ramKb}", "off": null}]
    }]);
    catalog::parse(&[&t.to_string()]).unwrap()
}

const GIB_32_IN_KB: u64 = 32 * 1024 * 1024;

#[test]
fn s9_ram_kb_resolves_to_the_installed_memory() {
    let view = threshold().for_machine(&Machine { ram_kb: GIB_32_IN_KB, ..Machine::default() });
    assert_eq!(view.tweaks[0].actions[0].target(true), Ok(Val::Reg(Data::Dword(33_554_432))));
    assert_eq!(view.tweaks[0].actions[0].target(false), Ok(Val::Reg(Data::Absent)), "off still deletes the value");
}

#[test]
fn a_pc_whose_ram_is_unknown_does_not_get_the_tweak() {
    assert!(threshold().for_machine(&Machine::default()).tweaks.is_empty());
}

#[test]
fn more_ram_than_a_dword_holds_does_not_get_the_tweak() {
    assert!(threshold().for_machine(&Machine { ram_kb: u64::from(u32::MAX) + 1, ..Machine::default() }).tweaks.is_empty());
}

#[test]
fn the_placeholder_is_only_for_dwords_and_qwords() {
    let t = json!([{
        "id": "x", "name": "s", "category": "Windows", "what": "w", "evidence": "unproven", "source": "https://example.com", "costs": [],
        "actions": [{"kind": "reg", "key": r"HKCU\Software\A", "value": "V", "type": "sz", "on": "{ramKb}", "off": null}]
    }]);
    let cat = catalog::parse(&[&t.to_string()]).unwrap();
    let shown = cat.for_machine(&Machine { ram_kb: GIB_32_IN_KB, ..Machine::default() });
    assert_eq!(shown.tweaks[0].actions[0].target(true), Ok(Val::Reg(Data::Sz("{ramKb}".into()))), "a string value stays a string");
}
