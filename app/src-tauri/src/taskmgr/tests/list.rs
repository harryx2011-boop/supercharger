use super::*;

fn proc(pid: u32, name: &str, cpu: f32, mem: u64, gpu: Option<f32>, net: Option<(u64, u64)>) -> Proc {
    Proc {
        pid,
        name: name.into(),
        exe: String::new(),
        cpu,
        mem_bytes: mem,
        gpu_pct: gpu,
        vram_bytes: gpu.map(|_| 100),
        disk_read_bps: 10.0,
        disk_write_bps: 5.0,
        net_rx_bps: net.map(|n| n.0),
        net_tx_bps: net.map(|n| n.1),
        priority: Some("normal"),
        affinity_mask: Some(0xff),
        elevated: false,
    }
}

#[test]
fn processes_group_by_app_with_summed_columns() {
    let rows = vec![
        ("Google Chrome".to_string(), proc(10, "chrome.exe", 5.0, 300, Some(10.0), Some((100, 1)))),
        ("Google Chrome".to_string(), proc(11, "chrome.exe", 2.5, 700, None, Some((50, 2)))),
        ("Notepad".to_string(), proc(20, "notepad.exe", 0.5, 50, None, None)),
    ];
    let groups = group(rows);
    assert_eq!(groups.iter().map(|g| g.app.as_str()).collect::<Vec<_>>(), ["Google Chrome", "Notepad"], "biggest memory first");
    let chrome = &groups[0];
    assert_eq!(chrome.pids.iter().map(|p| p.pid).collect::<Vec<_>>(), [11, 10], "pids by memory too");
    assert_eq!((chrome.cpu, chrome.mem_bytes), (7.5, 1000));
    assert_eq!((chrome.gpu_pct, chrome.vram_bytes), (Some(10.0), Some(100)), "a known part beats none");
    assert_eq!(chrome.disk_bps, 30.0);
    assert_eq!((chrome.net_rx_bps, chrome.net_tx_bps), (Some(150), Some(3)));
    let notepad = &groups[1];
    assert_eq!((notepad.gpu_pct, notepad.net_rx_bps), (None, None), "unknown stays null, not 0");
}

#[test]
fn json_uses_the_contract_names() {
    let g = group(vec![("A".into(), proc(1, "a.exe", 1.0, 2, None, None))]);
    let v = serde_json::to_value(&g).unwrap();
    for k in ["app", "pids", "cpu", "memBytes", "gpuPct", "vramBytes", "diskBps", "netRxBps", "netTxBps"] {
        assert!(v[0].get(k).is_some(), "group {k}");
    }
    for k in ["pid", "name", "exe", "cpu", "memBytes", "gpuPct", "vramBytes", "diskReadBps", "diskWriteBps", "netRxBps", "netTxBps", "priority", "affinityMask", "elevated"] {
        assert!(v[0]["pids"][0].get(k).is_some(), "proc {k}");
    }
    assert!(v[0]["gpuPct"].is_null() && v[0]["netRxBps"].is_null());
}

#[test]
fn rates_divide_by_the_elapsed_time_and_cpu_by_the_cores() {
    assert_eq!(rate(1_000, 0.5), 2_000.0);
    assert_eq!(rate(1_000, 0.0), 0.0, "first call: no interval yet");
    assert_eq!(machine_cpu(800.0, 16), 50.0);
    assert_eq!(machine_cpu(5000.0, 16), 100.0, "clamped");
}

#[test]
fn app_name_is_the_description_then_the_exe_name() {
    assert_eq!(app_name(Some("Windows Explorer"), "explorer.exe"), "Windows Explorer");
    assert_eq!(app_name(Some("  "), "foo.exe"), "foo");
    assert_eq!(app_name(None, "Registry"), "Registry");
}

#[test]
fn live_top_groups_on_this_pc() {
    let mut l = Lister::new();
    l.list(None);
    std::thread::sleep(std::time::Duration::from_millis(1000));
    let t = std::time::Instant::now();
    let groups = l.list(None);
    let ms = t.elapsed().as_millis();
    assert!(groups.len() > 5);
    assert!(groups.iter().all(|g| (0.0..=100.0).contains(&g.cpu) && !g.pids.is_empty()));
    assert!(groups.iter().flat_map(|g| &g.pids).any(|p| p.pid == std::process::id()), "this test is listed");
    println!("procs_list took {ms} ms, {} groups, {} processes", groups.len(), groups.iter().map(|g| g.pids.len()).sum::<usize>());
    for g in groups.iter().take(5) {
        println!(
            "  {:<32} x{:<3} cpu {:5.1}%  mem {:6} MB  gpu {:?}%  vram {:?} MB  disk {:.0} B/s",
            g.app,
            g.pids.len(),
            g.cpu,
            g.mem_bytes >> 20,
            g.gpu_pct.map(|p| (p * 10.0).round() / 10.0),
            g.vram_bytes.map(|v| v >> 20),
            g.disk_bps
        );
    }
}
