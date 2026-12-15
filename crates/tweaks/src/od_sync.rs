//! optimizerDuck History records to one state per key (spec v0.5-library-sync, A4). Pure: the caller
//! reads the files (read-only) and passes `(file name, text)`; no clock, no disk here.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::od_keys::is_release_key;

/// optimizerDuck major version whose record format this parser knows.
const KNOWN_MAJOR: &str = "2";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RecState {
    Applied,
    Reverted,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StepOp {
    RegistryWrite,
    RegistryDelete,
    ServiceStartup,
    TaskDisable,
    PowerPlanInstall,
    UsbPower,
    Unknown(String),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub op: StepOp,
    pub kind: String,
    pub target: Option<String>,
    pub value_name: Option<String>,
    pub value_type: Option<String>,
    pub new_value: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub key: String,
    pub known: bool,
    pub state: RecState,
    pub at: String,
    #[serde(skip)]
    pub at_ns: i128,
    pub app_version: Option<String>,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Problem {
    pub file: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Parsed {
    /// The newest record per key, sorted by key.
    pub records: Vec<Record>,
    pub unknown_keys: Vec<String>,
    pub unreadable: Vec<Problem>,
    pub unsupported: Vec<Problem>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawRecord {
    optimization_key: String,
    applied_at: String,
    #[serde(default)]
    app_version: Option<String>,
    #[serde(default)]
    operation: Option<String>,
    #[serde(default)]
    reverted_at: Option<String>,
    #[serde(default)]
    outcome: Option<String>,
    #[serde(default)]
    failed_count: u64,
    #[serde(default)]
    steps: Vec<RawStep>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawStep {
    #[serde(default)]
    operation: Option<String>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    target: Option<String>,
    #[serde(default)]
    value_name: Option<String>,
    #[serde(default)]
    value_type: Option<String>,
    #[serde(default)]
    new_value: Option<Value>,
}

enum One {
    Rec(Record),
    /// The reason, and the key and instant when they parsed (a newer one hides older records of that key).
    Unsupported(String, Option<(String, i128)>),
}

/// Every file's record, the newest per key kept; bad and unknown-format files are listed, never guessed.
pub fn parse_all(files: &[(String, String)]) -> Parsed {
    let mut out = Parsed::default();
    let mut newest: Vec<(Record, &str)> = Vec::new();
    let mut hidden: Vec<(String, i128)> = Vec::new();
    for (name, text) in files {
        match parse_one(text) {
            Err(reason) => out.unreadable.push(Problem { file: name.clone(), reason }),
            Ok(One::Unsupported(reason, seen)) => {
                hidden.extend(seen);
                out.unsupported.push(Problem { file: name.clone(), reason });
            }
            Ok(One::Rec(r)) => match newest.iter_mut().find(|(have, _)| have.key == r.key) {
                Some(slot) if (r.at_ns, name.as_str()) > (slot.0.at_ns, slot.1) => *slot = (r, name),
                Some(_) => {}
                None => newest.push((r, name)),
            },
        }
    }
    out.records = newest.into_iter().map(|(r, _)| r).filter(|r| !hidden.iter().any(|(k, at)| *k == r.key && *at > r.at_ns)).collect();
    out.records.sort_by(|a, b| a.key.cmp(&b.key));
    out.unknown_keys = out.records.iter().filter(|r| !r.known).map(|r| r.key.clone()).collect();
    out
}

fn parse_one(text: &str) -> Result<One, String> {
    let raw: RawRecord = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let at_ns = instant_ns(&raw.applied_at).ok_or_else(|| format!("AppliedAt {:?} is not an RFC 3339 time", raw.applied_at))?;
    if raw.operation.as_deref() != Some("Apply") {
        return Ok(One::Unsupported(format!("operation {:?} is not Apply", raw.operation), Some((raw.optimization_key, at_ns))));
    }
    if let Some(v) = raw.app_version.as_deref().filter(|v| v.split('.').next() != Some(KNOWN_MAJOR)) {
        return Ok(One::Unsupported(format!("optimizerDuck {v} is a format this parser does not know"), Some((raw.optimization_key.clone(), at_ns))));
    }
    let state = if raw.reverted_at.is_some() {
        RecState::Reverted
    } else if raw.outcome.as_deref() != Some("Success") || raw.failed_count > 0 {
        RecState::Failed
    } else {
        RecState::Applied
    };
    Ok(One::Rec(Record {
        known: is_release_key(&raw.optimization_key),
        key: raw.optimization_key,
        state,
        at: raw.applied_at,
        at_ns,
        app_version: raw.app_version,
        steps: raw.steps.into_iter().map(step).collect(),
    }))
}

fn step(s: RawStep) -> Step {
    let op = match s.operation.as_deref().unwrap_or("") {
        "registry.write" => StepOp::RegistryWrite,
        "registry.delete" => StepOp::RegistryDelete,
        "service.startup" => StepOp::ServiceStartup,
        "task.disable" => StepOp::TaskDisable,
        "power.planInstall" => StepOp::PowerPlanInstall,
        "usb.power" => StepOp::UsbPower,
        other => StepOp::Unknown(other.to_string()),
    };
    let new_value = match s.new_value {
        None | Some(Value::Null) => None,
        Some(Value::String(v)) => Some(v),
        Some(v) => Some(v.to_string()),
    };
    Step { op, kind: s.kind.unwrap_or_default(), target: s.target, value_name: s.value_name, value_type: s.value_type, new_value }
}

/// Nanoseconds since 1970 for `YYYY-MM-DDTHH:MM:SS[.fraction](Z|+HH:MM|-HH:MM)`.
fn instant_ns(s: &str) -> Option<i128> {
    let b = s.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || !matches!(b[10], b'T' | b't') || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let n = |from: usize, to: usize| digits(s.get(from..to)?);
    let (y, mo, d, h, mi, se) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19)?);
    if !(1..=12).contains(&mo) || d < 1 || d > days_in_month(y, mo) || h > 23 || mi > 59 || se > 60 {
        return None;
    }
    let mut rest = s.get(19..)?;
    let mut frac: i128 = 0;
    if let Some(r) = rest.strip_prefix('.') {
        let digits = r.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        frac = format!("{:0<9}", &r[..digits.min(9)]).parse().ok()?;
        rest = &r[digits..];
    }
    let offset = match rest {
        "Z" | "z" => 0,
        _ if rest.len() == 6 && rest.as_bytes()[3] == b':' => {
            let sign = match rest.as_bytes()[0] {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let (oh, om) = (digits(rest.get(1..3)?)?, digits(rest.get(4..6)?)?);
            if oh > 23 || om > 59 {
                return None;
            }
            sign * (oh * 3600 + om * 60)
        }
        _ => return None,
    };
    let secs = days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + se - offset;
    Some(i128::from(secs) * 1_000_000_000 + frac)
}

/// An unsigned decimal field: digits only (no sign, no spaces).
fn digits(t: &str) -> Option<i64> {
    (!t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())).then(|| t.parse().ok()).flatten()
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        4 | 6 | 9 | 11 => 30,
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        _ => 31,
    }
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

#[cfg(test)]
mod tests {
    use super::instant_ns;

    #[test]
    fn instants_agree_across_offsets_and_fractions() {
        assert_eq!(instant_ns("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(instant_ns("2026-11-18T10:00:00-05:00"), instant_ns("2026-11-18T15:00:00Z"));
        assert_eq!(instant_ns("2026-11-18T15:00:00.5Z").unwrap() - instant_ns("2026-11-18T15:00:00Z").unwrap(), 500_000_000);
        assert_eq!(instant_ns("2024-03-01T00:00:00Z").unwrap() - instant_ns("2024-02-28T00:00:00Z").unwrap(), 2 * 86_400 * 1_000_000_000);
        for bad in ["2026-11-18", "2026-13-01T00:00:00Z", "2026-11-18T10:00:00", "2026-11-18T10:00:00+0500", "x026-11-18T10:00:00Z"] {
            assert_eq!(instant_ns(bad), None, "{bad}");
        }
    }
}
