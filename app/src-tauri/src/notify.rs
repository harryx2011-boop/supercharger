//! Tray, close-to-tray, start with Windows, the alert pump and the checkup and driver schedules
//! (plan 2026-11-09-v0.3, goal 14). Every notification goes through here: the service's alerts
//! (session 0 cannot show a toast, so it queues them behind `AlertsTake`) and the app's own
//! (`post`). A click shows the window and sends `nav {tab, focus?}`; nothing in a toast is opened.

mod args;
pub(crate) mod autostart;
mod rules;
mod toast;
mod tray;

use args::Activation;
use std::sync::Mutex;
use std::time::Duration;
use supercharge_cli::{call, Server};
use supercharge_core::alerts::Alert;
use supercharge_core::protocol::{Request, Response};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::menu::MenuItem;
use tauri::{AppHandle, Emitter, Manager, Window, WindowEvent, Wry};

const TICK: Duration = Duration::from_secs(10);

/// App-side alerts waiting for the pump's next tick.
static PENDING: Mutex<Vec<Alert>> = Mutex::new(Vec::new());

/// Tray icon, alert pump (`AlertsTake` every 10 s, quiet during games except overheat),
/// Sunday 10:00 checkup and the daily driver check.
pub fn setup(app: &AppHandle) {
    let profile = tray::build(app).inspect_err(|e| eprintln!("tray: {e}")).ok();
    match app.get_webview_window("main") {
        Some(w) if std::env::args().any(|a| a == "--tray") => {
            let _ = w.hide();
            let _ = app.emit(VISIBILITY, visibility(false));
        }
        // Shown here too, so the window can start hidden (`visible: false`) without a flash.
        _ => show(app),
    }
    autostart::ensure_default();
    let app = app.clone();
    std::thread::spawn(move || pump(app, profile));
}

/// A second launch (tray at login, a toast click, a Start menu click) shows this window instead;
/// `--tab <id> --focus <item>` become a `nav` event.
pub fn on_second_instance(app: &AppHandle, args: Vec<String>) {
    if args.iter().any(|a| a == "--tray") {
        return;
    }
    show(app);
    if let Some(n) = args::parse_cli(&args) {
        let _ = app.emit("nav", n);
    }
}

/// Closing the window hides it to the tray. WebView2 still reports the page as visible then, so
/// `app-visibility` tells the page, and its polls pause.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        api.prevent_close();
        let _ = window.hide();
        let _ = window.emit(VISIBILITY, visibility(false));
    }
}

const VISIBILITY: &str = "app-visibility";

fn visibility(visible: bool) -> serde_json::Value {
    serde_json::json!({ "visible": visible })
}

/// An Undo click acts only on the switch its toast named.
fn undo_applies(active_since: Option<u64>, t: u64) -> bool {
    active_since == Some(t)
}

/// Shows an app-side alert (checkup, driver) under the same rules as the service's.
pub fn post(_app: &AppHandle, alert: Alert) {
    PENDING.lock().unwrap_or_else(|p| p.into_inner()).push(alert);
}

pub(crate) fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        let _ = app.emit(VISIBILITY, visibility(true));
    }
}

/// Image names of every running process.
pub(crate) fn process_names(sys: &mut System) -> Vec<String> {
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    sys.processes().values().map(|p| p.name().to_string_lossy().into_owned()).collect()
}

/// Local time minus UTC, in seconds, daylight saving included.
pub(crate) fn local_offset_s() -> i64 {
    use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    let mut tz = TIME_ZONE_INFORMATION::default();
    let extra = match unsafe { GetTimeZoneInformation(&mut tz) } {
        1 => tz.StandardBias,
        2 => tz.DaylightBias,
        _ => 0,
    };
    -i64::from(tz.Bias + extra) * 60
}

fn on_click(app: AppHandle) -> impl Fn(Option<Activation>) + Send + 'static {
    move |act| match act {
        Some(Activation::ProfileUndo(t)) => {
            let active = match call(Server::Service, &Request::ProfilesGet) {
                Ok(Response::Profiles { state }) => state.active.map(|a| a.since_t),
                _ => None,
            };
            if undo_applies(active, t) {
                let _ = call(Server::Service, &Request::ProfileUndo);
            } else {
                show(&app);
                let _ = app.emit("nav", args::Nav { tab: "dashboard".into(), focus: None });
            }
        }
        Some(Activation::Nav(n)) => {
            show(&app);
            let _ = app.emit("nav", n);
        }
        None => show(&app),
    }
}

fn pump(app: AppHandle, profile: Option<MenuItem<Wry>>) {
    let id = toast::app_id(&app.config().identifier);
    let mut gate = rules::Gate::default();
    let mut sys = System::new();
    loop {
        let mut new = std::mem::take(&mut *PENDING.lock().unwrap_or_else(|p| p.into_inner()));
        if let Ok(Response::Alerts { items }) = call(Server::Service, &Request::AlertsTake) {
            new.extend(items);
        }
        let names = process_names(&mut sys);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let gaming = supercharge_core::memory::running_game(&names, supercharge_core::games::GAMES).is_some();
        for a in gate.admit(new, gaming, local_offset_s()) {
            if let Err(e) = toast::show(&id, &a, on_click(app.clone())) {
                eprintln!("{e}");
            }
        }
        if let Some(p) = &profile {
            let state = match call(Server::Service, &Request::ProfilesGet) {
                Ok(Response::Profiles { state }) => Some(state),
                _ => None,
            };
            let _ = p.set_text(tray::profile_line(state.as_ref()));
        }
        crate::care::tick(&app, gaming);
        std::thread::sleep(TICK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_says_when_it_hides_and_shows_so_polls_can_pause() {
        assert_eq!(VISIBILITY, "app-visibility");
        assert_eq!(visibility(false), serde_json::json!({ "visible": false }));
        assert_eq!(visibility(true), serde_json::json!({ "visible": true }));
    }

    #[test]
    fn an_old_undo_only_undoes_the_switch_it_named() {
        assert!(undo_applies(Some(1_762_400_000), 1_762_400_000));
        assert!(!undo_applies(Some(1_762_400_500), 1_762_400_000), "a later switch is not undone by an old toast");
        assert!(!undo_applies(None, 1_762_400_000), "nothing active: nothing to undo");
    }
}
