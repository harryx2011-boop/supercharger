//! `schtasks /Query /XML` text: the four answers, and the cache that keeps it to one process.
//! The fixture is real output from this tool (three Microsoft tasks, 2026-12-03).

use std::cell::Cell;
use std::time::Duration;

use supercharge_tweaks::task_list::{parse, state, Cache};

const OUT: &str = include_str!("fixtures/schtasks-query-xml.txt");
const ENABLED: &str = r"\Microsoft\Windows\Defrag\ScheduledDefrag";
const DISABLED: &str = r"\Microsoft\Windows\Application Experience\MareBackup";

#[test]
fn an_enabled_task_reads_enabled() {
    assert_eq!(state(&parse(OUT).unwrap(), ENABLED), Ok(Some(true)));
}

#[test]
fn a_disabled_task_reads_disabled() {
    assert_eq!(state(&parse(OUT).unwrap(), DISABLED), Ok(Some(false)));
}

#[test]
fn a_task_that_is_not_listed_is_missing_not_an_error() {
    assert_eq!(state(&parse(OUT).unwrap(), r"\Microsoft\Windows\SuperchargerTest\NoSuchTask"), Ok(None));
}

#[test]
fn every_task_in_the_output_is_found_and_names_ignore_case() {
    let t = parse(OUT).unwrap();
    assert_eq!(t.len(), 3);
    assert_eq!(state(&t, r"\microsoft\windows\defrag\scheduleddefrag"), Ok(Some(true)));
}

#[test]
fn a_task_without_readable_settings_is_an_error_for_that_task_only() {
    let text = "<Tasks>\n<!-- \\A -->\n<Task><Settings><Enabled>false</Enabled></Settings></Task>\n<!-- \\B -->\n<Task></Task>\n</Tasks>";
    let t = parse(text).unwrap();
    assert_eq!(state(&t, r"\A"), Ok(Some(false)));
    assert!(state(&t, r"\B").is_err());
}

#[test]
fn text_that_is_not_a_task_list_is_a_tool_failure() {
    assert!(parse("ERROR: Access is denied.").is_err());
    assert!(parse("").is_err());
}

#[test]
fn the_cache_runs_the_tool_once_per_window_and_again_after_clear() {
    let calls = Cell::new(0);
    let fetch = || {
        calls.set(calls.get() + 1);
        parse(OUT)
    };
    let cache = Cache::new();
    let ttl = Duration::from_secs(60);
    cache.get(ttl, fetch).unwrap();
    cache.get(ttl, fetch).unwrap();
    assert_eq!(calls.get(), 1);
    cache.clear();
    cache.get(ttl, fetch).unwrap();
    assert_eq!(calls.get(), 2);
}

#[test]
fn an_expired_answer_and_a_held_failure() {
    let calls = Cell::new(0);
    let cache = Cache::new();
    let bad = || {
        calls.set(calls.get() + 1);
        Err("schtasks: Access is denied.".to_string())
    };
    assert!(cache.get(Duration::from_secs(60), bad).is_err());
    assert!(cache.get(Duration::from_secs(60), bad).is_err());
    assert_eq!(calls.get(), 1, "a failure is held for the window");
    assert!(cache.get(Duration::ZERO, bad).is_err());
    assert_eq!(calls.get(), 2, "a zero window always asks again");
}
