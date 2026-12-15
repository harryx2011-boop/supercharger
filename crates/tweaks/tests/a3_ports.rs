//! v0.5 A3: the steps optimizerDuck takes that Supercharger lacked ("partly" rows in
//! docs/specs/v0.5-library-sync.md), ported as entries with facts only and a credit each.

use supercharge_tweaks::catalog::{self, Action, Tweak};

const CREDIT: &str = "optimizerDuck (GPL-3.0), facts only";

fn entry(id: &str) -> &'static Tweak {
    catalog::all().tweaks.iter().find(|t| t.id == id).unwrap_or_else(|| panic!("missing entry {id}"))
}

fn writes(t: &Tweak, key: &str, value: &str) -> bool {
    t.actions.iter().any(|a| matches!(a, Action::Reg { key: k, value: v, .. } if k == key && v == value))
}

fn ported(id: &str, od_key: &str) -> &'static Tweak {
    let t = entry(id);
    assert_eq!(t.od_key.as_deref(), Some(od_key), "{id} odKey");
    assert_eq!(t.credit.as_deref(), Some(CREDIT), "{id} credit");
    t
}

fn task(t: &Tweak, path: &str) -> bool {
    t.actions.iter().any(|a| matches!(a, Action::Task { path: p, on: false } if p == path))
}

fn service(t: &Tweak, name: &str) -> bool {
    t.actions.iter().any(|a| matches!(a, Action::Service { name: n, .. } if n == name))
}

#[test]
fn a3_privacy_telemetry_errors_ads_location_cortana_content() {
    let ae = r"\Microsoft\Windows\Application Experience\";
    let t = ported("task-app-experience-off", "DisableTelemetry");
    for name in ["MareBackup", "StartupAppTask"] {
        assert!(task(t, &format!("{ae}{name}")), "{name}");
    }
    // Gone on Windows 11 26200 (review 2026-11-18); a missing task fails the whole tweak today.
    for name in ["Microsoft Compatibility Appraiser", "ProgramDataUpdater"] {
        assert!(!task(t, &format!("{ae}{name}")), "{name} must not be in the entry until missing tasks are skipped");
    }
    let s = ported("svc-telemetry-extra-off", "DisableTelemetry");
    assert!(service(s, "DcpSvc") && service(s, "diagnosticshub.standardcollector.service"));

    assert!(writes(ported("wer-off-machine", "DisableErrorReporting"), r"HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting", "Disabled"));
    let d = ported("task-diagnosis-off", "DisableErrorReporting");
    assert!(task(d, r"\Microsoft\Windows\DiskDiagnostic\Microsoft-Windows-DiskDiagnosticResolver"));
    assert!(task(d, r"\Microsoft\Windows\Diagnosis\Scheduled"));

    assert!(writes(ported("advertising-id-off-machine", "DisableAdvertisingAndSuggestions"), r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled"));
    assert!(writes(ported("location-user-off", "DisableLocationAndSensors"), r"HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\location", "Value"));
    let c = ported("cortana-consent-off", "DisableCortana");
    assert!(writes(c, r"HKCU\Software\Microsoft\Windows\CurrentVersion\Search", "CortanaConsent2"));
    assert_eq!(c.when.as_ref().and_then(|w| w.max_build), Some(21999));
    assert!(writes(ported("suggested-content-off", "DisableContentDeliveryManager"), r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-353698Enabled"));
}

#[test]
fn a3_autologgers_off() {
    let t = ported("autologgers-off", "DisableAutoLogger");
    assert!(!t.expert, "expert means less security or driver edits (tests/catalog.rs); loggers are neither");
    for n in ["AppModel", "Cellcore", "CloudExperienceHostOobe", "DataMarket", "DiagLog", "Diagtrack-Listener", "LwtNetLog", "SQMLogger", "WdiContextLog", "WiFiSession"] {
        assert!(writes(t, &format!(r"HKLM\SYSTEM\CurrentControlSet\Control\WMI\Autologger\{n}"), "Start"), "{n}");
    }
}

#[test]
fn a3_power_plan_surge_has_the_plan_settings_supercharger_lacked() {
    let t = ported("power-plan-surge", "InstallOptimizerDuckPowerPlan");
    let got: Vec<(&str, u32)> = t
        .actions
        .iter()
        .filter_map(|a| match a {
            Action::Power { setting, on, .. } => Some((setting.as_str(), *on)),
            _ => None,
        })
        .collect();
    let want = [
        ("d639518a-e56d-4345-8af2-b9f32fb26109", 0),
        ("d3d55efd-c1ff-424e-9dc3-441be7833010", 0),
        ("fc7372b6-ab2d-43ee-8797-15e9841f2cca", 0),
        ("0853a681-27c8-4100-a2fd-82013e970683", 0),
        ("d4e98f31-5ffe-4ce1-be31-1b38b384c009", 0),
        ("d502f7ee-1dc7-4efd-a55d-f04b6f5c0545", 0),
        ("2bfc24f9-5ea2-4801-8213-3dbae01aa39d", 3),
        ("06cadf0e-64ed-448a-8927-ce7bf90eb35d", 0),
        ("3b04d4fd-1cc7-4f23-ab1c-d1337819c4bb", 0),
        ("40fbefc7-2e9d-4d25-a185-0cfd8574bac6", 0),
        ("465e1f50-b610-473a-ab58-00d1077dc418", 3),
        ("4b92d758-5a24-4851-a470-815d78aee119", 100),
    ];
    assert_eq!(got, want);
}

fn min_build(t: &Tweak) -> Option<u32> {
    t.when.as_ref().and_then(|w| w.min_build)
}

#[test]
fn a3_ai_recall_click_to_do_and_copilot() {
    let r = ported("recall-user-off", "DisableRecall");
    assert!(writes(r, r"HKCU\Software\Policies\Microsoft\Windows\WindowsAI", "DisableAIDataAnalysis"));
    assert!(writes(r, r"HKCU\Software\Policies\Microsoft\Windows\WindowsAI", "TurnOffSavingSnapshots"));
    assert_eq!(min_build(r), Some(26100));

    let c = ported("click-to-do-user-off", "DisableClickToDo");
    assert!(writes(c, r"HKCU\Software\Policies\Microsoft\Windows\WindowsAI", "DisableClickToDo"));
    assert_eq!(min_build(c), Some(26100));
    assert_eq!(min_build(entry("click-to-do-off")), Some(26100));

    let p = ported("copilot-off-all-users", "DisableCopilot");
    assert!(writes(p, r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot"));
    assert!(writes(p, r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Shell Extensions\Blocked", "{CB3B0003-8088-4EDE-8769-8B354AB2FF8C}"));
    assert_eq!(min_build(p), Some(22000));
    assert_eq!(min_build(entry("copilot-off")), Some(19044), "Microsoft lists TurnOffWindowsCopilot for Windows 10 21H2 and later");
}
