//! Audit supercharge-security-7: the Recycle Bin tool is a Clean tool that must ask on every call.

use supercharge_core::tools::{asks_first, find};

#[test]
fn recycle_asks_on_every_call() {
    assert!(asks_first("storage_recycle"));
}

#[test]
fn other_clean_and_watch_tools_do_not_ask() {
    for name in ["storage_scan", "storage_clean", "memory_optimize", "cpu_lower"] {
        assert!(!asks_first(name), "{name}");
    }
}

#[test]
fn every_name_in_the_ask_list_is_a_registry_tool() {
    assert!(find("storage_recycle").is_some());
}
