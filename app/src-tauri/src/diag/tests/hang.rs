use super::*;

#[test]
fn d2_a_two_second_hang_marks_once() {
    let mut w = HangWatch::default();
    assert!(!w.observe(1, Some(1_000), HANG_MS), "not yet 2 s");
    assert!(w.observe(1, Some(2_000), HANG_MS), "2 s without an answer");
    assert!(!w.observe(1, Some(5_000), HANG_MS), "the same hang marks once");
    assert!(!w.observe(2, None, HANG_MS), "another window in front, responding");
    assert!(!w.observe(1, Some(2_000), HANG_MS), "back to the same hung window: still the same hang");
    assert!(!w.observe(1, None, HANG_MS), "it answers again");
    assert!(w.observe(1, Some(2_000), HANG_MS), "a new hang marks again");
    assert!(w.observe(3, Some(2_000), HANG_MS), "a different window hanging is its own hang");
}

#[test]
fn quality_6_a_sensitive_profile_marks_a_shorter_hang() {
    let (normal, sensitive) = (hang_limit_ms(RecorderSensitivity::Normal), hang_limit_ms(RecorderSensitivity::Sensitive));
    assert_eq!(normal, HANG_MS);
    assert!(sensitive < normal, "sensitive must mark earlier: {sensitive} ms against {normal} ms");
    assert!(!HangWatch::default().observe(1, Some(sensitive), normal), "a 1 s stall is no hang as usual");
    assert!(HangWatch::default().observe(1, Some(sensitive), sensitive), "it is one while a Sensitive profile is on");
}
