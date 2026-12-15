//! The service's alert queue (plan 2026-11-09-v0.3, goal 14). Detectors push; the app drains it
//! with `AlertsTake` and shows the toasts (session 0 cannot). One alert per cause per local day,
//! so a detector may push on every tick.

use std::sync::Mutex;

use supercharge_core::alerts::{day_of, Alert};

/// Undrained alerts kept while the app is closed; the oldest go first past this.
const PENDING: usize = 64;

pub struct Queue {
    pending: Vec<Alert>,
    /// `(cause, local day)` of every alert queued today or later.
    seen: Vec<(String, i64)>,
}

impl Queue {
    pub const fn new() -> Self {
        Queue { pending: Vec::new(), seen: Vec::new() }
    }

    /// False when this cause already alerted on that local day.
    pub fn push(&mut self, alert: Alert, offset_s: i64) -> bool {
        let day = day_of(alert.t, offset_s);
        self.seen.retain(|(_, d)| *d >= day);
        if self.seen.iter().any(|(c, d)| *c == alert.cause && *d == day) {
            return false;
        }
        self.seen.push((alert.cause.clone(), day));
        self.pending.push(alert);
        if self.pending.len() > PENDING {
            self.pending.remove(0);
        }
        true
    }

    pub fn take(&mut self) -> Vec<Alert> {
        std::mem::take(&mut self.pending)
    }
}

static QUEUE: Mutex<Queue> = Mutex::new(Queue::new());

/// Queues `alert` unless its cause already alerted today. Returns whether it was queued.
pub fn push(alert: Alert) -> bool {
    QUEUE.lock().unwrap_or_else(|p| p.into_inner()).push(alert, local_offset_s())
}

pub fn take() -> Vec<Alert> {
    QUEUE.lock().unwrap_or_else(|p| p.into_inner()).take()
}

/// Local time minus UTC, in seconds, from the Windows time zone (daylight saving included).
fn local_offset_s() -> i64 {
    use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    let mut tz: TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
    let id = unsafe { GetTimeZoneInformation(&mut tz) };
    let extra = match id {
        1 => tz.StandardBias,
        2 => tz.DaylightBias,
        _ => 0,
    };
    -i64::from(tz.Bias + extra) * 60
}

#[cfg(test)]
mod tests {
    use super::*;
    use supercharge_core::alerts::AlertKind;

    fn alert(cause: &str, t: u64) -> Alert {
        Alert {
            cause: cause.into(),
            t,
            kind: AlertKind::Leak,
            title: "t".into(),
            body: "b".into(),
            tab: "diagnose".into(),
            focus: None,
            critical: false,
            popup: true,
            action: None,
        }
    }

    #[test]
    fn c7_one_alert_per_cause_per_local_day() {
        let mut q = Queue::new();
        let noon = 1_762_603_200;
        assert!(q.push(alert("leak:Discord.exe", noon), 0));
        assert!(!q.push(alert("leak:Discord.exe", noon + 3_600), 0), "same cause, same day");
        assert!(q.push(alert("overheat:gpu", noon + 60), 0), "another cause");
        assert!(q.push(alert("leak:Discord.exe", noon + 86_400), 0), "next day");
        assert_eq!(q.take().len(), 3);
        assert!(q.take().is_empty(), "take drains");
    }

    #[test]
    fn the_oldest_undrained_alerts_go_first() {
        let mut q = Queue::new();
        for i in 0..PENDING as u64 + 5 {
            q.push(alert(&format!("c{i}"), 1_762_603_200 + i), 0);
        }
        let left = q.take();
        assert_eq!(left.len(), PENDING);
        assert_eq!(left[0].cause, "c5");
    }

    #[test]
    fn the_local_offset_is_within_a_day() {
        assert!(local_offset_s().abs() <= 14 * 3_600);
    }
}
