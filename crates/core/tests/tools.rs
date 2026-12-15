//! M1 (plan 2026-11-09-v0.3): every tool in the registry has the area, level and host the
//! contract's tool list gives it, a description and an object schema.

use supercharge_core::tools::{find, Area, Host, Level, TOOLS};

/// The contract table: name, area, level, host.
const CONTRACT: &[(&str, Area, Level, Host)] = &[
    ("memory_status", Area::Memory, Level::Watch, Host::Both),
    ("memory_optimize", Area::Memory, Level::Clean, Host::Both),
    ("memory_clear_standby", Area::Memory, Level::Clean, Host::Both),
    ("memory_history", Area::Memory, Level::Watch, Host::Both),
    ("resources_now", Area::Diagnose, Level::Watch, Host::Both),
    ("pc_check", Area::Queue, Level::Watch, Host::Both),
    ("queue_ask", Area::Queue, Level::Watch, Host::Both),
    ("queue_poll", Area::Queue, Level::Watch, Host::Both),
    ("queue_done", Area::Queue, Level::Watch, Host::Both),
    ("queue_status", Area::Queue, Level::Watch, Host::Both),
    ("queue_hold", Area::Queue, Level::Watch, Host::Both),
    ("queue_release", Area::Queue, Level::Watch, Host::Both),
    ("queue_bump", Area::Queue, Level::Watch, Host::Both),
    ("cpu_top", Area::Cpu, Level::Watch, Host::Both),
    ("cpu_lower", Area::Cpu, Level::Clean, Host::Both),
    ("cpu_restore", Area::Cpu, Level::Clean, Host::Both),
    ("gpu_top", Area::Gpu, Level::Watch, Host::Both),
    ("levels_get", Area::Diagnose, Level::Watch, Host::Both),
    ("stutters_list", Area::Diagnose, Level::Watch, Host::Both),
    ("stutter_get", Area::Diagnose, Level::Watch, Host::Both),
    ("boot_explain", Area::Diagnose, Level::Watch, Host::Both),
    ("heat_status", Area::Diagnose, Level::Watch, Host::Both),
    ("leaks_list", Area::Diagnose, Level::Watch, Host::Both),
    ("tweaks_list", Area::Tweaks, Level::Watch, Host::Both),
    ("tweaks_apply", Area::Tweaks, Level::Tune, Host::Both),
    ("culprits", Area::Diagnose, Level::Watch, Host::App),
    ("health", Area::Diagnose, Level::Watch, Host::App),
    ("storage_overview", Area::Storage, Level::Watch, Host::App),
    ("storage_scan", Area::Storage, Level::Watch, Host::App),
    ("storage_recycle", Area::Storage, Level::Clean, Host::App),
    ("storage_clean", Area::Storage, Level::Clean, Host::App),
    ("startup_list", Area::Cpu, Level::Watch, Host::App),
    ("startup_toggle", Area::Cpu, Level::Tune, Host::App),
    ("proc_action", Area::Cpu, Level::Tune, Host::App),
];

#[test]
fn m1_every_tool_has_its_contract_area_level_and_host() {
    assert_eq!(TOOLS.len(), CONTRACT.len());
    for &(name, area, level, host) in CONTRACT {
        let t = find(name).unwrap_or_else(|| panic!("{name} missing"));
        assert_eq!((t.area, t.level, t.host), (area, level, host), "{name}");
        assert!(!t.description.is_empty(), "{name}");
        let schema: serde_json::Value = serde_json::from_str(t.input_schema).unwrap_or_else(|e| panic!("{name} schema: {e}"));
        assert_eq!(schema["type"], "object", "{name}");
        assert!(schema["properties"].is_object(), "{name}");
    }
}
