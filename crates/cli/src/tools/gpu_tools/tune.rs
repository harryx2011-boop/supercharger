//! The auto-tune loop (plan Q49), apart from the hardware so a fake card can test it: raise the
//! core offset one step at a time, stress each step, stop at the first unstable one, and keep the
//! last stable offset. On any error or interruption the offset goes back to where it started.

/// What the loop needs from a card.
pub trait Gpu {
    /// The core offset now, read back.
    fn core_offset(&mut self) -> Result<i32, String>;
    /// Writes a core offset and returns what the card reads back.
    fn set_core(&mut self, mhz: i32) -> Result<i32, String>;
    /// Stresses the card: `Ok(true)` stable, `Ok(false)` unstable, `Err` could not run or was stopped.
    fn stress(&mut self, seconds: u32) -> Result<bool, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub step: u32,
    pub offset_mhz: i32,
    pub stable: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    pub ok: bool,
    pub start_mhz: i32,
    /// The offset the card is left at.
    pub best_mhz: i32,
    pub message: String,
}

/// `step_mhz` must be positive (the CLI checks its flags before calling).
pub fn run(gpu: &mut impl Gpu, step_mhz: i32, max_mhz: i32, seconds: u32, mut progress: impl FnMut(&Step)) -> Outcome {
    let start = match gpu.core_offset() {
        Ok(v) => v,
        Err(e) => return Outcome { ok: false, start_mhz: 0, best_mhz: 0, message: format!("cannot read the core offset, nothing changed: {e}") },
    };
    let mut best = start;
    let climbed = (|| {
        for step in 1u32.. {
            let offset = start.saturating_add(step_mhz.saturating_mul(step as i32));
            if offset > max_mhz {
                return Ok(format!("reached the +{max_mhz} MHz limit you set"));
            }
            if gpu.set_core(offset)? != offset {
                return Ok(format!("the card does not go past +{best} MHz"));
            }
            let stable = gpu.stress(seconds)?;
            progress(&Step { step, offset_mhz: offset, stable });
            if !stable {
                return Ok(format!("+{offset} MHz was unstable"));
            }
            best = offset;
        }
        unreachable!("the offset passes max_mhz before u32 steps run out")
    })();
    let kept = climbed.and_then(|why| match gpu.set_core(best)? {
        v if v == best => Ok(why),
        v => Err(format!("set +{best} MHz but the card reads +{v} MHz")),
    });
    match kept {
        Ok(why) => Outcome { ok: true, start_mhz: start, best_mhz: best, message: format!("{why}; kept +{best} MHz") },
        Err(e) => {
            let back = match gpu.set_core(start) {
                Ok(v) if v == start => format!("put the offset back to +{start} MHz"),
                Ok(v) => format!("tried to put back +{start} MHz but the card reads +{v} MHz"),
                Err(r) => format!("could not put back +{start} MHz: {r}"),
            };
            Outcome { ok: false, start_mhz: start, best_mhz: start, message: format!("{e}; {back}") }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A card that is stable up to `stable_to` MHz and clamps writes to `ceiling`.
    struct Fake {
        offset: i32,
        stable_to: i32,
        ceiling: i32,
        /// Which write (0-based) the driver refuses.
        fail_write: Option<usize>,
        fail_stress_at: Option<i32>,
        writes: Vec<i32>,
    }

    fn fake(offset: i32, stable_to: i32) -> Fake {
        Fake { offset, stable_to, ceiling: 1000, fail_write: None, fail_stress_at: None, writes: vec![] }
    }

    impl Gpu for Fake {
        fn core_offset(&mut self) -> Result<i32, String> {
            Ok(self.offset)
        }
        fn set_core(&mut self, mhz: i32) -> Result<i32, String> {
            self.writes.push(mhz);
            if self.fail_write == Some(self.writes.len() - 1) {
                return Err(format!("the driver refused {mhz}"));
            }
            self.offset = mhz.min(self.ceiling);
            Ok(self.offset)
        }
        fn stress(&mut self, _seconds: u32) -> Result<bool, String> {
            if self.fail_stress_at == Some(self.offset) {
                return Err("stopped".into());
            }
            Ok(self.offset <= self.stable_to)
        }
    }

    fn tune(g: &mut Fake, step: i32, max: i32) -> (Outcome, Vec<Step>) {
        let mut steps = vec![];
        let o = run(g, step, max, 60, |s| steps.push(s.clone()));
        (o, steps)
    }

    #[test]
    fn stops_at_the_first_unstable_step_and_keeps_the_last_stable_one() {
        let mut g = fake(0, 50);
        let (o, steps) = tune(&mut g, 15, 300);
        assert_eq!(steps.iter().map(|s| (s.offset_mhz, s.stable)).collect::<Vec<_>>(), [(15, true), (30, true), (45, true), (60, false)]);
        assert_eq!(steps[3].step, 4);
        assert!(o.ok && o.start_mhz == 0 && o.best_mhz == 45, "{o:?}");
        assert_eq!(g.offset, 45);
    }

    #[test]
    fn never_passes_the_max_and_starts_from_the_current_offset() {
        let mut g = fake(100, 9999);
        let (o, steps) = tune(&mut g, 50, 300);
        assert_eq!(steps.iter().map(|s| s.offset_mhz).collect::<Vec<_>>(), [150, 200, 250, 300]);
        assert!(o.ok && o.best_mhz == 300 && g.offset == 300);
    }

    #[test]
    fn unstable_at_the_first_step_goes_back_to_the_start() {
        let mut g = fake(20, 20);
        let (o, _) = tune(&mut g, 15, 300);
        assert!(o.ok && o.best_mhz == 20 && g.offset == 20, "{o:?}");
    }

    #[test]
    fn a_card_that_clamps_ends_the_climb_at_its_ceiling() {
        let mut g = Fake { ceiling: 40, ..fake(0, 9999) };
        let (o, steps) = tune(&mut g, 15, 300);
        assert_eq!(steps.iter().map(|s| s.offset_mhz).collect::<Vec<_>>(), [15, 30]);
        assert!(o.ok && o.best_mhz == 30 && g.offset == 30, "{o:?}");
    }

    #[test]
    fn a_stopped_stress_puts_the_starting_offset_back() {
        let mut g = Fake { fail_stress_at: Some(45), ..fake(0, 9999) };
        let (o, _) = tune(&mut g, 15, 300);
        assert!(!o.ok && o.best_mhz == 0 && g.offset == 0 && o.message.contains("stopped"), "{o:?}");
        assert_eq!(g.writes.last(), Some(&0));
    }

    #[test]
    fn a_refused_write_puts_the_starting_offset_back() {
        let mut g = Fake { fail_write: Some(1), ..fake(0, 9999) };
        let (o, _) = tune(&mut g, 15, 300);
        assert!(!o.ok && o.best_mhz == 0 && g.offset == 0 && o.message.contains("refused 30"), "{o:?}");
    }

    #[test]
    fn a_refused_final_write_also_puts_the_start_back() {
        // Writes: 15 (stable), 30 (unstable), 15 (final, refused), 0 (restore).
        let mut g = Fake { fail_write: Some(2), ..fake(0, 20) };
        let (o, _) = tune(&mut g, 15, 300);
        assert_eq!(g.writes, [15, 30, 15, 0]);
        assert!(!o.ok && g.offset == 0 && o.best_mhz == 0, "{o:?}");
    }
}
