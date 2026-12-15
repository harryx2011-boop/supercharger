//! "Start with Windows" (plan 2026-11-09-v0.3, Q35): the HKCU Run value `Supercharger` starts the
//! app with `--tray`. On by default in an installed build, once; after that Harry's choice stays.
//! `autostart.json` keeps when it last changed, for the Safety page.

use serde::{Deserialize, Serialize};
use std::path::Path;
use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
use winreg::RegKey;

pub const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const NAME: &str = "Supercharger";

#[derive(Serialize, Deserialize)]
struct State {
    t: u64,
    on: bool,
}

pub fn command(exe: &Path) -> String {
    format!("\"{}\" --tray", exe.display())
}

pub fn get_at(key: &str) -> bool {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(key).and_then(|k| k.get_value::<String, _>(NAME)).is_ok()
}

pub fn set_at(key: &str, on: bool, command: &str) -> Result<(), String> {
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    let missing = |e: &std::io::Error| e.kind() == std::io::ErrorKind::NotFound;
    let r = if on {
        hk.create_subkey(key).and_then(|(k, _)| k.set_value(NAME, &command))
    } else {
        match hk.open_subkey_with_flags(key, KEY_SET_VALUE) {
            Ok(k) => k.delete_value(NAME).or_else(|e| if missing(&e) { Ok(()) } else { Err(e) }),
            Err(e) if missing(&e) => Ok(()),
            Err(e) => Err(e),
        }
    };
    r.map_err(|e| format!("cannot change Start with Windows: {e}"))
}

/// A build run from `target\debug` or `target\release` is a developer's copy, not installed.
pub fn installed() -> bool {
    let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.display().to_string().to_lowercase())).unwrap_or_default();
    !(dir.ends_with(r"target\debug") || dir.ends_with(r"target\release") || dir.ends_with(r"target\debug\deps") || dir.ends_with(r"target\release\deps"))
}

fn state_file() -> Result<std::path::PathBuf, String> {
    crate::bench::data_file("autostart.json")
}

pub fn get() -> bool {
    get_at(RUN)
}

pub fn set(on: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    set_at(RUN, on, &command(&exe))?;
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    crate::bench::save_json(&state_file()?, &State { t, on })
}

/// When Supercharger last changed it; `None` when it never did.
pub fn since() -> Option<u64> {
    let s: Option<State> = state_file().ok().and_then(|f| serde_json::from_str(&std::fs::read_to_string(f).ok()?).ok());
    s.map(|s| s.t)
}

/// The first start of an installed build turns it on.
pub fn ensure_default() {
    if installed() && since().is_none() {
        let _ = set(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_round_trips_on_a_test_key() {
        let root = format!(r"Software\Supercharge-test-{}", std::process::id());
        let key = format!(r"{root}\Run");
        assert!(!get_at(&key));
        set_at(&key, false, "x").unwrap();
        let cmd = command(Path::new(r"C:\Program Files\Supercharger\supercharge-app.exe"));
        assert_eq!(cmd, r#""C:\Program Files\Supercharger\supercharge-app.exe" --tray"#);
        set_at(&key, true, &cmd).unwrap();
        assert!(get_at(&key));
        let v: String = RegKey::predef(HKEY_CURRENT_USER).open_subkey(&key).unwrap().get_value(NAME).unwrap();
        assert_eq!(v, cmd);
        set_at(&key, false, &cmd).unwrap();
        assert!(!get_at(&key));
        RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&root).unwrap();
        assert!(!installed(), "a test binary runs from target");
    }
}
