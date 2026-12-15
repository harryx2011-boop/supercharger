use super::*;

fn argv(s: &str) -> Vec<String> {
    s.split(' ').map(String::from).collect()
}

#[test]
fn proc_flags_parse_and_bad_ones_are_refused() {
    assert_eq!(parse_proc(&argv("--pid 42 --action priority --priority high --out o")), Ok((42, Action::Priority(0x80))));
    assert_eq!(parse_proc(&argv("--pid 42 --action affinity --affinity 3 --out o")), Ok((42, Action::Affinity(3))));
    assert_eq!(parse_proc(&argv("--pid 9 --action end --out o")), Ok((9, Action::End)));
    for bad in [
        "--action end --out o",
        "--pid abc --action end --out o",
        "--pid 9 --out o",
        "--pid 9 --action open_location --out o",
        "--pid 9 --action priority --priority realtime --out o",
        "--pid 9 --action affinity --affinity -1 --out o",
    ] {
        assert!(parse_proc(&argv(bad)).is_err(), "{bad}");
    }
    let a = Action::Affinity(6);
    let mut round = a.cli_args(77).unwrap();
    round.remove(0);
    assert_eq!(parse_proc(&round), Ok((77, a)), "the app's args parse back");
}

#[test]
fn startup_toggle_flags_parse_and_bad_ones_are_refused() {
    assert_eq!(parse_toggle(&argv("--id 0123456789abcdef --enabled false --out o")), Ok(("0123456789abcdef".into(), false)));
    assert_eq!(parse_toggle(&argv("--id 0123456789abcdef --enabled true")), Ok(("0123456789abcdef".into(), true)));
    for bad in ["--enabled true", "--id ../../x --enabled true", "--id 0123456789abcdef --enabled yes", "--id 0123456789abcdef"] {
        assert!(parse_toggle(&argv(bad)).is_err(), "{bad}");
    }
}

#[test]
fn a_bad_call_still_writes_its_result_file() {
    let out = std::env::temp_dir().join(format!("supercharge-proc-test-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let args = vec!["--pid".into(), "x".into(), "--out".into(), out.display().to_string()];
    assert_eq!(run(&args), 1);
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert!(v["ok"] == false && v["message"].as_str().is_some_and(|m| m.contains("--pid")), "{v}");
    std::fs::remove_file(&out).unwrap();
}

#[test]
fn s5_a_pid_that_now_runs_another_program_is_refused_before_anything_is_done() {
    let out = std::env::temp_dir().join(format!("supercharge-proc-exe-test-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    // This test process is the pid; the caller "saw" a different program behind it before the UAC wait.
    let args: Vec<String> = ["--pid".to_string(), std::process::id().to_string(), "--action".into(), "trim".into(), "--exe".into(), r"C:\Other\notepad.exe".into(), "--out".into(), out.display().to_string()].into();
    assert_eq!(run(&args), 1);
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert!(v["ok"] == false && v["message"].as_str().is_some_and(|m| m.contains("different program")), "{v}");
    std::fs::remove_file(&out).unwrap();
}

#[test]
fn s5_the_same_program_or_no_exe_flag_passes_the_check() {
    let image = action::image(std::process::id()).expect("own image path");
    let here = image.to_uppercase();
    assert!(!changed_program(&argv(&format!("--pid 9 --action end --exe {here} --out o")), Some(&image)), "same program, any letter case");
    assert!(changed_program(&argv("--pid 9 --action end --exe C:\\Other\\notepad.exe --out o"), Some(&image)), "another program is refused");
    assert!(!changed_program(&argv("--pid 9 --action end --out o"), Some(r"C:\x.exe")), "no --exe: nothing to compare (the MCP path)");
}

#[test]
fn a_result_file_that_cannot_be_made_stops_the_action_before_it_starts() {
    // audit supercharge-security-6: the action ran, then --out failed to create, so the change had no report.
    let out = std::env::temp_dir().join(format!("supercharge-proc-out-first-{}.json", std::process::id()));
    std::fs::write(&out, b"already here").unwrap();
    let ran = std::sync::atomic::AtomicBool::new(false);
    let code = with_out(&argv(&format!("--out {}", out.display())), || {
        ran.store(true, std::sync::atomic::Ordering::SeqCst);
        Outcome::failed("x")
    });
    let kept = std::fs::read_to_string(&out).unwrap();
    let _ = std::fs::remove_file(&out);
    assert!(!ran.load(std::sync::atomic::Ordering::SeqCst), "the action ran although --out could not be created");
    assert_eq!(code, 1);
    assert_eq!(kept, "already here", "the existing file is left alone");
}
