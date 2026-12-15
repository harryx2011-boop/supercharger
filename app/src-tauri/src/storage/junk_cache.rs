//! The junk total for the dashboard health poll (every 10 s). A full junk walk uses most cores
//! for seconds, so the total is kept for `JUNK_TTL`; a junk clean clears it.

use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(crate) const JUNK_TTL: Duration = Duration::from_secs(300);

pub(crate) struct JunkCache {
    last: Option<(Instant, u64)>,
}

impl JunkCache {
    pub(crate) const fn new() -> Self {
        Self { last: None }
    }

    pub(crate) fn get(&mut self, now: Instant, scan: impl FnOnce() -> u64) -> u64 {
        if let Some((at, bytes)) = self.last
            && now.saturating_duration_since(at) < JUNK_TTL
        {
            return bytes;
        }
        let bytes = scan();
        self.last = Some((now, bytes));
        bytes
    }

    pub(crate) fn clear(&mut self) {
        self.last = None;
    }
}

pub(crate) static JUNK: Mutex<JunkCache> = Mutex::new(JunkCache::new());

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn counted(c: &mut JunkCache, now: Instant, scans: &Cell<u32>, bytes: u64) -> u64 {
        c.get(now, || {
            scans.set(scans.get() + 1);
            bytes
        })
    }

    #[test]
    fn a_second_read_inside_the_ttl_does_not_walk_again() {
        let (mut c, scans, t0) = (JunkCache::new(), Cell::new(0), Instant::now());
        assert_eq!(counted(&mut c, t0, &scans, 7), 7);
        assert_eq!(counted(&mut c, t0 + Duration::from_secs(10), &scans, 9), 7);
        assert_eq!(scans.get(), 1);
    }

    #[test]
    fn a_read_after_the_ttl_walks_again() {
        let (mut c, scans, t0) = (JunkCache::new(), Cell::new(0), Instant::now());
        counted(&mut c, t0, &scans, 7);
        assert_eq!(counted(&mut c, t0 + JUNK_TTL, &scans, 9), 9);
        assert_eq!(scans.get(), 2);
    }

    #[test]
    fn clear_forces_the_next_read_to_walk() {
        let (mut c, scans, t0) = (JunkCache::new(), Cell::new(0), Instant::now());
        counted(&mut c, t0, &scans, 7);
        c.clear();
        assert_eq!(counted(&mut c, t0 + Duration::from_secs(1), &scans, 2), 2);
        assert_eq!(scans.get(), 2);
    }
}
