//! Memory rules, ported from ResourceManager `src/memory/lib.js` (plan step 5): who the cleaners
//! skip, when an automatic clean may run, and the history summary behind the 24 h chart.
//! Times are Unix milliseconds. The history file keeps ResourceManager's `history.jsonl` shape.

use crate::games::Game;

pub const LOW_PCT: f64 = 25.0;
const FRESH_MS: u64 = 10 * 60_000;
const COOLDOWN_MS: u64 = 15 * 60_000;
const OPTIMIZE_COOLDOWN_MS: u64 = 60_000;
const MAX_POINTS: usize = 48;
const ALWAYS_SKIP: &[&str] = &["discord.exe"];

#[derive(Debug, Clone, PartialEq)]
pub struct Proc {
    pub name: String,
    pub pid: u32,
    pub mb: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProcGroup {
    pub name: String,
    pub count: u32,
    pub mb: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub t: u64,
    pub free_pct: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub t: u64,
    pub free_pct: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HistorySummary {
    pub hours: u64,
    pub samples: usize,
    pub auto_cleans: usize,
    pub now: Option<f64>,
    pub min: Option<f64>,
    pub avg: Option<f64>,
    pub points: Vec<Point>,
}

/// Processes grouped by name, biggest first, at most `n`.
pub fn top_processes(rows: &[Proc], n: usize) -> Vec<ProcGroup> {
    let mut groups: Vec<ProcGroup> = Vec::new();
    for r in rows {
        match groups.iter_mut().find(|g| g.name == r.name) {
            Some(g) => {
                g.count += 1;
                g.mb += r.mb;
            }
            None => groups.push(ProcGroup { name: r.name.clone(), count: 1, mb: r.mb }),
        }
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.mb));
    groups.truncate(n);
    groups
}

/// Lower-case exe names the cleaners never touch: every game plus Discord.
pub fn skip_names(games: &[Game]) -> Vec<String> {
    games.iter().map(|g| g.exe.to_lowercase()).chain(ALWAYS_SKIP.iter().map(|s| s.to_string())).collect()
}

pub fn running_game<'a>(names: &[&str], games: &'a [Game]) -> Option<&'a str> {
    games.iter().find(|g| names.iter().any(|n| n.eq_ignore_ascii_case(g.exe))).map(|g| g.name)
}

/// A sample no older than 10 minutes, below `pct` free.
pub fn low_memory(sample: Option<&Sample>, now: u64, pct: f64) -> bool {
    sample.is_some_and(|s| now.saturating_sub(s.t) <= FRESH_MS && s.free_pct < pct)
}

/// Low memory, and no automatic clean in the last 15 minutes.
pub fn should_auto_clean(sample: Option<&Sample>, last_auto: Option<u64>, now: u64, pct: f64) -> bool {
    low_memory(sample, now, pct) && last_auto.is_none_or(|t| now.saturating_sub(t) >= COOLDOWN_MS)
}

/// Seconds left before the next Optimize may run (threat model R13), or None if it may run now.
pub fn optimize_wait(last_run: Option<u64>, now: u64) -> Option<u64> {
    let since = now.saturating_sub(last_run?);
    (since < OPTIMIZE_COOLDOWN_MS).then(|| (OPTIMIZE_COOLDOWN_MS - since).div_ceil(1000))
}

/// Summarises `history.jsonl` lines from the last `hours`. Unreadable lines are skipped.
pub fn summarize_history(lines: &[&str], hours: u64, now: u64) -> HistorySummary {
    let since = now.saturating_sub(hours * 3_600_000);
    let rows: Vec<serde_json::Value> = lines
        .iter()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|v| v.get("t").and_then(|t| t.as_f64()).is_some_and(|t| t >= since as f64))
        .collect();
    let auto_cleans = rows.iter().filter(|r| r.get("auto").and_then(|a| a.as_bool()) == Some(true)).count();
    let mut samples: Vec<Sample> = rows
        .iter()
        .filter_map(|r| Some(Sample { t: r.get("t")?.as_f64()? as u64, free_pct: r.get("freePct")?.as_f64()? }))
        .collect();
    samples.sort_by_key(|s| s.t);

    let empty = HistorySummary { hours, samples: 0, auto_cleans, now: None, min: None, avg: None, points: vec![] };
    let Some(last) = samples.last() else { return empty };
    let pcts: Vec<f64> = samples.iter().map(|s| s.free_pct).collect();
    let step = samples.len().div_ceil(MAX_POINTS);
    HistorySummary {
        hours,
        samples: samples.len(),
        auto_cleans,
        now: Some(last.free_pct),
        min: pcts.iter().copied().reduce(f64::min),
        avg: Some((pcts.iter().sum::<f64>() / pcts.len() as f64).round()),
        points: samples.iter().step_by(step).map(|s| Point { t: s.t, free_pct: s.free_pct }).collect(),
    }
}
