//! Slow boot detail (goal 3, verb `BootDetail`): Diagnostics-Performance events 101-110, which
//! Windows writes after a boot for each app, driver, service or step that slowed it down.
//! The log needs admin, so the service reads it. Read-only.

use supercharge_core::diag::{BootDelay, BootDelayKind};

use crate::boot::{query_fields, unix_s, Field};

const CHANNEL: &str = "Microsoft-Windows-Diagnostics-Performance/Operational";
/// Newest events read; enough for the 20 boots `BootTimes` covers, inside one pipe reply.
pub const MAX_ITEMS: usize = 128;
pub const MAX_NAME: usize = 64;
const PATHS: [&str; 6] = [
    "Event/System/TimeCreated/@SystemTime",
    "Event/System/EventID",
    "Event/EventData/Data[@Name='Name']",
    "Event/EventData/Data[@Name='FriendlyName']",
    "Event/EventData/Data[@Name='TotalTime']",
    "Event/EventData/Data[@Name='DegradationTime']",
];

fn kind(event_id: u16) -> BootDelayKind {
    match event_id {
        101 => BootDelayKind::App,
        102 | 109 => BootDelayKind::Driver,
        103 => BootDelayKind::Service,
        _ => BootDelayKind::Other,
    }
}

/// For the steps that carry no name.
fn label(event_id: u16) -> &'static str {
    match event_id {
        104 => "Core system part",
        105 => "Prefetching (foreground)",
        106 => "Prefetching (background)",
        107 => "Machine policy",
        108 => "User policy",
        109 => "A device",
        110 => "Session manager",
        _ => "Unknown",
    }
}

fn text(f: Option<&Field>) -> Option<&str> {
    match f? {
        Field::Text(s) if !s.trim().is_empty() => Some(s.trim()),
        _ => None,
    }
}

/// The raw `Name` (an exe or driver file, or the service name) is kept, so the app can match it
/// to a startup entry or service; the friendly name only stands in when there is none.
fn delay(row: &[Field]) -> Option<BootDelay> {
    let event_id = u16::try_from(row.get(1)?.num()?).ok().filter(|id| (101..=110).contains(id))?;
    let ms = row.get(5).and_then(Field::num).or_else(|| row.get(4)?.num())?;
    let name = text(row.get(2)).or_else(|| text(row.get(3))).unwrap_or(label(event_id));
    Some(BootDelay {
        t: unix_s(row.first()?.num()?),
        event_id,
        name: name.chars().take(MAX_NAME).collect(),
        kind: kind(event_id),
        ms: u32::try_from(ms).unwrap_or(u32::MAX),
    })
}

/// Rows newest first to the slowest `MAX_ITEMS` delays, slowest first.
pub fn items_from(rows: Vec<Vec<Field>>) -> Vec<BootDelay> {
    let mut items: Vec<BootDelay> = rows.iter().filter_map(|r| delay(r)).collect();
    items.sort_by(|a, b| b.ms.cmp(&a.ms).then_with(|| b.t.cmp(&a.t)));
    items.truncate(MAX_ITEMS);
    items
}

pub fn read() -> Result<Vec<BootDelay>, String> {
    query_fields(CHANNEL, "*[System[(EventID>=101 and EventID<=110)]]", &PATHS, MAX_ITEMS).map(items_from)
}

#[cfg(test)]
#[path = "tests/bootdetail.rs"]
mod tests;
