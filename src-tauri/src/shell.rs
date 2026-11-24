//! How the app lives in Windows: closing to the tray, and starting with Windows.

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Window, WindowEvent};
use tauri_plugin_autostart::ManagerExt;

const TRAY_ID: &str = "star-tunes";

/// Whether closing the window should hide the app instead of quitting. Set from the Settings window.
#[derive(Default)]
pub struct RunInBackground(AtomicBool);

fn wanted(app: &AppHandle) -> bool {
    app.state::<RunInBackground>().0.load(Ordering::Relaxed)
}

/// Hide the player and every pop-out window. They keep running, so the music keeps playing.
fn hide_all(app: &AppHandle) {
    for window in app.webview_windows().values() {
        let _ = window.hide();
    }
}

fn show_all(app: &AppHandle) {
    for (label, window) in app.webview_windows() {
        let _ = window.show();
        if label == "main" {
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show Star Tunes", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;

    let mut tray = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Star Tunes")
        .menu(&menu)
        .show_menu_on_left_click(false) // a left click shows the app; the menu is for the right click
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_all(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_all(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// The X button of the player: hide to the tray when running in the background, otherwise quit.
#[tauri::command]
pub fn close_app(app: AppHandle) {
    if wanted(&app) {
        hide_all(&app);
    } else {
        app.exit(0);
    }
}

/// Alt+F4 and the taskbar's Close take the same road as the X button.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        let app = window.app_handle();
        if window.label() == "main" && wanted(app) {
            api.prevent_close();
            hide_all(app);
        }
    }
}

/// Turn "run in background" on or off. The tray icon exists only while it is on.
#[tauri::command]
pub fn set_run_in_background(app: AppHandle, enabled: bool) -> Result<(), String> {
    app.state::<RunInBackground>().0.store(enabled, Ordering::Relaxed);
    if enabled {
        if app.tray_by_id(TRAY_ID).is_none() {
            build_tray(&app).map_err(|e| e.to_string())?;
        }
    } else {
        let _ = app.remove_tray_by_id(TRAY_ID);
    }
    Ok(())
}

/// Add or remove the app from the programs Windows starts at sign-in (a per-user registry entry).
#[tauri::command]
pub fn set_open_on_startup(app: AppHandle, enabled: bool) -> Result<(), String> {
    let launcher = app.autolaunch();
    if launcher.is_enabled().map_err(|e| e.to_string())? == enabled {
        return Ok(());
    }
    let result = if enabled { launcher.enable() } else { launcher.disable() };
    result.map_err(|e| e.to_string())
}
