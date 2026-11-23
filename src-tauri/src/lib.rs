use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::os::windows::fs::MetadataExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

const ATTR_HIDDEN: u32 = 0x2;
const ATTR_SYSTEM: u32 = 0x4;
/// Stops a console window from flashing up every time we start yt-dlp.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// One row in the file explorer. Sent to the frontend as JSON.
#[derive(Serialize)]
struct Entry {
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
struct Place {
    name: String,
    path: String,
}

/// Drive letters that currently exist, e.g. ["C:\\", "D:\\"].
#[tauri::command]
async fn list_drives() -> Vec<String> {
    tauri::async_runtime::spawn_blocking(|| {
        ('A'..='Z')
            .map(|c| format!("{c}:\\"))
            .filter(|p| Path::new(p).exists())
            .collect()
    })
    .await
    .unwrap_or_default()
}

/// Where downloaded songs and videos are saved: `%USERPROFILE%\Music\Star Tunes`.
fn library_path() -> Result<PathBuf, String> {
    let profile = std::env::var_os("USERPROFILE").ok_or("Can't find your user folder.")?;
    let dir = PathBuf::from(profile).join("Music").join("Star Tunes");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// Sidebar shortcuts: your offline library first, then well-known folders that exist on disk.
#[tauri::command]
async fn list_places() -> Vec<Place> {
    let Some(profile) = std::env::var_os("USERPROFILE").map(PathBuf::from) else {
        return Vec::new();
    };
    let library = library_path().ok().map(|path| Place {
        name: "Library".to_string(),
        path: path.to_string_lossy().into_owned(),
    });
    let known = ["Music", "Downloads", "Videos", "Documents", "Desktop"]
        .into_iter()
        .filter_map(|name| {
            let path = profile.join(name);
            path.is_dir().then(|| Place {
                name: name.to_string(),
                path: path.to_string_lossy().into_owned(),
            })
        });
    library.into_iter().chain(known).collect()
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Audio,
    Video,
}

/// Progress messages streamed to the UI while a download runs.
/// Failures are returned as the command's `Err` instead.
#[derive(Clone, Serialize)]
#[serde(tag = "event", content = "data", rename_all = "camelCase")]
enum DownloadEvent {
    Title { title: String },
    Progress { percent: f32 },
    Processing,
    /// `thumbnail` is the .jpg saved next to the file, when there is one.
    Done { path: String, thumbnail: Option<String> },
}

/// yt-dlp and ffmpeg are bundled as sidecars and end up next to the app's own exe.
fn tool_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    exe.parent().map(Path::to_path_buf).ok_or_else(|| "Can't find the app folder.".to_string())
}

fn tool(name: &str) -> Result<PathBuf, String> {
    let path = tool_dir()?.join(format!("{name}.exe"));
    if path.exists() {
        Ok(path)
    } else {
        Err(format!("{name}.exe is missing from {}.", path.parent().unwrap_or(&path).display()))
    }
}

/// The last meaningful line of yt-dlp's error output, without the "ERROR:" prefix.
fn last_error(stderr: &str) -> String {
    let lines: Vec<&str> = stderr.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let line = lines.iter().rev().find(|l| l.starts_with("ERROR:")).or(lines.last());
    line.map_or("The download failed for an unknown reason.".to_string(), |l| {
        l.trim_start_matches("ERROR:").trim().to_string()
    })
}

/// Turn any text (e.g. a playlist title) into a safe single folder name.
fn sanitize_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    let cleaned: String = cleaned.trim().trim_end_matches('.').chars().take(80).collect();
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() { "Playlist".to_string() } else { cleaned }
}

/// A scratch folder for one download, inside the library so moving out of it is instant.
/// It is hidden while the download runs and deleted when dropped, whether the download worked or not.
struct Staging(PathBuf);

impl Staging {
    fn create(parent: &Path) -> Result<Self, String> {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let dir = parent.join(format!(".downloading-{nanos}"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        // Hidden, so Browse never shows it while the download runs.
        let _ = Command::new("attrib").arg("+h").arg(&dir).creation_flags(CREATE_NO_WINDOW).status();
        Ok(Staging(dir))
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A name for `stem` that no file in `dir` uses (with any of the extensions): "Song", then "Song (2)", ...
fn free_stem(dir: &Path, stem: &str, exts: &[&str]) -> String {
    let taken = |s: &str| exts.iter().any(|e| dir.join(format!("{s}.{e}")).exists());
    if !taken(stem) {
        return stem.to_string();
    }
    (2..)
        .map(|n| format!("{stem} ({n})"))
        .find(|s| !taken(s))
        .unwrap_or_else(|| stem.to_string())
}

fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::rename(from, to)
        .or_else(|_| std::fs::copy(from, to).and_then(|_| std::fs::remove_file(from)))
        .map_err(|e| e.to_string())
}

/// Move a finished download, and its thumbnail, into `dir` under a clean name. Returns the new path.
/// A clash with an existing song gets a number ("Song (2)"), so nothing is ever overwritten or skipped.
fn publish(media: &Path, dir: &Path) -> Result<PathBuf, String> {
    let stem = media
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .ok_or("The downloaded file has no name.")?;
    let ext = media.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    let thumb = media.with_extension("jpg");
    let has_thumb = ext != "jpg" && thumb.exists();

    let mut exts = vec![ext.as_str()];
    if has_thumb {
        exts.push("jpg"); // song and thumbnail must share one name
    }
    let name = free_stem(dir, &stem, &exts);
    let target = dir.join(if ext.is_empty() { name.clone() } else { format!("{name}.{ext}") });
    move_file(media, &target)?;
    if has_thumb {
        move_file(&thumb, &dir.join(format!("{name}.jpg")))?;
    }
    Ok(target)
}

fn run_download(url: &str, kind: Kind, folder: Option<&str>, on_event: &Channel<DownloadEvent>) -> Result<(), String> {
    let ytdlp = tool("yt-dlp")?;
    tool("ffmpeg")?;
    let ffmpeg_dir = tool_dir()?;
    let mut library = library_path()?;
    // Playlists are saved into their own folder inside the library.
    if let Some(folder) = folder {
        library = library.join(sanitize_name(folder));
        std::fs::create_dir_all(&library).map_err(|e| e.to_string())?;
    }
    // Download into a scratch folder first: the file only gets its final, clean name when it is moved into place.
    let staging = Staging::create(&library)?;

    let mut cmd = Command::new(ytdlp);
    cmd.args([
        // YouTube extraction needs a JavaScript runtime; yt-dlp doesn't pick Node by default.
        "--js-runtimes",
        "node",
        "--no-playlist",
        "--no-colors",
        "--newline",
        "--progress",
        "--no-simulate",
        "--progress-template",
        "download:PROG|%(progress._percent_str)s",
        "--print",
        "before_dl:TITLE|%(title)s",
        "--print",
        "after_move:DONE|%(filepath)s",
        "--embed-metadata",
        // Always keep the thumbnail as a .jpg next to the file (and embed it as cover art too).
        "--write-thumbnail",
        "--embed-thumbnail",
        "--convert-thumbnails",
        "jpg",
        "--windows-filenames",
        "-o",
        "%(title).150B.%(ext)s",
        "-P",
    ])
    .arg(&staging.0)
    .arg("--ffmpeg-location")
    .arg(&ffmpeg_dir);
    match kind {
        Kind::Audio => cmd.args([
            "-x",
            "--audio-format",
            "mp3",
            "--audio-quality",
            "0",
        ]),
        Kind::Video => cmd.args([
            "-f",
            // Prefer H.264 + AAC: it plays everywhere, unlike AV1 which needs a Windows codec add-on.
            "bv*[vcodec^=avc1]+ba[ext=m4a]/b[ext=mp4][vcodec^=avc1]/bv*+ba/b",
            "--merge-output-format",
            "mp4",
        ]),
    };
    // "--" ends option parsing, so the URL can never be read as a yt-dlp flag.
    cmd.arg("--")
        .arg(url)
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd.spawn().map_err(|e| format!("Couldn't start yt-dlp: {e}"))?;

    // Drain stderr on its own thread so a full pipe can never stall yt-dlp.
    let stderr = child.stderr.take();
    let stderr_thread = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(mut s) = stderr {
            let mut bytes = Vec::new();
            let _ = s.read_to_end(&mut bytes);
            text = String::from_utf8_lossy(&bytes).into_owned();
        }
        text
    });

    let mut done_path: Option<String> = None;
    let mut processing_sent = false;
    if let Some(stdout) = child.stdout.take() {
        let mut reader = BufReader::new(stdout);
        let mut buf = Vec::new();
        while reader.read_until(b'\n', &mut buf).map_or(false, |n| n > 0) {
            let line = String::from_utf8_lossy(&buf).trim().to_string();
            buf.clear();
            if let Some(title) = line.strip_prefix("TITLE|") {
                let _ = on_event.send(DownloadEvent::Title { title: title.to_string() });
            } else if let Some(p) = line.strip_prefix("PROG|") {
                if let Ok(percent) = p.trim().trim_end_matches('%').trim().parse::<f32>() {
                    let _ = on_event.send(DownloadEvent::Progress { percent });
                    if percent >= 100.0 && !processing_sent {
                        processing_sent = true;
                        let _ = on_event.send(DownloadEvent::Processing);
                    }
                }
            } else if let Some(path) = line.strip_prefix("DONE|") {
                done_path = Some(path.to_string());
            }
        }
    }

    let status = child.wait().map_err(|e| e.to_string())?;
    let stderr_text = stderr_thread.join().unwrap_or_default();
    if !status.success() {
        return Err(last_error(&stderr_text));
    }
    let downloaded = done_path.ok_or("The download finished, but yt-dlp didn't report the saved file.")?;
    let path = publish(Path::new(&downloaded), &library)?.to_string_lossy().into_owned();
    let thumb = Path::new(&path).with_extension("jpg");
    let thumbnail = thumb.exists().then(|| thumb.to_string_lossy().into_owned());
    let _ = on_event.send(DownloadEvent::Done { path, thumbnail });
    Ok(())
}

/// Download a video's audio (mp3) or video (mp4) into the library, streaming progress to the UI.
#[tauri::command]
async fn download(url: String, kind: Kind, folder: Option<String>, on_event: Channel<DownloadEvent>) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Only https links can be downloaded.".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || run_download(&url, kind, folder.as_deref(), &on_event))
        .await
        .map_err(|e| e.to_string())?
}

#[derive(Serialize, Debug, PartialEq)]
struct PlaylistEntry {
    id: String,
    title: String,
}

#[derive(Serialize, Debug, PartialEq)]
struct PlaylistInfo {
    title: String,
    entries: Vec<PlaylistEntry>,
}

/// Read the JSON that `yt-dlp --flat-playlist -J` prints. Private and deleted videos are dropped.
fn parse_playlist(json: &str) -> Result<PlaylistInfo, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("Couldn't read the playlist: {e}"))?;
    let title = v["title"].as_str().filter(|t| !t.is_empty()).unwrap_or("Playlist").to_string();
    let items = v["entries"].as_array().ok_or("That link isn't a playlist.")?;
    let entries: Vec<PlaylistEntry> = items
        .iter()
        .filter_map(|e| {
            let id = e["id"].as_str().filter(|id| id.len() == 11)?;
            let title = e["title"].as_str().unwrap_or("");
            if title.starts_with("[Private video]") || title.starts_with("[Deleted video]") {
                return None;
            }
            let title = if title.is_empty() { "YouTube video" } else { title };
            Some(PlaylistEntry { id: id.to_string(), title: title.to_string() })
        })
        .collect();
    if entries.is_empty() {
        return Err("That playlist has no playable videos.".to_string());
    }
    Ok(PlaylistInfo { title, entries })
}

/// List a playlist's videos (the first 300) without downloading anything.
#[tauri::command]
async fn playlist_info(url: String) -> Result<PlaylistInfo, String> {
    if !url.starts_with("https://") {
        return Err("Only https links are supported.".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let out = Command::new(tool("yt-dlp")?)
            .args(["--js-runtimes", "node", "--flat-playlist", "--playlist-end", "300", "--no-warnings", "-J", "--"])
            .arg(&url)
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .stdin(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Couldn't start yt-dlp: {e}"))?;
        if !out.status.success() {
            return Err(last_error(&String::from_utf8_lossy(&out.stderr)));
        }
        parse_playlist(&String::from_utf8_lossy(&out.stdout))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The saved session (queue, last folder, shuffle...) as the JSON text the UI wrote, if any.
#[tauri::command]
async fn load_session(app: AppHandle) -> Option<String> {
    std::fs::read_to_string(app_data(&app).ok()?.join("session.json")).ok()
}

#[tauri::command]
async fn save_session(app: AppHandle, json: String) -> Result<(), String> {
    let dir = app_data(&app)?;
    // Write to a temp file and swap it in, so closing the app mid-save can't leave a broken file.
    let tmp = dir.join("session.json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, dir.join("session.json")).map_err(|e| e.to_string())
}

/// Sites change often and break yt-dlp; this updates it in place. Returns yt-dlp's last status line.
#[tauri::command]
async fn update_ytdlp() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let out = Command::new(tool("yt-dlp")?)
            .arg("-U")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&out.stdout);
        let last = text.lines().map(str::trim).filter(|l| !l.is_empty()).last().unwrap_or("No update information.");
        if out.status.success() { Ok(last.to_string()) } else { Err(last_error(&String::from_utf8_lossy(&out.stderr))) }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// List one folder: folders first, then files, each sorted by name.
/// Hidden/system entries and entries we can't read are skipped instead of failing the listing.
#[tauri::command]
async fn list_dir(path: String) -> Result<Vec<Entry>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let read = std::fs::read_dir(&path).map_err(|e| e.to_string())?;
        let mut entries: Vec<Entry> = read
            .flatten()
            .filter_map(|item| {
                let meta = item.metadata().ok()?;
                if meta.file_attributes() & (ATTR_HIDDEN | ATTR_SYSTEM) != 0 {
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

// ---- Right-click menu: rename, delete, new folder, thumbnails, custom icons ----

/// Reject names Windows can't store, and anything that would escape the current folder.
fn clean_name(name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() || n == "." || n == ".." {
        return Err("Enter a name.".to_string());
    }
    if n.chars().any(|c| c.is_control() || "<>:\"/\\|?*".contains(c)) {
        return Err("Names can't contain < > : \" / \\ | ? *".to_string());
    }
    if n.ends_with('.') {
        return Err("Names can't end with a dot.".to_string());
    }
    Ok(n.to_string())
}

fn app_data(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// Custom icons are remembered in `icons.json` (item path, lowercased -> icon image path).
fn load_icons(app: &AppHandle) -> HashMap<String, String> {
    app_data(app)
        .ok()
        .and_then(|d| std::fs::read_to_string(d.join("icons.json")).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_icons(app: &AppHandle, icons: &HashMap<String, String>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(icons).map_err(|e| e.to_string())?;
    std::fs::write(app_data(app)?.join("icons.json"), text).map_err(|e| e.to_string())
}

fn icon_key(path: &str) -> String {
    path.to_lowercase()
}

/// Run ffmpeg on an image. Its own error output is long and cryptic, so failures get a plain message.
fn ffmpeg_image(input: &str, output: &Path, extra: &[&str]) -> Result<(), String> {
    let out = Command::new(tool("ffmpeg")?)
        .args(["-y", "-v", "error", "-i"])
        .arg(input)
        .args(["-frames:v", "1"])
        .args(extra)
        .arg(output)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err("That file couldn't be read as an image. Try a different picture.".to_string())
    }
}

/// Rename a file or folder. `sibling` is the song's thumbnail, which is renamed along with it.
/// Returns the new path.
#[tauri::command]
async fn rename_path(app: AppHandle, path: String, new_name: String, sibling: Option<String>) -> Result<String, String> {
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
        std::fs::rename(&old, &new).map_err(|e| e.to_string())?;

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

/// Move items to the Recycle Bin, so they can be restored from Windows.
#[tauri::command]
async fn delete_paths(app: AppHandle, paths: Vec<String>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let items: Vec<PathBuf> = paths.iter().map(PathBuf::from).filter(|p| p.exists()).collect();
        if items.iter().any(|p| p.parent().is_none()) {
            return Err("Drives can't be deleted.".to_string());
        }
        trash::delete_all(&items).map_err(|e| e.to_string())?;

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
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn make_dir(parent: String, name: String) -> Result<String, String> {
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
async fn reveal_in_explorer(path: String) -> Result<(), String> {
    // explorer.exe reports failure even when it works, so only a failure to launch is an error.
    Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{path}\""))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Use any image as a song's thumbnail: saved as a .jpg next to the file. Returns its path.
#[tauri::command]
async fn set_thumbnail(media_path: String, image_path: String) -> Result<String, String> {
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

#[tauri::command]
async fn get_custom_icons(app: AppHandle) -> HashMap<String, String> {
    load_icons(&app)
}

/// Give a file or folder its own icon from any image: cropped square, scaled to 32x32.
/// Returns the saved icon's path.
#[tauri::command]
async fn set_custom_icon(app: AppHandle, path: String, image_path: String) -> Result<String, String> {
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
async fn clear_custom_icon(app: AppHandle, path: String) -> Result<(), String> {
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

/// Quit the whole app, including any pop-out windows.
#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            list_drives,
            list_places,
            list_dir,
            download,
            update_ytdlp,
            playlist_info,
            load_session,
            save_session,
            rename_path,
            delete_paths,
            make_dir,
            reveal_in_explorer,
            set_thumbnail,
            get_custom_icons,
            set_custom_icon,
            clear_custom_icon,
            quit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_keeps_playable_videos_only() {
        let json = r#"{"title":"My mix","entries":[
            {"id":"dQw4w9WgXcQ","title":"Song A"},
            {"id":"aaaaaaaaaaa","title":"[Private video]"},
            {"id":"bbbbbbbbbbb","title":"[Deleted video]"},
            {"id":"short","title":"Bad id"},
            {"id":"jNQXAC9IVRw","title":null}
        ]}"#;
        let info = parse_playlist(json).unwrap();
        assert_eq!(info.title, "My mix");
        let titles: Vec<&str> = info.entries.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, ["Song A", "YouTube video"]);
    }

    #[test]
    fn playlist_errors_are_readable() {
        assert!(parse_playlist("not json").unwrap_err().contains("Couldn't read"));
        assert_eq!(parse_playlist(r#"{"title":"x"}"#).unwrap_err(), "That link isn't a playlist.");
        assert_eq!(parse_playlist(r#"{"entries":[]}"#).unwrap_err(), "That playlist has no playable videos.");
    }

    #[test]
    fn folder_names_are_made_safe() {
        assert_eq!(sanitize_name("Best of 2020: Rock/Pop?"), "Best of 2020_ Rock_Pop_");
        assert_eq!(sanitize_name("  ..  "), "Playlist");
        assert_eq!(sanitize_name(&"x".repeat(200)).len(), 80);
    }

    /// A throwaway folder for a test, deleted afterwards.
    struct TempDir(PathBuf);
    impl TempDir {
        fn new(tag: &str) -> Self {
            let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
            let dir = std::env::temp_dir().join(format!("star-tunes-test-{tag}-{}-{nanos}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn free_stem_adds_a_number_only_on_a_clash() {
        let t = TempDir::new("stem");
        assert_eq!(free_stem(&t.0, "Song", &["mp3", "jpg"]), "Song");
        std::fs::write(t.0.join("Song.mp3"), b"x").unwrap();
        assert_eq!(free_stem(&t.0, "Song", &["mp3", "jpg"]), "Song (2)");
        std::fs::write(t.0.join("Song (2).jpg"), b"x").unwrap(); // a taken thumbnail name counts too
        assert_eq!(free_stem(&t.0, "Song", &["mp3", "jpg"]), "Song (3)");
    }

    #[test]
    fn publish_uses_clean_names_and_never_overwrites() {
        let library = TempDir::new("lib");
        let stage = |tag: &str, body: &[u8], thumb: bool| {
            let s = TempDir::new(tag);
            std::fs::write(s.0.join("Mr. Brightside.mp3"), body).unwrap();
            if thumb {
                std::fs::write(s.0.join("Mr. Brightside.jpg"), b"img").unwrap();
            }
            s
        };
        let first = stage("a", b"one", true);
        let p1 = publish(&first.0.join("Mr. Brightside.mp3"), &library.0).unwrap();
        assert_eq!(p1.file_name().unwrap(), "Mr. Brightside.mp3"); // no ID in the name
        assert!(library.0.join("Mr. Brightside.jpg").exists());
        assert!(!first.0.join("Mr. Brightside.mp3").exists()); // it was moved, not copied

        // a different song with the same title: both kept, the new one numbered, thumbnails paired
        let second = stage("b", b"two", true);
        let p2 = publish(&second.0.join("Mr. Brightside.mp3"), &library.0).unwrap();
        assert_eq!(p2.file_name().unwrap(), "Mr. Brightside (2).mp3");
        assert!(library.0.join("Mr. Brightside (2).jpg").exists());
        assert_eq!(std::fs::read(&p1).unwrap(), b"one"); // the first one is untouched

        // no thumbnail is fine too
        let third = stage("c", b"three", false);
        let p3 = publish(&third.0.join("Mr. Brightside.mp3"), &library.0).unwrap();
        assert_eq!(p3.file_name().unwrap(), "Mr. Brightside (3).mp3");
        assert!(!library.0.join("Mr. Brightside (3).jpg").exists());
    }

    #[test]
    fn rename_validation() {
        assert!(clean_name("good name.mp3").is_ok());
        assert!(clean_name("a/b").is_err());
        assert!(clean_name("..").is_err());
        assert!(clean_name("name.").is_err());
        assert!(clean_name("   ").is_err());
    }
}
