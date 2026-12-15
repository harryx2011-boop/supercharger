//! The Safety page (plan 2026-11-09-v0.3, goal 9): every change Supercharger made, newest first,
//! from all its logs, each with Undo where one exists, plus the restore points it created. One
//! module per source; a new source is one module plus one line in `SOURCES`. An entry's id is
//! `<source>:<key>`, so `undo` reaches the source that listed it.

mod agent_config;
mod autostart;
mod cuda;
mod gpu;
mod level;
mod moves;
mod profile;
mod restore_point;
mod service;
mod tweaks;

use serde::Serialize;
use serde_json::{json, Value};

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Undo {
    pub needs_admin: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    /// Unix seconds.
    pub t: u64,
    pub source: &'static str,
    pub title: String,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub undo: Option<Undo>,
    pub undone: bool,
}

impl Entry {
    pub fn new(source: &'static str, key: &str, t: u64, title: String, detail: String) -> Self {
        Entry { id: format!("{source}:{key}"), t: secs(t), source, title, detail, undo: None, undone: false }
    }

    pub fn undo(mut self, needs_admin: bool, undone: bool) -> Self {
        self.undo = (!undone).then_some(Undo { needs_admin });
        self.undone = undone;
        self
    }
}

pub struct Source {
    pub id: &'static str,
    pub list: fn() -> Vec<Entry>,
    /// The entry's key -> `{ok, message?, needsAdmin?}`.
    pub undo: fn(&str) -> Value,
}

pub const SOURCES: &[Source] = &[
    tweaks::SOURCE,
    restore_point::SOURCE,
    cuda::SOURCE,
    moves::SOURCE,
    gpu::SOURCE,
    level::SOURCE,
    service::SOURCE,
    profile::SOURCE,
    agent_config::SOURCE,
    autostart::SOURCE,
];

/// Logs keep unix seconds or milliseconds; the page shows seconds.
pub fn secs(t: u64) -> u64 {
    if t > 100_000_000_000 { t / 1000 } else { t }
}

pub fn ok_or_message(r: Result<(), String>) -> Value {
    match r {
        Ok(()) => json!({ "ok": true }),
        Err(m) => json!({ "ok": false, "message": m }),
    }
}

pub fn merge(lists: Vec<Vec<Entry>>) -> Vec<Entry> {
    let mut all: Vec<Entry> = lists.into_iter().flatten().collect();
    all.sort_by(|a, b| b.t.cmp(&a.t).then_with(|| a.id.cmp(&b.id)));
    all
}

pub fn list_in(sources: &[Source]) -> Vec<Entry> {
    merge(sources.iter().map(|s| (s.list)()).collect())
}

pub fn undo_in(sources: &[Source], id: &str) -> Value {
    let found = id.split_once(':').and_then(|(src, key)| sources.iter().find(|s| s.id == src).map(|s| (s, key)));
    match found {
        Some((s, key)) if !key.is_empty() => (s.undo)(key),
        _ => json!({ "ok": false, "message": "Supercharger has no record of that change" }),
    }
}

pub fn list() -> Vec<Entry> {
    list_in(SOURCES)
}

pub fn undo(id: &str) -> Value {
    undo_in(SOURCES, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static CALLS: Mutex<Vec<String>> = Mutex::new(Vec::new());

    fn scratch(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("sc-safety-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn c6_the_safety_list_merges_fixture_logs_newest_first() {
        let undo_dir = scratch("tweaks");
        let batch = r#"{"batchId":"b1762000000000000000","t":1762000000,"on":["dark-mode"],"off":[],"restorePoint":"Supercharger tweaks","records":[]}"#;
        std::fs::write(undo_dir.join("b1762000000000000000.json"), batch).unwrap();
        let store = supercharge_tweaks::undo::Store::at(undo_dir.clone());
        let cat = supercharge_tweaks::catalog::load();
        let services = scratch("services");
        std::fs::write(services.join("s1.json"), r#"{"batchId":"s1","t":1762300000,"changes":[{"name":"DiagTrack","startBefore":"auto","startAfter":"disabled","stateBefore":"running","stateAfter":"stopped"}],"undone":false}"#).unwrap();
        let mut m = crate::storage::known::Moves::new();
        m.insert("downloads".into(), crate::storage::known::Move { from: r"C:\Users\h\Downloads".into(), to: r"D:\Downloads".into(), t: 1_762_100_000_000 });
        let switches = "{\"t\":1762200000,\"from\":\"balanced\",\"to\":\"gaming\",\"app\":\"Cyberpunk2077.exe\",\"undone\":true}\n{\"t\":1762400000,\"from\":\"balanced\",\"to\":\"ai\",\"app\":\"ollama.exe\",\"undone\":false}\nnot json\n";
        let configs = r#"[{"client":"Claude Code","path":"C:\\Users\\h\\.claude.json","backup":"C:\\Users\\h\\.claude.json.bak","t":1762500000}]"#;
        let all = merge(vec![
            tweaks::entries(cat, &store),
            restore_point::entries(&store),
            moves::entries(&m),
            service::entries(&services),
            profile::entries(switches, 1_762_500_000),
            agent_config::entries(configs, &[]),
        ]);
        let ids: Vec<&str> = all.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["agent_config:1762500000.0", "profile:1762400000", "service:s1", "profile:1762200000", "move:downloads", "restore_point:b1762000000000000000", "tweaks:b1762000000000000000"]);
        assert!(all.windows(2).all(|w| w[0].t >= w[1].t), "newest first");
        let by = |id: &str| all.iter().find(|e| e.id == id).unwrap();
        assert_eq!(by("move:downloads").t, 1_762_100_000, "milliseconds become seconds");
        assert!(by("profile:1762400000").undo.is_some(), "the active switch has Undo");
        assert!(by("profile:1762200000").undone && by("profile:1762200000").undo.is_none());
        assert!(by("tweaks:b1762000000000000000").undo.as_ref().is_some_and(|u| u.needs_admin));
        assert!(by("restore_point:b1762000000000000000").undo.is_none(), "a restore point is listed, not undone here");
        assert!(by("service:s1").detail.contains("DiagTrack"));
        let _ = std::fs::remove_dir_all(&undo_dir);
        let _ = std::fs::remove_dir_all(&services);
    }

    fn a_undo(key: &str) -> Value {
        CALLS.lock().unwrap().push(format!("a:{key}"));
        json!({ "ok": true })
    }

    fn b_undo(key: &str) -> Value {
        CALLS.lock().unwrap().push(format!("b:{key}"));
        json!({ "ok": true })
    }

    #[test]
    fn c6_safety_undo_reaches_the_right_source() {
        let sources = [Source { id: "a", list: Vec::new, undo: a_undo }, Source { id: "move", list: Vec::new, undo: b_undo }];
        assert_eq!(undo_in(&sources, "move:steam:322170")["ok"], true);
        assert_eq!(undo_in(&sources, "a:x")["ok"], true);
        assert_eq!(undo_in(&sources, "zzz:x")["ok"], false);
        assert_eq!(undo_in(&sources, "a:")["ok"], false);
        assert_eq!(undo_in(&sources, "nocolon")["ok"], false);
        assert_eq!(*CALLS.lock().unwrap(), ["b:steam:322170", "a:x"]);
        assert!(SOURCES.iter().map(|s| s.id).eq(["tweaks", "restore_point", "cuda", "move", "gpu", "level", "service", "profile", "agent_config", "autostart"]));
    }
}
