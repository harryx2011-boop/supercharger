use super::*;
use crate::taskmgr::list::{group, Proc};

const GB: u64 = 1 << 30;
const MB: f64 = 1_048_576.0;

fn proc(pid: u32, exe: &str, cpu: f32, mem: u64, gpu: f32, vram: u64, disk_bps: f64) -> Proc {
    Proc {
        pid,
        name: exe.rsplit('\\').next().unwrap_or(exe).into(),
        exe: exe.into(),
        cpu,
        mem_bytes: mem,
        gpu_pct: Some(gpu),
        vram_bytes: Some(vram),
        disk_read_bps: disk_bps,
        disk_write_bps: 0.0,
        net_rx_bps: None,
        net_tx_bps: None,
        priority: Some("normal"),
        affinity_mask: None,
        elevated: false,
    }
}

fn fixture() -> Vec<Group> {
    group(vec![
        ("Ollama".into(), proc(1000, r"C:\o\ollama.exe", 30.0, 8 * GB, 71.0, 6 * GB + GB / 5, 0.0)),
        ("Ollama".into(), proc(1001, r"C:\o\ollama.exe", 8.0, GB + GB / 10, 0.0, 0, 0.0)),
        ("Discord".into(), proc(1160, r"C:\d\Discord.exe", 1.0, 3 * GB + 9 * GB / 10, 1.0, GB / 5, 0.0)),
        ("Roblox".into(), proc(1040, r"C:\r\RobloxPlayerBeta.exe", 14.0, 2 * GB, 22.0, GB, 1.2e6)),
        ("System".into(), proc(4, "", 0.5, GB / 100, 0.0, 0, 40.0 * MB)),
        ("Notepad".into(), proc(20, r"C:\w\notepad.exe", 0.1, 50 << 20, 0.0, 0, 0.0)),
    ])
}

fn leaks() -> Vec<Leak> {
    vec![Leak { pid: 1160, name: "Discord.exe".into(), private_bytes: 4 * GB, growth_bytes: 3_435_973_837, since_t: 1, mb_per_h: 400.0 }]
}

#[test]
fn culprits_come_worst_first_with_reasons_in_words_and_one_fix() {
    let list = culprits(&fixture(), &leaks(), 32 * GB, &|_| "14:00".into());
    let apps: Vec<&str> = list.iter().map(|c| c.app.as_str()).collect();
    assert_eq!(apps, ["Ollama", "Discord", "Roblox", "System"], "{list:#?}");
    assert!(list.windows(2).all(|w| w[0].score >= w[1].score) && list.iter().all(|c| c.score <= 100));

    let ollama = &list[0];
    assert_eq!(ollama.pids, [1000, 1001]);
    assert_eq!(ollama.exes, [r"C:\o\ollama.exe", r"C:\o\ollama.exe"], "one path per pid, so a fix can check the pid still runs it");
    assert_eq!(list[3].exes, [""], "no path read: the UI sends nothing it could match");
    assert_eq!(ollama.reasons[0], "6.2 GB VRAM");
    assert!(ollama.reasons.contains(&"71% GPU".to_string()) && ollama.reasons.contains(&"38% CPU".to_string()), "{:?}", ollama.reasons);
    assert_eq!((ollama.fix.kind, ollama.fix.pid, ollama.fix.label), ("end", 1000, "End it"));

    let discord = &list[1];
    assert!(discord.growing);
    assert_eq!(discord.reasons[0], "Has grown 3.2 GB since 14:00");
    assert!(discord.reasons.contains(&"3.9 GB RAM, growing".to_string()), "{:?}", discord.reasons);
    assert_eq!((discord.fix.kind, discord.fix.pid, discord.fix.label), ("restart", 1160, "Restart it"));

    assert_eq!((list[2].fix.kind, list[2].fix.pid, list[2].fix.label), ("priority", 1040, "Lower priority"));
    assert_eq!(list[2].reasons[0], "14% CPU");
    assert_eq!(list[3].reasons, ["Using the disk at 40 MB/s"]);
    assert_eq!((list[3].fix.kind, list[3].fix.label), ("taskmgr", "Show in Task Manager"), "Windows itself has nothing to end");
}

#[test]
fn a_quiet_pc_has_no_culprits_and_the_json_uses_the_contract_names() {
    let quiet = group(vec![("Notepad".into(), proc(20, r"C:\w\notepad.exe", 0.1, 50 << 20, 0.0, 0, 0.0))]);
    assert!(culprits(&quiet, &[], 32 * GB, &|_| String::new()).is_empty());
    let v = serde_json::to_value(&culprits(&fixture(), &leaks(), 32 * GB, &|_| "14:00".into())[1]).unwrap();
    for key in ["app", "pids", "exes", "cpu", "memBytes", "diskBps", "gpuPct", "vramBytes", "score", "reasons", "growing", "fix"] {
        assert!(v.get(key).is_some(), "{key} in {v}");
    }
    assert_eq!(v["fix"], serde_json::json!({"kind": "restart", "pid": 1160, "label": "Restart it"}));
}

#[test]
fn trim_fixes_a_big_steady_program() {
    let big = group(vec![("Firefox".into(), proc(1080, r"C:\f\firefox.exe", 2.0, 12 * GB, 2.0, GB / 4, 0.0))]);
    let c = &culprits(&big, &[], 32 * GB, &|_| String::new())[0];
    assert_eq!((c.fix.kind, c.fix.label, c.reasons[0].as_str()), ("trim", "Trim memory", "12.0 GB RAM"));
}

/// Live: the culprit list on this PC, read-only.
#[test]
#[ignore]
fn live_culprits_on_this_pc() {
    let v = crate::diag::culprits_json(&serde_json::Value::Null).unwrap();
    let rows = v.as_array().unwrap();
    for c in rows.iter().take(3) {
        println!("culprit: {} score {} reasons {} fix {}", c["app"], c["score"], c["reasons"], c["fix"]);
    }
    println!("{} culprits", rows.len());
}
