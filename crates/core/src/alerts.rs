//! Alerts the detectors raise and the app shows as Windows notifications (plan 2026-11-09-v0.3,
//! goal 14). The service runs in session 0 and cannot show a toast, so it queues these.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertKind {
    Overheat,
    Leak,
    Stutter,
    Profile,
    Checkup,
    Driver,
}

/// A fixed action a toast button may trigger; nothing else in a toast is acted on (R20).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertAction {
    ProfileUndo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alert {
    /// Dedupe key: one alert per cause per local day ("overheat:gpu", "leak:Discord.exe").
    pub cause: String,
    pub t: u64,
    pub kind: AlertKind,
    pub title: String,
    pub body: String,
    pub tab: String,
    pub focus: Option<String>,
    /// Shown even while a game runs (overheat only).
    pub critical: bool,
    /// False: Action Center only, no banner (profile switches).
    pub popup: bool,
    pub action: Option<AlertAction>,
}

/// Local day number for the dedupe; `offset_s` is the local UTC offset in seconds.
pub fn day_of(t: u64, offset_s: i64) -> i64 {
    (t as i64 + offset_s).div_euclid(86_400)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_of_follows_the_local_offset() {
        let utc_midnight = 1_762_560_000;
        assert_eq!(day_of(utc_midnight, 0), day_of(utc_midnight + 86_399, 0));
        assert_ne!(day_of(utc_midnight - 1, 0), day_of(utc_midnight, 0));
        assert_eq!(day_of(utc_midnight + 3_600, -5 * 3_600), day_of(utc_midnight - 1, 0));
    }
}
