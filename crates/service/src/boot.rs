//! Recent boot durations (plan Q87, verb `BootTimes`) from event 100 of the
//! Diagnostics-Performance log, which Windows writes after each boot with `BootTime` in ms.
//! That log needs admin to read, so the service answers it. Read-only.

use supercharge_core::protocol::Boot;
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::System::EventLog::{
    EvtClose, EvtCreateRenderContext, EvtNext, EvtQuery, EvtQueryChannelPath, EvtQueryReverseDirection, EvtRender, EvtRenderContextValues,
    EvtRenderEventValues, EvtVarTypeFileTime, EvtVarTypeString, EvtVarTypeUInt16, EvtVarTypeUInt32, EvtVarTypeUInt64, EVT_VARIANT,
};

pub const MAX_BOOTS: usize = 20;
const CHANNEL: &str = "Microsoft-Windows-Diagnostics-Performance/Operational";
const ERROR_NO_MORE_ITEMS: u32 = 259;

/// FILETIME (100 ns since 1601) to unix seconds.
pub fn unix_s(filetime: u64) -> u64 {
    (filetime / 10_000_000).saturating_sub(11_644_473_600)
}

/// Rows of (TimeCreated, BootTime), newest first, to the last `MAX_BOOTS` boots oldest first.
pub fn boots_from(newest_first: Vec<Vec<Option<u64>>>) -> Vec<Boot> {
    let mut boots: Vec<Boot> = newest_first
        .into_iter()
        .filter_map(|r| Some(Boot { t: unix_s((*r.first()?)?), ms: u32::try_from((*r.get(1)?)?).ok()? }))
        .take(MAX_BOOTS)
        .collect();
    boots.reverse();
    boots
}

pub fn read() -> Result<Vec<Boot>, String> {
    let paths = ["Event/System/TimeCreated/@SystemTime", "Event/EventData/Data[@Name='BootTime']"];
    query_values(CHANNEL, "*[System[(EventID=100)]]", &paths, MAX_BOOTS).map(boots_from)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// One rendered event value: a number, a string (names in events 101-110), or anything else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Field {
    Num(u64),
    Text(String),
    Missing,
}

impl Field {
    pub fn num(&self) -> Option<u64> {
        match self {
            Field::Num(n) => Some(*n),
            _ => None,
        }
    }

    fn of(v: &EVT_VARIANT) -> Field {
        if let Some(n) = number(v) {
            return Field::Num(n);
        }
        unsafe {
            let p = v.Anonymous.StringVal;
            if v.Type as i32 != EvtVarTypeString || p.is_null() {
                return Field::Missing;
            }
            let len = (0..).take_while(|&i| *p.add(i) != 0).count();
            Field::Text(String::from_utf16_lossy(std::slice::from_raw_parts(p, len)))
        }
    }
}

fn number(v: &EVT_VARIANT) -> Option<u64> {
    unsafe {
        let t = v.Type as i32;
        if t == EvtVarTypeUInt16 {
            Some(v.Anonymous.UInt16Val as u64)
        } else if t == EvtVarTypeUInt32 {
            Some(v.Anonymous.UInt32Val as u64)
        } else if t == EvtVarTypeUInt64 || t == EvtVarTypeFileTime {
            Some(v.Anonymous.UInt64Val)
        } else {
            None
        }
    }
}

/// Newest-first numeric values at `paths` for up to `max` events of `channel` matching `xpath`.
pub fn query_values(channel: &str, xpath: &str, paths: &[&str], max: usize) -> Result<Vec<Vec<Option<u64>>>, String> {
    query_fields(channel, xpath, paths, max).map(|rows| rows.into_iter().map(|r| r.iter().map(Field::num).collect()).collect())
}

/// As `query_values`, with string values kept.
pub fn query_fields(channel: &str, xpath: &str, paths: &[&str], max: usize) -> Result<Vec<Vec<Field>>, String> {
    let wpaths: Vec<Vec<u16>> = paths.iter().map(|p| wide(p)).collect();
    let ptrs: Vec<*const u16> = wpaths.iter().map(|p| p.as_ptr()).collect();
    let mut rows = Vec::new();
    unsafe {
        let query = EvtQuery(0, wide(channel).as_ptr(), wide(xpath).as_ptr(), EvtQueryChannelPath | EvtQueryReverseDirection);
        if query == 0 {
            return Err(format!("cannot read {channel} (OS error {})", GetLastError()));
        }
        let ctx = EvtCreateRenderContext(ptrs.len() as u32, ptrs.as_ptr(), EvtRenderContextValues);
        let mut buf = vec![EVT_VARIANT::default(); 256];
        let mut events = [0isize; 16];
        let mut failed = (ctx == 0).then(|| GetLastError());
        while failed.is_none() && rows.len() < max {
            let mut n = 0;
            if EvtNext(query, events.len() as u32, events.as_mut_ptr(), 2_000, 0, &mut n) == 0 {
                let code = GetLastError();
                // ERROR_NO_MORE_ITEMS is the normal end; anything else before a row is a real failure.
                if code != ERROR_NO_MORE_ITEMS && rows.is_empty() {
                    failed = Some(code);
                }
                break;
            }
            for &ev in &events[..n as usize] {
                let (mut used, mut count) = (0, 0);
                let size = (buf.len() * size_of::<EVT_VARIANT>()) as u32;
                if rows.len() < max && EvtRender(ctx, ev, EvtRenderEventValues, size, buf.as_mut_ptr().cast(), &mut used, &mut count) != 0 {
                    rows.push(buf[..(count as usize).min(paths.len())].iter().map(Field::of).collect());
                }
                EvtClose(ev);
            }
        }
        if ctx != 0 {
            EvtClose(ctx);
        }
        EvtClose(query);
        if let Some(code) = failed {
            return Err(format!("cannot read {channel} (OS error {code})"));
        }
    }
    Ok(rows)
}

#[cfg(test)]
#[path = "tests/boot.rs"]
mod tests;
