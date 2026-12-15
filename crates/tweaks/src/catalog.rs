//! The compiled tweak catalog: data files under `catalog/`, embedded at build time and validated
//! on load. Only the typed action kinds below exist; there is no "run a command" kind.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::sync::OnceLock;

use crate::adapter;
use crate::conditions::When;
use crate::machine::Machine;
use crate::resolve;
use crate::service_rules;
use crate::val::{self, Val};

pub const CATEGORIES: [&str; 7] = ["Gaming", "Latency", "Power", "Network", "Privacy", "AI/CUDA", "Windows"];

const FILES: &[&str] = &[
    include_str!("../catalog/gaming.json"),
    include_str!("../catalog/latency.json"),
    include_str!("../catalog/power.json"),
    include_str!("../catalog/network.json"),
    include_str!("../catalog/privacy.json"),
    include_str!("../catalog/privacy-content.json"),
    include_str!("../catalog/ai.json"),
    include_str!("../catalog/windows.json"),
    include_str!("../catalog/services.json"),
    include_str!("../catalog/tasks.json"),
    include_str!("../catalog/expert.json"),
    include_str!("../catalog/gpu-vendor.json"),
    include_str!("../catalog/services-lean.json"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Evidence {
    Proven,
    Unproven,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RegType {
    Dword,
    Qword,
    Sz,
}

/// Service start types the catalog may set (Windows' 2, 3, 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StartType {
    Auto,
    Manual,
    Disabled,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Action {
    /// `on`/`off`: the value to write; `null` deletes the value (Windows then uses its default).
    Reg { key: String, value: String, #[serde(rename = "type")] ty: RegType, on: Value, off: Value },
    Service { name: String, on: StartType, off: StartType },
    /// A setting of the active power plan, AC and DC alike.
    Power { sub: String, setting: String, on: u32, off: u32 },
    /// The active power plan (a fixed built-in GUID).
    Plan { on: String, off: String },
    /// A scheduled task's enabled state; `on` is the state the tweak sets.
    Task { path: String, on: bool },
}

impl Action {
    /// What the action writes, as recorded in the undo log and checked on revert.
    pub fn key(&self) -> String {
        match self {
            Action::Reg { key, value, .. } => format!(r"{key}\{value}"),
            Action::Service { name, .. } => format!("service:{name}"),
            Action::Power { sub, setting, .. } => format!("power:{sub}/{setting}"),
            Action::Plan { .. } => "power:plan".into(),
            Action::Task { path, .. } => format!("task:{path}"),
        }
    }

    /// Whether `current` already holds the tweak's value; a service no more eager than its target does.
    pub fn holds(&self, current: &Val) -> bool {
        match (self, current) {
            (Action::Service { on, .. }, Val::Start(now)) => service_rules::holds(*now, *on),
            _ => self.target(true).is_ok_and(|t| t == *current),
        }
    }

    /// The value the tweak sets (`true`) or Windows' default (`false`).
    pub fn target(&self, on: bool) -> Result<Val, String> {
        let pick = |a: &Value, b: &Value| if on { a.clone() } else { b.clone() };
        Ok(match self {
            Action::Reg { ty, on: a, off: b, .. } => Val::Reg(val::reg_from_json(*ty, &pick(a, b))?),
            Action::Service { on: a, off: b, .. } => Val::Start(if on { *a } else { *b }),
            Action::Power { on: a, off: b, .. } => {
                let v = if on { *a } else { *b };
                Val::Power { ac: v, dc: v, scheme: val::Scheme(None) }
            }
            Action::Plan { on: a, off: b } => Val::Plan(val::norm_guid(if on { a } else { b }).ok_or("bad plan GUID")?),
            Action::Task { on: a, .. } => Val::Task(if on { *a } else { !*a }),
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tweak {
    pub id: String,
    pub name: String,
    pub category: String,
    pub what: String,
    pub evidence: Evidence,
    #[serde(default)]
    pub risk: Option<Risk>,
    pub source: String,
    #[serde(default)]
    pub credit: Option<String>,
    #[serde(default)]
    pub od_key: Option<String>,
    pub costs: Vec<String>,
    #[serde(default)]
    pub expert: bool,
    #[serde(default)]
    pub needs_reboot: bool,
    /// Machine facts this PC must have for the tweak to exist here; absent means everywhere.
    #[serde(default)]
    pub when: Option<When>,
    /// Service-only tweaks: an action Windows refuses is left alone (and never recorded) instead of failing the tweak.
    #[serde(default)]
    pub best_effort: bool,
    pub actions: Vec<Action>,
}

impl Tweak {
    /// Anything outside HKCU needs the elevated CLI's admin rights.
    pub fn needs_admin(&self) -> bool {
        !self.actions.iter().all(|a| matches!(a, Action::Reg { key, .. } if key.starts_with(r"HKCU\")))
    }

    /// Service start types only change at the next boot.
    pub fn reboot(&self) -> bool {
        self.needs_reboot || self.actions.iter().any(|a| matches!(a, Action::Service { .. }))
    }
}

#[derive(Debug)]
pub struct Catalog {
    pub tweaks: Vec<Tweak>,
}

impl Catalog {
    pub fn find(&self, id: &str) -> Option<&Tweak> {
        self.tweaks.iter().find(|t| t.id == id)
    }
}

/// Every embedded tweak, whatever this PC is. The tests in `tests/catalog.rs` keep it valid, so a failure here is a build bug.
pub fn all() -> &'static Catalog {
    static CAT: OnceLock<Catalog> = OnceLock::new();
    CAT.get_or_init(|| parse(FILES).expect("embedded tweak catalog is invalid"))
}

/// The tweaks that exist on this PC: `all()` filtered for the detected machine, once.
pub fn load() -> &'static Catalog {
    static CAT: OnceLock<Catalog> = OnceLock::new();
    CAT.get_or_init(|| all().for_machine(&Machine::detect()))
}

/// Parses JSON arrays of tweaks and validates the whole set.
pub fn parse(files: &[&str]) -> Result<Catalog, String> {
    let mut tweaks = Vec::new();
    for (i, f) in files.iter().enumerate() {
        let part: Vec<Tweak> = serde_json::from_str(f).map_err(|e| format!("catalog file {i}: {e}"))?;
        tweaks.extend(part);
    }
    let cat = Catalog { tweaks };
    validate(&cat)?;
    Ok(cat)
}

fn plain(s: &str, extra: &[char]) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(&c))
}

fn check_key(key: &str) -> Result<(), String> {
    let (hive, rest) = key.split_once('\\').ok_or("registry key has no hive")?;
    if !matches!(hive, "HKLM" | "HKCU") {
        return Err(format!("hive {hive} is not HKLM or HKCU"));
    }
    if rest.split('\\').any(|s| s.is_empty() || s == "." || s == "..") || key.contains(['/', '\0']) {
        return Err(format!("bad registry path {key}"));
    }
    Ok(())
}

fn check_action(a: &Action) -> Result<(), String> {
    match a {
        Action::Reg { key, value, .. } => {
            if key != adapter::PLACEHOLDER {
                check_key(key)?;
            }
            if value.contains(['\\', '\0']) {
                return Err(format!("bad value name {value}"));
            }
        }
        Action::Service { name, .. } if !plain(name, &['_', '.', '-']) => return Err(format!("bad service name {name}")),
        Action::Power { sub, setting, .. } if val::norm_guid(sub).is_none() || val::norm_guid(setting).is_none() => {
            return Err("power setting needs two GUIDs".into());
        }
        Action::Task { path, .. } if !path.starts_with(r"\Microsoft\") || path.contains("..") || !plain(path, &['\\', ' ', '-', '_', '.']) => {
            return Err(format!("bad task path {path}"));
        }
        _ => {}
    }
    let resolved = resolve::with_ram(a, 1);
    resolved.target(true)?;
    resolved.target(false)?;
    Ok(())
}

/// Ids, categories, sources and every action's kind, target and values.
pub fn validate(cat: &Catalog) -> Result<(), String> {
    let mut ids = HashSet::new();
    for t in &cat.tweaks {
        let bad = |why: String| Err(format!("tweak {}: {why}", t.id));
        if !plain(&t.id, &['-']) || t.id.chars().any(|c| c.is_ascii_uppercase()) {
            return bad("id must be lowercase letters, digits and dashes".into());
        }
        if !ids.insert(t.id.as_str()) {
            return bad("duplicate id".into());
        }
        if !CATEGORIES.contains(&t.category.as_str()) {
            return bad(format!("unknown category {}", t.category));
        }
        if !t.source.starts_with("https://") || t.name.is_empty() || t.what.is_empty() || t.actions.is_empty() {
            return bad("needs a name, a what, an https source and actions".into());
        }
        let on_gpu = t.when.as_ref().is_some_and(|w| w.gpu.is_some());
        if !on_gpu && t.actions.iter().any(|a| matches!(a, Action::Reg { key, .. } if key == adapter::PLACEHOLDER)) {
            return bad("a {display-adapter} key needs when.gpu".into());
        }
        if t.best_effort && !t.actions.iter().all(|a| matches!(a, Action::Service { .. })) {
            return bad("bestEffort is only for tweaks made of service actions".into());
        }
        if let Some(k) = t.od_key.as_deref().filter(|k| !crate::od_keys::is_release_key(k)) {
            return bad(format!("odKey {k:?} is not an optimizerDuck release key"));
        }
        if t.id == service_rules::LEAN_ID {
            service_rules::check_lean(t).or_else(bad)?;
        }
        for a in &t.actions {
            if let Err(e) = check_action(a) {
                return bad(e);
            }
        }
    }
    Ok(())
}
