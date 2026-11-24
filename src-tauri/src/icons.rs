//! Custom icons: any image can become an item's icon in Browse.

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::AppHandle;

use crate::paths::app_data;
use crate::tools::ffmpeg_image;

/// Custom icons are remembered in `icons.json` (item path, lowercased -> icon image path).
pub(crate) fn load_icons(app: &AppHandle) -> HashMap<String, String> {
    app_data(app)
        .ok()
        .and_then(|d| std::fs::read_to_string(d.join("icons.json")).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub(crate) fn save_icons(app: &AppHandle, icons: &HashMap<String, String>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(icons).map_err(|e| e.to_string())?;
    std::fs::write(app_data(app)?.join("icons.json"), text).map_err(|e| e.to_string())
}

pub(crate) fn icon_key(path: &str) -> String {
    path.to_lowercase()
}

#[tauri::command]
pub async fn get_custom_icons(app: AppHandle) -> HashMap<String, String> {
    load_icons(&app)
}

/// Give a file or folder its own icon from any image: cropped square, scaled to 32x32.
/// Returns the saved icon's path.
#[tauri::command]
pub async fn set_custom_icon(app: AppHandle, path: String, image_path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = app_data(&app)?.join("icons");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let out = dir.join(format!("{stamp}.png"));
        ffmpeg_image(&image_path, &out, &["-vf", "crop='min(iw,ih)':'min(iw,ih)',scale=32:32:flags=area"])?;

        let mut icons = load_icons(&app);
        if let Some(old) = icons.insert(icon_key(&path), out.to_string_lossy().into_owned()) {
            let _ = std::fs::remove_file(old);
        }
        save_icons(&app, &icons)?;
        Ok(out.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn clear_custom_icon(app: AppHandle, path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut icons = load_icons(&app);
        if let Some(old) = icons.remove(&icon_key(&path)) {
            let _ = std::fs::remove_file(old);
            save_icons(&app, &icons)?;
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}
