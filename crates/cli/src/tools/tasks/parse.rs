//! Pure reading of `schtasks /query /fo csv /v` (plan 2026-11-16-v0.4, S11-S12). Columns are read
//! by position: the header text and the state words change with the Windows language, and the
//! header repeats before every folder. A task row is the one whose name starts with a backslash.

#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub path: String,
    pub name: String,
    pub folder: String,
    pub state: String,
    pub enabled: bool,
    pub last_run: Option<String>,
    pub last_result: Option<i64>,
    pub next_run: Option<String>,
    pub author: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Scope {
    Microsoft,
    ThirdParty,
}

/// Columns before "Task To Run" and from "Scheduled Task State" on. The middle three (what it
/// runs, start folder, comment) can hold stray quotes, so those are counted from each end.
const LEAD: usize = 8;
const TAIL: usize = 17;

/// Every task once, in listing order. Header rows, continuation rows (a task with several
/// triggers) and duplicate names are dropped.
pub fn parse(csv: &str) -> Vec<Task> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for line in csv.lines() {
        let Some(t) = record(line) else { continue };
        if seen.insert(t.path.to_lowercase()) {
            out.push(t);
        }
    }
    out
}

fn record(line: &str) -> Option<Task> {
    let body = line.trim().strip_prefix('"')?.strip_suffix('"')?;
    let f: Vec<&str> = body.split("\",\"").collect();
    if f.len() < LEAD + TAIL || !f[1].starts_with('\\') {
        return None;
    }
    let (path, status, state) = (f[1], f[3], f[f.len() - TAIL]);
    let (folder, name) = path.rsplit_once('\\')?;
    let known = |s: &str| (!s.is_empty() && !s.eq_ignore_ascii_case("N/A")).then(|| s.to_string());
    Some(Task {
        path: path.to_string(),
        name: name.to_string(),
        folder: if folder.is_empty() { "\\".into() } else { folder.to_string() },
        state: status.to_string(),
        enabled: !state.eq_ignore_ascii_case(status),
        last_run: known(f[5]),
        last_result: f[6].trim().parse().ok(),
        next_run: known(f[2]),
        author: known(f[7]),
    })
}

/// Under `\Microsoft\` (any depth). `\MicrosoftEdgeUpdate...` at the root is a vendor task.
pub fn is_microsoft(path: &str) -> bool {
    path.get(..11).is_some_and(|p| p.eq_ignore_ascii_case("\\Microsoft\\"))
}

pub fn classify(path: &str) -> Scope {
    if is_microsoft(path) { Scope::Microsoft } else { Scope::ThirdParty }
}

#[cfg(test)]
#[path = "tests/parse.rs"]
mod tests;
