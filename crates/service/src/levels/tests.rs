use super::*;
use supercharge_core::protocol::ErrorCode;

#[test]
fn m4_a_medium_il_levels_set_needs_elevation() {
    assert_eq!(handle(Request::LevelsSet { area: Area::Memory, level: Level::Clean }, false), Response::err(ErrorCode::NeedsElevation));
}

#[test]
fn every_area_starts_at_watch_and_bad_files_stay_watch() {
    for text in ["", "not json", r#"[{"area":"memory","level":"godmode"}]"#] {
        let levels = parse(text);
        assert_eq!(levels.len(), AREAS.len());
        assert!(levels.iter().all(|l| l.level == Level::Watch), "{text:?}");
    }
}

#[test]
fn saved_levels_round_trip_and_missing_areas_are_watch() {
    let levels = parse(r#"[{"area":"memory","level":"clean"},{"area":"tweaks","level":"tune"}]"#);
    assert_eq!(levels.iter().find(|l| l.area == Area::Memory).unwrap().level, Level::Clean);
    assert_eq!(levels.iter().find(|l| l.area == Area::Gpu).unwrap().level, Level::Watch);
    let mut changed = levels.clone();
    set(&mut changed, Area::Memory, Level::Watch);
    assert_eq!(changed.iter().find(|l| l.area == Area::Memory).unwrap().level, Level::Watch);
    assert_eq!(parse(&serde_json::to_string(&changed).unwrap()), changed);
}
