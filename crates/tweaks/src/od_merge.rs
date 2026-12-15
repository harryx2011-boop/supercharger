//! An optimizerDuck record against the live system (spec v0.5-library-sync, A5): "set by optimizerDuck"
//! only when every checkable step still holds. Reads only, through `System`.

use serde::Serialize;
use serde_json::Value;

use crate::catalog::{Action, RegType, StartType, Tweak};
use crate::engine::{self, State};
use crate::od_sync::{RecState, Record, Step, StepOp};
use crate::system::System;

/// Keys whose records hold no checkable step shape; their catalog entries decide (spec S29).
const BY_CATALOG: &[&str] = &["DisableHibernateAndFastStartup"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    SetByOd,
    ChangedSince,
    Reverted,
    Failed,
    Unverified,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyVerdict {
    pub key: String,
    pub verdict: Verdict,
    pub state: RecState,
    pub at: String,
    pub app_version: Option<String>,
    /// Targets (`Action::key` form) whose live value no longer matches the record.
    pub differing: Vec<String>,
}

/// `entries`: the catalog entries carrying this record's `odKey` (used when the record's steps cannot be checked).
pub fn merge(r: &Record, sys: &dyn System, entries: &[&Tweak]) -> KeyVerdict {
    let out = |verdict, differing| KeyVerdict { key: r.key.clone(), verdict, state: r.state, at: r.at.clone(), app_version: r.app_version.clone(), differing };
    match r.state {
        RecState::Reverted => return out(Verdict::Reverted, vec![]),
        RecState::Failed => return out(Verdict::Failed, vec![]),
        RecState::Applied => {}
    }
    let checks: Vec<Action> = r.steps.iter().flat_map(checks_for).collect();
    let (mut checked, mut unread, mut differing) = (0, 0, Vec::new());
    if checks.is_empty() && BY_CATALOG.contains(&r.key.as_str()) {
        for t in entries {
            checked += 1;
            if engine::detect_with(sys, t) != State::On {
                differing.push(t.id.clone());
            }
        }
    }
    for a in &checks {
        let Ok(now) = sys.read(a) else {
            unread += 1;
            continue;
        };
        checked += 1;
        if a.target(true).map_or(true, |want| want != now) {
            differing.push(a.key());
        }
    }
    let verdict = if !differing.is_empty() {
        Verdict::ChangedSince
    } else if checked == 0 || unread > 0 {
        Verdict::Unverified
    } else {
        Verdict::SetByOd
    };
    out(verdict, differing)
}

/// A Change step, or a registry write optimizerDuck skipped because the value already held.
fn checkable(s: &Step) -> bool {
    s.kind == "Change" || (s.kind == "Skip" && s.op == StepOp::RegistryWrite && s.new_value.is_some())
}

/// The live reads that confirm one step; empty when it cannot be checked.
fn checks_for(s: &Step) -> Vec<Action> {
    if !checkable(s) {
        return vec![];
    }
    let target = s.target.as_deref().unwrap_or("");
    match s.op {
        StepOp::RegistryWrite => reg_write(s).into_iter().collect(),
        StepOp::RegistryDelete => match (short_hive(target), s.value_name.as_deref()) {
            (Some(key), Some(v)) => vec![reg(key, v, RegType::Dword, Value::Null)],
            _ => vec![],
        },
        StepOp::ServiceStartup => service(target, s.new_value.as_deref()),
        StepOp::TaskDisable if target.starts_with('\\') => vec![Action::Task { path: target.into(), on: s.new_value.as_deref() == Some("Enabled") }],
        _ => vec![],
    }
}

fn reg(key: String, value: &str, ty: RegType, on: Value) -> Action {
    Action::Reg { key, value: value.into(), ty, on, off: Value::Null }
}

fn reg_write(s: &Step) -> Option<Action> {
    let key = short_hive(s.target.as_deref()?)?;
    let raw = s.new_value.as_deref()?;
    let (ty, on) = match s.value_type.as_deref()? {
        "DWord" => {
            let n: i64 = raw.trim().parse().ok()?;
            let v = if n < 0 { i32::try_from(n).ok()? as u32 } else { u32::try_from(n).ok()? };
            (RegType::Dword, Value::from(v))
        }
        "QWord" => {
            let n: i128 = raw.trim().parse().ok()?;
            let v = if n < 0 { i64::try_from(n).ok()? as u64 } else { u64::try_from(n).ok()? };
            (RegType::Qword, Value::from(v))
        }
        "String" => (RegType::Sz, Value::String(raw.into())),
        _ => return None,
    };
    Some(reg(key, s.value_name.as_deref()?, ty, on))
}

/// `HKEY_LOCAL_MACHINE\...` and `HKEY_CURRENT_USER\...` in the catalog's short form; other hives are not read.
fn short_hive(t: &str) -> Option<String> {
    let (hive, rest) = t.split_once('\\')?;
    let short = match hive.to_ascii_uppercase().as_str() {
        "HKLM" | "HKEY_LOCAL_MACHINE" => "HKLM",
        "HKCU" | "HKEY_CURRENT_USER" => "HKCU",
        _ => return None,
    };
    Some(format!(r"{short}\{rest}"))
}

fn service(name: &str, to: Option<&str>) -> Vec<Action> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c)) {
        return vec![];
    }
    let start = match to {
        Some("Disabled") => StartType::Disabled,
        Some("Manual") => StartType::Manual,
        Some("Automatic" | "AutomaticDelayedStart") => StartType::Auto,
        _ => return vec![],
    };
    let mut out = vec![Action::Service { name: name.into(), on: start, off: start }];
    if to == Some("AutomaticDelayedStart") {
        out.push(reg(format!(r"HKLM\SYSTEM\CurrentControlSet\Services\{name}"), "DelayedAutostart", RegType::Dword, Value::from(1u32)));
    }
    out
}
