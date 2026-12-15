//! Risk levels come from catalog data: `expert` is high; a listed cost (other than a sign-out or
//! reboot note), a restart, or a service change is medium; the rest is low. The rule is written
//! out in `docs/audits/2026-11-19-catalog-audit.md`.

use supercharge_tweaks::catalog::{self, Risk, Tweak};
use supercharge_tweaks::engine::{view, State};

fn rule(t: &Tweak) -> Risk {
    if t.expert {
        return Risk::High;
    }
    let cost = t.costs.iter().any(|c| c != "Needs sign-out" && c != "Needs reboot");
    if cost || t.reboot() {
        Risk::Medium
    } else {
        Risk::Low
    }
}

#[test]
fn every_entry_has_a_risk_level() {
    let missing: Vec<&str> = catalog::all().tweaks.iter().filter(|t| t.risk.is_none()).map(|t| t.id.as_str()).collect();
    assert!(missing.is_empty(), "no risk level: {missing:?}");
}

#[test]
fn a_viewed_entry_carries_its_risk() {
    let cat = catalog::all();
    let high = serde_json::to_value(view(cat.find("gpu-amd-ulps-off").expect("expert entry"), State::Off)).expect("row");
    let medium = serde_json::to_value(view(cat.find("svc-sysmain-off").expect("service entry"), State::Off)).expect("row");
    assert_eq!(high["risk"], "high");
    assert_eq!(medium["risk"], "medium");
    for t in &cat.tweaks {
        let row = serde_json::to_value(view(t, State::Off)).expect("row");
        assert_eq!(row["risk"], serde_json::to_value(t.risk).expect("risk"), "{}", t.id);
    }
}

#[test]
fn a_risk_level_matches_the_rule_from_the_entry_data() {
    for t in &catalog::all().tweaks {
        if let Some(r) = t.risk {
            assert_eq!(r, rule(t), "{}: risk {:?} but the rule gives {:?} (expert={}, costs={:?}, reboot={})", t.id, r, rule(t), t.expert, t.costs, t.reboot());
        }
    }
}
