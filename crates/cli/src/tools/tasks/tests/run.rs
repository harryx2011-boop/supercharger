use super::run;

#[test]
fn a_run_for_a_task_that_is_not_there_or_without_admin_rights_writes_ok_false() {
    let out = std::env::temp_dir().join(format!("supercharge-task-set-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let argv: Vec<String> = ["--op", "delete", "--path", r"\Supercharge-test-no-such-task", "--out"].iter().map(|s| s.to_string()).chain([out.display().to_string()]).collect();
    let code = run(&argv);
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    std::fs::remove_file(&out).unwrap();
    assert_eq!((code, v["ok"].as_bool()), (1, Some(false)), "{v}");
}

#[test]
fn a_run_without_out_is_refused() {
    assert_eq!(run(&["--op".into(), "run".into(), "--path".into(), r"\A".into()]), 2);
}
