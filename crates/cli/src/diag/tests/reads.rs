use super::*;
use serde_json::json;
use supercharge_core::diag::{HeatCause, HeatState, Leak, Series, StutterFile, StutterKind, Suspect, ThrottleReason};

fn file(id: u64, kind: StutterKind, app: &str, top: Option<&str>) -> StutterFile {
    let suspects = top.map(|n| vec![Suspect { name: n.into(), pid: 9, score: 80, evidence: vec!["Disk 150 MB/s in the last 10 s".into()] }]).unwrap_or_default();
    StutterFile { id, t: id / 1_000, kind, app: app.into(), window_s: 300, suspects, series: Series::default() }
}

#[test]
fn stutters_list_newest_first_with_a_summary_and_top_suspect() {
    let v = list_json(vec![file(1_000, StutterKind::Hang, "chrome", Some("Updater.exe")), file(5_000, StutterKind::Frame, "Fortnite", None)]);
    assert_eq!(
        v,
        json!([
            {"id": 5_000, "t": 5, "kind": "frame", "app": "Fortnite", "summary": "Fortnite stuttered"},
            {"id": 1_000, "t": 1, "kind": "hang", "app": "chrome", "summary": "chrome stopped responding", "topSuspect": "Updater.exe"},
        ])
    );
}

#[test]
fn a_stutter_id_is_a_number_never_a_path() {
    assert_eq!(stutter_id(&json!({"id": 1_762_603_200_000u64})), Ok(1_762_603_200_000));
    assert_eq!(stutter_id(&json!({"id": "1762603200000"})), Ok(1_762_603_200_000));
    for bad in [json!({"id": "..\\..\\secret"}), json!({"id": -1}), json!({}), json!({"id": "12.json"})] {
        assert!(stutter_id(&bad).is_err(), "{bad}");
    }
}

#[test]
fn stutter_files_read_back_from_a_folder_and_junk_is_skipped() {
    let dir = std::env::temp_dir().join(format!("sc-cli-stutters-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let f = file(1_762_603_200_000, StutterKind::Hang, "chrome", Some("Updater.exe"));
    std::fs::write(dir.join("1762603200000.json"), serde_json::to_vec(&f).unwrap()).unwrap();
    std::fs::write(dir.join("1762603300000.json"), "not json").unwrap();
    std::fs::write(dir.join("notes.txt"), "{}").unwrap();
    assert_eq!(read_all(&dir), vec![f.clone()]);
    assert_eq!(read_one(&dir, 1_762_603_200_000), Ok(f));
    assert!(read_one(&dir, 42).is_err());
    assert!(read_all(&dir.join("missing")).is_empty(), "no folder yet: no stutters");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn heat_status_names_the_cause_and_advice_of_the_chip_slowed_longest() {
    let h = HeatState { cpu_pct_of_max: Some(71.0), gpu_temp_c: Some(84.0), gpu_reasons: vec![ThrottleReason::Thermal], gpu_slow_s: 40, cause: Some(HeatCause::Fan), ..HeatState::default() };
    let v = heat_json(&h);
    assert_eq!(v["cpu"], json!({"pctOfMax": 71.0, "slowS": 0}));
    assert_eq!(v["gpu"], json!({"tempC": 84.0, "reasons": ["thermal"], "slowS": 40}));
    assert_eq!(v["cause"], "fan");
    assert!(v["advice"].as_str().unwrap().contains("fan curve"));
    let calm = heat_json(&HeatState::default());
    assert!(calm.get("cause").is_none() && calm.get("advice").is_none(), "{calm}");
}

#[test]
fn leaks_list_uses_the_contract_names() {
    let v = leaks_json(&[Leak { pid: 7, name: "Discord.exe".into(), private_bytes: 4 << 30, growth_bytes: 3 << 30, since_t: 1, mb_per_h: 400.0 }]);
    assert_eq!(v, json!([{"pid": 7, "name": "Discord.exe", "privateBytes": 4u64 << 30, "growthBytes": 3u64 << 30, "sinceT": 1, "mbPerH": 400.0}]));
}

#[test]
fn local_times_read_as_hours_and_minutes() {
    let s = local_hhmm(1_762_603_200);
    assert!(s.len() == 5 && s.as_bytes()[2] == b':' && s[..2].parse::<u8>().unwrap() < 24 && s[3..].parse::<u8>().unwrap() < 60, "{s}");
    assert_eq!(local_hhmm(1_762_603_200 + 60).len(), 5);
}
