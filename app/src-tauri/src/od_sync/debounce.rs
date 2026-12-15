//! Merges a burst of folder-change events into one sync, `QUIET` after the last event (spec S32).

use std::time::{Duration, Instant};

pub const QUIET: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Debounce {
    last: Option<Instant>,
}

impl Debounce {
    pub fn event(&mut self, now: Instant) {
        self.last = Some(now);
    }

    /// How long to wait before the pending burst is due; `None` when nothing is pending.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        self.last.map(|t| QUIET.saturating_sub(now.saturating_duration_since(t)))
    }

    /// True once, when the burst has been quiet for `QUIET`.
    pub fn take_due(&mut self, now: Instant) -> bool {
        match self.last {
            Some(t) if now.saturating_duration_since(t) >= QUIET => {
                self.last = None;
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s32_ten_events_in_500_ms_give_one_sync_500_ms_after_the_last() {
        let (mut d, t0) = (Debounce::default(), Instant::now());
        for i in 0..10 {
            d.event(t0 + Duration::from_millis(50 * i));
        }
        let last = t0 + Duration::from_millis(450);
        assert_eq!(d.wait(last), Some(QUIET));
        assert!(!d.take_due(last + Duration::from_millis(499)));
        assert!(d.take_due(last + QUIET));
        assert!(!d.take_due(last + QUIET * 2), "fires once");
        assert_eq!(d.wait(last + QUIET * 2), None);
    }

    #[test]
    fn s32_a_single_event_syncs_once() {
        let (mut d, t0) = (Debounce::default(), Instant::now());
        d.event(t0);
        assert!(d.take_due(t0 + QUIET));
        assert!(!d.take_due(t0 + QUIET * 3));
    }
}
