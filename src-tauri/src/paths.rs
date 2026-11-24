//! Folders the app reads and writes.

use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// Where downloaded songs and videos are saved: `%USERPROFILE%\Music\Star Tunes`.
pub(crate) fn library_path() -> Result<PathBuf, String> {
    let profile = std::env::var_os("USERPROFILE").ok_or("Can't find your user folder.")?;
    let dir = PathBuf::from(profile).join("Music").join("Star Tunes");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

pub(crate) fn app_data(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}
