//! System backends that can be checked without changing the machine.

use supercharge_tweaks::sys;

#[test]
fn task_state_comes_from_settings_not_triggers() {
    let on = "<Task><Triggers><LogonTrigger><Enabled>false</Enabled></LogonTrigger></Triggers><Settings><Enabled>true</Enabled></Settings></Task>";
    let off = "<Task><Settings><Hidden>true</Hidden><Enabled>false</Enabled></Settings></Task>";
    assert_eq!(sys::enabled_in_xml(on), Some(true));
    assert_eq!(sys::enabled_in_xml(off), Some(false));
    assert_eq!(sys::enabled_in_xml("<Task><Settings></Settings></Task>"), Some(true), "absent means enabled");
    assert_eq!(sys::enabled_in_xml("ERROR"), None);
}

#[test]
fn tests_run_unelevated() {
    // The suite must never be able to write HKLM or real services; this documents the assumption.
    assert!(!sys::is_elevated(), "run the tests from an unelevated shell");
}

#[test]
fn a_registered_task_exists_and_an_unregistered_one_does_not() {
    assert_eq!(sys::task_exists(r"\Microsoft\Windows\Defrag\ScheduledDefrag"), Ok(true));
    assert_eq!(sys::task_exists(r"\Microsoft\Windows\SuperchargerTest\NoSuchTask"), Ok(false));
}
