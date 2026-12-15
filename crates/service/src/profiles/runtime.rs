//! The profile runtime: the state machine plus what each step does (level, log, alert).

use supercharge_core::alerts::{Alert, AlertAction, AlertKind};
use supercharge_core::profiles::{ActiveProfile, DialLevel, Profile, ProfilesState};

use super::files::{Files, InForce, Stored, Switch};
use super::machine::{Machine, Step};
use super::power::{Power, Snapshot};

fn toast(p: &Profile, a: &ActiveProfile, failed: Option<String>) -> Alert {
    let back = a.previous.map_or("your previous settings", |l| l.label());
    Alert {
        cause: format!("profile:{}", a.since_t),
        t: a.since_t,
        kind: AlertKind::Profile,
        title: format!("Switched to {} for {}", p.name, a.app),
        body: match failed {
            None => format!("Undo puts back {back}"),
            Some(e) => format!("Not everything switched ({e}). Undo puts back {back}"),
        },
        tab: "dashboard".into(),
        focus: None,
        critical: false,
        popup: false,
        action: Some(AlertAction::ProfileUndo),
    }
}

pub struct Runtime {
    enabled: bool,
    profiles: Vec<Profile>,
    machine: Machine,
    snapshot: Option<Snapshot>,
    files: Option<Files>,
    /// Entering a Surge profile asks for one Optimize, run by the caller after the lock (R13).
    optimize: bool,
}

impl Runtime {
    /// The stored profiles, or the defaults (on) when nothing is stored yet, and the profile still
    /// in force from before a restart.
    pub fn new(files: Option<Files>) -> Self {
        let stored = files.as_ref().and_then(Files::load).unwrap_or_else(|| Stored { enabled: true, profiles: super::defaults() });
        let in_force = files.as_ref().and_then(Files::load_in_force);
        let machine = Machine::resume(in_force.as_ref().map(|f| f.active.clone()));
        Self { enabled: stored.enabled, profiles: stored.profiles, machine, snapshot: in_force.map(|f| f.snapshot), files, optimize: false }
    }

    fn record(&self) {
        let now = self.machine.active.clone().zip(self.snapshot.clone()).map(|(active, snapshot)| InForce { active, snapshot });
        if let Some(Err(e)) = self.files.as_ref().map(|f| f.save_in_force(now.as_ref())) {
            eprintln!("profiles: {e}");
        }
    }

    pub fn state(&self) -> ProfilesState {
        ProfilesState { enabled: self.enabled, profiles: self.profiles.clone(), active: self.machine.active.clone() }
    }

    pub fn set(&mut self, enabled: bool, profiles: Vec<Profile>) -> Result<(), String> {
        for (i, p) in profiles.iter().enumerate() {
            if p.id.trim().is_empty() || p.name.trim().is_empty() {
                return Err(format!("profile {} needs an id and a name", i + 1));
            }
            if profiles[..i].iter().any(|q| q.id == p.id) {
                return Err(format!("two profiles have the id {}", p.id));
            }
        }
        let stored = Stored { enabled, profiles };
        if let Some(f) = &self.files {
            f.save(&stored)?;
        }
        (self.enabled, self.profiles) = (stored.enabled, stored.profiles);
        Ok(())
    }

    fn log(&self, s: Switch) {
        if let Some(Err(e)) = self.files.as_ref().map(|f| f.log(&s)) {
            eprintln!("profiles: {e}");
        }
    }

    fn put_back(&mut self, power: &mut dyn Power) {
        if let Some(Err(e)) = self.snapshot.take().map(|s| power.restore(&s)) {
            eprintln!("profiles: could not put the settings back: {e}");
        }
    }

    /// One poll: applies a switch and returns its toast; switching back is quiet.
    pub fn tick(&mut self, power: &mut dyn Power, names: &[&str], now: u64) -> Option<Alert> {
        match self.machine.tick(self.enabled, &self.profiles, names, now) {
            Step::Stay => None,
            Step::Leave { from } => {
                self.put_back(power);
                self.record();
                self.log(Switch { t: now, from: Some(from.id), to: None, app: from.app, undone: false });
                None
            }
            Step::Enter { from } => {
                if from.is_none() {
                    let (snapshot, level) = power.snapshot();
                    self.snapshot = Some(snapshot);
                    self.machine.active.as_mut()?.previous = level;
                }
                let a = self.machine.active.clone()?;
                let p = self.profiles.iter().find(|p| p.id == a.id)?.clone();
                let failed = power.apply(p.level).err();
                self.optimize = p.level == DialLevel::Surge;
                self.record();
                self.log(Switch { t: now, from: from.map(|f| f.id), to: Some(a.id.clone()), app: a.app.clone(), undone: false });
                Some(toast(&p, &a, failed))
            }
        }
    }

    /// `ProfileUndo`: back to the settings before the switch, held until that app exits.
    pub fn undo(&mut self, power: &mut dyn Power) {
        let Some(a) = self.machine.undo() else { return };
        self.put_back(power);
        self.record();
        if let Some(Err(e)) = self.files.as_ref().map(|f| f.mark_undone(a.since_t, &a.id)) {
            eprintln!("profiles: {e}");
        }
    }

    /// Service stop: the settings from before the switch come back and nothing stays in force;
    /// the next start switches again within one poll.
    pub fn stop(&mut self, power: &mut dyn Power, now: u64) {
        let Some(a) = self.machine.active.take() else { return };
        self.put_back(power);
        self.record();
        self.log(Switch { t: now, from: Some(a.id), to: None, app: a.app, undone: false });
    }

    /// True once after entering a Surge profile, unless that profile skips the Optimize run:
    /// this is the only automatic cleaner run there is, so the skip gates it here.
    pub fn take_optimize(&mut self) -> bool {
        std::mem::take(&mut self.optimize) && !self.cleaner_paused()
    }

    fn active_profile(&self) -> Option<&Profile> {
        let id = &self.machine.active.as_ref()?.id;
        self.profiles.iter().find(|p| p.id == *id)
    }

    pub fn cleaner_paused(&self) -> bool {
        self.active_profile().is_some_and(|p| p.pause_cleaner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::defaults;
    use crate::profiles::files::tests::{remove, temp};
    use crate::profiles::files::Switch;
    use supercharge_core::alerts::{AlertAction, AlertKind};
    use supercharge_core::profiles::{DialLevel, RecorderSensitivity, BALANCED};

    const FORTNITE: &str = "FortniteClient-Win64-Shipping.exe";

    #[derive(Default)]
    struct Fake {
        applied: Vec<DialLevel>,
        restored: Vec<Snapshot>,
    }

    fn before() -> Snapshot {
        Snapshot { plan: Some(BALANCED.into()), power_w: Some(215) }
    }

    impl Power for Fake {
        fn snapshot(&mut self) -> (Snapshot, Option<DialLevel>) {
            (before(), Some(DialLevel::Balanced))
        }
        fn apply(&mut self, level: DialLevel) -> Result<(), String> {
            self.applied.push(level);
            Ok(())
        }
        fn restore(&mut self, s: &Snapshot) -> Result<(), String> {
            self.restored.push(s.clone());
            Ok(())
        }
    }

    fn switch(t: u64, from: Option<&str>, to: Option<&str>, undone: bool) -> Switch {
        Switch { t, from: from.map(Into::into), to: to.map(Into::into), app: "Fortnite".into(), undone }
    }

    #[test]
    fn p1_a_switch_applies_the_level_posts_an_undo_toast_and_exit_puts_the_settings_back() {
        let files = temp("runtime-p1");
        let (mut rt, mut fake) = (Runtime::new(Some(files)), Fake::default());
        let a = rt.tick(&mut fake, &[FORTNITE], 100).expect("an alert");
        assert_eq!((a.title.as_str(), a.body.as_str()), ("Switched to Gaming for Fortnite", "Undo puts back Balanced"));
        assert_eq!((a.cause.as_str(), a.t, a.kind, a.tab.as_str()), ("profile:100", 100, AlertKind::Profile, "dashboard"));
        assert_eq!((a.popup, a.critical, a.action), (false, false, Some(AlertAction::ProfileUndo)));
        assert_eq!(fake.applied, [DialLevel::Max]);
        assert_eq!((rt.state().recorder(), rt.cleaner_paused()), (RecorderSensitivity::Sensitive, true));
        assert_eq!(rt.state().active.unwrap().previous, Some(DialLevel::Balanced));
        assert_eq!(rt.tick(&mut fake, &[], 102), None);
        assert_eq!(rt.tick(&mut fake, &[], 112), None, "switching back is quiet");
        assert_eq!(fake.restored, [before()]);
        assert_eq!((rt.state().recorder(), rt.cleaner_paused(), rt.state().active), (RecorderSensitivity::Normal, false, None));
        let files = rt.files.take().unwrap();
        assert_eq!(files.switches(), [switch(100, None, Some("gaming"), false), switch(112, Some("gaming"), None, false)]);
        remove(files);
    }

    #[test]
    fn p4_profile_undo_restores_the_previous_level_and_holds_until_the_app_exits() {
        let files = temp("runtime-p4");
        let (mut rt, mut fake) = (Runtime::new(Some(files)), Fake::default());
        rt.tick(&mut fake, &[FORTNITE], 100);
        rt.undo(&mut fake);
        assert_eq!((fake.restored.clone(), rt.state().active), (vec![before()], None));
        assert_eq!(rt.tick(&mut fake, &[FORTNITE], 102), None, "held while the game runs");
        rt.undo(&mut fake);
        assert_eq!((fake.applied.len(), fake.restored.len()), (1, 1), "nothing more happened");
        rt.tick(&mut fake, &[], 104);
        assert!(rt.tick(&mut fake, &[FORTNITE], 106).is_some(), "the next start switches again");
        let files = rt.files.take().unwrap();
        assert_eq!(files.switches()[0], switch(100, None, Some("gaming"), true));
        remove(files);
    }

    #[test]
    fn p1_a_service_restart_or_reboot_mid_profile_still_puts_the_settings_back() {
        let files = temp("runtime-restart");
        let (mut rt, mut fake) = (Runtime::new(Some(files)), Fake::default());
        rt.tick(&mut fake, &["claude.exe"], 100);
        let mut after = Runtime::new(rt.files.take());
        assert_eq!(after.state().active.map(|a| a.id), Some("ai".into()), "the active profile survives");
        assert_eq!(after.tick(&mut fake, &[], 200), None);
        after.tick(&mut fake, &[], 210);
        assert_eq!(fake.restored, [before()], "the settings from before the first switch come back");
        let mut again = Runtime::new(after.files.take());
        assert_eq!(again.state().active, None, "nothing left to put back");
        remove(again.files.take().unwrap());
    }

    #[test]
    fn p1_a_service_stop_puts_the_settings_back_and_the_next_start_switches_again() {
        let files = temp("runtime-stop");
        let (mut rt, mut fake) = (Runtime::new(Some(files)), Fake::default());
        rt.stop(&mut fake, 50);
        assert!(fake.restored.is_empty(), "nothing in force, nothing to put back");
        rt.tick(&mut fake, &[FORTNITE], 100);
        rt.stop(&mut fake, 101);
        assert_eq!((fake.restored.clone(), rt.state().active), (vec![before()], None));
        let mut next = Runtime::new(rt.files.take());
        assert_eq!(next.state().active, None, "nothing is left in force for the next start");
        assert!(next.tick(&mut fake, &[FORTNITE], 200).is_some(), "the next start switches again within one poll");
        assert_eq!(fake.applied, [DialLevel::Max, DialLevel::Max]);
        let files = next.files.take().unwrap();
        assert_eq!(files.switches()[1], switch(101, Some("gaming"), None, false), "the Safety page sees the profile end");
        remove(files);
    }

    #[test]
    fn r13_a_surge_profile_asks_for_one_cooled_optimize_after_the_lock() {
        let files = temp("runtime-surge");
        let mut rt = Runtime::new(Some(files));
        let mut mine = defaults();
        mine[0].level = DialLevel::Surge;
        mine[0].pause_cleaner = false;
        rt.set(true, mine).unwrap();
        let mut fake = Fake::default();
        assert!(!rt.take_optimize());
        rt.tick(&mut fake, &[FORTNITE], 100);
        assert_eq!(fake.applied, [DialLevel::Surge]);
        assert!(rt.take_optimize(), "entering Surge asks for Optimize");
        assert!(!rt.take_optimize(), "once");
        rt.tick(&mut fake, &[FORTNITE], 102);
        assert!(!rt.take_optimize(), "staying in Surge does not ask again");
        remove(rt.files.take().unwrap());
    }

    #[test]
    fn quality_6_a_profile_that_pauses_the_cleaner_gets_no_automatic_optimize() {
        let files = temp("runtime-paused");
        let mut rt = Runtime::new(Some(files));
        let mut mine = defaults();
        mine[0].level = DialLevel::Surge;
        assert!(mine[0].pause_cleaner, "the Gaming default pauses the cleaner");
        rt.set(true, mine).unwrap();
        rt.tick(&mut Fake::default(), &[FORTNITE], 100);
        assert!(rt.cleaner_paused());
        assert!(!rt.take_optimize(), "Surge asks for Optimize, the pause wins");
        remove(rt.files.take().unwrap());
    }

    #[test]
    fn profiles_are_saved_and_bad_lists_refused() {
        let files = temp("runtime-set");
        let mut rt = Runtime::new(Some(files));
        let mut mine = defaults();
        mine[1].triggers.push("koboldcpp.exe".into());
        rt.set(false, mine.clone()).unwrap();
        assert_eq!((rt.state().enabled, rt.state().profiles), (false, mine.clone()));
        let reloaded = Runtime::new(rt.files.take());
        assert_eq!((reloaded.state().enabled, reloaded.state().profiles), (false, mine.clone()));
        let mut rt = reloaded;
        let mut twice = mine.clone();
        twice[1].id = "gaming".into();
        assert!(rt.set(true, twice).unwrap_err().contains("gaming"));
        let mut blank = mine;
        blank[0].name = " ".into();
        assert!(rt.set(true, blank).is_err());
        assert!(!rt.state().enabled, "a refused list changes nothing");
        remove(rt.files.take().unwrap());
    }
}
