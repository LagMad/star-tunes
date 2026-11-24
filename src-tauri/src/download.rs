//! Downloading songs and videos with yt-dlp, and reading playlists.

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::ipc::Channel;

use crate::names::{free_stem, sanitize_name};
use crate::paths::library_path;
use crate::tools::{last_error, tool, tool_dir, CREATE_NO_WINDOW};

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Audio,
    Video,
}

/// Progress messages streamed to the UI while a download runs.
/// Failures are returned as the command's `Err` instead.
#[derive(Clone, Serialize)]
#[serde(tag = "event", content = "data", rename_all = "camelCase")]
pub enum DownloadEvent {
    Title { title: String },
    Progress { percent: f32 },
    Processing,
    /// `thumbnail` is the .jpg saved next to the file, when there is one.
    Done { path: String, thumbnail: Option<String> },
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
pub async fn download(url: String, kind: Kind, folder: Option<String>, on_event: Channel<DownloadEvent>) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Only https links can be downloaded.".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || run_download(&url, kind, folder.as_deref(), &on_event))
        .await
        .map_err(|e| e.to_string())?
}

#[derive(Serialize, Debug, PartialEq)]
pub struct PlaylistEntry {
    id: String,
    title: String,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct PlaylistInfo {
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
pub async fn playlist_info(url: String) -> Result<PlaylistInfo, String> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempDir;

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
}
