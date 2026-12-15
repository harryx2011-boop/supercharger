//! The pump's rules (plan 2026-11-09-v0.3, goal 14): one alert per cause per local day; while a
//! game runs, alerts that would pop a banner wait until it exits, except critical ones (overheat).
//! Action Center-only alerts (`popup: false`) never interrupt, so they show at once.

use supercharge_core::alerts::{day_of, Alert};

#[derive(Default)]
pub struct Gate {
    held: Vec<Alert>,
    /// `(cause, local day)` of every alert shown or held.
    seen: Vec<(String, i64)>,
}

impl Gate {
    /// The alerts to show now, from the new ones and those held earlier.
    pub fn admit(&mut self, new: Vec<Alert>, gaming: bool, offset_s: i64) -> Vec<Alert> {
        let mut show = vec![];
        for a in new {
            let day = day_of(a.t, offset_s);
            if self.seen.iter().any(|(c, d)| *c == a.cause && *d == day) {
                continue;
            }
            self.seen.push((a.cause.clone(), day));
            if gaming && a.popup && !a.critical {
                self.held.push(a);
            } else {
                show.push(a);
            }
        }
        if let Some(today) = show.iter().chain(&self.held).map(|a| day_of(a.t, offset_s)).max() {
            self.seen.retain(|(_, d)| *d >= today - 1);
        }
        if gaming {
            return show;
        }
        let mut out = std::mem::take(&mut self.held);
        out.extend(show);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use supercharge_core::alerts::AlertKind;

    const T: u64 = 1_762_600_000;

    fn alert(cause: &str, t: u64, critical: bool) -> Alert {
        Alert {
            cause: cause.into(),
            t,
            kind: if critical { AlertKind::Overheat } else { AlertKind::Leak },
            title: "t".into(),
            body: "b".into(),
            tab: "diagnose".into(),
            focus: None,
            critical,
            popup: true,
            action: None,
        }
    }

    fn causes(v: &[Alert]) -> Vec<&str> {
        v.iter().map(|a| a.cause.as_str()).collect()
    }

    #[test]
    fn c7_quiet_during_games_except_overheat() {
        let mut g = Gate::default();
        let shown = g.admit(vec![alert("leak:Discord.exe", T, false), alert("overheat:gpu", T, true)], true, 0);
        assert_eq!(causes(&shown), ["overheat:gpu"], "overheat shows at once, the leak waits");
        assert!(g.admit(vec![], true, 0).is_empty(), "still gaming: still waiting");
        let mut profile = alert("profile:gaming", T, false);
        profile.popup = false;
        assert_eq!(causes(&g.admit(vec![profile], true, 0)), ["profile:gaming"], "Action Center only: no banner to hold back");
        assert_eq!(causes(&g.admit(vec![], false, 0)), ["leak:Discord.exe"], "shown when the game exits");
        assert!(g.admit(vec![], false, 0).is_empty(), "shown once");
    }

    #[test]
    fn c7_one_alert_per_cause_per_day() {
        let mut g = Gate::default();
        assert_eq!(g.admit(vec![alert("checkup:c1", T, false), alert("checkup:c1", T + 5, false)], false, 0).len(), 1);
        assert!(g.admit(vec![alert("checkup:c1", T + 3_600, false)], false, 0).is_empty(), "same cause, same day");
        assert_eq!(g.admit(vec![alert("checkup:c1", T + 86_400, false)], false, 0).len(), 1, "next day");
        let mut h = Gate::default();
        h.admit(vec![alert("driver:621.14", T, false)], true, 0);
        assert!(h.admit(vec![alert("driver:621.14", T + 10, false)], true, 0).is_empty());
        assert_eq!(h.admit(vec![], false, 0).len(), 1, "a held alert is not doubled by a repeat");
    }
}
