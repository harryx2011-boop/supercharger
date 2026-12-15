//! The settings catalog (Customize page): live state from the registry, writes per state, and
//! the rule that no registry value has two owners. Registry tests touch only
//! HKCU\Software\SuperchargerTest.

use serde_json::json;
use supercharge_tweaks::catalog::{self, Action};
use supercharge_tweaks::reg::{self, Data};
use supercharge_tweaks::settings::{self, Setting};

const BASE: &str = r"HKCU\Software\SuperchargerTest";

fn toggle(sub: &str, hive_key: Option<&str>) -> Setting {
    let key = hive_key.map(String::from).unwrap_or_else(|| format!(r"{BASE}\{sub}"));
    let body = json!([{
        "id": "t", "label": "T", "hint": "h", "group": "Desktop", "kind": "toggle", "default": "off",
        "writes": [{"key": key, "value": "Flag", "type": "dword", "states": {"on": 1, "off": 0}}]
    }]);
    settings::parse(&body.to_string()).unwrap().remove(0)
}

fn combine(sub: &str) -> Setting {
    let key = format!(r"{BASE}\{sub}");
    let states = json!({"always": 0, "when-full": 1, "never": 2});
    let body = json!([{
        "id": "c", "label": "C", "hint": "h", "group": "Taskbar", "kind": "select", "default": "always",
        "options": [{"id": "always", "label": "Always"}, {"id": "when-full", "label": "When full"}, {"id": "never", "label": "Never"}],
        "writes": [
            {"key": key, "value": "Glom", "type": "dword", "states": states},
            {"key": key, "value": "MMGlom", "type": "dword", "states": states}
        ]
    }]);
    settings::parse(&body.to_string()).unwrap().remove(0)
}

#[test]
fn s16_a_toggle_reads_on_when_the_on_value_is_there_and_off_when_absent_with_default_off() {
    let t = toggle("s16", None);
    assert_eq!(settings::state_from(&t, &Data::Dword(1)), Some("on"));
    assert_eq!(settings::state_from(&t, &Data::Dword(0)), Some("off"));
    assert_eq!(settings::state_from(&t, &Data::Absent), Some("off"));
    assert_eq!(settings::state_from(&t, &Data::Dword(7)), None, "a value no state names is unknown, not guessed");
    assert_eq!(settings::state_from(&t, &Data::Sz("1".into())), None);

    reg::delete_test_key("s16").unwrap();
    assert_eq!(settings::read_state(&t).unwrap().as_deref(), Some("off"));
    reg::write(&format!(r"{BASE}\s16"), "Flag", &Data::Dword(1)).unwrap();
    assert_eq!(settings::read_state(&t).unwrap().as_deref(), Some("on"));
    reg::delete_test_key("s16").unwrap();
}

#[test]
fn s16_a_default_on_toggle_reads_on_when_absent() {
    let mut t = toggle("s16b", None);
    t.default = Some("on".into());
    assert_eq!(settings::state_from(&t, &Data::Absent), Some("on"));
}

#[test]
fn s17_taskbar_combine_with_registry_value_1_reads_when_full() {
    let real = settings::find("taskbar-combine").expect("the catalog has the taskbar combine select");
    assert_eq!(settings::state_from(real, &Data::Dword(1)), Some("when-full"));
    assert_eq!(settings::state_from(real, &Data::Dword(0)), Some("always"));
    assert_eq!(settings::state_from(real, &Data::Dword(2)), Some("never"));
    assert_eq!(settings::state_from(real, &Data::Absent), Some("always"));

    let c = combine("s17");
    reg::delete_test_key("s17").unwrap();
    reg::write(&format!(r"{BASE}\s17"), "Glom", &Data::Dword(1)).unwrap();
    assert_eq!(settings::read_state(&c).unwrap().as_deref(), Some("when-full"));
    reg::delete_test_key("s17").unwrap();
}

#[test]
fn s18_an_hkcu_setting_needs_no_admin_and_apply_writes_every_value_directly() {
    let c = combine("s18");
    assert!(!c.needs_admin());
    reg::delete_test_key("s18").unwrap();
    settings::apply(&c, "never").unwrap();
    let get = |name: &str| reg::read(&format!(r"{BASE}\s18"), name).unwrap();
    assert_eq!((get("Glom"), get("MMGlom")), (Data::Dword(2), Data::Dword(2)));
    assert_eq!(settings::read_state(&c).unwrap().as_deref(), Some("never"));
    settings::apply(&c, "always").unwrap();
    assert_eq!(settings::read_state(&c).unwrap().as_deref(), Some("always"));
    assert!(settings::apply(&c, "sideways").is_err(), "a state the catalog does not name is refused");
    reg::delete_test_key("s18").unwrap();
}

#[test]
fn s18_an_hklm_setting_needs_admin_and_the_catalog_never_mixes_hives() {
    let t = toggle("s18b", Some(r"HKLM\SOFTWARE\SuperchargerTest"));
    assert!(t.needs_admin());
    assert!(settings::find("developer-mode").unwrap().needs_admin());
    assert!(!settings::find("clipboard-history").unwrap().needs_admin());
    for s in settings::load() {
        let hklm = s.writes.iter().filter(|w| w.key.starts_with(r"HKLM\")).count();
        assert!(hklm == 0 || hklm == s.writes.len(), "{} mixes HKLM and HKCU", s.id);
    }
}

#[test]
fn s20_no_registry_value_is_in_both_the_settings_and_the_tweak_catalog() {
    let tweak_values: std::collections::HashSet<String> = catalog::load()
        .tweaks
        .iter()
        .flat_map(|t| &t.actions)
        .filter_map(|a| match a {
            Action::Reg { key, value, .. } => Some(format!(r"{key}\{value}").to_ascii_lowercase()),
            _ => None,
        })
        .collect();
    assert!(tweak_values.len() > 100, "the tweak catalog must load for this check to mean anything");
    let mut seen = std::collections::HashSet::new();
    for s in settings::load() {
        for w in &s.writes {
            let full = format!(r"{}\{}", w.key, w.value).to_ascii_lowercase();
            assert!(!tweak_values.contains(&full), "{} writes {full}, which a tweak owns", s.id);
            assert!(seen.insert(full.clone()), "{} writes {full}, which another setting owns", s.id);
        }
    }
}

#[test]
fn the_shipped_catalog_is_valid_and_covers_every_group() {
    let all = settings::load();
    assert!(all.len() >= 15, "{} settings", all.len());
    for g in settings::GROUPS {
        assert!(all.iter().any(|s| s.group == g), "no setting in {g}");
    }
    assert!(all.iter().any(|s| s.restart_explorer));
}

#[test]
fn a_broken_catalog_entry_is_refused_on_load() {
    let base = |patch: serde_json::Value| {
        let mut v = json!({
            "id": "x", "label": "X", "hint": "h", "group": "Desktop", "kind": "toggle", "default": "off",
            "writes": [{"key": r"HKCU\Software\X", "value": "V", "type": "dword", "states": {"on": 1, "off": 0}}]
        });
        for (k, val) in patch.as_object().unwrap() {
            v[k] = val.clone();
        }
        settings::parse(&json!([v]).to_string())
    };
    assert!(base(json!({})).is_ok());
    assert!(base(json!({"group": "Nope"})).is_err(), "unknown group");
    assert!(base(json!({"default": "maybe"})).is_err(), "default is not a state");
    assert!(base(json!({"id": "Bad Id"})).is_err(), "plain lowercase ids");
    assert!(base(json!({"writes": [{"key": r"HKCU\Software\X", "value": "V", "type": "dword", "states": {"on": 1}}]})).is_err(), "a state without a value");
    assert!(base(json!({"writes": [{"key": r"HKCU\Software\X", "value": "V", "type": "dword", "states": {"on": 1, "off": 0}}, {"key": r"HKLM\Software\X", "value": "V", "type": "dword", "states": {"on": 1, "off": 0}}]})).is_err(), "mixed hives");
    assert!(base(json!({"writes": [{"key": r"HKCU\Software\X", "value": "V", "type": "dword", "states": {"on": 1, "off": 99999999999u64}}]})).is_err(), "value out of range");
    assert!(base(json!({"writes": [{"key": "HKCU", "value": "V", "type": "dword", "states": {"on": 1, "off": 0}}]})).is_err(), "key without a path");
}
