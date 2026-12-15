use super::*;

const DAY: u64 = 86_400;
const NOW: u64 = 1_762_500_000;

/// Lines as `crates/service/src/profiles/files.rs` writes them: `null` outside any profile.
fn line(t: u64, from: Option<&str>, to: Option<&str>, undone: bool) -> String {
    serde_json::to_string(&json!({ "t": t, "from": from, "to": to, "app": "Fortnite", "undone": undone })).unwrap() + "\n"
}

fn ids(text: &str) -> Vec<String> {
    entries(text, NOW).into_iter().map(|e| e.id).collect()
}

#[test]
fn c6_the_services_null_lines_are_read_and_switches_back_are_not_listed() {
    let t = NOW - DAY;
    let text = line(t, None, Some("gaming"), false) + &line(t + 12, Some("gaming"), None, false);
    let all = entries(&text, NOW);
    assert_eq!(all.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), [format!("profile:{t}")]);
    assert!(all[0].title.contains("gaming") && all[0].detail.contains("Fortnite"), "{:?}", all[0]);
    assert!(all[0].undo.is_none(), "the PC already switched back, so there is nothing to undo");
}

#[test]
fn c6_undo_is_offered_only_while_the_last_switch_is_still_on() {
    let t = NOW - DAY;
    let on = line(t, None, Some("gaming"), false) + &line(t + 10, Some("gaming"), Some("ai"), false);
    let back = on.clone() + &line(t + 20, Some("ai"), None, false);
    let undone = line(t, None, Some("gaming"), false) + &line(t + 30, None, Some("ai"), true);
    let with_undo = |text: &str| entries(text, NOW).into_iter().filter(|e| e.undo.is_some()).map(|e| e.id).collect::<Vec<_>>();
    assert_eq!(with_undo(&on), [format!("profile:{}", t + 10)]);
    assert!(with_undo(&back).is_empty(), "a switch back ends the profile");
    assert!(with_undo(&undone).is_empty(), "an undone switch stays undone");
    assert!(can_undo(&on, &(t + 10).to_string()));
    assert!(!can_undo(&on, &t.to_string()), "an older switch already ended");
    assert!(!can_undo(&back, &(t + 10).to_string()), "Undo must not reach whatever profile is on now");
    assert!(!can_undo(&undone, &(t + 30).to_string()));
}

#[test]
fn c6_a_switch_still_on_is_listed_even_past_30_days() {
    let old = NOW - 31 * DAY;
    let all = entries(&line(old, None, Some("ai"), false), NOW);
    assert_eq!(all.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), [format!("profile:{old}")]);
    assert!(all[0].undo.is_some(), "the profile is still on, so it can still be undone");
}

#[test]
fn c6_undo_needs_the_service_to_agree_the_switch_is_still_on() {
    let t = NOW - DAY;
    let log = line(t, None, Some("gaming"), false);
    assert!(undo_ok(&log, Some(t), &t.to_string()));
    assert!(!undo_ok(&log, Some(t + 5), &t.to_string()), "the service switched again and the log lags");
    assert!(!undo_ok(&log, None, &t.to_string()), "nothing is on, or the service did not answer");
}

#[test]
fn c6_only_the_last_30_days_of_switches_are_listed() {
    let (old, recent) = (NOW - 31 * DAY, NOW - 29 * DAY);
    let text = line(old, None, Some("ai"), false) + &line(old + 5, Some("ai"), None, false) + &line(recent, None, Some("ai"), false) + "not json\n";
    assert_eq!(ids(&text), [format!("profile:{recent}")]);
}
