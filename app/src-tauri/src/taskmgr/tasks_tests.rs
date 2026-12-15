use super::*;
use supercharge_cli::tools::tasks::parse::Task;

fn task(path: &str, folder: &str, enabled: bool) -> Task {
    Task {
        path: path.into(),
        name: path.rsplit('\\').next().unwrap().into(),
        folder: folder.into(),
        state: if enabled { "Ready".into() } else { "Disabled".into() },
        enabled,
        last_run: Some("11/16/2026 3:00:00 AM".into()),
        last_result: Some(267011),
        next_run: None,
        author: Some("Microsoft Corporation".into()),
    }
}

#[test]
fn s11_a_listed_task_reaches_the_screen_with_every_column_and_its_owner() {
    let v = row_json(&task(r"\Microsoft\Windows\Defrag\ScheduledDefrag", r"\Microsoft\Windows\Defrag", true));
    assert_eq!(v["path"], r"\Microsoft\Windows\Defrag\ScheduledDefrag");
    assert_eq!((v["name"].as_str(), v["folder"].as_str(), v["state"].as_str()), (Some("ScheduledDefrag"), Some(r"\Microsoft\Windows\Defrag"), Some("Ready")));
    assert_eq!((v["enabled"].as_bool(), v["lastResult"].as_i64(), v["lastRun"].as_str(), v["author"].as_str()), (Some(true), Some(267011), Some("11/16/2026 3:00:00 AM"), Some("Microsoft Corporation")));
    assert!(v["nextRun"].is_null());
}

#[test]
fn s12_the_row_says_whether_it_is_a_microsoft_task() {
    assert_eq!(row_json(&task(r"\Microsoft\Windows\X", r"\Microsoft\Windows", true))["microsoft"], true);
    assert_eq!(row_json(&task(r"\MicrosoftEdgeUpdateTaskMachineCore", "\\", true))["microsoft"], false);
}

/// Live, read-only: `cargo test -p supercharge-app tasks_list_reads -- --nocapture`.
#[test]
fn tasks_list_reads_this_pc() {
    let t0 = std::time::Instant::now();
    let rows = list().expect("task list");
    let ms = rows.iter().filter(|r| r["microsoft"] == true).count();
    println!("{} tasks, {ms} Microsoft, {} third-party, {:?}", rows.len(), rows.len() - ms, t0.elapsed());
    assert!(rows.len() > 20 && ms > 0);
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn s13_changes_become_fixed_cli_flags_and_a_bad_path_never_reaches_uac() {
    assert_eq!(set_args("delete", r"\Vendor\Sync", None).unwrap(), s(&["task-set", "--op", "delete", "--path", r"\Vendor\Sync"]));
    assert_eq!(set_args("disable", r"\A", None).unwrap(), s(&["task-set", "--op", "disable", "--path", r"\A"]));
    assert_eq!(set_args("restore", r"\A", Some("A-1-2.xml")).unwrap(), s(&["task-set", "--op", "restore", "--path", r"\A", "--backup", "A-1-2.xml"]));
    assert!(set_args("format", r"\A", None).is_err());
    assert!(set_args("delete", r"\A\..\B", None).is_err());
    assert!(set_args("delete", "A", None).is_err());
    assert!(set_args("restore", r"\A", None).is_err());
}
