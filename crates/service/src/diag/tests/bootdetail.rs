use super::*;

const FT: u64 = 116_444_736_000_000_000 + 17_625_000_000_000_000;

fn row(id: u64, name: Option<&str>, friendly: Option<&str>, total: Option<u64>, degradation: Option<u64>) -> Vec<Field> {
    let text = |s: Option<&str>| s.map_or(Field::Missing, |s| Field::Text(s.into()));
    let num = |n: Option<u64>| n.map_or(Field::Missing, Field::Num);
    vec![Field::Num(FT), Field::Num(id), text(name), text(friendly), num(total), num(degradation)]
}

#[test]
fn d4_events_101_to_110_parse_into_items_sorted_by_ms() {
    let rows = vec![
        row(103, Some("WSearch"), Some("Windows Search"), Some(9_000), Some(1_500)),
        row(102, Some("slow.sys"), None, Some(800), None),
        row(101, Some("OneDrive.exe"), Some("Microsoft OneDrive"), Some(12_000), Some(4_200)),
        row(107, None, None, Some(3_000), Some(3_000)),
        row(100, None, None, Some(40_000), None),
        row(101, Some("nothing.exe"), None, None, None),
    ];
    let items = items_from(rows);
    let got: Vec<(&str, BootDelayKind, u32, u16)> = items.iter().map(|d| (d.name.as_str(), d.kind, d.ms, d.event_id)).collect();
    assert_eq!(
        got,
        vec![
            ("OneDrive.exe", BootDelayKind::App, 4_200, 101),
            ("Machine policy", BootDelayKind::Other, 3_000, 107),
            ("WSearch", BootDelayKind::Service, 1_500, 103),
            ("slow.sys", BootDelayKind::Driver, 800, 102),
        ]
    );
    assert!(items.iter().all(|d| d.t == 1_762_500_000));
}

#[test]
fn long_names_and_many_events_stay_inside_one_reply() {
    let long = "x".repeat(300);
    let rows: Vec<Vec<Field>> = (0..MAX_ITEMS as u64 + 50).map(|i| row(101, Some(&long), None, Some(i), None)).collect();
    let items = items_from(rows);
    assert_eq!(items.len(), MAX_ITEMS);
    assert!(items.iter().all(|d| d.name.chars().count() == MAX_NAME));
    let reply = supercharge_core::protocol::encode(&supercharge_core::protocol::Response::BootDetail { items });
    assert!(reply.len() < supercharge_core::protocol::MAX_FRAME, "{} bytes", reply.len());
}

/// The Diagnostics-Performance log needs admin; unelevated this proves only that the failure
/// comes back as an error, not a panic.
#[test]
fn live_boot_detail_reads_or_says_why_not() {
    match read() {
        Ok(items) => println!("{} boot delays, worst: {:?}", items.len(), items.first()),
        Err(e) => println!("boot detail unreadable here (expected unelevated): {e}"),
    }
}
