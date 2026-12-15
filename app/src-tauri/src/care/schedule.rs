//! When the weekly checkup and the daily driver check are due (plan 2026-11-09-v0.3, goal 6-7):
//! the checkup at Sunday 10:00 local, or at the next start after it when the PC was off then.

/// The latest Sunday 10:00 local at or before `now` (unix seconds; `offset_s` is local minus UTC).
pub fn last_slot(now: i64, offset_s: i64) -> i64 {
    let local = now + offset_s;
    let day = local.div_euclid(86_400);
    // 1970-01-01 was a Thursday, so day 3 was the first Sunday.
    let sunday = day - (day + 4).rem_euclid(7);
    let mut slot = sunday * 86_400 + 10 * 3_600;
    if slot > local {
        slot -= 7 * 86_400;
    }
    slot - offset_s
}

/// Due when no checkup ran since the latest Sunday 10:00.
pub fn checkup_due(last_run: Option<i64>, now: i64, offset_s: i64) -> bool {
    last_run.is_none_or(|t| t < last_slot(now, offset_s))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sunday 2026-11-08 10:00 UTC.
    const SUN_10: i64 = 1_794_132_000;

    #[test]
    fn c1_sunday_ten_passed_since_the_last_run_makes_the_checkup_due() {
        assert_eq!(last_slot(SUN_10, 0), SUN_10);
        assert_eq!(last_slot(SUN_10 - 1, 0), SUN_10 - 7 * 86_400, "a second before: last week's slot");
        assert_eq!(last_slot(SUN_10 + 3 * 86_400, 0), SUN_10, "Wednesday: Sunday's slot");
        assert_eq!(last_slot(SUN_10 - 3_600, 3_600), SUN_10 - 3_600, "10:00 local at UTC+1 is 09:00 UTC");
        assert!(checkup_due(None, SUN_10 - 1, 0), "never ran: due");
        assert!(!checkup_due(Some(SUN_10 - 60), SUN_10 - 1, 0), "ran this week, slot not reached");
        assert!(checkup_due(Some(SUN_10 - 60), SUN_10, 0), "Sunday 10:00 reached");
        assert!(!checkup_due(Some(SUN_10 + 5), SUN_10 + 3_600, 0), "already ran after the slot");
        assert!(checkup_due(Some(SUN_10 - 86_400), SUN_10 + 2 * 86_400, 0), "PC was off on Sunday: due at the next start");
    }
}
