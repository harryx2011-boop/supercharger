//! `%ProgramData%\Supercharger\profiles` (R10: SYSTEM and Administrators write, Users read):
//! `profiles.json` is the stored `ProfilesState` without `active`; `switches.jsonl` has one
//! `{t, from, to, app, undone}` line per switch, read by the Safety page. `from` and `to` are
//! profile ids, null for the settings outside any profile; `t` matches the alert's `profile:<t>`.
//! `active.json` holds the profile in force and the settings to put back.

use std::io::Write;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use supercharge_core::profiles::{ActiveProfile, Profile};

use super::power::Snapshot;

const DIR_SDDL: &str = "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FR;;;BU)";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stored {
    pub enabled: bool,
    pub profiles: Vec<Profile>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Switch {
    pub t: u64,
    pub from: Option<String>,
    pub to: Option<String>,
    pub app: String,
    pub undone: bool,
}

/// `active.json`: the profile in force and the settings to put back, so a service restart or a
/// reboot mid-profile still switches back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InForce {
    pub active: ActiveProfile,
    pub snapshot: Snapshot,
}

pub struct Files {
    dir: PathBuf,
}

impl Files {
    #[cfg(test)]
    pub fn at(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// The secured ProgramData folder; fails without SYSTEM or admin rights (console mode).
    pub fn open() -> Result<Self, String> {
        let root = crate::store::program_data()?.join("Supercharger");
        crate::store::secure_dir(&root, crate::store::DIR_SDDL)?;
        let dir = root.join("profiles");
        crate::store::secure_dir(&dir, DIR_SDDL)?;
        Ok(Self { dir })
    }

    pub fn load(&self) -> Option<Stored> {
        serde_json::from_str(&std::fs::read_to_string(self.dir.join("profiles.json")).ok()?).ok()
    }

    pub fn save(&self, s: &Stored) -> Result<(), String> {
        let body = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
        std::fs::write(self.dir.join("profiles.json"), body).map_err(|e| format!("cannot save the profiles: {e}"))
    }

    pub fn load_in_force(&self) -> Option<InForce> {
        serde_json::from_str(&std::fs::read_to_string(self.dir.join("active.json")).ok()?).ok()
    }

    /// Writes what is in force, or removes the record when nothing is.
    pub fn save_in_force(&self, now: Option<&InForce>) -> Result<(), String> {
        let path = self.dir.join("active.json");
        match now {
            Some(f) => std::fs::write(&path, serde_json::to_string(f).map_err(|e| e.to_string())?),
            None => std::fs::remove_file(&path).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
        }
        .map_err(|e| format!("cannot record the active profile: {e}"))
    }

    pub fn log(&self, s: &Switch) -> Result<(), String> {
        let line = serde_json::to_string(s).map_err(|e| e.to_string())?;
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join("switches.jsonl"))
            .and_then(|mut f| writeln!(f, "{line}"))
            .map_err(|e| format!("cannot log the switch: {e}"))
    }

    #[cfg(test)]
    pub fn switches(&self) -> Vec<Switch> {
        let body = std::fs::read_to_string(self.dir.join("switches.jsonl")).unwrap_or_default();
        body.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
    }

    /// Marks the switch into `to` at `t` undone; other lines stay as written.
    pub fn mark_undone(&self, t: u64, to: &str) -> Result<(), String> {
        let path = self.dir.join("switches.jsonl");
        let body = std::fs::read_to_string(&path).map_err(|e| format!("cannot read the switch log: {e}"))?;
        let lines: String = body
            .lines()
            .map(|l| match serde_json::from_str::<Switch>(l) {
                Ok(s) if s.t == t && s.to.as_deref() == Some(to) => serde_json::to_string(&Switch { undone: true, ..s }).unwrap_or_else(|_| l.into()),
                _ => l.into(),
            })
            .map(|l| l + "\n")
            .collect();
        std::fs::write(&path, lines).map_err(|e| format!("cannot update the switch log: {e}"))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn temp(tag: &str) -> Files {
        let dir = std::env::temp_dir().join(format!("supercharge-profiles-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Files::at(dir)
    }

    pub fn remove(f: Files) {
        std::fs::remove_dir_all(f.dir).unwrap();
    }

    #[test]
    fn the_state_is_stored_without_active_and_loads_back() {
        let f = temp("state");
        assert_eq!(f.load(), None);
        let s = Stored { enabled: false, profiles: crate::profiles::defaults() };
        f.save(&s).unwrap();
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(f.dir.join("profiles.json")).unwrap()).unwrap();
        assert!(raw.get("active").is_none() && raw["profiles"][0]["pause_cleaner"] == true, "{raw}");
        assert_eq!(f.load(), Some(s));
        remove(f);
    }

    #[test]
    fn switches_append_and_undo_marks_only_its_own_line() {
        let f = temp("switches");
        let sw = |t, from: Option<&str>, to: Option<&str>| Switch { t, from: from.map(Into::into), to: to.map(Into::into), app: "Fortnite".into(), undone: false };
        f.log(&sw(10, None, Some("gaming"))).unwrap();
        f.log(&sw(20, Some("gaming"), None)).unwrap();
        f.log(&sw(30, None, Some("gaming"))).unwrap();
        f.mark_undone(30, "gaming").unwrap();
        let undone: Vec<bool> = f.switches().iter().map(|s| s.undone).collect();
        assert_eq!(undone, [false, false, true]);
        let first = std::fs::read_to_string(f.dir.join("switches.jsonl")).unwrap();
        assert_eq!(first.lines().next(), Some(r#"{"t":10,"from":null,"to":"gaming","app":"Fortnite","undone":false}"#));
        remove(f);
    }
}
