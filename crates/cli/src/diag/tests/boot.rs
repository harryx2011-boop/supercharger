use super::*;
use serde_json::json;
use supercharge_core::diag::{BootDelay, BootDelayKind};
use supercharge_core::protocol::Boot;

fn d(t: u64, name: &str, kind: BootDelayKind, ms: u32) -> BootDelay {
    BootDelay { t, event_id: 101, name: name.into(), kind, ms }
}

fn boots(ms: &[u32]) -> Vec<Boot> {
    ms.iter().enumerate().map(|(i, &ms)| Boot { t: 1_000 + i as u64 * 86_400, ms }).collect()
}

#[test]
fn boot_explain_ranks_what_cost_the_most_seconds_with_its_fix() {
    let delays = vec![
        d(1_000, "OneDrive.exe", BootDelayKind::App, 4_000),
        d(87_400, "OneDrive.exe", BootDelayKind::App, 2_000),
        d(87_400, "WSearch", BootDelayKind::Service, 5_000),
        d(87_400, "slow.sys", BootDelayKind::Driver, 1_000),
        d(87_400, "Teams.exe", BootDelayKind::App, 500),
    ];
    let startup = vec![("0123456789abcdef".to_string(), r#""C:\Users\h\AppData\Local\Microsoft\OneDrive\OneDrive.exe" /background"#.to_string())];
    let display = |s: &str| (s == "WSearch").then(|| "Windows Search".to_string());
    let v = explain(&boots(&[30_000, 31_000]), &delays, &startup, &display);
    assert_eq!(
        v["items"],
        json!([
            {"name": "OneDrive", "kind": "app", "ms": 3_000, "boots": 2, "fix": {"kind": "startup", "id": "0123456789abcdef"}},
            {"name": "Windows Search", "kind": "service", "ms": 5_000, "boots": 1, "fix": {"kind": "service", "id": "WSearch"}},
            {"name": "slow.sys", "kind": "driver", "ms": 1_000, "boots": 1},
            {"name": "Teams", "kind": "app", "ms": 500, "boots": 1},
        ])
    );
    assert_eq!(v["boots"], json!([{"t": 1_000, "ms": 30_000}, {"t": 87_400, "ms": 31_000}]));
}

#[test]
fn the_trend_compares_the_newer_half_of_the_boots_with_the_older() {
    let trend = |ms: &[u32]| explain(&boots(ms), &[], &[], &|_| None)["trend"].clone();
    assert_eq!(trend(&[30_000, 31_000, 40_000, 42_000]), json!("slower"));
    assert_eq!(trend(&[40_000, 42_000, 30_000, 31_000]), json!("faster"));
    assert_eq!(trend(&[30_000, 31_000, 30_500, 31_500]), json!("same"));
    assert_eq!(trend(&[30_000, 60_000, 30_000]), json!(null), "too few boots to call");
}
