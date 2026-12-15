//! The curated services list (Q20), compiled in like the tweaks catalog: each entry has a
//! Safe / Caution / Leave on tag, a plain reason and a source. `bloat` entries form the one
//! reviewed batch, each with its recommended start type. A `critical` entry is never changed.

use std::sync::OnceLock;

use serde::Deserialize;

use super::scm::StartType;

/// This app's own service, refused like the critical ones.
pub const OWN_SERVICE: &str = "supercharge";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tag {
    Safe,
    Caution,
    LeaveOn,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub name: String,
    pub tag: Tag,
    pub why: String,
    pub source: String,
    #[serde(default)]
    pub bloat: bool,
    #[serde(default)]
    pub recommended: Option<StartType>,
    #[serde(default)]
    pub critical: bool,
}

pub fn load() -> &'static [Entry] {
    static CATALOG: OnceLock<Vec<Entry>> = OnceLock::new();
    CATALOG.get_or_init(|| serde_json::from_str(include_str!("catalog.json")).expect("services catalog.json is valid (tested)"))
}

/// Service names are case-insensitive in Windows.
pub fn find(name: &str) -> Option<&'static Entry> {
    load().iter().find(|e| e.name.eq_ignore_ascii_case(name))
}

pub fn is_critical(name: &str) -> bool {
    name.eq_ignore_ascii_case(OWN_SERVICE) || find(name).is_some_and(|e| e.critical)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p5_every_catalog_service_has_a_tag_a_reason_and_a_source() {
        let cat = load();
        assert!(cat.len() >= 60, "{} entries", cat.len());
        for e in cat {
            assert!(!e.name.is_empty() && !e.name.contains([' ', '\\', '/', ',', '=']), "{}", e.name);
            assert!(e.why.len() > 15 && e.why.ends_with('.'), "{}: {}", e.name, e.why);
            assert!(e.source.starts_with("https://"), "{}: {}", e.name, e.source);
            if e.critical {
                assert!(e.tag == Tag::LeaveOn && !e.bloat, "{} is critical", e.name);
            }
            if e.bloat {
                assert_eq!(e.tag, Tag::Safe, "{}: only Safe services go in the batch", e.name);
                assert!(matches!(e.recommended, Some(StartType::Manual | StartType::Disabled)), "{}", e.name);
            } else {
                assert_eq!(e.recommended, None, "{}", e.name);
            }
            assert_eq!(cat.iter().filter(|o| o.name.eq_ignore_ascii_case(&e.name)).count(), 1, "{} twice", e.name);
        }
        assert!(cat.iter().filter(|e| e.bloat).count() >= 5);
    }

    #[test]
    fn p5_core_windows_services_and_this_one_are_critical() {
        for name in ["RpcSs", "DcomLaunch", "LSM", "SamSs", "Winmgmt", "EventLog", "PlugPlay", "Power", "BFE", "MpsSvc", "WinDefend", "supercharge", "rpcss", "SUPERCHARGE"] {
            assert!(is_critical(name), "{name}");
        }
        for name in ["DiagTrack", "SysMain", "Spooler", "SomeVendorUpdater"] {
            assert!(!is_critical(name), "{name}");
        }
    }
}
