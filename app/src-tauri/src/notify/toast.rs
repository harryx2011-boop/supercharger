//! Windows toasts through WinRT directly (plan 2026-11-09-v0.3, goal 14), for what the
//! notification plugin lacks on desktop: `SuppressPopup` (Action Center only) and the click and
//! button arguments. A toast carries only `tab=..&focus=..` or `action=profile_undo&t=..`; the click is
//! parsed back through `args::parse_toast`, so nothing else in it is acted on (R20).

use super::args::{self, Activation, Nav};
use std::sync::Mutex;
use supercharge_core::alerts::{Alert, AlertAction};
use windows::core::{IInspectable, Interface, HSTRING};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{ToastActivatedEventArgs, ToastNotification, ToastNotificationManager};

/// A developer build has no Start menu shortcut with Supercharger's id, so it borrows PowerShell's
/// (as the notification plugin does); the installed app uses its own identifier.
const POWERSHELL: &str = "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe";
/// Shown toasts kept alive, so a click from the Action Center still reaches this process.
const KEEP: usize = 32;
static SHOWN: Mutex<Vec<ToastNotification>> = Mutex::new(Vec::new());

pub fn app_id(identifier: &str) -> String {
    if super::autostart::installed() { identifier.into() } else { POWERSHELL.into() }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

pub fn xml(a: &Alert) -> String {
    let nav = args::nav(&a.tab, a.focus.as_deref()).unwrap_or(Nav { tab: "dashboard".into(), focus: None });
    let actions = match a.action {
        Some(AlertAction::ProfileUndo) => format!(r#"<actions><action content="Undo" arguments="{}"/></actions>"#, esc(&args::profile_undo(a.t))),
        None => String::new(),
    };
    format!(
        r#"<toast launch="{}"><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual>{actions}</toast>"#,
        esc(&args::launch(&nav)),
        esc(&a.title),
        esc(&a.body)
    )
}

fn clicked(insp: &Option<IInspectable>) -> Option<Activation> {
    let a = insp.as_ref()?.cast::<ToastActivatedEventArgs>().ok()?.Arguments().ok()?;
    args::parse_toast(&a.to_string())
}

pub fn show(app_id: &str, a: &Alert, on_click: impl Fn(Option<Activation>) + Send + 'static) -> Result<(), String> {
    let w = |e: windows::core::Error| format!("toast: {e}");
    let doc = XmlDocument::new().map_err(w)?;
    doc.LoadXml(&HSTRING::from(xml(a))).map_err(w)?;
    let toast = ToastNotification::CreateToastNotification(&doc).map_err(w)?;
    toast.SetSuppressPopup(!a.popup).map_err(w)?;
    toast.Activated(&TypedEventHandler::new(move |_, insp| {
        on_click(clicked(&insp));
        Ok(())
    }))
    .map_err(w)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_id)).and_then(|n| n.Show(&toast)).map_err(w)?;
    let mut shown = SHOWN.lock().unwrap_or_else(|p| p.into_inner());
    shown.push(toast);
    if shown.len() > KEEP {
        shown.remove(0);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use supercharge_core::alerts::AlertKind;

    fn alert() -> Alert {
        Alert {
            cause: "profile:gaming".into(),
            t: 1,
            kind: AlertKind::Profile,
            title: "Gaming profile on <now>".into(),
            body: "Cyberpunk & co started".into(),
            tab: "safety".into(),
            focus: Some("profile:1762400000".into()),
            critical: false,
            popup: false,
            action: Some(AlertAction::ProfileUndo),
        }
    }

    #[test]
    fn c8_a_toast_carries_only_the_tab_focus_and_fixed_action() {
        let x = xml(&alert());
        assert!(x.starts_with(r#"<toast launch="tab=safety&amp;focus=profile:1762400000">"#), "{x}");
        assert!(x.contains(r#"arguments="action=profile_undo&amp;t=1""#), "the Undo names the switch it undoes: {x}");
        assert!(x.contains("Gaming profile on &lt;now&gt;") && x.contains("Cyberpunk &amp; co started"));
        let mut odd = alert();
        odd.tab = "https://evil.example".into();
        odd.action = None;
        let x = xml(&odd);
        assert!(x.contains(r#"launch="tab=dashboard""#) && !x.contains("evil") && !x.contains("<actions>"), "{x}");
    }

    #[test]
    #[ignore = "shows one real toast titled Supercharger test"]
    fn live_one_test_toast() {
        let mut a = alert();
        a.title = "Supercharger test".into();
        a.body = "A test notification from the CARE build. Clicking it does nothing.".into();
        a.popup = true;
        a.action = None;
        show(&app_id("com.supercharge.app"), &a, |_| {}).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
}
