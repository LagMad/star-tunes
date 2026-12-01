//! Browsing and changing files: the explorer's drives, folders, rename, delete and thumbnails.

use serde::Serialize;
#[cfg(windows)]
use std::os::windows::fs::MetadataExt;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::Command;
use std::time::UNIX_EPOCH;
use tauri::AppHandle;

use crate::icons::{icon_key, load_icons, save_icons};
use crate::names::clean_name;
use crate::paths::library_path;
#[cfg(windows)]
use crate::paths::user_folder;
use crate::tools::ffmpeg_image;

#[cfg(windows)]
const ATTR_HIDDEN: u32 = 0x2;
#[cfg(windows)]
const ATTR_SYSTEM: u32 = 0x4;

/// Files Windows marks hidden or system, or (elsewhere) whose name starts with a dot.
#[cfg(windows)]
fn is_hidden(item: &std::fs::DirEntry, meta: &std::fs::Metadata) -> bool {
    let _ = item;
    meta.file_attributes() & (ATTR_HIDDEN | ATTR_SYSTEM) != 0
}

#[cfg(not(windows))]
fn is_hidden(item: &std::fs::DirEntry, _meta: &std::fs::Metadata) -> bool {
    item.file_name().to_string_lossy().starts_with('.')
}

/// One row in the file explorer. Sent to the frontend as JSON.
#[derive(Serialize)]
pub struct Entry {
    name: String,
    path: String,
    is_dir: bool,
    size: u64,
    ext: String,
    /// Seconds since the Unix epoch (0 if unknown).
    modified: u64,
}

/// A shortcut shown in the explorer sidebar (Music, Downloads, ...).
#[derive(Serialize)]
pub struct Place {
    name: String,
    path: String,
}

/// Drive letters that currently exist, e.g. ["C:\\", "D:\\"]. Android has no drives (see `list_places`).
#[tauri::command]
pub async fn list_drives() -> Vec<String> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(|| {
            ('A'..='Z')
                .map(|c| format!("{c}:\\"))
                .filter(|p| Path::new(p).exists())
                .collect()
        })
        .await
        .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Where the well-known folders live, and which ones to show.
#[cfg(windows)]
fn known_places() -> (Option<PathBuf>, [&'static str; 5]) {
    (user_folder(), ["Music", "Downloads", "Videos", "Documents", "Desktop"])
}

/// On a phone `profile` is the whole shared storage, and these are the folders in it that need the storage permission to open.
#[cfg(not(windows))]
fn known_places() -> (Option<PathBuf>, [&'static str; 5]) {
    (Some(PathBuf::from("/storage/emulated/0")), ["Music", "Download", "Movies", "Pictures", "Documents"])
}

/// Sidebar shortcuts: your offline library first, then well-known folders that exist on disk.
/// On a phone these are also the top level of Browse.
#[tauri::command]
pub async fn list_places() -> Vec<Place> {
    let (Some(profile), names) = known_places() else {
        return Vec::new();
    };
    let library = library_path().ok().map(|path| Place {
        name: "Library".to_string(),
        path: path.to_string_lossy().into_owned(),
    });
    let known = names
        .into_iter()
        .filter_map(|name| {
            let path = profile.join(name);
            path.is_dir().then(|| Place {
                name: name.to_string(),
                path: path.to_string_lossy().into_owned(),
            })
        });
    // Apps like SHAREit and WhatsApp keep music in folders of their own, so a phone also gets the whole storage.
    let phone = cfg!(not(windows)).then(|| Place { name: "Phone".to_string(), path: profile.to_string_lossy().into_owned() });
    library.into_iter().chain(phone).chain(known).collect()
}

/// List one folder: folders first, then files, each sorted by name.
/// Hidden/system entries and entries we can't read are skipped instead of failing the listing.
#[tauri::command]
pub async fn list_dir(path: String) -> Result<Vec<Entry>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let read = std::fs::read_dir(&path).map_err(|e| e.to_string())?;
        let mut entries: Vec<Entry> = read
            .flatten()
            .filter_map(|item| {
                let meta = item.metadata().ok()?;
                if is_hidden(&item, &meta) {
                    return None;
                }
                let file_path = item.path();
                let modified = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs());
                Some(Entry {
                    name: item.file_name().to_string_lossy().into_owned(),
                    path: file_path.to_string_lossy().into_owned(),
                    is_dir: meta.is_dir(),
                    size: if meta.is_dir() { 0 } else { meta.len() },
                    ext: file_path
                        .extension()
                        .map(|e| e.to_string_lossy().to_lowercase())
                        .unwrap_or_default(),
                    modified,
                })
            })
            .collect();
        entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(entries)
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---- Right-click menu: rename, delete, new folder, thumbnails ----

/// Rename a file or folder. `sibling` is the song's thumbnail, which is renamed along with it.
/// Returns the new path.
#[tauri::command]
pub async fn rename_path(app: AppHandle, path: String, new_name: String, sibling: Option<String>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let name = clean_name(&new_name)?;
        let old = PathBuf::from(&path);
        let dir = old.parent().ok_or("This item can't be renamed.")?.to_path_buf();
        let new = dir.join(&name);
        if new == old {
            return Ok(path);
        }
        // Changing only the capitalization is fine; anything else that already exists is not.
        let same_file = new.to_string_lossy().eq_ignore_ascii_case(&old.to_string_lossy());
        if new.exists() && !same_file {
            return Err(format!("\"{name}\" already exists here."));
        }
        std::fs::rename(&old, &new).map_err(|e| crate::tags::change_error(&e))?;

        if let Some(thumb) = sibling.map(PathBuf::from).filter(|t| t.exists()) {
            let stem = Path::new(&name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let new_thumb = dir.join(format!("{stem}.jpg"));
            if !new_thumb.exists() {
                let _ = std::fs::rename(&thumb, &new_thumb);
            }
        }

        let new_str = new.to_string_lossy().into_owned();
        let mut icons = load_icons(&app);
        if let Some(icon) = icons.remove(&icon_key(&path)) {
            icons.insert(icon_key(&new_str), icon);
            let _ = save_icons(&app, &icons);
        }
        Ok(new_str)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Move items to the Recycle Bin, so they can be restored from Windows. A phone has no Recycle Bin, so there they
/// are deleted for good (the app's delete dialog says so first).
#[tauri::command]
pub async fn delete_paths(app: AppHandle, paths: Vec<String>) -> Result<(), String> {
    let gone = paths.clone();
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let items: Vec<PathBuf> = paths.iter().map(PathBuf::from).filter(|p| p.exists()).collect();
        if items.iter().any(|p| p.parent().is_none()) {
            return Err("Drives can't be deleted.".to_string());
        }
        #[cfg(windows)]
        trash::delete_all(&items).map_err(|e| e.to_string())?;
        #[cfg(not(windows))]
        for item in &items {
            let gone = if item.is_dir() { std::fs::remove_dir_all(item) } else { std::fs::remove_file(item) };
            // Outside the Library, Android allows it only with "All files access".
            gone.map_err(|e| crate::tags::change_error(&e))?;
        }

        let mut icons = load_icons(&app);
        let before = icons.len();
        for p in &paths {
            icons.remove(&icon_key(p));
        }
        if icons.len() != before {
            let _ = save_icons(&app, &icons);
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;
    // On a phone, All songs (Android's index) forgets them too.
    crate::native::rescan(&handle, gone).await;
    Ok(())
}

#[tauri::command]
pub async fn make_dir(parent: String, name: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = PathBuf::from(parent).join(clean_name(&name)?);
        if dir.exists() {
            return Err("That name already exists here.".to_string());
        }
        std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
        Ok(dir.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Open the normal Windows Explorer with the item selected.
#[tauri::command]
pub async fn reveal_in_explorer(path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        // explorer.exe reports failure even when it works, so only a failure to launch is an error.
        Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{path}\""))
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("There is no file manager to show this in.".to_string())
    }
}

/// Use any image as a song's thumbnail: saved as a .jpg next to the file. Returns its path.
#[tauri::command]
pub async fn set_thumbnail(media_path: String, image_path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let media = PathBuf::from(&media_path);
        let dest = media.with_extension("jpg");
        if Path::new(&image_path) == dest {
            return Ok(dest.to_string_lossy().into_owned());
        }
        // Convert via a temp file so a failed conversion never destroys the existing thumbnail.
        let stem = media.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let tmp = media.with_file_name(format!("{stem}.tmp.jpg"));
        ffmpeg_image(&image_path, &tmp, &["-q:v", "2"])?;
        std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
        Ok(dest.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}
