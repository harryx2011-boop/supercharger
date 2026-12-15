//! What a toast click or a second launch may ask for (threat model R20): a tab from the fixed
//! registry, a focus id of a fixed shape, or one of the fixed `AlertAction`s. Nothing here is ever
//! opened as a path or URL.

use serde::Serialize;

pub const TABS: &[&str] = &["dashboard", "analytics", "memory", "taskmgr", "gpu", "cuda", "tweaks", "storage", "diagnose", "checkup", "safety", "ai"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Nav {
    pub tab: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Activation {
    Nav(Nav),
    /// Undo the profile switch made at this unix time, if it is still the active one.
    ProfileUndo(u64),
}

const PROFILE_UNDO: &str = "action=profile_undo&t=";

/// The Undo button's argument: the switch it undoes, so an old toast cannot undo a later one.
pub fn profile_undo(since_t: u64) -> String {
    format!("{PROFILE_UNDO}{since_t}")
}

pub fn valid_tab(s: &str) -> bool {
    TABS.contains(&s)
}

/// `^[a-z]+(:[A-Za-z0-9 ._()+-]{1,64})?$`
pub fn valid_focus(s: &str) -> bool {
    let (head, tail) = match s.split_once(':') {
        Some((h, t)) => (h, Some(t)),
        None => (s, None),
    };
    let head_ok = !head.is_empty() && head.bytes().all(|b| b.is_ascii_lowercase());
    let tail_ok = tail.is_none_or(|t| (1..=64).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || b" ._()+-".contains(&b)));
    head_ok && tail_ok
}

/// A checked nav; an invalid focus is dropped, an invalid tab drops the whole nav.
pub fn nav(tab: &str, focus: Option<&str>) -> Option<Nav> {
    valid_tab(tab).then(|| Nav { tab: tab.into(), focus: focus.filter(|f| valid_focus(f)).map(String::from) })
}

/// The toast's `launch` argument for a nav.
pub fn launch(n: &Nav) -> String {
    match &n.focus {
        Some(f) => format!("tab={}&focus={f}", n.tab),
        None => format!("tab={}", n.tab),
    }
}

/// A toast's activation argument: `tab=<id>[&focus=<item>]` or `action=profile_undo&t=<digits>`.
pub fn parse_toast(arg: &str) -> Option<Activation> {
    if let Some(t) = arg.strip_prefix(PROFILE_UNDO) {
        return (!t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())).then(|| t.parse().ok().map(Activation::ProfileUndo))?;
    }
    let (mut tab, mut focus) = (None, None);
    for part in arg.split('&') {
        match part.split_once('=')? {
            ("tab", v) if tab.is_none() => tab = Some(v),
            ("focus", v) if focus.is_none() => focus = Some(v),
            _ => return None,
        }
    }
    nav(tab?, focus).map(Activation::Nav)
}

/// `--tab <id> [--focus <item>]` from a second launch's command line.
pub fn parse_cli(args: &[String]) -> Option<Nav> {
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(String::as_str);
    nav(value("--tab")?, value("--focus"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn c8_toast_arguments_map_to_fixed_actions_only() {
        assert_eq!(parse_toast("action=profile_undo&t=1762400000"), Some(Activation::ProfileUndo(1_762_400_000)));
        assert_eq!(parse_toast(&profile_undo(1_762_400_000)), Some(Activation::ProfileUndo(1_762_400_000)));
        assert_eq!(parse_toast("tab=checkup&focus=report:c1762600000"), Some(Activation::Nav(Nav { tab: "checkup".into(), focus: Some("report:c1762600000".into()) })));
        assert_eq!(parse_toast("tab=diagnose&focus=leak:Discord.exe"), Some(Activation::Nav(Nav { tab: "diagnose".into(), focus: Some("leak:Discord.exe".into()) })));
        assert_eq!(parse_toast("tab=safety"), Some(Activation::Nav(Nav { tab: "safety".into(), focus: None })));
        for bad in ["action=run", "action=profile_undo&x=1", "action=profile_undo", "action=profile_undo&t=", "action=profile_undo&t=-1", "action=profile_undo&t=1e9", "action=profile_undo&t=12&t=13", "action=profile_undo&t=99999999999999999999999", "tab=C:\\Windows", "tab=https://evil.example", "tab=checkup&tab=ai", "tab=checkup&open=x", "", "tab"] {
            assert_eq!(parse_toast(bad), None, "{bad}");
        }
        let dropped = parse_toast("tab=checkup&focus=..\\..\\x").unwrap();
        assert_eq!(dropped, Activation::Nav(Nav { tab: "checkup".into(), focus: None }), "a bad focus is dropped, the tab stays");
        assert!(valid_focus("boot") && valid_focus("stutter:s1762600000") && valid_focus("report:c1 (2)+x-y_z.w"));
        assert!(!valid_focus("Boot") && !valid_focus(":x") && !valid_focus("a:") && !valid_focus("a:b/c") && !valid_focus(&format!("a:{}", "x".repeat(65))));
        let n = Nav { tab: "checkup".into(), focus: Some("driver".into()) };
        assert_eq!(parse_toast(&launch(&n)), Some(Activation::Nav(n)));
    }

    #[test]
    fn c8_second_launch_flags_follow_the_same_rule() {
        assert_eq!(parse_cli(&s(&["sc.exe", "--tab", "storage", "--focus", "big"])), Some(Nav { tab: "storage".into(), focus: Some("big".into()) }));
        assert_eq!(parse_cli(&s(&["sc.exe", "--tray"])), None);
        assert_eq!(parse_cli(&s(&["sc.exe", "--tab", "C:\\x.exe"])), None);
        assert_eq!(parse_cli(&s(&["sc.exe", "--tab", "gpu", "--focus", "http://x"])), Some(Nav { tab: "gpu".into(), focus: None }));
        assert_eq!(parse_cli(&s(&["sc.exe", "--tab"])), None);
    }
}
