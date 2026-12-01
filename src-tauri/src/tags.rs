//! What song files say about themselves (artist, length, cover picture, and the rest for Browse's preview).
//! Also the background picture picked in Settings.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::MimeType;
use lofty::tag::{Accessor, ItemKey};
use serde::Serialize;
use tauri::AppHandle;

use crate::paths;

/// Open a song by what's inside it, not by its extension: some downloaders (SHAREit's "(128K).mp3" files, for one)
/// save AAC audio under an .mp3 name, and reading those as MP3 fails ("failed to parse MPEG file").
fn open_song(path: &Path) -> Result<lofty::file::TaggedFile, String> {
    lofty::probe::Probe::open(path)
        .and_then(|probe| Ok(probe.guess_file_type()?))
        .and_then(|probe| probe.read())
        .map_err(|e| e.to_string())
}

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
    let Ok(file) = open_song(path) else {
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

/// Everything a song file says about itself, for Browse's preview pane. Anything missing stays empty.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Details {
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    album_artist: Option<String>,
    genre: Option<String>,
    year: Option<u16>,
    track: Option<u32>,
    track_total: Option<u32>,
    disc: Option<u32>,
    disc_total: Option<u32>,
    comment: Option<String>,
    /// Length in seconds (0 if unknown).
    duration: u64,
    /// Kilobits per second.
    bitrate: Option<u32>,
    /// Hz.
    sample_rate: Option<u32>,
    bit_depth: Option<u8>,
    channels: Option<u8>,
    /// Same as in `Tags`: the .jpg beside the song, or its own cover.
    art: Option<String>,
}

/// All the details of one song, read when it is selected in Browse.
#[tauri::command]
pub async fn song_details(app: AppHandle, path: String) -> Result<Details, String> {
    let art_dir = paths::app_data(&app)?.join("art");
    tauri::async_runtime::spawn_blocking(move || read_details(Path::new(&path), &art_dir))
        .await
        .map_err(|e| e.to_string())
}

fn read_details(path: &Path, art_dir: &Path) -> Details {
    // The light reader already finds the picture and the length the same way the lists do.
    let basic = read_one(path, art_dir);
    let mut out = Details { duration: basic.duration, artist: basic.artist, art: basic.art, ..Details::default() };
    let Ok(file) = open_song(path) else {
        return out;
    };
    let props = file.properties();
    out.bitrate = props.audio_bitrate().or(props.overall_bitrate());
    out.sample_rate = props.sample_rate();
    out.bit_depth = props.bit_depth();
    out.channels = props.channels();
    let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) else {
        return out;
    };
    let text = |value: Option<std::borrow::Cow<'_, str>>| value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    out.title = text(tag.title());
    out.album = text(tag.album());
    out.album_artist = text(tag.get_string(ItemKey::AlbumArtist).map(Into::into));
    out.genre = text(tag.genre());
    out.comment = text(tag.comment());
    out.year = tag.date().map(|d| d.year);
    out.track = tag.track();
    out.track_total = tag.track_total();
    out.disc = tag.disk();
    out.disc_total = tag.disk_total();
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
    format!("{}.{ext}", cache_stem(song, modified))
}

/// A name for something made from a file and kept in the app's cache (a cover, a video's sound): a hash of
/// the file's path and when it last changed, so a changed file gets a fresh copy instead of the old one.
pub(crate) fn cache_stem(file: &Path, modified: Option<SystemTime>) -> String {
    let mut h = DefaultHasher::new();
    file.to_string_lossy().to_lowercase().hash(&mut h);
    modified.and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).hash(&mut h);
    format!("{:016x}", h.finish())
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

/// The kinds of file the player can open (the same lists as player/media.ts).
const MEDIA_EXTENSIONS: [&str; 11] = ["mp3", "flac", "ogg", "opus", "m4a", "aac", "wav", "weba", "mp4", "webm", "m4v"];

fn is_media(path: &Path) -> bool {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .is_some_and(|e| MEDIA_EXTENSIONS.contains(&e.as_str()))
}

/// One song in the Library, in the same shape as a song from the phone's own index (see Songs.svelte).
#[derive(Serialize, Debug, PartialEq)]
pub struct LibrarySong {
    path: String,
    title: String,
    artist: Option<String>,
    /// Length in seconds (0 if unknown).
    duration: u64,
    /// The .jpg saved next to it, if any.
    thumb: Option<String>,
}

/// Every song and video in the Library, its folders included. On a phone the Library is in the app's
/// private folder, which Android's song index never sees, so All Songs adds these to its list itself.
#[tauri::command]
pub async fn library_songs() -> Result<Vec<LibrarySong>, String> {
    let root = paths::library_path()?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut found = Vec::new();
        collect_songs(&root, &mut found);
        found
    })
    .await
    .map_err(|e| e.to_string())
}

/// Walk `dir` and its folders for media files. Hidden folders (a download still in progress) are skipped.
fn collect_songs(dir: &Path, out: &mut Vec<LibrarySong>) {
    let Ok(items) = std::fs::read_dir(dir) else { return };
    for item in items.flatten() {
        let path = item.path();
        if item.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if path.is_dir() {
            collect_songs(&path, out);
        } else if is_media(&path) {
            out.push(library_song(&path));
        }
    }
}

fn library_song(path: &Path) -> LibrarySong {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let beside = path.with_extension("jpg");
    let mut song = LibrarySong {
        path: path.to_string_lossy().into_owned(),
        title: stem,
        artist: None,
        duration: 0,
        thumb: beside.is_file().then(|| beside.to_string_lossy().into_owned()),
    };
    if let Ok(file) = open_song(path) {
        song.duration = file.properties().duration().as_secs();
        if let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) {
            song.artist = tag.artist().map(|a| a.trim().to_string()).filter(|a| !a.is_empty());
        }
    }
    song
}

/// The title and artist a song file's tags hold (downloads from YouTube hold the video's title and channel).
pub(crate) fn title_and_artist(path: &Path) -> (Option<String>, Option<String>) {
    let Ok(file) = open_song(path) else { return (None, None) };
    let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) else { return (None, None) };
    let clean = |s: Option<std::borrow::Cow<'_, str>>| s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    (clean(tag.title()), clean(tag.artist()))
}

/// What the phone says when a file outside the Library can't be changed. The app recognizes it and offers to turn on
/// "All files access" (see `request_all_files`), so keep the words in step with `needsAllFiles` in library/allFiles.ts.
pub(crate) const NO_ACCESS: &str = "Android doesn't let Star Tunes change files outside its Library without All files access.";

/// The error for a file or folder that can't be changed: `NO_ACCESS` on a phone when it's a matter of permission.
pub(crate) fn change_error(e: &std::io::Error) -> String {
    if cfg!(target_os = "android") && e.kind() == std::io::ErrorKind::PermissionDenied {
        NO_ACCESS.to_string()
    } else {
        e.to_string()
    }
}

/// Fail early and clearly when a song can't be changed, instead of with the tag library's vague "failed to write".
fn check_writable(path: &Path) -> Result<(), String> {
    std::fs::OpenOptions::new().append(true).open(path).map(|_| ()).map_err(|e| change_error(&e))
}

/// Write a song's name into its file's tags: title and artist, and album and year when known.
/// The rest of the tags (the cover picture included) stay as they are.
pub(crate) fn write_name(path: &Path, name: &crate::titles::SongName) -> Result<(), String> {
    use lofty::config::WriteOptions;
    use lofty::tag::{Tag, TagExt};
    check_writable(path)?;
    let mut file = open_song(path).map_err(|e| format!("Couldn't read the song's tags: {e}"))?;
    if file.primary_tag().is_none() {
        let kind = file.primary_tag_type();
        file.insert_tag(Tag::new(kind));
    }
    let tag = file.primary_tag_mut().ok_or("This file can't hold tags.")?;
    tag.set_title(name.title.clone());
    match &name.artist {
        Some(artist) => tag.set_artist(artist.clone()),
        None => tag.remove_artist(),
    }
    if let Some(album) = &name.album {
        tag.set_album(album.clone());
    }
    if let Some(year) = name.year.and_then(|y| u16::try_from(y).ok()) {
        tag.set_date(lofty::tag::items::Timestamp { year, ..Default::default() });
    }
    tag.save_to_path(path, WriteOptions::default()).map_err(|e| format!("Couldn't save the song's tags: {e}"))
}

/// A song's details as edited by hand (Edit details). An empty field is removed from the file.
#[derive(serde::Deserialize, Debug, Default)]
pub struct SongEdit {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub year: Option<u16>,
    pub track: Option<u32>,
}

/// Write hand-edited details into a song file's tags. The cover picture and anything not edited stay.
pub(crate) fn write_edit(path: &Path, edit: &SongEdit) -> Result<(), String> {
    use lofty::config::WriteOptions;
    use lofty::tag::{Tag, TagExt};
    check_writable(path)?;
    let mut file = open_song(path).map_err(|e| format!("Couldn't read the song's tags: {e}"))?;
    if file.primary_tag().is_none() {
        let kind = file.primary_tag_type();
        file.insert_tag(Tag::new(kind));
    }
    let tag = file.primary_tag_mut().ok_or("This file can't hold tags.")?;
    let given = |v: &Option<String>| v.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    tag.set_title(edit.title.trim().to_string());
    match given(&edit.artist) {
        Some(v) => tag.set_artist(v),
        None => tag.remove_artist(),
    }
    match given(&edit.album) {
        Some(v) => tag.set_album(v),
        None => tag.remove_album(),
    }
    match given(&edit.album_artist) {
        Some(v) => {
            tag.insert_text(ItemKey::AlbumArtist, v);
        }
        None => tag.remove_key(ItemKey::AlbumArtist),
    }
    match given(&edit.genre) {
        Some(v) => tag.set_genre(v),
        None => tag.remove_genre(),
    }
    match edit.year {
        Some(year) => tag.set_date(lofty::tag::items::Timestamp { year, ..Default::default() }),
        None => tag.remove_date(),
    }
    match edit.track {
        Some(n) => tag.set_track(n),
        None => tag.remove_track(),
    }
    tag.save_to_path(path, WriteOptions::default()).map_err(|e| format!("Couldn't save the song's tags: {e}"))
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
        assert_eq!(read_details(&dir.join("does-not-exist.mp3"), &dir), Details::default());
    }

    #[test]
    fn library_walk_finds_songs_in_folders_but_not_pictures_or_hidden_ones() {
        let root = std::env::temp_dir().join(format!("st-lib-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Playlist")).unwrap();
        std::fs::create_dir_all(root.join(".downloading-1")).unwrap();
        for f in ["A.mp3", "A.jpg", "Playlist/B.MP4", ".downloading-1/C.mp3", "notes.txt"] {
            std::fs::write(root.join(f), b"").unwrap();
        }
        let mut found = Vec::new();
        collect_songs(&root, &mut found);
        let mut titles: Vec<_> = found.iter().map(|s| s.title.as_str()).collect();
        titles.sort();
        assert_eq!(titles, ["A", "B"]);
        let a = found.iter().find(|s| s.title == "A").unwrap();
        assert!(a.thumb.as_deref().is_some_and(|t| t.ends_with("A.jpg")));
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// Writes real files: `TAGTEST_DIR` must hold song.mp3 and video.mp4. Run by hand with `cargo test tag_roundtrip -- --ignored`.
#[cfg(test)]
mod tag_roundtrip {
    #[test]
    #[ignore = "needs sample files"]
    fn tag_roundtrip() {
        let dir = std::path::PathBuf::from(std::env::var("TAGTEST_DIR").unwrap());
        for file in ["song.mp3", "video.mp4"] {
            let path = dir.join(file);
            println!("before {file}: {:?}", super::title_and_artist(&path));
            let name = crate::titles::SongName { title: "Lay Me Down".into(), artist: Some("Sam Smith".into()), album: Some("In the Lonely Hour".into()), year: Some(2014), sure: true };
            super::write_name(&path, &name).unwrap();
            assert_eq!(super::title_and_artist(&path), (Some("Lay Me Down".into()), Some("Sam Smith".into())));
            println!("after  {file}: {:?}", super::title_and_artist(&path));
            let edit = super::SongEdit { title: "Stay With Me".into(), artist: Some("Sam Smith".into()), album: Some("In the Lonely Hour".into()), genre: Some("Soul".into()), year: Some(2014), track: Some(3), ..Default::default() };
            super::write_edit(&path, &edit).unwrap();
            let d = super::read_details(&path, &dir);
            assert_eq!((d.title.as_deref(), d.album.as_deref(), d.genre.as_deref(), d.year, d.track), (Some("Stay With Me"), Some("In the Lonely Hour"), Some("Soul"), Some(2014), Some(3)));
            println!("edited {file}: {:?}", (d.title, d.artist, d.album, d.genre, d.year, d.track));
        }
    }
}

/// Reads and edits an AAC file saved under an .mp3 name. `MISNAMED_SONG` is its path; run by hand with
/// `cargo test misnamed -- --ignored --nocapture`.
#[cfg(test)]
mod misnamed {
    #[test]
    #[ignore = "needs a sample file"]
    fn misnamed_song_is_read_and_edited_by_its_content() {
        let path = std::path::PathBuf::from(std::env::var("MISNAMED_SONG").unwrap());
        println!("before: {:?}", super::title_and_artist(&path));
        let edit = super::SongEdit { title: "Unwritten".into(), artist: Some("Natasha Bedingfield".into()), ..Default::default() };
        super::write_edit(&path, &edit).unwrap();
        assert_eq!(super::title_and_artist(&path), (Some("Unwritten".into()), Some("Natasha Bedingfield".into())));
        println!("after: {:?}", super::title_and_artist(&path));
    }
}
