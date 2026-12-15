//! Audit supercharge-security-1: no registry tool is Expert, so the Expert gate has to be decided
//! per call from the tweak catalog. A `tweaks_apply` call holding one Expert tweak is Expert.

use supercharge_core::tools::expert_call;
use supercharge_tweaks::catalog;

fn id_where(expert: bool) -> String {
    catalog::all().tweaks.iter().find(|t| t.expert == expert).map(|t| t.id.clone()).expect("catalog has both kinds")
}

#[test]
fn a_tweaks_apply_call_with_one_expert_tweak_is_expert() {
    let (expert, plain) = (id_where(true), id_where(false));
    assert!(expert_call("tweaks_apply", &format!(r#"{{"on":["{plain}","{expert}"]}}"#)), "in on");
    assert!(expert_call("tweaks_apply", &format!(r#"{{"off":["{expert}"]}}"#)), "in off");
}

#[test]
fn a_tweaks_apply_call_with_only_ordinary_tweaks_is_not_expert() {
    let plain = id_where(false);
    assert!(!expert_call("tweaks_apply", &format!(r#"{{"on":["{plain}"],"off":[]}}"#)));
    assert!(!expert_call("tweaks_apply", "{}"));
}

#[test]
fn unreadable_arguments_and_other_tools_are_not_expert() {
    let expert = id_where(true);
    assert!(!expert_call("tweaks_apply", "not json"), "apply_args refuses these before anything runs");
    assert!(!expert_call("cpu_lower", &format!(r#"{{"on":["{expert}"]}}"#)), "only tweaks_apply reads tweak ids");
}

#[test]
fn the_catalog_has_expert_tweaks_so_the_gate_can_fire() {
    assert!(catalog::all().tweaks.iter().any(|t| t.expert));
}
