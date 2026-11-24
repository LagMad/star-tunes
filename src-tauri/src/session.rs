//! The saved session: queue, volume, window layout and so on.

use tauri::AppHandle;

use crate::paths::app_data;

/// The saved session (queue, last folder, shuffle...) as the JSON text the UI wrote, if any.
#[tauri::command]
pub async fn load_session(app: AppHandle) -> Option<String> {
    std::fs::read_to_string(app_data(&app).ok()?.join("session.json")).ok()
}

#[tauri::command]
pub async fn save_session(app: AppHandle, json: String) -> Result<(), String> {
    let dir = app_data(&app)?;
    // Write to a temp file and swap it in, so closing the app mid-save can't leave a broken file.
    let tmp = dir.join("session.json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, dir.join("session.json")).map_err(|e| e.to_string())
}
