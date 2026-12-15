//! Elevated tool subcommands the app starts through UAC (plan 2026-11-07-lively). One registry:
//! a new tool is a module plus one line in `TOOLS`. Each takes typed flags only; ids come from
//! compiled catalogs (threat model R9/R14 spirit), and each writes its JSON result to `--out`.

pub mod gpu_tools;
pub mod level;
pub mod levels;
pub mod procs;
pub mod profiles;
pub mod services;
pub mod settings;
pub mod storage;
pub mod tasks;
pub mod tweaks;

/// Gets the arguments after the subcommand and returns the exit code.
pub type Tool = fn(&[String]) -> i32;

/// `(subcommand, run)`.
pub const TOOLS: &[(&str, Tool)] = &[
    ("apply-tweaks", tweaks::run),
    ("apply-level", level::run),
    ("autotune", gpu_tools::autotune),
    ("proc", procs::run),
    ("startup-toggle", procs::startup_toggle),
    ("clean-junk", storage::clean_junk),
    ("compactos", storage::compactos),
    // Plan 2026-11-09-v0.3: one line per tool; the owning agent fills its module.
    ("levels-set", levels::levels_set),
    ("approve", levels::approve),
    ("profile-set", profiles::run),
    ("service-set", services::set),
    ("service-undo", services::undo),
    ("setting-set", settings::set),
    ("task-set", tasks::run),
];

/// Runs a registered tool, or `None` when `args[0]` is not one.
pub fn dispatch(args: &[String]) -> Option<i32> {
    let name = args.first()?;
    TOOLS.iter().find(|(n, _)| n == name).map(|(_, run)| run(&args[1..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_subcommands_fall_through_and_names_are_unique() {
        assert_eq!(dispatch(&["ping".into()]), None);
        assert_eq!(dispatch(&[]), None);
        let mut names: Vec<_> = TOOLS.iter().map(|(n, _)| *n).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), TOOLS.len());
    }
}
