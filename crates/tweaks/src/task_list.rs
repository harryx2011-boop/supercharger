//! The answer of `schtasks /Query /XML` (every task, one process), parsed without touching Windows.
//! Pure: `sys` runs the tool, this file reads its text and holds the short-lived cache.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Lower-cased task path to its task-level enabled flag; `None` when that task's definition has no
/// readable `<Settings>`. A path that is not a key is a task this PC does not have.
pub type Tasks = HashMap<String, Option<bool>>;

/// Each task is a `<!-- \Path -->` line followed by its definition; the tool prints no names in any
/// other form, and these markers and `<Enabled>` do not change with the display language.
/// `Err` when the text has no `<Tasks>` root: the tool failed, whatever it said about why.
pub fn parse(text: &str) -> Result<Tasks, String> {
    if !text.contains("<Tasks>") {
        return Err(format!("unexpected schtasks output: {}", text.trim().chars().take(120).collect::<String>()));
    }
    Ok(text
        .split("\n<!-- \\")
        .skip(1)
        .filter_map(|chunk| {
            let (name, def) = chunk.split_once(" -->")?;
            Some((format!("\\{name}").to_lowercase(), crate::sys::enabled_in_xml(def)))
        })
        .collect())
}

/// `Ok(Some(on))` registered, `Ok(None)` not registered, `Err` registered but unreadable.
pub fn state(tasks: &Tasks, path: &str) -> Result<Option<bool>, String> {
    match tasks.get(&path.to_lowercase()) {
        None => Ok(None),
        Some(Some(on)) => Ok(Some(*on)),
        Some(None) => Err(format!("task {path}: unreadable definition")),
    }
}

type Held = Option<(Instant, Result<Arc<Tasks>, String>)>;

/// One slot holding the last answer, good for `ttl`. A failed fetch is held too, so a broken tool
/// is asked once per window, not once per tweak. The lock is held while fetching: threads that ask
/// together wait for the one process.
pub struct Cache(Mutex<Held>);

impl Default for Cache {
    fn default() -> Self {
        Self::new()
    }
}

impl Cache {
    pub const fn new() -> Self {
        Cache(Mutex::new(None))
    }

    pub fn get(&self, ttl: Duration, fetch: impl FnOnce() -> Result<Tasks, String>) -> Result<Arc<Tasks>, String> {
        let mut slot = self.0.lock().unwrap_or_else(|e| e.into_inner());
        match &*slot {
            Some((at, answer)) if at.elapsed() < ttl => answer.clone(),
            _ => {
                let answer = fetch().map(Arc::new);
                *slot = Some((Instant::now(), answer.clone()));
                answer
            }
        }
    }

    pub fn clear(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}
