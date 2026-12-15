//! The dial's last applied level (plan Q83), kept at `%LOCALAPPDATA%\Supercharger\level.json` so the
//! pill can say "Applied <time>". The level only counts while the plan it set is still active:
//! a plan changed elsewhere since makes `level_current` report no level.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stored {
    pub level: String,
    /// Milliseconds since 1970.
    pub applied_at: u64,
    pub power_plan: String,
    pub power_plan_guid: String,
}

fn path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Supercharger").join("level.json"))
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

pub fn load() -> Option<Stored> {
    serde_json::from_str(&std::fs::read_to_string(path()?).ok()?).ok()
}

pub fn save(s: &Stored) -> Result<(), String> {
    let p = path().ok_or("LOCALAPPDATA is not set")?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    std::fs::write(&p, serde_json::to_string(s).unwrap_or_default()).map_err(|e| format!("cannot write {}: {e}", p.display()))
}

/// What `apply-level` wrote, as a `Stored` when it applied.
pub fn from_result(v: &Value, at: u64) -> Option<Stored> {
    (v["ok"] == true).then_some(())?;
    Some(Stored {
        level: v["level"].as_str()?.into(),
        applied_at: at,
        power_plan: v["powerPlan"].as_str()?.into(),
        power_plan_guid: v["powerPlanGuid"].as_str()?.into(),
    })
}

/// `{level|null, appliedAt|null, powerPlan}` from the stored level and the plan active now.
pub fn current(stored: Option<Stored>, active: Option<(String, String)>) -> Value {
    let plan = active.as_ref().map(|(_, name)| name.clone());
    match stored {
        Some(s) if active.as_ref().is_some_and(|(guid, _)| guid.eq_ignore_ascii_case(&s.power_plan_guid)) => {
            json!({ "level": s.level, "appliedAt": s.applied_at, "powerPlan": plan })
        }
        _ => json!({ "level": null, "appliedAt": null, "powerPlan": plan }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ULT: &str = "3b8db7e0-d493-4c76-9884-4f965f550055";

    fn applied() -> Value {
        json!({ "ok": true, "level": "max", "powerPlan": "Ultimate Performance", "powerPlanGuid": ULT, "gpuLimitW": 215 })
    }

    #[test]
    fn q83_an_applied_level_is_stored_with_its_time() {
        let s = from_result(&applied(), 1_700_000_000_000).unwrap();
        assert_eq!((s.level.as_str(), s.applied_at, s.power_plan_guid.as_str()), ("max", 1_700_000_000_000, ULT));
        let failed = json!({ "ok": false, "level": "max", "message": "cancelled" });
        assert_eq!(from_result(&failed, 1), None, "a failed apply is not stored");
    }

    #[test]
    fn q83_current_shows_the_level_only_while_its_plan_is_active() {
        let s = from_result(&applied(), 42).unwrap();
        let ours = Some((ULT.to_uppercase(), "Ultimate Performance".to_string()));
        assert_eq!(current(Some(s.clone()), ours), json!({ "level": "max", "appliedAt": 42, "powerPlan": "Ultimate Performance" }));
        let changed = Some(("381b4222-f694-41f0-9685-ff5bb260df2e".to_string(), "Balanced".to_string()));
        assert_eq!(current(Some(s), changed), json!({ "level": null, "appliedAt": null, "powerPlan": "Balanced" }));
        assert_eq!(current(None, None), json!({ "level": null, "appliedAt": null, "powerPlan": null }));
    }
}
