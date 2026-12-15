//! Startup apps (plan Q79): the Run keys and Startup folders Windows starts at sign-in, with the
//! on/off state Windows Task Manager keeps in `Explorer\StartupApproved`. Turning one off writes
//! that same flag (the entry itself is never deleted), so Windows' own Task Manager agrees.
//! RunOnce is left out: it runs once and clears itself.

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::{json, Value};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_BINARY};
use winreg::types::FromRegValue;
use winreg::{RegKey, RegValue, HKEY};

use super::action::Outcome;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

pub enum Items {
    /// Values of a registry key under the source's hive.
    Run(String),
    /// Files in a folder (shortcuts, mostly).
    Folder(PathBuf),
}

pub struct Source {
    /// Shown in the UI and hashed into the id, so it must never change.
    pub location: &'static str,
    pub hive: HKEY,
    pub items: Items,
    /// The `StartupApproved` key (same hive) that holds the on/off flags for these items.
    pub approved: String,
    /// Writing the flag needs administrator rights (HKLM).
    pub admin: bool,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub command: String,
    pub publisher: Option<String>,
    pub location: &'static str,
    pub enabled: bool,
    pub needs_admin: bool,
    source: usize,
    /// The value name under `approved`: the Run value name, or the file name for folder items.
    value: String,
}

impl Entry {
    pub fn to_json(&self) -> Value {
        let mut v = json!({
            "id": self.id, "name": self.name, "command": self.command, "location": self.location,
            "enabled": self.enabled, "needsAdmin": self.needs_admin,
        });
        if let Some(p) = &self.publisher {
            v["publisher"] = json!(p);
        }
        v
    }
}

/// Where Windows looks, in the order Task Manager lists them.
pub fn sources() -> Vec<Source> {
    let folder = |var: &str, rest: &str| PathBuf::from(std::env::var(var).unwrap_or_default()).join(rest);
    vec![
        Source { location: "HKCU Run", hive: HKEY_CURRENT_USER, items: Items::Run(RUN.into()), approved: format!(r"{APPROVED}\Run"), admin: false },
        Source { location: "HKLM Run", hive: HKEY_LOCAL_MACHINE, items: Items::Run(RUN.into()), approved: format!(r"{APPROVED}\Run"), admin: true },
        Source { location: "HKLM Run32", hive: HKEY_LOCAL_MACHINE, items: Items::Run(RUN32.into()), approved: format!(r"{APPROVED}\Run32"), admin: true },
        Source {
            location: "Startup folder",
            hive: HKEY_CURRENT_USER,
            items: Items::Folder(folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\Startup")),
            approved: format!(r"{APPROVED}\StartupFolder"),
            admin: false,
        },
        Source {
            location: "Startup folder (all users)",
            hive: HKEY_LOCAL_MACHINE,
            items: Items::Folder(folder("ProgramData", r"Microsoft\Windows\Start Menu\Programs\StartUp")),
            approved: format!(r"{APPROVED}\StartupFolder"),
            admin: true,
        },
    ]
}

/// FNV-1a 64 as 16 hex digits: stable across builds and Rust versions (std's hasher is not).
pub fn fnv(bytes: &[u8]) -> String {
    let h = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

pub fn id_of(location: &str, name: &str) -> String {
    fnv(format!("{location}\0{name}").as_bytes())
}

pub fn valid_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// The 12-byte `StartupApproved` value: 02 = on; 03 + the FILETIME it was turned off = off.
pub fn encode(enabled: bool, filetime: u64) -> [u8; 12] {
    let mut b = [0u8; 12];
    if enabled {
        b[0] = 2;
    } else {
        b[0] = 3;
        b[4..].copy_from_slice(&filetime.to_le_bytes());
    }
    b
}

/// No value means on (Windows writes one only after the first toggle); an odd first byte means off.
pub fn approved(bytes: Option<&[u8]>) -> bool {
    bytes.and_then(|b| b.first()).is_none_or(|b| b & 1 == 0)
}

fn now_filetime() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    since.as_nanos() as u64 / 100 + 116_444_736_000_000_000
}

/// The program a startup command runs, for its publisher: the quoted head, or up to `.exe`,
/// with `%VAR%` expanded.
pub fn exe_of(command: &str) -> Option<PathBuf> {
    let c = command.trim();
    let head = match c.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => c.to_ascii_lowercase().find(".exe").map_or(c, |i| &c[..i + 4]),
    };
    let mut out = String::new();
    let mut parts = head.split('%');
    out.push_str(parts.next()?);
    while let Some(var) = parts.next() {
        match (std::env::var(var), parts.next()) {
            (Ok(v), Some(rest)) => out.push_str(&(v + rest)),
            (_, rest) => out.push_str(&format!("%{var}%{}", rest.unwrap_or_default())),
        }
    }
    (!out.is_empty()).then(|| out.into())
}

/// Every value under `key` as raw bytes (empty when the key is missing).
fn approved_map(hive: HKEY, key: &str) -> HashMap<String, Vec<u8>> {
    let Ok(k) = RegKey::predef(hive).open_subkey_with_flags(key, KEY_QUERY_VALUE) else { return HashMap::new() };
    k.enum_values().flatten().map(|(n, v)| (n.to_lowercase(), v.bytes.into_owned())).collect()
}

/// (display name, approved value name, command) for each item of one source.
fn items(s: &Source) -> Vec<(String, String, String)> {
    match &s.items {
        Items::Run(key) => {
            let Ok(k) = RegKey::predef(s.hive).open_subkey_with_flags(key, KEY_QUERY_VALUE) else { return vec![] };
            k.enum_values()
                .flatten()
                .filter(|(n, _)| !n.is_empty())
                .filter_map(|(n, v): (String, RegValue)| String::from_reg_value(&v).ok().map(|cmd| (n.clone(), n, cmd)))
                .collect()
        }
        Items::Folder(dir) => std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .filter_map(|e| {
                let file = e.file_name().to_string_lossy().into_owned();
                let stem = e.path().file_stem()?.to_string_lossy().into_owned();
                (!file.eq_ignore_ascii_case("desktop.ini")).then(|| (stem, file, e.path().display().to_string()))
            })
            .collect(),
    }
}

pub fn list_in(sources: &[Source]) -> Vec<Entry> {
    let mut out = Vec::new();
    for (i, s) in sources.iter().enumerate() {
        let flags = approved_map(s.hive, &s.approved);
        for (name, value, command) in items(s) {
            let publisher = exe_of(&command).and_then(|p| super::verinfo::company(&p.display().to_string()));
            out.push(Entry {
                id: id_of(s.location, &name),
                enabled: approved(flags.get(&value.to_lowercase()).map(Vec::as_slice)),
                needs_admin: s.admin,
                location: s.location,
                publisher,
                name,
                command,
                source: i,
                value,
            });
        }
    }
    out
}

/// Sets one entry on or off. The id is looked up in what this process reads itself, so a caller
/// can only toggle an entry that exists; HKLM entries need `elevated`.
pub fn toggle_in(sources: &[Source], id: &str, enabled: bool, elevated: bool) -> Outcome {
    let Some(e) = list_in(sources).into_iter().find(|e| e.id == id) else { return Outcome::failed("that startup entry is gone") };
    let s = &sources[e.source];
    if s.admin && !elevated {
        return Outcome::needs_admin();
    }
    let value = RegValue { bytes: encode(enabled, now_filetime()).to_vec().into(), vtype: REG_BINARY };
    let written = RegKey::predef(s.hive).create_subkey_with_flags(&s.approved, KEY_SET_VALUE).and_then(|(k, _)| k.set_raw_value(&e.value, &value));
    match written {
        Ok(()) => Outcome::done(),
        Err(err) if err.raw_os_error() == Some(5) => Outcome::needs_admin(),
        Err(err) => Outcome::failed(format!("cannot write the startup flag: {err}")),
    }
}

pub fn list() -> Vec<Entry> {
    list_in(&sources())
}

pub fn toggle(id: &str, enabled: bool, elevated: bool) -> Outcome {
    toggle_in(&sources(), id, enabled, elevated)
}

#[cfg(test)]
#[path = "tests/startup.rs"]
mod tests;
