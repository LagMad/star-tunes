//! The phone's version of shell.rs: no tray and no start-with-Windows, so these do (almost) nothing.
//! The frontend calls the same commands everywhere, so they still have to exist.

use tauri::{AppHandle, Window, WindowEvent};

#[derive(Default)]
pub struct RunInBackground;

#[tauri::command]
pub fn close_app(app: AppHandle) {
    app.exit(0);
}

pub fn on_window_event(_window: &Window, _event: &WindowEvent) {}

#[tauri::command]
pub fn set_run_in_background(_enabled: bool) -> Result<(), String> {
    Ok(())
}

#[tauri::command]
pub fn set_open_on_startup(_enabled: bool) -> Result<(), String> {
    Ok(())
}
