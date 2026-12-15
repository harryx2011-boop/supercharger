//! The compiled catalog's rules: what the elevated CLI may write is only what these files say.

use std::collections::HashSet;
use supercharge_tweaks::catalog::{self, Action, Evidence, StartType, CATEGORIES};
use supercharge_tweaks::service_rules;

#[test]
fn the_catalog_loads_and_is_hone_sized() {
    let cat = catalog::all();
    assert!(cat.tweaks.len() >= 150, "{} tweaks", cat.tweaks.len());
    for t in &cat.tweaks {
        assert!(!t.actions.is_empty(), "{} has no actions", t.id);
        assert!(!t.name.is_empty() && !t.what.is_empty(), "{}", t.id);
    }
}

#[test]
fn every_id_is_unique_and_plain() {
    let cat = catalog::all();
    let mut seen = HashSet::new();
    for t in &cat.tweaks {
        assert!(seen.insert(t.id.as_str()), "duplicate id {}", t.id);
        assert!(t.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'), "{}", t.id);
    }
}

#[test]
fn every_action_is_a_typed_kind_with_values_that_fit() {
    // load() already validates; this checks validate() agrees on the embedded data.
    assert_eq!(catalog::validate(catalog::all()), Ok(()));
}

#[test]
fn every_tweak_has_a_source_url_and_a_known_category() {
    for t in &catalog::all().tweaks {
        assert!(t.source.starts_with("https://"), "{}: {}", t.id, t.source);
        assert!(CATEGORIES.contains(&t.category.as_str()), "{}: {}", t.id, t.category);
    }
}

#[test]
fn expert_exactly_when_it_lowers_security_or_edits_driver_settings() {
    for t in &catalog::all().tweaks {
        let risky = t.costs.iter().any(|c| c == "Less security" || c == "Edits driver settings");
        assert_eq!(t.expert, risky, "{}: expert={} but costs={:?}", t.id, t.expert, t.costs);
    }
}

#[test]
fn no_two_tweaks_write_the_same_setting() {
    let mut seen = std::collections::HashMap::new();
    for t in &catalog::all().tweaks {
        for a in &t.actions {
            let gpu = t.when.as_ref().and_then(|w| w.gpu);
            if let Some(other) = seen.insert(format!("{:?}|{}", gpu, a.key().to_ascii_lowercase()), t.id.clone()) {
                panic!("{} and {} both write {}", other, t.id, a.key());
            }
        }
    }
}

#[test]
fn every_category_has_tweaks_and_both_evidence_kinds_exist() {
    let cat = catalog::all();
    for c in CATEGORIES {
        assert!(cat.tweaks.iter().any(|t| t.category == c), "no tweaks in {c}");
    }
    assert!(cat.tweaks.iter().any(|t| t.evidence == Evidence::Proven));
    assert!(cat.tweaks.iter().any(|t| t.evidence == Evidence::Unproven));
}

fn one(action: &str) -> String {
    format!(
        r#"[{{"id":"x","name":"X","category":"Windows","what":"w","evidence":"proven","source":"https://e","costs":[],"actions":[{action}]}}]"#
    )
}

#[test]
fn a_bad_entry_is_refused() {
    let ok = r#"{"kind":"reg","key":"HKCU\\Software\\A","value":"V","type":"dword","on":1,"off":null}"#;
    assert!(catalog::parse(&[&one(ok)]).is_ok());
    for bad in [
        r#"{"kind":"cmd","run":"powershell -c evil"}"#,
        r#"{"kind":"reg","key":"HKU\\.DEFAULT\\A","value":"V","type":"dword","on":1,"off":null}"#,
        r#"{"kind":"reg","key":"HKCU\\Software\\A","value":"V","type":"dword","on":"1","off":null}"#,
        r#"{"kind":"reg","key":"HKCU\\Software\\A","value":"V","type":"binary","on":1,"off":null}"#,
        r#"{"kind":"reg","key":"HKCU\\Software\\..\\A","value":"V","type":"dword","on":1,"off":null}"#,
        r#"{"kind":"reg","key":"HKCU\\Software\\A","value":"V","type":"dword","on":1,"off":null,"extra":1}"#,
        r#"{"kind":"service","name":"a b","on":"disabled","off":"manual"}"#,
        r#"{"kind":"task","path":"C:\\evil.xml","on":false}"#,
        r#"{"kind":"power","sub":"not-a-guid","setting":"48e6b7a6-50f5-4782-a5d4-53bb8f07e226","on":0,"off":1}"#,
    ] {
        assert!(catalog::parse(&[&one(bad)]).is_err(), "accepted {bad}");
    }
    assert!(catalog::parse(&[&format!("[{0},{0}]", one(ok).trim_matches(['[', ']']))]).is_err(), "duplicate id");
}

const CREDIT: &str = "optimizerDuck (GPL-3.0), facts only";
const GPU_FILE: &str = include_str!("../catalog/gpu-vendor.json");
const LEAN_FILE: &str = include_str!("../catalog/services-lean.json");

/// Every tweak the optimizerDuck port added or extended.
const PORTED: &[&str] = &[
    "recall-snapshots-off", "silent-app-installs-off", "background-apps-off", "telemetry-minimum", "app-launch-tracking-off",
    "tailored-experiences-off", "consumer-features-off", "widgets-off", "activity-history-off", "location-off", "cortana-off",
    "keyboard-delay-short", "usb-power-recovery-off", "mmcss-always-on", "network-throttling-off", "webdav-size-limit-lifted",
    "svchost-consolidate", "meet-now-hidden", "start-recommended-hidden", "update-pause-max", "help-feedback-off",
    "language-list-hidden", "content-delivery-off", "settings-account-ads-off", "services-lean",
];

#[test]
fn s10_every_ported_entry_has_a_source_and_the_optimizerduck_credit() {
    let cat = catalog::all();
    let gpu = catalog::parse(&[GPU_FILE]).unwrap();
    let ids = PORTED.iter().map(|s| s.to_string()).chain(gpu.tweaks.iter().map(|t| t.id.clone()));
    for id in ids {
        let t = cat.find(&id).unwrap_or_else(|| panic!("{id} is not in the catalog"));
        assert!(t.source.starts_with("https://"), "{id}: {}", t.source);
        assert!(t.credit.as_deref().is_some_and(|c| c.contains(CREDIT)), "{id}: credit {:?}", t.credit);
    }
}

#[test]
fn s10_every_gpu_vendor_entry_is_expert_and_needs_a_gpu() {
    let gpu = catalog::parse(&[GPU_FILE]).unwrap();
    assert!(gpu.tweaks.len() >= 8, "{} gpu tweaks", gpu.tweaks.len());
    for t in &gpu.tweaks {
        assert!(t.expert, "{} is not expert", t.id);
        assert!(t.when.as_ref().is_some_and(|w| w.gpu.is_some()), "{} has no when.gpu", t.id);
        assert!(t.actions.iter().all(|a| matches!(a, Action::Reg { key, .. } if key == "{display-adapter}")), "{}", t.id);
    }
}

#[test]
fn s10_services_lean_sets_only_manual_and_names_no_denied_service() {
    let lean = catalog::parse(&[LEAN_FILE]).unwrap();
    assert_eq!(lean.tweaks.len(), 1);
    let t = &lean.tweaks[0];
    assert_eq!(t.id, "services-lean");
    assert!(t.actions.len() >= 100, "{} services", t.actions.len());
    for a in &t.actions {
        let Action::Service { name, on, .. } = a else { panic!("{} holds a {a:?}", t.id) };
        assert_eq!(*on, StartType::Manual, "{name}");
        assert!(!service_rules::is_denied(name), "{name} is on the deny list");
    }
}

#[test]
fn a_lean_tweak_that_raises_or_names_a_core_service_is_refused() {
    let with = |action: &str| {
        let t = format!(
            r#"[{{"id":"services-lean","name":"l","category":"Windows","what":"w","evidence":"unproven","source":"https://e","costs":[],"actions":[{action}]}}]"#
        );
        catalog::parse(&[&t])
    };
    assert!(with(r#"{"kind":"service","name":"Fax","on":"manual","off":"manual"}"#).is_ok());
    assert!(with(r#"{"kind":"service","name":"Fax","on":"auto","off":"manual"}"#).is_err(), "raising");
    assert!(with(r#"{"kind":"service","name":"Fax","on":"disabled","off":"manual"}"#).is_err(), "disabling");
    assert!(with(r#"{"kind":"service","name":"rpcss","on":"manual","off":"manual"}"#).is_err(), "names compare without case");
}

#[test]
fn the_deny_list_has_no_duplicates() {
    let mut seen = HashSet::new();
    for n in service_rules::LEAN_DENY {
        assert!(seen.insert(n.to_ascii_lowercase()), "{n} twice");
    }
}

#[test]
fn a_tweak_that_writes_a_control_panel_setting_says_it_needs_a_sign_out() {
    // These keys are read at sign-in and nothing broadcasts a change, so Apply must say so (audit supercharger-quality-7).
    for t in &catalog::all().tweaks {
        let control_panel = t.actions.iter().any(|a| matches!(a, Action::Reg { key, .. } if {
            let k = key.to_ascii_lowercase();
            // The language opt-out is a flag apps read on each request, not a setting loaded at sign-in.
            k.starts_with(r"hkcu\control panel") && !k.starts_with(r"hkcu\control panel\international")
        }));
        assert!(!control_panel || t.costs.iter().any(|c| c == "Needs sign-out"), "{} writes HKCU Control Panel but its costs are {:?}", t.id, t.costs);
    }
}

#[test]
fn a_cost_line_names_every_kind_of_service_the_tweak_disables() {
    // svc-xbox-off also disables XboxGipSvc, which Xbox controllers use (audit supercharger-quality-9).
    let t = catalog::all().find("svc-xbox-off").expect("Xbox services tweak");
    assert!(t.actions.iter().any(|a| matches!(a, Action::Service { name, .. } if name == "XboxGipSvc")));
    assert!(t.costs.iter().any(|c| c.to_ascii_lowercase().contains("controller")), "{:?}", t.costs);
}
