//! The tray icon (plan 2026-11-09-v0.3, Q35): Open, a line naming the active profile, Quit. A
//! left click opens the window too. Closing the window only hides it, so Quit is the way out.

use supercharge_core::profiles::ProfilesState;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Wry};

pub fn build(app: &AppHandle) -> tauri::Result<MenuItem<Wry>> {
    let open = MenuItem::with_id(app, "open", "Open Supercharger", true, None::<&str>)?;
    let profile = MenuItem::with_id(app, "profile", profile_line(None), false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &profile, &quit])?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("Supercharger")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "open" => super::show(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                super::show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(profile)
}

pub fn profile_line(state: Option<&ProfilesState>) -> String {
    let active = state.and_then(|s| {
        let a = s.active.as_ref()?;
        let name = s.profiles.iter().find(|p| p.id == a.id).map_or(a.id.as_str(), |p| p.name.as_str());
        Some(format!("Profile: {name} ({})", a.app))
    });
    active.unwrap_or_else(|| "Profile: none".into())
}
