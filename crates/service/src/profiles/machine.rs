//! The auto profile state machine (plan 2026-11-09-v0.3, goal 12), pure over process-name lists.

use supercharge_core::games::GAMES;
use supercharge_core::memory::running_game;
use supercharge_core::profiles::{ActiveProfile, Profile};

/// An exited app's profile stays this long, so a launcher hand-off or a restart does not flap.
pub const EXIT_GRACE_S: u64 = 10;

#[derive(Debug, PartialEq)]
pub enum Step {
    Stay,
    /// `active` is now a profile; `from` is the one it replaced (None: none was active).
    Enter { from: Option<ActiveProfile> },
    /// Back to the settings before the first switch.
    Leave { from: ActiveProfile },
}

#[derive(Debug, Default)]
pub struct Machine {
    pub active: Option<ActiveProfile>,
    gone_since: Option<u64>,
    /// Undone profile id: it and every profile below it wait until it stops matching.
    held: Option<String>,
}

/// The game's name or the trigger's exe name without `.exe`, when `p` matches a running process.
pub fn matched(p: &Profile, names: &[&str]) -> Option<String> {
    if let Some(game) = running_game(names, GAMES).filter(|_| p.games) {
        return Some(game.into());
    }
    let t = p.triggers.iter().find(|t| names.iter().any(|n| n.eq_ignore_ascii_case(t)))?;
    Some(t[..t.len().saturating_sub(4)].into())
}

impl Machine {
    /// Picks up a profile still in force from before a restart.
    pub fn resume(active: Option<ActiveProfile>) -> Self {
        Self { active, ..Self::default() }
    }

    /// One poll. Profiles earlier in the list win; the active one leaves `EXIT_GRACE_S` after its
    /// app is gone, to the next match or back to the settings before the first switch.
    pub fn tick(&mut self, enabled: bool, profiles: &[Profile], names: &[&str], now: u64) -> Step {
        if !enabled {
            self.held = None;
            self.gone_since = None;
            return self.active.take().map_or(Step::Stay, |from| Step::Leave { from });
        }
        let found: Vec<(usize, String)> = profiles.iter().enumerate().filter_map(|(i, p)| Some((i, matched(p, names)?))).collect();
        if self.held.as_deref().is_some_and(|h| !found.iter().any(|(i, _)| profiles[*i].id == h)) {
            self.held = None;
        }
        let ceiling = self.held.as_deref().and_then(|h| profiles.iter().position(|p| p.id == h)).unwrap_or(usize::MAX);
        let eligible: Vec<(usize, String)> = found.into_iter().filter(|(i, _)| *i < ceiling).collect();
        let best = eligible.first().cloned();
        let Some(active) = &self.active else {
            return best.map_or(Step::Stay, |(i, app)| self.enter(&profiles[i], app, now));
        };
        if eligible.iter().any(|(i, _)| profiles[*i].id == active.id) {
            self.gone_since = None;
            return match best {
                Some((i, app)) if profiles[i].id != active.id => self.enter(&profiles[i], app, now),
                _ => Step::Stay,
            };
        }
        let since = *self.gone_since.get_or_insert(now);
        if now.saturating_sub(since) < EXIT_GRACE_S {
            return Step::Stay;
        }
        self.gone_since = None;
        match best {
            Some((i, app)) => self.enter(&profiles[i], app, now),
            None => self.active.take().map_or(Step::Stay, |from| Step::Leave { from }),
        }
    }

    fn enter(&mut self, p: &Profile, app: String, now: u64) -> Step {
        let from = self.active.take();
        self.gone_since = None;
        self.active = Some(ActiveProfile { id: p.id.clone(), app, since_t: now, previous: from.as_ref().and_then(|a| a.previous) });
        Step::Enter { from }
    }

    /// Leaves the active profile and holds it until its app exits.
    pub fn undo(&mut self) -> Option<ActiveProfile> {
        let a = self.active.take()?;
        self.held = Some(a.id.clone());
        self.gone_since = None;
        Some(a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::defaults;

    const FORTNITE: &str = "FortniteClient-Win64-Shipping.exe";

    fn active(m: &Machine) -> Option<(&str, &str)> {
        m.active.as_ref().map(|a| (a.id.as_str(), a.app.as_str()))
    }

    #[test]
    fn p1_a_game_start_switches_to_gaming_within_one_poll_and_exit_switches_back_after_10_s() {
        let (p, mut m) = (defaults(), Machine::default());
        assert_eq!(m.tick(true, &p, &["explorer.exe"], 0), Step::Stay);
        assert_eq!(m.tick(true, &p, &["explorer.exe", FORTNITE], 2), Step::Enter { from: None });
        assert_eq!(active(&m), Some(("gaming", "Fortnite")));
        assert_eq!(m.active.as_ref().unwrap().since_t, 2);
        assert_eq!(m.tick(true, &p, &[FORTNITE], 4), Step::Stay);
        assert_eq!(m.tick(true, &p, &["explorer.exe"], 6), Step::Stay, "exit seen");
        assert_eq!(m.tick(true, &p, &["explorer.exe"], 14), Step::Stay, "8 s later");
        let Step::Leave { from } = m.tick(true, &p, &["explorer.exe"], 16) else { panic!("no switch back") };
        assert_eq!((from.id.as_str(), m.active.is_none()), ("gaming", true));
    }

    #[test]
    fn p1_a_game_that_restarts_inside_the_grace_keeps_its_profile() {
        let (p, mut m) = (defaults(), Machine::default());
        m.tick(true, &p, &[FORTNITE], 0);
        assert_eq!(m.tick(true, &p, &[], 2), Step::Stay);
        assert_eq!(m.tick(true, &p, &["RobloxPlayerBeta.exe"], 8), Step::Stay);
        assert_eq!(m.tick(true, &p, &[], 20), Step::Stay, "the grace starts again from this exit");
        assert!(matches!(m.tick(true, &p, &[], 30), Step::Leave { .. }));
    }

    #[test]
    fn p2_python_ollama_comfyui_lm_studio_claude_code_and_codex_start_the_ai_profile() {
        for exe in ["python.exe", "pythonw.exe", "ollama.exe", "ollama app.exe", "LM Studio.exe", "ComfyUI.exe", "claude.exe", "codex.exe", "CLAUDE.EXE"] {
            let (p, mut m) = (defaults(), Machine::default());
            assert_eq!(m.tick(true, &p, &["explorer.exe", exe], 0), Step::Enter { from: None }, "{exe}");
            assert_eq!(m.active.as_ref().unwrap().id, "ai", "{exe}");
        }
        let (p, mut m) = (defaults(), Machine::default());
        assert_eq!(m.tick(true, &p, &["node.exe"], 0), Step::Stay, "Gemini CLI runs as node.exe, like every Node app");
    }

    #[test]
    fn p2_a_game_outranks_an_ai_tool_and_hands_back_to_it() {
        let (p, mut m) = (defaults(), Machine::default());
        m.tick(true, &p, &["claude.exe"], 0);
        m.active.as_mut().unwrap().previous = Some(supercharge_core::profiles::DialLevel::Balanced);
        let Step::Enter { from: Some(from) } = m.tick(true, &p, &["claude.exe", FORTNITE], 2) else { panic!("game ignored") };
        assert_eq!(from.id, "ai");
        assert_eq!(m.active.as_ref().unwrap().previous, Some(supercharge_core::profiles::DialLevel::Balanced), "kept from the first switch");
        assert_eq!(m.tick(true, &p, &["claude.exe"], 4), Step::Stay);
        assert!(matches!(m.tick(true, &p, &["claude.exe"], 14), Step::Enter { from: Some(_) }));
        assert_eq!(active(&m), Some(("ai", "claude")));
    }

    #[test]
    fn p4_undo_holds_until_that_app_exits() {
        let (p, mut m) = (defaults(), Machine::default());
        m.tick(true, &p, &["claude.exe", FORTNITE], 0);
        assert_eq!(m.undo().map(|a| a.id), Some("gaming".into()));
        assert_eq!(m.undo(), None, "nothing left to undo");
        for t in [2, 4, 30] {
            assert_eq!(m.tick(true, &p, &["claude.exe", FORTNITE], t), Step::Stay, "held, AI below it waits too");
        }
        assert_eq!(m.tick(true, &p, &["claude.exe"], 32), Step::Enter { from: None }, "the game exited: AI may switch");
        assert_eq!(active(&m), Some(("ai", "claude")));
        m.undo();
        assert_eq!(m.tick(true, &p, &["claude.exe", FORTNITE], 34), Step::Enter { from: None }, "a profile above the held one still switches");
    }

    #[test]
    fn turning_profiles_off_switches_back_at_once() {
        let (p, mut m) = (defaults(), Machine::default());
        m.tick(true, &p, &[FORTNITE], 0);
        assert!(matches!(m.tick(false, &p, &[FORTNITE], 2), Step::Leave { .. }));
        assert_eq!(m.tick(false, &p, &[FORTNITE], 4), Step::Stay);
    }
}
