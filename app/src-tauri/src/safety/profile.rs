//! Safety source: automatic profile switches from `%ProgramData%\Supercharger\profiles\switches.jsonl`.
//! Only the switch that is still active can be undone (the service's `ProfileUndo`); older ones
//! already ended when their app closed.

use super::{Entry, Source};
use serde::Deserialize;
use serde_json::{json, Value};
use supercharge_cli::{call, Server};
use supercharge_core::protocol::{Request, Response};

pub const SOURCE: Source = Source { id: "profile", list, undo };

/// One line as `crates/service/src/profiles/files.rs` writes it; `null` means the settings outside any profile.
#[derive(Deserialize)]
struct Switch {
    t: u64,
    from: Option<String>,
    to: Option<String>,
    app: String,
    #[serde(default)]
    undone: bool,
}

const WINDOW_SECS: u64 = 30 * 86_400;

fn switches(text: &str) -> Vec<Switch> {
    text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// The switch still in force: the newest line, unless it was a switch back or was undone.
fn active(all: &[Switch]) -> Option<&Switch> {
    all.last().filter(|s| s.to.is_some() && !s.undone)
}

pub fn entries(text: &str, now: u64) -> Vec<Entry> {
    let all = switches(text);
    let on = active(&all).map(|s| s as *const Switch);
    all.iter()
        .filter(|s| on == Some(*s as *const Switch) || now.saturating_sub(s.t) <= WINDOW_SECS)
        .filter_map(|s| {
            let to = s.to.as_deref()?;
            let from = s.from.as_deref().unwrap_or("your usual settings");
            let e = Entry::new("profile", &s.t.to_string(), s.t, format!("Profile switched to {to}"), format!("{} started, so the PC went from {from} to {to}", s.app));
            Some(if s.undone {
                e.undo(false, true)
            } else if on == Some(s as *const Switch) {
                e.undo(false, false)
            } else {
                e
            })
        })
        .collect()
}

fn read() -> String {
    supercharge_tweaks::program_data().ok().and_then(|p| std::fs::read_to_string(p.join(r"Supercharger\profiles\switches.jsonl")).ok()).unwrap_or_default()
}

fn list() -> Vec<Entry> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    entries(&read(), now)
}

fn can_undo(text: &str, key: &str) -> bool {
    active(&switches(text)).is_some_and(|s| s.t.to_string() == key)
}

/// The log is written after the service switches, so the service must also name `key` as the profile on now.
fn undo_ok(log: &str, active_since: Option<u64>, key: &str) -> bool {
    can_undo(log, key) && active_since.is_some_and(|t| t.to_string() == key)
}

fn undo(key: &str) -> Value {
    let active_since = match call(Server::Service, &Request::ProfilesGet) {
        Ok(Response::Profiles { state }) => state.active.map(|a| a.since_t),
        _ => None,
    };
    if !undo_ok(&read(), active_since, key) {
        return json!({ "ok": false, "message": "only the profile switch that is still on can be undone" });
    }
    match call(Server::Service, &Request::ProfileUndo) {
        Ok(Response::Error { detail, .. }) => json!({ "ok": false, "message": detail.unwrap_or_else(|| "the service refused".into()) }),
        Ok(_) => json!({ "ok": true }),
        Err(m) => json!({ "ok": false, "message": m }),
    }
}

#[cfg(test)]
#[path = "tests/profile.rs"]
mod tests;
