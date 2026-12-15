use super::*;
use serde_json::{json, Value};
use supercharge_core::tools::{Host, TOOLS};

#[test]
fn every_app_tool_in_the_registry_has_a_handler() {
    for t in TOOLS.iter().filter(|t| t.host == Host::App) {
        assert!(NAMES.contains(&t.name), "{} is an App tool with no handler in tools_app.rs", t.name);
    }
}

#[test]
fn the_handlers_are_the_contract_app_tools() {
    let mut n = NAMES.to_vec();
    n.sort();
    assert_eq!(n, vec!["culprits", "health", "proc_action", "startup_list", "startup_toggle", "storage_clean", "storage_overview", "storage_recycle", "storage_scan"]);
}

fn node(depth: u32, i: u32) -> Value {
    let children: Vec<Value> = if depth == 0 { vec![] } else { (0..20).map(|c| node(depth - 1, c)).collect() };
    json!({ "name": format!("n{depth}-{i}"), "path": format!("C:\\n{depth}-{i}"), "bytes": 1000 - i, "children": children })
}

#[test]
fn a_scan_result_is_cut_to_what_the_model_needs() {
    let big: Vec<Value> = (0..200).map(|i| json!({ "path": format!("C:\\f{i}"), "bytes": 1000 - i, "modified": 0 })).collect();
    let t = trim_scan(json!({ "tree": node(4, 0), "bigFiles": big }));
    let top = t["tree"]["children"].as_array().unwrap();
    assert_eq!(top.len(), TREE_KIDS);
    assert_eq!(top[0]["children"].as_array().unwrap().len(), TREE_KIDS);
    assert!(top[0]["children"][0].get("children").is_none(), "two levels below the root");
    assert_eq!(t["bigFiles"].as_array().unwrap().len(), BIG_FILES);
    assert_eq!(t["bigFiles"][0]["path"], "C:\\f0");
}
