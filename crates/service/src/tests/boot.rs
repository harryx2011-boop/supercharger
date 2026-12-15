use super::*;

#[test]
fn filetimes_convert_to_unix_seconds() {
    assert_eq!(unix_s(116_444_736_000_000_000), 0);
    assert_eq!(unix_s(116_444_736_000_000_000 + 17_625_000_000_000_000), 1_762_500_000);
    assert_eq!(unix_s(5), 0, "before 1970 clamps to 0");
}

#[test]
fn boots_come_back_oldest_first_and_capped() {
    let newest_first: Vec<Vec<Option<u64>>> = (0..30u64).rev().map(|i| vec![Some(116_444_736_000_000_000 + i * 10_000_000), Some(20_000 + i)]).collect();
    let boots = boots_from(newest_first);
    assert_eq!(boots.len(), MAX_BOOTS);
    assert_eq!(boots.first(), Some(&Boot { t: 10, ms: 20_010 }));
    assert_eq!(boots.last(), Some(&Boot { t: 29, ms: 20_029 }));
    assert!(boots_from(vec![vec![Some(1), None]]).is_empty(), "an event without BootTime is skipped");
}

/// The Diagnostics-Performance log needs admin (the service is SYSTEM); the System log does not,
/// so it proves the query and value rendering here.
#[test]
fn live_value_query_reads_the_system_log() {
    let rows = query_values("System", "*[System[(EventID=6005)]]", &["Event/System/TimeCreated/@SystemTime", "Event/System/EventID"], 3).unwrap();
    assert!(!rows.is_empty(), "the event log service logs 6005 every boot");
    for r in &rows {
        assert_eq!(r[1], Some(6005));
        assert!(unix_s(r[0].unwrap()) > 1_600_000_000);
    }
    println!("last event-log starts: {:?}", rows.iter().map(|r| unix_s(r[0].unwrap())).collect::<Vec<_>>());
    match read() {
        Ok(b) => println!("boot times: {b:?}"),
        Err(e) => println!("boot times unreadable here (expected unelevated): {e}"),
    }
}

#[test]
fn query_fields_renders_text_and_maps_back_to_query_values() {
    let paths = ["Event/System/TimeCreated/@SystemTime", "Event/System/EventID", "Event/System/Provider/@Name"];
    let fields = query_fields("System", "*[System[(EventID=6005)]]", &paths, 3).unwrap();
    assert!(!fields.is_empty());
    assert!(fields.iter().all(|r| r[2] == Field::Text("EventLog".into())), "{fields:?}");
    assert_eq!(fields.iter().map(|r| r.iter().map(Field::num).collect::<Vec<_>>()).collect::<Vec<_>>(), query_values("System", "*[System[(EventID=6005)]]", &paths, 3).unwrap());
    assert_eq!(Field::Missing.num(), None);
    assert_eq!(Field::Text("7".into()).num(), None, "text is never read as a number");
}
