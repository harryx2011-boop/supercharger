//! Auto profile types (plan 2026-11-09-v0.3, goal 12). A profile holds a dial level, not raw GPU
//! offsets, so an automatic switch never writes a curve.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DialLevel {
    Quiet,
    Balanced,
    Max,
    Surge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecorderSensitivity {
    #[default]
    Normal,
    Sensitive,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub level: DialLevel,
    pub pause_cleaner: bool,
    pub recorder: RecorderSensitivity,
    /// Also match the `games` list.
    pub games: bool,
    /// Exe names only, never paths.
    pub triggers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveProfile {
    pub id: String,
    pub app: String,
    pub since_t: u64,
    pub previous: Option<DialLevel>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfilesState {
    pub enabled: bool,
    pub profiles: Vec<Profile>,
    pub active: Option<ActiveProfile>,
}

impl ProfilesState {
    /// The recorder setting of the profile in force; Normal when none is.
    pub fn recorder(&self) -> RecorderSensitivity {
        let Some(active) = &self.active else { return RecorderSensitivity::Normal };
        self.profiles.iter().find(|p| p.id == active.id).map_or(RecorderSensitivity::Normal, |p| p.recorder)
    }
}

pub const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
/// Windows' hidden Ultimate Performance scheme.
pub const ULTIMATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
/// Our fixed copy of Ultimate, for editions that only offer it through `-duplicatescheme`.
pub const ULTIMATE_COPY: &str = "5c0e3a7d-2b9f-4e61-a8d4-7f3c1e9b5a20";

impl DialLevel {
    pub const ALL: [DialLevel; 4] = [DialLevel::Quiet, DialLevel::Balanced, DialLevel::Max, DialLevel::Surge];

    pub fn name(self) -> &'static str {
        match self {
            DialLevel::Quiet => "quiet",
            DialLevel::Balanced => "balanced",
            DialLevel::Max => "max",
            DialLevel::Surge => "surge",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.name() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            DialLevel::Quiet => "Quiet",
            DialLevel::Balanced => "Balanced",
            DialLevel::Max => "Max",
            DialLevel::Surge => "Surge",
        }
    }
}

/// Q82: true for the Ultimate Performance plan, false for Balanced.
pub fn wants_ultimate(level: DialLevel) -> bool {
    matches!(level, DialLevel::Max | DialLevel::Surge)
}

/// Q82: the GPU power limit the level asks for; the service still clamps it (F5).
pub fn gpu_watts(level: DialLevel, stock_w: u32, max_w: u32) -> u32 {
    match level {
        DialLevel::Quiet => stock_w * 80 / 100,
        DialLevel::Balanced | DialLevel::Max => stock_w,
        DialLevel::Surge => max_w,
    }
}

/// The level a plan and GPU limit amount to. `ultimate` is None for a plan that is neither
/// Balanced nor Ultimate; `watts` None means no GPU, so the plan alone decides.
pub fn level_of(ultimate: Option<bool>, watts: Option<u32>, stock_w: u32, max_w: u32) -> Option<DialLevel> {
    let ultimate = ultimate?;
    [DialLevel::Balanced, DialLevel::Max, DialLevel::Quiet, DialLevel::Surge]
        .into_iter()
        .find(|&l| wants_ultimate(l) == ultimate && watts.is_none_or(|w| w == gpu_watts(l, stock_w, max_w)))
}

/// Makes the level's plan active through `run` (powercfg-style arguments), returning the GUID in
/// force. Ultimate is hidden on some editions (Win 11 Home): then an Ultimate copy already on the
/// PC (`existing`) is used, else our fixed copy, made with `/duplicatescheme` the first time.
pub fn set_plan(ultimate: bool, existing: Option<&str>, run: &mut impl FnMut(&[&str]) -> Result<(), String>) -> Result<String, String> {
    if !ultimate {
        return run(&["/setactive", BALANCED]).map(|_| BALANCED.into());
    }
    for guid in [Some(ULTIMATE), existing, Some(ULTIMATE_COPY)].into_iter().flatten() {
        if run(&["/setactive", guid]).is_ok() {
            return Ok(guid.into());
        }
    }
    run(&["/duplicatescheme", ULTIMATE, ULTIMATE_COPY])?;
    run(&["/setactive", ULTIMATE_COPY]).map(|_| ULTIMATE_COPY.into())
}

/// `name.exe` with letters, digits, spaces and `._()+-` only (threat model R21).
pub fn valid_trigger(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".exe").or_else(|| name.strip_suffix(".EXE")) else { return false };
    !stem.is_empty() && name.len() <= 68 && stem.chars().all(|c| c.is_ascii_alphanumeric() || " ._()+-".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triggers_are_plain_exe_names() {
        for ok in ["python.exe", "LM Studio.exe", "ComfyUI.exe", "Code (x64).exe"] {
            assert!(valid_trigger(ok), "{ok}");
        }
        for bad in ["", ".exe", "python", "C:\\x\\python.exe", "..\\a.exe", "a.exe;calc", "a/b.exe"] {
            assert!(!valid_trigger(bad), "{bad}");
        }
    }

    #[test]
    fn levels_parse_from_fixed_names_and_have_labels() {
        for l in DialLevel::ALL {
            assert_eq!(DialLevel::parse(l.name()), Some(l));
        }
        assert_eq!((DialLevel::Max.name(), DialLevel::Balanced.label()), ("max", "Balanced"));
        assert_eq!(DialLevel::parse("Max"), None);
    }

    #[test]
    fn q82_each_level_maps_to_its_plan_and_watts_and_back() {
        assert_eq!((wants_ultimate(DialLevel::Quiet), gpu_watts(DialLevel::Quiet, 215, 240)), (false, 172));
        assert_eq!((wants_ultimate(DialLevel::Balanced), gpu_watts(DialLevel::Balanced, 215, 240)), (false, 215));
        assert_eq!((wants_ultimate(DialLevel::Max), gpu_watts(DialLevel::Max, 215, 240)), (true, 215));
        assert_eq!((wants_ultimate(DialLevel::Surge), gpu_watts(DialLevel::Surge, 215, 240)), (true, 240));
        for l in DialLevel::ALL {
            assert_eq!(level_of(Some(wants_ultimate(l)), Some(gpu_watts(l, 215, 240)), 215, 240), Some(l));
        }
        assert_eq!(level_of(Some(false), None, 0, 0), Some(DialLevel::Balanced), "no GPU: the plan decides");
        assert_eq!(level_of(Some(true), Some(200), 215, 240), None, "a hand-set limit is no level");
        assert_eq!(level_of(None, Some(215), 215, 240), None, "High performance is no level");
        assert_eq!(level_of(Some(true), Some(215), 215, 215), Some(DialLevel::Max), "stock equals max");
    }

    #[test]
    fn ultimate_reuses_a_copy_on_the_pc_then_makes_ours_once() {
        let run = |fails: &[&str], existing: Option<&str>| {
            let mut calls = vec![];
            let r = set_plan(true, existing, &mut |a: &[&str]| {
                let line = a.join(" ");
                calls.push(line.clone());
                if fails.contains(&line.as_str()) { Err(line) } else { Ok(()) }
            });
            (r, calls)
        };
        let hidden = format!("/setactive {ULTIMATE}");
        assert_eq!(run(&[], None).0, Ok(ULTIMATE.into()));
        assert_eq!(run(&[&hidden], Some("3b8db7e0-d493-4c76-9884-4f965f550055")).0.as_deref(), Ok("3b8db7e0-d493-4c76-9884-4f965f550055"));
        let no_copy = format!("/setactive {ULTIMATE_COPY}");
        let (r, calls) = run(&[&hidden, &no_copy], None);
        assert_eq!(calls[2], format!("/duplicatescheme {ULTIMATE} {ULTIMATE_COPY}"));
        assert!(r.is_err(), "the copy still cannot be activated");
        let mut balanced = vec![];
        let r = set_plan(false, None, &mut |a: &[&str]| {
            balanced.push(a.join(" "));
            Ok(())
        });
        assert_eq!(r, Ok(BALANCED.into()));
        assert_eq!(balanced, [format!("/setactive {BALANCED}")]);
    }
}
