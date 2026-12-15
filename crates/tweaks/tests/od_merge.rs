//! Spec v0.5-library-sync, A5 merge (S22-S29): an optimizerDuck record against the live system.

use std::collections::HashMap;
use supercharge_tweaks::catalog::{self, Action, StartType};
use supercharge_tweaks::od_merge::{merge, Verdict};
use supercharge_tweaks::od_sync::parse_all;
use supercharge_tweaks::system::System;
use supercharge_tweaks::reg::Data;
use supercharge_tweaks::val::Val;

#[derive(Default)]
struct Fake(HashMap<String, Val>);

impl System for Fake {
    fn read(&self, a: &Action) -> Result<Val, String> {
        match self.0.get(&a.key()) {
            Some(v) => Ok(v.clone()),
            None if matches!(a, Action::Reg { .. }) => Ok(Val::Reg(Data::Absent)),
            None => Err(format!("{} not on this fake", a.key())),
        }
    }
    fn write(&self, _: &Action, _: &Val) -> Result<(), String> {
        Err("read-only fake".into())
    }
    fn service_start(&self, _: &str) -> Result<Option<StartType>, String> {
        Ok(None)
    }
    fn task_exists(&self, _: &str) -> Result<bool, String> {
        Ok(true)
    }
}

fn record(key: &str, extra: &str, steps: &str) -> supercharge_tweaks::od_sync::Record {
    let text = format!(
        r#"{{"OptimizationKey":"{key}","AppliedAt":"2026-11-18T10:00:00Z","AppVersion":"2.29.0","Operation":"Apply","RevertedAt":null,"Outcome":"Success","FailedCount":0{extra},"Steps":[{steps}]}}"#
    );
    parse_all(&[("a.json".into(), text)]).records.remove(0)
}

const MMCSS: &str = r#"{"Kind":"Change","Operation":"registry.write","Target":"HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Multimedia\\SystemProfile","ValueName":"AlwaysOn","ValueType":"DWord","NewValue":"1"}"#;
const MMCSS_KEY: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\AlwaysOn";

#[test]
fn s22_every_checkable_step_agreeing_is_set_by_od() {
    let mut sys = Fake::default();
    sys.0.insert(MMCSS_KEY.into(), Val::Reg(Data::Dword(1)));
    let v = merge(&record("OptimizeMultimediaScheduler", "", MMCSS), &sys, &[]);
    assert_eq!(v.verdict, Verdict::SetByOd);
    assert!(v.differing.is_empty());
}

#[test]
fn s23_one_differing_step_is_changed_since_and_names_it() {
    let mut sys = Fake::default();
    sys.0.insert(MMCSS_KEY.into(), Val::Reg(Data::Dword(0)));
    let v = merge(&record("OptimizeMultimediaScheduler", "", MMCSS), &sys, &[]);
    assert_eq!((v.verdict, v.differing), (Verdict::ChangedSince, vec![MMCSS_KEY.to_string()]));
}

#[test]
fn s24_reverted_and_failed_records_pass_through_without_a_read() {
    let sys = Fake::default();
    let rev = supercharge_tweaks::od_sync::Record { state: supercharge_tweaks::od_sync::RecState::Reverted, ..record("OptimizeMultimediaScheduler", "", MMCSS) };
    assert_eq!(merge(&rev, &sys, &[]).verdict, Verdict::Reverted);
    let failed = record("OptimizeMultimediaScheduler", "", MMCSS);
    let failed = supercharge_tweaks::od_sync::Record { state: supercharge_tweaks::od_sync::RecState::Failed, ..failed };
    assert_eq!(merge(&failed, &sys, &[]).verdict, Verdict::Failed);
}

#[test]
fn s25_no_checkable_step_is_unverified() {
    let only = r#"{"Kind":"Skip","Operation":"service.startup","Target":"ALG"},{"Kind":"NotApplicable","Operation":"registry.delete","Target":"HKCU\\A","ValueName":"V"},{"Kind":"Change","Operation":"usb.power","NewValue":"3"},{"Kind":"Change","Operation":"firmware.flash"}"#;
    assert_eq!(merge(&record("DisableUSBPowerSaving", "", only), &Fake::default(), &[]).verdict, Verdict::Unverified);
}

#[test]
fn s26_automatic_delayed_start_needs_start_2_and_delayed_autostart_1() {
    let step = r#"{"Kind":"Change","Operation":"service.startup","Target":"BITS","NewValue":"AutomaticDelayedStart"}"#;
    let mut sys = Fake::default();
    sys.0.insert("service:BITS".into(), Val::Start(StartType::Auto));
    let rec = record("ConfigureServices", "", step);
    assert_eq!(merge(&rec, &sys, &[]).verdict, Verdict::ChangedSince, "DelayedAutostart absent");
    sys.0.insert(r"HKLM\SYSTEM\CurrentControlSet\Services\BITS\DelayedAutostart".into(), Val::Reg(Data::Dword(1)));
    assert_eq!(merge(&rec, &sys, &[]).verdict, Verdict::SetByOd);
}

#[test]
fn s27_minus_one_dword_and_long_hive_names_match() {
    let step = r#"{"Kind":"Change","Operation":"registry.write","Target":"HKEY_CURRENT_USER\\Software\\A","ValueName":"V","ValueType":"DWord","NewValue":"-1"}"#;
    let mut sys = Fake::default();
    sys.0.insert(r"HKCU\Software\A\V".into(), Val::Reg(Data::Dword(4_294_967_295)));
    assert_eq!(merge(&record("DisableTelemetry", "", step), &sys, &[]).verdict, Verdict::SetByOd);
}

#[test]
fn s28_a_delete_agrees_only_while_the_value_is_absent() {
    let step = r#"{"Kind":"Change","Operation":"registry.delete","Target":"HKCU\\SOFTWARE\\Microsoft\\Siuf\\Rules","ValueName":"PeriodInNanoSeconds"}"#;
    let rec = record("DisableTelemetry", "", step);
    let mut sys = Fake::default();
    assert_eq!(merge(&rec, &sys, &[]).verdict, Verdict::SetByOd);
    sys.0.insert(r"HKCU\SOFTWARE\Microsoft\Siuf\Rules\PeriodInNanoSeconds".into(), Val::Reg(Data::Dword(5)));
    assert_eq!(merge(&rec, &sys, &[]).verdict, Verdict::ChangedSince);
}

#[test]
fn a_task_step_checks_the_task_state() {
    let step = r#"{"Kind":"Change","Operation":"task.disable","Target":"\\Microsoft\\Windows\\Application Experience\\MareBackup","NewValue":"Disabled"}"#;
    let mut sys = Fake::default();
    sys.0.insert(r"task:\Microsoft\Windows\Application Experience\MareBackup".into(), Val::Task(false));
    assert_eq!(merge(&record("DisableTelemetry", "", step), &sys, &[]).verdict, Verdict::SetByOd);
    sys.0.insert(r"task:\Microsoft\Windows\Application Experience\MareBackup".into(), Val::Task(true));
    assert_eq!(merge(&record("DisableTelemetry", "", step), &sys, &[]).verdict, Verdict::ChangedSince);
}

#[test]
fn s29_hibernate_and_fast_startup_is_judged_by_its_catalog_entries() {
    let entries: Vec<&catalog::Tweak> = catalog::all().tweaks.iter().filter(|t| t.od_key.as_deref() == Some("DisableHibernateAndFastStartup")).collect();
    assert_eq!(entries.len(), 2);
    let rec = record("DisableHibernateAndFastStartup", "", "");
    let mut sys = Fake::default();
    assert_eq!(merge(&rec, &sys, &entries).verdict, Verdict::ChangedSince, "nothing set yet");
    for t in &entries {
        for a in &t.actions {
            sys.0.insert(a.key(), a.target(true).unwrap());
        }
    }
    assert_eq!(merge(&rec, &sys, &entries).verdict, Verdict::SetByOd);
}

#[test]
fn a_step_that_cannot_be_read_keeps_the_key_from_set_by_od() {
    let task = r#"{"Kind":"Change","Operation":"task.disable","Target":"\\Microsoft\\Windows\\Application Experience\\MareBackup","NewValue":"Disabled"}"#;
    let mut sys = Fake::default();
    sys.0.insert(MMCSS_KEY.into(), Val::Reg(Data::Dword(1)));
    let v = merge(&record("OptimizeMultimediaScheduler", "", &format!("{MMCSS},{task}")), &sys, &[]);
    assert_eq!(v.verdict, Verdict::Unverified, "the task read fails on this fake, so not every step was confirmed");
}
