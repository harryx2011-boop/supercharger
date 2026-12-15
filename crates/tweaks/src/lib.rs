//! Supercharger's tweaks library (plan 2026-11-07-lively, contract "Tweaks").
//!
//! The catalog is compiled in (`catalog/*.json`, `include_str!`). Every action is a typed kind
//! (registry value, service start type, power setting, power plan, scheduled task) with its
//! target fixed in the catalog, so the elevated CLI only ever takes tweak ids from its caller,
//! never a key, path, command or value (threat model R9/R14). Detection runs unelevated in the
//! app; apply and revert run in the elevated `supercharge-cli apply-tweaks`, which records the
//! exact old value of every action in the undo log first.
//!
//! Most tweak definitions are ported from Chris Titus Tech's WinUtil (MIT, see
//! `catalog/WINUTIL-LICENSE`); each tweak carries its own source link and credit.

pub mod adapter;
pub mod catalog;
pub mod conditions;
pub mod engine;
pub mod key_rules;
pub mod machine;
pub mod od_keys;
pub mod od_merge;
pub mod od_sync;
pub mod reg;
mod resolve;
pub mod restore;
mod secure;
pub mod service_rules;
pub mod settings;
pub mod steps;
/// `%ProgramData%` from the shell's known-folder table, shared by the CLI and the app.
pub use secure::program_data;
pub mod sys;
pub mod system;
pub mod task_list;
pub mod undo;
pub mod val;

#[cfg(test)]
mod program_data_tests {
    #[test]
    fn one_shared_program_data_from_the_known_folder_table() {
        let p = crate::program_data().unwrap();
        assert!(p.is_dir(), "{}", p.display());
        assert_eq!(Some(p.as_os_str()), std::env::var_os("ProgramData").as_deref(), "on a normal PC the table and the variable agree");
    }
}
