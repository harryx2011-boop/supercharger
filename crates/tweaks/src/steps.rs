//! Display steps for the library card and the registry side panel (v0.5 B5): each catalog action
//! as "where, what, from, to" in words a person reads. The first step is the card's change line
//! (`MenuShowDelay 400 → 200`). Pure: reads the catalog only, never the PC.

use serde::Serialize;
use serde_json::Value;

use crate::catalog::{Action, StartType, Tweak};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepView {
    /// `registry`, `service`, `power`, `plan` or `task`.
    pub kind: &'static str,
    /// Where the change lands: a registry key, "Services", a power subgroup, a task folder.
    pub target: String,
    /// The value, service, setting or task name.
    pub name: String,
    /// The value with the tweak off (Windows' default or the undo value).
    pub from: String,
    /// The value the tweak writes.
    pub to: String,
}

/// Power subgroups and settings by GUID (Microsoft's names, powercfg aliases in brackets).
const POWER_NAMES: &[(&str, &str)] = &[
    ("0012ee47-9041-4b5d-9b77-535fba8b1442", "Hard disk"),
    ("6738e2c4-e8a5-4a42-b16a-e040e769756e", "Turn off hard disk after"),
    ("d639518a-e56d-4345-8af2-b9f32fb26109", "Primary NVMe idle timeout"),
    ("d3d55efd-c1ff-424e-9dc3-441be7833010", "Secondary NVMe idle timeout"),
    ("fc7372b6-ab2d-43ee-8797-15e9841f2cca", "NVMe NOPPME"),
    ("0853a681-27c8-4100-a2fd-82013e970683", "Hub selective suspend timeout"),
    ("d4e98f31-5ffe-4ce1-be31-1b38b384c009", "USB 3 link power management"),
    ("2e601130-5351-4d9d-8e04-252966bad054", "Idle resiliency"),
    ("d502f7ee-1dc7-4efd-a55d-f04b6f5c0545", "Deep sleep"),
    ("48672f38-7a9a-4bb2-8bf8-3d85be19de4e", "Interrupt steering"),
    ("2bfc24f9-5ea2-4801-8213-3dbae01aa39d", "Interrupt steering mode"),
    ("06cadf0e-64ed-448a-8927-ce7bf90eb35d", "Performance increase threshold"),
    ("3b04d4fd-1cc7-4f23-ab1c-d1337819c4bb", "Allow throttle states"),
    ("40fbefc7-2e9d-4d25-a185-0cfd8574bac6", "Performance decrease policy"),
    ("465e1f50-b610-473a-ab58-00d1077dc418", "Performance increase policy"),
    ("4b92d758-5a24-4851-a470-815d78aee119", "Idle demote threshold"),
    ("19cbb8fa-5279-450e-9fac-8a3d5fedd0c1", "Wireless adapter"),
    ("12bbebe6-58d6-4636-95bb-3217ef867c1a", "Power saving mode"),
    ("238c9fa8-0aad-41ed-83f4-97be242c8f20", "Sleep"),
    ("29f6c1db-86da-48c5-9fdb-f2b67b1f44da", "Sleep after"),
    ("94ac6d29-73ce-41a6-809f-6363ba21b47e", "Allow hybrid sleep"),
    ("bd3b718a-0680-4d9d-8ab2-e1d2b4ac806d", "Allow wake timers"),
    ("2a737441-1930-4402-8d77-b2bebba308a3", "USB"),
    ("48e6b7a6-50f5-4782-a5d4-53bb8f07e226", "USB selective suspend"),
    ("501a4d13-42af-4429-9fd1-a8218c268e20", "PCI Express"),
    ("ee12f906-d277-404b-b6da-e5fa1a576df5", "Link State Power Management"),
    ("54533251-82be-4824-96c1-47b60b740d00", "Processor power management"),
    ("0cc5b647-c1df-4637-891a-dec35c318583", "Core parking minimum cores"),
    ("36687f9e-e3a5-4dbf-b1dc-15eb381c6863", "Energy performance preference"),
    ("5d76a2ca-e8c0-402f-a133-2158492d58ad", "Processor idle disable"),
    ("893dee8e-2bef-41e0-89c6-b55d0929964c", "Minimum processor state"),
    ("be337238-0d82-4146-a960-4f3749d470c7", "Processor boost mode"),
];

const PLAN_NAMES: &[(&str, &str)] = &[
    ("381b4222-f694-41f0-9685-ff5bb260df2e", "Balanced"),
    ("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c", "High performance"),
    ("a1841308-3541-4fab-bc81-f71556f20b4a", "Power saver"),
    ("e9a42b02-d5df-448d-aa00-03f14749eb61", "Ultimate Performance"),
];

fn named(table: &[(&str, &str)], guid: &str) -> String {
    let g = guid.trim_matches(|c| c == '{' || c == '}').to_ascii_lowercase();
    table.iter().find(|(k, _)| *k == g).map(|(_, v)| v.to_string()).unwrap_or(g)
}

fn reg_value(v: &Value) -> String {
    match v {
        Value::Null => "default".into(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn start(s: StartType) -> String {
    match s {
        StartType::Auto => "Automatic",
        StartType::Manual => "Manual",
        StartType::Disabled => "Disabled",
    }
    .into()
}

fn enabled(on: bool) -> String {
    if on { "Enabled" } else { "Disabled" }.into()
}

/// One action as a display step.
pub fn step(a: &Action) -> StepView {
    match a {
        Action::Reg { key, value, on, off, .. } => {
            StepView { kind: "registry", target: key.clone(), name: value.clone(), from: reg_value(off), to: reg_value(on) }
        }
        Action::Service { name, on, off } => {
            // A service tweak only lowers: with `off` equal to `on` (lean services) the change is from Automatic.
            let from = if off == on { StartType::Auto } else { *off };
            StepView { kind: "service", target: "Services".into(), name: name.clone(), from: start(from), to: start(*on) }
        }
        Action::Power { sub, setting, on, off } => StepView {
            kind: "power",
            target: named(POWER_NAMES, sub),
            name: named(POWER_NAMES, setting),
            from: off.to_string(),
            to: on.to_string(),
        },
        Action::Plan { on, off } => {
            StepView { kind: "plan", target: "Power plan".into(), name: "Active plan".into(), from: named(PLAN_NAMES, off), to: named(PLAN_NAMES, on) }
        }
        Action::Task { path, on } => {
            let (folder, leaf) = path.rsplit_once('\\').unwrap_or(("", path));
            StepView { kind: "task", target: format!("{folder}\\"), name: leaf.into(), from: enabled(!on), to: enabled(*on) }
        }
    }
}

/// Every action of a tweak, in catalog order.
pub fn steps(t: &Tweak) -> Vec<StepView> {
    t.actions.iter().map(step).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::RegType;
    use serde_json::json;

    #[test]
    fn steps_registry_value_reads_off_to_on() {
        let a = Action::Reg { key: r"HKCU\Control Panel\Desktop".into(), value: "MenuShowDelay".into(), ty: RegType::Sz, on: json!("200"), off: json!("400") };
        assert_eq!(step(&a), StepView { kind: "registry", target: r"HKCU\Control Panel\Desktop".into(), name: "MenuShowDelay".into(), from: "400".into(), to: "200".into() });
    }

    #[test]
    fn steps_deleted_value_reads_as_default_and_numbers_stay_plain() {
        let a = Action::Reg { key: "HKLM\\X".into(), value: "V".into(), ty: RegType::Dword, on: json!(0), off: Value::Null };
        let s = step(&a);
        assert_eq!((s.from.as_str(), s.to.as_str()), ("default", "0"));
    }

    #[test]
    fn steps_power_guids_get_names_and_unknown_guids_stay_visible() {
        let a = Action::Power { sub: "54533251-82BE-4824-96C1-47B60B740D00".into(), setting: "893dee8e-2bef-41e0-89c6-b55d0929964c".into(), on: 100, off: 5 };
        let s = step(&a);
        assert_eq!((s.target.as_str(), s.name.as_str(), s.from.as_str(), s.to.as_str()), ("Processor power management", "Minimum processor state", "5", "100"));
        let b = Action::Power { sub: "{00000000-0000-0000-0000-000000000001}".into(), setting: "x".into(), on: 1, off: 0 };
        assert_eq!(step(&b).target, "00000000-0000-0000-0000-000000000001");
    }

    #[test]
    fn steps_plan_service_and_task_read_in_words() {
        let p = step(&Action::Plan { on: "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c".into(), off: "381b4222-f694-41f0-9685-ff5bb260df2e".into() });
        assert_eq!((p.from.as_str(), p.to.as_str()), ("Balanced", "High performance"));
        let s = step(&Action::Service { name: "SysMain".into(), on: StartType::Manual, off: StartType::Auto });
        assert_eq!((s.name.as_str(), s.from.as_str(), s.to.as_str()), ("SysMain", "Automatic", "Manual"));
        let t = step(&Action::Task { path: r"\Microsoft\Windows\Application Experience\PcaPatchDbTask".into(), on: false });
        assert_eq!((t.target.as_str(), t.name.as_str(), t.from.as_str(), t.to.as_str()), (r"\Microsoft\Windows\Application Experience\", "PcaPatchDbTask", "Enabled", "Disabled"));
    }

    #[test]
    fn steps_a_service_that_is_only_lowered_reads_from_automatic_never_manual_to_manual() {
        let s = step(&Action::Service { name: "AJRouter".into(), on: StartType::Manual, off: StartType::Manual });
        assert_eq!((s.from.as_str(), s.to.as_str()), ("Automatic", "Manual"));
        let lean = crate::catalog::all().find(crate::service_rules::LEAN_ID).unwrap();
        let line = &steps(lean)[0];
        assert_ne!(line.from, line.to, "the card's change line must name a change: {line:?}");
    }

    #[test]
    fn steps_every_catalog_power_guid_has_a_name() {
        for t in &crate::catalog::all().tweaks {
            for s in steps(t).iter().filter(|s| s.kind == "power" || s.kind == "plan") {
                assert!(!s.target.contains('-') && !s.from.contains('-') && !s.name.contains('-'), "{}: {:?}", t.id, s);
            }
        }
    }
}
