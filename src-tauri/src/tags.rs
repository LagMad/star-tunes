//! What song files say about themselves (artist, length, cover picture), for the song lists' views.
//! Also the background picture picked in Settings.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::MimeType;
use lofty::tag::Accessor;
use serde::Serialize;
use tauri::AppHandle;

use crate::paths;

/// One song's details. Anything the file doesn't say stays empty.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Tags {
    artist: Option<String>,
    /// Length in seconds (0 if unknown).
    duration: u64,
    /// A picture file for the song: the .jpg saved next to it, or its cover copied out of the file.
    art: Option<String>,
}

/// Details for each of `paths`, in the same order. A file that can't be read just gets empty details,
/// so one broken song never spoils the whole list.
#[tauri::command]
pub async fn read_tags(app: AppHandle, paths: Vec<String>) -> Result<Vec<Tags>, String> {
    let art_dir = paths::app_data(&app)?.join("art");
    tauri::async_runtime::spawn_blocking(move || paths.iter().map(|p| read_one(Path::new(p), &art_dir)).collect())
        .await
        .map_err(|e| e.to_string())
}

fn read_one(path: &Path, art_dir: &Path) -> Tags {
    let mut out = Tags::default();
    // A picture next to the song (downloads, "Change thumbnail") wins over the one inside the file.
    let beside = path.with_extension("jpg");
    if beside.is_file() {
        out.art = Some(beside.to_string_lossy().into_owned());
    }
    let Ok(file) = lofty::read_from_path(path) else {
        return out;
    };
    out.duration = file.properties().duration().as_secs();
    let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) else {
        return out;
    };
    out.artist = tag.artist().map(|a| a.trim().to_string()).filter(|a| !a.is_empty());
    if out.art.is_none() {
        if let Some(picture) = tag.pictures().first() {
            let ext = if picture.mime_type() == Some(&MimeType::Png) { "png" } else { "jpg" };
            out.art = cached_art(path, picture.data(), ext, art_dir);
        }
    }
    out
}

/// Copy a cover picture out of a song into the app's art folder (once), and return where it is.
fn cached_art(song: &Path, data: &[u8], ext: &str, art_dir: &Path) -> Option<String> {
    let modified = std::fs::metadata(song).and_then(|m| m.modified()).ok();
    let dest = art_dir.join(art_file_name(song, modified, ext));
    if !dest.is_file() {
        std::fs::create_dir_all(art_dir).ok()?;
        // Write to a temp name first, so a half-written picture is never shown.
        let tmp = dest.with_extension("tmp");
        std::fs::write(&tmp, data).ok()?;
        std::fs::rename(&tmp, &dest).ok()?;
    }
    Some(dest.to_string_lossy().into_owned())
}

/// The cached cover's file name: a hash of the song's path and when it last changed, so editing the
/// song's tags gives it a fresh picture instead of the old one.
fn art_file_name(song: &Path, modified: Option<SystemTime>, ext: &str) -> String {
    let mut h = DefaultHasher::new();
    song.to_string_lossy().to_lowercase().hash(&mut h);
    modified.and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).hash(&mut h);
    format!("{:016x}.{ext}", h.finish())
}

/// Save a picture picked in Settings (its bytes are the request body; the `x-ext` header says its type)
/// as the background, and return its path. A browser's file picker never says where the file really is
/// (on a phone it's not even a normal file), so the app keeps its own copy, replacing the previous one.
#[tauri::command]
pub async fn save_background(app: AppHandle, request: tauri::ipc::Request<'_>) -> Result<String, String> {
    // On Windows the bytes arrive as they are. Android's WebView can't hand a request body to the app,
    // so there Tauri sends the call as JSON and the bytes come as a list of numbers.
    let bytes: Vec<u8> = match request.body() {
        tauri::ipc::InvokeBody::Raw(raw) => raw.clone(),
        tauri::ipc::InvokeBody::Json(json) => serde_json::from_value(json.clone()).map_err(|_| "No picture was sent.".to_string())?,
    };
    let ext = request
        .headers()
        .get("x-ext")
        .and_then(|v| v.to_str().ok())
        .map(clean_ext)
        .unwrap_or_else(|| "jpg".to_string());
    let dir = paths::app_data(&app)?;
    // Our own earlier copies only; a background picked in Browse is the user's file and stays put.
    if let Ok(items) = std::fs::read_dir(&dir) {
        for item in items.flatten() {
            if item.file_name().to_string_lossy().starts_with("background-") {
                let _ = std::fs::remove_file(item.path());
            }
        }
    }
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    // A new name each time, so the page never shows the old picture from its cache.
    let dest: PathBuf = dir.join(format!("background-{nanos}.{ext}"));
    std::fs::write(&dest, &bytes).map_err(|e| format!("Couldn't save the picture: {e}"))?;
    Ok(dest.to_string_lossy().into_owned())
}

/// Only plain letters and digits from the picked file's extension (it ends up in a file name).
fn clean_ext(ext: &str) -> String {
    let clean: String = ext.chars().filter(|c| c.is_ascii_alphanumeric()).take(5).collect::<String>().to_lowercase();
    if clean.is_empty() { "jpg".to_string() } else { clean }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn art_name_changes_with_the_song_but_not_with_case() {
        let t = UNIX_EPOCH + Duration::from_secs(1000);
        let a = art_file_name(Path::new("C:\\Music\\Song.mp3"), Some(t), "jpg");
        assert_eq!(a, art_file_name(Path::new("c:\\music\\song.mp3"), Some(t), "jpg"));
        assert_ne!(a, art_file_name(Path::new("C:\\Music\\Other.mp3"), Some(t), "jpg"));
        assert_ne!(a, art_file_name(Path::new("C:\\Music\\Song.mp3"), Some(t + Duration::from_secs(1)), "jpg"));
        assert!(art_file_name(Path::new("x.flac"), None, "png").ends_with(".png"));
    }

    #[test]
    fn picked_extension_is_made_safe() {
        assert_eq!(clean_ext("PNG"), "png");
        assert_eq!(clean_ext("../x"), "x");
        assert_eq!(clean_ext(""), "jpg");
    }

    #[test]
    fn unreadable_song_gets_empty_details() {
        let dir = std::env::temp_dir();
        assert_eq!(read_one(&dir.join("does-not-exist.mp3"), &dir), Tags::default());
    }
}
