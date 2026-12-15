//! The Customize page's catalog (plan 2026-11-16-v0.4-optimizerduck, Track C): preferences that
//! show their live state and flip both ways, kept apart from the one-way tweaks. A setting is a
//! toggle or a select; each write names a registry value and what it holds in every state. The
//! first write is the one read back to tell the state. No registry value may appear here and in
//! the tweak catalog, or in two settings (`tests/settings.rs`), so each value has one owner.
//!
//! Every setting is HKCU or HKLM throughout: the app writes HKCU itself, and HKLM goes through
//! the elevated `setting-set` tool, which takes only an id and a state from this compiled file.

use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

use crate::catalog::RegType;
use crate::reg::{self, Data};
use crate::val;

const FILE: &str = include_str!("../catalog/settings.json");

pub const GROUPS: [&str; 5] = ["Desktop", "Taskbar", "Explorer", "Gaming", "System"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Toggle,
    Select,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub id: String,
    pub label: String,
}

/// One registry value and what it holds per state; `null` deletes the value.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Write {
    pub key: String,
    pub value: String,
    #[serde(rename = "type")]
    pub ty: RegType,
    pub states: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Setting {
    pub id: String,
    pub label: String,
    pub hint: String,
    pub group: String,
    pub kind: Kind,
    /// The state shown while the first write's value is absent (Windows stores only changes).
    #[serde(default)]
    pub default: Option<String>,
    #[serde(default)]
    pub restart_explorer: bool,
    /// Written out for a select; a toggle gets `on` and `off` when the catalog loads.
    #[serde(default)]
    pub options: Vec<Choice>,
    pub writes: Vec<Write>,
}

impl Setting {
    /// HKLM values need the elevated CLI's admin rights; HKCU ones the app writes itself.
    pub fn needs_admin(&self) -> bool {
        self.writes[0].key.starts_with(r"HKLM\")
    }
}

fn target(w: &Write, state: &str) -> Result<Data, String> {
    let v = w.states.get(state).ok_or_else(|| format!("{}\\{} has no value for {state}", w.key, w.value))?;
    val::reg_from_json(w.ty, v)
}

/// The state the first value stands for: an exact match, else the default when absent, else
/// `None` (a value no state names is unknown, never guessed).
pub fn state_from<'a>(s: &'a Setting, read: &Data) -> Option<&'a str> {
    let first = &s.writes[0];
    s.options.iter().find(|o| matches!(target(first, &o.id), Ok(d) if d == *read)).map(|o| o.id.as_str()).or_else(|| {
        if *read == Data::Absent { s.default.as_deref() } else { None }
    })
}

/// Live read, unelevated (HKLM reads work for any user).
pub fn read_state(s: &Setting) -> Result<Option<String>, String> {
    let first = &s.writes[0];
    Ok(state_from(s, &reg::read(&first.key, &first.value)?).map(String::from))
}

/// Writes every value for `state`. Used by the app for HKCU settings and by the elevated CLI
/// for HKLM ones; all targets are resolved before the first write.
pub fn apply(s: &Setting, state: &str) -> Result<(), String> {
    if !s.options.iter().any(|o| o.id == state) {
        return Err(format!("{} has no state {state:?}", s.id));
    }
    let targets = s.writes.iter().map(|w| target(w, state)).collect::<Result<Vec<_>, _>>()?;
    for (w, data) in s.writes.iter().zip(&targets) {
        reg::write(&w.key, &w.value, data)?;
    }
    Ok(())
}

fn plain_id(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn check_write(w: &Write, ids: &HashSet<&str>) -> Result<(), String> {
    let (hive, rest) = w.key.split_once('\\').ok_or("registry key has no hive")?;
    if !matches!(hive, "HKLM" | "HKCU") || rest.split('\\').any(|p| p.is_empty() || p == "." || p == "..") || w.key.contains(['/', '\0']) {
        return Err(format!("bad registry key {}", w.key));
    }
    if w.value.is_empty() || w.value.contains(['\\', '\0']) {
        return Err(format!("bad value name {}", w.value));
    }
    if w.states.keys().map(String::as_str).collect::<HashSet<_>>() != *ids {
        return Err(format!("{} needs a value for exactly the states", w.value));
    }
    w.states.keys().try_for_each(|st| target(w, st).map(drop))
}

fn check(s: &mut Setting) -> Result<(), String> {
    if !plain_id(&s.id) || s.label.is_empty() || s.hint.is_empty() || !GROUPS.contains(&s.group.as_str()) || s.writes.is_empty() {
        return Err("needs a plain id, a label, a hint, a known group and writes".into());
    }
    if s.kind == Kind::Toggle {
        if !s.options.is_empty() {
            return Err("a toggle's states are on and off".into());
        }
        s.options = [("on", "On"), ("off", "Off")].map(|(id, label)| Choice { id: id.into(), label: label.into() }).to_vec();
    }
    let ids: HashSet<&str> = s.options.iter().map(|o| o.id.as_str()).collect();
    if s.options.len() < 2 || ids.len() != s.options.len() || !s.options.iter().all(|o| plain_id(&o.id) && !o.label.is_empty()) {
        return Err("needs two or more distinct plain states with labels".into());
    }
    s.writes.iter().try_for_each(|w| check_write(w, &ids))?;
    let hklm = s.writes.iter().filter(|w| w.key.starts_with(r"HKLM\")).count();
    if hklm != 0 && hklm != s.writes.len() {
        return Err("a setting is HKCU or HKLM throughout".into());
    }
    let first: Vec<Data> = s.options.iter().map(|o| target(&s.writes[0], &o.id)).collect::<Result<_, _>>()?;
    if first.iter().enumerate().any(|(i, d)| first[..i].contains(d)) {
        return Err("two states would read the same".into());
    }
    match &s.default {
        Some(d) if !ids.contains(d.as_str()) => Err(format!("default {d:?} is not a state")),
        None if !first.contains(&Data::Absent) => Err("needs a default: the first value is never absent".into()),
        _ => Ok(()),
    }
}

/// Parses and validates a settings file.
pub fn parse(json: &str) -> Result<Vec<Setting>, String> {
    let mut all: Vec<Setting> = serde_json::from_str(json).map_err(|e| format!("settings catalog: {e}"))?;
    let mut seen = HashSet::new();
    for s in &mut all {
        check(s).map_err(|e| format!("setting {}: {e}", s.id))?;
        if !seen.insert(s.id.clone()) {
            return Err(format!("setting {}: duplicate id", s.id));
        }
    }
    Ok(all)
}

/// The embedded catalog; `tests/settings.rs` keeps it valid, so a failure here is a build bug.
pub fn load() -> &'static [Setting] {
    static ALL: OnceLock<Vec<Setting>> = OnceLock::new();
    ALL.get_or_init(|| parse(FILE).expect("embedded settings catalog is invalid"))
}

pub fn find(id: &str) -> Option<&'static Setting> {
    load().iter().find(|s| s.id == id)
}
