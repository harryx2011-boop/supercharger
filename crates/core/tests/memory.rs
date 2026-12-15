// Ported from D:\ResourceManager\src\memory\lib.test.js (plan step 5). Same cases, same numbers.

use supercharge_core::games::{Game, GAMES};
use supercharge_core::memory::*;

const TEST_GAMES: &[Game] = &[
    Game { name: "Roblox", exe: "RobloxPlayerBeta.exe" },
    Game { name: "Geometry Dash", exe: "GeometryDash.exe" },
];

fn proc(name: &str, pid: u32, mb: u64) -> Proc {
    Proc { name: name.into(), pid, mb }
}

#[test]
fn top_processes_groups_by_name_and_sorts_by_memory() {
    let rows = [proc("chrome.exe", 1, 300), proc("Code.exe", 2, 500), proc("chrome.exe", 3, 400)];
    assert_eq!(top_processes(&rows, 1), [ProcGroup { name: "chrome.exe".into(), count: 2, mb: 700 }]);
    assert_eq!(top_processes(&rows, 10).len(), 2);
}

#[test]
fn skip_names_covers_every_game_and_discord_lower_case() {
    let skip = skip_names(TEST_GAMES);
    assert!(skip.contains(&"robloxplayerbeta.exe".to_string()));
    assert!(skip.contains(&"geometrydash.exe".to_string()));
    assert!(skip.contains(&"discord.exe".to_string()));
}

#[test]
fn running_game_finds_a_game_by_exe_name_any_case() {
    assert_eq!(running_game(&["code.exe", "ROBLOXPLAYERBETA.EXE"], TEST_GAMES), Some("Roblox"));
    assert_eq!(running_game(&["code.exe"], TEST_GAMES), None);
}

#[test]
fn low_memory_needs_a_fresh_sample_under_the_limit() {
    let now = 1_000_000_000;
    assert!(low_memory(Some(&Sample { t: now - 60_000, free_pct: 18.0 }), now, LOW_PCT));
    assert!(!low_memory(Some(&Sample { t: now - 60_000, free_pct: 40.0 }), now, LOW_PCT));
    assert!(!low_memory(Some(&Sample { t: now - 11 * 60_000, free_pct: 18.0 }), now, LOW_PCT));
    assert!(!low_memory(None, now, LOW_PCT));
}

#[test]
fn should_auto_clean_waits_out_the_cooldown() {
    let now = 1_000_000_000;
    let low = Sample { t: now, free_pct: 20.0 };
    assert!(should_auto_clean(Some(&low), None, now, LOW_PCT));
    assert!(!should_auto_clean(Some(&low), Some(now - 5 * 60_000), now, LOW_PCT));
    assert!(should_auto_clean(Some(&low), Some(now - 16 * 60_000), now, LOW_PCT));
    assert!(!should_auto_clean(Some(&Sample { t: now, free_pct: 30.0 }), None, now, LOW_PCT));
}

#[test]
fn summarize_history_keeps_the_window_and_caps_points_at_48() {
    let now = 100 * 3_600_000;
    let mut lines: Vec<String> = (0..200u64)
        .map(|i| format!(r#"{{"t":{},"freePct":{},"freeMB":5000}}"#, now - i * 300_000, 30 + i % 10))
        .collect();
    lines.push(format!(r#"{{"t":{},"auto":true,"freedMB":900}}"#, now - 1000));
    lines.push("not json".into());
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let s = summarize_history(&refs, 24, now);
    assert_eq!(s.samples, 200);
    assert_eq!(s.min, Some(30.0));
    assert_eq!(s.auto_cleans, 1);
    assert!(s.points.len() <= 48);
    assert_eq!(s.now, Some(30.0));
}

#[test]
fn summarize_history_drops_samples_older_than_the_window() {
    let now = 10 * 3_600_000;
    let lines = [
        format!(r#"{{"t":{},"freePct":10}}"#, now - 2 * 3_600_000),
        format!(r#"{{"t":{},"freePct":50}}"#, now - 60_000),
    ];
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let s = summarize_history(&refs, 1, now);
    assert_eq!(s.samples, 1);
    assert_eq!(s.min, Some(50.0));
}

#[test]
fn summarize_history_with_no_samples_reports_nothing() {
    let s = summarize_history(&[], 24, 1_000);
    assert_eq!((s.samples, s.now, s.min, s.avg, s.points.len()), (0, None, None, None, 0));
}

#[test]
fn optimize_waits_60_seconds_between_runs_for_every_caller() {
    let now = 1_000_000_000;
    assert_eq!(optimize_wait(None, now), None);
    assert_eq!(optimize_wait(Some(now - 1_000), now), Some(59));
    assert_eq!(optimize_wait(Some(now - 59_500), now), Some(1));
    assert_eq!(optimize_wait(Some(now - 60_000), now), None);
}

#[test]
fn harrys_games_are_all_skipped() {
    let skip = skip_names(GAMES);
    for exe in ["robloxplayerbeta.exe", "fortniteclient-win64-shipping.exe", "geometrydash.exe", "stardew valley.exe", "stardewmoddingapi.exe"] {
        assert!(skip.contains(&exe.to_string()), "{exe}");
    }
}
