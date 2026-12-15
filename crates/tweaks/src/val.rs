//! Typed values an action reads and writes, and their JSON form in the catalog and undo log.
//! Every value coming back from the undo log is parsed against its action's own kind and type.

use serde_json::{json, Value};
use windows_sys::core::GUID;

use crate::catalog::{Action, RegType, StartType};
use crate::reg::Data;

/// The power plan (lowercase GUID) a power value was read from; `None` means the active plan.
/// Two values compare equal whatever plan they name, so detection looks at the numbers only.
#[derive(Debug, Clone, Default)]
pub struct Scheme(pub Option<String>);

impl PartialEq for Scheme {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Scheme {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Val {
    Reg(Data),
    Start(StartType),
    Power { ac: u32, dc: u32, scheme: Scheme },
    /// Lowercase GUID of a power plan.
    Plan(String),
    Task(bool),
}

/// `null` = absent; a number for dword/qword (range-checked); a string for sz.
pub fn reg_from_json(ty: RegType, v: &Value) -> Result<Data, String> {
    let bad = || format!("{v} is not a valid {ty:?} value");
    match (ty, v) {
        (_, Value::Null) => Ok(Data::Absent),
        (RegType::Dword, Value::Number(n)) => n.as_u64().and_then(|n| u32::try_from(n).ok()).map(Data::Dword).ok_or_else(bad),
        (RegType::Qword, Value::Number(n)) => n.as_u64().map(Data::Qword).ok_or_else(bad),
        (RegType::Sz, Value::String(s)) if !s.contains('\0') => Ok(Data::Sz(s.clone())),
        _ => Err(bad()),
    }
}

impl Val {
    pub fn to_json(&self) -> Value {
        match self {
            Val::Reg(Data::Absent) => Value::Null,
            Val::Reg(Data::Dword(n)) => json!(n),
            Val::Reg(Data::Qword(n)) => json!(n),
            Val::Reg(Data::Sz(s)) => json!(s),
            Val::Reg(Data::Other(t)) => json!({ "unsupportedType": t }),
            Val::Start(s) => serde_json::to_value(s).unwrap_or(Value::Null),
            Val::Power { ac, dc, scheme: Scheme(None) } => json!([ac, dc]),
            Val::Power { ac, dc, scheme: Scheme(Some(s)) } => json!([ac, dc, s]),
            Val::Plan(g) => json!(g),
            Val::Task(b) => json!(b),
        }
    }

    /// A power target with no plan of its own goes to the plan its old value was read from, so
    /// a plan switch earlier in the same batch cannot send it to another plan.
    pub fn in_plan_of(&self, old: &Val) -> Val {
        match (self, old) {
            (Val::Power { ac, dc, scheme: Scheme(None) }, Val::Power { scheme, .. }) => Val::Power { ac: *ac, dc: *dc, scheme: scheme.clone() },
            _ => self.clone(),
        }
    }
}

/// An undo-log value for `action`: must be exactly the kind and type that action writes.
pub fn from_json(action: &Action, v: &Value) -> Result<Val, String> {
    let bad = || format!("{v} does not fit {}", action.key());
    match action {
        Action::Reg { ty, .. } => reg_from_json(*ty, v).map(Val::Reg),
        Action::Service { .. } => serde_json::from_value(v.clone()).map(Val::Start).map_err(|_| bad()),
        Action::Power { .. } => {
            let parts: Vec<Value> = serde_json::from_value(v.clone()).map_err(|_| bad())?;
            let num = |i: usize| parts.get(i).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).ok_or_else(bad);
            let scheme = match parts.len() {
                2 => None,
                3 => Some(parts[2].as_str().and_then(norm_guid).ok_or_else(bad)?),
                _ => return Err(bad()),
            };
            Ok(Val::Power { ac: num(0)?, dc: num(1)?, scheme: Scheme(scheme) })
        }
        Action::Plan { .. } => v.as_str().and_then(norm_guid).map(Val::Plan).ok_or_else(bad),
        Action::Task { .. } => v.as_bool().map(Val::Task).ok_or_else(bad),
    }
}

/// `8-4-4-4-12` hex, lowercased; anything else is `None`.
pub fn norm_guid(s: &str) -> Option<String> {
    let parts: Vec<&str> = s.split('-').collect();
    let shape = parts.iter().map(|p| p.len()).collect::<Vec<_>>() == [8, 4, 4, 4, 12];
    (shape && parts.iter().all(|p| p.chars().all(|c| c.is_ascii_hexdigit()))).then(|| s.to_ascii_lowercase())
}

pub fn guid(s: &str) -> Option<GUID> {
    norm_guid(s).and_then(|g| u128::from_str_radix(&g.replace('-', ""), 16).ok()).map(GUID::from_u128)
}

pub fn guid_string(g: &GUID) -> String {
    let d = g.data4;
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        g.data1, g.data2, g.data3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guids_round_trip_and_junk_is_refused() {
        let s = "381b4222-f694-41f0-9685-ff5bb260df2e";
        assert_eq!(guid_string(&guid(&s.to_uppercase()).unwrap()), s);
        for junk in ["", "381b4222f69441f09685ff5bb260df2e", "381b4222-f694-41f0-9685-ff5bb260df2g", "{381b4222-f694-41f0-9685-ff5bb260df2e}"] {
            assert!(guid(junk).is_none(), "{junk}");
        }
    }

    fn power_action() -> Action {
        Action::Power { sub: "54533251-82be-4824-96c1-47b60b740d00".into(), setting: "5d76a2ca-e8c0-402f-a133-2158492d58ad".into(), on: 1, off: 0 }
    }

    #[test]
    fn a_power_record_keeps_the_plan_it_was_read_from() {
        let balanced = "381b4222-f694-41f0-9685-ff5bb260df2e";
        let read = Val::Power { ac: 0, dc: 0, scheme: Scheme(Some(balanced.into())) };
        assert_eq!(read.to_json(), json!([0, 0, balanced]));
        let back = from_json(&power_action(), &read.to_json()).unwrap();
        assert!(matches!(&back, Val::Power { scheme: Scheme(Some(s)), .. } if s == balanced), "{back:?}");
        let old = from_json(&power_action(), &json!([1, 1])).unwrap();
        assert!(matches!(old, Val::Power { ac: 1, dc: 1, scheme: Scheme(None) }), "records from before the fix still load");
        assert!(from_json(&power_action(), &json!([1, 1, "not-a-guid"])).is_err());
    }

    #[test]
    fn power_values_compare_by_number_and_a_target_goes_to_its_old_values_plan() {
        let ultimate = "e9a42b02-d5df-448d-aa00-03f14749eb61";
        let target = Val::Power { ac: 1, dc: 1, scheme: Scheme(None) };
        let read = Val::Power { ac: 1, dc: 1, scheme: Scheme(Some(ultimate.into())) };
        assert_eq!(target, read, "detection looks at the numbers only");
        assert_eq!(target.in_plan_of(&read).to_json(), json!([1, 1, ultimate]));
        let pinned = Val::Power { ac: 0, dc: 0, scheme: Scheme(Some("381b4222-f694-41f0-9685-ff5bb260df2e".into())) };
        assert_eq!(pinned.in_plan_of(&read).to_json(), pinned.to_json(), "a recorded plan is never replaced");
    }

    #[test]
    fn registry_values_must_fit_their_type() {
        assert_eq!(reg_from_json(RegType::Dword, &json!(4294967295u64)), Ok(Data::Dword(u32::MAX)));
        assert!(reg_from_json(RegType::Dword, &json!(4294967296u64)).is_err());
        assert!(reg_from_json(RegType::Dword, &json!(-1)).is_err());
        assert!(reg_from_json(RegType::Sz, &json!(1)).is_err());
        assert!(reg_from_json(RegType::Sz, &json!("a\u{0}b")).is_err());
        assert_eq!(reg_from_json(RegType::Qword, &json!(null)), Ok(Data::Absent));
    }
}
