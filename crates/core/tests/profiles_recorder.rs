//! Audit supercharger-quality-6: the recorder setting that counts is the active profile's.

use supercharge_core::profiles::{ActiveProfile, DialLevel, Profile, ProfilesState, RecorderSensitivity};

fn profile(id: &str, recorder: RecorderSensitivity) -> Profile {
    Profile { id: id.into(), name: id.into(), level: DialLevel::Max, pause_cleaner: false, recorder, games: false, triggers: vec![] }
}

fn state(active: Option<&str>) -> ProfilesState {
    ProfilesState {
        enabled: true,
        profiles: vec![profile("gaming", RecorderSensitivity::Sensitive), profile("ai", RecorderSensitivity::Normal)],
        active: active.map(|id| ActiveProfile { id: id.into(), app: "x.exe".into(), since_t: 1, previous: None }),
    }
}

#[test]
fn the_active_profiles_recorder_setting_is_the_one_that_counts() {
    assert_eq!(state(Some("gaming")).recorder(), RecorderSensitivity::Sensitive);
    assert_eq!(state(Some("ai")).recorder(), RecorderSensitivity::Normal);
}

#[test]
fn with_no_profile_in_force_or_an_unknown_one_the_recorder_is_normal() {
    assert_eq!(state(None).recorder(), RecorderSensitivity::Normal);
    assert_eq!(state(Some("gone")).recorder(), RecorderSensitivity::Normal);
}
