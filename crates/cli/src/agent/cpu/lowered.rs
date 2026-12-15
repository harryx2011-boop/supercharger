//! Which processes cpu_lower changed, so cpu_restore undoes exactly those. ResourceManager's
//! `lowered.json` format and lock (`cpu/store.mjs`): `{version: 1, lowered: {pid: entry}}`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::agent::lockdir;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    pub start_ms: u64,
    pub mode: String,
    pub priority: String,
    pub at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending: Option<String>,
}

pub type Lowered = BTreeMap<String, Entry>;

/// `RM_STATE`, else `%USERPROFILE%\.claude\state\resource-manager`.
pub fn dir() -> PathBuf {
    std::env::var_os("RM_STATE").map(PathBuf::from).unwrap_or_else(|| crate::agent::home().join(r".claude\state\resource-manager"))
}

pub fn read_at(dir: &Path) -> Result<Lowered, String> {
    let file = dir.join("lowered.json");
    let text = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Lowered::new()),
        Err(e) => return Err(format!("cannot read {}: {e}", file.display())),
    };
    #[derive(Deserialize)]
    struct File {
        lowered: Lowered,
    }
    serde_json::from_str::<File>(&text).map(|f| f.lowered).map_err(|_| format!("{} is unreadable; fix or remove it by hand before lowering more processes", file.display()))
}

pub fn update_at(dir: &Path, f: impl FnOnce(&mut Lowered)) -> Result<Lowered, String> {
    lockdir::with_lock(dir, "lowered.lock", Duration::from_secs(15), || {
        let mut lowered = read_at(dir)?;
        f(&mut lowered);
        let tmp = dir.join(format!("lowered.json.{}.tmp", std::process::id()));
        let body = serde_json::to_string_pretty(&json!({ "version": 1, "lowered": lowered })).unwrap_or_default();
        std::fs::write(&tmp, body).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, dir.join("lowered.json")).map_err(|e| format!("cannot replace lowered.json: {e}"))?;
        Ok(lowered)
    })
}
