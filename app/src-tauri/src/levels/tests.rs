use super::agents::{self, Client};
use super::*;
use supercharge_core::tools::{AgentKind, Approval};

fn temp(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("supercharge-agents-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const EXE: &str = r"C:\Program Files\Supercharger\bin\supercharge-mcp.exe";

#[test]
fn m6_agents_setup_write_keeps_the_other_entries_and_writes_a_backup() {
    let dir = temp("json");
    let path = dir.join(".claude.json");
    let before = r#"{"numStartups":7,"mcpServers":{"resource-manager":{"type":"stdio","command":"node","args":["server.mjs"]}},"projects":{"D:\\x":{}}}"#;
    std::fs::write(&path, before).unwrap();
    let w = agents::write(Client::ClaudeCode, &path, EXE, 1_700_000_000).unwrap();
    let after: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(after["numStartups"], 7);
    assert_eq!(after["projects"]["D:\\x"], json!({}));
    assert_eq!(after["mcpServers"]["resource-manager"]["command"], "node", "other servers stay");
    assert_eq!(after["mcpServers"]["supercharger"], json!({ "type": "stdio", "command": EXE, "args": [] }));
    assert_eq!(std::fs::read_to_string(w.backup.unwrap()).unwrap(), before, "the backup is the file as it was");
    assert!(agents::configured(Client::ClaudeCode, &std::fs::read_to_string(&path).unwrap()));
}

#[test]
fn two_setups_in_the_same_second_keep_the_first_backup() {
    let dir = temp("same-second");
    let path = dir.join(".claude.json");
    let original = r#"{"numStartups":1}"#;
    std::fs::write(&path, original).unwrap();
    let first = agents::write(Client::ClaudeCode, &path, EXE, 42).unwrap().backup.unwrap();
    let second = agents::write(Client::ClaudeCode, &path, EXE, 42).unwrap().backup.unwrap();
    assert_ne!(first, second);
    assert_eq!(std::fs::read_to_string(&first).unwrap(), original, "the original is not overwritten");
}

#[test]
fn m6_codex_toml_keeps_its_text_and_the_entry_is_replaced_not_doubled() {
    let dir = temp("toml");
    let path = dir.join("config.toml");
    let before = "model = \"o3\"\n\n[mcp_servers.other]\ncommand = \"x\"\n\n[mcp_servers.supercharger]\ncommand = 'old.exe'\nargs = []\n\n[profiles.fast]\nmodel = \"mini\"\n";
    std::fs::write(&path, before).unwrap();
    let w = agents::write(Client::Codex, &path, EXE, 1).unwrap();
    let after = std::fs::read_to_string(&path).unwrap();
    assert!(after.starts_with("model = \"o3\"\n\n[mcp_servers.other]\ncommand = \"x\"\n"), "{after}");
    assert!(after.contains("[profiles.fast]\nmodel = \"mini\"\n"), "{after}");
    assert_eq!(after.matches("[mcp_servers.supercharger]").count(), 1);
    assert!(after.contains(&format!("command = '{EXE}'")) && !after.contains("old.exe"), "{after}");
    assert_eq!(std::fs::read_to_string(w.backup.unwrap()).unwrap(), before);
}

#[test]
fn a_missing_config_is_created_without_a_backup_and_bad_json_is_left_alone() {
    let dir = temp("new");
    let path = dir.join(".gemini").join("settings.json");
    let w = agents::write(Client::Gemini, &path, EXE, 2).unwrap();
    assert!(w.backup.is_none());
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(v["mcpServers"]["supercharger"]["command"], EXE);
    let bad = dir.join("bad.json");
    std::fs::write(&bad, "{ not json").unwrap();
    assert!(agents::write(Client::Gemini, &bad, EXE, 3).is_err());
    assert_eq!(std::fs::read_to_string(&bad).unwrap(), "{ not json", "nothing is written over a file we cannot read");
}

#[test]
fn the_setup_log_appends_one_row_per_write() {
    let log = temp("log").join("agent-configs.json");
    agents::log_to(&log, "codex", std::path::Path::new("a"), None, 5).unwrap();
    agents::log_to(&log, "gemini", std::path::Path::new("b"), Some(std::path::Path::new("b.bak")), 6).unwrap();
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&log).unwrap()).unwrap();
    assert_eq!(v, json!([{ "client": "codex", "path": "a", "backup": null, "t": 5 }, { "client": "gemini", "path": "b", "backup": "b.bak", "t": 6 }]));
}

#[test]
fn approval_requests_carry_the_registry_description_in_camel_case() {
    let a = Approval { id: "ab".into(), tool: "tweaks_apply".into(), args_json: "{}".into(), agent: AgentKind::ClaudeCode, expert: false, expires_t: 9 };
    let v = approval_json(&a);
    assert_eq!((v["argsJson"].as_str(), v["expiresT"].as_u64(), v["agent"].as_str()), (Some("{}"), Some(9), Some("claude_code")));
    assert!(v["description"].as_str().unwrap().starts_with("Turn Supercharger tweaks"));
    assert_eq!(enum_name(supercharge_core::tools::Area::Cpu), "cpu");
}

#[test]
fn each_pending_id_is_new_once_so_the_window_comes_up_once() {
    let a = |id: &str| Approval { id: id.into(), tool: "tweaks_apply".into(), args_json: "{}".into(), agent: AgentKind::Codex, expert: true, expires_t: 9 };
    let mut seen = HashSet::new();
    let first = [a("x")];
    assert_eq!(fresh(&seen, &first).len(), 1);
    seen.insert("x".to_string());
    let both = [a("x"), a("y")];
    let new: Vec<&str> = fresh(&seen, &both).iter().map(|a| a.id.as_str()).collect();
    assert_eq!(new, ["y"], "a request still pending is not shown again");
}

#[test]
fn an_approval_about_a_pid_names_the_program_running_it() {
    let args = format!("{{\"pid\":{},\"action\":\"end\"}}", std::process::id());
    let a = Approval { id: "p".into(), tool: "proc_action".into(), args_json: args, agent: AgentKind::Codex, expert: false, expires_t: 9 };
    let exe = std::fs::canonicalize(std::env::current_exe().unwrap()).unwrap();
    assert!(approval_json(&a)["target"].as_str().is_some_and(|t| std::fs::canonicalize(t).is_ok_and(|p| p == exe)), "{} vs {}", approval_json(&a), exe.display());
}
