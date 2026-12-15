//! Memory leak watch (goal 5): every 5 minutes, each process's private bytes. A process that
//! rose steadily for 2 h or more without falling back, by 512 MB or more, is a leak.

use std::collections::{HashMap, VecDeque};

use supercharge_core::alerts::{Alert, AlertKind};
use supercharge_core::diag::{bytes_text, Leak};

pub const EVERY_S: u64 = 300;
const KEEP_S: u64 = 6 * 3_600;
const MIN_SPAN_S: u64 = 2 * 3_600;
const MIN_GROWTH: u64 = 512 * MB;
/// A drop this far below the peak (or a quarter of the rise, if bigger) ends a rise.
const FALL_BACK: u64 = 64 * MB;
const MB: u64 = 1_048_576;

/// The current rise in `(t, bytes)` points, oldest first: (start t, growth) when it is a leak.
pub fn rise(points: &[(u64, u64)]) -> Option<(u64, u64)> {
    let mut start = 0;
    let mut peak = points.first()?.1;
    for (i, &(_, v)) in points.iter().enumerate().skip(1) {
        if v + FALL_BACK.max(peak.saturating_sub(points[start].1) / 4) < peak {
            (start, peak) = (i, v);
        } else {
            peak = peak.max(v);
        }
    }
    let ((t0, v0), (t1, v1)) = (points[start], *points.last()?);
    let growth = v1.saturating_sub(v0);
    if t1 - t0 < MIN_SPAN_S || growth < MIN_GROWTH {
        return None;
    }
    // Steady: each half of the rise carries at least a quarter of it, so one jump is not a leak.
    let mid = points[start..].iter().find(|(t, _)| *t >= t0 + (t1 - t0) / 2)?.1;
    (mid.saturating_sub(v0) >= growth / 4 && v1.saturating_sub(mid) >= growth / 4).then_some((t0, growth))
}

struct Track {
    pid: u32,
    name: String,
    points: VecDeque<(u64, u64)>,
}

impl Track {
    fn leak(&self) -> Option<Leak> {
        let points: Vec<(u64, u64)> = self.points.iter().copied().collect();
        let (since_t, growth_bytes) = rise(&points)?;
        let &(t, private_bytes) = points.last()?;
        let hours = (t - since_t) as f32 / 3_600.0;
        Some(Leak { pid: self.pid, name: self.name.clone(), private_bytes, growth_bytes, since_t, mb_per_h: growth_bytes as f32 / MB as f32 / hours })
    }
}

/// Keyed by (pid, create time), so a reused pid starts over.
#[derive(Default)]
pub struct LeakWatch {
    tracks: HashMap<(u32, u64), Track>,
}

impl LeakWatch {
    /// One round of `(pid, create time, exe name, private bytes)`; returns the current leaks.
    pub fn update(&mut self, t: u64, procs: &[(u32, u64, &str, u64)]) -> Vec<Leak> {
        let mut seen = HashMap::with_capacity(procs.len());
        for &(pid, create, name, bytes) in procs {
            let mut track = self.tracks.remove(&(pid, create)).unwrap_or_else(|| Track { pid, name: name.to_string(), points: VecDeque::new() });
            track.points.push_back((t, bytes));
            while track.points.front().is_some_and(|(pt, _)| pt + KEEP_S < t) {
                track.points.pop_front();
            }
            seen.insert((pid, create), track);
        }
        self.tracks = seen;
        self.leaks()
    }

    pub fn leaks(&self) -> Vec<Leak> {
        let mut out: Vec<Leak> = self.tracks.values().filter_map(Track::leak).collect();
        out.sort_by_key(|l| std::cmp::Reverse(l.growth_bytes));
        out
    }

    #[cfg(test)]
    fn tracked(&self) -> usize {
        self.tracks.len()
    }
}

/// `since` is the local "HH:MM" of `leak.since_t`; `t` is now.
pub fn alert(leak: &Leak, since: &str, t: u64) -> Alert {
    let app = leak.name.strip_suffix(".exe").unwrap_or(&leak.name);
    Alert {
        cause: format!("leak:{}", leak.name),
        t,
        kind: AlertKind::Leak,
        title: format!("{app} keeps using more memory"),
        body: format!("{app} has grown {} since {since}. Restart it to get the memory back.", bytes_text(leak.growth_bytes)),
        tab: "diagnose".into(),
        focus: Some(format!("leak:{}", leak.name)),
        critical: false,
        popup: true,
        action: None,
    }
}

#[cfg(test)]
#[path = "tests/leak.rs"]
mod tests;
