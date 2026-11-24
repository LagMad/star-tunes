//! Folders the app reads and writes.

use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// The folder that holds Music, Downloads and so on: your user folder on Windows. On Android it is the
/// app's private folder, the one place an app can always use without asking for storage access.
#[cfg(windows)]
pub(crate) fn user_folder() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
}

#[cfg(not(windows))]
static USER_FOLDER: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

#[cfg(not(windows))]
pub(crate) fn user_folder() -> Option<PathBuf> {
    USER_FOLDER.get().cloned()
}

/// Android has no environment variable for it, so the app asks Tauri once at startup.
#[cfg(not(windows))]
pub(crate) fn init(app: &AppHandle) {
    if let Ok(dir) = app_data(app) {
        let _ = USER_FOLDER.set(dir);
    }
}

/// Where downloaded songs and videos are saved: `%USERPROFILE%\Music\Star Tunes`.
pub(crate) fn library_path() -> Result<PathBuf, String> {
    let profile = user_folder().ok_or("Can't find your user folder.")?;
    let dir = profile.join("Music").join("Star Tunes");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

pub(crate) fn app_data(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}
