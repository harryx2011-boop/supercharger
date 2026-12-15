use super::*;
use std::process::{Child, Command, Stdio};

/// A child of this test, the only process these tests may change (brief constraint).
fn child() -> Child {
    Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).spawn().expect("spawn ping")
}

#[test]
fn actions_parse_from_the_contract_and_round_trip_to_cli_args() {
    assert_eq!(Action::parse("end", None, None), Ok(Action::End));
    assert_eq!(Action::parse("trim", None, None), Ok(Action::Trim));
    assert_eq!(Action::parse("priority", Some("below_normal"), None), Ok(Action::Priority(0x4000)));
    assert_eq!(Action::parse("affinity", None, Some(0b11)), Ok(Action::Affinity(3)));
    for bad in [("priority", Some("realtime"), None), ("priority", None, None), ("affinity", None, Some(0)), ("affinity", None, None), ("kill", None, None)] {
        assert!(Action::parse(bad.0, bad.1, bad.2).is_err(), "{bad:?}");
    }
    assert_eq!(Action::Priority(0x80).cli_args(42).unwrap(), ["proc", "--pid", "42", "--action", "priority", "--priority", "high"]);
    assert_eq!(Action::Affinity(5).cli_args(7).unwrap(), ["proc", "--pid", "7", "--action", "affinity", "--affinity", "5"]);
    assert_eq!(Action::End.cli_args(9).unwrap(), ["proc", "--pid", "9", "--action", "end"]);
    assert_eq!(Action::OpenLocation.cli_args(9), None, "open location never goes through UAC");
    assert_eq!(priority_name(0x100), Some("realtime"));
}

#[test]
fn critical_system_processes_are_recognised_by_image_name() {
    for (pid, image) in [(0, None), (4, Some("System")), (700, Some(r"C:\Windows\System32\csrss.exe")), (900, Some(r"C:\WINDOWS\system32\LSASS.EXE"))] {
        assert!(is_critical(pid, image), "{pid} {image:?}");
    }
    assert!(is_critical(5000, Some(r"C:\Program Files\Supercharger\supercharge-service.exe")));
    assert!(is_critical(800, Some(r"C:\Windows\System32\winlogon.exe")), "ending winlogon ends the session");
    assert!(is_critical(5000, None), "an unreadable image is refused, not guessed");
    assert!(!is_critical(5000, Some(r"C:\Windows\System32\notepad.exe")));
    assert!(!is_critical(5000, Some(r"C:\Program Files\Supercharger\supercharge-app.exe")));
}

#[test]
fn end_and_affinity_refuse_the_system_process_before_opening_it() {
    for a in [Action::End, Action::Affinity(1)] {
        let o = apply(4, a);
        assert!(!o.ok && !o.needs_admin && o.message.unwrap().contains("Windows needs"), "{a:?}");
    }
}

#[test]
fn a_pid_counts_as_the_same_program_only_when_its_image_still_matches() {
    let chrome = r"C:\Program Files\Google\Chrome\Application\chrome.exe";
    assert!(same_program(Some(chrome), chrome));
    assert!(same_program(Some(&chrome.to_ascii_uppercase()), chrome), "paths compare without case");
    assert!(!same_program(Some(r"C:\Windows\System32\notepad.exe"), chrome), "a reused pid is refused");
    assert!(same_program(Some(chrome), ""), "the list had no path for it: nothing to compare");
    assert!(same_program(None, chrome), "unreadable here: the elevated guard still refuses critical ones");
}

#[test]
fn a_plain_child_process_is_not_marked_critical_by_windows() {
    let mut c = child();
    assert_eq!(breaks_on_termination(c.id()), Some(false));
    let _ = c.kill();
    let _ = c.wait();
}

#[test]
fn outcome_json_matches_the_contract() {
    assert_eq!(Outcome::done().to_json(), json!({"ok": true}));
    assert_eq!(Outcome::needs_admin().to_json()["needsAdmin"], true);
    assert_eq!(Outcome::failed("x").to_json(), json!({"ok": false, "message": "x"}));
}

#[test]
fn live_actions_on_our_own_child_process() {
    let mut c = child();
    let pid = c.id();
    assert!(image(pid).unwrap().to_ascii_lowercase().ends_with("ping.exe"));
    let i = info(pid);
    assert_eq!(i.priority, Some("normal"));
    assert!(!i.elevated || is_elevated_self(), "a child of an unelevated test is not elevated");

    assert_eq!(apply(pid, Action::Priority(0x4000)), Outcome::done());
    assert_eq!(info(pid).priority, Some("below_normal"));
    assert_eq!(apply(pid, Action::Affinity(1)), Outcome::done());
    assert_eq!(info(pid).affinity, Some(1));
    assert!(!apply(pid, Action::Affinity(1 << 63)).ok || std::thread::available_parallelism().unwrap().get() == 64, "no 64th core");
    assert_eq!(apply(pid, Action::Trim), Outcome::done());
    assert_eq!(apply(pid, Action::End), Outcome::done());
    assert_eq!(c.wait().unwrap().code(), Some(1));
}

fn is_elevated_self() -> bool {
    info(std::process::id()).elevated
}
