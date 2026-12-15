use super::*;
use supercharge_core::tools::{Host, TOOLS};

#[test]
fn m1_every_both_tool_has_a_cli_handler_and_names_are_unique() {
    for t in TOOLS.iter().filter(|t| t.host == Host::Both) {
        assert!(handler(t.name).is_some(), "{} has no cli handler", t.name);
    }
    for (name, _) in HANDLERS {
        assert!(supercharge_core::tools::find(name).is_some_and(|t| t.host == Host::Both), "{name} is not a Both tool");
    }
    let mut names: Vec<_> = HANDLERS.iter().map(|(n, _)| *n).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), HANDLERS.len());
}

#[test]
fn iso_times_match_what_javascript_writes() {
    assert_eq!(time::iso(0), "1970-01-01T00:00:00.000Z");
    let t = time::parse("2026-11-09T01:05:01.761Z").unwrap();
    assert_eq!(time::iso(t), "2026-11-09T01:05:01.761Z");
    assert_eq!(time::parse("2024-02-29T23:59:59Z"), Some(1_709_251_199_000));
    assert_eq!(time::parse("yesterday"), None);
}

#[test]
fn cli_arguments_are_quoted_and_quotes_refused() {
    assert_eq!(elevated::command_line(&["apply-tweaks".into(), r"C:\Users\h a\o.json".into()]).unwrap(), r#""apply-tweaks" "C:\Users\h a\o.json""#);
    assert!(elevated::command_line(&["a\"b".into()]).is_err());
}

#[test]
fn this_pcs_process_table_reads_without_admin() {
    let procs = sys::processes();
    assert!(procs.iter().any(|p| p.pid == std::process::id() && p.start_ms > 0), "finds itself with a start time");
    assert!(procs.iter().any(|p| p.name.eq_ignore_ascii_case("explorer.exe") || p.name.eq_ignore_ascii_case("csrss.exe")));
    let (total, free) = sys::memory().unwrap();
    assert!(total > free && free > 0);
}
