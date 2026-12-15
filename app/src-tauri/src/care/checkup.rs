//! The weekly checkup report (plan 2026-11-09-v0.3, goal 6): what got slower since last week, each
//! item compared with the previous report, a fix link where something got worse. It reports
//! only; nothing here changes the PC. Reports live in `%LOCALAPPDATA%\Supercharge\checkups`.

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const KEEP: usize = 8;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Fix {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub now: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    pub change: String,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<Fix>,
    /// The raw number next week's report compares against.
    #[serde(default)]
    pub value: f64,
    /// Startup app names, for next week's "new startup apps".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Report {
    pub id: String,
    pub t: u64,
    pub items: Vec<Item>,
}

/// What this week measured; `None` when a source could not answer (the item is left out).
#[derive(Default, Clone)]
pub struct Inputs {
    pub boot_ms: Option<u32>,
    pub junk_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
    pub gpu_temp_c: Option<f32>,
    pub stutters: Option<u32>,
    pub startup: Option<Vec<String>>,
}

/// How one number is read: its title, whether lower is better, the change that counts as the
/// same, how it is shown, what worse and better mean, and the tab that fixes it.
struct Metric {
    id: &'static str,
    title: &'static str,
    lower_better: bool,
    same_within: fn(f64) -> f64,
    show: fn(f64) -> String,
    worse: &'static str,
    better: &'static str,
    tab: &'static str,
}

fn size(b: f64) -> String {
    let gib = b / (1u64 << 30) as f64;
    if gib >= 1.0 { format!("{gib:.1} GB") } else { format!("{:.0} MB", b / (1u64 << 20) as f64) }
}

const METRICS: &[Metric] = &[
    Metric { id: "boot", title: "Boot time", lower_better: true, same_within: |b| b * 0.1, show: |ms| format!("{:.1} s", ms / 1000.0), worse: "Windows took longer to start than last week", better: "Windows started faster than last week", tab: "diagnose" },
    Metric { id: "junk", title: "Junk files", lower_better: true, same_within: |b| b * 0.1, show: size, worse: "More junk than last week", better: "Less junk than last week", tab: "storage" },
    Metric { id: "free", title: "Free space on C:", lower_better: false, same_within: |b| b * 0.05, show: size, worse: "Less free space than last week", better: "More free space than last week", tab: "storage" },
    Metric { id: "temp", title: "Hottest GPU this week", lower_better: true, same_within: |_| 3.0, show: |c| format!("{c:.0} \u{b0}C"), worse: "The GPU ran hotter than last week", better: "The GPU ran cooler than last week", tab: "diagnose" },
    Metric { id: "stutters", title: "Stutters this week", lower_better: true, same_within: |_| 0.0, show: |n| format!("{n:.0}"), worse: "More stutters than last week", better: "Fewer stutters than last week", tab: "diagnose" },
];

fn change(now: f64, before: Option<f64>, lower_better: bool, same_within: f64) -> &'static str {
    match before {
        None => "new",
        Some(b) if (now - b).abs() <= same_within => "same",
        Some(b) if (now < b) == lower_better => "better",
        Some(_) => "worse",
    }
}

fn detail(change: &str, worse: &str, better: &str) -> String {
    match change {
        "worse" => worse.into(),
        "better" => better.into(),
        "same" => "About the same as last week".into(),
        _ => "The first reading; next week's checkup compares with it".into(),
    }
}

/// A fix link only where something got worse; it opens the tab, it changes nothing itself.
fn fix(change: &str, tab: &str) -> Option<Fix> {
    (change == "worse").then(|| Fix { kind: "tab".into(), target: Some(tab.into()) })
}

fn startup_item(names: &[String], prev: Option<&Item>) -> Item {
    let now = names.len() as f64;
    let added: Vec<&str> = names.iter().filter(|n| prev.is_some_and(|p| !p.names.contains(n))).map(String::as_str).collect();
    let (change, text) = match prev {
        None => ("new", detail("new", "", "")),
        Some(_) if !added.is_empty() => ("worse", format!("New since last week: {}", added.join(", "))),
        Some(p) if now < p.value => ("better", "Fewer apps start with Windows than last week".into()),
        Some(_) => ("same", "No new startup apps".into()),
    };
    let before = prev.map(|p| format!("{:.0}", p.value));
    Item { id: "startup".into(), title: "Startup apps".into(), now: format!("{now:.0}"), before, change: change.into(), detail: text, fix: fix(change, "taskmgr"), value: now, names: names.to_vec() }
}

pub fn build(inputs: &Inputs, prev: Option<&Report>, t: u64) -> Report {
    let last = |id: &str| prev.and_then(|r| r.items.iter().find(|i| i.id == id));
    let values = [inputs.boot_ms.map(f64::from), inputs.junk_bytes.map(|b| b as f64), inputs.free_bytes.map(|b| b as f64), inputs.gpu_temp_c.map(f64::from), inputs.stutters.map(f64::from)];
    let mut items: Vec<Item> = METRICS
        .iter()
        .zip(values)
        .filter_map(|(m, v)| {
            let now = v?;
            let before = last(m.id).map(|i| i.value);
            let c = change(now, before, m.lower_better, before.map_or(0.0, m.same_within));
            Some(Item { id: m.id.into(), title: m.title.into(), now: (m.show)(now), before: before.map(m.show), change: c.into(), detail: detail(c, m.worse, m.better), fix: fix(c, m.tab), value: now, names: vec![] })
        })
        .collect();
    if let Some(names) = &inputs.startup {
        items.push(startup_item(names, last("startup")));
    }
    Report { id: format!("c{t}"), t, items }
}

pub fn valid_id(id: &str) -> bool {
    id.len() > 1 && id.starts_with('c') && id[1..].bytes().all(|b| b.is_ascii_digit())
}

/// Saves `r` and keeps only the newest `KEEP` reports.
pub fn save(dir: &Path, r: &Report) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    crate::bench::save_json(&dir.join(format!("{}.json", r.id)), r)?;
    for old in all(dir).iter().skip(KEEP) {
        let _ = std::fs::remove_file(dir.join(format!("{}.json", old.id)));
    }
    Ok(())
}

/// Every stored report, newest first.
pub fn all(dir: &Path) -> Vec<Report> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut out: Vec<Report> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let id = name.strip_suffix(".json").filter(|id| valid_id(id))?.to_string();
            serde_json::from_str::<Report>(&std::fs::read_to_string(e.path()).ok()?).ok().filter(|r| r.id == id)
        })
        .collect();
    out.sort_by_key(|r| std::cmp::Reverse(r.t));
    out
}

pub fn get(dir: &Path, id: &str) -> Result<Report, String> {
    if !valid_id(id) {
        return Err("not a checkup id".into());
    }
    let text = std::fs::read_to_string(dir.join(format!("{id}.json"))).map_err(|_| "that checkup is no longer kept".to_string())?;
    serde_json::from_str(&text).map_err(|e| format!("that checkup cannot be read: {e}"))
}

pub fn worse(r: &Report) -> usize {
    r.items.iter().filter(|i| i.change == "worse").count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn week1() -> Inputs {
        Inputs {
            boot_ms: Some(20_000),
            junk_bytes: Some(2 << 30),
            free_bytes: Some(100 << 30),
            gpu_temp_c: Some(70.0),
            stutters: Some(3),
            startup: Some(vec!["Discord".into(), "Steam".into()]),
        }
    }

    fn change<'a>(r: &'a Report, id: &str) -> &'a Item {
        r.items.iter().find(|i| i.id == id).unwrap_or_else(|| panic!("no {id} in {r:?}"))
    }

    #[test]
    fn c2_reports_compare_better_and_worse_with_last_week() {
        let first = build(&week1(), None, 1_000);
        assert_eq!(first.id, "c1000");
        assert!(first.items.iter().all(|i| i.change == "new" && i.before.is_none() && i.fix.is_none()), "{first:?}");
        let mut w2 = week1();
        w2.boot_ms = Some(30_000);
        w2.junk_bytes = Some(1 << 30);
        w2.free_bytes = Some((100 << 30) + (1 << 20));
        w2.gpu_temp_c = None;
        w2.stutters = Some(9);
        w2.startup = Some(vec!["Discord".into(), "Steam".into(), "Overwolf".into()]);
        let second = build(&w2, Some(&first), 2_000);
        assert_eq!(change(&second, "boot").change, "worse");
        assert_eq!(change(&second, "boot").before.as_deref(), Some("20.0 s"));
        assert!(change(&second, "boot").fix.is_some(), "a worse item carries a fix link");
        assert_eq!(change(&second, "junk").change, "better");
        assert_eq!(change(&second, "free").change, "same");
        assert_eq!(change(&second, "stutters").change, "worse");
        let startup = change(&second, "startup");
        assert_eq!(startup.change, "worse");
        assert!(startup.detail.contains("Overwolf") && !startup.detail.contains("Discord"), "{}", startup.detail);
        assert!(second.items.iter().all(|i| i.id != "temp"), "no history: no temperature item");
        assert!(second.items.iter().filter_map(|i| i.fix.as_ref()).all(|f| f.kind == "tab"), "fixes only open a tab; nothing changes without an undo");
        assert_eq!(worse(&second), 3);
    }

    #[test]
    fn c2_the_last_eight_reports_are_kept() {
        let dir = std::env::temp_dir().join(format!("sc-checkups-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for t in 1..=10u64 {
            save(&dir, &build(&week1(), None, t * 100)).unwrap();
        }
        let kept = all(&dir);
        assert_eq!(kept.len(), KEEP);
        assert_eq!(kept[0].id, "c1000", "newest first");
        assert_eq!(kept[KEEP - 1].id, "c300");
        assert_eq!(get(&dir, "c500").unwrap().t, 500);
        assert!(get(&dir, "c100").is_err(), "the oldest went");
        assert!(get(&dir, "..\\x").is_err() && get(&dir, "c1/../x").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
