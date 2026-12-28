//! System tray icon: show/hide the main window and quit the app.
//!
//! On Linux this uses libayatana-appindicator (StatusNotifierItem); the
//! host must have an SNI watcher for the icon to appear.

use tauri::{
    menu::{Menu, MenuItem},
    tray::{TrayIconBuilder, TrayIconEvent},
    Manager,
};

const SHOW_ID: &str = "show";
const QUIT_ID: &str = "quit";

pub fn setup(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, SHOW_ID, "Show llama-desktop", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT_ID, "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;

    let mut builder = TrayIconBuilder::new()
        .tooltip("llama-desktop")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            SHOW_ID => show_window(app),
            QUIT_ID => {
                // stop the managed server first: app.exit() skips destructors,
                // so kill_on_drop would never run
                if let Some(state) = app.try_state::<std::sync::Arc<crate::server::ServerState>>() {
                    let _ = crate::server::stop(state.inner().clone());
                }
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            // left click shows the window (appindicator ignores this on
            // some desktops; the menu item always works)
            if let TrayIconEvent::Click {
                button: tauri::tray::MouseButton::Left,
                button_state: tauri::tray::MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

fn show_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.set_focus();
    }
}