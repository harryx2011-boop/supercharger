//! Registry values a tweak only edits where Windows already has them: writing one would create
//! a key or value for something this PC does not run.

/// Autologger sessions: a missing key means that logger does not exist here.
const EDIT_ONLY: &[&str] = &[r"HKLM\SYSTEM\CurrentControlSet\Control\WMI\Autologger\"];

/// The value is changed only if it is already there; an absent one is skipped, never created.
pub fn edit_only(key: &str) -> bool {
    EDIT_ONLY.iter().any(|p| key.len() >= p.len() && key[..p.len()].eq_ignore_ascii_case(p))
}
