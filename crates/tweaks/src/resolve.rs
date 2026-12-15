//! The catalog as one PC sees it: tweaks whose `when` fails are dropped, `{display-adapter}`
//! keys become the real adapter keys and `"{ramKb}"` values become this PC's RAM. Detect, apply
//! and undo all read this view, so they always agree on which tweaks and which concrete actions
//! exist.

use serde_json::{json, Value};

use crate::adapter::{self, PLACEHOLDER};
use crate::catalog::{Action, Catalog, RegType, Tweak};
use crate::machine::Machine;

/// A registry value of this text, in a dword or qword, means the installed RAM in KB.
const RAM_KB: &str = "{ramKb}";

impl Catalog {
    pub fn for_machine(&self, m: &Machine) -> Catalog {
        let tweaks = self.tweaks.iter().filter(|t| t.when.as_ref().is_none_or(|w| w.holds(m))).filter_map(|t| expand(t, m)).collect();
        Catalog { tweaks }
    }
}

fn expand(t: &Tweak, m: &Machine) -> Option<Tweak> {
    let vendor = t.when.as_ref().and_then(|w| w.gpu);
    let mut actions = vec![];
    for a in &t.actions {
        match (a, vendor) {
            (Action::Reg { key, .. }, Some(v)) if key == PLACEHOLDER => {
                actions.extend(adapter::class_keys(v, &m.adapters).into_iter().map(|key| with_key(a, key)));
            }
            _ => actions.push(a.clone()),
        }
    }
    let actions: Vec<Action> = actions.iter().map(|a| with_ram(a, m.ram_kb)).collect();
    let usable = actions.iter().all(|a| a.target(true).is_ok() && a.target(false).is_ok());
    (usable && !actions.is_empty()).then(|| Tweak { actions, ..t.clone() })
}

fn with_key(a: &Action, key: String) -> Action {
    match a {
        Action::Reg { value, ty, on, off, .. } => Action::Reg { key, value: value.clone(), ty: *ty, on: on.clone(), off: off.clone() },
        other => other.clone(),
    }
}

/// The action with `"{ramKb}"` in a dword or qword replaced by `kb`. An unknown (0) RAM leaves the placeholder
/// in, which makes the action unusable.
pub(crate) fn with_ram(a: &Action, kb: u64) -> Action {
    match a {
        Action::Reg { key, value, ty, on, off } if *ty != RegType::Sz => {
            let fill = |v: &Value| if v == RAM_KB && kb > 0 { json!(kb) } else { v.clone() };
            Action::Reg { key: key.clone(), value: value.clone(), ty: *ty, on: fill(on), off: fill(off) }
        }
        other => other.clone(),
    }
}
