//! Spec v0.5-library-sync, A4: the pure parser for optimizerDuck's History records (S10-S21).

use supercharge_tweaks::od_sync::{parse_all, RecState, StepOp};

fn rec(key: &str, at: &str, extra: &str) -> String {
    format!(
        r#"{{"Id":"x","OptimizationKey":"{key}","AppliedAt":"{at}","AppVersion":"2.29.0","Operation":"Apply","RevertedAt":null,"Outcome":"Success","FailedCount":0{extra},
"Steps":[{{"Index":1,"Kind":"Change","Operation":"registry.write","Target":"HKLM\\SOFTWARE\\A","ValueName":"V","ValueType":"DWord","NewValue":"1"}}]}}"#
    )
}

fn files(list: &[(&str, String)]) -> Vec<(String, String)> {
    list.iter().map(|(n, t)| (n.to_string(), t.clone())).collect()
}

const T1: &str = "2026-11-18T10:54:47.907773-05:00";

#[test]
fn s10_a_successful_apply_is_applied_with_its_time_and_version() {
    let p = parse_all(&files(&[("a.json", rec("DisableCopilot", T1, ""))]));
    let r = &p.records[0];
    assert_eq!((r.key.as_str(), r.state, r.at.as_str(), r.app_version.as_deref()), ("DisableCopilot", RecState::Applied, T1, Some("2.29.0")));
    assert!(r.known);
    assert_eq!(r.steps[0].op, StepOp::RegistryWrite);
    assert_eq!((r.steps[0].kind.as_str(), r.steps[0].new_value.as_deref()), ("Change", Some("1")));
}

#[test]
fn s11_a_reverted_record_is_reverted() {
    let t = rec("DisableCopilot", T1, "").replace(r#""RevertedAt":null"#, r#""RevertedAt":"2026-11-18T11:00:00-05:00""#);
    assert_eq!(parse_all(&files(&[("a.json", t)])).records[0].state, RecState::Reverted);
}

#[test]
fn s12_a_non_success_outcome_or_a_failed_step_count_is_failed() {
    let other = rec("DisableCopilot", T1, "").replace(r#""Outcome":"Success""#, r#""Outcome":"PartialSuccess""#);
    let counted = rec("DisableCortana", T1, "").replace(r#""FailedCount":0"#, r#""FailedCount":2"#);
    let p = parse_all(&files(&[("a.json", other), ("b.json", counted)]));
    assert!(p.records.iter().all(|r| r.state == RecState::Failed), "{:?}", p.records);
}

#[test]
fn s13_the_later_instant_wins_whatever_the_read_order() {
    let older_reverted = rec("DisableCopilot", "2026-11-18T16:00:00Z", "").replace(r#""RevertedAt":null"#, r#""RevertedAt":"2026-11-18T16:01:00Z""#);
    let newer_applied = rec("DisableCopilot", "2026-11-18T11:30:00-05:00", "");
    for order in [[("z.json", older_reverted.clone()), ("a.json", newer_applied.clone())], [("a.json", newer_applied.clone()), ("z.json", older_reverted.clone())]] {
        let p = parse_all(&files(&order));
        assert_eq!(p.records.len(), 1);
        assert_eq!(p.records[0].state, RecState::Applied, "11:30-05:00 is 16:30Z, later than 16:00Z");
    }
}

#[test]
fn s14_extra_fields_are_ignored() {
    let extra = rec("DisableCopilot", T1, r#","Brand":"new","Nested":{"a":[1,2]}"#).replace(r#""NewValue":"1""#, r#""NewValue":"1","Shiny":true"#);
    let p = parse_all(&files(&[("a.json", extra)]));
    assert_eq!(p.records[0].state, RecState::Applied);
    assert!(p.unreadable.is_empty() && p.unsupported.is_empty());
}

#[test]
fn s15_an_unknown_key_is_kept_and_listed() {
    let p = parse_all(&files(&[("a.json", rec("SomethingNew", T1, ""))]));
    assert_eq!((p.records[0].key.as_str(), p.records[0].known), ("SomethingNew", false));
    assert_eq!(p.unknown_keys, vec!["SomethingNew".to_string()]);
}

#[test]
fn s16_bad_files_are_listed_and_the_rest_still_parse() {
    let good = rec("DisableCopilot", T1, "");
    let p = parse_all(&files(&[
        ("good.json", good.clone()),
        ("cut.json", good[..good.len() / 2].to_string()),
        ("junk.json", "not json".into()),
        ("array.json", "[1,2]".into()),
        ("nokey.json", good.replace(r#""OptimizationKey":"DisableCopilot","#, "")),
        ("noat.json", good.replace(&format!(r#""AppliedAt":"{T1}","#), "")),
    ]));
    assert_eq!(p.records.len(), 1);
    let mut bad: Vec<&str> = p.unreadable.iter().map(|x| x.file.as_str()).collect();
    bad.sort();
    assert_eq!(bad, ["array.json", "cut.json", "junk.json", "noat.json", "nokey.json"]);
    assert!(p.unreadable.iter().all(|x| !x.reason.is_empty()));
}

#[test]
fn s17_a_utf8_bom_is_accepted() {
    let p = parse_all(&files(&[("a.json", format!("\u{feff}{}", rec("DisableCopilot", T1, "")))]));
    assert_eq!(p.records.len(), 1);
}

#[test]
fn s18_same_major_parses_a_new_major_is_unsupported_and_none_parses() {
    let minor = rec("DisableCopilot", T1, "").replace("2.29.0", "2.30.1");
    let major = rec("DisableCortana", T1, "").replace("2.29.0", "3.0.0");
    let none = rec("DisableRecall", T1, "").replace(r#""AppVersion":"2.29.0","#, "");
    let p = parse_all(&files(&[("a.json", minor), ("b.json", major), ("c.json", none)]));
    let keys: Vec<&str> = p.records.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys, ["DisableCopilot", "DisableRecall"]);
    assert_eq!(p.records[1].app_version, None);
    assert_eq!(p.unsupported.len(), 1);
    assert_eq!(p.unsupported[0].file, "b.json");
}

#[test]
fn s19_an_operation_other_than_apply_is_unsupported() {
    let t = rec("DisableCopilot", T1, "").replace(r#""Operation":"Apply""#, r#""Operation":"Revert""#);
    let p = parse_all(&files(&[("a.json", t)]));
    assert!(p.records.is_empty());
    assert_eq!(p.unsupported[0].file, "a.json");
}

#[test]
fn s20_no_files_give_an_empty_result() {
    let p = parse_all(&[]);
    assert!(p.records.is_empty() && p.unknown_keys.is_empty() && p.unreadable.is_empty() && p.unsupported.is_empty());
}

#[test]
fn s21_an_unknown_step_operation_is_kept_and_the_key_is_not_failed() {
    let t = rec("DisableCopilot", T1, "").replace("registry.write", "firmware.flash");
    let r = &parse_all(&files(&[("a.json", t)])).records[0];
    assert_eq!(r.state, RecState::Applied);
    assert_eq!(r.steps[0].op, StepOp::Unknown("firmware.flash".into()));
}

#[test]
fn every_seen_step_operation_maps_to_its_kind() {
    for (raw, op) in [
        ("registry.write", StepOp::RegistryWrite),
        ("registry.delete", StepOp::RegistryDelete),
        ("service.startup", StepOp::ServiceStartup),
        ("task.disable", StepOp::TaskDisable),
        ("power.planInstall", StepOp::PowerPlanInstall),
        ("usb.power", StepOp::UsbPower),
    ] {
        let t = rec("DisableCopilot", T1, "").replace("registry.write", raw);
        assert_eq!(parse_all(&files(&[("a.json", t)])).records[0].steps[0].op, op, "{raw}");
    }
}

/// Harry's real History folder, when present: every file parses, all keys are known. Run with `--ignored`.
#[test]
#[ignore]
fn live_history_folder_parses() {
    let Some(dir) = std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join(r"optimizerDuck\History")) else { return };
    let Ok(entries) = std::fs::read_dir(&dir) else { return };
    let files: Vec<(String, String)> = entries
        .flatten()
        .filter_map(|e| Some((e.file_name().to_string_lossy().into_owned(), std::fs::read_to_string(e.path()).ok()?)))
        .collect();
    let p = parse_all(&files);
    println!("{} files, {} keys: {:?}", files.len(), p.records.len(), p.records.iter().map(|r| (&r.key, r.state, r.steps.len())).collect::<Vec<_>>());
    assert!(p.unreadable.is_empty() && p.unsupported.is_empty(), "{:?} {:?}", p.unreadable, p.unsupported);
    assert!(p.unknown_keys.is_empty(), "{:?}", p.unknown_keys);
}

#[test]
fn a_newer_unsupported_record_hides_an_older_applied_one() {
    let older = rec("DisableCopilot", "2026-11-18T10:00:00Z", "");
    let newer_revert = rec("DisableCopilot", "2026-11-18T11:00:00Z", "").replace(r#""Operation":"Apply""#, r#""Operation":"Revert""#);
    let newer_major = rec("DisableCortana", "2026-11-18T11:00:00Z", "").replace("2.29.0", "3.0.0");
    let older_cortana = rec("DisableCortana", "2026-11-18T10:00:00Z", "");
    let p = parse_all(&files(&[("a.json", older), ("b.json", newer_revert), ("c.json", newer_major), ("d.json", older_cortana)]));
    assert!(p.records.is_empty(), "{:?}", p.records.iter().map(|r| &r.key).collect::<Vec<_>>());
    assert_eq!(p.unsupported.len(), 2);
}

#[test]
fn impossible_dates_and_signed_fields_are_unreadable() {
    for at in ["2026-02-31T10:00:00Z", "2026-+1-18T10:00:00Z", "2026-11-18T10:00:00+25:00"] {
        let p = parse_all(&files(&[("a.json", rec("DisableCopilot", at, ""))]));
        assert!(p.records.is_empty() && p.unreadable.len() == 1, "accepted {at}");
    }
}
