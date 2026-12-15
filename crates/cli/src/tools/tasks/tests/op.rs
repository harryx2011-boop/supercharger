use super::{backup_matches, backup_name, parse_args, valid_path, verb_args, Op};

fn argv(s: &str) -> Vec<String> {
    s.split(' ').map(String::from).collect()
}

#[test]
fn flags_become_one_typed_request() {
    let r = parse_args(&argv(r"--op disable --path \Vendor\Sync")).unwrap();
    assert_eq!((r.op, r.path.as_str(), r.backup), (Op::Disable, r"\Vendor\Sync", None));
    for op in ["run", "end", "enable", "disable", "delete"] {
        assert!(parse_args(&argv(&format!(r"--op {op} --path \A"))).is_ok(), "{op}");
    }
    let r = parse_args(&argv(r"--op restore --path \A --backup A-1234abcd-10.xml")).unwrap();
    assert_eq!((r.op, r.backup.as_deref()), (Op::Restore, Some("A-1234abcd-10.xml")));
}

#[test]
fn bad_requests_are_refused_before_anything_runs() {
    for bad in [
        "--path \\A",
        "--op delete",
        r"--op format --path \A",
        r"--op restore --path \A",
        r"--op delete --path A",
        r"--op delete --path \A\..\B",
        r"--op delete --path \\A",
        r"--op delete --path \A/B",
        r"--op delete --path \A*",
        "--op delete --path \\A\u{0}B",
    ] {
        assert!(parse_args(&argv(bad)).is_err(), "{bad:?}");
    }
    assert!(valid_path(r"\Microsoft\Windows\Defrag\ScheduledDefrag").is_ok());
    assert!(valid_path(r"\Update-{1A2B}_(x86) 1.0").is_ok());
    assert!(valid_path(r"Update").is_err(), "must start with a backslash");
    assert!(valid_path(&format!("\\{}", "a".repeat(300))).is_err());
}

#[test]
fn s14_backup_names_are_safe_file_names_tied_to_one_task() {
    let n = backup_name(r"\Vendor, Inc\Sync Tool", 1_700_000_000);
    assert!(n.ends_with("-1700000000.xml") && n.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)), "{n}");
    assert_ne!(backup_name(r"\A B", 1), backup_name(r"\A_B", 1), "paths that clean to the same text keep apart");
    assert!(backup_matches(r"\Vendor, Inc\Sync Tool", &n));
    assert!(!backup_matches(r"\Vendor\Other", &n));
    for evil in [r"..\x.xml", r"C:\x.xml", "a/b.xml", "x.exe", ""] {
        assert!(!backup_matches(r"\Vendor, Inc\Sync Tool", evil), "{evil:?}");
    }
}

#[test]
fn each_op_is_a_fixed_schtasks_argument_array() {
    let a = |op| verb_args(op, r"\A B");
    assert_eq!(a(Op::Run), ["/run", "/tn", r"\A B"]);
    assert_eq!(a(Op::End), ["/end", "/tn", r"\A B"]);
    assert_eq!(a(Op::Enable), ["/change", "/tn", r"\A B", "/enable"]);
    assert_eq!(a(Op::Disable), ["/change", "/tn", r"\A B", "/disable"]);
    assert_eq!(a(Op::Delete), ["/delete", "/tn", r"\A B", "/f"]);
}

#[test]
fn a_task_name_with_two_dots_in_a_row_can_be_restored() {
    let p = r"\Vendor\a..b";
    assert!(valid_path(p).is_ok(), "Task Scheduler allows it, so delete does too");
    assert!(backup_matches(p, &backup_name(p, 5)), "{}", backup_name(p, 5));
}
