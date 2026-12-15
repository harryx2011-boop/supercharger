//! Safety source: AI agent config files Supercharger wrote (`agent-configs.json`, written by the
//! agent setup). Undo puts the backup back, or removes a file that did not exist before; undone
//! entries are remembered in `safety-undone.json`, since the setup log has no such flag.

use super::{ok_or_message, Entry, Source};
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;

pub const SOURCE: Source = Source { id: "agent_config", list, undo };

#[derive(Deserialize)]
struct Written {
    client: String,
    path: String,
    backup: Option<String>,
    t: u64,
}

fn key(i: usize, w: &Written) -> String {
    format!("{}.{i}", w.t)
}

pub fn entries(text: &str, undone: &[String]) -> Vec<Entry> {
    let all: Vec<Written> = serde_json::from_str(text).unwrap_or_default();
    all.iter()
        .enumerate()
        .map(|(i, w)| {
            let k = key(i, w);
            let detail = match &w.backup {
                Some(b) => format!("Wrote {}; the old file is kept at {b}", w.path),
                None => format!("Made {}", w.path),
            };
            let done = undone.contains(&k);
            Entry::new("agent_config", &k, w.t, format!("Set up {} to use Supercharger", w.client), detail).undo(false, done)
        })
        .collect()
}

fn read(name: &str) -> String {
    crate::bench::data_file(name).ok().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default()
}

fn undone() -> Vec<String> {
    serde_json::from_str(&read("safety-undone.json")).unwrap_or_default()
}

fn list() -> Vec<Entry> {
    entries(&read("agent-configs.json"), &undone())
}

fn restore(w: &Written) -> Result<(), String> {
    let path = Path::new(&w.path);
    match &w.backup {
        Some(b) => std::fs::copy(b, path).map(|_| ()).map_err(|e| format!("cannot put back {b}: {e}")),
        None => std::fs::remove_file(path).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }).map_err(|e| format!("cannot remove {}: {e}", w.path)),
    }
}

fn undo(k: &str) -> Value {
    let all: Vec<Written> = serde_json::from_str(&read("agent-configs.json")).unwrap_or_default();
    let mut done = undone();
    let found = all.iter().enumerate().find(|(i, w)| key(*i, w) == k).map(|(_, w)| w);
    ok_or_message(match found {
        None => Err("that config change is not in the log".into()),
        Some(_) if done.iter().any(|d| d == k) => Err("already undone".into()),
        Some(w) => restore(w).and_then(|()| {
            done.push(k.to_string());
            crate::bench::save_json(&crate::bench::data_file("safety-undone.json")?, &done)
        }),
    })
}
