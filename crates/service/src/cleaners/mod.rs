//! Memory cleaners (plan step 6). A new cleaner is one module plus one row in CLEANERS.
//! Optimize runs the ids in OPTIMIZE (plan Q14); the other rows wait for the smart trigger (step 7).

mod lists;
mod trim;

use supercharge_core::protocol::{CleanReport, StepResult};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

pub struct Cleaner {
    pub id: &'static str,
    pub run: fn() -> Result<String, String>,
}

pub const CLEANERS: &[Cleaner] = &[
    Cleaner { id: "trim", run: trim::run },
    Cleaner { id: "standby", run: lists::purge_standby },
    Cleaner { id: "standby_low", run: lists::purge_low_priority_standby },
    Cleaner { id: "modified", run: lists::flush_modified },
];

const OPTIMIZE: &[&str] = &["trim", "standby"];

pub fn optimize() -> CleanReport {
    run_ids(OPTIMIZE)
}

/// Runs the named cleaners in order and measures available memory around them.
pub fn run_ids(ids: &[&str]) -> CleanReport {
    let before = avail_mb();
    let steps = ids
        .iter()
        .filter_map(|id| CLEANERS.iter().find(|c| c.id == *id))
        .map(|c| {
            let result = (c.run)();
            StepResult { id: c.id.into(), ok: result.is_ok(), detail: result.unwrap_or_else(|e| e) }
        })
        .collect();
    let after = avail_mb();
    CleanReport { avail_before_mb: before, avail_after_mb: after, freed_mb: after as i64 - before as i64, steps }
}

fn avail_mb() -> u64 {
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return 0;
    }
    status.ullAvailPhys / (1024 * 1024)
}

#[cfg(test)]
mod tests {
    use super::{CLEANERS, OPTIMIZE};

    #[test]
    fn every_optimize_step_is_a_registered_cleaner_and_ids_are_unique() {
        for id in OPTIMIZE {
            assert!(CLEANERS.iter().any(|c| c.id == *id), "{id}");
        }
        let mut ids: Vec<_> = CLEANERS.iter().map(|c| c.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), CLEANERS.len());
    }

    /// Live, on this PC: `cargo test -p supercharge-service live_optimize -- --ignored --nocapture`.
    /// Unelevated, trim reaches only the user's own processes and the standby purge is refused.
    #[test]
    #[ignore]
    fn live_optimize_reports_before_and_after() {
        let r = super::optimize();
        println!("{} -> {} MB available ({:+} MB): {:?}", r.avail_before_mb, r.avail_after_mb, r.freed_mb, r.steps);
        assert!(r.avail_before_mb > 0 && r.steps.len() == 2 && r.steps[0].ok);
    }
}
