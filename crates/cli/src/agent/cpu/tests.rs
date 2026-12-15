use std::collections::HashMap;

use super::protect::World;
use crate::agent::sys::Proc;

fn p(pid: u32, ppid: u32, name: &str) -> Proc {
    Proc { pid, ppid, name: name.into(), start_ms: 1000 + u64::from(pid), cpu_ms: 0, base_priority: 8, ws_bytes: 0 }
}

fn world(procs: &[Proc], cmds: &[(u32, &str)], ports: &[(u32, u16)], fg: Option<u32>, me: u32) -> World {
    let cmds: HashMap<u32, String> = cmds.iter().map(|(pid, c)| (*pid, c.to_string())).collect();
    World::build(procs, &cmds, ports, fg, me)
}

#[test]
fn protect_rules_match_resourcemanager() {
    let procs = [
        p(4, 0, "System"),
        p(10, 1, "Discord.exe"),
        p(11, 10, "helper.exe"),
        p(20, 1, "chrome.exe"),
        p(30, 1, "RobloxPlayerBeta.exe"),
        p(40, 1, "node.exe"),
        p(41, 1, "node.exe"),
        p(50, 1, "server.exe"),
        p(51, 50, "worker.exe"),
        p(60, 1, "explorer.exe"),
        p(61, 60, "notepad.exe"),
        p(70, 1, "Code.exe"),
        p(71, 70, "rustc.exe"),
        p(80, 1, "game.exe"),
        p(90, 1, "node.exe"),
        p(91, 90, "supercharge-mcp.exe"),
    ];
    let w = world(&procs, &[(41, r"node C:\Users\h\.claude\scripts\pc\gate\gate.mjs")], &[(51, 9400)], Some(80), 91);
    let why = |pid: u32| w.reason(procs.iter().find(|x| x.pid == pid).unwrap());
    assert_eq!(why(4).as_deref(), Some("Windows kernel process"));
    assert_eq!(why(10).as_deref(), Some("Discord is on the protect list"));
    assert!(why(11).unwrap().starts_with("Below Discord.exe (pid 10)"), "children of a protected app are shielded");
    assert_eq!(why(20).as_deref(), Some("Browser is on the protect list"));
    assert_eq!(why(30).as_deref(), Some("Roblox is a game"));
    assert_eq!(why(40), None, "a plain node build may be lowered");
    assert_eq!(why(41).as_deref(), Some("Harness script under ~/.claude/scripts is on the protect list"));
    assert_eq!(why(51).as_deref(), Some("Proton :9400 is on the protect list"));
    assert_eq!(why(50).as_deref(), Some("Listens on a port, or is the parent of a process that does"));
    assert_eq!(why(61), None, "explorer does not shield what it starts");
    assert_eq!(why(70).as_deref(), Some("VS Code is on the protect list"));
    assert_eq!(why(71), None, "VS Code does not shield its builds");
    assert_eq!(why(80).as_deref(), Some("Owns the window in front (a game, a call or a video)"));
    assert_eq!(why(90).as_deref(), Some("This server, or a process that started it"));
}

#[test]
fn a_reused_parent_pid_shields_nothing() {
    let mut child = p(11, 10, "helper.exe");
    child.start_ms = 5;
    let w = world(&[p(10, 1, "Discord.exe"), child.clone()], &[], &[], None, 999);
    assert_eq!(w.reason(&child), None, "the parent started after the child, so it is not its parent");
}

#[test]
fn priority_names_follow_the_base_priority() {
    assert_eq!(super::priority_name(8), "Normal");
    assert_eq!(super::priority_name(6), "BelowNormal");
    assert_eq!(super::priority_name(5), "Unknown");
}

#[test]
fn lowered_records_round_trip_in_resourcemanagers_format() {
    let dir = std::env::temp_dir().join(format!("supercharge-lowered-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(super::lowered::read_at(&dir).unwrap().is_empty());
    super::lowered::update_at(&dir, |l| {
        l.insert("42".into(), super::lowered::Entry { name: "node.exe".into(), start_ms: 7, mode: "eco".into(), priority: "Normal".into(), at: 9, pending: None });
    })
    .unwrap();
    let text = std::fs::read_to_string(dir.join("lowered.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!((v["version"].as_u64(), v["lowered"]["42"]["startMs"].as_u64()), (Some(1), Some(7)));
    std::fs::write(dir.join("lowered.json"), "garbage").unwrap();
    assert!(super::lowered::read_at(&dir).is_err(), "an unreadable file stops lowering");
}
